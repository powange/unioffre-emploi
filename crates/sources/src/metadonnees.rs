//! Repli quand une page n'a pas de bloc `JobPosting` : titre et description
//! de la page (balises `<title>`, Open Graph, `meta description`).
//!
//! France Travail charge le détail de l'offre dans le navigateur ; la page
//! brute ne contient que son titre (« Offre d'emploi {intitulé} - {dpt} -
//! {ville} - {numéro} | France Travail ») et un résumé (contrat, salaire).

use crate::{AnnonceBrute, source_depuis_url, texte};
use scraper::{Html, Selector};
use unioffre_core::{Salaire, Source};

fn meta(doc: &Html, attr: &str, nom: &str) -> Option<String> {
    let sel = Selector::parse(&format!(r#"meta[{attr}="{nom}"]"#)).ok()?;
    doc.select(&sel)
        .find_map(|m| m.value().attr("content"))
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
}

fn titre_page(doc: &Html) -> Option<String> {
    let sel = Selector::parse("title").expect("sélecteur valide");
    doc.select(&sel)
        .next()
        .map(|t| t.text().collect::<String>().trim().to_owned())
        .filter(|t| !t.is_empty())
}

pub fn extraire(html: &str, url: &str) -> Option<AnnonceBrute> {
    let doc = Html::parse_document(html);
    let titre = meta(&doc, "property", "og:title").or_else(|| titre_page(&doc))?;
    let description =
        meta(&doc, "property", "og:description").or_else(|| meta(&doc, "name", "description"));

    if source_depuis_url(url) == Source::FranceTravail {
        if let Some(a) = france_travail(
            &titre_page(&doc).unwrap_or(titre.clone()),
            description.as_deref(),
        ) {
            return Some(a);
        }
    }

    // Pages de connexion ou d'erreur : rien d'exploitable.
    let bas = titre.to_lowercase().replace('’', "'");
    if [
        "s'identifier",
        "sign in",
        "log in",
        "connexion",
        "se connecter",
        "404",
        "erreur",
    ]
    .iter()
    .any(|m| bas.contains(m))
    {
        return None;
    }

    let mut a = description
        .as_deref()
        .map(texte::deviner_details)
        .unwrap_or_default();
    a.intitule = titre;
    a.description = description;
    Some(a)
}

fn france_travail(titre: &str, description: Option<&str>) -> Option<AnnonceBrute> {
    let titre = titre.split(" | ").next()?.trim();
    let titre = titre.strip_prefix("Offre d'emploi ").unwrap_or(titre);
    // « {intitulé} - {dpt} - {ville} - {numéro} » : l'intitulé peut contenir des tirets.
    let parties: Vec<&str> = titre.rsplitn(4, " - ").collect();
    let [numero, ville, dpt, intitule] = parties.as_slice() else {
        return None;
    };
    if !dpt.chars().all(|c| c.is_ascii_alphanumeric()) || dpt.len() > 3 {
        return None;
    }
    let mut a = description.map(texte::deviner_details).unwrap_or_default();
    a.intitule = (*intitule).to_owned();
    a.lieu = Some(format!("{ville} ({dpt})"));
    a.id_source = Some((*numero).to_owned());
    a.reference = Some((*numero).to_owned());
    if let Some(d) = description {
        a.salaire = salaire_france_travail(d).or(a.salaire);
        a.description = Some(d.replace(" - ", "\n"));
    }
    Some(a)
}

/// « Salaire : Annuel de 40000.0 Euros à 45000.0 Euros » / « Mensuel de 2000.0 Euros sur 12 mois ».
pub(crate) fn salaire_france_travail(d: &str) -> Option<Salaire> {
    let apres = d.split("Salaire : ").nth(1)?.split(" - ").next()?;
    let facteur = if apres.starts_with("Mensuel") {
        12.0
    } else if apres.starts_with("Horaire") {
        1607.0
    } else {
        1.0
    };
    let nombres: Vec<f64> = apres
        .split_whitespace()
        .filter_map(|m| m.replace(',', ".").parse::<f64>().ok())
        .filter(|n| *n >= 5.0)
        .collect();
    let annuel = |x: f64| (x * facteur).round() as u32;
    match nombres.as_slice() {
        [min, max, ..] if max > min => Some(Salaire {
            min: Some(annuel(*min)),
            max: Some(annuel(*max)),
        }),
        [x, ..] => Some(Salaire {
            min: Some(annuel(*x)),
            max: None,
        }),
        [] => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unioffre_core::Contrat;

    #[test]
    fn page_france_travail() {
        let html = r#"<html><head><title>Offre d'emploi Développeur décisionnel SAP BO (H/F) - 44 - Nantes - 217HKNS | France Travail</title>
          <meta name="description" content="Offre publiée hier - CDI - 35H/semaine
Travail en journée - Salaire : Annuel de 40000.0 Euros à 45000.0 Euros - Titres restaurant / Prime de panier - 44 - Nantes - 217HKNS"></head>
          <body><descriptif-offre id-offre="217HKNS"></descriptif-offre></body></html>"#;
        let a = extraire(
            html,
            "https://candidat.francetravail.fr/offres/recherche/detail/217HKNS",
        )
        .unwrap();
        assert_eq!(a.intitule, "Développeur décisionnel SAP BO (H/F)");
        assert_eq!(a.lieu.as_deref(), Some("Nantes (44)"));
        assert_eq!(a.id_source.as_deref(), Some("217HKNS"));
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        assert_eq!(
            a.salaire,
            Some(Salaire {
                min: Some(40_000),
                max: Some(45_000)
            })
        );
    }

    #[test]
    fn intitule_avec_tiret_france_travail() {
        let a = france_travail(
            "Offre d'emploi Chef de projet - SI (H/F) - 2A - Ajaccio - 9424132 | France Travail",
            None,
        )
        .unwrap();
        assert_eq!(a.intitule, "Chef de projet - SI (H/F)");
        assert_eq!(a.lieu.as_deref(), Some("Ajaccio (2A)"));
    }

    #[test]
    fn open_graph() {
        let html = r#"<head><meta property="og:title" content="Développeur Rust - Nordlys - CDI à Lyon">
          <meta property="og:description" content="Rejoignez-nous en CDI, télétravail 2 jours."></head>"#;
        let a = extraire(html, "https://nordlys.fr/jobs/1").unwrap();
        assert_eq!(a.intitule, "Développeur Rust - Nordlys - CDI à Lyon");
        assert_eq!(a.contrat, Some(Contrat::Cdi));
    }

    #[test]
    fn page_de_connexion_ignoree() {
        let html = "<title>LinkedIn : s’identifier ou s’inscrire</title>";
        assert!(extraire(html, "https://www.linkedin.com/jobs/view/1").is_none());
        let html = "<title>LinkedIn : s'identifier ou s'inscrire</title>";
        assert!(extraire(html, "https://www.linkedin.com/jobs/view/1").is_none());
    }
}

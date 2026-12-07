//! Analyse d'un texte d'offre collé par l'utilisateur (repli quand la page
//! n'est pas lisible, par exemple LinkedIn qui exige une connexion).

use crate::{AnnonceBrute, id_depuis_url, source_depuis_url, url_normalisee};
use unioffre_core::{Contrat, Teletravail};

/// Devine contrat et télétravail à partir de mots-clés.
pub fn deviner_details(texte: &str) -> AnnonceBrute {
    // Mots séparés par une seule espace, ponctuation retirée : « CDI, » → « cdi ».
    let mots: String = texte
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let bas = format!(
        " {} ",
        mots.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    let contient = |motifs: &[&str]| motifs.iter().any(|m| bas.contains(&format!(" {m} ")));
    let contrat = if contient(&["cdi", "contrat à durée indéterminée", "permanent"]) {
        Some(Contrat::Cdi)
    } else if contient(&["cdd", "contrat à durée déterminée"]) {
        Some(Contrat::Cdd)
    } else if contient(&[
        "alternance",
        "apprentissage",
        "contrat de professionnalisation",
    ]) {
        Some(Contrat::Alternance)
    } else if contient(&["stage", "stagiaire", "internship"]) {
        Some(Contrat::Stage)
    } else if contient(&["intérim", "interim", "mission temporaire"]) {
        Some(Contrat::Interim)
    } else if contient(&["freelance", "indépendant", "portage salarial"]) {
        Some(Contrat::Freelance)
    } else {
        None
    };
    let teletravail = if contient(&[
        "full remote",
        "télétravail total",
        "100 télétravail",
        "entièrement à distance",
        "télétravail complet",
    ]) {
        Some(Teletravail::Total)
    } else if contient(&["hybride", "hybrid", "télétravail", "teletravail", "remote"]) {
        Some(Teletravail::Hybride)
    } else if contient(&["sur site", "on site", "présentiel"]) {
        Some(Teletravail::SurSite)
    } else {
        None
    };
    AnnonceBrute {
        contrat,
        teletravail,
        ..Default::default()
    }
}

/// Lignes d'interface fréquentes dans un copier-coller de page, à ignorer pour l'intitulé.
const BRUIT: &[&str] = &[
    "accueil",
    "offres d'emploi",
    "emplois",
    "postuler",
    "candidature simplifiée",
    "enregistrer",
    "partager",
    "retour",
    "menu",
    "s'identifier",
    "se connecter",
    "rechercher",
];

pub fn analyser(texte: &str, url: Option<&str>) -> AnnonceBrute {
    let lignes: Vec<&str> = texte
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let intitule = lignes
        .iter()
        .find(|l| {
            let bas = l.to_lowercase();
            l.chars().count() >= 4 && l.chars().count() <= 150 && !BRUIT.contains(&bas.as_str())
        })
        .map(|l| (*l).to_owned())
        .unwrap_or_default();
    let mut a = deviner_details(texte);
    a.intitule = intitule;
    a.description = Some(lignes.join("\n")).filter(|d| !d.is_empty());
    if let Some(u) = url.map(str::trim).filter(|u| !u.is_empty()) {
        a.source = Some(source_depuis_url(u));
        a.id_source = id_depuis_url(u);
        a.url = Some(url_normalisee(u));
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use unioffre_core::Source;

    #[test]
    fn texte_linkedin_colle() {
        let t = "\n  Enregistrer\nDéveloppeur Rust senior\nNordlys Logiciels · Lyon, Auvergne-Rhône-Alpes, France\nHybride  Temps plein\n\nÀ propos de l'offre d'emploi\nCDI, équipe de 8 personnes.";
        let a = analyser(
            t,
            Some("https://www.linkedin.com/jobs/view/4123456789/?trk=x"),
        );
        assert_eq!(a.intitule, "Développeur Rust senior");
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        assert_eq!(a.teletravail, Some(Teletravail::Hybride));
        assert_eq!(a.source, Some(Source::LinkedIn));
        assert_eq!(a.id_source.as_deref(), Some("4123456789"));
        assert_eq!(
            a.url.as_deref(),
            Some("https://www.linkedin.com/jobs/view/4123456789/")
        );
    }

    #[test]
    fn texte_vide() {
        let a = analyser("   \n ", None);
        assert!(a.intitule.is_empty());
        assert!(a.description.is_none());
    }
}

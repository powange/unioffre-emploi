//! Entrée des annonces dans Unioffre Emploi.
//!
//! Trois canaux, du plus fiable au plus manuel : API officielles
//! (France Travail, La bonne alternance), alertes e-mail de l'utilisateur,
//! import manuel d'une URL ou d'un texte. Aucun scraping automatisé :
//! une page n'est lue qu'à la demande explicite de l'utilisateur, une à la fois.

pub mod affichee;
pub mod affichee_ft;
pub mod affichee_wttj;
pub mod api;
pub mod icones;
pub mod jobposting;
pub mod metadonnees;
pub mod plateformes;
pub mod texte;

pub use unioffre_core::AnnonceBrute;
use unioffre_core::Source;
use url::Url;

/// Analyse une page d'offre ouverte à la demande de l'utilisateur.
///
/// Essaie d'abord le bloc schema.org `JobPosting` (HelloWork, Welcome to the
/// Jungle, la plupart des sites carrière), puis les métadonnées de la page
/// (titre, description), avec un traitement dédié pour France Travail.
/// Renvoie `None` si la page ne contient rien d'exploitable.
pub fn analyser_page(html: &str, url: &str) -> Option<AnnonceBrute> {
    let mut annonce =
        jobposting::extraire(html, Some(url)).or_else(|| metadonnees::extraire(html, url))?;
    let source = source_depuis_url(url);
    annonce.source = Some(source);
    annonce.url = Some(url_normalisee(url));
    if annonce.id_source.is_none() {
        annonce.id_source = id_depuis_url(url);
    }
    Some(annonce)
}

fn hote(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .unwrap_or_default()
}

/// Devine la source d'après le domaine d'une URL d'annonce.
pub fn source_depuis_url(url: &str) -> Source {
    let hote = hote(url);
    let finit = |d: &str| hote == d || hote.ends_with(&format!(".{d}"));
    if finit("francetravail.fr") || finit("pole-emploi.fr") {
        Source::FranceTravail
    } else if hote.split('.').any(|p| p == "indeed") {
        Source::Indeed
    } else if finit("linkedin.com") {
        Source::LinkedIn
    } else if finit("apec.fr") {
        Source::Apec
    } else if finit("welcometothejungle.com") {
        Source::Wttj
    } else if finit("hellowork.com") {
        Source::HelloWork
    } else if finit("labonnealternance.apprentissage.beta.gouv.fr") {
        Source::LaBonneAlternance
    } else {
        Source::SiteEmployeur
    }
}

/// Identifiant de l'annonce chez la plateforme, lu dans l'URL.
pub fn id_depuis_url(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    let segments: Vec<&str> = u.path_segments()?.filter(|s| !s.is_empty()).collect();
    let apres = |mot: &str| {
        segments
            .iter()
            .position(|s| *s == mot)
            .and_then(|i| segments.get(i + 1))
            .copied()
    };
    match source_depuis_url(url) {
        // /jobs/view/4123456789 ou /jobs/view/titre-de-l-offre-4123456789 ; ?currentJobId=…
        Source::LinkedIn => apres("view")
            .and_then(|s| s.rsplit('-').next())
            .filter(|s| s.chars().all(|c| c.is_ascii_digit()))
            .map(str::to_owned)
            .or_else(|| {
                u.query_pairs()
                    .find(|(k, _)| k == "currentJobId")
                    .map(|(_, v)| v.into_owned())
            }),
        // /fr-fr/emplois/84082501.html
        Source::HelloWork => apres("emplois").map(|s| s.trim_end_matches(".html").to_owned()),
        // /offres/recherche/detail/217HKNS
        Source::FranceTravail => apres("detail").map(str::to_owned),
        // /fr/companies/doctolib/jobs/intitule_ville_jivg6g7h
        Source::Wttj => apres("jobs").map(|s| s.rsplit('_').next().unwrap_or(s).to_owned()),
        Source::Indeed => u
            .query_pairs()
            .find(|(k, _)| k == "jk" || k == "vjk")
            .map(|(_, v)| v.into_owned()),
        _ => None,
    }
}

/// URL canonique : sans fragment ni paramètres de suivi, pour reconnaître
/// une annonce déjà importée.
pub fn url_normalisee(url: &str) -> String {
    let Ok(mut u) = Url::parse(url.trim()) else {
        return url.trim().to_owned();
    };
    u.set_fragment(None);
    let source = source_depuis_url(url);
    let garder: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| match source {
            Source::Indeed => k == "jk" || k == "vjk",
            Source::LinkedIn => k == "currentJobId",
            Source::HelloWork | Source::Wttj | Source::FranceTravail => false,
            _ => !(k.starts_with("utm_") || k == "ref" || k == "src" || k == "trk"),
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if garder.is_empty() {
        u.set_query(None);
    } else {
        u.query_pairs_mut().clear().extend_pairs(garder);
    }
    u.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_par_domaine() {
        assert_eq!(
            source_depuis_url("https://fr.indeed.com/viewjob?jk=1"),
            Source::Indeed
        );
        assert_eq!(
            source_depuis_url("https://www.linkedin.com/jobs/view/42"),
            Source::LinkedIn
        );
        assert_eq!(
            source_depuis_url("https://candidat.francetravail.fr/offres/recherche/detail/1"),
            Source::FranceTravail
        );
        assert_eq!(
            source_depuis_url("https://www.hellowork.com/fr-fr/emplois/84082501.html"),
            Source::HelloWork
        );
        assert_eq!(
            source_depuis_url("https://nordlys.fr/carrieres/rust"),
            Source::SiteEmployeur
        );
        assert_eq!(
            source_depuis_url("https://notlinkedin.com/x"),
            Source::SiteEmployeur
        );
    }

    #[test]
    fn identifiants() {
        let cas = [
            (
                "https://www.linkedin.com/jobs/view/4123456789/?trk=abc",
                "4123456789",
            ),
            (
                "https://fr.linkedin.com/jobs/view/developpeur-rust-chez-nordlys-4123456789",
                "4123456789",
            ),
            (
                "https://www.linkedin.com/jobs/search/?currentJobId=4123456789&keywords=rust",
                "4123456789",
            ),
            (
                "https://www.hellowork.com/fr-fr/emplois/84082501.html",
                "84082501",
            ),
            (
                "https://candidat.francetravail.fr/offres/recherche/detail/217HKNS",
                "217HKNS",
            ),
            (
                "https://www.welcometothejungle.com/fr/companies/doctolib/jobs/engineering-manager_levallois-perret_mmvv6pyo",
                "mmvv6pyo",
            ),
            (
                "https://fr.indeed.com/viewjob?jk=a1b2c3&from=serp",
                "a1b2c3",
            ),
        ];
        for (url, id) in cas {
            assert_eq!(id_depuis_url(url).as_deref(), Some(id), "{url}");
        }
        assert_eq!(id_depuis_url("https://nordlys.fr/carrieres/rust"), None);
    }

    #[test]
    fn normalisation_d_url() {
        assert_eq!(
            url_normalisee(
                "https://www.hellowork.com/fr-fr/emplois/84082501.html?utm_source=x#top"
            ),
            "https://www.hellowork.com/fr-fr/emplois/84082501.html"
        );
        assert_eq!(
            url_normalisee("https://fr.indeed.com/viewjob?jk=a1b2c3&from=serp&tk=zz"),
            "https://fr.indeed.com/viewjob?jk=a1b2c3"
        );
        assert_eq!(
            url_normalisee("https://nordlys.fr/offre?id=7&utm_medium=mail"),
            "https://nordlys.fr/offre?id=7"
        );
    }
}

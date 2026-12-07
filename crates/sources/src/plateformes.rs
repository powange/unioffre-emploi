//! Recherche fédérée : l'appli ouvre la page de résultats de chaque
//! plateforme, déjà remplie, dans un panneau de l’appli où l'utilisateur navigue
//! lui-même. Aucune page de résultats n'est lue automatiquement.

use crate::source_depuis_url;
use serde::Serialize;
use unioffre_core::Source;
use url::Url;

/// Plateformes proposées dans la recherche fédérée, dans l'ordre d'affichage.
pub const PLATEFORMES: &[Source] = &[
    Source::FranceTravail,
    Source::HelloWork,
    Source::Wttj,
    Source::LinkedIn,
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LienRecherche {
    pub source: Source,
    pub libelle: &'static str,
    pub url: String,
}

/// URL de la page de résultats d'une plateforme pour ces mots-clés et ce lieu.
pub fn url_recherche(source: Source, mots_cles: &str, lieu: &str) -> Option<String> {
    let (base, params): (&str, Vec<(&str, &str)>) = match source {
        // Le lieu de France Travail attend un code (commune, département) : on ne passe que les mots-clés.
        Source::FranceTravail => (
            "https://candidat.francetravail.fr/offres/recherche",
            vec![("motsCles", mots_cles)],
        ),
        Source::HelloWork => (
            "https://www.hellowork.com/fr-fr/emploi/recherche.html",
            vec![("k", mots_cles), ("l", lieu)],
        ),
        Source::Wttj => (
            "https://www.welcometothejungle.com/fr/jobs",
            vec![("query", mots_cles), ("aroundQuery", lieu)],
        ),
        Source::LinkedIn => (
            "https://www.linkedin.com/jobs/search/",
            vec![("keywords", mots_cles), ("location", lieu)],
        ),
        Source::Indeed => (
            "https://fr.indeed.com/jobs",
            vec![("q", mots_cles), ("l", lieu)],
        ),
        Source::Apec => (
            "https://www.apec.fr/candidat/recherche-emploi.html/emploi",
            vec![("motsCles", mots_cles)],
        ),
        _ => return None,
    };
    let params: Vec<(&str, &str)> = params
        .into_iter()
        .map(|(k, v)| (k, v.trim()))
        .filter(|(_, v)| !v.is_empty())
        .collect();
    Url::parse_with_params(base, params).ok().map(String::from)
}

pub fn liens_recherche(mots_cles: &str, lieu: &str) -> Vec<LienRecherche> {
    PLATEFORMES
        .iter()
        .filter_map(|s| {
            url_recherche(*s, mots_cles, lieu).map(|url| LienRecherche {
                source: *s,
                libelle: s.libelle(),
                url,
            })
        })
        .collect()
}

/// Vrai si l'URL est celle d'une offre précise (et non d'une liste de résultats).
pub fn est_page_offre(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else {
        return false;
    };
    let chemin = u.path();
    let a_param = |nom: &str| u.query_pairs().any(|(k, v)| k == nom && !v.is_empty());
    match source_depuis_url(url) {
        Source::LinkedIn => chemin.contains("/jobs/view/") || a_param("currentJobId"),
        Source::HelloWork => chemin.contains("/emplois/") && chemin.ends_with(".html"),
        Source::FranceTravail => chemin.contains("/offres/recherche/detail/"),
        Source::Wttj => {
            let s: Vec<&str> = chemin.split('/').filter(|s| !s.is_empty()).collect();
            s.iter()
                .position(|p| *p == "jobs")
                .is_some_and(|i| i > 0 && s.get(i + 1).is_some() && s[i - 1] != "fr")
        }
        Source::Indeed => a_param("jk") || a_param("vjk"),
        Source::Apec => chemin.contains("/detail-offre/"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_de_recherche() {
        assert_eq!(
            url_recherche(Source::HelloWork, "développeur rust", "Lyon").unwrap(),
            "https://www.hellowork.com/fr-fr/emploi/recherche.html?k=d%C3%A9veloppeur+rust&l=Lyon"
        );
        assert_eq!(
            url_recherche(Source::LinkedIn, "rust", " ").unwrap(),
            "https://www.linkedin.com/jobs/search/?keywords=rust"
        );
        assert_eq!(
            url_recherche(Source::FranceTravail, "rust", "Lyon").unwrap(),
            "https://candidat.francetravail.fr/offres/recherche?motsCles=rust"
        );
        assert_eq!(liens_recherche("rust", "Lyon").len(), 4);
        assert!(url_recherche(Source::Manuelle, "x", "y").is_none());
    }

    #[test]
    fn detection_page_offre() {
        for oui in [
            "https://www.linkedin.com/jobs/view/4123456789/",
            "https://www.linkedin.com/jobs/search/?currentJobId=4123456789&keywords=rust",
            "https://www.hellowork.com/fr-fr/emplois/84082501.html",
            "https://candidat.francetravail.fr/offres/recherche/detail/217HKNS",
            "https://www.welcometothejungle.com/fr/companies/doctolib/jobs/manager_paris_ab12",
        ] {
            assert!(est_page_offre(oui), "{oui}");
        }
        for non in [
            "https://www.linkedin.com/jobs/search/?keywords=rust",
            "https://www.hellowork.com/fr-fr/emploi/recherche.html?k=rust",
            "https://candidat.francetravail.fr/offres/recherche?motsCles=rust",
            "https://www.welcometothejungle.com/fr/jobs?query=rust",
            "https://www.welcometothejungle.com/fr/companies/doctolib/jobs",
        ] {
            assert!(!est_page_offre(non), "{non}");
        }
    }
}

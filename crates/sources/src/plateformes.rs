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

/// Code de lieu attendu par France Travail pour une saisie déjà codée :
/// département (« 13 » → « 13D », « 2A » → « 2AD »). Une ville est résolue
/// à part (code INSEE de la commune).
pub fn code_lieu_france_travail(lieu: &str) -> Option<String> {
    let l = lieu.trim().to_uppercase();
    let departement = (l.len() == 2
        && (l.chars().all(|c| c.is_ascii_digit()) || l == "2A" || l == "2B"))
        || (l.len() == 3 && l.starts_with("97") && l.chars().all(|c| c.is_ascii_digit()));
    departement.then(|| format!("{l}D"))
}

/// URL de la page de résultats d'une plateforme pour ces mots-clés et ce lieu.
pub fn url_recherche(source: Source, mots_cles: &str, lieu: &str) -> Option<String> {
    url_recherche_code(source, mots_cles, lieu, None, None)
}

/// Comme [`url_recherche`], avec le code de lieu France Travail (commune
/// INSEE ou département suffixé de « D ») quand il est connu, et le rayon
/// autour du lieu en km (0 = lieu exact ; ignoré sans lieu).
pub fn url_recherche_code(
    source: Source,
    mots_cles: &str,
    lieu: &str,
    code_lieu_ft: Option<&str>,
    rayon_km: Option<u32>,
) -> Option<String> {
    let rayon = rayon_km
        .filter(|_| !lieu.trim().is_empty())
        .map(|r| r.min(100).to_string())
        .unwrap_or_default();
    let rayon = rayon.as_str();
    let (base, params): (&str, Vec<(&str, &str)>) = match source {
        // Le lieu de France Travail est un code (commune INSEE, département « 13D ») ;
        // sans code, la recherche porte sur toute la France.
        Source::FranceTravail => (
            "https://candidat.francetravail.fr/offres/recherche",
            vec![
                ("motsCles", mots_cles),
                ("lieux", code_lieu_ft.unwrap_or("")),
                ("rayon", if code_lieu_ft.is_some() { rayon } else { "" }),
            ],
        ),
        Source::HelloWork => (
            "https://www.hellowork.com/fr-fr/emploi/recherche.html",
            vec![("k", mots_cles), ("l", lieu), ("ray", rayon)],
        ),
        // WTTJ ignore désormais les paramètres de recherche (déc. 2026) : on ouvre
        // le début de son parcours « Trouver un job », que le script du panneau
        // préremplit avec les mots-clés et le lieu passés ici.
        Source::Wttj => (
            "https://www.welcometothejungle.com/fr/get-started/job-title",
            vec![("query", mots_cles), ("aroundQuery", lieu)],
        ),
        Source::LinkedIn => (
            "https://www.linkedin.com/jobs/search/",
            vec![("keywords", mots_cles), ("location", lieu)],
        ),
        Source::Indeed => (
            "https://fr.indeed.com/jobs",
            vec![("q", mots_cles), ("l", lieu), ("radius", rayon)],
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
    liens_recherche_code(mots_cles, lieu, None, None)
}

pub fn liens_recherche_code(
    mots_cles: &str,
    lieu: &str,
    code_lieu_ft: Option<&str>,
    rayon_km: Option<u32>,
) -> Vec<LienRecherche> {
    PLATEFORMES
        .iter()
        .filter_map(|s| {
            url_recherche_code(*s, mots_cles, lieu, code_lieu_ft, rayon_km).map(|url| {
                LienRecherche {
                    source: *s,
                    libelle: s.libelle(),
                    url,
                }
            })
        })
        .collect()
}

/// Vrai si l'URL est sur le site d'une plateforme d'offres (et non celui d'un employeur).
pub fn est_domaine_plateforme(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .is_some_and(|h| {
            [
                "hellowork.com",
                "welcometothejungle.com",
                "linkedin.com",
                "francetravail.fr",
                "indeed.com",
                "apec.fr",
            ]
            .iter()
            .any(|d| h == *d || h.ends_with(&format!(".{d}")))
        })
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
    fn lieu_france_travail() {
        assert_eq!(code_lieu_france_travail("13").as_deref(), Some("13D"));
        assert_eq!(code_lieu_france_travail("2a").as_deref(), Some("2AD"));
        assert_eq!(code_lieu_france_travail("974").as_deref(), Some("974D"));
        assert_eq!(code_lieu_france_travail("Marseille"), None);
        let u = url_recherche_code(
            Source::FranceTravail,
            "php",
            "Marseille",
            Some("13055"),
            Some(20),
        )
        .unwrap();
        assert!(
            u.contains("motsCles=php") && u.contains("lieux=13055") && u.contains("rayon=20"),
            "{u}"
        );
        let u = url_recherche_code(Source::HelloWork, "php", "Marseille", None, Some(0)).unwrap();
        assert!(u.ends_with("&ray=0"), "{u}");
        let u = url_recherche_code(Source::FranceTravail, "php", "", None, Some(20)).unwrap();
        assert!(!u.contains("rayon"), "{u}");
    }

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

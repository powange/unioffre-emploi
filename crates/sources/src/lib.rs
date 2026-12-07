//! Entrée des annonces dans Unioffre Emploi.
//!
//! Trois canaux, du plus fiable au plus manuel : API officielles
//! (France Travail, La bonne alternance), alertes e-mail de l'utilisateur,
//! import manuel d'une URL ou d'un texte. Aucun scraping automatisé :
//! une page n'est lue qu'à la demande explicite de l'utilisateur.

pub mod jobposting;

use chrono::NaiveDate;
use serde::Serialize;
use unioffre_core::{Contrat, Salaire, Source, Teletravail};

/// Annonce extraite d'une source, avant rapprochement avec une offre.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AnnonceBrute {
    pub source: Option<Source>,
    pub id_source: Option<String>,
    pub url: Option<String>,
    pub url_candidature: Option<String>,
    pub reference: Option<String>,
    pub intitule: String,
    pub employeur_nom: Option<String>,
    pub employeur_site: Option<String>,
    pub lieu: Option<String>,
    pub code_postal: Option<String>,
    pub contrat: Option<Contrat>,
    pub teletravail: Option<Teletravail>,
    pub salaire: Option<Salaire>,
    pub description: Option<String>,
    pub publiee_le: Option<NaiveDate>,
}

/// Devine la source d'après le domaine d'une URL d'annonce.
pub fn source_depuis_url(url: &str) -> Source {
    let u = url.to_ascii_lowercase();
    let hote = u
        .split("://")
        .nth(1)
        .unwrap_or(&u)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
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
    } else if finit("labonnealternance.apprentissage.beta.gouv.fr") {
        Source::LaBonneAlternance
    } else {
        Source::SiteEmployeur
    }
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
            source_depuis_url("https://nordlys.fr/carrieres/rust"),
            Source::SiteEmployeur
        );
        assert_eq!(
            source_depuis_url("https://notlinkedin.com/x"),
            Source::SiteEmployeur
        );
    }
}

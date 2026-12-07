//! Enrichissement des employeurs avec l'API ouverte Recherche d'entreprises
//! (<https://recherche-entreprises.api.gouv.fr>) : SIRET, adresse du siège,
//! secteur et effectif à partir du nom.
//!
//! Ce crate construit les requêtes et lit les réponses ; l'appel réseau est
//! fait par l'application, ce qui garde ces fonctions testables hors ligne.

use serde::{Deserialize, Serialize};
use url::Url;

pub const API: &str = "https://recherche-entreprises.api.gouv.fr/search";

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("réponse illisible : {0}")]
    Json(#[from] serde_json::Error),
}

/// URL de recherche d'une entreprise par nom (et code postal facultatif).
pub fn url_recherche(nom: &str, code_postal: Option<&str>) -> Url {
    let mut url = Url::parse(API).expect("URL constante valide");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("q", nom);
        q.append_pair("per_page", "5");
        if let Some(cp) = code_postal {
            q.append_pair("code_postal", cp);
        }
    }
    url
}

/// Fiche employeur proposée à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entreprise {
    pub siren: String,
    pub siret_siege: Option<String>,
    pub nom: String,
    pub adresse: Option<String>,
    pub code_naf: Option<String>,
    pub tranche_effectif: Option<String>,
}

#[derive(Deserialize)]
struct Reponse {
    results: Vec<Resultat>,
}

#[derive(Deserialize)]
struct Resultat {
    siren: String,
    nom_complet: String,
    activite_principale: Option<String>,
    tranche_effectif_salarie: Option<String>,
    siege: Option<Siege>,
}

#[derive(Deserialize)]
struct Siege {
    siret: Option<String>,
    adresse: Option<String>,
}

/// Lit la réponse JSON de l'API.
pub fn lire_reponse(json: &str) -> Result<Vec<Entreprise>, Erreur> {
    let r: Reponse = serde_json::from_str(json)?;
    Ok(r.results
        .into_iter()
        .map(|e| Entreprise {
            siren: e.siren,
            siret_siege: e.siege.as_ref().and_then(|s| s.siret.clone()),
            nom: e.nom_complet,
            adresse: e.siege.and_then(|s| s.adresse),
            code_naf: e.activite_principale,
            tranche_effectif: e.tranche_effectif_salarie.map(libelle_effectif),
        })
        .collect())
}

/// Libellé d'une tranche d'effectif INSEE.
pub fn libelle_effectif(code: String) -> String {
    let l = match code.as_str() {
        "NN" | "00" => "0 salarié",
        "01" => "1 ou 2 salariés",
        "02" => "3 à 5 salariés",
        "03" => "6 à 9 salariés",
        "11" => "10 à 19 salariés",
        "12" => "20 à 49 salariés",
        "21" => "50 à 99 salariés",
        "22" => "100 à 199 salariés",
        "31" => "200 à 249 salariés",
        "32" => "250 à 499 salariés",
        "41" => "500 à 999 salariés",
        "42" => "1 000 à 1 999 salariés",
        "51" => "2 000 à 4 999 salariés",
        "52" => "5 000 à 9 999 salariés",
        "53" => "10 000 salariés et plus",
        _ => return code,
    };
    l.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encodee() {
        let u = url_recherche("Nordlys Logiciels", Some("69003"));
        assert_eq!(
            u.as_str(),
            "https://recherche-entreprises.api.gouv.fr/search?q=Nordlys+Logiciels&per_page=5&code_postal=69003"
        );
    }

    #[test]
    fn lit_la_reponse() {
        let r = lire_reponse(include_str!("../tests/fixtures/recherche.json")).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].siret_siege.as_deref(), Some("12345678900017"));
        assert_eq!(r[0].tranche_effectif.as_deref(), Some("20 à 49 salariés"));
    }
}

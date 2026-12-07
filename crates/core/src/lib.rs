//! Types métier d'Unioffre Emploi.
//!
//! La distinction clé : une [`Annonce`] est ce qu'une plateforme publie,
//! une [`Offre`] est le poste réel. Plusieurs annonces pointent vers une
//! seule offre, et c'est l'offre que l'on met en favori, surveille et à
//! laquelle on postule.

mod enums;

pub use enums::*;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// Identifiant interne (clé SQLite).
pub type Id = i64;

/// Le poste réel, regroupant une ou plusieurs annonces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offre {
    pub id: Id,
    pub intitule: String,
    pub employeur_id: Option<Id>,
    /// Vrai quand un cabinet ou une agence masque l'employeur réel.
    pub employeur_masque: bool,
    pub lieu: Option<String>,
    pub code_commune: Option<String>,
    pub contrat: Option<Contrat>,
    pub teletravail: Option<Teletravail>,
    pub salaire: Option<Salaire>,
    pub description: Option<String>,
    pub publiee_le: Option<NaiveDate>,
    pub statut: StatutOffre,
    pub note: Option<String>,
    pub creee_le: DateTime<Utc>,
    pub modifiee_le: DateTime<Utc>,
}

/// Ce qu'une plateforme publie : rattachée à une seule [`Offre`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annonce {
    pub id: Id,
    pub offre_id: Id,
    pub source: Source,
    /// Identifiant de l'annonce chez la source, s'il existe.
    pub id_source: Option<String>,
    pub url: Option<String>,
    /// Lien de candidature direct chez l'employeur, s'il est connu.
    pub url_candidature: Option<String>,
    pub reference: Option<String>,
    pub intitule: String,
    pub employeur_nom: Option<String>,
    pub lieu: Option<String>,
    pub description: Option<String>,
    pub publiee_le: Option<NaiveDate>,
    pub vue_le: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Employeur {
    pub id: Id,
    pub nom: String,
    pub siret: Option<String>,
    pub site_web: Option<String>,
    pub adresse: Option<String>,
    pub secteur: Option<String>,
    pub effectif: Option<String>,
    pub note: Option<String>,
}

/// Annonce extraite d'une source (page, e-mail, API), avant rapprochement
/// avec une offre. Sert aussi d'aperçu modifiable dans l'interface.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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

/// Fourchette de salaire annuel brut, en euros.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Salaire {
    pub min: Option<u32>,
    pub max: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidature {
    pub id: Id,
    pub offre_id: Id,
    pub statut: StatutCandidature,
    pub postulee_le: Option<NaiveDate>,
    /// Canal utilisé : une annonce précise, ou `None` pour le lien direct employeur.
    pub annonce_id: Option<Id>,
    pub canal: Option<String>,
    pub relance_le: Option<NaiveDate>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub id: Id,
    pub nature: NatureDocument,
    pub titre: String,
    /// Chemin relatif au dossier `documents/` des données de l'appli, ou URL d'un CV en ligne.
    pub emplacement: String,
    pub version: u32,
    pub mis_a_jour_le: DateTime<Utc>,
}

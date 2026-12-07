//! Types métier d'Unioffre Emploi.
//!
//! La distinction clé : une [`Annonce`] est ce qu'une plateforme publie,
//! une [`Offre`] est le poste réel. Plusieurs annonces pointent vers une
//! seule offre, et c'est l'offre que l'on met en favori, surveille et à
//! laquelle on postule.

mod enums;

pub use enums::*;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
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
    /// Informations complémentaires publiées par les plateformes.
    #[serde(default)]
    pub details: DetailsOffre,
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
    /// Informations complémentaires (expérience, métier, employeur…).
    #[serde(default)]
    pub details: DetailsOffre,
}

/// Informations complémentaires d'une offre, telles que publiées par les
/// plateformes. Tous les champs sont facultatifs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetailsOffre {
    /// Numéro de l'offre chez la plateforme (affiché aux candidats).
    pub numero: Option<String>,
    /// Date de dernière mise à jour de l'annonce.
    pub mise_a_jour_le: Option<NaiveDate>,
    /// Date limite de candidature.
    pub limite_le: Option<NaiveDate>,
    /// Expérience demandée (« 2 ans », « Débutant accepté »…).
    pub experience: Option<String>,
    /// Qualification ou niveau d'études (« Cadre », « Bac+5 »…).
    pub qualification: Option<String>,
    /// Métier de référence (ex. « Développeur / Développeuse informatique »).
    pub metier: Option<String>,
    /// Code ROME du métier (ex. « M1805 »).
    pub code_rome: Option<String>,
    /// Durée du travail (« 35H/semaine », « Temps partiel »…).
    pub duree_travail: Option<String>,
    /// Salaire tel qu'affiché par la plateforme (« À négocier », « 2 100 – 2 350 € / mois »).
    pub salaire_texte: Option<String>,
    /// Durée d'un contrat à durée déterminée (« 8 mois »).
    pub duree_contrat: Option<String>,
    /// Horaires et conditions de travail (« Travail en journée »).
    pub horaires: Option<String>,
    /// Avantages (tickets restaurant, mutuelle…), un par ligne.
    pub avantages: Option<String>,
    /// Compétences demandées, une par ligne.
    pub competences: Option<String>,
    /// Lien pour postuler.
    pub url_candidature: Option<String>,
    /// Présentation de l'employeur.
    pub employeur_description: Option<String>,
    /// Site web de l'employeur.
    pub employeur_site: Option<String>,
    /// Secteur d'activité de l'employeur.
    pub employeur_secteur: Option<String>,
    /// Taille de l'entreprise (« 50 à 99 salariés »).
    pub employeur_effectif: Option<String>,
}

impl DetailsOffre {
    /// Complète les champs vides avec ceux de `autre`.
    pub fn completer(&mut self, autre: &DetailsOffre) {
        macro_rules! c {
            ($($champ:ident),+) => { $( if self.$champ.is_none() { self.$champ = autre.$champ.clone(); } )+ };
        }
        c!(
            numero,
            mise_a_jour_le,
            limite_le,
            experience,
            qualification,
            metier,
            code_rome,
            duree_travail,
            salaire_texte,
            duree_contrat,
            horaires,
            avantages,
            competences,
            url_candidature,
            employeur_description,
            employeur_site,
            employeur_secteur,
            employeur_effectif
        );
    }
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
    /// Date et heure de l'entretien prévu.
    #[serde(default)]
    pub entretien_le: Option<NaiveDateTime>,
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

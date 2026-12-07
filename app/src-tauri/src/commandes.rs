//! Commandes appelées par l'interface (`invoke`).

use crate::Etat;
use serde::{Deserialize, Serialize};
use tauri::State;
use unioffre_core::{Contrat, Id, Offre, Salaire, StatutOffre, Teletravail};
use unioffre_storage::NouvelleOffre;

/// Erreur renvoyée à l'interface sous forme de texte.
#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error(transparent)]
    Stockage(#[from] unioffre_storage::Erreur),
    #[error("{0}")]
    Autre(String),
}

impl Serialize for Erreur {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

type Resultat<T> = Result<T, Erreur>;

fn verrou(etat: &Etat) -> Resultat<std::sync::MutexGuard<'_, unioffre_storage::Db>> {
    etat.db
        .lock()
        .map_err(|_| Erreur::Autre("base verrouillée".into()))
}

#[derive(Serialize)]
pub struct InfosApp {
    version: String,
    dossier_donnees: String,
    nb_offres: i64,
}

#[tauri::command]
pub fn infos_app(app: tauri::AppHandle, etat: State<'_, Etat>) -> Resultat<InfosApp> {
    Ok(InfosApp {
        version: app.package_info().version.to_string(),
        dossier_donnees: etat.dossier_donnees.display().to_string(),
        nb_offres: verrou(&etat)?.compter_offres()?,
    })
}

#[tauri::command]
pub fn rechercher_offres(requete: String, etat: State<'_, Etat>) -> Resultat<Vec<Offre>> {
    Ok(verrou(&etat)?.rechercher_offres(&requete)?)
}

#[derive(Deserialize)]
pub struct OffreSaisie {
    intitule: String,
    employeur_nom: Option<String>,
    lieu: Option<String>,
    contrat: Option<Contrat>,
    teletravail: Option<Teletravail>,
    salaire_min: Option<u32>,
    salaire_max: Option<u32>,
    description: Option<String>,
}

#[tauri::command]
pub fn creer_offre(offre: OffreSaisie, etat: State<'_, Etat>) -> Resultat<Id> {
    let intitule = offre.intitule.trim().to_owned();
    if intitule.is_empty() {
        return Err(Erreur::Autre("l'intitulé est obligatoire".into()));
    }
    let salaire = (offre.salaire_min.is_some() || offre.salaire_max.is_some()).then_some(Salaire {
        min: offre.salaire_min,
        max: offre.salaire_max,
    });
    Ok(verrou(&etat)?.creer_offre(&NouvelleOffre {
        intitule,
        employeur_id: None,
        employeur_nom: offre.employeur_nom,
        lieu: offre.lieu,
        contrat: offre.contrat,
        teletravail: offre.teletravail,
        salaire,
        description: offre.description,
        publiee_le: None,
    })?)
}

#[tauri::command]
pub fn changer_statut(id: Id, statut: StatutOffre, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.changer_statut(id, statut)?)
}

#[tauri::command]
pub fn supprimer_offre(id: Id, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.supprimer_offre(id)?)
}

/// Sauvegarde la base à côté de l'originale (avant une mise à jour). Renvoie le chemin.
#[tauri::command]
pub fn sauvegarder_base(etat: State<'_, Etat>) -> Resultat<String> {
    let horodatage = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dossier = etat.dossier_donnees.join("sauvegardes");
    std::fs::create_dir_all(&dossier).map_err(|e| Erreur::Autre(e.to_string()))?;
    let chemin = dossier.join(format!("data-{horodatage}.db"));
    verrou(&etat)?.sauvegarder(&chemin)?;
    Ok(chemin.display().to_string())
}

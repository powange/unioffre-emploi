//! Commandes appelées par l'interface (`invoke`).

use crate::Etat;
use serde::{Deserialize, Serialize};
use tauri::State;
use unioffre_core::{
    AnnonceBrute, Contrat, Id, Salaire, StatutCandidature, StatutOffre, Teletravail,
};
use unioffre_storage::{AFaire, Bilan, CarteSuivi, NouvelleOffre, OffreVue, ResultatImport};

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

pub(crate) type Resultat<T> = Result<T, Erreur>;

pub(crate) fn verrou(etat: &Etat) -> Resultat<std::sync::MutexGuard<'_, unioffre_storage::Db>> {
    etat.db
        .lock()
        .map_err(|_| Erreur::Autre("base verrouillée".into()))
}

#[derive(Serialize)]
pub struct InfosApp {
    version: String,
    dossier_donnees: String,
    nb_offres: i64,
    /// Choses à faire aujourd'hui (relances, entretiens proches, dates limites).
    nb_a_faire: usize,
    /// Candidatures en cours (hors refusées et abandonnées).
    nb_suivies: i64,
    /// Date de la dernière sauvegarde automatique.
    derniere_sauvegarde: Option<String>,
}

#[tauri::command]
pub async fn infos_app(app: tauri::AppHandle, etat: State<'_, Etat>) -> Resultat<InfosApp> {
    let db = verrou(&etat)?;
    Ok(InfosApp {
        version: app.package_info().version.to_string(),
        dossier_donnees: etat.dossier_donnees.display().to_string(),
        nb_offres: db.compter_offres()?,
        nb_a_faire: db.a_faire(chrono::Local::now().date_naive())?.urgentes,
        nb_suivies: db.compter_suivies()?,
        derniere_sauvegarde: unioffre_storage::sauvegardes(
            &etat.dossier_donnees.join(crate::DOSSIER_SAUVEGARDES),
        )
        .last()
        .and_then(|p| {
            p.file_stem()?
                .to_str()?
                .strip_prefix("data-")
                .map(str::to_owned)
        }),
    })
}

#[tauri::command]
pub async fn rechercher_offres(requete: String, etat: State<'_, Etat>) -> Resultat<Vec<OffreVue>> {
    Ok(verrou(&etat)?.rechercher_vues(&requete)?)
}

/// Résultat de l'analyse d'un lien : l'annonce lue (à vérifier par
/// l'utilisateur), ou la raison pour laquelle la page n'a pas pu être lue.
#[derive(Serialize)]
#[serde(tag = "etat", rename_all = "snake_case")]
pub enum Analyse {
    Lue {
        annonce: AnnonceBrute,
        /// Offre déjà présente dans la base pour ce lien.
        deja_importee: Option<Id>,
    },
    Illisible {
        raison: String,
        annonce: AnnonceBrute,
    },
}

/// Lit une page d'offre, à la demande de l'utilisateur et une seule fois.
#[tauri::command]
pub async fn analyser_url(url: String, etat: State<'_, Etat>) -> Resultat<Analyse> {
    let url = url.trim().to_owned();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(Erreur::Autre("le lien doit commencer par https://".into()));
    }
    // Annonce minimale (source, identifiant, lien) pour le repli « coller le texte ».
    let minimale = unioffre_sources::texte::analyser("", Some(&url));
    if let Some(id) = verrou(&etat)?.offre_de_l_annonce(&minimale)? {
        return Ok(Analyse::Lue {
            annonce: minimale,
            deja_importee: Some(id),
        });
    }
    let page = match telecharger(&url).await {
        Ok(page) => page,
        Err(raison) => {
            return Ok(Analyse::Illisible {
                raison,
                annonce: minimale,
            });
        }
    };
    match unioffre_sources::analyser_page(&page, &url) {
        Some(annonce) if !annonce.intitule.trim().is_empty() => {
            let deja_importee = verrou(&etat)?.offre_de_l_annonce(&annonce)?;
            Ok(Analyse::Lue {
                annonce,
                deja_importee,
            })
        }
        _ => Ok(Analyse::Illisible {
            raison: "la page ne contient pas d'offre lisible (connexion requise ?)".into(),
            annonce: minimale,
        }),
    }
}

pub(crate) async fn telecharger(url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) UnioffreEmploi/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let reponse = client
        .get(url)
        .header("Accept-Language", "fr-FR,fr;q=0.9")
        .send()
        .await
        .map_err(|e| format!("page injoignable : {e}"))?;
    let statut = reponse.status();
    if !statut.is_success() {
        return Err(match statut.as_u16() {
            401 | 403 | 429 | 999 => {
                format!("le site refuse la lecture automatique (code {statut})")
            }
            404 | 410 => "l'offre n'existe plus (page introuvable)".into(),
            _ => format!("le site a répondu {statut}"),
        });
    }
    reponse.text().await.map_err(|e| e.to_string())
}

/// Analyse un texte d'offre collé par l'utilisateur.
#[tauri::command]
pub async fn analyser_texte(texte: String, url: Option<String>) -> AnnonceBrute {
    unioffre_sources::texte::analyser(&texte, url.as_deref())
}

/// Enregistre l'annonce vérifiée par l'utilisateur.
#[tauri::command]
pub async fn importer_annonce(
    annonce: AnnonceBrute,
    etat: State<'_, Etat>,
) -> Resultat<ResultatImport> {
    if annonce.intitule.trim().is_empty() {
        return Err(Erreur::Autre("l'intitulé est obligatoire".into()));
    }
    Ok(verrou(&etat)?.importer_annonce(&annonce)?)
}

/// Offre prête à modifier.
#[tauri::command]
pub async fn lire_offre(id: Id, etat: State<'_, Etat>) -> Resultat<OffreVue> {
    verrou(&etat)?
        .offre_vue(id)?
        .ok_or_else(|| Erreur::Autre(format!("offre {id} introuvable")))
}

/// Remplace le contenu d'une offre par celui revu dans le formulaire
/// (le statut, la note et les candidatures sont conservés).
#[tauri::command]
pub async fn modifier_offre(id: Id, annonce: AnnonceBrute, etat: State<'_, Etat>) -> Resultat<()> {
    if annonce.intitule.trim().is_empty() {
        return Err(Erreur::Autre("l'intitulé est obligatoire".into()));
    }
    Ok(verrou(&etat)?.modifier_offre(id, &annonce)?)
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
pub async fn creer_offre(offre: OffreSaisie, etat: State<'_, Etat>) -> Resultat<Id> {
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
        details: Default::default(),
    })?)
}

#[tauri::command]
pub async fn changer_statut(id: Id, statut: StatutOffre, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.changer_statut(id, statut)?)
}

/// Réunit deux offres qui sont la même offre publiée sur plusieurs plateformes.
#[tauri::command]
pub async fn fusionner_offres(gardee: Id, absorbee: Id, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.fusionner_offres(gardee, absorbee)?)
}

/// Repasse les offres enregistrées au rapprochement ; renvoie le nombre de
/// nouvelles ressemblances proposées.
#[tauri::command]
pub async fn chercher_doublons(etat: State<'_, Etat>) -> Resultat<usize> {
    Ok(verrou(&etat)?.chercher_doublons()?)
}

/// « Ce sont deux offres différentes » : la ressemblance n'est plus proposée.
#[tauri::command]
pub async fn ignorer_semblable(
    offre_id: Id,
    semblable_id: Id,
    etat: State<'_, Etat>,
) -> Resultat<()> {
    Ok(verrou(&etat)?.ignorer_semblable(offre_id, semblable_id)?)
}

/// Sépare une annonce rattachée à tort : elle devient une offre à part.
#[tauri::command]
pub async fn separer_annonce(annonce_id: Id, etat: State<'_, Etat>) -> Resultat<Id> {
    Ok(verrou(&etat)?.separer_annonce(annonce_id)?)
}

#[tauri::command]
pub async fn supprimer_offre(id: Id, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.supprimer_offre(id)?)
}

/// Sauvegarde la base à côté de l'originale (avant une mise à jour). Renvoie le chemin.
#[tauri::command]
pub async fn sauvegarder_base(etat: State<'_, Etat>) -> Resultat<String> {
    let horodatage = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dossier = etat.dossier_donnees.join(crate::DOSSIER_SAUVEGARDES);
    std::fs::create_dir_all(&dossier).map_err(|e| Erreur::Autre(e.to_string()))?;
    let chemin = dossier.join(format!("data-{horodatage}.db"));
    verrou(&etat)?.sauvegarder(&chemin)?;
    Ok(chemin.display().to_string())
}

#[tauri::command]
pub async fn lire_reglages(etat: State<'_, Etat>) -> Resultat<crate::reglages::Reglages> {
    Ok(crate::reglages::Reglages::lire(&etat.dossier_donnees))
}

#[tauri::command]
pub async fn ecrire_reglages(
    reglages: crate::reglages::Reglages,
    etat: State<'_, Etat>,
) -> Resultat<()> {
    reglages
        .ecrire(&etat.dossier_donnees)
        .map_err(|e| Erreur::Autre(e.to_string()))
}

/// Cartes du tableau de suivi des candidatures.
#[tauri::command]
pub async fn cartes_suivi(etat: State<'_, Etat>) -> Resultat<Vec<CarteSuivi>> {
    Ok(verrou(&etat)?.cartes_suivi()?)
}

/// Ajoute une offre au suivi (colonne « À postuler »).
#[tauri::command]
pub async fn suivre_offre(offre_id: Id, etat: State<'_, Etat>) -> Resultat<Id> {
    Ok(verrou(&etat)?.suivre_offre(offre_id)?)
}

#[tauri::command]
pub async fn deplacer_candidature(
    id: Id,
    statut: StatutCandidature,
    etat: State<'_, Etat>,
) -> Resultat<()> {
    Ok(verrou(&etat)?.deplacer_candidature(id, statut)?)
}

#[tauri::command]
pub async fn completer_candidature(
    id: Id,
    postulee_le: Option<chrono::NaiveDate>,
    canal: Option<String>,
    note: Option<String>,
    entretien_le: Option<chrono::NaiveDateTime>,
    etat: State<'_, Etat>,
) -> Resultat<()> {
    let propre = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    Ok(verrou(&etat)?.completer_candidature(
        id,
        postulee_le,
        propre(canal).as_deref(),
        propre(note).as_deref(),
        entretien_le,
    )?)
}

/// Note une relance faite aujourd'hui (la carte passe en « Relancée »).
#[tauri::command]
pub async fn noter_relance(id: Id, etat: State<'_, Etat>) -> Resultat<()> {
    let aujourdhui = chrono::Local::now().date_naive();
    Ok(verrou(&etat)?.noter_relance(id, aujourdhui)?)
}

/// Bilan des candidatures (tableau de bord).
#[tauri::command]
pub async fn bilan(etat: State<'_, Etat>) -> Resultat<Bilan> {
    let aujourdhui = chrono::Local::now().date_naive();
    Ok(verrou(&etat)?.bilan(aujourdhui)?)
}

/// Liste « À faire aujourd'hui ».
#[tauri::command]
pub async fn a_faire(etat: State<'_, Etat>) -> Resultat<AFaire> {
    let aujourdhui = chrono::Local::now().date_naive();
    Ok(verrou(&etat)?.a_faire(aujourdhui)?)
}

/// Retire l'offre du suivi ; l'offre reste dans « Mes offres ».
#[tauri::command]
pub async fn retirer_du_suivi(id: Id, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.retirer_du_suivi(id)?)
}

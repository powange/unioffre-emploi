//! Commandes de la bibliothèque de documents (CV, lettres) et de l'export
//! des candidatures. Les fichiers sont copiés dans `documents/` du dossier
//! de données ; chaque version garde son propre fichier.

use crate::Etat;
use crate::commandes::{Erreur, Resultat, verrou};
use base64::Engine;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use unioffre_core::{Id, NatureDocument};
use unioffre_storage::{DocumentVue, PieceJointe};

/// Taille maximale d'un document importé.
const TAILLE_MAX: usize = 20 * 1024 * 1024;

fn autre(e: impl std::fmt::Display) -> Erreur {
    Erreur::Autre(e.to_string())
}

fn dossier_documents(etat: &Etat) -> PathBuf {
    etat.dossier_donnees.join("documents")
}

/// Nom de fichier sans caractère interdit sous Windows, préfixé de l'horodatage.
fn nom_stocke(nom: &str) -> String {
    let propre: String = nom
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let propre = propre.trim().trim_matches('.');
    let propre = if propre.is_empty() {
        "document"
    } else {
        propre
    };
    let propre: String = propre
        .chars()
        .rev()
        .take(80)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{}-{propre}", chrono::Local::now().format("%Y%m%d-%H%M%S"))
}

/// Écrit le contenu (base64) dans `documents/` et renvoie le chemin relatif.
fn enregistrer_fichier(etat: &Etat, nom: &str, contenu: &str) -> Resultat<String> {
    let octets = base64::engine::general_purpose::STANDARD
        .decode(contenu)
        .map_err(|_| autre("fichier illisible"))?;
    if octets.len() > TAILLE_MAX {
        return Err(autre("fichier trop volumineux (20 Mo au plus)"));
    }
    let dossier = dossier_documents(etat);
    std::fs::create_dir_all(&dossier).map_err(autre)?;
    let relatif = nom_stocke(nom);
    std::fs::write(dossier.join(&relatif), octets).map_err(autre)?;
    Ok(relatif)
}

#[tauri::command]
pub async fn documents(etat: State<'_, Etat>) -> Resultat<Vec<DocumentVue>> {
    Ok(verrou(&etat)?.documents()?)
}

/// Ajoute un fichier (`nom_fichier` + `contenu` en base64) ou un CV en ligne (`url`).
#[tauri::command]
pub async fn ajouter_document(
    nature: NatureDocument,
    titre: String,
    nom_fichier: Option<String>,
    contenu: Option<String>,
    url: Option<String>,
    etat: State<'_, Etat>,
) -> Resultat<Id> {
    let titre = titre.trim();
    if titre.is_empty() {
        return Err(autre("donnez un titre au document"));
    }
    let emplacement = match (nature, url, nom_fichier, contenu) {
        (NatureDocument::CvEnLigne, Some(url), _, _) => {
            let url = url.trim().to_owned();
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                return Err(autre("le lien doit commencer par https://"));
            }
            url
        }
        (NatureDocument::CvEnLigne, None, _, _) => return Err(autre("indiquez le lien du CV")),
        (_, _, Some(nom), Some(contenu)) => enregistrer_fichier(&etat, &nom, &contenu)?,
        _ => return Err(autre("choisissez un fichier")),
    };
    Ok(verrou(&etat)?.ajouter_document(nature, titre, &emplacement)?)
}

/// Remplace le fichier d'un document par une nouvelle version (l'ancienne est gardée).
#[tauri::command]
pub async fn nouvelle_version_document(
    id: Id,
    nom_fichier: String,
    contenu: String,
    etat: State<'_, Etat>,
) -> Resultat<u32> {
    let relatif = enregistrer_fichier(&etat, &nom_fichier, &contenu)?;
    Ok(verrou(&etat)?.nouvelle_version(id, &relatif)?)
}

#[tauri::command]
pub async fn renommer_document(id: Id, titre: String, etat: State<'_, Etat>) -> Resultat<()> {
    Ok(verrou(&etat)?.renommer_document(id, &titre)?)
}

#[tauri::command]
pub async fn supprimer_document(id: Id, etat: State<'_, Etat>) -> Resultat<()> {
    let db = verrou(&etat)?;
    let doc = db.document(id)?;
    db.supprimer_document(id)?;
    if let Some(d) = doc.filter(|d| d.nature != NatureDocument::CvEnLigne) {
        let _ = std::fs::remove_file(dossier_documents(&etat).join(d.emplacement));
    }
    Ok(())
}

/// Ouvre le document avec l'application par défaut (ou le CV en ligne dans le navigateur).
#[tauri::command]
pub async fn ouvrir_document(id: Id, app: AppHandle, etat: State<'_, Etat>) -> Resultat<()> {
    let doc = verrou(&etat)?
        .document(id)?
        .ok_or_else(|| autre("document introuvable"))?;
    if doc.nature == NatureDocument::CvEnLigne {
        app.opener()
            .open_url(doc.emplacement, None::<&str>)
            .map_err(autre)
    } else {
        let chemin = dossier_documents(&etat).join(&doc.emplacement);
        if !chemin.exists() {
            return Err(autre(
                "le fichier n'existe plus dans le dossier des documents",
            ));
        }
        app.opener()
            .open_path(chemin.display().to_string(), None::<&str>)
            .map_err(autre)
    }
}

#[tauri::command]
pub async fn joindre_documents(
    candidature_id: Id,
    documents: Vec<Id>,
    etat: State<'_, Etat>,
) -> Resultat<()> {
    Ok(verrou(&etat)?.joindre_documents(candidature_id, &documents)?)
}

#[tauri::command]
pub async fn pieces_jointes(
    candidature_id: Id,
    etat: State<'_, Etat>,
) -> Resultat<Vec<PieceJointe>> {
    Ok(verrou(&etat)?.pieces_jointes(candidature_id)?)
}

/// Écrit toutes les candidatures en CSV dans Téléchargements et montre le fichier.
#[tauri::command]
pub async fn exporter_candidatures(app: AppHandle, etat: State<'_, Etat>) -> Resultat<String> {
    let csv = verrou(&etat)?.export_csv()?;
    let dossier = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| etat.dossier_donnees.clone());
    let chemin = dossier.join(format!(
        "candidatures-unioffre-{}.csv",
        chrono::Local::now().format("%Y-%m-%d")
    ));
    // BOM UTF-8 : Excel reconnaît les accents.
    std::fs::write(&chemin, format!("\u{feff}{csv}")).map_err(autre)?;
    let _ = app.opener().reveal_item_in_dir(&chemin);
    Ok(chemin.display().to_string())
}

//! Panneau « Recherche sur les plateformes » : le site d'une plateforme est
//! affiché dans un panneau de la fenêtre principale (webview enfant), où
//! l'utilisateur navigue lui-même. L'appli signale l'offre affichée, pour
//! l'importer d'un clic.
//!
//! La page externe n'a aucune permission Tauri : les capacités de l'appli ne
//! s'appliquent qu'à ses propres pages (aucune n'est ouverte aux URL
//! distantes). On ne lit que son adresse.

use serde::{Deserialize, Serialize};
use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl};
use unioffre_sources::plateformes::{LienRecherche, est_page_offre, liens_recherche};

const LABEL: &str = "navigateur";
const FENETRE: &str = "main";
pub const EVENEMENT: &str = "navigateur-url";

#[derive(Clone, Serialize)]
struct PageAffichee {
    url: String,
    est_offre: bool,
}

/// Emplacement du panneau dans la fenêtre, en pixels logiques (ceux du CSS).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Cadre {
    x: f64,
    y: f64,
    largeur: f64,
    hauteur: f64,
}

#[tauri::command]
pub fn liens_plateformes(mots_cles: String, lieu: String) -> Vec<LienRecherche> {
    liens_recherche(&mots_cles, &lieu)
}

fn panneau(app: &AppHandle) -> Option<Webview> {
    app.get_webview(LABEL)
}

fn placer(w: &Webview, c: Cadre) -> Result<(), String> {
    w.set_position(LogicalPosition::new(c.x, c.y))
        .and_then(|_| w.set_size(LogicalSize::new(c.largeur.max(1.0), c.hauteur.max(1.0))))
        .map_err(|e| e.to_string())
}

/// Affiche l'URL donnée dans le panneau, en le créant au besoin.
///
/// La commande doit être `async` : sous Windows, créer une webview depuis une
/// commande synchrone bloque WebView2 et la page reste blanche.
#[tauri::command]
pub async fn ouvrir_navigateur(app: AppHandle, url: String, cadre: Cadre) -> Result<(), String> {
    let cible: tauri::Url = url.parse().map_err(|e| format!("lien invalide : {e}"))?;
    if !matches!(cible.scheme(), "https" | "http") {
        return Err("seuls les liens web sont acceptés".into());
    }
    if let Some(w) = panneau(&app) {
        w.navigate(cible).map_err(|e| e.to_string())?;
        placer(&w, cadre)?;
        return w.show().map_err(|e| e.to_string());
    }
    let fenetre = app
        .get_window(FENETRE)
        .ok_or("fenêtre principale introuvable")?;
    fenetre
        .add_child(
            WebviewBuilder::new(LABEL, WebviewUrl::External(cible)),
            LogicalPosition::new(cadre.x, cadre.y),
            LogicalSize::new(cadre.largeur.max(1.0), cadre.hauteur.max(1.0)),
        )
        .map_err(|e| e.to_string())?;
    suivre_adresse(app);
    Ok(())
}

/// Replace le panneau (redimensionnement, défilement) et l'affiche.
#[tauri::command]
pub async fn placer_navigateur(app: AppHandle, cadre: Cadre) -> Result<(), String> {
    let Some(w) = panneau(&app) else {
        return Ok(());
    };
    placer(&w, cadre)?;
    w.show().map_err(|e| e.to_string())
}

/// Cache le panneau sans perdre la page (changement d'écran).
#[tauri::command]
pub async fn masquer_navigateur(app: AppHandle) -> Result<(), String> {
    match panneau(&app) {
        Some(w) => w.hide().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Ferme le panneau.
#[tauri::command]
pub async fn fermer_navigateur(app: AppHandle) -> Result<(), String> {
    match panneau(&app) {
        Some(w) => w.close().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Revient à la page précédente du panneau.
#[tauri::command]
pub async fn precedent_navigateur(app: AppHandle) -> Result<(), String> {
    match panneau(&app) {
        Some(w) => w.eval("history.back()").map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Surveille l'adresse affichée (y compris les changements faits par le
/// JavaScript des sites, qui ne déclenchent pas de navigation) et prévient
/// l'interface à chaque changement.
fn suivre_adresse(app: AppHandle) {
    std::thread::spawn(move || {
        let mut derniere = String::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let Some(w) = panneau(&app) else {
                let _ = app.emit(EVENEMENT, None::<PageAffichee>);
                break;
            };
            let Ok(url) = w.url() else { continue };
            let url = url.to_string();
            if url != derniere {
                derniere = url.clone();
                let est_offre = est_page_offre(&url);
                let _ = app.emit(EVENEMENT, Some(PageAffichee { url, est_offre }));
            }
        }
    });
}

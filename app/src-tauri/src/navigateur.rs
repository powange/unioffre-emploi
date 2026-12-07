//! Fenêtre « Recherche sur les plateformes » : affiche le site d'une
//! plateforme (l'utilisateur y navigue lui-même) et signale à la fenêtre
//! principale l'offre affichée, pour l'importer d'un clic.
//!
//! Cette fenêtre n'a aucune permission Tauri : la page externe ne peut pas
//! appeler l'appli. On ne lit que son adresse.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use unioffre_sources::plateformes::{LienRecherche, est_page_offre, liens_recherche};

const LABEL: &str = "navigateur";
pub const EVENEMENT: &str = "navigateur-url";

#[derive(Clone, Serialize)]
struct PageAffichee {
    url: String,
    est_offre: bool,
}

#[tauri::command]
pub fn liens_plateformes(mots_cles: String, lieu: String) -> Vec<LienRecherche> {
    liens_recherche(&mots_cles, &lieu)
}

/// Ouvre (ou réutilise) la fenêtre de recherche sur l'URL donnée.
///
/// La commande doit être `async` : sous Windows, créer une fenêtre depuis une
/// commande synchrone bloque WebView2 et la fenêtre reste blanche.
#[tauri::command]
pub async fn ouvrir_navigateur(app: AppHandle, url: String) -> Result<(), String> {
    let cible: tauri::Url = url.parse().map_err(|e| format!("lien invalide : {e}"))?;
    if !matches!(cible.scheme(), "https" | "http") {
        return Err("seuls les liens web sont acceptés".into());
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        w.navigate(cible).map_err(|e| e.to_string())?;
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::External(cible))
        .title("Unioffre Emploi – Recherche sur les plateformes")
        .inner_size(1180.0, 860.0)
        .min_inner_size(720.0, 500.0)
        .build()
        .map_err(|e| e.to_string())?;
    suivre_adresse(app);
    Ok(())
}

/// Surveille l'adresse affichée (y compris les changements faits par le
/// JavaScript des sites, qui ne déclenchent pas de navigation) et prévient
/// l'interface à chaque changement.
fn suivre_adresse(app: AppHandle) {
    std::thread::spawn(move || {
        let mut derniere = String::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let Some(w) = app.get_webview_window(LABEL) else {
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

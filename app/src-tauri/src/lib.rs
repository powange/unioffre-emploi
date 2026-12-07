//! Coquille Tauri d'Unioffre Emploi : assemble les crates métier et expose
//! des commandes à l'interface.

mod commandes;

use std::sync::Mutex;
use tauri::Manager;
use unioffre_storage::Db;

/// État partagé : la base locale.
pub struct Etat {
    pub db: Mutex<Db>,
    pub dossier_donnees: std::path::PathBuf,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Une seule fenêtre : relancer l'appli remet la fenêtre existante au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log_level())
                .max_file_size(2_000_000)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dossier = app.path().app_data_dir()?;
            std::fs::create_dir_all(dossier.join("documents"))?;
            let db = Db::ouvrir(&dossier.join("data.db"))?;
            app.manage(Etat {
                db: Mutex::new(db),
                dossier_donnees: dossier,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commandes::infos_app,
            commandes::rechercher_offres,
            commandes::analyser_url,
            commandes::analyser_texte,
            commandes::importer_annonce,
            commandes::creer_offre,
            commandes::changer_statut,
            commandes::supprimer_offre,
            commandes::sauvegarder_base,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'Unioffre Emploi");
}

fn log_level() -> tauri_plugin_log::log::LevelFilter {
    if cfg!(debug_assertions) {
        tauri_plugin_log::log::LevelFilter::Debug
    } else {
        tauri_plugin_log::log::LevelFilter::Info
    }
}

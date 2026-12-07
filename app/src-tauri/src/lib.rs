//! Coquille Tauri d'Unioffre Emploi : assemble les crates métier et expose
//! des commandes à l'interface.

mod api_offres;
mod cles;
mod commandes;
mod documents;
mod liens;
mod logos;
mod navigateur;
mod reglages;

use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use unioffre_storage::Db;

/// Argument passé par l'entrée de démarrage automatique de Windows.
pub const ARG_DEMARRAGE_AUTO: &str = "--demarrage-auto";
/// Sous-dossier des sauvegardes (manuelles et quotidiennes).
pub const DOSSIER_SAUVEGARDES: &str = "sauvegardes";

/// État partagé : la base locale.
pub struct Etat {
    pub db: Mutex<Db>,
    pub dossier_donnees: std::path::PathBuf,
}

/// Affiche la fenêtre principale et la met au premier plan.
pub fn afficher(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Une seule instance : relancer l'appli remet la fenêtre existante au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            afficher(app)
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
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([ARG_DEMARRAGE_AUTO])
                .build(),
        )
        .setup(|app| {
            let dossier = app.path().app_data_dir()?;
            std::fs::create_dir_all(dossier.join("documents"))?;
            let db = Db::ouvrir(&dossier.join("data.db"))?;
            // Une sauvegarde par jour, les 7 dernières sont gardées.
            match db.sauvegarde_quotidienne(
                &dossier.join(DOSSIER_SAUVEGARDES),
                chrono::Local::now().date_naive(),
            ) {
                Ok(Some(chemin)) => log::info!("sauvegarde quotidienne : {}", chemin.display()),
                Ok(None) => {}
                Err(e) => log::warn!("sauvegarde quotidienne impossible : {e}"),
            }
            let reglages = reglages::Reglages::lire(&dossier);
            app.manage(Etat {
                db: Mutex::new(db),
                dossier_donnees: dossier,
            });

            creer_icone_notification(app.handle())?;

            // La fenêtre est créée cachée : on l'affiche, sauf lancement
            // automatique avec l'option « démarrer réduit ».
            let auto = std::env::args().any(|a| a == ARG_DEMARRAGE_AUTO);
            if !(auto && reglages.demarrer_reduit) {
                afficher(app.handle());
            }
            Ok(())
        })
        // Fermer la fenêtre principale quitte l'appli, même si la fenêtre de recherche est ouverte.
        .on_window_event(|w, event| {
            if w.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                w.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commandes::infos_app,
            commandes::rechercher_offres,
            commandes::analyser_url,
            commandes::analyser_texte,
            commandes::importer_annonce,
            commandes::lire_offre,
            commandes::modifier_offre,
            commandes::creer_offre,
            commandes::changer_statut,
            commandes::supprimer_offre,
            commandes::fusionner_offres,
            commandes::ignorer_semblable,
            commandes::chercher_doublons,
            commandes::separer_annonce,
            commandes::cartes_suivi,
            commandes::suivre_offre,
            commandes::deplacer_candidature,
            commandes::completer_candidature,
            commandes::retirer_du_suivi,
            commandes::noter_relance,
            commandes::a_faire,
            commandes::bilan,
            documents::documents,
            documents::ajouter_document,
            documents::nouvelle_version_document,
            documents::renommer_document,
            documents::supprimer_document,
            documents::ouvrir_document,
            documents::joindre_documents,
            documents::pieces_jointes,
            documents::exporter_candidatures,
            api_offres::chercher_api,
            api_offres::fiche_entreprise,
            commandes::sauvegarder_base,
            commandes::lire_reglages,
            commandes::ecrire_reglages,
            liens::liens_plateformes,
            navigateur::ouvrir_navigateur,
            navigateur::placer_navigateur,
            navigateur::masquer_navigateur,
            navigateur::fermer_navigateur,
            navigateur::precedent_navigateur,
            navigateur::effacer_donnees_navigation,
            navigateur::importer_page_affichee,
            logos::logo_plateforme,
            cles::etat_cles,
            cles::enregistrer_cle,
            cles::tester_cle,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'Unioffre Emploi");
}

/// Icône dans la zone de notification : clic pour ouvrir, menu Ouvrir / Quitter.
fn creer_icone_notification(app: &AppHandle) -> tauri::Result<()> {
    let ouvrir = MenuItem::with_id(app, "ouvrir", "Ouvrir Unioffre Emploi", true, None::<&str>)?;
    let quitter = MenuItem::with_id(app, "quitter", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&ouvrir, &quitter])?;
    let mut icone = TrayIconBuilder::with_id("principale")
        .tooltip("Unioffre Emploi")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "ouvrir" => afficher(app),
            "quitter" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icone, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                afficher(icone.app_handle());
            }
        });
    if let Some(image) = app.default_window_icon() {
        icone = icone.icon(image.clone());
    }
    icone.build(app)?;
    Ok(())
}

fn log_level() -> tauri_plugin_log::log::LevelFilter {
    if cfg!(debug_assertions) {
        tauri_plugin_log::log::LevelFilter::Debug
    } else {
        tauri_plugin_log::log::LevelFilter::Info
    }
}

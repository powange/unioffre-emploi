//! Logos des plateformes, téléchargés une fois puis gardés en cache dans le
//! dossier de données (`logos/<code>.txt`, sous forme d'URL `data:`).

use base64::Engine;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use unioffre_core::Source;
use unioffre_sources::icones;

const TAILLE_MAX: usize = 256 * 1024;

fn fichier_cache(app: &AppHandle, source: Source) -> Option<PathBuf> {
    let dossier = app.path().app_data_dir().ok()?.join("logos");
    std::fs::create_dir_all(&dossier).ok()?;
    Some(dossier.join(format!("{}.txt", source.code())))
}

/// Logo de la plateforme en URL `data:` ; `None` s'il est introuvable
/// (l'interface affiche alors l'initiale de la plateforme).
#[tauri::command]
pub async fn logo_plateforme(app: AppHandle, source: Source) -> Option<String> {
    let cache = fichier_cache(&app, source);
    if let Some(texte) = cache.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) {
        return Some(texte);
    }
    let logo = telecharger_logo(source).await?;
    if let Some(f) = cache {
        let _ = std::fs::write(f, &logo);
    }
    Some(logo)
}

async fn telecharger_logo(source: Source) -> Option<String> {
    let accueil = url::Url::parse(icones::accueil(source)?).ok()?;
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) UnioffreEmploi/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .ok()?;
    let html = match client.get(accueil.as_str()).send().await {
        Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
        _ => String::new(),
    };
    for lien in icones::liens_icone(&html, &accueil) {
        let Ok(r) = client.get(lien.as_str()).send().await else {
            continue;
        };
        if !r.status().is_success() {
            continue;
        }
        let ct = r
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let Some(mime) = icones::type_mime(ct.as_deref(), &lien) else {
            continue;
        };
        let Ok(octets) = r.bytes().await else {
            continue;
        };
        if octets.is_empty() || octets.len() > TAILLE_MAX {
            continue;
        }
        let b64 = base64::engine::general_purpose::STANDARD.encode(&octets);
        return Some(format!("data:{mime};base64,{b64}"));
    }
    None
}

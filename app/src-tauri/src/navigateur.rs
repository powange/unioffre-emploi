//! Panneau « Recherche sur les plateformes » : le site d'une plateforme est
//! affiché dans un panneau de la fenêtre principale (webview enfant), où
//! l'utilisateur navigue lui-même. L'appli signale l'offre affichée, pour
//! l'importer d'un clic.
//!
//! La page externe n'a aucune permission Tauri : les capacités de l'appli ne
//! s'appliquent qu'à ses propres pages (aucune n'est ouverte aux URL
//! distantes). On ne lit que son adresse.

use crate::reglages::Reglages;
use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::webview::{Cookie, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl};
use unioffre_core::Source;
use unioffre_sources::affichee::{self, PageAffichee as OffreAffichee};
use unioffre_sources::plateformes::est_page_offre;

const LABEL: &str = "navigateur";
const FENETRE: &str = "main";
pub const EVENEMENT: &str = "navigateur-url";
/// Offre enregistrée d'un clic depuis le panneau.
const EVT_IMPORTEE: &str = "offre-importee";
/// Offre à compléter dans le formulaire (page illisible).
const EVT_A_VERIFIER: &str = "offre-a-verifier";
/// Adresse (jamais chargée) par laquelle le script du panneau transmet une offre.
const HOTE_ENVOI: &str = "unioffre-import.invalid";
/// Boutons « Importer » posés sur les offres des pages du panneau.
const SCRIPT: &str = include_str!("injecte.js");

/// Ouvertures et fermetures du panneau, une à la fois : deux demandes
/// rapprochées (double clic, fermeture puis réouverture) créaient sinon deux
/// webviews du même nom (« a webview with label `navigateur` already exists »).
static VERROU: std::sync::LazyLock<tauri::async_runtime::Mutex<()>> =
    std::sync::LazyLock::new(|| tauri::async_runtime::Mutex::new(()));
/// Numéro du panneau courant : le suivi d'adresse d'un panneau fermé s'arrête.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Profil WebView2 propre au panneau : ses cookies et données de sites sont
/// conservés d'un lancement à l'autre, à part de ceux de l'interface.
const PROFIL: [u8; 16] = *b"unioffre-panneau";

/// Durée de vie donnée aux cookies de session pour rester connecté.
const DUREE_CONNEXION: time::Duration = time::Duration::days(30);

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
    let _verrou = VERROU.lock().await;
    if let Some(w) = panneau(&app) {
        return reutiliser(&w, cible, cadre);
    }
    let fenetre = app
        .get_window(FENETRE)
        .ok_or("fenêtre principale introuvable")?;
    let cree = fenetre.add_child(
        WebviewBuilder::new(LABEL, WebviewUrl::External(cible.clone()))
            .profile_identifier(PROFIL)
            .initialization_script(SCRIPT)
            .on_navigation({
                let app = app.clone();
                move |url| intercepter(&app, url)
            }),
        LogicalPosition::new(cadre.x, cadre.y),
        LogicalSize::new(cadre.largeur.max(1.0), cadre.hauteur.max(1.0)),
    );
    match cree {
        Ok(_) => {
            suivre_adresse(app);
            Ok(())
        }
        // Le panneau existe déjà (créé entre-temps) : on le réutilise.
        Err(e) => match panneau(&app) {
            Some(w) => reutiliser(&w, cible, cadre),
            None => Err(e.to_string()),
        },
    }
}

fn reutiliser(w: &Webview, cible: tauri::Url, cadre: Cadre) -> Result<(), String> {
    w.navigate(cible).map_err(|e| e.to_string())?;
    placer(w, cadre)?;
    w.show().map_err(|e| e.to_string())
}

/// Attend que le panneau fermé ait disparu (la fermeture est différée), pour
/// qu'une réouverture immédiate crée bien un nouveau panneau.
async fn attendre_disparition(app: &AppHandle) {
    for _ in 0..40 {
        if panneau(app).is_none() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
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

/// Ferme le panneau (les connexions sont gardées au préalable).
#[tauri::command]
pub async fn fermer_navigateur(app: AppHandle) -> Result<(), String> {
    let _verrou = VERROU.lock().await;
    let Some(w) = panneau(&app) else {
        return Ok(());
    };
    garder_connexions(&app, &w);
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    w.close().map_err(|e| e.to_string())?;
    attendre_disparition(&app).await;
    Ok(())
}

/// Efface cookies, connexions et données de sites du panneau.
#[tauri::command]
pub async fn effacer_donnees_navigation(app: AppHandle) -> Result<(), String> {
    if let Some(w) = panneau(&app) {
        return w.clear_all_browsing_data().map_err(|e| e.to_string());
    }
    effacer_profil(&app).await
}

#[cfg(any(windows, target_vendor = "apple"))]
async fn effacer_profil(app: &AppHandle) -> Result<(), String> {
    match app.remove_profile(PROFIL).await {
        Ok(()) => Ok(()),
        // Profil jamais créé : rien à effacer.
        Err(e)
            if !app
                .fetch_profile_identifiers()
                .await
                .is_ok_and(|p| p.contains(&PROFIL)) =>
        {
            log::debug!("profil du panneau absent : {e}");
            Ok(())
        }
        Err(e) => Err(format!(
            "effacement impossible pour l'instant, réessayez : {e}"
        )),
    }
}

#[cfg(not(any(windows, target_vendor = "apple")))]
async fn effacer_profil(_app: &AppHandle) -> Result<(), String> {
    Err("ouvrez d'abord une plateforme dans le panneau, puis réessayez".into())
}

/// Rend durables les cookies « de session » du panneau, que WebView2 oublie
/// à la fermeture de l'appli : c'est ce qui déconnecte des plateformes qui
/// n'utilisent que ce type de cookie. Ils restent gérés (et chiffrés) par
/// WebView2 ; on ne les copie nulle part.
fn garder_connexions(app: &AppHandle, w: &Webview) {
    let Some(dossier) = app
        .try_state::<crate::Etat>()
        .map(|e| e.dossier_donnees.clone())
    else {
        return;
    };
    if !Reglages::lire(&dossier).rester_connecte {
        return;
    }
    let Ok(cookies) = w.cookies() else { return };
    for c in cookies.into_iter().filter(est_de_session) {
        let mut durable = c.clone();
        durable.set_max_age(DUREE_CONNEXION);
        let _ = w.set_cookie(durable);
    }
}

fn est_de_session(c: &Cookie<'_>) -> bool {
    c.expires().is_none_or(|e| e.is_session())
}

/// Importe l'offre affichée dans le panneau (bouton de la barre du panneau).
#[tauri::command]
pub async fn importer_page_affichee(app: AppHandle) -> Result<(), String> {
    match panneau(&app) {
        Some(w) => w
            .eval("window.__unioffre && window.__unioffre.importerPage()")
            .map_err(|e| e.to_string()),
        None => Err("aucune page ouverte".into()),
    }
}

#[derive(Deserialize)]
struct Envoi {
    #[serde(flatten)]
    page: OffreAffichee,
    cle: String,
}

#[derive(Clone, Serialize)]
struct Importee {
    offre_id: unioffre_core::Id,
    intitule: String,
    employeur: Option<String>,
    deja_importee: bool,
    /// Offre déjà importée, complétée avec la fiche détaillée.
    completee: bool,
    /// Ajoutée à une offre déjà importée depuis une autre plateforme.
    rattachee: bool,
    /// Plateformes d'où l'offre avait déjà été importée.
    autres_sources: Vec<Source>,
    /// Offre enregistrée qui semble identique (à confirmer dans l'appli).
    semblable: Option<unioffre_core::Id>,
}

/// Navigation demandée par le panneau : les envois du bouton « Importer »
/// sont traités puis annulés (la page ne change pas), le reste passe.
fn intercepter(app: &AppHandle, url: &tauri::Url) -> bool {
    if url.host_str() != Some(HOTE_ENVOI) {
        return true;
    }
    if let Some(d) = url
        .query_pairs()
        .find(|(k, _)| k == "d")
        .map(|(_, v)| v.into_owned())
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { importer_envoi(app, d).await });
    }
    false
}

async fn importer_envoi(app: AppHandle, donnees: String) {
    let Some(envoi) = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(donnees.trim_end_matches('='))
        .ok()
        .and_then(|o| serde_json::from_slice::<Envoi>(&o).ok())
    else {
        return;
    };
    // N'accepte que les envois d'une page de plateforme, pour une offre de plateforme.
    let page_ok = panneau(&app)
        .and_then(|w| w.url().ok())
        .is_some_and(|u| affichee::plateforme_connue(u.as_str()));
    if !page_ok || !affichee::plateforme_connue(&envoi.page.url) {
        signaler(&app, &envoi.cle, "erreur", "page non prise en charge");
        return;
    }
    let mut annonce = affichee::annonce(&envoi.page);
    // Carte de résultats : la page de l'offre (une seule, à la demande) est plus
    // complète. LinkedIn la refuse sans connexion et France Travail n'y met
    // que des métadonnées : on garde la carte.
    let source = unioffre_sources::source_depuis_url(&envoi.page.url);
    if envoi.page.carte
        && !matches!(source, Source::LinkedIn | Source::FranceTravail)
        && let Ok(html) = crate::commandes::telecharger(&envoi.page.url).await
        && let Some(a) = unioffre_sources::analyser_page(&html, &envoi.page.url)
            .filter(|a| !a.intitule.trim().is_empty())
    {
        annonce = Some(a);
    }
    let Some(annonce) = annonce else {
        let minimale = unioffre_sources::texte::analyser("", Some(&envoi.page.url));
        let _ = app.emit(EVT_A_VERIFIER, &minimale);
        signaler(
            &app,
            &envoi.cle,
            "verifier",
            "complétez l'offre dans l'appli",
        );
        return;
    };
    // Encart de la page pris pour une offre (site modifié…) : rien n'est
    // enregistré d'office, l'offre s'ouvre dans le formulaire pour vérification.
    if let Some(raison) = affichee::suspecte(&annonce) {
        log::warn!("import suspect ({raison}) : {}", envoi.page.url);
        let _ = app.emit(EVT_A_VERIFIER, &annonce);
        signaler(&app, &envoi.cle, "verifier", raison);
        return;
    }
    let resultat = app
        .try_state::<crate::Etat>()
        .ok_or_else(|| "appli en cours de démarrage".to_owned())
        .and_then(|etat| {
            let mut db = etat.db.lock().map_err(|_| "base verrouillée".to_owned())?;
            let mut r = db.importer_annonce(&annonce).map_err(|e| e.to_string())?;
            // Fiche d'offre d'une offre déjà importée depuis sa carte : on la complète.
            let completee = r.deja_importee
                && !envoi.page.carte
                && db
                    .completer_offre(r.offre_id, &annonce)
                    .map_err(|e| e.to_string())?;
            if completee {
                r.deja_importee = false;
            }
            Ok::<_, String>((r, completee))
        });
    match resultat {
        Ok((r, completee)) => {
            let _ = app.emit(
                EVT_IMPORTEE,
                Importee {
                    offre_id: r.offre_id,
                    intitule: annonce.intitule.clone(),
                    employeur: annonce.employeur_nom.clone(),
                    deja_importee: r.deja_importee,
                    completee,
                    rattachee: r.rattachee,
                    autres_sources: r.autres_sources.clone(),
                    semblable: r.semblable,
                },
            );
            let plateformes = r
                .autres_sources
                .iter()
                .map(|s| s.libelle())
                .collect::<Vec<_>>()
                .join(", ");
            let (etat, message) = if r.rattachee {
                ("ajoutee", format!("déjà importée depuis {plateformes}"))
            } else if r.deja_importee {
                ("doublon", annonce.intitule.clone())
            } else if completee {
                ("completee", annonce.intitule.clone())
            } else {
                ("ok", annonce.intitule.clone())
            };
            signaler(&app, &envoi.cle, etat, &message);
        }
        Err(e) => {
            log::warn!("import depuis le panneau : {e}");
            signaler(&app, &envoi.cle, "erreur", &e);
        }
    }
}

/// Affiche le résultat sur le bouton cliqué dans la page.
fn signaler(app: &AppHandle, cle: &str, resultat: &str, message: &str) {
    let js = format!(
        "window.__unioffre && window.__unioffre.etat({}, {}, {})",
        serde_json::Value::from(cle),
        serde_json::Value::from(resultat),
        serde_json::Value::from(message)
    );
    if let Some(w) = panneau(app) {
        let _ = w.eval(js);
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
    let generation = GENERATION.load(std::sync::atomic::Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut derniere = String::new();
        let mut tour: u32 = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(700));
            if GENERATION.load(std::sync::atomic::Ordering::SeqCst) != generation {
                break;
            }
            let Some(w) = panneau(&app) else {
                let _ = app.emit(EVENEMENT, None::<PageAffichee>);
                break;
            };
            // Toutes les ~10 s (thread à part : lire les cookies depuis une
            // commande synchrone bloquerait WebView2).
            tour = tour.wrapping_add(1);
            if tour % 15 == 0 {
                garder_connexions(&app, &w);
            }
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

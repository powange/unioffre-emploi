//! Recherche directe dans les API d'offres (France Travail, Adzuna, Jooble)
//! avec les clés de l'utilisateur : les résultats s'affichent dans l'appli,
//! sans ouvrir les sites. Un service sans clé est simplement ignoré.

use crate::Etat;
use crate::cles::{ServiceApi, client, exiger, jeton_france_travail, json, lire};
use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use unioffre_core::{AnnonceBrute, Id};
use unioffre_sources::api;

/// Nombre de résultats demandés à chaque service.
const PAR_SERVICE: usize = 30;

#[derive(Debug, Serialize)]
pub struct Trouvee {
    pub annonce: AnnonceBrute,
    /// Offre déjà présente dans « Mes offres », le cas échéant.
    pub offre_id: Option<Id>,
}

#[derive(Debug, Serialize)]
pub struct ResultatService {
    pub service: ServiceApi,
    /// Faux si les clés du service ne sont pas renseignées.
    pub configure: bool,
    pub erreur: Option<String>,
    /// Nombre total d'offres correspondantes chez le service.
    pub total: Option<u64>,
    pub annonces: Vec<Trouvee>,
}

#[derive(Clone)]
struct Criteres {
    mots: String,
    lieu: String,
    rayon: u32,
    /// Code INSEE de la commune, ou département (« 13 »).
    commune: Option<String>,
    departement: Option<String>,
}

fn configure(service: ServiceApi) -> bool {
    let champs: &[&str] = match service {
        ServiceApi::FranceTravail => &["client_id", "client_secret"],
        ServiceApi::Adzuna => &["app_id", "app_key"],
        ServiceApi::Jooble => &["cle"],
    };
    champs
        .iter()
        .all(|c| matches!(lire(service, c), Ok(Some(v)) if !v.trim().is_empty()))
}

fn convertir(liste: Option<&Value>, f: fn(&Value) -> Option<AnnonceBrute>) -> Vec<AnnonceBrute> {
    liste
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(f).collect())
        .unwrap_or_default()
}

async fn france_travail(c: &Criteres) -> Result<(Option<u64>, Vec<AnnonceBrute>), String> {
    let http = client()?;
    let jeton = jeton_france_travail(&http).await?;
    let fin = (PAR_SERVICE - 1).to_string();
    let rayon = c.rayon.to_string();
    let mut q: Vec<(&str, String)> = vec![
        ("motsCles", c.mots.clone()),
        ("range", format!("0-{fin}")),
        ("sort", "1".into()),
    ];
    if let Some(d) = &c.departement {
        q.push(("departement", d.clone()));
    } else if let Some(code) = &c.commune {
        q.push(("commune", code.clone()));
        q.push(("distance", rayon));
    }
    let r = http
        .get("https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search")
        .bearer_auth(jeton)
        .query(&q)
        .send()
        .await
        .map_err(|e| format!("France Travail injoignable : {e}"))?;
    let total = r
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit('/').next()?.parse().ok());
    // 204 : aucune offre.
    let v = json(r).await?;
    Ok((
        total,
        convertir(v.get("resultats"), api::depuis_france_travail),
    ))
}

async fn adzuna(c: &Criteres) -> Result<(Option<u64>, Vec<AnnonceBrute>), String> {
    let id = exiger(ServiceApi::Adzuna, "app_id")?;
    let cle = exiger(ServiceApi::Adzuna, "app_key")?;
    let par_page = PAR_SERVICE.to_string();
    let rayon = c.rayon.max(1).to_string();
    let mut q: Vec<(&str, &str)> = vec![
        ("app_id", id.trim()),
        ("app_key", cle.trim()),
        ("results_per_page", &par_page),
        ("what", c.mots.as_str()),
        ("sort_by", "date"),
        ("content-type", "application/json"),
    ];
    if !c.lieu.trim().is_empty() {
        q.push(("where", c.lieu.trim()));
        q.push(("distance", &rayon));
    }
    let r = client()?
        .get("https://api.adzuna.com/v1/api/jobs/fr/search/1")
        .query(&q)
        .send()
        .await
        .map_err(|e| format!("Adzuna injoignable : {e}"))?;
    let v = json(r).await?;
    Ok((
        v.get("count").and_then(Value::as_u64),
        convertir(v.get("results"), api::depuis_adzuna),
    ))
}

async fn jooble(c: &Criteres) -> Result<(Option<u64>, Vec<AnnonceBrute>), String> {
    let cle = exiger(ServiceApi::Jooble, "cle")?;
    let mut corps = serde_json::json!({
        "keywords": c.mots,
        "page": "1",
        "ResultOnPage": PAR_SERVICE.to_string(),
    });
    if !c.lieu.trim().is_empty() {
        corps["location"] = c.lieu.trim().into();
        corps["radius"] = c.rayon.to_string().into();
    }
    let r = client()?
        .post(format!("https://fr.jooble.org/api/{}", cle.trim()))
        .json(&corps)
        .send()
        .await
        .map_err(|e| format!("Jooble injoignable : {e}"))?;
    let v = json(r).await?;
    Ok((
        v.get("totalCount").and_then(Value::as_u64),
        convertir(v.get("jobs"), api::depuis_jooble),
    ))
}

/// Cherche dans les trois services en parallèle.
#[tauri::command]
pub async fn chercher_api(
    mots_cles: String,
    lieu: String,
    rayon: Option<u32>,
    app: tauri::AppHandle,
) -> Result<Vec<ResultatService>, String> {
    let mots = mots_cles.trim().to_owned();
    if mots.is_empty() {
        return Err("saisissez des mots-clés".into());
    }
    let services = [
        ServiceApi::FranceTravail,
        ServiceApi::Adzuna,
        ServiceApi::Jooble,
    ];
    let actifs: Vec<ServiceApi> = services.into_iter().filter(|s| configure(*s)).collect();

    let departement = unioffre_sources::plateformes::code_lieu_france_travail(&lieu)
        .map(|d| d.trim_end_matches('D').to_owned());
    let commune = if departement.is_none() && actifs.contains(&ServiceApi::FranceTravail) {
        crate::navigateur::commune(&lieu)
            .await
            .and_then(|c| c.get("code")?.as_str().map(str::to_owned))
    } else {
        None
    };
    let criteres = Criteres {
        mots,
        lieu,
        rayon: rayon.unwrap_or(10),
        commune,
        departement,
    };

    let taches: Vec<_> = actifs
        .iter()
        .map(|s| {
            let s = *s;
            let c = criteres.clone();
            tauri::async_runtime::spawn(async move {
                match s {
                    ServiceApi::FranceTravail => france_travail(&c).await,
                    ServiceApi::Adzuna => adzuna(&c).await,
                    ServiceApi::Jooble => jooble(&c).await,
                }
            })
        })
        .collect();
    let mut reponses = Vec::new();
    for t in taches {
        reponses.push(t.await.map_err(|e| e.to_string()).and_then(|r| r));
    }

    let etat = app.state::<Etat>();
    let db = etat.db.lock().map_err(|_| "base verrouillée".to_string())?;
    let mut sortie = Vec::new();
    for s in services {
        let Some(i) = actifs.iter().position(|a| *a == s) else {
            sortie.push(ResultatService {
                service: s,
                configure: false,
                erreur: None,
                total: None,
                annonces: Vec::new(),
            });
            continue;
        };
        let (erreur, total, annonces) = match &reponses[i] {
            Ok((total, annonces)) => (None, *total, annonces.clone()),
            Err(e) => (Some(e.clone()), None, Vec::new()),
        };
        let annonces = annonces
            .into_iter()
            .map(|annonce| Trouvee {
                offre_id: db.offre_de_l_annonce(&annonce).ok().flatten(),
                annonce,
            })
            .collect();
        sortie.push(ResultatService {
            service: s,
            configure: true,
            erreur,
            total,
            annonces,
        });
    }
    Ok(sortie)
}

/// Entreprises du registre officiel (API Recherche d'entreprises) qui
/// correspondent au nom de l'employeur : SIREN, siège, activité, effectif.
#[tauri::command]
pub async fn fiche_entreprise(nom: String) -> Result<Vec<unioffre_enrich::Entreprise>, String> {
    let nom = nom.trim();
    if nom.chars().count() < 3 {
        return Err("nom d'employeur trop court".into());
    }
    let r = client()?
        .get(unioffre_enrich::url_recherche(nom, None))
        .send()
        .await
        .map_err(|e| format!("registre des entreprises injoignable : {e}"))?;
    let v = json(r).await?;
    unioffre_enrich::lire_reponse(&v.to_string()).map_err(|e| e.to_string())
}

//! Clés d'API des services d'offres (France Travail, Adzuna, Jooble).
//!
//! Les secrets sont rangés dans le Gestionnaire d'identifiants de Windows
//! (via `keyring`), jamais dans un fichier ni renvoyés en clair à
//! l'interface : elle ne reçoit qu'un aperçu masqué.

use serde::{Deserialize, Serialize};

const SERVICE_KEYRING: &str = "fr.powange.unioffre-emploi";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceApi {
    FranceTravail,
    Adzuna,
    Jooble,
}

impl ServiceApi {
    const TOUS: [ServiceApi; 3] = [Self::FranceTravail, Self::Adzuna, Self::Jooble];

    fn code(self) -> &'static str {
        match self {
            Self::FranceTravail => "france_travail",
            Self::Adzuna => "adzuna",
            Self::Jooble => "jooble",
        }
    }

    /// Champs secrets du service : (identifiant, libellé).
    fn champs(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::FranceTravail => &[
                ("client_id", "Identifiant client"),
                ("client_secret", "Clé secrète"),
            ],
            Self::Adzuna => &[("app_id", "Application ID"), ("app_key", "Application Key")],
            Self::Jooble => &[("cle", "Clé d'API")],
        }
    }
}

fn entree(service: ServiceApi, champ: &str) -> Result<keyring::Entry, String> {
    if !service.champs().iter().any(|(c, _)| *c == champ) {
        return Err(format!("champ inconnu : {champ}"));
    }
    keyring::Entry::new(SERVICE_KEYRING, &format!("{}.{champ}", service.code()))
        .map_err(|e| format!("gestionnaire d'identifiants indisponible : {e}"))
}

fn lire(service: ServiceApi, champ: &str) -> Result<Option<String>, String> {
    match entree(service, champ)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("lecture impossible : {e}")),
    }
}

/// « ••••3f9a » : assez pour reconnaître une clé, pas pour la réutiliser.
fn apercu(v: &str) -> String {
    let fin: String = v
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if v.chars().count() <= 8 {
        "••••".into()
    } else {
        format!("••••{fin}")
    }
}

#[derive(Serialize)]
pub struct EtatChamp {
    champ: &'static str,
    libelle: &'static str,
    apercu: Option<String>,
}

#[derive(Serialize)]
pub struct EtatService {
    service: ServiceApi,
    champs: Vec<EtatChamp>,
    complet: bool,
}

/// État des clés enregistrées (aperçus masqués uniquement).
#[tauri::command]
pub async fn etat_cles() -> Result<Vec<EtatService>, String> {
    ServiceApi::TOUS
        .iter()
        .map(|&service| {
            let champs = service
                .champs()
                .iter()
                .map(|&(champ, libelle)| {
                    Ok(EtatChamp {
                        champ,
                        libelle,
                        apercu: lire(service, champ)?.as_deref().map(apercu),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let complet = champs.iter().all(|c| c.apercu.is_some());
            Ok(EtatService {
                service,
                champs,
                complet,
            })
        })
        .collect()
}

/// Enregistre une valeur ; une valeur vide supprime la clé.
#[tauri::command]
pub async fn enregistrer_cle(
    service: ServiceApi,
    champ: String,
    valeur: String,
) -> Result<(), String> {
    let e = entree(service, &champ)?;
    let valeur = valeur.trim();
    if valeur.is_empty() {
        return match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(format!("suppression impossible : {err}")),
        };
    }
    e.set_password(valeur)
        .map_err(|err| format!("enregistrement impossible : {err}"))
}

fn exiger(service: ServiceApi, champ: &str) -> Result<String, String> {
    lire(service, champ)?.ok_or_else(|| {
        let libelle = service
            .champs()
            .iter()
            .find(|(c, _)| *c == champ)
            .map_or(champ, |(_, l)| l);
        format!("« {libelle} » n'est pas renseigné")
    })
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("UnioffreEmploi/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

async fn json(r: reqwest::Response) -> Result<serde_json::Value, String> {
    let statut = r.status();
    let corps = r.text().await.map_err(|e| e.to_string())?;
    if !statut.is_success() {
        let detail: String = corps.chars().take(200).collect();
        return Err(match statut.as_u16() {
            400 | 401 | 403 => format!("clés refusées par le service ({statut}) {detail}"),
            429 => "trop de requêtes : réessayez dans une minute".into(),
            _ => format!("le service a répondu {statut} {detail}"),
        });
    }
    if corps.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(&corps).map_err(|e| format!("réponse illisible : {e}"))
}

/// Jeton France Travail (identifiants client, portée « offres d'emploi »).
pub async fn jeton_france_travail(client: &reqwest::Client) -> Result<String, String> {
    let id = exiger(ServiceApi::FranceTravail, "client_id")?;
    let secret = exiger(ServiceApi::FranceTravail, "client_secret")?;
    let mut derniere = String::new();
    // Les applications récentes n'ont que « api_offresdemploiv2 » ; les plus
    // anciennes demandent aussi « o2dsoffre ».
    for scope in ["api_offresdemploiv2 o2dsoffre", "api_offresdemploiv2"] {
        let r = client
            .post("https://entreprise.francetravail.fr/connexion/oauth2/access_token?realm=%2Fpartenaire")
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", id.as_str()),
                ("client_secret", secret.as_str()),
                ("scope", scope),
            ])
            .send()
            .await
            .map_err(|e| format!("France Travail injoignable : {e}"))?;
        match json(r).await {
            Ok(v) => {
                if let Some(j) = v.get("access_token").and_then(|t| t.as_str()) {
                    return Ok(j.to_owned());
                }
                derniere = "jeton absent de la réponse".into();
            }
            Err(e) => derniere = e,
        }
    }
    Err(format!(
        "{derniere}. Vérifiez les identifiants et que l'application est abonnée à l'API « Offres d'emploi v2 »."
    ))
}

/// Interroge le service avec une petite recherche et résume le résultat.
#[tauri::command]
pub async fn tester_cle(service: ServiceApi) -> Result<String, String> {
    let c = client()?;
    match service {
        ServiceApi::FranceTravail => {
            let jeton = jeton_france_travail(&c).await?;
            let r = c
                .get("https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search")
                .bearer_auth(jeton)
                .query(&[("motsCles", "developpeur"), ("range", "0-0")])
                .send()
                .await
                .map_err(|e| format!("API injoignable : {e}"))?;
            let total = r
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .map(str::to_owned);
            json(r).await?;
            Ok(match total {
                Some(n) => format!("Connexion réussie : {n} offres « développeur » disponibles."),
                None => "Connexion réussie.".into(),
            })
        }
        ServiceApi::Adzuna => {
            let id = exiger(service, "app_id")?;
            let cle = exiger(service, "app_key")?;
            let r = c
                .get("https://api.adzuna.com/v1/api/jobs/fr/search/1")
                .query(&[
                    ("app_id", id.as_str()),
                    ("app_key", cle.as_str()),
                    ("results_per_page", "1"),
                    ("what", "developpeur"),
                ])
                .send()
                .await
                .map_err(|e| format!("Adzuna injoignable : {e}"))?;
            let v = json(r).await?;
            Ok(resume_total(v.get("count")))
        }
        ServiceApi::Jooble => {
            let cle = exiger(service, "cle")?;
            let r = c
                .post(format!("https://fr.jooble.org/api/{cle}"))
                .json(&serde_json::json!({ "keywords": "développeur", "location": "France", "ResultOnPage": 1 }))
                .send()
                .await
                .map_err(|e| format!("Jooble injoignable : {e}"))?;
            let v = json(r).await?;
            Ok(resume_total(v.get("totalCount")))
        }
    }
}

fn resume_total(total: Option<&serde_json::Value>) -> String {
    match total.and_then(serde_json::Value::as_u64) {
        Some(n) => format!("Connexion réussie : {n} offres « développeur » disponibles."),
        None => "Connexion réussie.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apercu_masque() {
        assert_eq!(apercu("PAR_unioffre_3f9a1b2c"), "••••1b2c");
        assert_eq!(apercu("court"), "••••");
    }

    #[test]
    fn champs_connus() {
        assert!(entree(ServiceApi::Jooble, "client_secret").is_err());
        assert_eq!(ServiceApi::FranceTravail.champs().len(), 2);
    }

    #[test]
    fn total() {
        assert!(resume_total(Some(&serde_json::json!(42))).contains("42"));
        assert_eq!(resume_total(None), "Connexion réussie.");
    }
}

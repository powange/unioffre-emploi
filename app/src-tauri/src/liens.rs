//! Liens de recherche vers les plateformes (mots-clés, lieu, rayon), et
//! commune saisie retrouvée sur geo.api.gouv.fr.

use base64::Engine;
use unioffre_core::Source;
use unioffre_sources::plateformes::{LienRecherche, liens_recherche_code};

#[tauri::command]
pub async fn liens_plateformes(
    mots_cles: String,
    lieu: String,
    rayon: Option<u32>,
) -> Vec<LienRecherche> {
    let commune = commune(&lieu).await;
    let code = unioffre_sources::plateformes::code_lieu_france_travail(lieu.trim()).or_else(|| {
        commune
            .as_ref()
            .and_then(|c| c.get("code")?.as_str().map(str::to_owned))
    });
    let mut liens = liens_recherche_code(&mots_cles, &lieu, code.as_deref(), rayon);
    if !mots_cles.trim().is_empty()
        && let Some(l) = liens.iter_mut().find(|l| l.source == Source::Wttj)
    {
        l.url = lien_wttj(&mots_cles, commune.as_ref());
    }
    liens
}

/// Welcome to the Jungle n'accepte plus la recherche par lien : ses résultats
/// (`/fr/get-started/jobs-preview`) suivent les préférences du cookie
/// `wttj_signup_preferences`, que le formulaire « Trouver un job » remplit. Le
/// lien porte ces préférences dans son fragment (jamais envoyé au site) ; le
/// script du panneau les pose dans le cookie puis recharge la page.
fn lien_wttj(mots_cles: &str, commune: Option<&serde_json::Value>) -> String {
    let texte = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let lieu = match commune {
        Some(c) => {
            let ville = texte(c.get("nom"));
            let dpt = texte(c.get("departement").and_then(|d| d.get("nom")));
            let region = texte(c.get("region").and_then(|r| r.get("nom")));
            let coord = c
                .get("centre")
                .and_then(|x| x.get("coordinates"))
                .and_then(|x| x.as_array());
            let label = [ville.as_str(), dpt.as_str(), region.as_str(), "France"]
                .iter()
                .filter(|x| !x.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(", ");
            serde_json::json!({
                "city": ville, "country": "France", "country_code": "FR", "district": dpt,
                "label": label, "state": region,
                "longitude": coord.and_then(|c| c.first()).and_then(|x| x.as_f64()),
                "latitude": coord.and_then(|c| c.get(1)).and_then(|x| x.as_f64()),
            })
        }
        None => serde_json::json!({ "country": "France", "country_code": "FR", "label": "France" }),
    };
    // WTTJ refuse plus de trois niveaux d'expérience : de 1 à 10 ans.
    let prefs = serde_json::json!({
        "experienceLevels": ["one_to_three", "three_to_five", "five_to_ten"],
        "futureRole": mots_cles.trim(),
        "locations": [lieu],
    });
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(prefs.to_string());
    // Le paramètre change à chaque recherche : la page est vraiment rechargée
    // (un simple changement de fragment ne relancerait pas le script).
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!(
        "https://www.welcometothejungle.com/fr/get-started/jobs-preview?recherche={n}#unioffre-prefs={b64}"
    )
}

/// Commune saisie (nom ou code postal) trouvée sur geo.api.gouv.fr : code
/// INSEE, nom, centre, département et région. `None` pour un département.
pub(crate) async fn commune(lieu: &str) -> Option<serde_json::Value> {
    let lieu = lieu.trim();
    if lieu.is_empty() || unioffre_sources::plateformes::code_lieu_france_travail(lieu).is_some() {
        return None;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;
    let cle = if lieu.len() == 5 && lieu.chars().all(|c| c.is_ascii_digit()) {
        "codePostal"
    } else {
        "nom"
    };
    let communes: Vec<serde_json::Value> = client
        .get("https://geo.api.gouv.fr/communes")
        .query(&[
            (cle, lieu),
            ("fields", "code,nom,centre,departement,region"),
            ("boost", "population"),
            ("limit", "1"),
        ])
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    communes.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn preferences_wttj() {
        let commune = serde_json::json!({
            "code": "13055", "nom": "Marseille",
            "centre": {"type": "Point", "coordinates": [5.38107, 43.29695]},
            "departement": {"code": "13", "nom": "Bouches-du-Rhône"},
            "region": {"code": "93", "nom": "Provence-Alpes-Côte d'Azur"}
        });
        let url = lien_wttj("comptable", Some(&commune));
        assert!(url.starts_with(
            "https://www.welcometothejungle.com/fr/get-started/jobs-preview?recherche="
        ));
        let b64 = url.split("#unioffre-prefs=").nth(1).unwrap();
        let json = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(b64)
            .unwrap();
        let p: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(p["futureRole"], "comptable");
        assert_eq!(p["experienceLevels"].as_array().unwrap().len(), 3);
        let l = &p["locations"][0];
        assert_eq!(l["city"], "Marseille");
        assert_eq!(
            l["label"],
            "Marseille, Bouches-du-Rhône, Provence-Alpes-Côte d'Azur, France"
        );
        assert_eq!(l["latitude"], 43.29695);
        let sans = lien_wttj("rust", None);
        assert!(sans.contains("#unioffre-prefs="));
    }
}

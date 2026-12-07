//! Logos des plateformes : l'appli affiche l'icône du site devant son nom.
//!
//! L'icône est trouvée dans la page d'accueil de la plateforme (balises
//! `<link rel="icon">`), téléchargée une seule fois puis gardée en cache.

use scraper::{Html, Selector};
use unioffre_core::Source;
use url::Url;

/// Page d'accueil où chercher l'icône d'une plateforme.
pub fn accueil(source: Source) -> Option<&'static str> {
    Some(match source {
        Source::FranceTravail => "https://candidat.francetravail.fr/",
        Source::HelloWork => "https://www.hellowork.com/fr-fr/",
        Source::Wttj => "https://www.welcometothejungle.com/fr",
        Source::LinkedIn => "https://www.linkedin.com/",
        Source::Indeed => "https://fr.indeed.com/",
        Source::Apec => "https://www.apec.fr/",
        Source::Adzuna => "https://www.adzuna.fr/",
        Source::Jooble => "https://fr.jooble.org/",
        _ => return None,
    })
}

/// Adresses candidates de l'icône, de la plus nette à la plus sommaire :
/// icône Apple (PNG 180 px), icônes déclarées de la plus grande à la plus
/// petite (SVG en tête), puis `/favicon.ico` en dernier recours.
pub fn liens_icone(html: &str, base: &Url) -> Vec<Url> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse("link[rel][href]").expect("sélecteur valide");
    let mut trouves: Vec<(u32, Url)> = Vec::new();
    for e in doc.select(&sel) {
        let v = e.value();
        let rel = v.attr("rel").unwrap_or_default().to_ascii_lowercase();
        let rels: Vec<&str> = rel.split_ascii_whitespace().collect();
        let apple = rels.iter().any(|r| r.starts_with("apple-touch-icon"));
        if !apple && !rels.contains(&"icon") {
            continue;
        }
        let Some(url) = v.attr("href").and_then(|h| base.join(h.trim()).ok()) else {
            continue;
        };
        if !matches!(url.scheme(), "https" | "http") {
            continue;
        }
        let svg = v.attr("type") == Some("image/svg+xml") || url.path().ends_with(".svg");
        let taille = v
            .attr("sizes")
            .and_then(|s| s.split(['x', 'X']).next()?.trim().parse::<u32>().ok())
            .unwrap_or(16);
        let rang = if svg {
            1000
        } else if apple {
            500 + taille.min(400)
        } else {
            taille.min(400)
        };
        trouves.push((rang, url));
    }
    trouves.sort_by_key(|t| std::cmp::Reverse(t.0));
    let mut liens: Vec<Url> = Vec::new();
    for (_, u) in trouves {
        if !liens.contains(&u) {
            liens.push(u);
        }
    }
    if let Ok(ico) = base.join("/favicon.ico")
        && !liens.contains(&ico)
    {
        liens.push(ico);
    }
    liens
}

/// Type MIME d'une icône, d'après l'en-tête HTTP ou à défaut l'extension.
pub fn type_mime(content_type: Option<&str>, url: &Url) -> Option<&'static str> {
    let ct = content_type.unwrap_or_default().to_ascii_lowercase();
    let chemin = url.path().to_ascii_lowercase();
    let connu = |m: &str| -> Option<&'static str> {
        Some(match m {
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "ico" => "image/x-icon",
            "gif" => "image/gif",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            _ => return None,
        })
    };
    if let Some(sous) = ct
        .split(';')
        .next()
        .and_then(|t| t.trim().strip_prefix("image/"))
    {
        let sous = match sous {
            "svg+xml" => "svg",
            "x-icon" | "vnd.microsoft.icon" => "ico",
            s => s,
        };
        if let Some(m) = connu(sous) {
            return Some(m);
        }
    }
    connu(chemin.rsplit('.').next()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordre_des_icones() {
        let html = r#"<html><head>
            <link rel="icon" href="/fav-32.png" sizes="32x32">
            <link rel="shortcut icon" href="https://cdn.exemple.fr/fav.ico">
            <link rel="apple-touch-icon" sizes="180x180" href="apple.png">
            <link rel="stylesheet" href="/style.css">
            <link rel="icon" type="image/svg+xml" href="/logo.svg">
        </head></html>"#;
        let base = Url::parse("https://www.exemple.fr/fr/").unwrap();
        let liens: Vec<String> = liens_icone(html, &base)
            .iter()
            .map(Url::to_string)
            .collect();
        assert_eq!(
            liens,
            [
                "https://www.exemple.fr/logo.svg",
                "https://www.exemple.fr/fr/apple.png",
                "https://www.exemple.fr/fav-32.png",
                "https://cdn.exemple.fr/fav.ico",
                "https://www.exemple.fr/favicon.ico",
            ]
        );
    }

    #[test]
    fn page_sans_icone() {
        let base = Url::parse("https://www.linkedin.com/").unwrap();
        let liens = liens_icone("<html></html>", &base);
        assert_eq!(
            liens,
            [Url::parse("https://www.linkedin.com/favicon.ico").unwrap()]
        );
    }

    #[test]
    fn types_mime() {
        let u = Url::parse("https://a.fr/x.ico").unwrap();
        assert_eq!(
            type_mime(Some("image/vnd.microsoft.icon"), &u),
            Some("image/x-icon")
        );
        assert_eq!(type_mime(Some("text/html"), &u), Some("image/x-icon"));
        assert_eq!(
            type_mime(Some("image/png; charset=binary"), &u),
            Some("image/png")
        );
        let sans = Url::parse("https://a.fr/icone").unwrap();
        assert_eq!(type_mime(None, &sans), None);
    }

    #[test]
    fn toutes_les_plateformes_ont_un_accueil() {
        for s in crate::plateformes::PLATEFORMES {
            assert!(accueil(*s).is_some(), "{s:?}");
        }
    }
}

//! Lecture du bloc schema.org `JobPosting` (JSON-LD) d'une page d'offre.
//!
//! Beaucoup de sites carrière l'intègrent pour Google for Jobs : c'est la
//! façon la plus fiable de lire une offre importée par URL.

use crate::{AnnonceBrute, source_depuis_url};

use chrono::NaiveDate;
use scraper::{Html, Selector};
use serde_json::Value;
use unioffre_core::DetailsOffre;
use unioffre_core::{Contrat, Salaire, Teletravail};

/// Extrait la première annonce `JobPosting` d'une page HTML, si elle existe.
pub fn extraire(html: &str, url: Option<&str>) -> Option<AnnonceBrute> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse(r#"script[type="application/ld+json"]"#).expect("sélecteur valide");
    doc.select(&sel)
        .filter_map(|s| serde_json::from_str::<Value>(&s.text().collect::<String>()).ok())
        .find_map(|v| trouver_jobposting(&v).cloned())
        .map(|jp| convertir(&jp, url))
}

fn est_jobposting(v: &Value) -> bool {
    match v.get("@type") {
        Some(Value::String(t)) => t == "JobPosting",
        Some(Value::Array(ts)) => ts.iter().any(|t| t == "JobPosting"),
        _ => false,
    }
}

fn trouver_jobposting(v: &Value) -> Option<&Value> {
    match v {
        Value::Array(items) => items.iter().find_map(trouver_jobposting),
        Value::Object(_) if est_jobposting(v) => Some(v),
        Value::Object(o) => o.get("@graph").and_then(trouver_jobposting),
        _ => None,
    }
}

fn texte(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.trim().to_owned()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        Value::Object(o) => texte(o.get("name").or_else(|| o.get("value"))),
        Value::Array(a) => texte(a.first()),
        _ => None,
    }
}

/// `identifier` est un PropertyValue : la valeur prime sur le nom.
fn identifiant(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Object(o) => texte(o.get("value")),
        autre => texte(Some(autre)),
    }
}

fn nombre(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s
            .replace([' ', '\u{a0}'], "")
            .replace(',', ".")
            .parse()
            .ok(),
        _ => None,
    }
}

fn contrat(v: Option<&Value>) -> Option<Contrat> {
    let valeurs: Vec<String> = match v? {
        Value::Array(a) => a.iter().filter_map(|x| texte(Some(x))).collect(),
        autre => texte(Some(autre)).into_iter().collect(),
    };
    valeurs
        .iter()
        .find_map(|t| match t.to_ascii_uppercase().as_str() {
            "FULL_TIME" | "PERMANENT" | "CDI" => Some(Contrat::Cdi),
            "TEMPORARY" | "CDD" => Some(Contrat::Cdd),
            "INTERN" | "STAGE" => Some(Contrat::Stage),
            "CONTRACTOR" | "FREELANCE" => Some(Contrat::Freelance),
            "APPRENTICESHIP" | "ALTERNANCE" => Some(Contrat::Alternance),
            "INTERIM" => Some(Contrat::Interim),
            _ => None,
        })
}

/// Convertit une fourchette `baseSalary` en salaire annuel brut.
fn salaire(v: Option<&Value>) -> Option<Salaire> {
    let base = v?;
    let valeur = base.get("value").unwrap_or(base);
    let unite = texte(valeur.get("unitText").or_else(|| base.get("unitText")))
        .unwrap_or_else(|| "YEAR".into())
        .to_ascii_uppercase();
    let facteur = match unite.as_str() {
        "MONTH" => 12.0,
        "HOUR" => 1607.0, // durée légale annuelle en France
        "DAY" => 218.0,
        "WEEK" => 52.0,
        _ => 1.0,
    };
    let annuel = |x: f64| (x * facteur).round() as u32;
    let min = nombre(valeur.get("minValue")).or_else(|| nombre(valeur.get("value")));
    let max = nombre(valeur.get("maxValue"));
    if min.is_none() && max.is_none() {
        return nombre(Some(valeur)).map(|x| Salaire {
            min: Some(annuel(x)),
            max: None,
        });
    }
    Some(Salaire {
        min: min.map(annuel),
        max: max.map(annuel),
    })
}

/// Salaire tel que publié quand il n'est pas annuel (« 2 100 – 2 350 € / mois »).
fn salaire_affiche(v: Option<&Value>) -> Option<String> {
    let base = v?;
    let valeur = base.get("value").unwrap_or(base);
    let unite =
        texte(valeur.get("unitText").or_else(|| base.get("unitText")))?.to_ascii_uppercase();
    let par = match unite.as_str() {
        "MONTH" => "mois",
        "HOUR" => "heure",
        "DAY" => "jour",
        "WEEK" => "semaine",
        _ => return None,
    };
    let f = |x: f64| {
        let n = x.round() as u64;
        let t = n.to_string();
        // Séparateur de milliers français (espace).
        let mut out = String::new();
        for (i, c) in t.chars().enumerate() {
            if i > 0 && (t.len() - i) % 3 == 0 {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };
    let min = nombre(valeur.get("minValue")).or_else(|| nombre(valeur.get("value")));
    let max = nombre(valeur.get("maxValue"));
    match (min, max) {
        (Some(a), Some(b)) if a != b => Some(format!("{} – {} € / {par}", f(a), f(b))),
        (Some(a), _) | (None, Some(a)) => Some(format!("{} € / {par}", f(a))),
        _ => None,
    }
}

fn date(v: Option<&Value>) -> Option<NaiveDate> {
    let s = texte(v)?;
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

/// Supprime les balises HTML d'une description, en gardant les sauts de ligne.
pub fn html_vers_texte(html: &str) -> String {
    let mut balise = html.replace("<br", "\n<br");
    for fin in [
        "</p>", "</li>", "</h1>", "</h2>", "</h3>", "</h4>", "</div>",
    ] {
        balise = balise.replace(fin, &format!("{fin}\n"));
    }
    let fragment = Html::parse_fragment(&balise);
    let brut: String = fragment.root_element().text().collect();
    brut.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn convertir(jp: &Value, url: Option<&str>) -> AnnonceBrute {
    let org = jp.get("hiringOrganization");
    let lieu = jp
        .get("jobLocation")
        .map(|l| {
            if let Value::Array(a) = l {
                a.first().unwrap_or(l)
            } else {
                l
            }
        })
        .and_then(|l| l.get("address"));
    let ville = lieu.and_then(|a| texte(a.get("addressLocality")));
    let code_postal = lieu.and_then(|a| texte(a.get("postalCode")));
    // TELECOMMUTE avec une adresse physique : télétravail partiel.
    let teletravail = match texte(jp.get("jobLocationType")).as_deref() {
        Some("TELECOMMUTE") if ville.is_some() => Some(Teletravail::Hybride),
        Some("TELECOMMUTE") => Some(Teletravail::Total),
        _ => None,
    };
    let description = match (
        texte(jp.get("description")).map(|d| html_vers_texte(&d)),
        texte(jp.get("qualifications")).map(|q| html_vers_texte(&q)),
    ) {
        (Some(d), Some(q)) if !d.contains(&q) => Some(format!("{d}\n\nProfil recherché\n{q}")),
        (d, q) => d.or(q),
    };
    AnnonceBrute {
        source: url.map(source_depuis_url),
        id_source: identifiant(jp.get("identifier")),
        url: url.map(str::to_owned).or_else(|| texte(jp.get("url"))),
        url_candidature: None,
        reference: identifiant(jp.get("identifier")),
        intitule: texte(jp.get("title")).unwrap_or_default(),
        employeur_nom: org.and_then(|o| texte(Some(o))),
        // La page de l'entreprise sur la plateforme n'est pas son site.
        employeur_site: org
            .and_then(|o| texte(o.get("sameAs").or_else(|| o.get("url"))))
            .filter(|u| !crate::plateformes::est_domaine_plateforme(u)),
        lieu: match (&ville, &code_postal) {
            (Some(v), Some(cp)) => Some(format!("{v} ({})", cp.get(..2).unwrap_or(cp))),
            (Some(v), None) => Some(v.clone()),
            _ => None,
        },
        code_postal,
        contrat: contrat(jp.get("employmentType")),
        teletravail,
        salaire: salaire(jp.get("baseSalary")),
        description,
        publiee_le: date(jp.get("datePosted")),
        details: details(jp),
    }
}

/// Expérience demandée : texte, ou nombre de mois (`monthsOfExperience`).
fn experience(v: Option<&Value>) -> Option<String> {
    let v = v?;
    if let Some(mois) = nombre(v.get("monthsOfExperience")) {
        let mois = mois.round() as u32;
        return Some(if mois >= 12 && mois % 12 == 0 {
            format!("{} an{}", mois / 12, if mois >= 24 { "s" } else { "" })
        } else {
            format!("{mois} mois")
        });
    }
    texte(v.get("description"))
        .or_else(|| texte(Some(v)))
        .map(|t| html_vers_texte(&t))
}

/// Catégories schema.org de diplôme (en anglais) → niveau d'études français.
pub(crate) fn niveau_etudes(q: &str) -> String {
    match q.trim().to_lowercase().as_str() {
        "high school" => "Bac".into(),
        "associate degree" => "Bac +2".into(),
        "bachelor degree" => "Bac +3".into(),
        "postgraduate degree" => "Bac +5".into(),
        "professional certificate" => "Certificat professionnel".into(),
        _ => q.trim().to_owned(),
    }
}

fn details(jp: &Value) -> DetailsOffre {
    let org = jp.get("hiringOrganization");
    let metier = texte(jp.get("occupationalCategory"));
    // Code ROME en tête ou entre parenthèses : « M1805 - Études et développement… ».
    let code_rome = metier.as_deref().and_then(|m| {
        m.split(|c: char| !c.is_ascii_alphanumeric())
            .find(|t| {
                t.len() == 5
                    && t.as_bytes()[0].is_ascii_uppercase()
                    && t[1..].chars().all(|c| c.is_ascii_digit())
            })
            .map(str::to_owned)
    });
    DetailsOffre {
        limite_le: date(jp.get("validThrough")),
        experience: experience(jp.get("experienceRequirements")),
        qualification: jp
            .get("educationRequirements")
            .and_then(|e| texte(e.get("credentialCategory")).or_else(|| texte(Some(e))))
            .map(|q| niveau_etudes(&q)),
        avantages: texte(jp.get("jobBenefits")).map(|t| html_vers_texte(&t)),
        salaire_texte: salaire_affiche(jp.get("baseSalary")),
        metier,
        code_rome,
        duree_travail: texte(jp.get("workHours")),
        competences: texte(jp.get("skills")).map(|t| html_vers_texte(&t)),
        employeur_description: org
            .and_then(|o| texte(o.get("description")))
            .map(|t| html_vers_texte(&t)),
        employeur_secteur: texte(jp.get("industry")),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unioffre_core::Source;

    const PAGE: &str = include_str!("../tests/fixtures/offre_jobposting.html");

    #[test]
    fn details_complementaires() {
        let html = r#"<script type="application/ld+json">{"@type":"JobPosting","title":"Dev",
            "experienceRequirements":{"@type":"OccupationalExperienceRequirements","monthsOfExperience":24},
            "educationRequirements":{"credentialCategory":"Bac+5"},
            "occupationalCategory":"M1805 - Études et développement informatique",
            "workHours":"35H/semaine","validThrough":"2027-01-31",
            "hiringOrganization":{"name":"Acme","description":"<p>Éditeur de logiciels</p>"}}</script>"#;
        let d = extraire(html, None).unwrap().details;
        assert_eq!(d.experience.as_deref(), Some("2 ans"));
        assert_eq!(d.qualification.as_deref(), Some("Bac+5"));
        assert_eq!(niveau_etudes("postgraduate degree"), "Bac +5");
        assert_eq!(niveau_etudes("associate degree"), "Bac +2");
        assert_eq!(d.code_rome.as_deref(), Some("M1805"));
        assert_eq!(d.duree_travail.as_deref(), Some("35H/semaine"));
        assert_eq!(d.limite_le, NaiveDate::from_ymd_opt(2027, 1, 31));
        assert_eq!(
            d.employeur_description.as_deref(),
            Some("Éditeur de logiciels")
        );
    }

    #[test]
    fn extrait_une_offre_complete() {
        let a = extraire(PAGE, Some("https://nordlys.fr/carrieres/dev-rust")).unwrap();
        assert_eq!(a.intitule, "Développeur Rust (H/F)");
        assert_eq!(a.employeur_nom.as_deref(), Some("Nordlys Logiciels"));
        assert_eq!(a.lieu.as_deref(), Some("Lyon (69)"));
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        assert_eq!(
            a.salaire,
            Some(Salaire {
                min: Some(48_000),
                max: Some(58_000)
            })
        );
        assert_eq!(a.publiee_le, NaiveDate::from_ymd_opt(2026, 11, 28));
        assert_eq!(a.source, Some(Source::SiteEmployeur));
        assert_eq!(a.reference.as_deref(), Some("2026-114"));
        let d = a.description.unwrap();
        assert!(d.starts_with("Au sein d'une équipe"), "{d:?}");
        assert!(!d.contains('<'));
    }

    #[test]
    fn graph_et_salaire_mensuel() {
        let html = r#"<script type="application/ld+json">{"@context":"https://schema.org",
          "@graph":[{"@type":"WebPage"},{"@type":"JobPosting","title":"Comptable",
          "employmentType":["TEMPORARY"],
          "baseSalary":{"@type":"MonetaryAmount","currency":"EUR",
            "value":{"@type":"QuantitativeValue","value":2500,"unitText":"MONTH"}}}]}</script>"#;
        let a = extraire(html, None).unwrap();
        assert_eq!(a.intitule, "Comptable");
        assert_eq!(a.contrat, Some(Contrat::Cdd));
        assert_eq!(a.salaire.unwrap().min, Some(30_000));
    }

    #[test]
    fn forme_hellowork_hybride_et_profil() {
        let html = r#"<script type="application/ld+json">{"@context":"https://schema.org","@type":"JobPosting",
          "title":"Développeur H/F","description":"<h2>Les missions du poste</h2><p>Concevoir des API.</p>",
          "qualifications":"<p>Bac +5 en informatique.</p>","employmentType":"FULL_TIME",
          "hiringOrganization":{"@type":"Organization","name":"Isagri"},
          "identifier":{"@type":"PropertyValue","name":"Isagri","value":"dcq5tuw7u1"},
          "jobLocation":{"@type":"Place","address":{"@type":"PostalAddress","addressLocality":"Vendôme","postalCode":"41100"}},
          "jobLocationType":"TELECOMMUTE","directApply":true,"datePosted":"2026-12-06T00:06:37Z",
          "url":"https://www.hellowork.com/fr-fr/emplois/84082501.html"}</script>"#;
        let a = extraire(
            html,
            Some("https://www.hellowork.com/fr-fr/emplois/84082501.html"),
        )
        .unwrap();
        assert_eq!(a.source, Some(Source::HelloWork));
        assert_eq!(a.teletravail, Some(Teletravail::Hybride));
        assert_eq!(a.lieu.as_deref(), Some("Vendôme (41)"));
        assert_eq!(a.url_candidature, None);
        let d = a.description.unwrap();
        assert!(
            d.starts_with("Les missions du poste\nConcevoir des API."),
            "{d:?}"
        );
        assert!(
            d.ends_with("Profil recherché\nBac +5 en informatique."),
            "{d:?}"
        );
    }

    #[test]
    fn forme_wttj_lieu_en_liste_et_entites() {
        let html = r#"<script type="application/ld+json">{"@context":"https://schema.org","@type":"JobPosting",
          "title":"Customer Engineering Team Manager (x/f/m)","description":"<p>L&#39;équipe grandit.</p>",
          "employmentType":"FULL_TIME","hiringOrganization":{"@type":"Organization","name":"Doctolib"},
          "jobLocation":[{"@type":"Place","address":{"@type":"PostalAddress","addressLocality":"Levallois-Perret","postalCode":null}}]}</script>"#;
        let a = extraire(html, None).unwrap();
        assert_eq!(a.lieu.as_deref(), Some("Levallois-Perret"));
        assert_eq!(a.employeur_nom.as_deref(), Some("Doctolib"));
        assert_eq!(a.description.as_deref(), Some("L'équipe grandit."));
    }

    #[test]
    fn page_sans_jobposting() {
        assert!(extraire("<html><body>Rien</body></html>", None).is_none());
    }

    #[test]
    fn salaire_mensuel_affiche() {
        let v: Value = serde_json::from_str(
            r#"{"@type":"MonetaryAmount","currency":"EUR","value":{"minValue":2100,"maxValue":2350,"unitText":"MONTH"}}"#,
        )
        .unwrap();
        assert_eq!(
            salaire_affiche(Some(&v)).as_deref(),
            Some("2 100 – 2 350 € / mois")
        );
    }
}

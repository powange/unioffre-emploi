//! Conversion des réponses des API d'offres (France Travail, Adzuna,
//! Jooble) en annonces. Les appels eux-mêmes sont faits par l'appli, avec
//! les clés de l'utilisateur.

use crate::jobposting::html_vers_texte;
use chrono::NaiveDate;
use serde_json::Value;
use unioffre_core::{AnnonceBrute, Contrat, DetailsOffre, Salaire, Source};

fn txt(v: Option<&Value>) -> Option<String> {
    let s = match v? {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

fn date(v: Option<&Value>) -> Option<NaiveDate> {
    v?.as_str()?.get(..10)?.parse().ok()
}

fn lignes(v: Option<&Value>, cle: &str) -> Option<String> {
    let l: Vec<String> = v?
        .as_array()?
        .iter()
        .filter_map(|x| txt(x.get(cle)))
        .collect();
    (!l.is_empty()).then(|| l.join("\n"))
}

fn contrat_ft(code: Option<&str>, nature: Option<&str>) -> Option<Contrat> {
    if nature.is_some_and(|n| {
        let n = n.to_lowercase();
        n.contains("apprentissage") || n.contains("professionnalisation")
    }) {
        return Some(Contrat::Alternance);
    }
    Some(match code? {
        "CDI" => Contrat::Cdi,
        "CDD" | "SAI" => Contrat::Cdd,
        "MIS" => Contrat::Interim,
        "LIB" | "FRA" => Contrat::Freelance,
        _ => return None,
    })
}

/// Une offre de l'API « Offres d'emploi v2 » de France Travail (`resultats[]`).
pub fn depuis_france_travail(o: &Value) -> Option<AnnonceBrute> {
    let id = txt(o.get("id"))?;
    let intitule = txt(o.get("intitule"))?;
    let entreprise = o.get("entreprise");
    let lieu = o.get("lieuTravail");
    let salaire_texte = txt(o.get("salaire").and_then(|s| s.get("libelle")));
    let url = format!("https://candidat.francetravail.fr/offres/recherche/detail/{id}");
    let url_candidature = txt(o.get("contact").and_then(|c| c.get("urlPostulation")))
        .or_else(|| txt(o.get("origineOffre").and_then(|c| c.get("urlOrigine"))));
    Some(AnnonceBrute {
        source: Some(Source::FranceTravail),
        id_source: Some(id.clone()),
        url: Some(url),
        url_candidature: url_candidature.clone(),
        reference: None,
        intitule,
        employeur_nom: txt(entreprise.and_then(|e| e.get("nom"))),
        employeur_site: txt(entreprise.and_then(|e| e.get("url"))),
        // « 13 - MARSEILLE 02 » ⇒ « Marseille 02 »
        lieu: txt(lieu.and_then(|l| l.get("libelle"))).map(|l| {
            let l = l
                .split_once(" - ")
                .map_or(l.as_str(), |(_, v)| v)
                .to_owned();
            titre_ville(&l)
        }),
        code_postal: txt(lieu.and_then(|l| l.get("codePostal"))),
        contrat: contrat_ft(
            o.get("typeContrat").and_then(Value::as_str),
            o.get("natureContrat").and_then(Value::as_str),
        ),
        teletravail: None,
        salaire: salaire_texte
            .as_deref()
            .and_then(|s| crate::metadonnees::salaire_france_travail(&format!("Salaire : {s}"))),
        description: txt(o.get("description")),
        publiee_le: date(o.get("dateCreation")),
        details: DetailsOffre {
            numero: Some(id),
            mise_a_jour_le: date(o.get("dateActualisation")),
            experience: txt(o.get("experienceLibelle")),
            qualification: txt(o.get("qualificationLibelle")),
            metier: txt(o.get("appellationlibelle")).or_else(|| txt(o.get("romeLibelle"))),
            code_rome: txt(o.get("romeCode")),
            duree_travail: txt(o.get("dureeTravailLibelle")),
            salaire_texte,
            duree_contrat: txt(o.get("typeContratLibelle")),
            horaires: txt(o.get("dureeTravailLibelleConverti")),
            avantages: o
                .get("salaire")
                .and_then(|s| s.get("complement1"))
                .and_then(|c| txt(Some(c))),
            competences: lignes(o.get("competences"), "libelle"),
            url_candidature,
            employeur_description: txt(entreprise.and_then(|e| e.get("description"))),
            employeur_site: txt(entreprise.and_then(|e| e.get("url"))),
            employeur_secteur: txt(o.get("secteurActiviteLibelle")),
            employeur_effectif: txt(o.get("trancheEffectifEtab")),
            ..Default::default()
        },
    })
}

/// « MARSEILLE 02 » ⇒ « Marseille 02 », « AIX-EN-PROVENCE » ⇒ « Aix-en-Provence ».
fn titre_ville(s: &str) -> String {
    if s.chars().any(char::is_lowercase) {
        return s.to_owned();
    }
    const PETITS: [&str; 6] = ["en", "de", "du", "des", "la", "le"];
    let mut sortie = String::new();
    for (i, mot) in s.to_lowercase().split(['-', ' ']).enumerate() {
        if i > 0 {
            // Séparateur d'origine.
            let pos = sortie.chars().count();
            sortie.push(s.chars().nth(pos).unwrap_or(' '));
        }
        if i > 0 && PETITS.contains(&mot) {
            sortie.push_str(mot);
        } else {
            let mut c = mot.chars();
            if let Some(p) = c.next() {
                sortie.extend(p.to_uppercase());
                sortie.push_str(c.as_str());
            }
        }
    }
    sortie
}

/// Une offre de l'API Adzuna (`results[]`).
pub fn depuis_adzuna(o: &Value) -> Option<AnnonceBrute> {
    let id = txt(o.get("id"))?;
    let intitule = html_vers_texte(&txt(o.get("title"))?);
    let n = |c: &str| o.get(c).and_then(Value::as_f64).map(|x| x.round() as u32);
    let salaire = match (n("salary_min"), n("salary_max")) {
        (None, None) => None,
        (min, max) => Some(Salaire {
            min,
            max: max.filter(|m| Some(*m) != min),
        }),
    };
    Some(AnnonceBrute {
        source: Some(Source::Adzuna),
        id_source: Some(id),
        url: txt(o.get("redirect_url")),
        intitule,
        employeur_nom: txt(o.get("company").and_then(|c| c.get("display_name"))),
        lieu: txt(o.get("location").and_then(|l| l.get("display_name"))),
        contrat: match o.get("contract_type").and_then(Value::as_str) {
            Some("permanent") => Some(Contrat::Cdi),
            Some("contract") => Some(Contrat::Cdd),
            _ => None,
        },
        salaire,
        description: txt(o.get("description")).map(|d| html_vers_texte(&d)),
        publiee_le: date(o.get("created")),
        details: DetailsOffre {
            duree_travail: match o.get("contract_time").and_then(Value::as_str) {
                Some("full_time") => Some("Temps plein".into()),
                Some("part_time") => Some("Temps partiel".into()),
                _ => None,
            },
            ..Default::default()
        },
        ..Default::default()
    })
}

/// Une offre de l'API Jooble (`jobs[]`).
pub fn depuis_jooble(o: &Value) -> Option<AnnonceBrute> {
    let id = txt(o.get("id"))?;
    let intitule = html_vers_texte(&txt(o.get("title"))?);
    let genre = txt(o.get("type")).unwrap_or_default().to_lowercase();
    let contrat = if genre.contains("cdi") {
        Some(Contrat::Cdi)
    } else if genre.contains("cdd") {
        Some(Contrat::Cdd)
    } else if genre.contains("intérim") || genre.contains("interim") {
        Some(Contrat::Interim)
    } else if genre.contains("stage") {
        Some(Contrat::Stage)
    } else if genre.contains("alternance") || genre.contains("apprentissage") {
        Some(Contrat::Alternance)
    } else {
        None
    };
    Some(AnnonceBrute {
        source: Some(Source::Jooble),
        id_source: Some(id),
        url: txt(o.get("link")),
        intitule,
        employeur_nom: txt(o.get("company")),
        lieu: txt(o.get("location")),
        contrat,
        description: txt(o.get("snippet")).map(|d| html_vers_texte(&d)),
        publiee_le: date(o.get("updated")),
        details: DetailsOffre {
            salaire_texte: txt(o.get("salary")),
            duree_travail: (!genre.is_empty() && contrat.is_none())
                .then(|| txt(o.get("type")).unwrap_or_default()),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn france_travail() {
        let o = json!({
            "id": "217HKNS", "intitule": "Développeur Rust (H/F)",
            "description": "Vous rejoignez l'équipe…", "dateCreation": "2026-12-05T10:22:33.000Z",
            "lieuTravail": { "libelle": "13 - MARSEILLE 02", "codePostal": "13002" },
            "entreprise": { "nom": "NORDLYS", "description": "Éditeur", "url": "https://nordlys.fr" },
            "typeContrat": "CDI", "typeContratLibelle": "Contrat à durée indéterminée",
            "natureContrat": "Contrat travail",
            "experienceLibelle": "2 ans", "romeCode": "M1805", "appellationlibelle": "Développeur / Développeuse web",
            "salaire": { "libelle": "Annuel de 40000.0 Euros à 45000.0 Euros" },
            "dureeTravailLibelle": "35H Horaires normaux",
            "competences": [{ "libelle": "Rust" }, { "libelle": "SQL" }],
            "contact": { "urlPostulation": "https://nordlys.fr/postuler" }
        });
        let a = depuis_france_travail(&o).unwrap();
        assert_eq!(a.source, Some(Source::FranceTravail));
        assert_eq!(a.id_source.as_deref(), Some("217HKNS"));
        assert_eq!(
            a.url.as_deref(),
            Some("https://candidat.francetravail.fr/offres/recherche/detail/217HKNS")
        );
        assert_eq!(a.lieu.as_deref(), Some("Marseille 02"));
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        assert_eq!(
            a.salaire,
            Some(Salaire {
                min: Some(40000),
                max: Some(45000)
            })
        );
        assert_eq!(a.publiee_le, "2026-12-05".parse().ok());
        assert_eq!(a.details.competences.as_deref(), Some("Rust\nSQL"));
        assert_eq!(
            a.url_candidature.as_deref(),
            Some("https://nordlys.fr/postuler")
        );
        assert!(depuis_france_travail(&json!({ "intitule": "sans id" })).is_none());
        assert_eq!(titre_ville("AIX-EN-PROVENCE"), "Aix-en-Provence");
    }

    #[test]
    fn adzuna_et_jooble() {
        let a = depuis_adzuna(&json!({
            "id": "4567891234", "title": "<strong>Développeur</strong> Rust",
            "redirect_url": "https://www.adzuna.fr/land/ad/4567891234", "created": "2026-12-04T08:00:00Z",
            "company": { "display_name": "Nordlys" }, "location": { "display_name": "Marseille, Bouches-du-Rhône" },
            "contract_type": "permanent", "contract_time": "full_time",
            "salary_min": 42000.0, "salary_max": 42000.0, "description": "Rust &amp; SQL…"
        }))
        .unwrap();
        assert_eq!(a.intitule, "Développeur Rust");
        assert_eq!(a.source, Some(Source::Adzuna));
        assert_eq!(
            a.salaire,
            Some(Salaire {
                min: Some(42000),
                max: None
            })
        );
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        assert_eq!(a.description.as_deref(), Some("Rust & SQL…"));

        let j = depuis_jooble(&json!({
            "id": -123456789, "title": "Développeur <b>Rust</b>", "link": "https://fr.jooble.org/desc/-123456789",
            "company": "Nordlys", "location": "Marseille", "snippet": "&nbsp;Rust, Tokio…", "type": "CDI",
            "salary": "45 k€", "updated": "2026-12-03T00:00:00.0000000"
        }))
        .unwrap();
        assert_eq!(j.id_source.as_deref(), Some("-123456789"));
        assert_eq!(j.intitule, "Développeur Rust");
        assert_eq!(j.contrat, Some(Contrat::Cdi));
        assert_eq!(j.details.salaire_texte.as_deref(), Some("45 k€"));
        assert_eq!(j.publiee_le, "2026-12-03".parse().ok());
    }
}

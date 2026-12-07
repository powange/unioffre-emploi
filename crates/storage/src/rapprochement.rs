//! Rapprochement d'une annonce avec une offre déjà enregistrée depuis une
//! autre plateforme : la même offre publiée sur France Travail et HelloWork
//! ne doit apparaître qu'une fois, avec ses deux annonces.

use crate::{Db, Resultat};
use rusqlite::params;
use std::collections::HashSet;
use unioffre_core::{AnnonceBrute, Id, Offre, Salaire, Source};
use unioffre_dedup::{
    SEUIL_SUGGESTION, Similarites, normalise_employeur, normalise_intitule, normalise_texte,
    shingles,
};

/// Résultat du rapprochement d'une annonce avec les offres enregistrées.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Rapprochement {
    /// Même offre, sans doute possible : l'annonce lui est rattachée.
    Meme(Id),
    /// Offre qui y ressemble : à confirmer par l'utilisateur.
    Semblable(Id, f64),
    Aucun,
}

/// Nombre maximal d'offres examinées (les plus récentes).
const CANDIDATS_MAX: usize = 3000;

fn jaccard<T: Eq + std::hash::Hash>(a: &HashSet<T>, b: &HashSet<T>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let commun = a.intersection(b).count();
    commun as f64 / (a.len() + b.len() - commun) as f64
}

fn mots_intitule(intitule: &str) -> HashSet<String> {
    normalise_intitule(intitule)
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// Ville d'un lieu, comparable d'une plateforme à l'autre :
/// « Marseille 8e (13) », « 13 - Marseille 8e Arrondissement » → « marseille ».
pub(crate) fn ville(lieu: &str) -> Option<String> {
    const BRUIT: &[&str] = &["er", "e", "eme", "arrondissement", "cedex", "france"];
    let v = normalise_texte(lieu)
        .split_whitespace()
        .filter(|m| !m.chars().any(|c| c.is_ascii_digit()) && !BRUIT.contains(m))
        .collect::<Vec<_>>()
        .join(" ");
    (!v.is_empty()).then_some(v)
}

/// 1 si même ville, 0 si villes différentes, 0,5 si l'une est inconnue.
fn similarite_lieu(a: Option<&str>, b: Option<&str>) -> f64 {
    match (a.and_then(ville), b.and_then(ville)) {
        (Some(x), Some(y)) if x == y || x.starts_with(&y) || y.starts_with(&x) => 1.0,
        (Some(_), Some(_)) => 0.0,
        _ => 0.5,
    }
}

fn similarite_salaire(a: Option<Salaire>, b: Option<Salaire>) -> f64 {
    let bornes = |s: Salaire| match (s.min, s.max) {
        (Some(x), Some(y)) => Some((x.min(y), x.max(y))),
        (Some(x), None) | (None, Some(x)) => Some((x, x)),
        _ => None,
    };
    match (a.and_then(bornes), b.and_then(bornes)) {
        // Tolérance de 10 % : annuel arrondi d'un côté, mensuel ×12 de l'autre.
        (Some((a1, a2)), Some((b1, b2))) => {
            let marge = |v: u32| v / 10;
            if a1 <= b2 + marge(b2) && b1 <= a2 + marge(a2) {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.5,
    }
}

fn similarite_description(a: Option<&str>, b: Option<&str>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) if !a.trim().is_empty() && !b.trim().is_empty() => jaccard(
            &shingles(&normalise_texte(a), 3),
            &shingles(&normalise_texte(b), 3),
        ),
        _ => 0.5,
    }
}

/// Compare une annonce à une offre enregistrée. `None` si elles sont
/// clairement distinctes, sinon (même offre certaine ?, score).
pub(crate) fn comparer(
    a: &AnnonceBrute,
    o: &Offre,
    employeur_offre: Option<&str>,
) -> Option<(bool, f64)> {
    let employeur_annonce = a
        .employeur_nom
        .as_deref()
        .map(normalise_employeur)
        .filter(|n| !n.is_empty());
    let employeur_offre = employeur_offre
        .map(normalise_employeur)
        .filter(|n| !n.is_empty());
    let meme_employeur = match (&employeur_annonce, &employeur_offre) {
        (Some(x), Some(y)) if x == y => Some(true),
        (Some(_), Some(_)) => return None,
        _ => None,
    };
    if let (Some(x), Some(y)) = (a.contrat, o.contrat)
        && x != y
    {
        return None;
    }
    let s = Similarites {
        intitule: jaccard(&mots_intitule(&a.intitule), &mots_intitule(&o.intitule)),
        description: similarite_description(a.description.as_deref(), o.description.as_deref()),
        lieu: similarite_lieu(a.lieu.as_deref(), o.lieu.as_deref()),
        contrat: if a.contrat.is_some() && o.contrat.is_some() {
            1.0
        } else {
            0.5
        },
        salaire: similarite_salaire(a.salaire, o.salaire),
    };
    if s.intitule < 0.5 {
        return None;
    }
    let certaine = meme_employeur == Some(true)
        && s.intitule >= 0.75
        && s.salaire > 0.0
        && (s.lieu == 1.0 || (s.lieu == 0.5 && s.description >= 0.5));
    let score = s.score();
    let semblable = score >= SEUIL_SUGGESTION
        || (meme_employeur == Some(true) && s.intitule >= 0.6 && s.lieu > 0.0)
        || (s.intitule >= 0.75 && s.lieu == 1.0)
        || (s.description >= 0.6 && s.lieu > 0.0);
    (certaine || semblable).then_some((certaine, score))
}

impl Db {
    /// Cherche, parmi les offres venues d'autres plateformes, celle qui
    /// correspond à cette annonce.
    pub(crate) fn rapprocher(&self, a: &AnnonceBrute) -> Resultat<Rapprochement> {
        let source = a.source.unwrap_or(Source::Manuelle);
        let mut stmt = self.conn.prepare(
            "SELECT o.id, e.nom, \
               EXISTS (SELECT 1 FROM annonces x WHERE x.offre_id = o.id AND x.source = ?1) \
             FROM offres o LEFT JOIN employeurs e ON e.id = o.employeur_id \
             ORDER BY o.creee_le DESC LIMIT ?2",
        )?;
        let candidats = stmt
            .query_map(params![source.code(), CANDIDATS_MAX as i64], |r| {
                Ok((
                    r.get::<_, Id>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, bool>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut meilleur: Option<(bool, f64, Id)> = None;
        for (id, employeur, meme_plateforme) in candidats {
            // Une plateforme ne publie pas deux fois la même offre sous deux
            // identifiants : une annonce de la même plateforme est une autre offre.
            if meme_plateforme && source != Source::Manuelle {
                continue;
            }
            let Some(o) = self.offre(id)? else { continue };
            let Some((certaine, score)) = comparer(a, &o, employeur.as_deref()) else {
                continue;
            };
            // Une saisie manuelle n'est jamais rattachée sans confirmation.
            let certaine = certaine && source != Source::Manuelle;
            if meilleur.is_none_or(|(c, s, _)| (certaine, score) > (c, s)) {
                meilleur = Some((certaine, score, id));
            }
        }
        Ok(match meilleur {
            Some((true, _, id)) => Rapprochement::Meme(id),
            Some((false, score, id)) => Rapprochement::Semblable(id, score),
            None => Rapprochement::Aucun,
        })
    }
}

impl Db {
    /// Repasse toutes les offres enregistrées au rapprochement (offres
    /// importées en double avant le suivi multi-plateformes, par exemple) :
    /// chaque paire qui se ressemble est proposée à la fusion, jamais fusionnée
    /// d'office. Les paires déjà proposées ou déclarées différentes sont
    /// ignorées. Renvoie le nombre de nouvelles propositions.
    pub fn chercher_doublons(&mut self) -> Resultat<usize> {
        let offres = {
            let mut stmt = self.conn.prepare(
                "SELECT o.id, e.nom FROM offres o LEFT JOIN employeurs e ON e.id = o.employeur_id \
                 ORDER BY o.creee_le, o.id LIMIT ?1",
            )?;
            stmt.query_map([CANDIDATS_MAX as i64], |r| {
                Ok((r.get::<_, Id>(0)?, r.get::<_, Option<String>>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        let mut lues = Vec::with_capacity(offres.len());
        for (id, employeur) in offres {
            if let Some(o) = self.offre(id)? {
                let sources: HashSet<Source> = self
                    .sources_offre(id)?
                    .into_iter()
                    .map(|s| s.source)
                    .collect();
                lues.push((o, employeur, sources));
            }
        }
        let deja: HashSet<(Id, Id)> = {
            let mut stmt = self.conn.prepare(
                "SELECT min(offre_id, semblable_id), max(offre_id, semblable_id) FROM offres_semblables \
                 UNION SELECT offre_a, offre_b FROM offres_distinctes",
            )?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        let tx = self.conn.transaction()?;
        let mut nouvelles = 0;
        for (i, (recente, employeur_r, sources_r)) in lues.iter().enumerate() {
            // L'offre la plus récente est comparée aux plus anciennes.
            let comme_annonce = AnnonceBrute {
                intitule: recente.intitule.clone(),
                employeur_nom: employeur_r.clone(),
                lieu: recente.lieu.clone(),
                contrat: recente.contrat,
                salaire: recente.salaire,
                description: recente.description.clone(),
                ..Default::default()
            };
            let mut meilleure: Option<(f64, Id)> = None;
            for (ancienne, employeur_a, sources_a) in &lues[..i] {
                let paire = (ancienne.id.min(recente.id), ancienne.id.max(recente.id));
                // Même plateforme des deux côtés : deux annonces distinctes de ce site.
                if deja.contains(&paire)
                    || sources_r
                        .iter()
                        .any(|s| *s != Source::Manuelle && sources_a.contains(s))
                {
                    continue;
                }
                if let Some((_, score)) = comparer(&comme_annonce, ancienne, employeur_a.as_deref())
                    && meilleure.is_none_or(|(s, _)| score > s)
                {
                    meilleure = Some((score, ancienne.id));
                }
            }
            if let Some((score, ancienne)) = meilleure {
                nouvelles += tx.execute(
                    "INSERT OR IGNORE INTO offres_semblables (offre_id, semblable_id, score) VALUES (?1, ?2, ?3)",
                    params![recente.id, ancienne, score],
                )?;
            }
        }
        tx.commit()?;
        Ok(nouvelles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doublons_anciens() {
        let mut db = Db::en_memoire().unwrap();
        let base = |source, id: &str, intitule: &str| AnnonceBrute {
            source: Some(source),
            id_source: Some(id.into()),
            intitule: intitule.into(),
            employeur_nom: Some("Synanto".into()),
            lieu: Some("Marseille".into()),
            ..Default::default()
        };
        // Deux offres créées sans rapprochement (comme avant la v0.11).
        let a = db.creer_offre(&crate::NouvelleOffre {
            intitule: "Développeur PHP H/F".into(),
            employeur_id: Some(db.employeur_par_nom("Synanto", None).unwrap()),
            lieu: Some("Marseille 1er (13)".into()),
            ..Default::default()
        });
        let a = a.unwrap();
        let b = db
            .importer_annonce(&base(Source::LinkedIn, "1", "Comptable"))
            .unwrap()
            .offre_id;
        let c = db
            .creer_offre(&crate::NouvelleOffre {
                intitule: "Développeur PHP (F/H)".into(),
                employeur_id: Some(db.employeur_par_nom("SYNANTO", None).unwrap()),
                lieu: Some("13 - Marseille".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(db.chercher_doublons().unwrap(), 1);
        let vue = db.offre_vue(c).unwrap().unwrap();
        assert_eq!(vue.semblables[0].id, a);
        assert!(db.offre_vue(b).unwrap().unwrap().semblables.is_empty());
        // Relancée : rien de nouveau ; refusée : plus jamais proposée.
        assert_eq!(db.chercher_doublons().unwrap(), 0);
        db.ignorer_semblable(c, a).unwrap();
        assert_eq!(db.chercher_doublons().unwrap(), 0);
    }

    #[test]
    fn villes() {
        assert_eq!(ville("Marseille 8e (13)").as_deref(), Some("marseille"));
        assert_eq!(
            ville("13 - Marseille 8e Arrondissement").as_deref(),
            Some("marseille")
        );
        assert_eq!(
            ville("Aix-en-Provence - 13").as_deref(),
            Some("aix en provence")
        );
        assert_eq!(ville("75"), None);
        assert_eq!(similarite_lieu(Some("Paris (75)"), Some("Paris 15e")), 1.0);
        assert_eq!(similarite_lieu(Some("Lyon"), Some("Paris")), 0.0);
        assert_eq!(similarite_lieu(None, Some("Paris")), 0.5);
    }

    #[test]
    fn salaires() {
        let s = |min, max| Some(Salaire { min, max });
        assert_eq!(
            similarite_salaire(s(Some(30000), Some(35000)), s(Some(32000), None)),
            1.0
        );
        assert_eq!(
            similarite_salaire(s(Some(30000), Some(35000)), s(Some(50000), None)),
            0.0
        );
        assert_eq!(similarite_salaire(None, s(Some(50000), None)), 0.5);
    }
}

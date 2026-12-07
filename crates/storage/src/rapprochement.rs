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

#[cfg(test)]
mod tests {
    use super::*;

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

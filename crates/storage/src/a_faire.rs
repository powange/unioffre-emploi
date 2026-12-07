//! « À faire aujourd'hui » : relances dues, entretiens à venir, dates
//! limites proches ; et sauvegarde quotidienne de la base.

use crate::{Db, Erreur, Resultat};
use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde::Serialize;
use std::path::{Path, PathBuf};
use unioffre_core::Id;

/// Délai (en jours) après la candidature ou la dernière relance avant de relancer.
pub const DELAI_RELANCE: i64 = 7;
/// Les dates limites sont signalées ce nombre de jours à l'avance.
pub const PREAVIS_LIMITE: i64 = 3;
/// Les entretiens sont listés sur cette période.
pub const HORIZON_ENTRETIENS: i64 = 14;
/// Nombre de sauvegardes quotidiennes conservées.
pub const SAUVEGARDES_GARDEES: usize = 7;

/// Une ligne de la liste : l'offre concernée et sa date.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rappel {
    pub offre_id: Id,
    pub candidature_id: Option<Id>,
    pub intitule: String,
    pub employeur: Option<String>,
    pub lieu: Option<String>,
    /// Date de référence : candidature ou relance, date limite, jour de l'entretien.
    pub date: Option<NaiveDate>,
    /// Heure de l'entretien, si connue.
    pub entretien_le: Option<NaiveDateTime>,
    /// Écart en jours avec aujourd'hui (passé pour une relance, à venir sinon).
    pub jours: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AFaire {
    /// Candidatures sans réponse depuis au moins `DELAI_RELANCE` jours.
    pub relances: Vec<Rappel>,
    /// Entretiens à venir (et étape « Entretien » sans date).
    pub entretiens: Vec<Rappel>,
    /// Offres non encore postulées dont la date limite approche.
    pub limites: Vec<Rappel>,
    /// Offres dans la colonne « À postuler ».
    pub a_postuler: i64,
    /// Offres au statut « Nouvelle ».
    pub nouvelles: i64,
    /// Nombre de choses à faire aujourd'hui (pastille du menu).
    pub urgentes: usize,
}

type Ligne = (
    Id,
    Option<Id>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<NaiveDate>,
    Option<NaiveDateTime>,
);

impl Db {
    pub fn a_faire(&self, aujourdhui: NaiveDate) -> Resultat<AFaire> {
        let mut af = AFaire::default();

        // Candidatures en cours.
        let mut st = self.conn.prepare(
            "SELECT o.id, c.id, o.intitule, e.nom, o.lieu, c.statut, \
                    COALESCE(c.relance_le, c.postulee_le), c.entretien_le \
             FROM candidatures c JOIN offres o ON o.id = c.offre_id \
             LEFT JOIN employeurs e ON e.id = o.employeur_id \
             WHERE c.statut IN ('postulee', 'relancee', 'entretien')",
        )?;
        let lignes: Vec<Ligne> = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        for (offre_id, cid, intitule, employeur, lieu, statut, reference, entretien) in lignes {
            let statut = statut.unwrap_or_default();
            let mut rappel = Rappel {
                offre_id,
                candidature_id: cid,
                intitule,
                employeur,
                lieu,
                date: None,
                entretien_le: entretien,
                jours: 0,
            };
            if let Some(quand) = entretien {
                let jours = (quand.date() - aujourdhui).num_days();
                if (0..=HORIZON_ENTRETIENS).contains(&jours) {
                    rappel.date = Some(quand.date());
                    rappel.jours = jours;
                    af.entretiens.push(rappel);
                }
                continue;
            }
            if statut == "entretien" {
                af.entretiens.push(rappel);
                continue;
            }
            if let Some(reference) = reference {
                let jours = (aujourdhui - reference).num_days();
                if jours >= DELAI_RELANCE {
                    rappel.date = Some(reference);
                    rappel.jours = jours;
                    af.relances.push(rappel);
                }
            }
        }
        af.relances.sort_by_key(|r| std::cmp::Reverse(r.jours));
        // Entretiens datés d'abord (les plus proches), puis ceux sans date.
        af.entretiens
            .sort_by_key(|r| (r.entretien_le.is_none(), r.entretien_le));

        // Dates limites proches, pour les offres pas encore postulées.
        let fin = aujourdhui + Duration::days(PREAVIS_LIMITE);
        let mut st = self.conn.prepare(
            "SELECT o.id, c.id, o.intitule, e.nom, o.lieu, json_extract(o.details, '$.limite_le') \
             FROM offres o LEFT JOIN employeurs e ON e.id = o.employeur_id \
             LEFT JOIN candidatures c ON c.offre_id = o.id \
             WHERE json_extract(o.details, '$.limite_le') BETWEEN ?1 AND ?2 \
               AND o.statut NOT IN ('postulee', 'entretien', 'refusee', 'archivee') \
               AND (c.id IS NULL OR c.statut = 'a_postuler') \
             ORDER BY 6",
        )?;
        af.limites = st
            .query_map([aujourdhui.to_string(), fin.to_string()], |r| {
                let date: Option<NaiveDate> = r.get(5)?;
                Ok(Rappel {
                    offre_id: r.get(0)?,
                    candidature_id: r.get(1)?,
                    intitule: r.get(2)?,
                    employeur: r.get(3)?,
                    lieu: r.get(4)?,
                    jours: date.map(|d| (d - aujourdhui).num_days()).unwrap_or(0),
                    date,
                    entretien_le: None,
                })
            })?
            .collect::<Result<_, _>>()?;

        af.a_postuler = self.conn.query_row(
            "SELECT COUNT(*) FROM candidatures WHERE statut = 'a_postuler'",
            [],
            |r| r.get(0),
        )?;
        af.nouvelles = self.conn.query_row(
            "SELECT COUNT(*) FROM offres WHERE statut = 'nouvelle'",
            [],
            |r| r.get(0),
        )?;
        af.urgentes = af.relances.len()
            + af.limites.len()
            + af.entretiens
                .iter()
                .filter(|r| r.entretien_le.is_some() && r.jours <= 1)
                .count();
        Ok(af)
    }

    /// Copie la base dans `dossier/data-AAAA-MM-JJ.db` si celle du jour
    /// n'existe pas encore, puis ne garde que les `SAUVEGARDES_GARDEES`
    /// plus récentes. Renvoie le chemin créé, le cas échéant.
    pub fn sauvegarde_quotidienne(
        &self,
        dossier: &Path,
        aujourdhui: NaiveDate,
    ) -> Resultat<Option<PathBuf>> {
        std::fs::create_dir_all(dossier)
            .map_err(|e| Erreur::Valeur(format!("dossier de sauvegarde : {e}")))?;
        let chemin = dossier.join(format!("data-{aujourdhui}.db"));
        let creee = if chemin.exists() {
            None
        } else {
            self.sauvegarder(&chemin)?;
            Some(chemin)
        };
        let mut toutes = sauvegardes(dossier);
        while toutes.len() > SAUVEGARDES_GARDEES {
            let ancienne = toutes.remove(0);
            if let Err(e) = std::fs::remove_file(&ancienne) {
                tracing::warn!(?ancienne, "sauvegarde non supprimée : {e}");
            }
        }
        Ok(creee)
    }
}

/// Sauvegardes quotidiennes présentes dans `dossier`, de la plus ancienne à la plus récente.
pub fn sauvegardes(dossier: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix("data-"))
                .and_then(|n| n.strip_suffix(".db"))
                .is_some_and(|d| d.parse::<NaiveDate>().is_ok())
        })
        .collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NouvelleOffre;
    use unioffre_core::StatutCandidature;

    fn offre(db: &mut Db, intitule: &str) -> Id {
        db.creer_offre(&NouvelleOffre {
            intitule: intitule.into(),
            employeur_nom: Some("Nordlys".into()),
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn liste_du_jour() {
        let mut db = Db::en_memoire().unwrap();
        let j = |s: &str| s.parse::<NaiveDate>().unwrap();
        let aujourdhui = j("2026-12-07");

        // Postulée il y a 9 jours : à relancer.
        let a = offre(&mut db, "Développeur Rust");
        let ca = db.suivre_offre(a).unwrap();
        db.deplacer_candidature(ca, StatutCandidature::Postulee)
            .unwrap();
        db.completer_candidature(ca, Some(j("2026-11-28")), None, None, None)
            .unwrap();
        // Postulée il y a 3 jours : rien à faire.
        let b = offre(&mut db, "Développeur Go");
        let cb = db.suivre_offre(b).unwrap();
        db.deplacer_candidature(cb, StatutCandidature::Postulee)
            .unwrap();
        db.completer_candidature(cb, Some(j("2026-12-04")), None, None, None)
            .unwrap();
        // Entretien demain à 14 h.
        let c = offre(&mut db, "Chef de projet");
        let cc = db.suivre_offre(c).unwrap();
        db.deplacer_candidature(cc, StatutCandidature::Entretien)
            .unwrap();
        let quand = j("2026-12-08").and_hms_opt(14, 0, 0).unwrap();
        db.completer_candidature(cc, Some(j("2026-12-01")), None, None, Some(quand))
            .unwrap();
        // Date limite dans 2 jours, pas encore postulée.
        let d = offre(&mut db, "Data analyst");
        db.conn
            .execute(
                "UPDATE offres SET details = json_object('limite_le', '2026-12-09') WHERE id = ?1",
                [d],
            )
            .unwrap();
        // Date limite dans 10 jours : pas encore.
        let e = offre(&mut db, "Testeur");
        db.conn
            .execute(
                "UPDATE offres SET details = json_object('limite_le', '2026-12-17') WHERE id = ?1",
                [e],
            )
            .unwrap();

        let af = db.a_faire(aujourdhui).unwrap();
        assert_eq!(af.relances.len(), 1);
        assert_eq!(af.relances[0].offre_id, a);
        assert_eq!(af.relances[0].jours, 9);
        assert_eq!(af.entretiens.len(), 1);
        assert_eq!(af.entretiens[0].entretien_le, Some(quand));
        assert_eq!(af.entretiens[0].jours, 1);
        assert_eq!(af.limites.len(), 1);
        assert_eq!(af.limites[0].offre_id, d);
        assert_eq!(af.limites[0].jours, 2);
        assert_eq!(af.urgentes, 3);
        assert_eq!(af.nouvelles, 2);

        // Une relance repousse le rappel de 7 jours.
        db.noter_relance(ca, aujourdhui).unwrap();
        assert!(db.a_faire(aujourdhui).unwrap().relances.is_empty());
        let cartes = db.cartes_suivi().unwrap();
        let carte = cartes.iter().find(|x| x.candidature.id == ca).unwrap();
        assert_eq!(carte.candidature.statut, StatutCandidature::Relancee);
        assert_eq!(carte.candidature.relance_le, Some(aujourdhui));
        assert_eq!(
            db.a_faire(j("2026-12-14")).unwrap().relances.len(),
            2,
            "la relance et l'offre postulée le 4 sont dues le 14"
        );
    }

    #[test]
    fn sauvegardes_tournantes() {
        let dir = std::env::temp_dir().join(format!("unioffre-sauv-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let db = Db::en_memoire().unwrap();
        let debut: NaiveDate = "2026-12-01".parse().unwrap();
        for i in 0..10 {
            let jour = debut + Duration::days(i);
            assert!(db.sauvegarde_quotidienne(&dir, jour).unwrap().is_some());
            assert!(db.sauvegarde_quotidienne(&dir, jour).unwrap().is_none());
        }
        let restantes = sauvegardes(&dir);
        assert_eq!(restantes.len(), SAUVEGARDES_GARDEES);
        assert!(restantes[0].ends_with("data-2026-12-04.db"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Bilan des candidatures (tableau de bord).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Bilan {
    /// Candidatures envoyées (date de candidature renseignée).
    pub envoyees: i64,
    pub envoyees_30j: i64,
    /// Réponses reçues : entretien, offre ou refus.
    pub reponses: i64,
    /// Entretiens obtenus (y compris ceux qui ont mené à une offre).
    pub entretiens: i64,
    pub offres_recues: i64,
    /// Par plateforme d'origine : (source, envoyées, entretiens).
    pub par_source: Vec<(String, i64, i64)>,
    /// Envoyées par semaine, des 8 dernières semaines (lundi, nombre), de la plus ancienne à la plus récente.
    pub par_semaine: Vec<(NaiveDate, i64)>,
}

impl Db {
    pub fn bilan(&self, aujourdhui: NaiveDate) -> Resultat<Bilan> {
        use chrono::Datelike;
        let compter = |condition: &str| -> Resultat<i64> {
            Ok(self.conn.query_row(
                &format!("SELECT COUNT(*) FROM candidatures WHERE postulee_le IS NOT NULL AND ({condition})"),
                [],
                |r| r.get(0),
            )?)
        };
        let il_y_a_30 = (aujourdhui - Duration::days(30)).to_string();
        let mut b = Bilan {
            envoyees: compter("1")?,
            envoyees_30j: self.conn.query_row(
                "SELECT COUNT(*) FROM candidatures WHERE postulee_le >= ?1",
                [&il_y_a_30],
                |r| r.get(0),
            )?,
            reponses: compter(
                "statut IN ('entretien', 'offre_recue', 'refusee') OR entretien_le IS NOT NULL",
            )?,
            entretiens: compter(
                "statut IN ('entretien', 'offre_recue') OR entretien_le IS NOT NULL",
            )?,
            offres_recues: compter("statut = 'offre_recue'")?,
            ..Default::default()
        };
        let mut st = self.conn.prepare(
            "SELECT COALESCE((SELECT a.source FROM annonces a WHERE a.offre_id = c.offre_id ORDER BY a.id LIMIT 1), 'manuelle') AS s, \
                    COUNT(*), \
                    SUM(c.statut IN ('entretien', 'offre_recue') OR c.entretien_le IS NOT NULL) \
             FROM candidatures c WHERE c.postulee_le IS NOT NULL GROUP BY s ORDER BY 2 DESC",
        )?;
        b.par_source = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        let lundi = aujourdhui - Duration::days(aujourdhui.weekday().num_days_from_monday() as i64);
        for i in (0..8).rev() {
            let debut = lundi - Duration::weeks(i);
            let fin = debut + Duration::days(7);
            let n: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM candidatures WHERE postulee_le >= ?1 AND postulee_le < ?2",
                [debut.to_string(), fin.to_string()],
                |r| r.get(0),
            )?;
            b.par_semaine.push((debut, n));
        }
        Ok(b)
    }
}

#[cfg(test)]
mod tests_bilan {
    use crate::{Db, NouvelleOffre};
    use chrono::NaiveDate;
    use unioffre_core::StatutCandidature;

    #[test]
    fn bilan() {
        let mut db = Db::en_memoire().unwrap();
        let j = |s: &str| s.parse::<NaiveDate>().unwrap();
        for (i, (date, etape)) in [
            ("2026-12-02", StatutCandidature::Postulee),
            ("2026-11-20", StatutCandidature::Entretien),
            ("2026-10-01", StatutCandidature::Refusee),
        ]
        .into_iter()
        .enumerate()
        {
            let o = db
                .creer_offre(&NouvelleOffre {
                    intitule: format!("Offre {i}"),
                    ..Default::default()
                })
                .unwrap();
            let c = db.suivre_offre(o).unwrap();
            db.deplacer_candidature(c, etape).unwrap();
            db.completer_candidature(c, Some(j(date)), None, None, None)
                .unwrap();
        }
        let b = db.bilan(j("2026-12-07")).unwrap();
        assert_eq!(b.envoyees, 3);
        assert_eq!(b.envoyees_30j, 2);
        assert_eq!(b.reponses, 2);
        assert_eq!(b.entretiens, 1);
        assert_eq!(b.par_source, vec![("manuelle".to_string(), 3, 1)]);
        assert_eq!(b.par_semaine.len(), 8);
        assert_eq!(b.par_semaine[7], (j("2026-12-07"), 0));
        assert_eq!(b.par_semaine[6], (j("2026-11-30"), 1));
    }
}

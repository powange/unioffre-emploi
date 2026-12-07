//! Suivi des candidatures (tableau Kanban) : une candidature par offre suivie.

use crate::{Db, Erreur, Resultat};
use chrono::{NaiveDate, NaiveDateTime, Utc};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use unioffre_core::{Candidature, Id, StatutCandidature, StatutOffre};

/// Carte du tableau de suivi : la candidature et l'essentiel de son offre.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CarteSuivi {
    #[serde(flatten)]
    pub candidature: Candidature,
    pub intitule: String,
    pub employeur: Option<String>,
    pub lieu: Option<String>,
    /// Lien de l'annonce (première plateforme où elle a été vue).
    pub url: Option<String>,
    pub url_candidature: Option<String>,
}

/// Statut de l'offre qui correspond à une étape du suivi (pour « Mes offres »).
fn statut_offre(s: StatutCandidature) -> Option<StatutOffre> {
    use StatutCandidature as C;
    match s {
        C::APostuler => None,
        C::Postulee | C::Relancee => Some(StatutOffre::Postulee),
        C::Entretien | C::OffreRecue => Some(StatutOffre::Entretien),
        C::Refusee => Some(StatutOffre::Refusee),
        C::Abandonnee => Some(StatutOffre::Archivee),
    }
}

fn parse<T: std::str::FromStr>(s: String) -> Resultat<T>
where
    T::Err: std::fmt::Display,
{
    s.parse::<T>().map_err(|e| Erreur::Valeur(e.to_string()))
}

impl Db {
    /// Ajoute l'offre au suivi (colonne « À postuler ») ; si elle y est déjà,
    /// renvoie sa candidature sans la déplacer.
    pub fn suivre_offre(&mut self, offre_id: Id) -> Resultat<Id> {
        if let Some(id) = self.candidature_de_l_offre(offre_id)? {
            return Ok(id);
        }
        let existe: Option<Id> = self
            .conn
            .query_row("SELECT id FROM offres WHERE id = ?1", [offre_id], |r| {
                r.get(0)
            })
            .optional()?;
        if existe.is_none() {
            return Err(Erreur::Valeur(format!("offre {offre_id} introuvable")));
        }
        self.conn.execute(
            "INSERT INTO candidatures (offre_id, statut, modifiee_le) VALUES (?1, ?2, ?3)",
            params![offre_id, StatutCandidature::APostuler.code(), Utc::now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn candidature_de_l_offre(&self, offre_id: Id) -> Resultat<Option<Id>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM candidatures WHERE offre_id = ?1",
                [offre_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Étape du suivi d'une offre, si elle est suivie.
    pub fn etape_suivi(&self, offre_id: Id) -> Resultat<Option<StatutCandidature>> {
        let s: Option<String> = self
            .conn
            .query_row(
                "SELECT statut FROM candidatures WHERE offre_id = ?1",
                [offre_id],
                |r| r.get(0),
            )
            .optional()?;
        s.map(parse).transpose()
    }

    /// Déplace une candidature vers une autre colonne. La date de candidature
    /// (ou de relance) est notée au premier passage, et le statut de l'offre suit.
    pub fn deplacer_candidature(&mut self, id: Id, statut: StatutCandidature) -> Resultat<()> {
        let aujourdhui = Utc::now().date_naive();
        let tx = self.conn.transaction()?;
        let offre_id: Option<Id> = tx
            .query_row(
                "SELECT offre_id FROM candidatures WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(offre_id) = offre_id else {
            return Err(Erreur::Valeur(format!("candidature {id} introuvable")));
        };
        tx.execute(
            "UPDATE candidatures SET statut = ?2, modifiee_le = ?3 WHERE id = ?1",
            params![id, statut.code(), Utc::now()],
        )?;
        if matches!(
            statut,
            StatutCandidature::Postulee
                | StatutCandidature::Relancee
                | StatutCandidature::Entretien
                | StatutCandidature::OffreRecue
        ) {
            tx.execute(
                "UPDATE candidatures SET postulee_le = ?2 WHERE id = ?1 AND postulee_le IS NULL",
                params![id, aujourdhui],
            )?;
        }
        if statut == StatutCandidature::Relancee {
            tx.execute(
                "UPDATE candidatures SET relance_le = ?2 WHERE id = ?1",
                params![id, aujourdhui],
            )?;
        }
        if let Some(s) = statut_offre(statut) {
            tx.execute(
                "UPDATE offres SET statut = ?2, modifiee_le = ?3 WHERE id = ?1",
                params![offre_id, s.code(), Utc::now()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Modifie la date de candidature, le canal, la note et la date d'entretien.
    pub fn completer_candidature(
        &self,
        id: Id,
        postulee_le: Option<NaiveDate>,
        canal: Option<&str>,
        note: Option<&str>,
        entretien_le: Option<NaiveDateTime>,
    ) -> Resultat<()> {
        self.conn.execute(
            "UPDATE candidatures SET postulee_le = ?2, canal = ?3, note = ?4, modifiee_le = ?5, \
             entretien_le = ?6 WHERE id = ?1",
            params![id, postulee_le, canal, note, Utc::now(), entretien_le],
        )?;
        Ok(())
    }

    /// Candidatures en cours (hors refusées et abandonnées).
    pub fn compter_suivies(&self) -> Resultat<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM candidatures WHERE statut NOT IN ('refusee', 'abandonnee')",
            [],
            |r| r.get(0),
        )?)
    }

    /// Note une relance faite `le` jour donné : la carte passe en « Relancée »
    /// et le prochain rappel est repoussé d'une semaine.
    pub fn noter_relance(&mut self, id: Id, le: NaiveDate) -> Resultat<()> {
        self.deplacer_candidature(id, StatutCandidature::Relancee)?;
        self.conn.execute(
            "UPDATE candidatures SET relance_le = ?2 WHERE id = ?1",
            params![id, le],
        )?;
        Ok(())
    }

    /// Retire l'offre du suivi (l'offre elle-même est conservée).
    pub fn retirer_du_suivi(&self, id: Id) -> Resultat<()> {
        self.conn
            .execute("DELETE FROM candidatures WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Toutes les cartes du tableau, la plus récemment déplacée en premier.
    pub fn cartes_suivi(&self) -> Resultat<Vec<CarteSuivi>> {
        let mut st = self.conn.prepare(
            "SELECT c.id, c.offre_id, c.statut, c.postulee_le, c.annonce_id, c.canal, \
                    c.relance_le, c.note, o.intitule, e.nom, o.lieu, \
                    (SELECT a.url FROM annonces a WHERE a.offre_id = o.id AND a.url IS NOT NULL \
                     ORDER BY a.id LIMIT 1), \
                    json_extract(o.details, '$.url_candidature'), c.entretien_le \
             FROM candidatures c JOIN offres o ON o.id = c.offre_id \
             LEFT JOIN employeurs e ON e.id = o.employeur_id \
             ORDER BY c.modifiee_le DESC, c.id DESC",
        )?;
        let lignes = st.query_map([], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, Id>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<NaiveDate>>(3)?,
                r.get::<_, Option<Id>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<NaiveDate>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<NaiveDateTime>>(13)?,
                (
                    r.get::<_, String>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, Option<String>>(10)?,
                    r.get::<_, Option<String>>(11)?,
                    r.get::<_, Option<String>>(12)?,
                ),
            ))
        })?;
        lignes
            .map(|l| {
                let (
                    id,
                    offre_id,
                    statut,
                    postulee_le,
                    annonce_id,
                    canal,
                    relance_le,
                    note,
                    entretien_le,
                    o,
                ) = l?;
                Ok(CarteSuivi {
                    candidature: Candidature {
                        id,
                        offre_id,
                        statut: parse(statut)?,
                        postulee_le,
                        annonce_id,
                        canal,
                        relance_le,
                        note,
                        entretien_le,
                    },
                    intitule: o.0,
                    employeur: o.1,
                    lieu: o.2,
                    url: o.3,
                    url_candidature: o.4,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Db, NouvelleOffre};
    use unioffre_core::{StatutCandidature, StatutOffre};

    #[test]
    fn suivi_d_une_offre() {
        let mut db = Db::en_memoire().unwrap();
        let id = db
            .creer_offre(&NouvelleOffre {
                intitule: "Développeur Rust".into(),
                employeur_nom: Some("Nordlys".into()),
                ..Default::default()
            })
            .unwrap();
        let c = db.suivre_offre(id).unwrap();
        assert_eq!(db.suivre_offre(id).unwrap(), c, "pas de doublon");
        assert_eq!(
            db.etape_suivi(id).unwrap(),
            Some(StatutCandidature::APostuler)
        );

        db.deplacer_candidature(c, StatutCandidature::Postulee)
            .unwrap();
        let cartes = db.cartes_suivi().unwrap();
        assert_eq!(cartes.len(), 1);
        assert_eq!(cartes[0].intitule, "Développeur Rust");
        assert_eq!(cartes[0].candidature.statut, StatutCandidature::Postulee);
        assert!(cartes[0].candidature.postulee_le.is_some());
        assert_eq!(db.offre(id).unwrap().unwrap().statut, StatutOffre::Postulee);

        db.retirer_du_suivi(c).unwrap();
        assert!(db.cartes_suivi().unwrap().is_empty());
        assert!(db.offre(id).unwrap().is_some(), "l'offre reste");
        assert!(db.suivre_offre(9999).is_err());
    }
}

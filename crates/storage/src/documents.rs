//! Bibliothèque de documents (CV, lettres, CV en ligne) et pièces jointes
//! aux candidatures ; export des candidatures en CSV.

use crate::{Db, Erreur, Resultat};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use unioffre_core::{Document, Id, NatureDocument, StatutCandidature};

/// Document et nombre de candidatures où il a été joint.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DocumentVue {
    #[serde(flatten)]
    pub document: Document,
    pub nb_candidatures: i64,
}

/// Document joint à une candidature, avec la version envoyée.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PieceJointe {
    pub document_id: Id,
    pub titre: String,
    pub nature: NatureDocument,
    /// Version jointe (la version actuelle du document peut être plus récente).
    pub version: u32,
}

fn lire_document(
    r: &rusqlite::Row,
) -> rusqlite::Result<(Id, String, String, String, u32, DateTime<Utc>)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    ))
}

fn parse_nature(s: &str) -> Resultat<NatureDocument> {
    s.parse()
        .map_err(|e: unioffre_core::ValeurInconnue| Erreur::Valeur(e.to_string()))
}

impl Db {
    pub fn ajouter_document(
        &self,
        nature: NatureDocument,
        titre: &str,
        emplacement: &str,
    ) -> Resultat<Id> {
        self.conn.execute(
            "INSERT INTO documents (nature, titre, emplacement, version, mis_a_jour_le) \
             VALUES (?1, ?2, ?3, 1, ?4)",
            params![nature.code(), titre.trim(), emplacement, Utc::now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn document(&self, id: Id) -> Resultat<Option<Document>> {
        let l = self
            .conn
            .query_row(
                "SELECT id, nature, titre, emplacement, version, mis_a_jour_le FROM documents WHERE id = ?1",
                [id],
                lire_document,
            )
            .optional()?;
        l.map(|(id, nature, titre, emplacement, version, mis_a_jour_le)| {
            Ok(Document {
                id,
                nature: parse_nature(&nature)?,
                titre,
                emplacement,
                version,
                mis_a_jour_le,
            })
        })
        .transpose()
    }

    /// Tous les documents, les plus récemment mis à jour en premier.
    pub fn documents(&self) -> Resultat<Vec<DocumentVue>> {
        let mut st = self.conn.prepare(
            "SELECT d.id, d.nature, d.titre, d.emplacement, d.version, d.mis_a_jour_le, \
                    (SELECT COUNT(*) FROM candidature_documents cd WHERE cd.document_id = d.id) \
             FROM documents d ORDER BY d.mis_a_jour_le DESC, d.id DESC",
        )?;
        let lignes = st.query_map([], |r| Ok((lire_document(r)?, r.get::<_, i64>(6)?)))?;
        lignes
            .map(|l| {
                let ((id, nature, titre, emplacement, version, mis_a_jour_le), n) = l?;
                Ok(DocumentVue {
                    document: Document {
                        id,
                        nature: parse_nature(&nature)?,
                        titre,
                        emplacement,
                        version,
                        mis_a_jour_le,
                    },
                    nb_candidatures: n,
                })
            })
            .collect()
    }

    pub fn renommer_document(&self, id: Id, titre: &str) -> Resultat<()> {
        self.conn.execute(
            "UPDATE documents SET titre = ?2 WHERE id = ?1",
            params![id, titre.trim()],
        )?;
        Ok(())
    }

    /// Nouvelle version d'un document : l'ancien fichier est conservé (les
    /// candidatures gardent la version envoyée). Renvoie le numéro de version.
    pub fn nouvelle_version(&self, id: Id, emplacement: &str) -> Resultat<u32> {
        self.conn.execute(
            "UPDATE documents SET emplacement = ?2, version = version + 1, mis_a_jour_le = ?3 \
             WHERE id = ?1",
            params![id, emplacement, Utc::now()],
        )?;
        Ok(self
            .conn
            .query_row("SELECT version FROM documents WHERE id = ?1", [id], |r| {
                r.get(0)
            })?)
    }

    /// Supprime un document jamais joint à une candidature.
    pub fn supprimer_document(&self, id: Id) -> Resultat<()> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM candidature_documents WHERE document_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        if n > 0 {
            return Err(Erreur::Valeur(format!(
                "ce document a été joint à {n} candidature{} : il est gardé pour l'historique",
                if n > 1 { "s" } else { "" }
            )));
        }
        self.conn
            .execute("DELETE FROM documents WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Remplace les documents joints à une candidature. Un document déjà
    /// joint garde la version envoyée ; un nouveau est joint dans sa version actuelle.
    pub fn joindre_documents(&mut self, candidature_id: Id, documents: &[Id]) -> Resultat<()> {
        let tx = self.conn.transaction()?;
        let liste = documents
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(",");
        tx.execute(
            &format!(
                "DELETE FROM candidature_documents WHERE candidature_id = ?1 \
                 AND document_id NOT IN ({liste})"
            ),
            [candidature_id],
        )?;
        for d in documents {
            tx.execute(
                "INSERT OR IGNORE INTO candidature_documents (candidature_id, document_id, version) \
                 SELECT ?1, id, version FROM documents WHERE id = ?2",
                params![candidature_id, d],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn pieces_jointes(&self, candidature_id: Id) -> Resultat<Vec<PieceJointe>> {
        let mut st = self.conn.prepare(
            "SELECT d.id, d.titre, d.nature, cd.version FROM candidature_documents cd \
             JOIN documents d ON d.id = cd.document_id WHERE cd.candidature_id = ?1 ORDER BY d.titre",
        )?;
        let lignes = st.query_map([candidature_id], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, u32>(3)?,
            ))
        })?;
        lignes
            .map(|l| {
                let (document_id, titre, nature, version) = l?;
                Ok(PieceJointe {
                    document_id,
                    titre,
                    nature: parse_nature(&nature)?,
                    version,
                })
            })
            .collect()
    }

    /// Toutes les candidatures en CSV (séparateur « ; », pour Excel en français).
    pub fn export_csv(&self) -> Resultat<String> {
        let mut st = self.conn.prepare(
            "SELECT o.intitule, e.nom, o.lieu, o.contrat, c.statut, c.postulee_le, c.relance_le, \
                    c.entretien_le, c.canal, \
                    (SELECT a.url FROM annonces a WHERE a.offre_id = o.id AND a.url IS NOT NULL ORDER BY a.id LIMIT 1), \
                    (SELECT group_concat(d.titre || ' (v' || cd.version || ')', ', ') \
                     FROM candidature_documents cd JOIN documents d ON d.id = cd.document_id \
                     WHERE cd.candidature_id = c.id), \
                    c.note \
             FROM candidatures c JOIN offres o ON o.id = c.offre_id \
             LEFT JOIN employeurs e ON e.id = o.employeur_id \
             ORDER BY c.postulee_le IS NULL, c.postulee_le DESC, c.id DESC",
        )?;
        let mut csv = String::from(
            "Poste;Employeur;Lieu;Contrat;Étape;Candidature le;Relance le;Entretien le;Canal;Annonce;Documents;Notes\r\n",
        );
        let mut lignes = st.query([])?;
        while let Some(r) = lignes.next()? {
            let mut champs: Vec<String> = Vec::with_capacity(12);
            for i in 0..12 {
                let v: Option<String> = r.get(i)?;
                let v = v.unwrap_or_default();
                let v = match i {
                    3 => v
                        .parse::<unioffre_core::Contrat>()
                        .map(|c| c.libelle().to_owned())
                        .unwrap_or(v),
                    4 => v
                        .parse::<StatutCandidature>()
                        .map(|s| s.libelle().to_owned())
                        .unwrap_or(v),
                    5 | 6 => v
                        .parse::<NaiveDate>()
                        .map(|d| d.format("%d/%m/%Y").to_string())
                        .unwrap_or(v),
                    7 => v
                        .get(..16)
                        .and_then(|s| {
                            chrono::NaiveDateTime::parse_from_str(
                                &s.replace('T', " "),
                                "%Y-%m-%d %H:%M",
                            )
                            .ok()
                        })
                        .map(|d| d.format("%d/%m/%Y %H:%M").to_string())
                        .unwrap_or(v),
                    _ => v,
                };
                champs.push(champ_csv(&v));
            }
            csv.push_str(&champs.join(";"));
            csv.push_str("\r\n");
        }
        Ok(csv)
    }
}

fn champ_csv(v: &str) -> String {
    // Une formule (=, +, -, @) n'est jamais interprétée par le tableur.
    let v = if v.starts_with(['=', '+', '-', '@']) {
        format!("'{v}")
    } else {
        v.to_owned()
    };
    if v.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NouvelleOffre;

    #[test]
    fn documents_et_versions() {
        let mut db = Db::en_memoire().unwrap();
        let cv = db
            .ajouter_document(NatureDocument::Cv, "CV développeur", "1-v1-cv.pdf")
            .unwrap();
        let lettre = db
            .ajouter_document(NatureDocument::Lettre, "Lettre type", "2-v1-lettre.docx")
            .unwrap();
        let offre = db
            .creer_offre(&NouvelleOffre {
                intitule: "Développeur Rust".into(),
                lieu: Some("Marseille; 2e".into()),
                ..Default::default()
            })
            .unwrap();
        let c = db.suivre_offre(offre).unwrap();
        db.joindre_documents(c, &[cv, lettre]).unwrap();
        assert_eq!(db.nouvelle_version(cv, "1-v2-cv.pdf").unwrap(), 2);
        // Le CV joint reste en version 1, la lettre est retirée.
        db.joindre_documents(c, &[cv]).unwrap();
        let pj = db.pieces_jointes(c).unwrap();
        assert_eq!(pj.len(), 1);
        assert_eq!(pj[0].version, 1);
        assert!(db.supprimer_document(cv).is_err(), "joint : gardé");
        db.supprimer_document(lettre).unwrap();
        let docs = db.documents().unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].document.version, 2);
        assert_eq!(docs[0].nb_candidatures, 1);

        db.completer_candidature(c, None, None, Some("=1+1 ; à suivre"), None)
            .unwrap();
        let csv = db.export_csv().unwrap();
        let lignes: Vec<&str> = csv.lines().collect();
        assert_eq!(lignes.len(), 2);
        assert!(lignes[1].starts_with("Développeur Rust;;\"Marseille; 2e\";"));
        assert!(lignes[1].contains("À postuler"));
        assert!(lignes[1].contains("CV développeur (v1)"));
        assert!(lignes[1].ends_with("\"'=1+1 ; à suivre\""));
    }
}

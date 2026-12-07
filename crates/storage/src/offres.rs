use crate::{Db, Erreur, Resultat};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};
use unioffre_core::{Contrat, DetailsOffre, Id, Offre, Salaire, StatutOffre, Teletravail};
use unioffre_dedup::normalise_employeur;

/// Données saisies pour créer une offre (saisie ou import manuel).
#[derive(Debug, Clone, Default)]
pub struct NouvelleOffre {
    pub intitule: String,
    pub employeur_id: Option<Id>,
    pub employeur_nom: Option<String>,
    pub lieu: Option<String>,
    pub contrat: Option<Contrat>,
    pub teletravail: Option<Teletravail>,
    pub salaire: Option<Salaire>,
    pub description: Option<String>,
    pub publiee_le: Option<NaiveDate>,
    pub details: DetailsOffre,
}

const COLONNES: &str = "id, intitule, employeur_id, employeur_masque, lieu, code_commune, \
    contrat, teletravail, salaire_min, salaire_max, description, publiee_le, statut, note, \
    creee_le, modifiee_le, details";

fn parse_opt<T: std::str::FromStr>(v: Option<String>) -> Resultat<Option<T>>
where
    T::Err: std::fmt::Display,
{
    v.map(|s| s.parse::<T>().map_err(|e| Erreur::Valeur(e.to_string())))
        .transpose()
}

fn ligne_vers_offre(r: &Row<'_>) -> rusqlite::Result<(Offre, [Option<String>; 3])> {
    let salaire_min: Option<u32> = r.get(8)?;
    let salaire_max: Option<u32> = r.get(9)?;
    let offre = Offre {
        id: r.get(0)?,
        intitule: r.get(1)?,
        employeur_id: r.get(2)?,
        employeur_masque: r.get(3)?,
        lieu: r.get(4)?,
        code_commune: r.get(5)?,
        contrat: None,
        teletravail: None,
        salaire: (salaire_min.is_some() || salaire_max.is_some()).then_some(Salaire {
            min: salaire_min,
            max: salaire_max,
        }),
        description: r.get(10)?,
        publiee_le: r.get(11)?,
        details: r
            .get::<_, Option<String>>(16)?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default(),
        statut: StatutOffre::Nouvelle,
        note: r.get(13)?,
        creee_le: r.get::<_, DateTime<Utc>>(14)?,
        modifiee_le: r.get::<_, DateTime<Utc>>(15)?,
    };
    Ok((offre, [r.get(6)?, r.get(7)?, r.get(12)?]))
}

fn completer(
    (mut offre, [contrat, teletravail, statut]): (Offre, [Option<String>; 3]),
) -> Resultat<Offre> {
    offre.contrat = parse_opt(contrat)?;
    offre.teletravail = parse_opt(teletravail)?;
    offre.statut = parse_opt(statut)?.unwrap_or(StatutOffre::Nouvelle);
    Ok(offre)
}

pub(crate) fn creer_offre(conn: &Connection, n: &NouvelleOffre) -> Resultat<Id> {
    let maintenant = Utc::now();
    conn.execute(
        "INSERT INTO offres (intitule, employeur_id, lieu, contrat, teletravail, \
         salaire_min, salaire_max, description, publiee_le, creee_le, modifiee_le, details) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?11)",
        params![
            n.intitule,
            n.employeur_id,
            n.lieu,
            n.contrat.map(|c| c.code()),
            n.teletravail.map(|t| t.code()),
            n.salaire.and_then(|s| s.min),
            n.salaire.and_then(|s| s.max),
            n.description,
            n.publiee_le,
            maintenant,
            (n.details != DetailsOffre::default())
                .then(|| serde_json::to_string(&n.details))
                .transpose()
                .map_err(|e| Erreur::Valeur(e.to_string()))?,
        ],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO offres_fts (rowid, intitule, employeur, lieu, description) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, n.intitule, n.employeur_nom, n.lieu, n.description],
    )?;
    Ok(id)
}

pub(crate) fn mettre_a_jour_offre(conn: &Connection, id: Id, n: &NouvelleOffre) -> Resultat<()> {
    let details = (n.details != DetailsOffre::default())
        .then(|| serde_json::to_string(&n.details))
        .transpose()
        .map_err(|e| Erreur::Valeur(e.to_string()))?;
    let modifiees = conn.execute(
        "UPDATE offres SET intitule = ?2, employeur_id = ?3, lieu = ?4, contrat = ?5, \
         teletravail = ?6, salaire_min = ?7, salaire_max = ?8, description = ?9, \
         publiee_le = ?10, details = ?11, modifiee_le = ?12 WHERE id = ?1",
        params![
            id,
            n.intitule,
            n.employeur_id,
            n.lieu,
            n.contrat.map(|c| c.code()),
            n.teletravail.map(|t| t.code()),
            n.salaire.and_then(|s| s.min),
            n.salaire.and_then(|s| s.max),
            n.description,
            n.publiee_le,
            details,
            Utc::now(),
        ],
    )?;
    if modifiees == 0 {
        return Err(Erreur::Valeur(format!("offre {id} introuvable")));
    }
    conn.execute("DELETE FROM offres_fts WHERE rowid = ?1", [id])?;
    conn.execute(
        "INSERT INTO offres_fts (rowid, intitule, employeur, lieu, description) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, n.intitule, n.employeur_nom, n.lieu, n.description],
    )?;
    Ok(())
}

/// Retrouve un employeur par nom normalisé, ou le crée.
pub(crate) fn employeur_par_nom(
    conn: &Connection,
    nom: &str,
    site_web: Option<&str>,
) -> Resultat<Id> {
    let norme = normalise_employeur(nom);
    let existant: Option<Id> = conn
        .query_row(
            "SELECT id FROM employeurs WHERE nom_norme = ?1",
            [&norme],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existant {
        if let Some(site) = site_web {
            conn.execute(
                "UPDATE employeurs SET site_web = ?2 WHERE id = ?1 AND site_web IS NULL",
                params![id, site],
            )?;
        }
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO employeurs (nom, nom_norme, site_web) VALUES (?1, ?2, ?3)",
        params![nom.trim(), norme, site_web],
    )?;
    Ok(conn.last_insert_rowid())
}

impl Db {
    pub fn creer_offre(&self, n: &NouvelleOffre) -> Resultat<Id> {
        creer_offre(&self.conn, n)
    }

    pub fn offre(&self, id: Id) -> Resultat<Option<Offre>> {
        self.conn
            .query_row(
                &format!("SELECT {COLONNES} FROM offres WHERE id = ?1"),
                [id],
                ligne_vers_offre,
            )
            .optional()?
            .map(completer)
            .transpose()
    }

    pub fn lister_offres(&self) -> Resultat<Vec<Offre>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLONNES} FROM offres ORDER BY modifiee_le DESC"
        ))?;
        let lignes = stmt.query_map([], ligne_vers_offre)?;
        lignes.map(|l| completer(l?)).collect()
    }

    pub fn changer_statut(&self, id: Id, statut: StatutOffre) -> Resultat<()> {
        self.conn.execute(
            "UPDATE offres SET statut = ?2, modifiee_le = ?3 WHERE id = ?1",
            params![id, statut.code(), Utc::now()],
        )?;
        Ok(())
    }

    pub fn supprimer_offre(&self, id: Id) -> Resultat<()> {
        self.conn
            .execute("DELETE FROM offres_fts WHERE rowid = ?1", [id])?;
        self.conn
            .execute("DELETE FROM offres WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Recherche plein texte (syntaxe FTS5 simplifiée : chaque mot est un préfixe).
    pub fn rechercher_offres(&self, requete: &str) -> Resultat<Vec<Offre>> {
        let fts = requete
            .split_whitespace()
            .map(|m| format!("\"{}\"*", m.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" ");
        if fts.is_empty() {
            return self.lister_offres();
        }
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {} FROM offres_fts JOIN offres o ON o.id = offres_fts.rowid \
             WHERE offres_fts MATCH ?1 ORDER BY rank",
            COLONNES
                .split(", ")
                .map(|c| format!("o.{c}"))
                .collect::<Vec<_>>()
                .join(", ")
        ))?;
        let lignes = stmt.query_map([fts], ligne_vers_offre)?;
        lignes.map(|l| completer(l?)).collect()
    }

    pub fn compter_offres(&self) -> Resultat<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM offres", [], |r| r.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple(intitule: &str, description: &str) -> NouvelleOffre {
        NouvelleOffre {
            intitule: intitule.into(),
            employeur_nom: Some("Nordlys Logiciels".into()),
            lieu: Some("Lyon (69)".into()),
            contrat: Some(Contrat::Cdi),
            teletravail: Some(Teletravail::Hybride),
            salaire: Some(Salaire {
                min: Some(48_000),
                max: Some(58_000),
            }),
            description: Some(description.into()),
            ..Default::default()
        }
    }

    #[test]
    fn creer_lire_changer_statut() {
        let db = Db::en_memoire().unwrap();
        let id = db
            .creer_offre(&exemple("Développeur Rust", "Services backend"))
            .unwrap();
        let o = db.offre(id).unwrap().unwrap();
        assert_eq!(o.intitule, "Développeur Rust");
        assert_eq!(o.contrat, Some(Contrat::Cdi));
        assert_eq!(o.statut, StatutOffre::Nouvelle);
        db.changer_statut(id, StatutOffre::Favori).unwrap();
        assert_eq!(db.offre(id).unwrap().unwrap().statut, StatutOffre::Favori);
        assert_eq!(db.compter_offres().unwrap(), 1);
    }

    #[test]
    fn recherche_plein_texte_sans_accents() {
        let db = Db::en_memoire().unwrap();
        db.creer_offre(&exemple("Développeur Rust", "Équipe logistique"))
            .unwrap();
        db.creer_offre(&exemple("Comptable", "Clôtures mensuelles"))
            .unwrap();
        let r = db.rechercher_offres("developpeur").unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].intitule, "Développeur Rust");
        assert_eq!(db.rechercher_offres("equip").unwrap().len(), 1);
        assert_eq!(db.rechercher_offres("nordlys").unwrap().len(), 2);
        assert_eq!(db.rechercher_offres("").unwrap().len(), 2);
    }

    #[test]
    fn suppression() {
        let db = Db::en_memoire().unwrap();
        let id = db.creer_offre(&exemple("Comptable", "x")).unwrap();
        db.supprimer_offre(id).unwrap();
        assert!(db.offre(id).unwrap().is_none());
        assert!(db.rechercher_offres("comptable").unwrap().is_empty());
    }
}

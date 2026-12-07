//! Base locale SQLite d'Unioffre Emploi.
//!
//! Un seul fichier `data.db` dans le dossier de données de l'utilisateur,
//! sauvegardable tel quel. Les migrations sont appliquées à l'ouverture.

mod a_faire;
mod candidatures;
mod documents;
mod import;
mod offres;
mod rapprochement;

pub use a_faire::{AFaire, Bilan, Rappel, SAUVEGARDES_GARDEES, sauvegardes};
pub use candidatures::CarteSuivi;
pub use documents::{DocumentVue, PieceJointe};
pub use import::{OffreSemblable, OffreVue, ResultatImport, SourceVue};

pub use offres::NouvelleOffre;

use rusqlite::Connection;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("erreur SQLite : {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("valeur invalide en base : {0}")]
    Valeur(String),
}

pub type Resultat<T> = Result<T, Erreur>;

/// Migrations, dans l'ordre. L'index + 1 est stocké dans `PRAGMA user_version`.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_details.sql"),
    include_str!("../migrations/0003_suivi.sql"),
    include_str!("../migrations/0004_semblables.sql"),
    include_str!("../migrations/0005_distinctes.sql"),
    include_str!("../migrations/0006_entretien.sql"),
];

pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    /// Ouvre (ou crée) la base au chemin donné et applique les migrations.
    pub fn ouvrir(chemin: &Path) -> Resultat<Self> {
        Self::preparer(Connection::open(chemin)?)
    }

    /// Base en mémoire, pour les tests.
    pub fn en_memoire() -> Resultat<Self> {
        Self::preparer(Connection::open_in_memory()?)
    }

    fn preparer(conn: Connection) -> Resultat<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut db = Db { conn };
        db.migrer()?;
        Ok(db)
    }

    pub fn version_schema(&self) -> Resultat<u32> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    fn migrer(&mut self) -> Resultat<()> {
        let actuelle = self.version_schema()? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(actuelle) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as u32)?;
            tx.commit()?;
            tracing::info!(version = i + 1, "migration appliquée");
        }
        Ok(())
    }

    /// Copie cohérente de la base vers `destination` (avant une mise à jour, par exemple).
    pub fn sauvegarder(&self, destination: &Path) -> Resultat<()> {
        if destination.exists() {
            std::fs::remove_file(destination).map_err(|e| {
                Erreur::Valeur(format!("suppression de l'ancienne sauvegarde : {e}"))
            })?;
        }
        let chemin = destination
            .to_str()
            .ok_or_else(|| Erreur::Valeur("chemin de sauvegarde non UTF-8".into()))?;
        self.conn.execute("VACUUM INTO ?1", [chemin])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_appliquees() {
        let db = Db::en_memoire().unwrap();
        assert_eq!(db.version_schema().unwrap(), MIGRATIONS.len() as u32);
    }

    #[test]
    fn reouverture_idempotente() {
        let dir = std::env::temp_dir().join(format!("unioffre-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let chemin = dir.join("data.db");
        drop(Db::ouvrir(&chemin).unwrap());
        let db = Db::ouvrir(&chemin).unwrap();
        assert_eq!(db.version_schema().unwrap(), MIGRATIONS.len() as u32);
        let sauvegarde = dir.join("data.backup.db");
        db.sauvegarder(&sauvegarde).unwrap();
        assert!(sauvegarde.exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}

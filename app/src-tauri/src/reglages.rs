//! Réglages lus par la partie Rust au lancement (avant l'affichage de la
//! fenêtre), stockés dans `reglages.json` à côté de la base.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Au lancement automatique avec Windows, rester dans la zone de notification.
    pub demarrer_reduit: bool,
}

pub fn chemin(dossier: &Path) -> PathBuf {
    dossier.join("reglages.json")
}

impl Reglages {
    /// Lit les réglages ; un fichier absent ou illisible donne les valeurs par défaut.
    pub fn lire(dossier: &Path) -> Self {
        std::fs::read_to_string(chemin(dossier))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn ecrire(&self, dossier: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(chemin(dossier), json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_et_defaut() {
        let dir = std::env::temp_dir().join(format!("unioffre-reglages-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Reglages::lire(&dir), Reglages::default());
        let r = Reglages {
            demarrer_reduit: true,
        };
        r.ecrire(&dir).unwrap();
        assert_eq!(Reglages::lire(&dir), r);
        std::fs::write(chemin(&dir), "pas du json").unwrap();
        assert_eq!(Reglages::lire(&dir), Reglages::default());
        std::fs::remove_dir_all(&dir).ok();
    }
}

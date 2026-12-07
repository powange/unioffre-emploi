//! Réglages lus par la partie Rust au lancement (avant l'affichage de la
//! fenêtre), stockés dans `reglages.json` à côté de la base.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Au lancement automatique avec Windows, rester dans la zone de notification.
    pub demarrer_reduit: bool,
    /// Garder les connexions aux plateformes d'un lancement à l'autre : les
    /// cookies « de session » du panneau de recherche sont rendus durables.
    pub rester_connecte: bool,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            demarrer_reduit: false,
            rester_connecte: true,
        }
    }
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
            rester_connecte: false,
        };
        r.ecrire(&dir).unwrap();
        assert_eq!(Reglages::lire(&dir), r);
        // Ancien fichier sans le réglage : valeur par défaut (rester connecté).
        std::fs::write(chemin(&dir), r#"{"demarrer_reduit":true}"#).unwrap();
        assert!(Reglages::lire(&dir).rester_connecte);
        std::fs::write(chemin(&dir), "pas du json").unwrap();
        assert_eq!(Reglages::lire(&dir), Reglages::default());
        std::fs::remove_dir_all(&dir).ok();
    }
}

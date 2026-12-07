//! Déduplication des offres entre plateformes.
//!
//! Étapes (de la plus sûre à la plus floue) : identifiant de source,
//! lien de candidature ou référence, puis score pondéré sur des candidats
//! présélectionnés. Ce module fournit les briques : normalisation,
//! empreintes MinHash et score.

mod minhash;
mod normalise;

pub use minhash::{MinHash, jaccard_estime};
pub use normalise::{
    normalise_employeur, normalise_intitule, normalise_texte, sans_accents, shingles,
};

/// Seuils de décision (points de départ, à calibrer sur de vraies annonces).
pub const SEUIL_FUSION: f64 = 0.85;
pub const SEUIL_SUGGESTION: f64 = 0.65;

/// Similarités partielles entre deux annonces, chacune dans `[0, 1]`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Similarites {
    pub description: f64,
    pub intitule: f64,
    pub lieu: f64,
    pub contrat: f64,
    pub salaire: f64,
}

impl Similarites {
    /// Score pondéré : description 40 %, intitulé 30 %, lieu, contrat et salaire 10 % chacun.
    pub fn score(&self) -> f64 {
        0.40 * self.description
            + 0.30 * self.intitule
            + 0.10 * self.lieu
            + 0.10 * self.contrat
            + 0.10 * self.salaire
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Même offre : fusion automatique.
    Fusion,
    /// « Ces annonces semblent identiques » : à confirmer par l'utilisateur.
    Suggestion,
    /// Offre distincte.
    Distincte,
}

pub fn decide(score: f64) -> Decision {
    if score >= SEUIL_FUSION {
        Decision::Fusion
    } else if score >= SEUIL_SUGGESTION {
        Decision::Suggestion
    } else {
        Decision::Distincte
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ponderation_totale_vaut_un() {
        let s = Similarites {
            description: 1.0,
            intitule: 1.0,
            lieu: 1.0,
            contrat: 1.0,
            salaire: 1.0,
        };
        assert!((s.score() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn seuils() {
        assert_eq!(decide(0.9), Decision::Fusion);
        assert_eq!(decide(0.85), Decision::Fusion);
        assert_eq!(decide(0.7), Decision::Suggestion);
        assert_eq!(decide(0.2), Decision::Distincte);
    }
}

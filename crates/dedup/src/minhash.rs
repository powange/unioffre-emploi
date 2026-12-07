use std::collections::HashSet;

/// Signature MinHash d'un ensemble de shingles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinHash(pub Vec<u64>);

/// FNV-1a 64 bits : stable d'une version de Rust à l'autre, contrairement
/// au hasher par défaut, ce qui permet de stocker les signatures en base.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Mélange de bits (splitmix64) pour dériver `n` fonctions de hachage indépendantes.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl MinHash {
    pub const TAILLE_DEFAUT: usize = 128;

    pub fn new(shingles: &HashSet<String>, taille: usize) -> Self {
        let mut sig = vec![u64::MAX; taille];
        for s in shingles {
            let base = fnv1a(s.as_bytes());
            for (i, slot) in sig.iter_mut().enumerate() {
                let h = mix(base ^ mix(i as u64));
                if h < *slot {
                    *slot = h;
                }
            }
        }
        MinHash(sig)
    }
}

/// Estimation de la similarité de Jaccard entre deux signatures de même taille.
pub fn jaccard_estime(a: &MinHash, b: &MinHash) -> f64 {
    if a.0.is_empty() || a.0.len() != b.0.len() {
        return 0.0;
    }
    if a.0.iter().all(|v| *v == u64::MAX) || b.0.iter().all(|v| *v == u64::MAX) {
        return 0.0;
    }
    let egaux = a.0.iter().zip(&b.0).filter(|(x, y)| x == y).count();
    egaux as f64 / a.0.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{normalise_texte, shingles};

    fn sig(t: &str) -> MinHash {
        MinHash::new(&shingles(&normalise_texte(t), 5), MinHash::TAILLE_DEFAUT)
    }

    const DESC: &str = "Au sein d'une équipe de huit personnes, vous concevez et maintenez \
        les services backend en Rust qui alimentent notre plateforme logistique. Vous \
        participez aux revues de code, à l'astreinte et à l'amélioration continue de la \
        chaîne d'intégration. Télétravail deux jours par semaine, locaux à Lyon Part-Dieu.";

    #[test]
    fn textes_identiques() {
        assert_eq!(jaccard_estime(&sig(DESC), &sig(DESC)), 1.0);
    }

    #[test]
    fn texte_reformate_reste_proche() {
        let variante = format!("<p>{}</p>\n\nPostulez vite !", DESC.to_uppercase());
        assert!(jaccard_estime(&sig(DESC), &sig(&variante)) > 0.8);
    }

    #[test]
    fn textes_differents() {
        let autre = "Nous recherchons un comptable confirmé pour tenir la comptabilité \
            générale et analytique de nos trois filiales, préparer les clôtures \
            mensuelles et assister le directeur financier dans le reporting.";
        assert!(jaccard_estime(&sig(DESC), &sig(autre)) < 0.1);
    }

    #[test]
    fn vide() {
        assert_eq!(jaccard_estime(&sig(""), &sig("")), 0.0);
    }
}

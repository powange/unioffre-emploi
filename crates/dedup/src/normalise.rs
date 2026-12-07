use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

/// Retire les accents (décomposition NFD puis suppression des diacritiques).
pub fn sans_accents(s: &str) -> String {
    s.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect()
}

/// Minuscules, sans accents, ponctuation remplacée par des espaces, espaces compactés.
pub fn normalise_texte(s: &str) -> String {
    let s = sans_accents(&s.to_lowercase());
    let mut out = String::with_capacity(s.len());
    let mut espace = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            espace = false;
        } else if !espace {
            out.push(' ');
            espace = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

const FORMES_JURIDIQUES: &[&str] = &[
    "sas", "sasu", "sarl", "eurl", "sa", "sca", "snc", "sci", "scop", "groupe", "group", "france",
    "inc", "ltd", "gmbh",
];

/// Nom d'employeur comparable : sans accents, sans forme juridique.
pub fn normalise_employeur(nom: &str) -> String {
    // « S.A. » → « SA » avant normalisation, pour reconnaître la forme juridique.
    normalise_texte(&nom.replace('.', ""))
        .split(' ')
        .filter(|m| !m.is_empty() && !FORMES_JURIDIQUES.contains(m))
        .collect::<Vec<_>>()
        .join(" ")
}

// Les plus longues d'abord : « f h x » doit partir avant « f h ».
const MARQUES_GENRE: &[&str] = &[
    "h f x", "f h x", "h f n", "f h n", "x f m", "f m x", "m f x", "x f h", "h f", "f h", "f m",
    "m f", "hf", "fh",
];

const ABREVIATIONS: &[(&str, &str)] = &[
    ("dev", "developpeur"),
    ("developer", "developpeur"),
    ("devops", "devops"),
    ("ing", "ingenieur"),
    ("resp", "responsable"),
    ("cdp", "chef de projet"),
    ("assist", "assistant"),
];

/// Intitulé comparable : sans marque de genre (H/F, F/H/X…), abréviations développées.
///
/// Les niveaux (« Senior », « Junior ») sont conservés : ils distinguent deux postes.
pub fn normalise_intitule(intitule: &str) -> String {
    let mut t = format!(" {} ", normalise_texte(intitule));
    for marque in MARQUES_GENRE {
        t = t.replace(&format!(" {marque} "), " ");
    }
    t.split_whitespace()
        .map(|m| {
            ABREVIATIONS
                .iter()
                .find(|(a, _)| *a == m)
                .map_or(m, |(_, long)| *long)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Groupes de `k` mots consécutifs du texte normalisé (shingles).
pub fn shingles(texte: &str, k: usize) -> HashSet<String> {
    let mots: Vec<&str> = texte.split_whitespace().collect();
    if mots.is_empty() || k == 0 {
        return HashSet::new();
    }
    if mots.len() < k {
        return HashSet::from([mots.join(" ")]);
    }
    mots.windows(k).map(|w| w.join(" ")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_et_ponctuation() {
        assert_eq!(
            normalise_texte("  Développeur·se — Rust !"),
            "developpeur se rust"
        );
    }

    #[test]
    fn employeur_sans_forme_juridique() {
        assert_eq!(
            normalise_employeur("Nordlys Logiciels SAS"),
            "nordlys logiciels"
        );
        assert_eq!(normalise_employeur("Groupe Électra S.A."), "electra");
    }

    #[test]
    fn intitule_sans_genre() {
        assert_eq!(
            normalise_intitule("Dév Rust Senior (H/F)"),
            "developpeur rust senior"
        );
        assert_eq!(
            normalise_intitule("Customer Engineering Manager (x/f/m)"),
            "customer engineering manager"
        );
        assert_eq!(
            normalise_intitule("Développeur Rust senior F/H/X"),
            "developpeur rust senior"
        );
    }

    #[test]
    fn shingles_de_cinq_mots() {
        let s = shingles("un deux trois quatre cinq six", 5);
        assert_eq!(s.len(), 2);
        assert!(s.contains("deux trois quatre cinq six"));
        assert_eq!(shingles("court", 5).len(), 1);
    }
}

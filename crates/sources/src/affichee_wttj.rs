//! Page d'offre Welcome to the Jungle telle qu'affichée : complète le JSON-LD
//! (incomplet) avec le texte visible : en-tête (« Télétravail fréquent »,
//! « Salaire : … », « > 2 ans », « Bac +5 »), « Les compétences que l'on
//! cherche » et le bloc « Votre nouvelle entreprise ».

use crate::AnnonceBrute;
use unioffre_core::Teletravail;

fn propre(l: &str) -> String {
    l.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Télétravail affiché par WTTJ (« Télétravail occasionnel / fréquent / total »).
pub(crate) fn teletravail(texte: &str) -> Option<Teletravail> {
    texte.lines().find_map(|l| {
        let b = propre(l).to_lowercase();
        match b.as_str() {
            "télétravail total" => Some(Teletravail::Total),
            "télétravail fréquent" | "télétravail occasionnel" => Some(Teletravail::Hybride),
            "télétravail non autorisé" | "pas de télétravail" => Some(Teletravail::SurSite),
            _ => None,
        }
    })
}

/// Lignes qui suivent `titre` jusqu'à l'une des `fins` (exclue).
fn section<'a>(lignes: &'a [String], titre: &str, fins: &[&str]) -> Vec<&'a str> {
    let Some(i) = lignes
        .iter()
        .position(|l| l.to_lowercase().starts_with(titre))
    else {
        return Vec::new();
    };
    lignes[i + 1..]
        .iter()
        .take_while(|l| {
            let b = l.to_lowercase();
            !fins.iter().any(|f| b.starts_with(f))
        })
        .map(String::as_str)
        .collect()
}

const FINS: &[&str] = &[
    "les compétences que l'on cherche",
    "les compétences que l’on cherche",
    "votre nouvelle entreprise",
    "vos missions au quotidien",
    "le poste",
    "descriptif du poste",
    "profil recherché",
    "déroulement des entretiens",
    "envie d'en savoir plus",
    "envie d’en savoir plus",
];

/// Complète l'annonce avec ce que montre la page (sans écraser ce qui est rempli).
pub fn completer(a: &mut AnnonceBrute, texte: &str) {
    let lignes: Vec<String> = texte
        .lines()
        .map(propre)
        .filter(|l| !l.is_empty())
        .collect();
    if a.teletravail.is_none() {
        a.teletravail = teletravail(texte);
    }
    // En-tête : avant « Les compétences… » ou « Votre nouvelle entreprise ».
    let fin_entete = lignes
        .iter()
        .position(|l| FINS.iter().any(|f| l.to_lowercase().starts_with(f)))
        .unwrap_or(lignes.len().min(30));
    let d = &mut a.details;
    for l in &lignes[..fin_entete] {
        let b = l.to_lowercase();
        if let Some(s) = l
            .strip_prefix("Salaire : ")
            .or_else(|| l.strip_prefix("Salaire: "))
        {
            if !s.to_lowercase().contains("non spécifié") && d.salaire_texte.is_none() {
                d.salaire_texte = Some(s.trim().to_owned());
            }
        } else if (b.starts_with("> ") || b.starts_with("< ")) && b.contains("an") {
            d.experience = Some(l.clone());
        } else if b.starts_with("bac") || b == "doctorat" || b.starts_with("sans diplôme") {
            d.qualification = Some(l.clone());
        }
    }
    let competences = section(&lignes, "les compétences que l", &FINS[2..]);
    if d.competences.is_none() && !competences.is_empty() {
        d.competences = Some(competences.join("\n"));
    }
    // « Votre nouvelle entreprise » : effectif, secteurs, âge moyen, création, présentation.
    let entreprise = section(&lignes, "votre nouvelle entreprise", &FINS[3..]);
    let mut secteurs = Vec::new();
    let mut presentation = Vec::new();
    let mut infos = Vec::new();
    for l in entreprise {
        let b = l.to_lowercase();
        if b.ends_with("collaborateurs") || b.ends_with("salariés") {
            d.employeur_effectif.get_or_insert_with(|| l.to_owned());
        } else if b.starts_with("âge moyen")
            || b.starts_with("créée en")
            || b.starts_with("parité")
            || b.starts_with("chiffre d'affaires")
        {
            infos.push(l);
        } else if l.chars().count() <= 40 && !l.ends_with('.') && presentation.is_empty() {
            secteurs.push(l);
        } else {
            presentation.push(l);
        }
    }
    if d.employeur_secteur.is_none() && !secteurs.is_empty() {
        d.employeur_secteur = Some(secteurs.join(", "));
    }
    if d.employeur_description.is_none() && !(presentation.is_empty() && infos.is_empty()) {
        let mut p = presentation.join("\n");
        if !infos.is_empty() {
            p = format!("{}\n\n{}", infos.join(" · "), p).trim().to_owned();
        }
        d.employeur_description = Some(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "Retour\nHead of Customer Care – CDI\nSavour\n\nGestion des plateformes.\n\nEnregistrer\nPostuler\nCDI\nMarseille\nTélétravail fréquent\nSalaire : non spécifié\n> 2 ans\nBac +5\nil y a environ 13 heures\nLes compétences que l'on cherche\nAssurance qualité\nGestion d'équipe\nVotre nouvelle entreprise\n47 collaborateurs\nDigital Marketing / Data Marketing\nFoodTech\nÂge moyen : 26\nCréée en 2022\n\nSAVOUR permet aux franchisés de déléguer la gestion de leurs plateformes.\n\nVos missions au quotidien\nTon rôle.";

    #[test]
    fn page_wttj() {
        let mut a = AnnonceBrute::default();
        a.details.qualification = Some("postgraduate degree".into());
        completer(&mut a, PAGE);
        assert_eq!(a.teletravail, Some(Teletravail::Hybride));
        let d = &a.details;
        assert_eq!(d.salaire_texte, None);
        assert_eq!(d.experience.as_deref(), Some("> 2 ans"));
        assert_eq!(d.qualification.as_deref(), Some("Bac +5"));
        assert_eq!(
            d.competences.as_deref(),
            Some("Assurance qualité\nGestion d'équipe")
        );
        assert_eq!(d.employeur_effectif.as_deref(), Some("47 collaborateurs"));
        assert_eq!(
            d.employeur_secteur.as_deref(),
            Some("Digital Marketing / Data Marketing, FoodTech")
        );
        let p = d.employeur_description.as_deref().unwrap();
        assert!(p.starts_with("Âge moyen : 26 · Créée en 2022"), "{p}");
        assert!(p.ends_with("de leurs plateformes."), "{p}");
    }

    #[test]
    fn carte_wttj() {
        let mut a = AnnonceBrute::default();
        completer(
            &mut a,
            "Collaborateur comptable\nBDO France\nCDI\nTélétravail occasionnel\n33K € + par an\nMarseille",
        );
        assert_eq!(a.teletravail, Some(Teletravail::Hybride));
    }
}

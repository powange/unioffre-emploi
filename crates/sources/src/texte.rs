//! Analyse d'un texte d'offre collé par l'utilisateur (repli quand la page
//! n'est pas lisible, par exemple LinkedIn qui exige une connexion).

use crate::{AnnonceBrute, id_depuis_url, source_depuis_url, url_normalisee};
use unioffre_core::{Contrat, Teletravail};

/// Devine contrat et télétravail à partir de mots-clés.
pub fn deviner_details(texte: &str) -> AnnonceBrute {
    // Mots séparés par une seule espace, ponctuation retirée : « CDI, » → « cdi ».
    let mots: String = texte
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let bas = format!(
        " {} ",
        mots.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    let contient = |motifs: &[&str]| motifs.iter().any(|m| bas.contains(&format!(" {m} ")));
    let contrat = if contient(&["cdi", "contrat à durée indéterminée", "permanent"]) {
        Some(Contrat::Cdi)
    } else if contient(&["cdd", "contrat à durée déterminée"]) {
        Some(Contrat::Cdd)
    } else if contient(&[
        "alternance",
        "apprentissage",
        "contrat de professionnalisation",
    ]) {
        Some(Contrat::Alternance)
    } else if contient(&["stage", "stagiaire", "internship"]) {
        Some(Contrat::Stage)
    } else if contient(&["intérim", "interim", "mission temporaire"]) {
        Some(Contrat::Interim)
    } else if contient(&["freelance", "indépendant", "portage salarial"]) {
        Some(Contrat::Freelance)
    } else {
        None
    };
    let teletravail = if contient(&[
        "full remote",
        "télétravail total",
        "100 télétravail",
        "entièrement à distance",
        "télétravail complet",
    ]) {
        Some(Teletravail::Total)
    } else if contient(&["hybride", "hybrid", "télétravail", "teletravail", "remote"]) {
        Some(Teletravail::Hybride)
    } else if contient(&["sur site", "on site", "présentiel"]) {
        Some(Teletravail::SurSite)
    } else {
        None
    };
    AnnonceBrute {
        contrat,
        teletravail,
        ..Default::default()
    }
}

/// Lignes d'interface fréquentes dans un copier-coller de page, à ignorer pour l'intitulé.
const BRUIT: &[&str] = &[
    "accueil",
    "offres d'emploi",
    "emplois",
    "postuler",
    "candidature simplifiée",
    "enregistrer",
    "partager",
    "retour",
    "menu",
    "s'identifier",
    "se connecter",
    "rechercher",
    "afficher plus",
    "voir plus",
    "promu",
    "sauvegarder",
    "signaler cette offre",
];

/// Lignes d'interface LinkedIn (« Faites partie des 25 premiers candidats »…).
fn est_bruit(l: &str) -> bool {
    let b = l.to_lowercase();
    BRUIT.contains(&b.as_str())
        || b.starts_with("faites partie des")
        || b.contains("candidats")
            && (b.starts_with("plus de") || b.chars().next().is_some_and(|c| c.is_ascii_digit()))
        || b.starts_with("il y a ") && b.chars().count() < 40
        || b.starts_with("republié")
}

/// « Libellé : valeur » ou « Libellé » puis la valeur sur la ligne suivante.
fn rubrique(lignes: &[&str], libelle: &str) -> Option<String> {
    let lib = libelle.to_lowercase();
    lignes
        .iter()
        .enumerate()
        .find_map(|(i, l)| {
            let b = l.to_lowercase();
            if b == lib {
                lignes.get(i + 1).map(|v| v.to_string())
            } else {
                b.strip_prefix(&lib)
                    .filter(|r| r.trim_start().starts_with(':'))
                    .map(|_| l.split_once(':').map_or("", |(_, v)| v).trim().to_owned())
            }
        })
        .filter(|v| !v.is_empty())
}

pub fn analyser(texte: &str, url: Option<&str>) -> AnnonceBrute {
    let lignes: Vec<&str> = texte
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let intitule = lignes
        .iter()
        .find(|l| l.chars().count() >= 4 && l.chars().count() <= 150 && !est_bruit(l))
        .map(|l| (*l).to_owned())
        .unwrap_or_default();
    let mut a = deviner_details(texte);
    let propres: Vec<&str> = lignes.iter().copied().filter(|l| !est_bruit(l)).collect();
    a.description = Some(propres.join("\n")).filter(|d| !d.is_empty());
    // LinkedIn : l'employeur et le lieu suivent l'intitulé, sur une ligne
    // « Employeur · Lieu » ou sur deux lignes.
    if url.is_some_and(|u| u.contains("linkedin.com"))
        && let Some(i) = propres.iter().position(|l| *l == intitule)
    {
        // L'intitulé est parfois répété (lien + titre de la carte).
        let mut i = i;
        while propres.get(i + 1) == Some(&intitule.as_str()) {
            i += 1;
        }
        let court = |l: &str| l.chars().count() <= 80 && !l.ends_with('.');
        match propres.get(i + 1).filter(|l| court(l)) {
            Some(l) if l.contains(" · ") => {
                let mut p = l.split(" · ");
                a.employeur_nom = p.next().map(|e| e.trim().to_owned());
                a.lieu = p
                    .next()
                    .map(|v| v.split(',').next().unwrap_or(v).trim().to_owned());
            }
            Some(l) => {
                a.employeur_nom = Some(l.trim().to_owned());
                // « Marseille, Provence-Alpes-Côte d’Azur, France · il y a 3 jours · 48 personnes… »
                a.lieu = propres
                    .get(i + 2)
                    .map(|l| l.split(" · ").next().unwrap_or(l).trim())
                    .filter(|l| court(l))
                    .filter(|v| !v.chars().any(|c| c.is_ascii_digit()) || v.contains('('))
                    .map(|v| v.split(',').next().unwrap_or(v).trim().to_owned());
            }
            None => {}
        }
        a.details.duree_travail = rubrique(&propres, "Temps de travail hebdomadaire")
            .or_else(|| rubrique(&propres, "Type d'emploi"));
        a.details.employeur_secteur = rubrique(&propres, "Secteurs");
        a.details.metier = rubrique(&propres, "Fonction");
    }
    a.intitule = intitule;
    if let Some(u) = url.map(str::trim).filter(|u| !u.is_empty()) {
        a.source = Some(source_depuis_url(u));
        a.id_source = id_depuis_url(u);
        a.url = Some(url_normalisee(u));
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use unioffre_core::Source;

    #[test]
    fn texte_linkedin_colle() {
        let t = "\n  Enregistrer\nDéveloppeur Rust senior\nNordlys Logiciels · Lyon, Auvergne-Rhône-Alpes, France\nHybride  Temps plein\n\nÀ propos de l'offre d'emploi\nCDI, équipe de 8 personnes.";
        let a = analyser(
            t,
            Some("https://www.linkedin.com/jobs/view/4123456789/?trk=x"),
        );
        assert_eq!(a.intitule, "Développeur Rust senior");
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        assert_eq!(a.teletravail, Some(Teletravail::Hybride));
        assert_eq!(a.source, Some(Source::LinkedIn));
        assert_eq!(a.employeur_nom.as_deref(), Some("Nordlys Logiciels"));
        assert_eq!(a.lieu.as_deref(), Some("Lyon"));
        assert!(!a.description.unwrap().contains("Enregistrer"));
        assert_eq!(a.id_source.as_deref(), Some("4123456789"));
        assert_eq!(
            a.url.as_deref(),
            Some("https://www.linkedin.com/jobs/view/4123456789/")
        );
    }

    #[test]
    fn volet_linkedin_connecte() {
        let t = "Développeur Back-End PHP H/F\nSynanto\nMarseille, Provence-Alpes-Côte d’Azur, France · il y a 3 jours · 48 personnes ont cliqué sur Postuler\nRéponses gérées en dehors de LinkedIn\nHybride\nTemps plein\nÀ propos de l’offre d’emploi\nSynanto est une ESN à taille humaine.";
        let a = analyser(t, Some("https://www.linkedin.com/jobs/view/4312345678/"));
        assert_eq!(a.intitule, "Développeur Back-End PHP H/F");
        assert_eq!(a.employeur_nom.as_deref(), Some("Synanto"));
        assert_eq!(a.lieu.as_deref(), Some("Marseille"));
        assert_eq!(a.teletravail, Some(Teletravail::Hybride));
    }

    #[test]
    fn texte_vide() {
        let a = analyser("   \n ", None);
        assert!(a.intitule.is_empty());
        assert!(a.description.is_none());
    }

    #[test]
    fn linkedin_sur_plusieurs_lignes() {
        let t = "Comptable confirmé H/F\nMARIETTON DEVELOPPEMENT\nAix-en-Provence\nPostuler\nEnregistrer\nFaites partie des 25 premiers candidats\nTemps de travail hebdomadaire : 39 heures\nSecteurs\nImmobilier\nCDI, poste basé à Aix.";
        let a = analyser(
            t,
            Some("https://fr.linkedin.com/jobs/view/comptable-confirme-123"),
        );
        assert_eq!(a.intitule, "Comptable confirmé H/F");
        assert_eq!(a.employeur_nom.as_deref(), Some("MARIETTON DEVELOPPEMENT"));
        assert_eq!(a.lieu.as_deref(), Some("Aix-en-Provence"));
        assert_eq!(a.details.duree_travail.as_deref(), Some("39 heures"));
        assert_eq!(a.details.employeur_secteur.as_deref(), Some("Immobilier"));
        let d = a.description.unwrap();
        assert!(
            !d.contains("Postuler") && !d.contains("premiers candidats"),
            "{d}"
        );
    }
}

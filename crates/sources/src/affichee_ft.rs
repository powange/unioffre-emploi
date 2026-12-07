//! Page d'offre France Travail telle qu'affichée (texte visible du volet de
//! détail) : sections « Profil souhaité », « Critères de l'offre »,
//! « L'employeur », et descriptif (qui contient parfois des `\n` littéraux).

use crate::AnnonceBrute;
use crate::metadonnees::salaire_france_travail;
use crate::texte::deviner_details;

const SECTIONS: &[&str] = &[
    "profil souhaité",
    "critères de l'offre",
    "l'employeur",
    "informations complémentaires",
    "compétences",
    "savoir-être professionnels",
    "formation",
    "permis",
    "langue",
];

fn normalise(l: &str) -> String {
    l.trim().replace('’', "'").to_lowercase()
}

/// Valeur d'un libellé : « Libellé valeur » sur la même ligne, ou la ligne suivante.
fn valeur(lignes: &[String], libelle: &str) -> Option<String> {
    let lib = libelle.to_lowercase();
    lignes
        .iter()
        .enumerate()
        .find_map(|(i, l)| {
            let bas = normalise(l);
            if bas == lib {
                lignes.get(i + 1).map(|v| v.trim().to_owned())
            } else if let Some(reste) = bas.strip_prefix(&lib)
                && reste.starts_with([' ', ':'])
            {
                let n = l.trim().chars().count() - reste.chars().count();
                Some(
                    l.trim()
                        .chars()
                        .skip(n)
                        .collect::<String>()
                        .trim_start_matches([' ', ':'])
                        .trim()
                        .to_owned(),
                )
            } else {
                None
            }
        })
        .filter(|v| !v.is_empty())
}

/// Analyse le texte visible d'une offre France Travail.
pub fn analyser(texte: &str, titre: &str) -> AnnonceBrute {
    let texte = texte.replace("\\n", "\n").replace("\\t", " ");
    let lignes: Vec<String> = texte
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect();

    let mut a = deviner_details(&texte);
    a.intitule = titre.trim().to_owned();

    // Descriptif : après l'en-tête (« Actualisée le … » / « Publié le … ») et
    // jusqu'à la première section.
    let debut = lignes
        .iter()
        .position(|l| {
            let b = normalise(l);
            b.starts_with("actualisée le")
                || b.starts_with("publié le")
                || b.starts_with("offre publiée")
        })
        .map(|i| i + 1)
        .or_else(|| {
            lignes
                .iter()
                .position(|l| l.trim() == a.intitule)
                .map(|i| i + 1)
        })
        .unwrap_or(0);
    let fin = lignes
        .iter()
        .enumerate()
        .skip(debut)
        .find(|(_, l)| SECTIONS.contains(&normalise(l).as_str()))
        .map_or(lignes.len(), |(i, _)| i);
    let descriptif: Vec<&str> = lignes[debut..fin]
        .iter()
        .map(String::as_str)
        .filter(|l| !l.eq_ignore_ascii_case("localiser avec mappy"))
        .collect();

    // L'employeur : ligne qui suit le titre de section.
    if let Some(i) = lignes.iter().position(|l| normalise(l) == "l'employeur") {
        a.employeur_nom = lignes
            .get(i + 1)
            .map(|e| e.trim().to_owned())
            .filter(|e| !e.is_empty());
    }
    if let Some(lieu) = valeur(&lignes, "Lieu de travail") {
        // « 13 - Marseille 15e Arrondissement » → « Marseille 15e Arrondissement (13) »
        a.lieu = Some(match lieu.split_once(" - ") {
            Some((dpt, ville)) if dpt.len() <= 3 => format!("{ville} ({dpt})"),
            _ => lieu,
        });
    }
    let salaire = valeur(&lignes, "Salaire");
    if let Some(s) = &salaire {
        a.salaire = salaire_france_travail(&format!("Salaire : {s}")).or(a.salaire);
    }

    let mut complements = Vec::new();
    for (lib, cle) in [
        ("Expérience", "Expérience"),
        ("Qualification", "Qualification"),
        ("Contrat", "Contrat"),
        ("Durée du travail", "Durée du travail"),
        ("Intitulé métier", "Métier"),
    ] {
        if let Some(v) = valeur(&lignes, lib) {
            complements.push(format!("{cle} : {v}"));
        }
    }
    if let Some(s) = salaire {
        complements.push(format!("Salaire : {s}"));
    }
    let mut description = descriptif.join("\n");
    if !complements.is_empty() {
        description.push_str("\n\n");
        description.push_str(&complements.join("\n"));
    }
    a.description = Some(description.trim().to_owned()).filter(|d| !d.is_empty());
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use unioffre_core::Contrat;

    const VOLET: &str = "Postuler\nOffre n° 9465104\nINGENIEUR DEV / DEVOPS / IA F/H\nMarseille 15e Arrondissement (13)\nLocaliser avec Mappy\nActualisée le 04 décembre 2026\nDescriptif du poste:\\n\\nDans le cadre de l'évolution de notre système.\\n* Automatisation avec Ansible.\\n* Docker\nProfil souhaité\nExpérience\n2 An(s)\nQualification\nCadre\nCritères de l’offre\nIntitulé métier Développeur / Développeuse informatique (M1805)\nLieu de travail 13 - Marseille 15e Arrondissement\nContrat CDI - Contrat travail\nSalaire A négocier\nL’employeur\nRHODANIENNE DE TRANSIT\n\\nChef d'orchestre du transport international\n1/43\nFermer";

    #[test]
    fn volet_de_detail() {
        let a = analyser(VOLET, "INGENIEUR DEV / DEVOPS / IA F/H");
        assert_eq!(a.intitule, "INGENIEUR DEV / DEVOPS / IA F/H");
        assert_eq!(a.employeur_nom.as_deref(), Some("RHODANIENNE DE TRANSIT"));
        assert_eq!(a.lieu.as_deref(), Some("Marseille 15e Arrondissement (13)"));
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        let d = a.description.unwrap();
        assert!(d.starts_with("Descriptif du poste:\nDans le cadre"), "{d}");
        assert!(d.contains("\n* Automatisation avec Ansible."), "{d}");
        assert!(!d.contains("\\n"), "{d}");
        assert!(!d.contains("Mappy"), "{d}");
        assert!(d.contains("Expérience : 2 An(s)"), "{d}");
        assert!(d.contains("Qualification : Cadre"), "{d}");
        assert!(d.contains("Salaire : A négocier"), "{d}");
        assert!(!d.contains("RHODANIENNE"), "{d}");
    }

    #[test]
    fn salaire_chiffre() {
        let a = analyser(
            "Titre\nActualisée le 1 décembre 2026\nTexte\nCritères de l'offre\nSalaire\nAnnuel de 40000 Euros à 45000 Euros sur 12 mois",
            "Titre",
        );
        let s = a.salaire.unwrap();
        assert_eq!((s.min, s.max), (Some(40000), Some(45000)));
    }
}

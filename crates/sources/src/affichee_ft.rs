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

/// Bas du volet (pagination, bouton « Fermer ») : pas du contenu.
fn est_pied(l: &str) -> bool {
    let b = normalise(l);
    b == "fermer"
        || b.split('/')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// « 04 décembre 2026 » → date.
fn date_francaise(t: &str) -> Option<chrono::NaiveDate> {
    let mut m = t.split_whitespace();
    let jour = m.next()?.parse().ok()?;
    let nom = m.next()?.to_lowercase();
    let mois = MOIS.iter().position(|x| *x == nom)? as u32 + 1;
    let annee = m.next()?.parse().ok()?;
    chrono::NaiveDate::from_ymd_opt(annee, mois, jour)
}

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

    let d = &mut a.details;
    d.experience = valeur(&lignes, "Expérience");
    d.qualification = valeur(&lignes, "Qualification");
    d.duree_travail = valeur(&lignes, "Durée du travail")
        .or_else(|| valeur(&lignes, "Durée hebdomadaire"))
        .or_else(|| valeur(&lignes, "Conditions horaires"));
    d.employeur_secteur = valeur(&lignes, "Secteur d'activité");
    d.salaire_texte = salaire.filter(|_| a.salaire.is_none());
    if let Some(m) = valeur(&lignes, "Intitulé métier") {
        // « Développeur / Développeuse informatique (M1805) »
        if let Some((libelle, code)) = m.trim_end_matches(')').rsplit_once(" (")
            && code.len() == 5
        {
            d.metier = Some(libelle.trim().to_owned());
            d.code_rome = Some(code.to_owned());
        } else {
            d.metier = Some(m);
        }
    }
    d.numero = lignes.iter().find_map(|l| {
        let b = normalise(l);
        b.strip_prefix("offre n°").map(|n| n.trim().to_uppercase())
    });
    d.mise_a_jour_le = lignes.iter().find_map(|l| {
        normalise(l)
            .strip_prefix("actualisée le")
            .and_then(|t| date_francaise(t.trim()))
    });
    // L'employeur : nom puis présentation, jusqu'à la section suivante.
    if let Some(i) = lignes.iter().position(|l| normalise(l) == "l'employeur") {
        let presentation: Vec<&str> = lignes
            .iter()
            .skip(i + 2)
            .take_while(|l| !SECTIONS.contains(&normalise(l).as_str()) && !est_pied(l))
            .filter(|l| !normalise(l).starts_with("secteur d'activité"))
            .map(String::as_str)
            .collect();
        d.employeur_description = Some(presentation.join("\n")).filter(|p| !p.is_empty());
    }
    let description = descriptif.join("\n");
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
        assert!(!d.contains("RHODANIENNE"), "{d}");
        assert!(!d.contains("Profil souhaité"), "{d}");
        let x = &a.details;
        assert_eq!(x.experience.as_deref(), Some("2 An(s)"));
        assert_eq!(x.qualification.as_deref(), Some("Cadre"));
        assert_eq!(x.salaire_texte.as_deref(), Some("A négocier"));
        assert_eq!(
            x.metier.as_deref(),
            Some("Développeur / Développeuse informatique")
        );
        assert_eq!(x.code_rome.as_deref(), Some("M1805"));
        assert_eq!(x.numero.as_deref(), Some("9465104"));
        assert_eq!(
            x.mise_a_jour_le,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 4)
        );
        assert_eq!(
            x.employeur_description.as_deref(),
            Some("Chef d'orchestre du transport international")
        );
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

    /// Volet de détail de 2026, rendu dans un composant (shadow DOM) : texte lu
    /// par le script injecté.
    const VOLET_COMPOSANT: &str = "Offre n° 9499079\n\nDéveloppeur Back-End PHP H/F\n\nMarseille 1er Arrondissement (13)Localiser avec Mappy\n\nActualisée le 05 décembre 2026\n\nPOSTE : Développeur Back-End PHP H/F\nDESCRIPTION : À propos du rôle\nVous intégrez une Feature.\n\nProfil souhaité\n\nExpérience 8 An(s)\n\nQualification Cadre\n\nCritères de l’offre\n\nIntitulé métier Développeur / Développeuse informatique (M1805)\n\nLieu de travail 13 - Marseille 1er Arrondissement\n\nContrat CDI - Contrat travail\n\nConditions horaires\n\n35H/semaine\nL'employeur\nSYNANTO\nSecteur d'activité Activités des sociétés holding\n\nSynanto est une ESN à taille humaine.";

    #[test]
    fn volet_composant() {
        let a = analyser(VOLET_COMPOSANT, "Développeur Back-End PHP H/F");
        assert_eq!(a.intitule, "Développeur Back-End PHP H/F");
        assert_eq!(a.employeur_nom.as_deref(), Some("SYNANTO"));
        assert_eq!(a.lieu.as_deref(), Some("Marseille 1er Arrondissement (13)"));
        assert_eq!(a.contrat, Some(Contrat::Cdi));
        let d = &a.details;
        assert_eq!(d.numero.as_deref(), Some("9499079"));
        assert_eq!(d.experience.as_deref(), Some("8 An(s)"));
        assert_eq!(d.qualification.as_deref(), Some("Cadre"));
        assert_eq!(d.duree_travail.as_deref(), Some("35H/semaine"));
        assert_eq!(d.code_rome.as_deref(), Some("M1805"));
        assert_eq!(
            d.employeur_secteur.as_deref(),
            Some("Activités des sociétés holding")
        );
        assert_eq!(
            d.employeur_description.as_deref(),
            Some("Synanto est une ESN à taille humaine.")
        );
        let desc = a.description.unwrap();
        assert!(
            desc.starts_with("POSTE : Développeur Back-End PHP H/F"),
            "{desc}"
        );
        assert!(desc.ends_with("Vous intégrez une Feature."), "{desc}");
    }
}

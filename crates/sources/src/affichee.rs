//! Offre importée d'un clic depuis le panneau de recherche : l'appli reçoit
//! ce qui est **déjà affiché** à l'écran de l'utilisateur (titre, texte,
//! blocs JSON-LD présents dans la page). Rien n'est parcouru en arrière-plan.

use crate::{AnnonceBrute, source_depuis_url};
use serde::Deserialize;
use unioffre_core::Source;

/// Ce que le bouton « Importer » envoie depuis la page.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PageAffichee {
    /// Lien de l'offre.
    pub url: String,
    /// Intitulé visible (titre du lien ou de la page).
    pub titre: String,
    /// Texte visible de la carte ou de la page d'offre.
    pub texte: String,
    /// Blocs `application/ld+json` présents dans la page (page d'offre).
    pub jsonld: Vec<String>,
    /// Vrai pour une carte de liste de résultats, faux pour une page d'offre.
    pub carte: bool,
}

const TEXTE_MAX: usize = 60_000;

/// Vrai si le lien appartient à une plateforme prise en charge.
pub fn plateforme_connue(url: &str) -> bool {
    !matches!(
        source_depuis_url(url),
        Source::SiteEmployeur | Source::Manuelle | Source::LaBonneAlternance
    )
}

/// Construit l'annonce à partir de la page affichée : JSON-LD `JobPosting`
/// s'il y en a un, sinon le texte visible. `None` si rien d'exploitable.
pub fn annonce(page: &PageAffichee) -> Option<AnnonceBrute> {
    let url = page.url.trim();
    if url.is_empty() {
        return None;
    }
    let depuis_jsonld = (!page.jsonld.is_empty())
        .then(|| {
            let html: String = page
                .jsonld
                .iter()
                .map(|j| format!("<script type=\"application/ld+json\">{j}</script>"))
                .collect();
            crate::analyser_page(&html, url)
        })
        .flatten()
        .filter(|a| !a.intitule.trim().is_empty());
    let mut a = match depuis_jsonld {
        Some(a) => a,
        None => {
            let texte: String = page.texte.chars().take(TEXTE_MAX).collect();
            if !page.carte && source_depuis_url(url) == Source::FranceTravail {
                let mut a = crate::affichee_ft::analyser(&texte, &page.titre);
                if a.intitule.is_empty() {
                    a.intitule = crate::texte::analyser(&texte, None).intitule;
                }
                a
            } else {
                let mut a = crate::texte::analyser(&texte, Some(url));
                let titre = page.titre.split_whitespace().collect::<Vec<_>>().join(" ");
                if !titre.is_empty() {
                    a.intitule = titre;
                }
                if page.carte && a.employeur_nom.is_none() {
                    a.employeur_nom = employeur_de_carte(&texte, &a.intitule);
                }
                if page.carte && a.lieu.is_none() {
                    a.lieu = lieu_de_carte(&texte);
                }
                if page.carte {
                    a.publiee_le = a.publiee_le.or_else(|| publiee_il_y_a(&texte));
                    a.description = extrait_de_carte(&texte, &a.intitule);
                } else {
                    a.description = a.description.as_deref().and_then(|d| sans_entete(d, &a));
                }
                a
            }
        }
    };
    if source_depuis_url(url) == Source::Wttj {
        let texte: String = page.texte.chars().take(TEXTE_MAX).collect();
        crate::affichee_wttj::completer(&mut a, &texte);
    }
    a.intitule = a.intitule.trim().to_owned();
    if a.intitule.is_empty() {
        return None;
    }
    // Le lien affiché fait foi (une page à onglets peut décrire l'offre sélectionnée).
    a.source = Some(source_depuis_url(url));
    a.id_source = crate::id_depuis_url(url).or(a.id_source);
    a.url = Some(crate::url_normalisee(url));
    // Le numéro de l'offre est dans son lien (France Travail : …/detail/217HKNS).
    if a.details.numero.is_none() && a.source == Some(Source::FranceTravail) {
        a.details.numero = a.id_source.clone();
    }
    Some(a)
}

/// Description sans l'en-tête de la page (intitulé, employeur, ligne de lieu,
/// étiquettes courtes) : ces informations sont déjà rangées dans leurs champs.
fn sans_entete(description: &str, a: &AnnonceBrute) -> Option<String> {
    let egal = |l: &str, v: &Option<String>| {
        v.as_deref()
            .is_some_and(|v| l.eq_ignore_ascii_case(v.trim()))
    };
    let lignes: Vec<&str> = description
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    // L'en-tête se limite aux premières lignes ; le corps de l'offre est gardé tel quel.
    let debut = lignes
        .iter()
        .take(10)
        .position(|l| {
            !(l.eq_ignore_ascii_case(a.intitule.trim())
                || egal(l, &a.employeur_nom)
                || egal(l, &a.lieu)
                || l.contains(" · il y a ")
                || {
                    let b = l.to_lowercase().replace('’', "'");
                    b == "à propos de l'offre d'emploi" || b == "about the job"
                }
                || a.lieu
                    .as_deref()
                    .is_some_and(|v| l.starts_with(v) && l.contains(" · "))
                || (l.chars().count() <= 25 && !l.ends_with('.') && !l.ends_with(':')))
        })
        .unwrap_or(lignes.len().min(10));
    let corps = lignes[debut..].join("\n");
    (!corps.is_empty()).then_some(corps)
}

/// Raison pour laquelle une annonce importée d'un clic semble ne pas être une
/// offre (encart de la page, titre de liste…) : elle est alors proposée à la
/// vérification au lieu d'être enregistrée d'office.
pub fn suspecte(a: &AnnonceBrute) -> Option<&'static str> {
    let titre = a.intitule.trim().to_lowercase();
    const MOTS: &[&str] = &[
        "résultats",
        "resultats",
        "utiles",
        "offres d'emploi",
        "offres d’emploi",
        "recherche d'emploi",
        "recherche d’emploi",
        "connexion",
        "se connecter",
        "s'identifier",
        "inscrivez-vous",
        "cookies",
        "page introuvable",
    ];
    if titre.chars().count() < 4 {
        return Some("intitulé trop court");
    }
    if titre.ends_with('?') || MOTS.iter().any(|m| titre.contains(m)) {
        return Some("l'intitulé ressemble à un élément de la page, pas à une offre");
    }
    let description = a
        .description
        .as_deref()
        .map_or(0, |d| d.trim().chars().count());
    if a.employeur_nom.is_none() && description < 80 {
        return Some("ni employeur ni description lisibles");
    }
    None
}

/// « Publié il y a 2 jours » / « aujourd'hui » / « hier » → date.
fn publiee_il_y_a(texte: &str) -> Option<chrono::NaiveDate> {
    let aujourdhui = chrono::Local::now().date_naive();
    texte.lines().find_map(|l| {
        let b = l.trim().to_lowercase();
        let reste = b
            .strip_prefix("publié ")
            .or_else(|| b.strip_prefix("publiée "))?;
        if reste.contains("aujourd") {
            return Some(aujourdhui);
        }
        if reste.contains("hier") {
            return aujourdhui.pred_opt();
        }
        let n: i64 = reste.split_whitespace().find_map(|m| m.parse().ok())?;
        let jours = if reste.contains("mois") {
            n * 30
        } else if reste.contains("semaine") {
            n * 7
        } else {
            n
        };
        aujourdhui.checked_sub_signed(chrono::Duration::days(jours))
    })
}

/// Extrait de description d'une carte de résultats, sans le titre, la ligne
/// employeur/lieu, la date ni le contrat (déjà rangés dans leurs champs).
fn extrait_de_carte(texte: &str, intitule: &str) -> Option<String> {
    let titre = intitule.to_lowercase();
    let lignes: Vec<&str> = texte
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| {
            let b = l.to_lowercase();
            !b.starts_with(&titre)
                && !b.starts_with("publié")
                && !b.contains("offre déjà vue")
                && lieu_de_carte(l).is_none()
                && ![
                    "cdi",
                    "cdd",
                    "intérim",
                    "interim",
                    "alternance",
                    "stage",
                    "freelance",
                ]
                .contains(&b.as_str())
                && !(b.len() <= 12 && (b.starts_with("cdd") || b.starts_with("cdi")))
        })
        .collect();
    let extrait = lignes.join("\n");
    (extrait.chars().count() >= 40).then_some(extrait)
}

/// Ligne « EMPLOYEUR - 33 - BORDEAUX » des cartes France Travail → « Bordeaux (33) ».
fn lieu_de_carte(texte: &str) -> Option<String> {
    texte.lines().find_map(|l| {
        let parties: Vec<&str> = l.split(" - ").map(str::trim).collect();
        let i = parties.iter().position(|p| {
            (p.len() == 2 || p.len() == 3)
                && p.chars().all(|c| c.is_ascii_alphanumeric())
                && p.chars().any(|c| c.is_ascii_digit())
        })?;
        let ville = parties.get(i + 1).filter(|v| !v.is_empty())?;
        let ville: String = ville
            .split_whitespace()
            .map(|m| {
                let mut c = m.chars();
                c.next().map_or(String::new(), |p| {
                    p.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
        Some(format!("{ville} ({})", parties[i]))
    })
}

/// Sur une carte de résultats, l'employeur est en général la première ligne
/// qui suit l'intitulé et n'est ni un lieu ni une mention (« Promu », date…).
fn employeur_de_carte(texte: &str, intitule: &str) -> Option<String> {
    let titre = intitule.to_lowercase();
    texte
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .skip_while(|l| l.to_lowercase() != titre)
        .map(|l| l.split(" - ").next().unwrap_or(l).trim())
        .find(|l| {
            let bas = l.to_lowercase();
            let n = l.chars().count();
            bas != titre
                && (2..=80).contains(&n)
                && !l.contains(',')
                && !l.chars().any(|c| c.is_ascii_digit())
                && ![
                    "promu",
                    "sponsorisé",
                    "nouveau",
                    "candidature simplifiée",
                    "télétravail",
                    "hybride",
                ]
                .iter()
                .any(|m| bas.starts_with(m))
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_avec_jsonld() {
        let page = PageAffichee {
            url: "https://www.hellowork.com/fr-fr/emplois/12345678.html".into(),
            titre: "Titre de l'onglet".into(),
            jsonld: vec![
                r#"{"@context":"https://schema.org","@type":"JobPosting","title":"Développeur Rust H/F",
                   "hiringOrganization":{"@type":"Organization","name":"Acme"},
                   "description":"<p>Rejoignez-nous</p>","employmentType":"FULL_TIME"}"#
                    .into(),
            ],
            ..Default::default()
        };
        let a = annonce(&page).unwrap();
        assert_eq!(a.intitule, "Développeur Rust H/F");
        assert_eq!(a.employeur_nom.as_deref(), Some("Acme"));
        assert_eq!(a.source, Some(Source::HelloWork));
        assert_eq!(a.id_source.as_deref(), Some("12345678"));
    }

    #[test]
    fn carte_linkedin_sans_jsonld() {
        let page = PageAffichee {
            url: "https://www.linkedin.com/jobs/view/4012345678/?refId=abc".into(),
            titre: "  Data engineer\n (CDI)  ".into(),
            texte: "Data engineer (CDI)\nData engineer (CDI)\nAcme\nLyon, Auvergne-Rhône-Alpes, France (Hybride)\nCDI".into(),
            carte: true,
            ..Default::default()
        };
        let a = annonce(&page).unwrap();
        assert_eq!(a.intitule, "Data engineer (CDI)");
        assert_eq!(a.source, Some(Source::LinkedIn));
        assert_eq!(a.id_source.as_deref(), Some("4012345678"));
        assert_eq!(
            a.url.as_deref(),
            Some("https://www.linkedin.com/jobs/view/4012345678/")
        );
        assert_eq!(a.employeur_nom.as_deref(), Some("Acme"));
    }

    #[test]
    fn carte_france_travail() {
        let page = PageAffichee {
            url: "https://candidat.francetravail.fr/offres/recherche/detail/9465104".into(),
            titre: "INGENIEUR DEV / DEVOPS / IA F/H".into(),
            texte: "INGENIEUR DEV / DEVOPS / IA F/H\nRHODANIENNE DE TRANSIT - 13 - MARSEILLE 15E ARRONDISSEMENT\nDescriptif du poste\nPublié aujourd'hui".into(),
            carte: true,
            ..Default::default()
        };
        let a = annonce(&page).unwrap();
        assert_eq!(a.employeur_nom.as_deref(), Some("RHODANIENNE DE TRANSIT"));
        assert_eq!(a.lieu.as_deref(), Some("Marseille 15e Arrondissement (13)"));
    }

    #[test]
    fn rien_d_exploitable() {
        assert!(annonce(&PageAffichee::default()).is_none());
        let vide = PageAffichee {
            url: "https://www.linkedin.com/jobs/view/1/".into(),
            ..Default::default()
        };
        assert!(annonce(&vide).is_none());
    }

    #[test]
    fn plateformes() {
        assert!(plateforme_connue(
            "https://www.welcometothejungle.com/fr/companies/a/jobs/b"
        ));
        assert!(!plateforme_connue("https://exemple.fr/offre"));
    }

    #[test]
    fn extrait_carte_nettoye() {
        let t = "Développeur web (H/F)\nTEAMIS - 13 - MARSEILLE 7E\nDescription du poste : vous rejoindrez une jeune start-up du voyage...\nPublié il y a 2 jours\nCDI";
        let e = extrait_de_carte(t, "Développeur web (H/F)").unwrap();
        assert_eq!(
            e,
            "Description du poste : vous rejoindrez une jeune start-up du voyage..."
        );
        let d = publiee_il_y_a(t).unwrap();
        assert_eq!((chrono::Local::now().date_naive() - d).num_days(), 2);
    }

    #[test]
    fn imports_suspects() {
        let mut a = AnnonceBrute {
            intitule: "Ces résultats sont-ils utiles ?".into(),
            employeur_nom: Some("Marseille (40 km)".into()),
            description: Some("19 résultats".into()),
            ..Default::default()
        };
        assert!(suspecte(&a).is_some());
        a.intitule = "Développeur PHP H/F".into();
        assert!(suspecte(&a).is_none());
        a.employeur_nom = None;
        assert!(suspecte(&a).is_some());
        a.description = Some(
            "Une description assez longue pour être une vraie offre d'emploi, avec ses missions."
                .into(),
        );
        assert!(suspecte(&a).is_none());
    }

    #[test]
    fn description_sans_entete() {
        let page = PageAffichee {
            url: "https://www.linkedin.com/jobs/view/4312345678/".into(),
            titre: "Développeur Back-End PHP H/F".into(),
            texte: "Développeur Back-End PHP H/F\nSynanto\nMarseille, Provence-Alpes-Côte d’Azur, France · il y a 3 jours · 48 personnes\nHybride\nTemps plein\nÀ propos de l’offre d’emploi\nSynanto est une ESN à taille humaine.\nMissions : PHP.".into(),
            ..Default::default()
        };
        let a = annonce(&page).unwrap();
        assert_eq!(a.employeur_nom.as_deref(), Some("Synanto"));
        let d = a.description.unwrap();
        assert!(d.starts_with("Synanto est une ESN"), "{d}");
    }
}

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, thiserror::Error)]
#[error("valeur inconnue pour {type_}: {valeur}")]
pub struct ValeurInconnue {
    pub type_: &'static str,
    pub valeur: String,
}

/// Déclare un enum stocké en base sous forme de texte stable (snake_case),
/// avec un libellé français pour l'affichage.
macro_rules! enum_texte {
    ($(#[$m:meta])* $nom:ident { $($var:ident => $code:literal, $libelle:literal;)+ }) => {
        $(#[$m])*
        // Sérialisé avec son code (comme en base) : « hellowork », pas « hello_work ».
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $nom { $(#[serde(rename = $code)] $var),+ }

        impl $nom {
            pub const TOUS: &'static [$nom] = &[$($nom::$var),+];

            /// Code stable utilisé en base et dans l'API front.
            pub fn code(self) -> &'static str {
                match self { $($nom::$var => $code),+ }
            }

            /// Libellé affiché à l'utilisateur.
            pub fn libelle(self) -> &'static str {
                match self { $($nom::$var => $libelle),+ }
            }
        }

        impl fmt::Display for $nom {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.libelle())
            }
        }

        impl FromStr for $nom {
            type Err = ValeurInconnue;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($code => Ok($nom::$var),)+
                    _ => Err(ValeurInconnue { type_: stringify!($nom), valeur: s.to_owned() }),
                }
            }
        }
    };
}

enum_texte!(
    /// Statut unique d'une offre, lisible par une couleur et un mot.
    StatutOffre {
        Nouvelle => "nouvelle", "Nouvelle";
        Favori => "favori", "Favori";
        Surveillee => "surveillee", "Surveillée";
        Postulee => "postulee", "Postulée";
        Entretien => "entretien", "Entretien";
        Refusee => "refusee", "Refusée";
        Archivee => "archivee", "Archivée";
    }
);

enum_texte!(
    /// Étape du pipeline de candidature.
    StatutCandidature {
        APostuler => "a_postuler", "À postuler";
        Postulee => "postulee", "Postulée";
        Relancee => "relancee", "Relancée";
        Entretien => "entretien", "Entretien";
        OffreRecue => "offre_recue", "Offre reçue";
        Refusee => "refusee", "Refusée";
        Abandonnee => "abandonnee", "Abandonnée";
    }
);

enum_texte!(
    Contrat {
        Cdi => "cdi", "CDI";
        Cdd => "cdd", "CDD";
        Interim => "interim", "Intérim";
        Alternance => "alternance", "Alternance";
        Stage => "stage", "Stage";
        Freelance => "freelance", "Freelance";
    }
);

enum_texte!(
    Teletravail {
        SurSite => "sur_site", "Sur site";
        Hybride => "hybride", "Hybride";
        Total => "total", "Télétravail total";
    }
);

enum_texte!(
    /// D'où vient une annonce.
    Source {
        FranceTravail => "france_travail", "France Travail";
        Indeed => "indeed", "Indeed";
        LinkedIn => "linkedin", "LinkedIn";
        Apec => "apec", "APEC";
        Wttj => "wttj", "Welcome to the Jungle";
        HelloWork => "hellowork", "HelloWork";
        LaBonneAlternance => "la_bonne_alternance", "La bonne alternance";
        Adzuna => "adzuna", "Adzuna";
        Jooble => "jooble", "Jooble";
        SiteEmployeur => "site_employeur", "Site de l'employeur";
        Manuelle => "manuelle", "Saisie manuelle";
    }
);

enum_texte!(
    NatureDocument {
        Cv => "cv", "CV";
        Lettre => "lettre", "Lettre de motivation";
        CvEnLigne => "cv_en_ligne", "CV en ligne";
        Autre => "autre", "Autre";
    }
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_aller_retour() {
        for s in StatutCandidature::TOUS {
            assert_eq!(s.code().parse::<StatutCandidature>().unwrap(), *s);
        }
        for s in Source::TOUS {
            assert_eq!(s.code().parse::<Source>().unwrap(), *s);
        }
    }

    #[test]
    fn serde_utilise_le_code() {
        let json = serde_json::to_string(&StatutCandidature::OffreRecue).unwrap();
        assert_eq!(json, "\"offre_recue\"");
        assert_eq!(Teletravail::Total.to_string(), "Télétravail total");
    }

    /// L'interface reçoit le même code qu'en base (« hellowork », pas « hello_work »).
    #[test]
    fn serde_source_utilise_le_code() {
        for s in Source::TOUS {
            assert_eq!(
                serde_json::to_string(s).unwrap(),
                format!("\"{}\"", s.code())
            );
            assert_eq!(
                serde_json::from_str::<Source>(&format!("\"{}\"", s.code())).unwrap(),
                *s
            );
        }
    }

    #[test]
    fn valeur_inconnue() {
        assert!("cdi2".parse::<Contrat>().is_err());
    }
}

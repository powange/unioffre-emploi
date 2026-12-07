//! Import d'une annonce (page, texte collé) : employeur, offre et annonce,
//! avec reconnaissance d'une annonce déjà importée.

use crate::offres::NouvelleOffre;
use crate::{Db, Resultat};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use unioffre_core::{AnnonceBrute, Id, Offre, Source};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultatImport {
    pub offre_id: Id,
    /// Vrai si cette annonce était déjà connue : rien n'a été créé.
    pub deja_importee: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceVue {
    pub source: Source,
    pub url: Option<String>,
}

/// Offre prête à afficher : avec son employeur et les plateformes où elle apparaît.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OffreVue {
    #[serde(flatten)]
    pub offre: Offre,
    pub employeur: Option<String>,
    pub sources: Vec<SourceVue>,
}

impl Db {
    /// Offre déjà liée à cette annonce (même source et même identifiant, ou même URL).
    pub fn offre_de_l_annonce(&self, a: &AnnonceBrute) -> Resultat<Option<Id>> {
        if let (Some(source), Some(id)) = (a.source, a.id_source.as_deref()) {
            let trouve = self
                .conn
                .query_row(
                    "SELECT offre_id FROM annonces WHERE source = ?1 AND id_source = ?2",
                    params![source.code(), id],
                    |r| r.get(0),
                )
                .optional()?;
            if trouve.is_some() {
                return Ok(trouve);
            }
        }
        if let Some(url) = a.url.as_deref() {
            return Ok(self
                .conn
                .query_row("SELECT offre_id FROM annonces WHERE url = ?1", [url], |r| {
                    r.get(0)
                })
                .optional()?);
        }
        Ok(None)
    }

    /// Retrouve un employeur par nom normalisé, ou le crée.
    pub fn employeur_par_nom(&self, nom: &str, site_web: Option<&str>) -> Resultat<Id> {
        crate::offres::employeur_par_nom(&self.conn, nom, site_web)
    }

    /// Enregistre une annonce importée : crée l'employeur, l'offre et l'annonce,
    /// sauf si l'annonce est déjà connue.
    pub fn importer_annonce(&mut self, a: &AnnonceBrute) -> Resultat<ResultatImport> {
        if let Some(offre_id) = self.offre_de_l_annonce(a)? {
            self.conn.execute(
                "UPDATE annonces SET vue_le = ?2 WHERE offre_id = ?1 AND (url = ?3 OR id_source = ?4)",
                params![offre_id, Utc::now(), a.url, a.id_source],
            )?;
            return Ok(ResultatImport {
                offre_id,
                deja_importee: true,
            });
        }
        let tx = self.conn.transaction()?;
        let employeur_id = a
            .employeur_nom
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .map(|n| crate::offres::employeur_par_nom(&tx, n, a.employeur_site.as_deref()))
            .transpose()?;
        let offre_id = crate::offres::creer_offre(
            &tx,
            &NouvelleOffre {
                intitule: a.intitule.trim().to_owned(),
                employeur_id,
                employeur_nom: a.employeur_nom.clone(),
                lieu: a.lieu.clone(),
                contrat: a.contrat,
                teletravail: a.teletravail,
                salaire: a.salaire,
                description: a.description.clone(),
                publiee_le: a.publiee_le,
                details: {
                    let mut d = a.details.clone();
                    d.completer(&unioffre_core::DetailsOffre {
                        url_candidature: a.url_candidature.clone(),
                        employeur_site: a.employeur_site.clone(),
                        numero: a.reference.clone(),
                        ..Default::default()
                    });
                    d
                },
            },
        )?;
        tx.execute(
            "INSERT INTO annonces (offre_id, source, id_source, url, url_candidature, reference, \
             intitule, employeur_nom, lieu, description, publiee_le, vue_le) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                offre_id,
                a.source.unwrap_or(Source::Manuelle).code(),
                a.id_source,
                a.url,
                a.url_candidature,
                a.reference,
                a.intitule,
                a.employeur_nom,
                a.lieu,
                a.description,
                a.publiee_le,
                Utc::now(),
            ],
        )?;
        tx.commit()?;
        Ok(ResultatImport {
            offre_id,
            deja_importee: false,
        })
    }

    pub fn sources_offre(&self, offre_id: Id) -> Resultat<Vec<SourceVue>> {
        let mut stmt = self
            .conn
            .prepare("SELECT source, url FROM annonces WHERE offre_id = ?1 ORDER BY vue_le")?;
        let lignes = stmt.query_map([offre_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut v = Vec::new();
        for l in lignes {
            let (code, url) = l?;
            let source = code
                .parse()
                .map_err(|e: unioffre_core::ValeurInconnue| crate::Erreur::Valeur(e.to_string()))?;
            v.push(SourceVue { source, url });
        }
        Ok(v)
    }

    pub fn nom_employeur(&self, id: Id) -> Resultat<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT nom FROM employeurs WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Recherche plein texte, avec employeur et sources pour l'affichage.
    pub fn rechercher_vues(&self, requete: &str) -> Resultat<Vec<OffreVue>> {
        self.rechercher_offres(requete)?
            .into_iter()
            .map(|offre| {
                Ok(OffreVue {
                    employeur: offre
                        .employeur_id
                        .map(|id| self.nom_employeur(id))
                        .transpose()?
                        .flatten(),
                    sources: self.sources_offre(offre.id)?,
                    offre,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unioffre_core::Contrat;

    fn annonce() -> AnnonceBrute {
        AnnonceBrute {
            source: Some(Source::HelloWork),
            id_source: Some("84082501".into()),
            url: Some("https://www.hellowork.com/fr-fr/emplois/84082501.html".into()),
            intitule: "Développeur H/F".into(),
            employeur_nom: Some("Isagri SAS".into()),
            lieu: Some("Vendôme (41)".into()),
            contrat: Some(Contrat::Cdi),
            description: Some("Concevoir des API.".into()),
            url_candidature: Some("https://isagri.fr/postuler".into()),
            details: unioffre_core::DetailsOffre {
                experience: Some("2 ans".into()),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn details_conserves() {
        let mut db = Db::en_memoire().unwrap();
        let r = db.importer_annonce(&annonce()).unwrap();
        let d = db.offre(r.offre_id).unwrap().unwrap().details;
        assert_eq!(d.experience.as_deref(), Some("2 ans"));
        assert_eq!(
            d.url_candidature.as_deref(),
            Some("https://isagri.fr/postuler")
        );
    }

    #[test]
    fn import_puis_doublon() {
        let mut db = Db::en_memoire().unwrap();
        let r = db.importer_annonce(&annonce()).unwrap();
        assert!(!r.deja_importee);
        let r2 = db.importer_annonce(&annonce()).unwrap();
        assert!(r2.deja_importee);
        assert_eq!(r2.offre_id, r.offre_id);
        assert_eq!(db.compter_offres().unwrap(), 1);

        // Même URL depuis un texte collé, sans identifiant : reconnue aussi.
        let mut colle = annonce();
        colle.id_source = None;
        assert!(db.importer_annonce(&colle).unwrap().deja_importee);
    }

    #[test]
    fn employeur_partage_et_vue() {
        let mut db = Db::en_memoire().unwrap();
        db.importer_annonce(&annonce()).unwrap();
        let mut autre = annonce();
        autre.id_source = Some("2".into());
        autre.url = Some("https://www.hellowork.com/fr-fr/emplois/2.html".into());
        autre.employeur_nom = Some("ISAGRI".into());
        db.importer_annonce(&autre).unwrap();
        let n: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM employeurs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);

        let vues = db.rechercher_vues("isagri").unwrap();
        assert_eq!(vues.len(), 2);
        assert_eq!(vues[0].employeur.as_deref(), Some("Isagri SAS"));
        assert_eq!(vues[0].sources[0].source, Source::HelloWork);
    }
}

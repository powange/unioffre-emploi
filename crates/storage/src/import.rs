//! Import d'une annonce (page, texte collé) : employeur, offre et annonce,
//! avec reconnaissance d'une annonce déjà importée.

use crate::offres::NouvelleOffre;
use crate::rapprochement::Rapprochement;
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
    /// Vrai si l'annonce a été ajoutée à une offre déjà importée depuis une
    /// autre plateforme (même offre, publiée à plusieurs endroits).
    pub rattachee: bool,
    /// Plateformes d'où l'offre avait déjà été importée.
    pub autres_sources: Vec<Source>,
    /// Offre enregistrée qui semble être la même : à confirmer par l'utilisateur.
    pub semblable: Option<Id>,
}

impl ResultatImport {
    fn nouvelle(offre_id: Id) -> Self {
        ResultatImport {
            offre_id,
            deja_importee: false,
            rattachee: false,
            autres_sources: Vec::new(),
            semblable: None,
        }
    }
}

/// Une annonce de l'offre : la plateforme et le lien vers l'annonce d'origine.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceVue {
    pub annonce_id: Id,
    pub source: Source,
    pub url: Option<String>,
}

/// Offre enregistrée qui ressemble à une autre (même offre sur deux plateformes ?).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OffreSemblable {
    pub id: Id,
    pub intitule: String,
    pub employeur: Option<String>,
    pub sources: Vec<SourceVue>,
}

/// Offre prête à afficher : avec son employeur et les plateformes où elle apparaît.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OffreVue {
    #[serde(flatten)]
    pub offre: Offre,
    pub employeur: Option<String>,
    pub sources: Vec<SourceVue>,
    /// Étape dans le suivi des candidatures, si l'offre y est.
    pub suivi: Option<unioffre_core::StatutCandidature>,
    /// Offres déjà enregistrées qui semblent identiques (à fusionner ou non).
    pub semblables: Vec<OffreSemblable>,
}

/// Données d'offre tirées d'une annonce (l'employeur est retrouvé ou créé).
fn nouvelle_offre(conn: &rusqlite::Connection, a: &AnnonceBrute) -> Resultat<NouvelleOffre> {
    let employeur_id = a
        .employeur_nom
        .as_deref()
        .filter(|n| !n.trim().is_empty())
        .map(|n| crate::offres::employeur_par_nom(conn, n, a.employeur_site.as_deref()))
        .transpose()?;
    let mut details = a.details.clone();
    details.completer(&unioffre_core::DetailsOffre {
        url_candidature: a.url_candidature.clone(),
        employeur_site: a.employeur_site.clone(),
        numero: a.reference.clone(),
        ..Default::default()
    });
    Ok(NouvelleOffre {
        intitule: a.intitule.trim().to_owned(),
        employeur_id,
        employeur_nom: a.employeur_nom.clone().filter(|n| !n.trim().is_empty()),
        lieu: a.lieu.clone(),
        contrat: a.contrat,
        teletravail: a.teletravail,
        salaire: a.salaire,
        description: a.description.clone(),
        publiee_le: a.publiee_le,
        details,
    })
}

/// Ajoute une annonce (une publication sur une plateforme) à une offre.
fn inserer_annonce(conn: &rusqlite::Connection, offre_id: Id, a: &AnnonceBrute) -> Resultat<()> {
    conn.execute(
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
    Ok(())
}

impl Db {
    /// Remplace les informations d'une offre enregistrée (statut, note et
    /// annonces liées sont conservés).
    pub fn modifier_offre(&mut self, id: Id, a: &AnnonceBrute) -> Resultat<()> {
        let tx = self.conn.transaction()?;
        let n = nouvelle_offre(&tx, a)?;
        crate::offres::mettre_a_jour_offre(&tx, id, &n)?;
        tx.commit()?;
        Ok(())
    }

    /// Complète une offre enregistrée avec une annonce plus détaillée (fiche
    /// d'offre après une carte de résultats) : seuls les champs vides sont
    /// remplis, et la description si la nouvelle est plus longue. Renvoie
    /// vrai si quelque chose a changé.
    pub fn completer_offre(&mut self, id: Id, a: &AnnonceBrute) -> Resultat<bool> {
        let Some(o) = self.offre(id)? else {
            return Ok(false);
        };
        let employeur = o
            .employeur_id
            .map(|e| self.nom_employeur(e))
            .transpose()?
            .flatten();
        let mut fusion = a.clone();
        fusion.intitule = o.intitule.clone();
        fusion.employeur_nom = employeur.clone().or(a.employeur_nom.clone());
        fusion.lieu = o.lieu.clone().or(a.lieu.clone());
        fusion.contrat = o.contrat.or(a.contrat);
        fusion.teletravail = o.teletravail.or(a.teletravail);
        fusion.salaire = o.salaire.or(a.salaire);
        fusion.publiee_le = o.publiee_le.or(a.publiee_le);
        let longueur = |d: &Option<String>| d.as_deref().map_or(0, str::len);
        if longueur(&o.description) >= longueur(&a.description) {
            fusion.description = o.description.clone();
        }
        let mut details = o.details.clone();
        details.completer(&a.details);
        fusion.details = details;
        let avant = (
            employeur,
            o.lieu.clone(),
            o.contrat,
            o.teletravail,
            o.salaire,
            o.description.clone(),
            o.details.clone(),
        );
        let apres = (
            fusion.employeur_nom.clone(),
            fusion.lieu.clone(),
            fusion.contrat,
            fusion.teletravail,
            fusion.salaire,
            fusion.description.clone(),
            fusion.details.clone(),
        );
        if avant == apres {
            return Ok(false);
        }
        // Les champs déjà fusionnés ne doivent pas être recomplétés par nouvelle_offre.
        fusion.url_candidature = None;
        fusion.employeur_site = None;
        fusion.reference = None;
        self.modifier_offre(id, &fusion)?;
        Ok(true)
    }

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

    /// Enregistre une annonce importée : crée l'employeur, l'offre et
    /// l'annonce, sauf si l'annonce est déjà connue. Si la même offre a déjà
    /// été importée depuis une autre plateforme, l'annonce lui est ajoutée
    /// (et complète ses informations) au lieu de créer une seconde offre.
    pub fn importer_annonce(&mut self, a: &AnnonceBrute) -> Resultat<ResultatImport> {
        if let Some(offre_id) = self.offre_de_l_annonce(a)? {
            self.conn.execute(
                "UPDATE annonces SET vue_le = ?2 WHERE offre_id = ?1 AND (url = ?3 OR id_source = ?4)",
                params![offre_id, Utc::now(), a.url, a.id_source],
            )?;
            let source = a.source.unwrap_or(Source::Manuelle);
            return Ok(ResultatImport {
                deja_importee: true,
                autres_sources: self.autres_sources(offre_id, source)?,
                ..ResultatImport::nouvelle(offre_id)
            });
        }
        match self.rapprocher(a)? {
            Rapprochement::Meme(offre_id) => {
                let autres_sources = self.autres_sources(offre_id, Source::Manuelle)?;
                inserer_annonce(&self.conn, offre_id, a)?;
                self.completer_offre(offre_id, a)?;
                Ok(ResultatImport {
                    rattachee: true,
                    autres_sources,
                    ..ResultatImport::nouvelle(offre_id)
                })
            }
            r => {
                let tx = self.conn.transaction()?;
                let offre_id = crate::offres::creer_offre(&tx, &nouvelle_offre(&tx, a)?)?;
                inserer_annonce(&tx, offre_id, a)?;
                let semblable = match r {
                    Rapprochement::Semblable(id, score) => {
                        tx.execute(
                            "INSERT OR IGNORE INTO offres_semblables (offre_id, semblable_id, score) \
                             VALUES (?1, ?2, ?3)",
                            params![offre_id, id, score],
                        )?;
                        Some(id)
                    }
                    _ => None,
                };
                tx.commit()?;
                Ok(ResultatImport {
                    semblable,
                    ..ResultatImport::nouvelle(offre_id)
                })
            }
        }
    }

    /// Plateformes des annonces de l'offre, sauf `sauf`, sans doublon.
    fn autres_sources(&self, offre_id: Id, sauf: Source) -> Resultat<Vec<Source>> {
        let mut v: Vec<Source> = Vec::new();
        for s in self.sources_offre(offre_id)? {
            if s.source != sauf && !v.contains(&s.source) {
                v.push(s.source);
            }
        }
        Ok(v)
    }

    /// Réunit deux offres qui sont la même offre publiée sur plusieurs
    /// plateformes : les annonces de `absorbee` passent à `gardee`, qui est
    /// complétée avec ses informations, puis `absorbee` est supprimée. La
    /// candidature, le statut et la note de `absorbee` sont repris si
    /// `gardee` n'en a pas.
    pub fn fusionner_offres(&mut self, gardee: Id, absorbee: Id) -> Resultat<()> {
        if gardee == absorbee {
            return Ok(());
        }
        let (Some(g), Some(a)) = (self.offre(gardee)?, self.offre(absorbee)?) else {
            return Err(crate::Erreur::Valeur("offre introuvable".into()));
        };
        let employeur = a
            .employeur_id
            .map(|e| self.nom_employeur(e))
            .transpose()?
            .flatten();
        let comme_annonce = AnnonceBrute {
            intitule: a.intitule.clone(),
            employeur_nom: employeur,
            lieu: a.lieu.clone(),
            contrat: a.contrat,
            teletravail: a.teletravail,
            salaire: a.salaire,
            description: a.description.clone(),
            publiee_le: a.publiee_le,
            details: a.details.clone(),
            ..Default::default()
        };
        self.completer_offre(gardee, &comme_annonce)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE annonces SET offre_id = ?1 WHERE offre_id = ?2",
            params![gardee, absorbee],
        )?;
        tx.execute(
            "UPDATE candidatures SET offre_id = ?1 WHERE offre_id = ?2 \
             AND NOT EXISTS (SELECT 1 FROM candidatures WHERE offre_id = ?1)",
            params![gardee, absorbee],
        )?;
        if g.statut == unioffre_core::StatutOffre::Nouvelle {
            tx.execute(
                "UPDATE offres SET statut = ?2 WHERE id = ?1",
                params![gardee, a.statut.code()],
            )?;
        }
        let note = match (
            g.note.filter(|n| !n.trim().is_empty()),
            a.note.filter(|n| !n.trim().is_empty()),
        ) {
            (Some(x), Some(y)) if x != y => Some(format!("{x}\n\n{y}")),
            (x, y) => x.or(y),
        };
        tx.execute(
            "UPDATE offres SET note = ?2, modifiee_le = ?3 WHERE id = ?1",
            params![gardee, note, Utc::now()],
        )?;
        tx.execute("DELETE FROM offres_fts WHERE rowid = ?1", [absorbee])?;
        tx.execute("DELETE FROM offres WHERE id = ?1", [absorbee])?;
        tx.commit()?;
        Ok(())
    }

    /// « Ce ne sont pas les mêmes offres » : la ressemblance n'est plus proposée.
    pub fn ignorer_semblable(&self, offre_id: Id, semblable_id: Id) -> Resultat<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO offres_distinctes (offre_a, offre_b) VALUES (?1, ?2)",
            params![offre_id.min(semblable_id), offre_id.max(semblable_id)],
        )?;
        self.conn.execute(
            "DELETE FROM offres_semblables WHERE (offre_id = ?1 AND semblable_id = ?2) \
             OR (offre_id = ?2 AND semblable_id = ?1)",
            params![offre_id, semblable_id],
        )?;
        Ok(())
    }

    /// Sépare une annonce rattachée à tort : elle devient une offre à part,
    /// créée à partir de ce que la plateforme publiait. Renvoie la nouvelle offre.
    pub fn separer_annonce(&mut self, annonce_id: Id) -> Resultat<Id> {
        let (offre_id, a): (Id, AnnonceBrute) = self
            .conn
            .query_row(
                "SELECT offre_id, source, id_source, url, url_candidature, reference, intitule, \
                 employeur_nom, lieu, description, publiee_le FROM annonces WHERE id = ?1",
                [annonce_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        AnnonceBrute {
                            source: r.get::<_, String>(1)?.parse().ok(),
                            id_source: r.get(2)?,
                            url: r.get(3)?,
                            url_candidature: r.get(4)?,
                            reference: r.get(5)?,
                            intitule: r.get(6)?,
                            employeur_nom: r.get(7)?,
                            lieu: r.get(8)?,
                            description: r.get(9)?,
                            publiee_le: r.get(10)?,
                            ..Default::default()
                        },
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| crate::Erreur::Valeur(format!("annonce {annonce_id} introuvable")))?;
        let restantes: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM annonces WHERE offre_id = ?1",
            [offre_id],
            |r| r.get(0),
        )?;
        if restantes < 2 {
            return Err(crate::Erreur::Valeur(
                "l'offre n'a qu'une annonce : rien à séparer".into(),
            ));
        }
        let tx = self.conn.transaction()?;
        let nouvelle = crate::offres::creer_offre(&tx, &nouvelle_offre(&tx, &a)?)?;
        tx.execute(
            "UPDATE annonces SET offre_id = ?1 WHERE id = ?2",
            params![nouvelle, annonce_id],
        )?;
        tx.commit()?;
        Ok(nouvelle)
    }

    pub fn sources_offre(&self, offre_id: Id) -> Resultat<Vec<SourceVue>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, source, url FROM annonces WHERE offre_id = ?1 ORDER BY id")?;
        let lignes = stmt.query_map([offre_id], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        let mut v = Vec::new();
        for l in lignes {
            let (annonce_id, code, url) = l?;
            let source = code
                .parse()
                .map_err(|e: unioffre_core::ValeurInconnue| crate::Erreur::Valeur(e.to_string()))?;
            v.push(SourceVue {
                annonce_id,
                source,
                url,
            });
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
            .map(|offre| self.vue_de(offre))
            .collect()
    }

    /// Offre prête à afficher (ou à modifier), si elle existe.
    pub fn offre_vue(&self, id: Id) -> Resultat<Option<OffreVue>> {
        self.offre(id)?.map(|o| self.vue_de(o)).transpose()
    }

    fn vue_de(&self, offre: Offre) -> Resultat<OffreVue> {
        Ok(OffreVue {
            employeur: offre
                .employeur_id
                .map(|id| self.nom_employeur(id))
                .transpose()?
                .flatten(),
            sources: self.sources_offre(offre.id)?,
            suivi: self.etape_suivi(offre.id)?,
            semblables: self.semblables(offre.id)?,
            offre,
        })
    }

    /// Offres enregistrées qui ressemblent à celle-ci (proposées à la fusion).
    fn semblables(&self, offre_id: Id) -> Resultat<Vec<OffreSemblable>> {
        let mut stmt = self.conn.prepare(
            "SELECT o.id, o.intitule, e.nom FROM offres_semblables s \
             JOIN offres o ON o.id = s.semblable_id \
             LEFT JOIN employeurs e ON e.id = o.employeur_id \
             WHERE s.offre_id = ?1 ORDER BY s.score DESC",
        )?;
        let lignes = stmt
            .query_map([offre_id], |r| {
                Ok((
                    r.get::<_, Id>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        lignes
            .into_iter()
            .map(|(id, intitule, employeur)| {
                Ok(OffreSemblable {
                    sources: self.sources_offre(id)?,
                    id,
                    intitule,
                    employeur,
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
    fn modification() {
        let mut db = Db::en_memoire().unwrap();
        let r = db.importer_annonce(&annonce()).unwrap();
        db.changer_statut(r.offre_id, unioffre_core::StatutOffre::Favori)
            .unwrap();
        let mut a = annonce();
        a.intitule = "Développeur Rust H/F".into();
        a.employeur_nom = Some("Nordlys".into());
        a.details.qualification = Some("Bac+5".into());
        db.modifier_offre(r.offre_id, &a).unwrap();
        let vues = db.rechercher_vues("rust").unwrap();
        assert_eq!(vues.len(), 1);
        assert_eq!(vues[0].offre.intitule, "Développeur Rust H/F");
        assert_eq!(vues[0].employeur.as_deref(), Some("Nordlys"));
        assert_eq!(vues[0].offre.statut, unioffre_core::StatutOffre::Favori);
        assert_eq!(
            vues[0].offre.details.qualification.as_deref(),
            Some("Bac+5")
        );
        assert!(db.rechercher_vues("isagri").unwrap().is_empty());
        assert!(db.modifier_offre(999, &a).is_err());
    }

    #[test]
    fn completer_depuis_la_fiche() {
        let mut db = Db::en_memoire().unwrap();
        let mut carte = annonce();
        carte.description = Some("Court.".into());
        carte.details = Default::default();
        carte.url_candidature = None;
        let r = db.importer_annonce(&carte).unwrap();
        let mut fiche = annonce();
        fiche.intitule = "Autre titre".into();
        fiche.description = Some("Description complète de la fiche.".into());
        assert!(db.completer_offre(r.offre_id, &fiche).unwrap());
        let o = db.offre(r.offre_id).unwrap().unwrap();
        assert_eq!(o.intitule, "Développeur H/F");
        assert_eq!(
            o.description.as_deref(),
            Some("Description complète de la fiche.")
        );
        assert_eq!(o.details.experience.as_deref(), Some("2 ans"));
        assert!(!db.completer_offre(r.offre_id, &fiche).unwrap());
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

    fn sur_france_travail() -> AnnonceBrute {
        AnnonceBrute {
            source: Some(Source::FranceTravail),
            id_source: Some("201XKLM".into()),
            url: Some("https://candidat.francetravail.fr/offres/recherche/detail/201XKLM".into()),
            intitule: "Développeur (H/F)".into(),
            employeur_nom: Some("ISAGRI".into()),
            lieu: Some("41 - Vendôme".into()),
            contrat: Some(Contrat::Cdi),
            description: Some("Concevoir des API. Travailler en équipe agile.".into()),
            details: unioffre_core::DetailsOffre {
                code_rome: Some("M1805".into()),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn meme_offre_sur_deux_plateformes() {
        let mut db = Db::en_memoire().unwrap();
        let r = db.importer_annonce(&annonce()).unwrap();
        let r2 = db.importer_annonce(&sur_france_travail()).unwrap();
        assert!(r2.rattachee);
        assert!(!r2.deja_importee);
        assert_eq!(r2.offre_id, r.offre_id);
        assert_eq!(r2.autres_sources, vec![Source::HelloWork]);
        assert_eq!(db.compter_offres().unwrap(), 1);
        let vue = db.offre_vue(r.offre_id).unwrap().unwrap();
        let sources: Vec<_> = vue.sources.iter().map(|s| s.source).collect();
        assert_eq!(sources, vec![Source::HelloWork, Source::FranceTravail]);
        assert!(vue.sources.iter().all(|s| s.url.is_some()));
        // Les informations de la seconde plateforme complètent l'offre.
        assert_eq!(vue.offre.details.code_rome.as_deref(), Some("M1805"));
        assert_eq!(vue.offre.intitule, "Développeur H/F");

        // Réimport depuis France Travail : reconnue, avec ses autres plateformes.
        let r3 = db.importer_annonce(&sur_france_travail()).unwrap();
        assert!(r3.deja_importee);
        assert_eq!(r3.autres_sources, vec![Source::HelloWork]);

        // Séparer l'annonce France Travail : deux offres distinctes.
        let ft = vue.sources[1].annonce_id;
        let nouvelle = db.separer_annonce(ft).unwrap();
        assert_ne!(nouvelle, r.offre_id);
        assert_eq!(db.compter_offres().unwrap(), 2);
        assert_eq!(
            db.sources_offre(nouvelle).unwrap()[0].source,
            Source::FranceTravail
        );
        assert!(db.separer_annonce(ft).is_err());
    }

    #[test]
    fn autre_ville_ou_autre_employeur_pas_rattachee() {
        let mut db = Db::en_memoire().unwrap();
        db.importer_annonce(&annonce()).unwrap();
        let mut ailleurs = sur_france_travail();
        ailleurs.lieu = Some("75 - Paris".into());
        let r = db.importer_annonce(&ailleurs).unwrap();
        assert!(!r.rattachee);
        let mut autre = sur_france_travail();
        autre.id_source = Some("2".into());
        autre.url = None;
        autre.employeur_nom = Some("Nordlys".into());
        let r = db.importer_annonce(&autre).unwrap();
        assert!(!r.rattachee);
        assert!(r.semblable.is_none());
        assert_eq!(db.compter_offres().unwrap(), 3);
    }

    #[test]
    fn semblable_puis_fusion() {
        let mut db = Db::en_memoire().unwrap();
        let r = db.importer_annonce(&annonce()).unwrap();
        db.changer_statut(r.offre_id, unioffre_core::StatutOffre::Favori)
            .unwrap();
        // Employeur inconnu côté LinkedIn : proposée, pas rattachée d'office.
        let linkedin = AnnonceBrute {
            source: Some(Source::LinkedIn),
            id_source: Some("4012345678".into()),
            url: Some("https://www.linkedin.com/jobs/view/4012345678/".into()),
            intitule: "Développeur H/F".into(),
            lieu: Some("Vendôme".into()),
            description: Some("Concevoir des API.".into()),
            ..Default::default()
        };
        let r2 = db.importer_annonce(&linkedin).unwrap();
        assert!(!r2.rattachee);
        assert_eq!(r2.semblable, Some(r.offre_id));
        let vue = db.offre_vue(r2.offre_id).unwrap().unwrap();
        assert_eq!(vue.semblables.len(), 1);
        assert_eq!(vue.semblables[0].sources[0].source, Source::HelloWork);

        db.fusionner_offres(r.offre_id, r2.offre_id).unwrap();
        assert_eq!(db.compter_offres().unwrap(), 1);
        let vue = db.offre_vue(r.offre_id).unwrap().unwrap();
        assert_eq!(vue.sources.len(), 2);
        assert_eq!(vue.offre.statut, unioffre_core::StatutOffre::Favori);
        assert!(vue.semblables.is_empty());
    }

    #[test]
    fn ignorer_une_ressemblance() {
        let mut db = Db::en_memoire().unwrap();
        let r = db.importer_annonce(&annonce()).unwrap();
        let mut a = sur_france_travail();
        a.employeur_nom = None;
        let r2 = db.importer_annonce(&a).unwrap();
        assert_eq!(r2.semblable, Some(r.offre_id));
        db.ignorer_semblable(r2.offre_id, r.offre_id).unwrap();
        assert!(
            db.offre_vue(r2.offre_id)
                .unwrap()
                .unwrap()
                .semblables
                .is_empty()
        );
    }
}

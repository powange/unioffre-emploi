// Miroir des types de unioffre-core (codes stables en snake_case).

export type StatutOffre =
  | "nouvelle" | "favori" | "surveillee" | "postulee" | "entretien" | "refusee" | "archivee";
export type Contrat = "cdi" | "cdd" | "interim" | "alternance" | "stage" | "freelance";
export type Teletravail = "sur_site" | "hybride" | "total";

export interface Salaire { min: number | null; max: number | null }

/** Informations complémentaires publiées par les plateformes. */
export interface DetailsOffre {
  numero: string | null;
  mise_a_jour_le: string | null;
  limite_le: string | null;
  experience: string | null;
  qualification: string | null;
  metier: string | null;
  code_rome: string | null;
  duree_travail: string | null;
  salaire_texte: string | null;
  duree_contrat: string | null;
  horaires: string | null;
  avantages: string | null;
  competences: string | null;
  url_candidature: string | null;
  employeur_description: string | null;
  employeur_site: string | null;
  employeur_secteur: string | null;
  employeur_effectif: string | null;
}

export const detailsVides = (): DetailsOffre => ({
  numero: null, mise_a_jour_le: null, limite_le: null, experience: null, qualification: null, metier: null,
  code_rome: null, duree_travail: null, salaire_texte: null, duree_contrat: null, horaires: null, avantages: null, competences: null, url_candidature: null,
  employeur_description: null, employeur_site: null, employeur_secteur: null, employeur_effectif: null,
});

export interface Offre {
  id: number;
  intitule: string;
  employeur_id: number | null;
  employeur_masque: boolean;
  lieu: string | null;
  code_commune: string | null;
  contrat: Contrat | null;
  teletravail: Teletravail | null;
  salaire: Salaire | null;
  description: string | null;
  publiee_le: string | null;
  details: DetailsOffre;
  statut: StatutOffre;
  note: string | null;
  creee_le: string;
  modifiee_le: string;
}

export interface NouvelleOffre {
  intitule: string;
  employeur_nom: string | null;
  lieu: string | null;
  contrat: Contrat | null;
  teletravail: Teletravail | null;
  salaire_min: number | null;
  salaire_max: number | null;
  description: string | null;
}

export type Source =
  | "france_travail" | "indeed" | "linkedin" | "apec" | "wttj" | "hellowork"
  | "la_bonne_alternance" | "site_employeur" | "manuelle" | "adzuna" | "jooble";

export const SOURCES: Record<Source, string> = {
  france_travail: "France Travail", indeed: "Indeed", linkedin: "LinkedIn", apec: "APEC",
  wttj: "Welcome to the Jungle", hellowork: "HelloWork", la_bonne_alternance: "La bonne alternance",
  site_employeur: "Site de l'employeur", manuelle: "Saisie manuelle", adzuna: "Adzuna", jooble: "Jooble",
};

/** Annonce lue sur une page ou dans un texte collé, modifiable avant enregistrement. */
export interface AnnonceBrute {
  source: Source | null;
  id_source: string | null;
  url: string | null;
  url_candidature: string | null;
  reference: string | null;
  intitule: string;
  employeur_nom: string | null;
  employeur_site: string | null;
  lieu: string | null;
  code_postal: string | null;
  contrat: Contrat | null;
  teletravail: Teletravail | null;
  salaire: Salaire | null;
  description: string | null;
  publiee_le: string | null;
  details: DetailsOffre;
}

export const annonceVide = (): AnnonceBrute => ({
  source: null, id_source: null, url: null, url_candidature: null, reference: null, intitule: "",
  employeur_nom: null, employeur_site: null, lieu: null, code_postal: null, contrat: null,
  teletravail: null, salaire: null, description: null, publiee_le: null, details: detailsVides(),
});

export type Analyse =
  | { etat: "lue"; annonce: AnnonceBrute; deja_importee: number | null }
  | { etat: "illisible"; raison: string; annonce: AnnonceBrute };

export interface ResultatImport {
  offre_id: number;
  deja_importee: boolean;
  /** Ajoutée à une offre déjà importée depuis une autre plateforme. */
  rattachee: boolean;
  /** Plateformes d'où l'offre avait déjà été importée. */
  autres_sources: Source[];
  /** Offre enregistrée qui semble identique (à confirmer). */
  semblable: number | null;
}

/** Une annonce de l'offre : la plateforme et le lien vers l'annonce d'origine. */
export interface SourceVue { annonce_id: number; source: Source; url: string | null }

/** Offre enregistrée qui ressemble à une autre (même offre sur deux plateformes ?). */
export interface OffreSemblable { id: number; intitule: string; employeur: string | null; sources: SourceVue[] }

export interface OffreVue extends Offre {
  employeur: string | null;
  /** Plateformes d'où l'offre a été importée, avec le lien de chaque annonce. */
  sources: SourceVue[];
  /** Étape dans le suivi des candidatures, si l'offre y est. */
  suivi: StatutCandidature | null;
  /** Offres déjà enregistrées qui semblent identiques (à fusionner ou non). */
  semblables: OffreSemblable[];
}

/** « France Travail et HelloWork » : noms des plateformes, sans doublon. */
export function nomsPlateformes(sources: Source[]): string {
  const noms = [...new Set(sources)].map((s) => SOURCES[s]);
  return noms.length > 1 ? `${noms.slice(0, -1).join(", ")} et ${noms[noms.length - 1]}` : (noms[0] ?? "");
}

export type StatutCandidature =
  | "a_postuler" | "postulee" | "relancee" | "entretien" | "offre_recue" | "refusee" | "abandonnee";

/** Colonnes du tableau de suivi, dans l'ordre. */
export const ETAPES: Record<StatutCandidature, string> = {
  a_postuler: "À postuler", postulee: "Postulée", relancee: "Relancée", entretien: "Entretien",
  offre_recue: "Offre reçue", refusee: "Refusée", abandonnee: "Abandonnée",
};

/** Carte du tableau de suivi. */
export interface CarteSuivi {
  id: number;
  offre_id: number;
  statut: StatutCandidature;
  postulee_le: string | null;
  canal: string | null;
  relance_le: string | null;
  note: string | null;
  /** Date et heure de l'entretien prévu (AAAA-MM-JJTHH:MM:SS). */
  entretien_le: string | null;
  intitule: string;
  employeur: string | null;
  lieu: string | null;
  url: string | null;
  url_candidature: string | null;
}

/** Annonce modifiable reprenant une offre enregistrée. */
export function annonceDeVue(o: OffreVue): AnnonceBrute {
  const s = o.sources.find((x) => x.url) ?? o.sources[0];
  return {
    ...annonceVide(),
    source: s?.source ?? "manuelle",
    url: s?.url ?? null,
    intitule: o.intitule,
    employeur_nom: o.employeur,
    lieu: o.lieu,
    contrat: o.contrat,
    teletravail: o.teletravail,
    salaire: o.salaire,
    description: o.description,
    publiee_le: o.publiee_le,
    details: { ...detailsVides(), ...o.details },
  };
}

export interface InfosApp {
  version: string;
  dossier_donnees: string;
  nb_offres: number;
  nb_a_faire: number;
  nb_suivies: number;
  /** Date (AAAA-MM-JJ) de la dernière sauvegarde automatique. */
  derniere_sauvegarde: string | null;
}

/** Une ligne de « À faire aujourd'hui ». */
export interface Rappel {
  offre_id: number;
  candidature_id: number | null;
  intitule: string;
  employeur: string | null;
  lieu: string | null;
  date: string | null;
  entretien_le: string | null;
  /** Jours écoulés (relance) ou restants (entretien, date limite). */
  jours: number;
}

export interface AFaire {
  relances: Rappel[];
  entretiens: Rappel[];
  limites: Rappel[];
  a_postuler: number;
  nouvelles: number;
  urgentes: number;
}

export const STATUTS: Record<StatutOffre, { libelle: string; fond: string; texte: string }> = {
  nouvelle: { libelle: "Nouvelle", fond: "var(--accent-pale)", texte: "var(--accent-fonce)" },
  favori: { libelle: "Favori", fond: "var(--alerte-fond)", texte: "var(--alerte-texte)" },
  surveillee: { libelle: "Surveillée", fond: "var(--violet-fond)", texte: "var(--violet-texte)" },
  postulee: { libelle: "Postulée", fond: "var(--succes-fond)", texte: "var(--succes-texte)" },
  entretien: { libelle: "Entretien", fond: "var(--succes-fond)", texte: "var(--succes-texte)" },
  refusee: { libelle: "Refusée", fond: "var(--danger-fond)", texte: "var(--danger-texte)" },
  archivee: { libelle: "Archivée", fond: "var(--neutre-pale)", texte: "var(--texte-doux)" },
};

export const CONTRATS: Record<Contrat, string> = {
  cdi: "CDI", cdd: "CDD", interim: "Intérim", alternance: "Alternance", stage: "Stage", freelance: "Freelance",
};

export const TELETRAVAIL: Record<Teletravail, string> = {
  sur_site: "Sur site", hybride: "Hybride", total: "Télétravail total",
};

/** Réglages lus par la partie Rust au lancement. */
export interface ReglagesNatifs { demarrer_reduit: boolean; rester_connecte: boolean }

export interface LienRecherche { source: Source; libelle: string; url: string }

/** Emplacement du panneau de recherche dans la fenêtre, en pixels CSS. */
export interface Cadre { x: number; y: number; largeur: number; hauteur: number }

/** Page affichée dans le panneau de recherche (null quand il est fermé). */
export type PageAffichee = { url: string; est_offre: boolean } | null;

/** Services d'offres utilisables avec une clé d'API. */
export type ServiceApi = "france_travail" | "adzuna" | "jooble";
export interface EtatService {
  service: ServiceApi;
  champs: { champ: string; libelle: string; apercu: string | null }[];
  complet: boolean;
}

export type NatureDocument = "cv" | "lettre" | "cv_en_ligne" | "autre";

export const NATURES: Record<NatureDocument, string> = {
  cv: "CV", lettre: "Lettre de motivation", cv_en_ligne: "CV en ligne", autre: "Autre",
};

/** Document de la bibliothèque. `emplacement` : fichier dans documents/, ou URL du CV en ligne. */
export interface DocumentVue {
  id: number;
  nature: NatureDocument;
  titre: string;
  emplacement: string;
  version: number;
  mis_a_jour_le: string;
  nb_candidatures: number;
}

/** Document joint à une candidature, dans la version envoyée. */
export interface PieceJointe {
  document_id: number;
  titre: string;
  nature: NatureDocument;
  version: number;
}

/** Annonce trouvée par une API d'offres ; `offre_id` si elle est déjà dans « Mes offres ». */
export interface Trouvee { annonce: AnnonceBrute; offre_id: number | null }

export interface ResultatService {
  service: ServiceApi;
  configure: boolean;
  erreur: string | null;
  total: number | null;
  annonces: Trouvee[];
}

/** Entreprise du registre officiel (API Recherche d'entreprises). */
export interface Entreprise {
  siren: string;
  siret_siege: string | null;
  nom: string;
  adresse: string | null;
  code_naf: string | null;
  tranche_effectif: string | null;
}

/** Bilan des candidatures. */
export interface Bilan {
  envoyees: number;
  envoyees_30j: number;
  reponses: number;
  entretiens: number;
  offres_recues: number;
  /** [source, envoyées, entretiens] */
  par_source: [string, number, number][];
  /** [lundi AAAA-MM-JJ, nombre] sur 8 semaines */
  par_semaine: [string, number][];
}

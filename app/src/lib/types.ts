// Miroir des types de unioffre-core (codes stables en snake_case).

export type StatutOffre =
  | "nouvelle" | "favori" | "surveillee" | "postulee" | "entretien" | "refusee" | "archivee";
export type Contrat = "cdi" | "cdd" | "interim" | "alternance" | "stage" | "freelance";
export type Teletravail = "sur_site" | "hybride" | "total";

export interface Salaire { min: number | null; max: number | null }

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

export interface InfosApp { version: string; dossier_donnees: string; nb_offres: number }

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

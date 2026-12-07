// Filtres et tri de « Mes offres » : appliqués sur la liste déjà chargée,
// mémorisés d'une session à l'autre.
import type { Contrat, OffreVue, Source, StatutOffre, Teletravail } from "./types";
import { correspondance } from "./profil.svelte";

export type FiltreStatut = "toutes" | "en_cours" | StatutOffre;
export type Periode = "toutes" | "1" | "7" | "30";
export type Tri = "import" | "publication" | "salaire" | "intitule" | "employeur" | "correspondance";
export type Vue = "cartes" | "liste";

export interface Filtres {
  statut: FiltreStatut;
  source: Source | "toutes";
  contrat: Contrat | "tous";
  teletravail: Teletravail | "tous";
  periode: Periode;
  tri: Tri;
  vue: Vue;
}

export const FILTRES_DEFAUT: Filtres = {
  statut: "toutes", source: "toutes", contrat: "tous", teletravail: "tous", periode: "toutes", tri: "import", vue: "cartes",
};

export const TRIS: Record<Tri, string> = {
  import: "Importées récemment",
  publication: "Publiées récemment",
  salaire: "Salaire le plus élevé",
  intitule: "Intitulé (A → Z)",
  employeur: "Employeur (A → Z)",
  correspondance: "Meilleure correspondance",
};

export const PERIODES: Record<Periode, string> = {
  toutes: "Toutes les dates", "1": "Dernières 24 h", "7": "7 derniers jours", "30": "30 derniers jours",
};

const CLE = "unioffre.filtres";

function lire(): Filtres {
  try {
    return { ...FILTRES_DEFAUT, ...JSON.parse(localStorage.getItem(CLE) ?? "{}") };
  } catch {
    return { ...FILTRES_DEFAUT };
  }
}

class EtatFiltres {
  valeur = $state<Filtres>(lire());

  enregistrer() {
    localStorage.setItem(CLE, JSON.stringify(this.valeur));
  }

  /** Vrai si un filtre réduit la liste (le tri et la vue n'en sont pas). */
  get actifs(): boolean {
    const f = this.valeur;
    return f.statut !== "toutes" || f.source !== "toutes" || f.contrat !== "tous" || f.teletravail !== "tous" || f.periode !== "toutes";
  }

  reinitialiser() {
    this.valeur = { ...FILTRES_DEFAUT, tri: this.valeur.tri, vue: this.valeur.vue };
    this.enregistrer();
  }
}

export const filtres = new EtatFiltres();

/** Date d'arrivée de l'offre : sa publication si connue, sinon son import. */
const dateDe = (o: OffreVue) => Date.parse(o.publiee_le ? `${o.publiee_le}T12:00:00` : o.creee_le);

/** Salaire comparable : le haut de la fourchette, sinon le bas. */
const salaireDe = (o: OffreVue) => o.salaire?.max ?? o.salaire?.min ?? -1;

export function appliquer(offres: OffreVue[], f: Filtres, maintenant = Date.now()): OffreVue[] {
  const limite = f.periode === "toutes" ? null : maintenant - Number(f.periode) * 86_400_000;
  const gardees = offres.filter(
    (o) =>
      (f.statut === "toutes" ||
        (f.statut === "en_cours" ? o.statut !== "refusee" && o.statut !== "archivee" : o.statut === f.statut)) &&
      (f.source === "toutes" || o.sources.some((s) => s.source === f.source)) &&
      (f.contrat === "tous" || o.contrat === f.contrat) &&
      (f.teletravail === "tous" || o.teletravail === f.teletravail) &&
      (limite == null || dateDe(o) >= limite),
  );
  const texte = (v: string | null) => (v ?? "￿").toLocaleLowerCase("fr");
  const scores = new Map<number, number>();
  if (f.tri === "correspondance") for (const o of gardees) scores.set(o.id, correspondance(o).score ?? -1);
  const comparer: Record<Tri, (a: OffreVue, b: OffreVue) => number> = {
    correspondance: (a, b) => (scores.get(b.id) ?? -1) - (scores.get(a.id) ?? -1),
    import: (a, b) => Date.parse(b.creee_le) - Date.parse(a.creee_le),
    publication: (a, b) => dateDe(b) - dateDe(a),
    salaire: (a, b) => salaireDe(b) - salaireDe(a),
    intitule: (a, b) => texte(a.intitule).localeCompare(texte(b.intitule), "fr"),
    employeur: (a, b) => texte(a.employeur).localeCompare(texte(b.employeur), "fr"),
  };
  return [...gardees].sort(comparer[f.tri]);
}

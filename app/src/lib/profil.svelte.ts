// Profil de recherche et score de correspondance d'une offre avec lui.
// Tout est calculé dans l'appli, à partir des informations de l'offre.
import type { Contrat, OffreVue, Teletravail } from "./types";

export interface Profil {
  /** Compétences et mots-clés, séparés par des virgules ou des retours à la ligne. */
  competences: string;
  contrats: Contrat[];
  /** Télétravail souhaité : « hybride » accepte aussi le total. */
  teletravail: Teletravail | "indifferent";
  /** Salaire annuel brut minimum, en euros. */
  salaireMin: number | null;
}

export const PROFIL_VIDE: Profil = { competences: "", contrats: [], teletravail: "indifferent", salaireMin: null };

const CLE = "unioffre.profil";

class EtatProfil {
  valeur = $state<Profil>(lire());

  enregistrer() {
    localStorage.setItem(CLE, JSON.stringify(this.valeur));
  }

  /** Vrai dès qu'un critère est renseigné. */
  get rempli(): boolean {
    const p = this.valeur;
    return motsCles(p).length > 0 || p.contrats.length > 0 || p.teletravail !== "indifferent" || !!p.salaireMin;
  }
}

function lire(): Profil {
  try {
    return { ...PROFIL_VIDE, ...JSON.parse(localStorage.getItem(CLE) ?? "{}") };
  } catch {
    return { ...PROFIL_VIDE };
  }
}

export const profil = new EtatProfil();

/** Minuscules, sans accents ni ponctuation superflue. */
export function normaliser(s: string): string {
  return s
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9+#.]+/g, " ")
    // Point final d'une phrase (« … Docker. ») ; on garde « node.js », « .net ».
    .replace(/\.+(\s|$)/g, " ")
    .trim();
}

export function motsCles(p: Profil): string[] {
  return [...new Set(p.competences.split(/[,;\n]/).map(normaliser).filter(Boolean))];
}

export interface Critere { libelle: string; ok: boolean | null }
export interface Correspondance {
  /** De 0 à 100, ou null si le profil est vide. */
  score: number | null;
  criteres: Critere[];
  trouves: string[];
  manquants: string[];
}

/** Texte de l'offre où chercher les compétences. */
function texteOffre(o: OffreVue): string {
  const d = o.details ?? {};
  return ` ${normaliser([o.intitule, o.description, d.competences, d.metier, d.qualification].filter(Boolean).join(" "))} `;
}

/** Un mot-clé est trouvé s'il apparaît comme mot entier (ou groupe de mots). */
function contient(texte: string, mot: string): boolean {
  return texte.includes(` ${mot} `) || texte.includes(` ${mot}s `);
}

export function correspondance(o: OffreVue, p: Profil = profil.valeur): Correspondance {
  const mots = motsCles(p);
  const criteres: Critere[] = [];
  let points = 0;
  let poids = 0;

  const texte = texteOffre(o);
  const trouves = mots.filter((m) => contient(texte, m));
  const manquants = mots.filter((m) => !trouves.includes(m));
  if (mots.length) {
    poids += 60;
    points += (60 * trouves.length) / mots.length;
    criteres.push({ libelle: `Compétences : ${trouves.length} sur ${mots.length}`, ok: trouves.length * 2 >= mots.length });
  }

  if (p.contrats.length) {
    if (o.contrat) {
      poids += 15;
      const ok = p.contrats.includes(o.contrat);
      if (ok) points += 15;
      criteres.push({ libelle: ok ? "Contrat souhaité" : "Autre contrat que ceux souhaités", ok });
    } else criteres.push({ libelle: "Contrat non précisé", ok: null });
  }

  if (p.teletravail !== "indifferent") {
    if (o.teletravail) {
      poids += 10;
      const ok =
        o.teletravail === p.teletravail ||
        (p.teletravail === "hybride" && o.teletravail === "total");
      if (ok) points += 10;
      criteres.push({ libelle: ok ? "Télétravail comme souhaité" : "Télétravail différent du souhait", ok });
    } else criteres.push({ libelle: "Télétravail non précisé", ok: null });
  }

  if (p.salaireMin) {
    const haut = o.salaire?.max ?? o.salaire?.min ?? null;
    if (haut != null) {
      poids += 15;
      const ok = haut >= p.salaireMin;
      if (ok) points += 15;
      criteres.push({ libelle: ok ? "Salaire au niveau souhaité" : "Salaire sous votre minimum", ok });
    } else criteres.push({ libelle: "Salaire non précisé", ok: null });
  }

  return { score: poids ? Math.round((100 * points) / poids) : null, criteres, trouves, manquants };
}

/** Couleur du badge selon le score. */
export function niveau(score: number): "fort" | "moyen" | "faible" {
  return score >= 70 ? "fort" : score >= 40 ? "moyen" : "faible";
}

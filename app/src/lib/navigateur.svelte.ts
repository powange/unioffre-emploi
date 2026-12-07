// Panneau « Recherche sur les plateformes » : état partagé entre la
// recherche fédérée, le panneau lui-même et l'import d'offre.
import { listen } from "@tauri-apps/api/event";
import { api, dansTauri } from "./api";
import type { AnnonceBrute, PageAffichee, Source } from "./types";

/** Offre enregistrée d'un clic depuis le panneau. */
export interface Importee {
  offre_id: number;
  intitule: string;
  employeur: string | null;
  deja_importee: boolean;
  /** Offre déjà présente, complétée avec les informations de sa fiche. */
  completee: boolean;
  /** Ajoutée à une offre déjà importée depuis une autre plateforme. */
  rattachee: boolean;
  /** Plateformes d'où l'offre avait déjà été importée. */
  autres_sources: Source[];
  /** Offre enregistrée qui semble identique (à confirmer dans « Mes offres »). */
  semblable: number | null;
}

let compteur = 0;

class Navigateur {
  /** Vrai quand le panneau est affiché à côté de la recherche. */
  ouvert = $state(false);
  /** Plateforme ouverte en dernier (pour son logo et son nom). */
  source = $state<Source | null>(null);
  /** Dernière adresse demandée ; `n` change à chaque demande. */
  demande = $state<{ url: string; n: number } | null>(null);
  /** Page affichée dans le panneau, signalée par l'appli. */
  page = $state<PageAffichee>(null);
  /** Dernière offre importée d'un clic (affichée dans la barre du panneau). */
  derniere = $state<Importee | null>(null);
  /** Nombre d'imports, pour rafraîchir la liste des offres. */
  imports = $state(0);
  /** Offre illisible à compléter dans le formulaire ; `n` change à chaque envoi. */
  aVerifier = $state<{ annonce: AnnonceBrute; n: number } | null>(null);
  /** Offre à ouvrir dans le formulaire de modification ; `n` change à chaque demande. */
  aModifier = $state<{ id: number; n: number } | null>(null);

  modifier(id: number) {
    this.aModifier = { id, n: ++compteur };
  }

  /** Nombre de fenêtres modales ouvertes : le panneau est caché tant qu'il y en a. */
  masques = $state(0);

  masquer(oui: boolean) {
    this.masques = Math.max(0, this.masques + (oui ? 1 : -1));
  }

  /** Numéro de la dernière demande chargée dans le panneau (non réactif). */
  chargee = 0;

  constructor() {
    if (!dansTauri) return;
    void listen<PageAffichee>("navigateur-url", (e) => (this.page = e.payload));
    void listen<Importee>("offre-importee", (e) => {
      this.derniere = e.payload;
      this.imports++;
    });
    void listen<AnnonceBrute>("offre-a-verifier", (e) => (this.aVerifier = { annonce: e.payload, n: ++compteur }));
  }

  ouvrir(url: string, source: Source) {
    // Nouvelle recherche : le bandeau du dernier import ne la concerne plus.
    this.derniere = null;
    this.source = source;
    this.ouvert = true;
    this.demande = { url, n: ++compteur };
  }

  importerAffichee() {
    void api.importerPageAffichee();
  }

  fermer() {
    this.ouvert = false;
    this.page = null;
    this.demande = null;
    this.chargee = 0;
    void api.fermerNavigateur();
  }
}

export const navigateur = new Navigateur();

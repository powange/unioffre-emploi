// Panneau « Recherche sur les plateformes » : état partagé entre la
// recherche fédérée, le panneau lui-même et l'import d'offre.
import { listen } from "@tauri-apps/api/event";
import { api, dansTauri } from "./api";
import type { PageAffichee, Source } from "./types";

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
  /** Offre à importer depuis la barre du panneau ; `n` change à chaque clic. */
  aImporter = $state<{ url: string; n: number } | null>(null);

  /** Numéro de la dernière demande chargée dans le panneau (non réactif). */
  chargee = 0;

  constructor() {
    if (dansTauri) void listen<PageAffichee>("navigateur-url", (e) => (this.page = e.payload));
  }

  ouvrir(url: string, source: Source) {
    this.source = source;
    this.ouvert = true;
    this.demande = { url, n: ++compteur };
  }

  importerAffichee() {
    if (this.page?.est_offre) this.aImporter = { url: this.page.url, n: ++compteur };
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

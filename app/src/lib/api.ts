import { invoke } from "@tauri-apps/api/core";
import type { InfosApp, NouvelleOffre, Offre, StatutOffre } from "./types";

/** Vrai quand l'interface tourne dans l'appli (et non dans un simple navigateur). */
export const dansTauri = "__TAURI_INTERNALS__" in window;

export const api = {
  infos: () => invoke<InfosApp>("infos_app"),
  rechercher: (requete: string) => invoke<Offre[]>("rechercher_offres", { requete }),
  creer: (offre: NouvelleOffre) => invoke<number>("creer_offre", { offre }),
  changerStatut: (id: number, statut: StatutOffre) => invoke<void>("changer_statut", { id, statut }),
  supprimer: (id: number) => invoke<void>("supprimer_offre", { id }),
  sauvegarderAvantMaj: () => invoke<string>("sauvegarder_base"),
};

// Mise à jour automatique : vérification au démarrage puis toutes les 24 h,
// bandeau « Installer maintenant / Au prochain démarrage ».
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { api, dansTauri } from "./api";

const CLE_AU_DEMARRAGE = "maj.installerAuDemarrage";
const INTERVALLE_MS = 24 * 60 * 60 * 1000;

type Etat =
  | { nom: "inactif" }
  | { nom: "verification" }
  | { nom: "a_jour"; verifieLe: Date }
  | { nom: "disponible"; version: string; notes: string }
  | { nom: "reportee"; version: string }
  | { nom: "telechargement"; version: string; recu: number; total: number | null }
  | { nom: "installation"; version: string }
  | { nom: "erreur"; message: string };

class MiseAJour {
  etat = $state<Etat>({ nom: "inactif" });
  #update: Update | null = null;
  #minuteur: ReturnType<typeof setInterval> | null = null;

  /** À appeler une fois au lancement de l'appli. */
  demarrer() {
    if (!dansTauri || this.#minuteur) return;
    void this.verifier(true);
    this.#minuteur = setInterval(() => void this.verifier(false), INTERVALLE_MS);
  }

  async verifier(auDemarrage = false) {
    if (!dansTauri) return;
    if (this.etat.nom === "telechargement" || this.etat.nom === "installation") return;
    this.etat = { nom: "verification" };
    try {
      const update = await check();
      if (!update) {
        this.#update = null;
        this.etat = { nom: "a_jour", verifieLe: new Date() };
        return;
      }
      this.#update = update;
      if (auDemarrage && localStorage.getItem(CLE_AU_DEMARRAGE) === update.version) {
        await this.installer();
        return;
      }
      this.etat = { nom: "disponible", version: update.version, notes: update.body ?? "" };
    } catch (e) {
      this.etat = { nom: "erreur", message: String(e) };
    }
  }

  /** « Au prochain démarrage » : la mise à jour s'installera au lancement suivant. */
  reporter() {
    if (!this.#update) return;
    localStorage.setItem(CLE_AU_DEMARRAGE, this.#update.version);
    this.etat = { nom: "reportee", version: this.#update.version };
  }

  async installer() {
    const update = this.#update;
    if (!update) return;
    const version = update.version;
    try {
      // La base est sauvegardée juste avant l'installation.
      await api.sauvegarderAvantMaj();
      this.etat = { nom: "telechargement", version, recu: 0, total: null };
      await update.downloadAndInstall((ev) => {
        if (this.etat.nom !== "telechargement") return;
        if (ev.event === "Started") {
          this.etat = { ...this.etat, total: ev.data.contentLength ?? null };
        } else if (ev.event === "Progress") {
          this.etat = { ...this.etat, recu: this.etat.recu + ev.data.chunkLength };
        } else {
          this.etat = { nom: "installation", version };
        }
      });
      localStorage.removeItem(CLE_AU_DEMARRAGE);
      // Sous Windows, l'installeur ferme l'appli ; ailleurs on relance nous-mêmes.
      await relaunch();
    } catch (e) {
      this.etat = { nom: "erreur", message: String(e) };
    }
  }
}

export const maj = new MiseAJour();

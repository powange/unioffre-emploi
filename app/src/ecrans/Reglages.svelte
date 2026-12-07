<script lang="ts">
  import { onMount } from "svelte";
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { INTERVALLES, maj } from "../lib/maj.svelte";
  import { api, dansTauri } from "../lib/api";
  import { theme, type ChoixTheme } from "../lib/theme.svelte";
  import type { InfosApp, ReglagesNatifs } from "../lib/types";
  import ClesApi from "./ClesApi.svelte";

  let { infos }: { infos: InfosApp | null } = $props();

  const THEMES: { id: ChoixTheme; libelle: string }[] = [
    { id: "systeme", libelle: "Comme Windows" },
    { id: "clair", libelle: "Clair" },
    { id: "sombre", libelle: "Sombre" },
  ];

  let lancementAuto = $state(false);
  let natifs = $state<ReglagesNatifs>({ demarrer_reduit: false, rester_connecte: true });
  let erreurDemarrage = $state<string | null>(null);
  let erreurNavigation = $state<string | null>(null);
  let effacement = $state<"" | "en_cours" | "fait">("");

  onMount(async () => {
    if (!dansTauri) return;
    try {
      lancementAuto = await isEnabled();
      natifs = await api.lireReglages();
    } catch (e) {
      erreurDemarrage = String(e);
    }
  });

  async function changerLancementAuto(actif: boolean) {
    erreurDemarrage = null;
    try {
      await (actif ? enable() : disable());
      lancementAuto = await isEnabled();
    } catch (e) {
      erreurDemarrage = String(e);
      lancementAuto = !actif;
    }
  }

  /** Enregistre un réglage natif ; renvoie l'erreur éventuelle. */
  async function changerNatif(modif: Partial<ReglagesNatifs>): Promise<string | null> {
    const nouveaux = { ...natifs, ...modif };
    try {
      await api.ecrireReglages(nouveaux);
      natifs = nouveaux;
      return null;
    } catch (e) {
      return String(e);
    }
  }

  async function effacerNavigation() {
    erreurNavigation = null;
    effacement = "en_cours";
    try {
      await api.effacerDonneesNavigation();
      effacement = "fait";
    } catch (e) {
      erreurNavigation = String(e);
      effacement = "";
    }
  }
</script>

<div class="ecran">
  <h1>Réglages</h1>

  <section class="carte bloc">
    <h2>Apparence</h2>
    <div class="choix" role="radiogroup" aria-label="Thème">
      {#each THEMES as t (t.id)}
        <label class="option">
          <input type="radio" name="theme" value={t.id} checked={theme.choix === t.id} onchange={() => theme.choisir(t.id)} />
          {t.libelle}
        </label>
      {/each}
    </div>
  </section>

  <section class="carte bloc">
    <h2>Démarrage</h2>
    <label class="option">
      <input type="checkbox" disabled={!dansTauri} checked={lancementAuto} onchange={(e) => changerLancementAuto(e.currentTarget.checked)} />
      Lancer Unioffre Emploi à l'ouverture de ma session Windows
    </label>
    <label class="option" class:inactif={!lancementAuto}>
      <input type="checkbox" disabled={!dansTauri || !lancementAuto} checked={natifs.demarrer_reduit} onchange={async (e) => (erreurDemarrage = await changerNatif({ demarrer_reduit: e.currentTarget.checked }))} />
      Dans ce cas, démarrer réduit dans la zone de notification (près de l'horloge)
    </label>
    <p class="doux">Un clic sur l'icône de la zone de notification ouvre la fenêtre ; son menu permet aussi de quitter.</p>
    {#if erreurDemarrage}<p role="alert">Erreur : {erreurDemarrage}</p>{/if}
  </section>

  <section class="carte bloc">
    <h2>Mises à jour</h2>
    <p>Version installée : <strong>{infos ? `v${infos.version}` : "—"}</strong></p>
    <p class="doux">Chaque mise à jour est signée et vérifiée avant installation ; vos données sont sauvegardées juste avant.</p>
    <label class="champ frequence">
      Rechercher une mise à jour
      <select value={maj.intervalleMinutes} onchange={(e) => maj.changerIntervalle(Number(e.currentTarget.value))}>
        {#each INTERVALLES as i (i.minutes)}<option value={i.minutes}>{i.libelle}</option>{/each}
      </select>
    </label>
    <label class="option">
      <input type="checkbox" checked={maj.automatique} onchange={(e) => maj.changerAutomatique(e.currentTarget.checked)} />
      Installer automatiquement, sans demander (l'appli redémarre seule)
    </label>
    <p aria-live="polite">
      {#if maj.etat.nom === "verification"}
        Vérification…
      {:else if maj.etat.nom === "a_jour"}
        Vous avez la dernière version (vérifié à {maj.etat.verifieLe.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}).
      {:else if maj.etat.nom === "disponible"}
        Version {maj.etat.version} disponible.
      {:else if maj.etat.nom === "reportee"}
        Version {maj.etat.version} : installation au prochain démarrage.
      {:else if maj.etat.nom === "erreur"}
        Impossible de vérifier : {maj.etat.message}
      {/if}
    </p>
    {#if maj.etat.nom === "disponible" && maj.etat.notes}
      <div class="notes">
        <p class="etiquette">Nouveautés</p>
        <p>{maj.etat.notes}</p>
      </div>
    {/if}
    <div class="actions">
      <button class="bouton secondaire" disabled={!dansTauri || maj.etat.nom === "verification"} onclick={() => maj.verifier()}>
        Rechercher une mise à jour
      </button>
      {#if maj.etat.nom === "disponible" || maj.etat.nom === "reportee"}
        <button class="bouton" onclick={() => maj.installer()}>Installer maintenant</button>
      {/if}
    </div>
  </section>

  <section class="carte bloc">
    <h2>Navigation sur les plateformes</h2>
    <label class="option">
      <input type="checkbox" disabled={!dansTauri} checked={natifs.rester_connecte} onchange={async (e) => (erreurNavigation = await changerNatif({ rester_connecte: e.currentTarget.checked }))} />
      Rester connecté aux plateformes (France Travail, LinkedIn…) d'un lancement à l'autre
    </label>
    <p class="doux">
      Le panneau de recherche garde ses cookies sur ce PC. Certaines plateformes ferment quand même la session au bout d'un
      certain temps : il suffit alors de se reconnecter.
    </p>
    <div class="actions">
      <button class="bouton secondaire" disabled={!dansTauri || effacement === "en_cours"} onclick={effacerNavigation}>
        Effacer les données de navigation
      </button>
    </div>
    {#if effacement === "fait"}<p role="status">Cookies et connexions effacés : vous êtes déconnecté de toutes les plateformes.</p>{/if}
    {#if erreurNavigation}<p role="alert">Erreur : {erreurNavigation}</p>{/if}
  </section>

  <ClesApi />

  <section class="carte bloc">
    <h2>Données</h2>
    <p class="doux">Tout reste sur ce PC, sans compte ni serveur. Le dossier peut être sauvegardé tel quel.</p>
    <p><code>{infos?.dossier_donnees ?? "—"}</code></p>
    <p class="doux">
      Une copie de la base est faite chaque jour au démarrage, dans le sous-dossier <code>sauvegardes</code> ; les 7 dernières sont gardées.
      {#if infos?.derniere_sauvegarde}Dernière copie : {new Date(`${infos.derniere_sauvegarde}T12:00:00`).toLocaleDateString("fr-FR")}.{/if}
    </p>
  </section>
</div>

<style>
  .ecran { display: flex; flex-direction: column; gap: 20px; width: 100%; }
  .bloc { display: flex; flex-direction: column; gap: 8px; }
  .bloc p { margin: 0; }
  .doux { color: var(--texte-doux); }
  .notes { background: var(--accent-tres-pale); border-radius: var(--rayon); padding: 12px; white-space: pre-line; }
  .actions { display: flex; gap: 8px; margin-top: 8px; }
  code { word-break: break-all; }
  .frequence { max-width: 320px; }
  .choix { display: flex; gap: 20px; flex-wrap: wrap; }
  .option { display: flex; align-items: center; gap: 8px; cursor: pointer; }
  .option input { width: 18px; height: 18px; accent-color: var(--accent); margin: 0; }
  .inactif { color: var(--texte-doux); }
</style>

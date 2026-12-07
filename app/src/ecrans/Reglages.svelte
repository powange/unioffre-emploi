<script lang="ts">
  import { onMount } from "svelte";
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { INTERVALLES, maj } from "../lib/maj.svelte";
  import { api, dansTauri } from "../lib/api";
  import { theme, type ChoixTheme } from "../lib/theme.svelte";
  import type { InfosApp } from "../lib/types";

  let { infos }: { infos: InfosApp | null } = $props();

  const THEMES: { id: ChoixTheme; libelle: string }[] = [
    { id: "systeme", libelle: "Comme Windows" },
    { id: "clair", libelle: "Clair" },
    { id: "sombre", libelle: "Sombre" },
  ];

  let lancementAuto = $state(false);
  let demarrerReduit = $state(false);
  let erreurDemarrage = $state<string | null>(null);

  onMount(async () => {
    if (!dansTauri) return;
    try {
      lancementAuto = await isEnabled();
      demarrerReduit = (await api.lireReglages()).demarrer_reduit;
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

  async function changerDemarrerReduit(actif: boolean) {
    erreurDemarrage = null;
    try {
      await api.ecrireReglages({ demarrer_reduit: actif });
      demarrerReduit = actif;
    } catch (e) {
      erreurDemarrage = String(e);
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
      <input type="checkbox" disabled={!dansTauri || !lancementAuto} checked={demarrerReduit} onchange={(e) => changerDemarrerReduit(e.currentTarget.checked)} />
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
    <h2>Données</h2>
    <p class="doux">Tout reste sur ce PC, sans compte ni serveur. Le dossier peut être sauvegardé tel quel.</p>
    <p><code>{infos?.dossier_donnees ?? "—"}</code></p>
  </section>
</div>

<style>
  .ecran { display: flex; flex-direction: column; gap: 20px; max-width: 1080px; }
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

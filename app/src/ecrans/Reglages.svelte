<script lang="ts">
  import { maj } from "../lib/maj.svelte";
  import { dansTauri } from "../lib/api";
  import type { InfosApp } from "../lib/types";

  let { infos }: { infos: InfosApp | null } = $props();
</script>

<div class="ecran">
  <h1>Réglages</h1>

  <section class="carte bloc">
    <h2>Mises à jour</h2>
    <p>Version installée : <strong>{infos ? `v${infos.version}` : "—"}</strong></p>
    <p class="doux">L'appli vérifie au démarrage puis toutes les 24 heures. Chaque mise à jour est signée et vérifiée avant installation.</p>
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
</style>

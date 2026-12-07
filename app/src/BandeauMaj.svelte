<script lang="ts">
  import { maj } from "./lib/maj.svelte";

  let { voirNouveautes }: { voirNouveautes: () => void } = $props();

  const pourcentage = $derived(
    maj.etat.nom === "telechargement" && maj.etat.total
      ? Math.round((maj.etat.recu / maj.etat.total) * 100)
      : null,
  );
</script>

{#if maj.etat.nom === "disponible"}
  <div class="bandeau" role="status">
    <span class="texte">
      <strong>Nouvelle version {maj.etat.version} disponible</strong>
      <span>L'installation prend moins d'une minute ; vos données sont sauvegardées avant.</span>
    </span>
    <span class="actions">
      <button class="bouton" onclick={() => maj.installer()}>Installer maintenant</button>
      <button class="bouton secondaire" onclick={() => maj.reporter()}>Au prochain démarrage</button>
      <button class="bouton lien" onclick={voirNouveautes}>Voir les nouveautés</button>
    </span>
  </div>
{:else if maj.etat.nom === "telechargement" || maj.etat.nom === "installation"}
  <div class="bandeau" role="status" aria-live="polite">
    <span class="texte">
      <strong>Mise à jour vers {maj.etat.version}</strong>
      <span>
        {#if maj.etat.nom === "installation"}
          Installation… l'appli va redémarrer.
        {:else if pourcentage !== null}
          Téléchargement : {pourcentage} %
        {:else}
          Téléchargement…
        {/if}
      </span>
    </span>
  </div>
{/if}

<style>
  .bandeau {
    max-width: 1080px; margin-bottom: 24px; background: var(--accent-pale); color: var(--accent-fonce);
    border-radius: 12px; padding: 12px 16px; display: flex; flex-wrap: wrap; gap: 12px;
    align-items: center; justify-content: space-between;
  }
  .texte { display: flex; flex-direction: column; gap: 2px; }
  .texte span { font-size: 13px; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
</style>

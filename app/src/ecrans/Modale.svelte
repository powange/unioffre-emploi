<script lang="ts">
  import { onDestroy, onMount, type Snippet } from "svelte";
  import { navigateur } from "../lib/navigateur.svelte";

  let { titre, onFermer, children }: { titre: string; onFermer: () => void; children: Snippet } = $props();

  // La page de la plateforme est une vue native posée par-dessus l'interface :
  // on la cache tant que la fenêtre modale est ouverte.
  onMount(() => navigateur.masquer(true));
  onDestroy(() => navigateur.masquer(false));

  function touche(e: KeyboardEvent) {
    if (e.key === "Escape") onFermer();
  }
</script>

<svelte:window onkeydown={touche} />

<div class="fond" role="presentation" onclick={(e) => e.target === e.currentTarget && onFermer()}>
  <div class="modale carte" role="dialog" aria-modal="true" aria-label={titre}>
    <div class="entete">
      <h2>{titre}</h2>
      <button class="bouton secondaire fermer" onclick={onFermer} aria-label="Fermer">✕</button>
    </div>
    <div class="contenu">{@render children()}</div>
  </div>
</div>

<style>
  .fond {
    position: fixed; inset: 0; z-index: 100; background: rgba(10, 14, 22, 0.55);
    display: flex; align-items: flex-start; justify-content: center; padding: 48px 16px; overflow-y: auto;
  }
  .modale { width: min(960px, 100%); display: flex; flex-direction: column; gap: 16px; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .entete h2 { margin: 0; }
  .fermer { height: 36px; width: 36px; padding: 0; }
  .contenu { display: flex; flex-direction: column; gap: 12px; }
</style>

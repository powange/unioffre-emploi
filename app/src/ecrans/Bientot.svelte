<script lang="ts">
  let { titre, version, children }: { titre: string; version: string; children: import("svelte").Snippet } = $props();
</script>

<div class="ecran">
  <h1>{titre}</h1>
  <div class="carte">
    <p class="etiquette">Prévu en {version}</p>
    <p>{@render children()}</p>
  </div>
</div>

<style>
  .ecran { display: flex; flex-direction: column; gap: 20px; max-width: 1080px; }
  .carte p { margin: 0 0 8px; }
</style>

<script lang="ts">
  import { correspondance, niveau, profil } from "../lib/profil.svelte";
  import type { OffreVue } from "../lib/types";

  let { offre }: { offre: OffreVue } = $props();
  const c = $derived(profil.rempli ? correspondance(offre, profil.valeur) : null);
</script>

{#if c && c.score !== null}
  <span
    class="score {niveau(c.score)}"
    title={`Correspondance avec votre profil : ${c.criteres.map((x) => x.libelle).join(" · ")}`}
  >{c.score} %</span>
{/if}

<style>
  .score {
    display: inline-flex; align-items: center; padding: 3px 9px; border-radius: 999px; font-size: 12px; font-weight: 700;
    white-space: nowrap;
  }
  .fort { background: var(--succes-fond); color: var(--succes-texte); }
  .moyen { background: var(--alerte-fond); color: var(--alerte-texte); }
  .faible { background: var(--neutre-pale); color: var(--texte-doux); }
</style>

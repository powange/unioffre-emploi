<script lang="ts">
  import { PERIODES, TRIS, filtres } from "../lib/filtres.svelte";
  import { CONTRATS, SOURCES, STATUTS, TELETRAVAIL, type Source } from "../lib/types";

  /** Plateformes présentes dans les offres (pour le filtre « Plateforme »). */
  let { plateformes }: { plateformes: Source[] } = $props();
</script>

<div class="filtres" role="group" aria-label="Filtres">
  <label class="champ mini">Statut
    <select bind:value={filtres.valeur.statut} onchange={() => filtres.enregistrer()}>
      <option value="toutes">Tous</option>
      <option value="en_cours">En cours (hors refusées et archivées)</option>
      {#each Object.entries(STATUTS) as [code, st] (code)}<option value={code}>{st.libelle}</option>{/each}
    </select>
  </label>
  <label class="champ mini">Plateforme
    <select bind:value={filtres.valeur.source} onchange={() => filtres.enregistrer()}>
      <option value="toutes">Toutes</option>
      {#each plateformes as src (src)}<option value={src}>{SOURCES[src]}</option>{/each}
    </select>
  </label>
  <label class="champ mini">Contrat
    <select bind:value={filtres.valeur.contrat} onchange={() => filtres.enregistrer()}>
      <option value="tous">Tous</option>
      {#each Object.entries(CONTRATS) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
    </select>
  </label>
  <label class="champ mini">Télétravail
    <select bind:value={filtres.valeur.teletravail} onchange={() => filtres.enregistrer()}>
      <option value="tous">Tous</option>
      {#each Object.entries(TELETRAVAIL) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
    </select>
  </label>
  <label class="champ mini">Date
    <select bind:value={filtres.valeur.periode} onchange={() => filtres.enregistrer()}>
      {#each Object.entries(PERIODES) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
    </select>
  </label>
  <label class="champ mini">Trier par
    <select bind:value={filtres.valeur.tri} onchange={() => filtres.enregistrer()}>
      {#each Object.entries(TRIS) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
    </select>
  </label>
</div>

<style>
  .filtres { display: flex; flex-wrap: wrap; gap: 10px 12px; align-items: flex-end; }
  .mini { font-size: 12px; gap: 4px; }
  .mini select { height: 34px; font-size: 13px; padding: 0 8px; }
</style>

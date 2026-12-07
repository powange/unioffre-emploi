<script lang="ts">
  import { api } from "../lib/api";
  import type { LienRecherche } from "../lib/types";

  const CLE = "recherche.derniere";
  const derniere = JSON.parse(localStorage.getItem(CLE) ?? "{}") as { mots?: string; lieu?: string };

  let mots = $state(derniere.mots ?? "");
  let lieu = $state(derniere.lieu ?? "");
  let liens = $state<LienRecherche[]>([]);
  let erreur = $state<string | null>(null);

  $effect(() => {
    const m = mots;
    const l = lieu;
    localStorage.setItem(CLE, JSON.stringify({ mots: m, lieu: l }));
    api.liensPlateformes(m, l).then((r) => (liens = r)).catch((e) => (erreur = String(e)));
  });

  async function ouvrir(url: string) {
    erreur = null;
    try {
      await api.ouvrirNavigateur(url);
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<section class="carte bloc">
  <h2>Rechercher sur les plateformes</h2>
  <div class="ligne">
    <label class="champ mots">Mots-clés ou métier<input bind:value={mots} placeholder="ex. développeur Rust" /></label>
    <label class="champ">Lieu<input bind:value={lieu} placeholder="ex. Lyon" /></label>
  </div>
  <div class="plateformes">
    {#each liens as l (l.source)}
      <button class="bouton secondaire" disabled={!mots.trim()} onclick={() => ouvrir(l.url)}>{l.libelle}</button>
    {/each}
  </div>
  <p class="doux">
    La recherche s'ouvre dans une fenêtre à part, où vous naviguez comme d'habitude. Dès qu'une offre y est affichée,
    le bouton « Importer cette offre » apparaît ci-dessous. Astuce : placez les deux fenêtres côte à côte (touche Windows + flèche).
  </p>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
</section>

<style>
  .bloc { display: flex; flex-direction: column; gap: 12px; }
  .ligne { display: flex; gap: 12px; flex-wrap: wrap; }
  .ligne .champ { flex: 1 1 200px; }
  .ligne .mots { flex: 2 1 280px; }
  .plateformes { display: flex; gap: 8px; flex-wrap: wrap; }
  .doux { margin: 0; color: var(--texte-doux); font-size: 13px; }
</style>

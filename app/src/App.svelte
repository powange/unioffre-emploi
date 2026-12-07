<script lang="ts">
  import { onMount } from "svelte";
  import BandeauMaj from "./BandeauMaj.svelte";
  import Aujourdhui from "./ecrans/Aujourdhui.svelte";
  import Recherche from "./ecrans/Recherche.svelte";
  import Suivi from "./ecrans/Suivi.svelte";
  import Documents from "./ecrans/Documents.svelte";
  import Reglages from "./ecrans/Reglages.svelte";
  import { api, dansTauri } from "./lib/api";
  import { maj } from "./lib/maj.svelte";
  import type { InfosApp } from "./lib/types";

  type Ecran = "aujourdhui" | "recherche" | "suivi" | "documents" | "reglages";
  const ECRANS: { id: Ecran; libelle: string }[] = [
    { id: "aujourdhui", libelle: "Aujourd'hui" },
    { id: "recherche", libelle: "Recherche" },
    { id: "suivi", libelle: "Suivi des candidatures" },
    { id: "documents", libelle: "Documents et CV" },
    { id: "reglages", libelle: "Réglages" },
  ];

  let ecran = $state<Ecran>("aujourdhui");
  /** Offre ou candidature à ouvrir en arrivant sur l'écran (depuis « Aujourd'hui »). */
  let ficheId = $state<number | null>(null);
  let carteId = $state<number | null>(null);
  /** Change à chaque navigation pour recréer l'écran demandé. */
  let visite = $state(0);

  function aller(e: Ecran, options: { fiche?: number; carte?: number } = {}) {
    ficheId = options.fiche ?? null;
    carteId = options.carte ?? null;
    ecran = e;
    visite++;
    void rafraichirInfos();
  }
  let infos = $state<InfosApp | null>(null);

  async function rafraichirInfos() {
    if (dansTauri) infos = await api.infos();
  }

  onMount(() => {
    void rafraichirInfos();
    maj.demarrer();
  });
</script>

<div class="appli">
  <nav aria-label="Navigation principale">
    <div class="logo">
      <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden="true">
        <rect x="1" y="1" width="26" height="26" rx="7" fill="#1F5BD6" />
        <path d="M8 9v6a6 6 0 0 0 12 0V9" stroke="#FFFFFF" stroke-width="2.4" fill="none" stroke-linecap="round" />
      </svg>
      <span>Unioffre <span class="accent">Emploi</span></span>
    </div>
    {#each ECRANS as e (e.id)}
      <button class="nav" class:actif={ecran === e.id} aria-current={ecran === e.id ? "page" : undefined} onclick={() => aller(e.id)}>
        {e.libelle}
        {#if infos && e.id === "aujourdhui" && infos.nb_a_faire > 0}
          <span class="pastille" title="Relances, entretiens et dates limites à traiter">{infos.nb_a_faire}</span>
        {:else}
          <span class="compteur">
            {#if e.id === "recherche" && infos}{infos.nb_offres}{/if}
            {#if e.id === "suivi" && infos}{infos.nb_suivies}{/if}
          </span>
        {/if}
      </button>
    {/each}
    <p class="version" title="Version installée">{infos ? `Unioffre Emploi v${infos.version}` : ""}</p>
  </nav>

  <main>
    <BandeauMaj voirNouveautes={() => aller("reglages")} />
    {#key visite}
    {#if ecran === "aujourdhui"}
      <Aujourdhui
        onChange={rafraichirInfos}
        onOuvrirCarte={(id) => aller("suivi", { carte: id })}
        onOuvrirOffre={(id) => aller("recherche", { fiche: id })}
        onAller={(e) => aller(e)}
      />
    {:else if ecran === "recherche"}
      <Recherche onChange={rafraichirInfos} {ficheId} onOuvrirReglages={() => aller("reglages")} />
    {:else if ecran === "suivi"}
      <Suivi onChange={rafraichirInfos} {carteId} />
    {:else if ecran === "documents"}
      <Documents />
    {:else}
      <Reglages {infos} />
    {/if}
    {/key}
  </main>
</div>

<style>
  .appli { height: 100vh; display: flex; }
  nav {
    flex: 0 0 240px; background: var(--surface); border-right: 1px solid var(--bordure);
    padding: 24px 16px 16px; display: flex; flex-direction: column; gap: 4px; overflow-y: auto;
  }
  .logo { display: flex; align-items: center; gap: 10px; padding: 0 8px 24px; font-size: 18px; font-weight: 700; }
  .accent { color: var(--accent); }
  .nav {
    display: flex; justify-content: space-between; align-items: center; height: 40px; padding: 0 12px;
    border: 0; border-radius: var(--rayon); background: none; font-weight: 600; text-align: left; color: var(--texte-2);
  }
  .nav:hover { background: var(--neutre-pale); }
  .nav.actif { background: var(--accent-pale); color: var(--accent-fonce); }
  .compteur { color: var(--texte-doux); font-weight: 500; }
  .pastille {
    min-width: 22px; height: 22px; padding: 0 7px; border-radius: 999px; display: inline-flex; align-items: center;
    justify-content: center; background: var(--alerte-fond); color: var(--alerte-texte); font-size: 12px; font-weight: 700;
  }
  .version { margin: auto 0 0; padding: 16px 12px 0; font-size: 12px; color: var(--texte-doux); }
  main { flex: 1; min-width: 0; padding: 32px clamp(16px, 3vw, 40px); overflow-y: auto; }
</style>

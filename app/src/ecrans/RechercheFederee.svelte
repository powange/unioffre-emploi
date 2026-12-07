<script lang="ts">
  import { api } from "../lib/api";
  import { navigateur } from "../lib/navigateur.svelte";
  import { SOURCES, type Source } from "../lib/types";
  import LogoPlateforme from "./LogoPlateforme.svelte";
  import ResultatsApi from "./ResultatsApi.svelte";
  import type { ResultatService } from "../lib/types";

  let { onOuvrirReglages }: { onOuvrirReglages?: () => void } = $props();

  let resultatsApi = $state<ResultatService[] | null>(null);
  let chercheApi = $state(false);
  async function chercherApi() {
    erreur = null;
    chercheApi = true;
    try {
      resultatsApi = await api.chercherApi(mots, lieu, rayon);
    } catch (e) {
      erreur = String(e);
    } finally {
      chercheApi = false;
    }
  }

  const CLE = "recherche.derniere";
  const derniere = JSON.parse(localStorage.getItem(CLE) ?? "{}") as { mots?: string; lieu?: string; rayon?: number };

  let mots = $state(derniere.mots ?? "");
  let lieu = $state(derniere.lieu ?? "");
  /** Rayon autour du lieu, en km (0 = lieu exact), comme sur France Travail. */
  const RAYONS = [0, 5, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
  let rayon = $state<number>(RAYONS.includes(derniere.rayon ?? -1) ? derniere.rayon! : 10);
  /** Plateformes proposées : toujours affichées, le lien est calculé par l'appli. */
  const PLATEFORMES: Source[] = ["france_travail", "hellowork", "wttj", "linkedin"];

  async function ouvrir(source: Source) {
    erreur = null;
    try {
      const l = (await api.liensPlateformes(mots, lieu, rayon)).find((x) => x.source === source);
      if (l) navigateur.ouvrir(l.url, source);
      else erreur = "plateforme indisponible";
    } catch (e) {
      erreur = String(e);
    }
  }
  let erreur = $state<string | null>(null);

  $effect(() => {
    const m = mots;
    const l = lieu;
    const r = rayon;
    localStorage.setItem(CLE, JSON.stringify({ mots: m, lieu: l, rayon: r }));
  });

</script>

<section class="carte bloc">
  <h2>Rechercher sur les plateformes</h2>
  <div class="ligne">
    <label class="champ mots">Mots-clés ou métier<input bind:value={mots} placeholder="ex. développeur Rust" /></label>
    <label class="champ">Lieu<input bind:value={lieu} placeholder="ex. Marseille, 13001 ou 13" /></label>
    <label class="champ rayon"
      >Rayon<select bind:value={rayon} disabled={!lieu.trim()} title="Distance autour du lieu (France Travail, HelloWork, Indeed)">
        {#each RAYONS as r (r)}<option value={r}>{r === 0 ? "Lieu exact" : `${r} km`}</option>{/each}
      </select></label
    >
  </div>
  <div class="plateformes">
    <button
      class="bouton plateforme"
      disabled={!mots.trim() || chercheApi}
      title="Interroge France Travail, Adzuna et Jooble avec vos clés d'API et affiche les offres ici"
      onclick={chercherApi}
    >{chercheApi ? "Recherche…" : "Chercher dans l'appli"}</button>
    {#each PLATEFORMES as source (source)}
      <button
        class="bouton secondaire plateforme"
        class:active={navigateur.ouvert && navigateur.source === source}
        disabled={!mots.trim()}
        title={mots.trim() ? `Rechercher « ${mots.trim()} » sur ${SOURCES[source]}` : "Saisissez d'abord des mots-clés"}
        onclick={() => ouvrir(source)}
      >
        <LogoPlateforme {source} />{SOURCES[source]}
      </button>
    {/each}
  </div>
  <p class="doux">
    « Chercher dans l'appli » liste ici les offres des API (France Travail, Adzuna, Jooble) pour lesquelles vous avez
    une clé. Ou choisissez une plateforme : ses résultats s'affichent à droite, où vous naviguez comme d'habitude. Chaque offre y
    porte un bouton « ＋ Importer » qui l'ajoute à vos offres en un clic.
  </p>
  {#if navigateur.ouvert && navigateur.source === "wttj"}
    <p class="note">
      Welcome to the Jungle n'accepte plus la recherche par lien : l'appli enregistre vos mots-clés et votre lieu dans
      ses préférences (expérience de 1 à 10 ans, sans rayon). Ajustez-les au besoin dans « Modifier les préférences ».
    </p>
  {/if}
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
  {#if resultatsApi}<ResultatsApi resultats={resultatsApi} {onOuvrirReglages} />{/if}
</section>

<style>
  .bloc { display: flex; flex-direction: column; gap: 12px; }
  .ligne { display: flex; gap: 12px; flex-wrap: wrap; }
  .ligne .champ { flex: 1 1 200px; }
  .ligne .mots { flex: 2 1 280px; }
  .ligne .rayon { flex: 0 1 130px; }
  /* Grille : les boutons gardent la même largeur quand la colonne se rétrécit (panneau ouvert). */
  .plateformes { display: grid; gap: 8px; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); }
  .plateforme { display: inline-flex; align-items: center; gap: 8px; }
  .plateforme.active { border-color: var(--accent); color: var(--accent-fonce); background: var(--accent-pale); }
  .note { margin: 0; font-size: 13px; padding: 8px 12px; border-radius: 8px; background: var(--alerte-fond); color: var(--alerte-texte); }
  .doux { margin: 0; color: var(--texte-doux); font-size: 13px; }
</style>

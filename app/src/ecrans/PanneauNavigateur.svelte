<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api } from "../lib/api";
  import { navigateur, type Importee } from "../lib/navigateur.svelte";
  import { SOURCES, nomsPlateformes, type Cadre } from "../lib/types";
  import LogoPlateforme from "./LogoPlateforme.svelte";

  // La page de la plateforme est une webview native posée par-dessus cet
  // emplacement : on lui transmet sa position à chaque changement de mise en page.
  let zone = $state<HTMLDivElement>();
  let erreur = $state<string | null>(null);
  let image = 0;
  /** Dernier cadre transmis, pour ne renvoyer que les changements. */
  let dernier = "";

  /** Résultat du dernier import, en clair. */
  function libelleImport(i: Importee): string {
    if (i.rattachee) return `Ajoutée à l'offre déjà importée depuis ${nomsPlateformes(i.autres_sources)}`;
    if (i.completee) return "Offre complétée";
    if (i.deja_importee)
      return i.autres_sources.length
        ? `Déjà dans vos offres (aussi sur ${nomsPlateformes(i.autres_sources)})`
        : "Déjà dans vos offres";
    if (i.semblable != null) return "Importée, ressemble à une offre déjà enregistrée";
    return "Importée";
  }

  function cadre(): Cadre | null {
    if (!zone) return null;
    const r = zone.getBoundingClientRect();
    return { x: r.left, y: r.top, largeur: r.width, hauteur: r.height };
  }

  function replacer() {
    cancelAnimationFrame(image);
    image = requestAnimationFrame(() => {
      const c = cadre();
      const cle = JSON.stringify(c);
      if (!c || !navigateur.chargee || navigateur.masques > 0 || cle === dernier) return;
      dernier = cle;
      api.placerNavigateur(c).catch((e) => (erreur = String(e)));
    });
  }

  $effect(() => {
    const d = navigateur.demande;
    if (!zone || !d) return;
    untrack(() => {
      const c = cadre();
      if (!c) return;
      erreur = null;
      dernier = JSON.stringify(c);
      const action = d.n === navigateur.chargee ? api.placerNavigateur(c) : api.ouvrirNavigateur(d.url, c);
      navigateur.chargee = d.n;
      action.catch((e) => (erreur = String(e)));
    });
  });

  // Fenêtre modale ouverte : la vue native passerait par-dessus, on la cache.
  $effect(() => {
    if (navigateur.masques > 0) {
      void api.masquerNavigateur();
    } else if (navigateur.chargee) {
      dernier = "";
      replacer();
    }
  });

  $effect(() => {
    if (!zone) return;
    const obs = new ResizeObserver(replacer);
    obs.observe(zone);
    window.addEventListener("resize", replacer);
    window.addEventListener("scroll", replacer, true);
    // Filet de sécurité : un bandeau qui apparaît décale le panneau sans le redimensionner.
    const minuteur = setInterval(replacer, 500);
    return () => {
      clearInterval(minuteur);
      obs.disconnect();
      window.removeEventListener("resize", replacer);
      window.removeEventListener("scroll", replacer, true);
    };
  });

  onDestroy(() => {
    cancelAnimationFrame(image);
    if (navigateur.ouvert) void api.masquerNavigateur();
  });
</script>

<section class="panneau carte" aria-label="Page de la plateforme">
  <div class="barre">
    <span class="titre">
      {#if navigateur.source}<LogoPlateforme source={navigateur.source} />{SOURCES[navigateur.source]}{/if}
    </span>
    <button class="bouton secondaire petit" title="Page précédente" onclick={() => api.precedentNavigateur()}>← Précédent</button>
    {#if navigateur.page?.est_offre}
      <button class="bouton petit" onclick={() => navigateur.importerAffichee()}>Importer cette offre</button>
    {/if}
    {#if navigateur.derniere}
      <span class="importee" role="status" title={libelleImport(navigateur.derniere) + " : " + navigateur.derniere.intitule}>
        {libelleImport(navigateur.derniere)} : {navigateur.derniere.intitule}
      </span>
      <button
        class="bouton secondaire petit"
        title="Vérifier ou corriger l'offre enregistrée"
        onclick={() => navigateur.derniere && navigateur.modifier(navigateur.derniere.offre_id)}>Modifier</button>
    {/if}
    <span class="espace"></span>
    <button
      class="bouton secondaire petit"
      title="Ouvrir cette page dans mon navigateur"
      disabled={!navigateur.page}
      onclick={() => navigateur.page && openUrl(navigateur.page.url)}>Ouvrir dans le navigateur ↗</button
    >
    <button class="bouton secondaire petit" title="Fermer le panneau" onclick={() => navigateur.fermer()}>Fermer ✕</button>
  </div>
  {#if erreur}<p role="alert" class="erreur">Erreur : {erreur}</p>{/if}
  <div class="zone" bind:this={zone}><p class="attente">Chargement de la plateforme…</p></div>
</section>

<style>
  .panneau { display: flex; flex-direction: column; gap: 8px; padding: 8px; min-height: 0; height: 100%; }
  .barre { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .titre { display: inline-flex; align-items: center; gap: 8px; font-weight: 700; padding: 0 4px; }
  .espace { flex: 1; }
  .importee {
    max-width: 420px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: 13px; color: var(--succes-texte); background: var(--succes-fond); padding: 4px 10px; border-radius: 999px;
  }
  .petit { height: 32px; padding: 0 12px; font-size: 13px; }
  .zone {
    flex: 1; min-height: 0; border-radius: var(--rayon); background: var(--neutre-pale);
    display: flex; align-items: center; justify-content: center; overflow: hidden;
  }
  .attente { color: var(--texte-doux); }
  .erreur { margin: 0; color: var(--danger-texte); }
</style>

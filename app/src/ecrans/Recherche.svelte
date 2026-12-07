<script lang="ts">
  import { onMount } from "svelte";
  import { api, dansTauri } from "../lib/api";
  import { CONTRATS, STATUTS, TELETRAVAIL, type Offre, type StatutOffre } from "../lib/types";
  import FormulaireOffre from "./FormulaireOffre.svelte";

  let { onChange }: { onChange: () => void } = $props();

  let requete = $state("");
  let offres = $state<Offre[]>([]);
  let erreur = $state<string | null>(null);
  let ajout = $state(false);

  async function charger() {
    if (!dansTauri) return;
    try {
      offres = await api.rechercher(requete);
      erreur = null;
    } catch (e) {
      erreur = String(e);
    }
  }

  async function changerStatut(o: Offre, statut: StatutOffre) {
    await api.changerStatut(o.id, statut);
    await charger();
  }

  function salaire(o: Offre): string | null {
    const s = o.salaire;
    if (!s || (s.min == null && s.max == null)) return null;
    const k = (n: number) => `${Math.round(n / 1000)} k€`;
    if (s.min != null && s.max != null) return `${k(s.min)} – ${k(s.max)}`;
    return k((s.min ?? s.max)!);
  }

  onMount(charger);
</script>

<div class="ecran">
  <div class="entete">
    <h1>Recherche d'offres</h1>
    <button class="bouton" onclick={() => (ajout = !ajout)}>{ajout ? "Fermer" : "Ajouter une offre"}</button>
  </div>

  {#if ajout}
    <FormulaireOffre
      onCree={async () => {
        ajout = false;
        await charger();
        onChange();
      }}
    />
  {/if}

  <label class="champ">
    Mots-clés ou métier
    <input type="search" bind:value={requete} oninput={charger} placeholder="ex. développeur Rust" />
  </label>

  {#if !dansTauri}
    <p class="vide">Aperçu navigateur : lancez l'appli avec <code>npm run tauri dev</code> pour accéder à la base.</p>
  {:else if erreur}
    <p class="vide" role="alert">Erreur : {erreur}</p>
  {:else if offres.length === 0}
    <p class="vide">
      {requete ? "Aucune offre ne correspond." : "Aucune offre pour l'instant. Ajoutez-en une à la main ; l'import par URL et les alertes e-mail arrivent dans les prochaines versions."}
    </p>
  {:else}
    <ul class="liste">
      {#each offres as o (o.id)}
        <li class="carte offre">
          <div class="ligne">
            <h2>{o.intitule}</h2>
            <span class="pastille" style:background={STATUTS[o.statut].fond} style:color={STATUTS[o.statut].texte}>
              {STATUTS[o.statut].libelle}
            </span>
          </div>
          <div class="details">
            {#if o.lieu}<span>{o.lieu}</span>{/if}
            {#if o.contrat}<span>{CONTRATS[o.contrat]}</span>{/if}
            {#if o.teletravail}<span>{TELETRAVAIL[o.teletravail]}</span>{/if}
            {#if salaire(o)}<span>{salaire(o)}</span>{/if}
          </div>
          {#if o.description}<p class="description">{o.description}</p>{/if}
          <div class="actions">
            <label class="champ statut">
              Statut
              <select value={o.statut} onchange={(e) => changerStatut(o, e.currentTarget.value as StatutOffre)}>
                {#each Object.entries(STATUTS) as [code, s] (code)}
                  <option value={code}>{s.libelle}</option>
                {/each}
              </select>
            </label>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .ecran { display: flex; flex-direction: column; gap: 20px; max-width: 1080px; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .vide { color: var(--texte-doux); }
  .liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 12px; }
  .offre { display: flex; flex-direction: column; gap: 8px; }
  .ligne { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .details { display: flex; flex-wrap: wrap; gap: 6px 16px; color: var(--texte-2); }
  .description {
    margin: 0; color: var(--texte-doux); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2;
    -webkit-box-orient: vertical; overflow: hidden; white-space: pre-line;
  }
  .actions { display: flex; justify-content: flex-end; }
  .statut { flex-direction: row; align-items: center; }
  .statut select { height: 36px; }
</style>

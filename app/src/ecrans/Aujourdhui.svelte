<script lang="ts">
  import { onMount } from "svelte";
  import { api, dansTauri } from "../lib/api";
  import type { AFaire, Rappel } from "../lib/types";
  import BilanCandidatures from "./BilanCandidatures.svelte";

  let {
    onChange,
    onOuvrirCarte,
    onOuvrirOffre,
    onAller,
  }: {
    onChange?: () => void;
    /** Ouvre la candidature dans le suivi. */
    onOuvrirCarte: (candidatureId: number) => void;
    /** Ouvre la fiche de l'offre. */
    onOuvrirOffre: (offreId: number) => void;
    onAller: (ecran: "recherche" | "suivi") => void;
  } = $props();

  let af = $state<AFaire | null>(null);
  let erreur = $state<string | null>(null);

  async function charger() {
    if (!dansTauri) return;
    try {
      af = await api.aFaire();
      erreur = null;
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);

  const aujourdhui = new Date().toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });

  function jour(d: string): string {
    return new Date(`${d}T12:00:00`).toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });
  }

  function quandEntretien(r: Rappel): string {
    if (!r.entretien_le) return "Date à noter dans le suivi";
    const heure = r.entretien_le.slice(11, 16).replace(":", " h ");
    const j = r.jours === 0 ? "Aujourd'hui" : r.jours === 1 ? "Demain" : jour(r.entretien_le.slice(0, 10));
    return `${j} à ${heure}`;
  }

  function quandLimite(r: Rappel): string {
    if (r.jours === 0) return "Dernier jour pour postuler";
    if (r.jours === 1) return "Date limite demain";
    return `Date limite dans ${r.jours} jours (${jour(r.date!)})`;
  }

  const sousTitre = (r: Rappel) => [r.employeur, r.lieu].filter(Boolean).join(" · ");

  function ouvrir(r: Rappel) {
    if (r.candidature_id !== null) onOuvrirCarte(r.candidature_id);
    else onOuvrirOffre(r.offre_id);
  }

  async function relance(r: Rappel) {
    if (r.candidature_id === null) return;
    try {
      await api.noterRelance(r.candidature_id);
      await charger();
      onChange?.();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function suivre(r: Rappel) {
    try {
      const id = await api.suivreOffre(r.offre_id);
      onChange?.();
      onOuvrirCarte(id);
    } catch (e) {
      erreur = String(e);
    }
  }

  const rien = $derived(af !== null && af.relances.length + af.entretiens.length + af.limites.length === 0);
</script>

<div class="ecran">
  <div class="entete">
    <h1>Aujourd'hui</h1>
    <p class="date">{aujourdhui}</p>
  </div>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
  {#if !dansTauri}<p class="aide">Cet écran s'affiche dans l'application.</p>{/if}

  {#if af}
    <div class="resume">
      <button class="tuile" onclick={() => onAller("recherche")}>
        <strong>{af.nouvelles}</strong>
        <span>{af.nouvelles > 1 ? "offres nouvelles à trier" : "offre nouvelle à trier"}</span>
      </button>
      <button class="tuile" onclick={() => onAller("suivi")}>
        <strong>{af.a_postuler}</strong>
        <span>{af.a_postuler > 1 ? "candidatures à envoyer" : "candidature à envoyer"}</span>
      </button>
    </div>

    {#if rien}
      <div class="vide">
        <p><strong>Rien d'urgent aujourd'hui.</strong></p>
        <p class="aide">Les relances apparaissent ici 7 jours après une candidature sans réponse, ainsi que les entretiens des deux prochaines semaines et les dates limites des 3 prochains jours.</p>
      </div>
    {/if}

    {#if af.entretiens.length}
      <section>
        <h2>Entretiens <span>{af.entretiens.length}</span></h2>
        <ul>
          {#each af.entretiens as r (r.candidature_id)}
            <li class:proche={r.entretien_le && r.jours <= 1}>
              <button class="ligne" onclick={() => ouvrir(r)}>
                <span class="quand">{quandEntretien(r)}</span>
                <span class="titre">{r.intitule}</span>
                <span class="sous">{sousTitre(r)}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if af.relances.length}
      <section>
        <h2>À relancer <span>{af.relances.length}</span></h2>
        <p class="aide">Pas de réponse depuis une semaine ou plus : un court message au recruteur montre votre intérêt.</p>
        <ul>
          {#each af.relances as r (r.candidature_id)}
            <li>
              <button class="ligne" onclick={() => ouvrir(r)}>
                <span class="quand">Sans nouvelles depuis {r.jours} jours</span>
                <span class="titre">{r.intitule}</span>
                <span class="sous">{sousTitre(r)}</span>
              </button>
              <button class="bouton secondaire" onclick={() => relance(r)} title="Passe la carte en « Relancée » et repousse le rappel d'une semaine">J'ai relancé</button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if af.limites.length}
      <section>
        <h2>Dates limites proches <span>{af.limites.length}</span></h2>
        <ul>
          {#each af.limites as r (r.offre_id)}
            <li class:proche={r.jours <= 1}>
              <button class="ligne" onclick={() => ouvrir(r)}>
                <span class="quand">{quandLimite(r)}</span>
                <span class="titre">{r.intitule}</span>
                <span class="sous">{sousTitre(r)}</span>
              </button>
              {#if r.candidature_id === null}
                <button class="bouton secondaire" onclick={() => suivre(r)}>Suivre</button>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <BilanCandidatures />
  {/if}
</div>

<style>
  .ecran { display: flex; flex-direction: column; gap: 20px; max-width: 900px; }
  .entete { display: flex; align-items: baseline; gap: 16px; flex-wrap: wrap; }
  h1 { margin: 0; }
  .date { margin: 0; color: var(--texte-doux); }
  .date::first-letter { text-transform: uppercase; }
  .aide { margin: 0; color: var(--texte-doux); font-size: 13px; }
  .resume { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 12px; }
  .tuile {
    display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 16px;
    background: var(--surface); border: 1px solid var(--bordure); border-radius: 12px; color: inherit; text-align: left;
  }
  .tuile:hover { border-color: var(--accent); }
  .tuile strong { font-size: 26px; color: var(--accent-fonce); }
  .tuile span { color: var(--texte-2); font-size: 13px; }
  .vide { background: var(--surface); border: 1px solid var(--bordure); border-radius: 12px; padding: 20px; }
  .vide p { margin: 0 0 6px; }
  section { display: flex; flex-direction: column; gap: 10px; }
  h2 { margin: 0; font-size: 16px; display: flex; gap: 8px; align-items: center; }
  h2 span {
    font-size: 12px; background: var(--accent-pale); color: var(--accent-fonce); border-radius: 999px; padding: 1px 8px;
  }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  li {
    display: flex; align-items: center; gap: 12px; padding: 4px 12px 4px 4px;
    background: var(--surface); border: 1px solid var(--bordure); border-left: 4px solid var(--bordure); border-radius: 10px;
  }
  li.proche { border-left-color: var(--alerte-texte); }
  .ligne {
    flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; gap: 2px;
    padding: 10px; border: 0; background: none; color: inherit; text-align: left;
  }
  .ligne:hover .titre { color: var(--accent); }
  .quand { font-size: 12px; font-weight: 600; color: var(--texte-2); }
  .titre { font-weight: 600; }
  .sous { font-size: 13px; color: var(--texte-doux); }
</style>

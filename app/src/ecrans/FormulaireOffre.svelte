<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import {
    CONTRATS, SOURCES, TELETRAVAIL, annonceVide, detailsVides,
    type AnnonceBrute, type Contrat, type DetailsOffre, type ResultatImport, type Teletravail,
  } from "../lib/types";

  let {
    initial = annonceVide(),
    titre = "Nouvelle offre",
    offreId = null,
    onEnregistree,
    onSupprimer,
  }: {
    initial?: AnnonceBrute;
    titre?: string;
    /** Offre existante à modifier (sinon une nouvelle offre est enregistrée). */
    offreId?: number | null;
    onEnregistree: (offreId: number, dejaImportee: boolean, resultat?: ResultatImport) => void;
    /** Proposé seulement pour une offre existante. */
    onSupprimer?: () => void;
  } = $props();

  // Copie modifiable de l'annonce reçue (le formulaire est recréé à chaque nouvel import).
  const depart = untrack(() => $state.snapshot(initial));
  let intitule = $state(depart.intitule);
  let employeur = $state(depart.employeur_nom ?? "");
  let lieu = $state(depart.lieu ?? "");
  let contrat = $state<Contrat | "">(depart.contrat ?? "");
  let teletravail = $state<Teletravail | "">(depart.teletravail ?? "");
  let salaireMin = $state<number | null>(depart.salaire?.min ?? null);
  let salaireMax = $state<number | null>(depart.salaire?.max ?? null);
  let description = $state(depart.description ?? "");
  let publieeLe = $state(depart.publiee_le ?? "");
  // Champs complémentaires, tous en texte (les dates au format AAAA-MM-JJ).
  const d0: DetailsOffre = { ...detailsVides(), ...(depart.details ?? {}) };
  d0.url_candidature ??= depart.url_candidature;
  d0.employeur_site ??= depart.employeur_site;
  d0.numero ??= depart.reference;
  let details = $state<Record<keyof DetailsOffre, string>>(
    Object.fromEntries(Object.entries(d0).map(([k, v]) => [k, v ?? ""])) as Record<keyof DetailsOffre, string>,
  );
  const nbDetails = Object.values(d0).filter((v) => v).length;
  let plus = $state(nbDetails > 0);

  type Champ = { cle: keyof DetailsOffre; libelle: string; type?: string; large?: boolean; multi?: boolean; aide?: string };
  const POSTE: Champ[] = [
    { cle: "numero", libelle: "Numéro de l'offre" },
    { cle: "metier", libelle: "Métier" },
    { cle: "code_rome", libelle: "Code ROME", aide: "ex. M1805" },
    { cle: "experience", libelle: "Expérience demandée", aide: "ex. 2 ans" },
    { cle: "qualification", libelle: "Qualification / diplôme", aide: "ex. Cadre, Bac+5" },
    { cle: "duree_travail", libelle: "Durée du travail", aide: "ex. 35H/semaine" },
    { cle: "duree_contrat", libelle: "Durée du contrat", aide: "ex. 8 mois (CDD)" },
    { cle: "horaires", libelle: "Horaires", aide: "ex. Travail en journée" },
    { cle: "salaire_texte", libelle: "Salaire affiché", aide: "ex. À négocier" },
    { cle: "mise_a_jour_le", libelle: "Mise à jour le", type: "date" },
    { cle: "limite_le", libelle: "Candidater avant le", type: "date" },
    { cle: "url_candidature", libelle: "Lien pour postuler", type: "url", large: true },
    { cle: "competences", libelle: "Compétences", large: true, multi: true },
    { cle: "avantages", libelle: "Avantages", large: true, multi: true, aide: "ex. tickets restaurant, mutuelle" },
  ];
  const EMPLOYEUR: Champ[] = [
    { cle: "employeur_site", libelle: "Site web", type: "url" },
    { cle: "employeur_secteur", libelle: "Secteur d'activité" },
    { cle: "employeur_effectif", libelle: "Taille", aide: "ex. 50 à 99 salariés" },
    { cle: "employeur_description", libelle: "Présentation de l'employeur", large: true, multi: true },
  ];
  let envoi = $state(false);
  let erreur = $state<string | null>(null);

  const texte = (s: string) => (s.trim() ? s.trim() : null);
  const nombre = (n: number | null) => (typeof n === "number" && Number.isFinite(n) ? Math.round(n) : null);

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    envoi = true;
    erreur = null;
    try {
      const min = nombre(salaireMin);
      const max = nombre(salaireMax);
      const annonce: AnnonceBrute = {
        ...depart,
        source: depart.source ?? "manuelle",
        intitule: intitule.trim(),
        employeur_nom: texte(employeur),
        lieu: texte(lieu),
        contrat: contrat || null,
        teletravail: teletravail || null,
        salaire: min == null && max == null ? null : { min, max },
        description: texte(description),
        publiee_le: texte(publieeLe),
        url_candidature: texte(details.url_candidature),
        employeur_site: texte(details.employeur_site),
        reference: texte(details.numero),
        details: Object.fromEntries(Object.entries(details).map(([k, v]) => [k, texte(v)])) as unknown as DetailsOffre,
      };
      if (offreId != null) {
        await api.modifierOffre(offreId, annonce);
        onEnregistree(offreId, false);
      } else {
        const r = await api.importer(annonce);
        onEnregistree(r.offre_id, r.deja_importee, r);
      }
    } catch (err) {
      erreur = String(err);
    } finally {
      envoi = false;
    }
  }
</script>

<form class="carte formulaire" onsubmit={enregistrer}>
  <div class="entete">
    <h2>{titre}</h2>
    {#if depart.source && depart.source !== "manuelle"}
      <span class="pastille">{SOURCES[depart.source]}</span>
    {/if}
  </div>
  <div class="grille">
    <label class="champ large">Intitulé du poste *<input required bind:value={intitule} /></label>
    <label class="champ">Employeur<input bind:value={employeur} /></label>
    <label class="champ">Lieu<input bind:value={lieu} placeholder="ex. Lyon (69)" /></label>
    <label class="champ">
      Contrat
      <select bind:value={contrat}>
        <option value="">—</option>
        {#each Object.entries(CONTRATS) as [code, libelle] (code)}<option value={code}>{libelle}</option>{/each}
      </select>
    </label>
    <label class="champ">
      Télétravail
      <select bind:value={teletravail}>
        <option value="">—</option>
        {#each Object.entries(TELETRAVAIL) as [code, libelle] (code)}<option value={code}>{libelle}</option>{/each}
      </select>
    </label>
    <label class="champ">Salaire min (€/an brut)<input type="number" min="0" step="1" bind:value={salaireMin} /></label>
    <label class="champ">Salaire max (€/an brut)<input type="number" min="0" step="1" bind:value={salaireMax} /></label>
    <label class="champ">Publiée le<input type="date" bind:value={publieeLe} /></label>
    <label class="champ large">Description<textarea bind:value={description}></textarea></label>
  </div>
  <details class="plus" bind:open={plus}>
    <summary>Détails du poste et de l'employeur{nbDetails ? ` (${nbDetails} renseignés)` : ""}</summary>
    {#snippet champs(liste: Champ[])}
      {#each liste as c (c.cle)}
        <label class="champ" class:large={c.large}>
          {c.libelle}
          {#if c.multi}
            <textarea class="court" bind:value={details[c.cle]}></textarea>
          {:else}
            <input type={c.type ?? "text"} placeholder={c.aide ?? ""} bind:value={details[c.cle]} />
          {/if}
        </label>
      {/each}
    {/snippet}
    <h3>Poste</h3>
    <div class="grille">{@render champs(POSTE)}</div>
    <h3>Employeur</h3>
    <div class="grille">{@render champs(EMPLOYEUR)}</div>
  </details>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
  <div class="pied">
    <button class="bouton" disabled={envoi || !intitule.trim()}>Enregistrer</button>
    {#if onSupprimer}
      <button type="button" class="bouton secondaire danger" disabled={envoi} onclick={onSupprimer}>Supprimer l'offre</button>
    {/if}
  </div>
</form>

<style>
  .formulaire { display: flex; flex-direction: column; gap: 16px; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; }
  .large { grid-column: 1 / -1; }
  .plus { display: flex; flex-direction: column; gap: 12px; }
  .plus summary { cursor: pointer; font-weight: 600; color: var(--accent-fonce); }
  .plus h3 { margin: 16px 0 8px; font-size: 14px; color: var(--texte-2); }
  .court { min-height: 80px; }
  .pied { display: flex; justify-content: space-between; gap: 12px; }
  .danger { color: var(--danger-texte); }
  .danger:hover { background: var(--danger-fond); }
</style>

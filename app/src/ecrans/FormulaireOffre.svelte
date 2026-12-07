<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import { CONTRATS, SOURCES, TELETRAVAIL, annonceVide, type AnnonceBrute, type Contrat, type Teletravail } from "../lib/types";

  let {
    initial = annonceVide(),
    titre = "Nouvelle offre",
    onEnregistree,
  }: { initial?: AnnonceBrute; titre?: string; onEnregistree: (offreId: number, dejaImportee: boolean) => void } = $props();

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
  let envoi = $state(false);
  let erreur = $state<string | null>(null);

  const texte = (s: string) => (s.trim() ? s.trim() : null);
  const nombre = (n: number | null) => (typeof n === "number" && Number.isFinite(n) ? n : null);

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    envoi = true;
    erreur = null;
    try {
      const min = nombre(salaireMin);
      const max = nombre(salaireMax);
      const r = await api.importer({
        ...depart,
        source: depart.source ?? "manuelle",
        intitule: intitule.trim(),
        employeur_nom: texte(employeur),
        lieu: texte(lieu),
        contrat: contrat || null,
        teletravail: teletravail || null,
        salaire: min == null && max == null ? null : { min, max },
        description: texte(description),
      });
      onEnregistree(r.offre_id, r.deja_importee);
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
    <label class="champ">Salaire min (€/an brut)<input type="number" min="0" step="1000" bind:value={salaireMin} /></label>
    <label class="champ">Salaire max (€/an brut)<input type="number" min="0" step="1000" bind:value={salaireMax} /></label>
    <label class="champ large">Description<textarea bind:value={description}></textarea></label>
  </div>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
  <div><button class="bouton" disabled={envoi || !intitule.trim()}>Enregistrer</button></div>
</form>

<style>
  .formulaire { display: flex; flex-direction: column; gap: 16px; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; }
  .large { grid-column: 1 / -1; }
</style>

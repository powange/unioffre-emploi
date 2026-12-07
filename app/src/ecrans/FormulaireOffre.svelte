<script lang="ts">
  import { api } from "../lib/api";
  import { CONTRATS, TELETRAVAIL, type Contrat, type Teletravail } from "../lib/types";

  let { onCree }: { onCree: () => void } = $props();

  let intitule = $state("");
  let employeur = $state("");
  let lieu = $state("");
  let contrat = $state<Contrat | "">("");
  let teletravail = $state<Teletravail | "">("");
  let salaireMin = $state<number | null>(null);
  let salaireMax = $state<number | null>(null);
  let description = $state("");
  let envoi = $state(false);
  let erreur = $state<string | null>(null);

  const texte = (s: string) => (s.trim() ? s.trim() : null);

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    envoi = true;
    try {
      await api.creer({
        intitule: intitule.trim(),
        employeur_nom: texte(employeur),
        lieu: texte(lieu),
        contrat: contrat || null,
        teletravail: teletravail || null,
        salaire_min: salaireMin,
        salaire_max: salaireMax,
        description: texte(description),
      });
      onCree();
    } catch (err) {
      erreur = String(err);
    } finally {
      envoi = false;
    }
  }
</script>

<form class="carte formulaire" onsubmit={enregistrer}>
  <h2>Nouvelle offre</h2>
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
  .grille { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; }
  .large { grid-column: 1 / -1; }
</style>

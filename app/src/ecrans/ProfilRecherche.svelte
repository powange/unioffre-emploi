<script lang="ts">
  import { motsCles, profil } from "../lib/profil.svelte";
  import { CONTRATS, TELETRAVAIL, type Contrat } from "../lib/types";

  let enregistre = $state(false);

  function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    profil.enregistrer();
    enregistre = true;
    setTimeout(() => (enregistre = false), 2500);
  }

  const nb = $derived(motsCles(profil.valeur).length);
</script>

<section class="carte bloc">
  <h2>Mon profil de recherche</h2>
  <p class="aide">
    Chaque offre reçoit un score de correspondance (affiché sur les cartes et dans la fiche, et proposé comme tri) :
    compétences trouvées dans l'annonce, contrat, télétravail et salaire.
  </p>
  <form onsubmit={enregistrer}>
    <label class="champ">Compétences et mots-clés ({nb})
      <textarea bind:value={profil.valeur.competences} rows="3" placeholder="ex. Rust, SQL, Docker, gestion de projet, anglais"></textarea>
    </label>
    <div class="ligne">
      <fieldset class="champ">
        <legend>Contrats recherchés</legend>
        <div class="coches">
          {#each Object.entries(CONTRATS) as [c, libelle] (c)}
            <label class="coche"><input type="checkbox" value={c as Contrat} bind:group={profil.valeur.contrats} />{libelle}</label>
          {/each}
        </div>
      </fieldset>
      <label class="champ">Télétravail souhaité
        <select bind:value={profil.valeur.teletravail}>
          <option value="indifferent">Indifférent</option>
          {#each Object.entries(TELETRAVAIL) as [t, libelle] (t)}<option value={t}>{libelle}</option>{/each}
        </select>
      </label>
      <label class="champ">Salaire minimum (brut annuel)
        <input type="number" min="0" step="any" bind:value={profil.valeur.salaireMin} placeholder="ex. 38000" />
      </label>
    </div>
    <div class="pied">
      <button class="bouton">Enregistrer le profil</button>
      {#if enregistre}<span class="ok" role="status">Profil enregistré.</span>{/if}
    </div>
  </form>
</section>

<style>
  .bloc { display: flex; flex-direction: column; gap: 10px; }
  h2 { margin: 0; font-size: 16px; }
  .aide { margin: 0; color: var(--texte-doux); font-size: 13px; }
  form { display: flex; flex-direction: column; gap: 12px; }
  .ligne { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: 12px; align-items: start; }
  fieldset { border: 0; padding: 0; margin: 0; }
  .coches { display: flex; flex-wrap: wrap; gap: 6px 14px; }
  .coche { display: flex; align-items: center; gap: 6px; font-weight: 500; font-size: 14px; color: var(--texte); }
  .pied { display: flex; align-items: center; gap: 12px; }
  .ok { color: var(--succes-texte); font-size: 13px; }
  @media (max-width: 800px) { .ligne { grid-template-columns: 1fr; } }
</style>

<script lang="ts">
  import { api } from "../lib/api";
  import { SOURCES, type AnnonceBrute } from "../lib/types";
  import FormulaireOffre from "./FormulaireOffre.svelte";

  let { onImportee }: { onImportee: () => void } = $props();

  type Etape =
    | { nom: "saisie" }
    | { nom: "lecture" }
    | { nom: "apercu"; annonce: AnnonceBrute; cle: number }
    | { nom: "coller"; raison: string; annonce: AnnonceBrute }
    | { nom: "deja"; message: string }
    | { nom: "fait"; message: string }
    | { nom: "erreur"; message: string };

  let lien = $state("");
  let texteColle = $state("");
  let etape = $state<Etape>({ nom: "saisie" });
  let cle = 0;

  async function analyser(e: SubmitEvent) {
    e.preventDefault();
    if (!lien.trim()) return;
    etape = { nom: "lecture" };
    try {
      const r = await api.analyserUrl(lien);
      if (r.etat === "lue" && r.deja_importee != null) {
        etape = { nom: "deja", message: "Cette offre est déjà dans vos offres." };
      } else if (r.etat === "lue") {
        etape = { nom: "apercu", annonce: r.annonce, cle: ++cle };
      } else {
        texteColle = "";
        etape = { nom: "coller", raison: r.raison, annonce: r.annonce };
      }
    } catch (err) {
      etape = { nom: "erreur", message: String(err) };
    }
  }

  async function analyserTexte() {
    if (etape.nom !== "coller" || !texteColle.trim()) return;
    const annonce = await api.analyserTexte(texteColle, etape.annonce.url ?? lien);
    etape = { nom: "apercu", annonce, cle: ++cle };
  }

  function enregistree(_id: number, deja: boolean) {
    etape = { nom: deja ? "deja" : "fait", message: deja ? "Cette offre est déjà dans vos offres." : "Offre ajoutée." };
    lien = "";
    onImportee();
  }

  const nomSource = (a: AnnonceBrute) => (a.source ? SOURCES[a.source] : "ce site");
</script>

<section class="carte import">
  <form class="ligne" onsubmit={analyser}>
    <label class="champ lien">
      Importer une offre depuis son lien
      <input
        type="url"
        bind:value={lien}
        placeholder="https://www.hellowork.com/fr-fr/emplois/… , welcometothejungle.com, linkedin.com/jobs/view/…"
      />
    </label>
    <button class="bouton" disabled={etape.nom === "lecture" || !lien.trim()}>
      {etape.nom === "lecture" ? "Lecture…" : "Importer"}
    </button>
  </form>

  {#if etape.nom === "apercu"}
    <p class="aide">Vérifiez et complétez si besoin, puis enregistrez.</p>
    {#key etape.cle}
      <FormulaireOffre initial={etape.annonce} titre="Offre importée" onEnregistree={enregistree} />
    {/key}
  {:else if etape.nom === "coller"}
    <div class="coller">
      <p>
        <strong>Impossible de lire cette page automatiquement</strong> ({etape.raison}).
        Ouvrez l'offre dans votre navigateur, sélectionnez tout (Ctrl+A), copiez (Ctrl+C) et collez ci-dessous :
        l'offre restera liée à {nomSource(etape.annonce)}.
      </p>
      <label class="champ">Texte de l'offre<textarea bind:value={texteColle} rows="8"></textarea></label>
      <div><button class="bouton" disabled={!texteColle.trim()} onclick={analyserTexte}>Analyser le texte</button></div>
    </div>
  {:else if etape.nom === "deja" || etape.nom === "fait"}
    <p class="aide" role="status">{etape.message}</p>
  {:else if etape.nom === "erreur"}
    <p role="alert">Erreur : {etape.message}</p>
  {/if}
</section>

<style>
  .import { display: flex; flex-direction: column; gap: 12px; }
  .ligne { display: flex; gap: 12px; align-items: flex-end; flex-wrap: wrap; }
  .lien { flex: 1 1 360px; }
  .ligne .bouton { height: 44px; }
  .aide { margin: 0; color: var(--texte-doux); }
  .coller { display: flex; flex-direction: column; gap: 12px; }
  .coller p { margin: 0; }
</style>

<script lang="ts">
  import { untrack } from "svelte";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import { api } from "../lib/api";
  import { navigateur } from "../lib/navigateur.svelte";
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
  /** Offre affichée dans le panneau de recherche, prête à être importée. */
  const offreAffichee = $derived(navigateur.page?.est_offre ? navigateur.page.url : null);

  // Offre du panneau illisible : à compléter dans le formulaire.
  $effect(() => {
    const v = navigateur.aVerifier;
    if (!v) return;
    untrack(() => {
      lien = v.annonce.url ?? "";
      etape = { nom: "coller", raison: "la page affichée ne contient pas assez d'informations", annonce: v.annonce };
    });
  });

  /** Importe directement le lien présent dans le presse-papier. */
  async function importerPressePapier() {
    let texte = "";
    try {
      texte = (await readText())?.trim() ?? "";
    } catch {
      texte = "";
    }
    const trouve = texte.match(/https?:\/\/\S+/)?.[0];
    if (!trouve) {
      etape = { nom: "erreur", message: "le presse-papier ne contient pas de lien. Copiez l'adresse de l'offre (Ctrl+C dans la barre d'adresse), puis réessayez." };
      return;
    }
    lien = trouve;
    await lancer();
  }

  /** Importe l'offre affichée dans le panneau, depuis ce qui est à l'écran. */
  function importerAffichee() {
    if (offreAffichee) navigateur.importerAffichee();
  }

  async function analyser(e: SubmitEvent) {
    e.preventDefault();
    await lancer();
  }

  async function lancer() {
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
  {#if offreAffichee}
    <div class="affichee" role="status">
      <span><strong>Offre ouverte dans le panneau de recherche</strong><br /><span class="url">{offreAffichee}</span></span>
      <button class="bouton" disabled={etape.nom === "lecture"} onclick={importerAffichee}>Importer cette offre</button>
    </div>
  {/if}
  <form class="ligne" onsubmit={analyser}>
    <label class="champ lien">
      Importer une offre depuis son lien
      <input
        type="url"
        bind:value={lien}
        placeholder="https://www.hellowork.com/fr-fr/emplois/… , welcometothejungle.com, linkedin.com/jobs/view/…"
      />
    </label>
    <button class="bouton secondaire" disabled={etape.nom === "lecture" || !lien.trim()}>Importer</button>
    <button type="button" class="bouton" disabled={etape.nom === "lecture"} onclick={importerPressePapier} title="Importe l'offre dont le lien est dans le presse-papier">
      {etape.nom === "lecture" ? "Lecture…" : "Importer le lien copié"}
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
  .affichee {
    display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap;
    background: var(--accent-pale); color: var(--accent-fonce); border-radius: var(--rayon); padding: 12px 16px;
  }
  .url { font-size: 12px; word-break: break-all; }
  .import { display: flex; flex-direction: column; gap: 12px; }
  .ligne { display: flex; gap: 12px; align-items: flex-end; flex-wrap: wrap; }
  .lien { flex: 1 1 360px; }
  .ligne .bouton { height: 44px; }
  .aide { margin: 0; color: var(--texte-doux); }
  .coller { display: flex; flex-direction: column; gap: 12px; }
  .coller p { margin: 0; }
</style>

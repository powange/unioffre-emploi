<script lang="ts">
  import { untrack } from "svelte";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import { api } from "../lib/api";
  import { SOURCES, nomsPlateformes, type AnnonceBrute, type ResultatImport } from "../lib/types";
  import FormulaireOffre from "./FormulaireOffre.svelte";

  let { onImportee, aCompleter = null }: { onImportee: () => void; aCompleter?: AnnonceBrute | null } = $props();

  type Etape =
    | { nom: "saisie" }
    | { nom: "lecture" }
    | { nom: "apercu"; annonce: AnnonceBrute; cle: number }
    | { nom: "coller"; raison: string; annonce: AnnonceBrute }
    | { nom: "deja"; message: string }
    | { nom: "fait"; message: string }
    | { nom: "erreur"; message: string };

  // Valeur de départ seulement (la fenêtre est recréée à chaque ouverture).
  const depart = untrack(() => aCompleter);
  let lien = $state(depart?.url ?? "");
  let texteColle = $state("");
  let cle = 0;
  // Offre du panneau illisible : on ouvre directement l'étape « coller le texte ».
  // Annonce lue mais douteuse (intitulé présent) : formulaire prérempli à vérifier ;
  // sinon, étape « coller le texte ».
  let etape = $state<Etape>(
    depart?.intitule.trim()
      ? { nom: "apercu", annonce: depart, cle: 0 }
      : depart
        ? { nom: "coller", raison: "la page affichée ne contient pas assez d'informations", annonce: depart }
        : { nom: "saisie" },
  );
  const douteuse = !!depart?.intitule.trim();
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

  function enregistree(_id: number, deja: boolean, r?: ResultatImport) {
    const ailleurs = r?.autres_sources.length ? nomsPlateformes(r.autres_sources) : null;
    let message = deja ? "Cette offre est déjà dans vos offres." : "Offre ajoutée.";
    if (r?.rattachee && ailleurs)
      message = `Cette offre avait déjà été importée depuis ${ailleurs} : l'annonce lui a été ajoutée, avec son lien.`;
    else if (deja && ailleurs) message = `Cette offre est déjà dans vos offres (aussi importée depuis ${ailleurs}).`;
    else if (r?.semblable != null)
      message = "Offre ajoutée. Elle ressemble à une offre déjà enregistrée : vous pourrez les fusionner dans « Mes offres ».";
    etape = { nom: deja ? "deja" : "fait", message };
    lien = "";
    onImportee();
  }

  const nomSource = (a: AnnonceBrute) => (a.source ? SOURCES[a.source] : "ce site");
</script>

<section class="import">
  <form class="ligne" onsubmit={analyser}>
    <label class="champ lien">
      Lien de l'offre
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
    {#if douteuse && etape.cle === 0}
      <p class="alerte" role="alert">
        Cette offre semble mal lue (la page a peut-être changé) : vérifiez l'intitulé, l'employeur et la description avant
        d'enregistrer, ou fermez cette fenêtre pour l'abandonner.
      </p>
    {:else}
      <p class="aide">Vérifiez et complétez si besoin, puis enregistrez.</p>
    {/if}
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
  .alerte { margin: 0; padding: 10px 14px; border-radius: var(--rayon); background: var(--alerte-fond); color: var(--alerte-texte); }
  .import { display: flex; flex-direction: column; gap: 12px; }
  .ligne { display: flex; gap: 12px; align-items: flex-end; flex-wrap: wrap; }
  .lien { flex: 1 1 360px; }
  .ligne .bouton { height: 44px; }
  .aide { margin: 0; color: var(--texte-doux); }
  .coller { display: flex; flex-direction: column; gap: 12px; }
  .coller p { margin: 0; }
</style>

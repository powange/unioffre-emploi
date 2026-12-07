<script lang="ts">
  import { onMount } from "svelte";
  import { api, dansTauri, lireFichier } from "../lib/api";
  import { NATURES, type DocumentVue, type NatureDocument } from "../lib/types";
  import Modale from "./Modale.svelte";
  import ProfilRecherche from "./ProfilRecherche.svelte";

  let documents = $state<DocumentVue[]>([]);
  let erreur = $state<string | null>(null);
  let message = $state<string | null>(null);

  async function charger() {
    if (!dansTauri) return;
    try {
      documents = await api.documents();
      erreur = null;
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(charger);

  const ORDRE: NatureDocument[] = ["cv", "cv_en_ligne", "lettre", "autre"];
  const groupes = $derived(
    ORDRE.map((n) => ({ nature: n, docs: documents.filter((d) => d.nature === n) })).filter((g) => g.docs.length),
  );

  const date = (d: string) => new Date(d).toLocaleDateString("fr-FR");

  async function agir(action: () => Promise<unknown>, apres?: string) {
    try {
      await action();
      erreur = null;
      message = apres ?? null;
      await charger();
    } catch (e) {
      erreur = String(e);
      message = null;
    }
  }

  // --- Ajout ---
  let ajout = $state(false);
  let nature = $state<NatureDocument>("cv");
  let titre = $state("");
  let url = $state("");
  let fichier = $state<File | null>(null);
  let envoi = $state(false);

  function ouvrirAjout() {
    ajout = true;
    nature = "cv";
    titre = "";
    url = "";
    fichier = null;
  }

  function choisir(e: Event) {
    fichier = (e.currentTarget as HTMLInputElement).files?.[0] ?? null;
    if (fichier && !titre) titre = fichier.name.replace(/\.[^.]+$/, "");
  }

  async function ajouter(e: SubmitEvent) {
    e.preventDefault();
    envoi = true;
    try {
      const f = nature === "cv_en_ligne" || !fichier ? null : await lireFichier(fichier);
      await api.ajouterDocument(nature, titre, f, nature === "cv_en_ligne" ? url : null);
      ajout = false;
      message = `« ${titre} » ajouté.`;
      erreur = null;
      await charger();
    } catch (err) {
      erreur = String(err);
    } finally {
      envoi = false;
    }
  }

  // --- Nouvelle version ---
  async function nouvelleVersion(d: DocumentVue, e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = "";
    if (!f) return;
    const { nomFichier, contenu } = await lireFichier(f);
    await agir(
      () => api.nouvelleVersionDocument(d.id, nomFichier, contenu),
      `« ${d.titre} » passe en version ${d.version + 1}. Les candidatures déjà envoyées gardent la version jointe.`,
    );
  }

  // --- Renommer / supprimer ---
  let renomme = $state<DocumentVue | null>(null);
  let nouveauTitre = $state("");
  let supprime = $state<DocumentVue | null>(null);
</script>

<div class="ecran">
  <div class="entete">
    <h1>Documents et CV</h1>
    {#if dansTauri}<button class="bouton" onclick={ouvrirAjout}>Ajouter un document</button>{/if}
  </div>
  <p class="aide">
    Vos CV et lettres sont copiés dans le dossier de l'application. Joignez-les à une candidature depuis le suivi :
    la version envoyée reste notée, même si vous mettez le document à jour ensuite.
  </p>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
  {#if message}<p role="status" class="message">{message}</p>{/if}

  <ProfilRecherche />

  {#if dansTauri && documents.length === 0}
    <div class="carte vide">
      <p><strong>Aucun document pour l'instant.</strong></p>
      <p class="aide">Ajoutez votre CV (PDF, Word…), vos lettres types ou le lien d'un CV en ligne.</p>
    </div>
  {/if}

  {#each groupes as g (g.nature)}
    <section>
      <h2>{NATURES[g.nature]}</h2>
      <ul>
        {#each g.docs as d (d.id)}
          <li class="carte">
            <div class="infos">
              <strong>{d.titre}</strong>
              <span class="sous">
                {#if d.nature === "cv_en_ligne"}{d.emplacement}{:else}Version {d.version} · mise à jour le {date(d.mis_a_jour_le)}{/if}
                {#if d.nb_candidatures} · joint à {d.nb_candidatures} candidature{d.nb_candidatures > 1 ? "s" : ""}{/if}
              </span>
            </div>
            <div class="actions">
              <button class="bouton secondaire" onclick={() => agir(() => api.ouvrirDocument(d.id))}>Ouvrir</button>
              {#if d.nature !== "cv_en_ligne"}
                <label class="bouton secondaire fichier">Nouvelle version<input type="file" onchange={(e) => nouvelleVersion(d, e)} /></label>
              {/if}
              <button class="bouton lien" onclick={() => { renomme = d; nouveauTitre = d.titre; }}>Renommer</button>
              <button class="bouton lien" onclick={() => (supprime = d)}>Supprimer</button>
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

{#if ajout}
  <Modale titre="Ajouter un document" onFermer={() => (ajout = false)}>
    <form class="formulaire" onsubmit={ajouter}>
      <label class="champ">Type
        <select bind:value={nature}>
          {#each ORDRE as n (n)}<option value={n}>{NATURES[n]}</option>{/each}
        </select>
      </label>
      {#if nature === "cv_en_ligne"}
        <label class="champ">Lien du CV<input type="url" bind:value={url} placeholder="https://" required /></label>
      {:else}
        <label class="champ">Fichier<input type="file" onchange={choisir} required /></label>
      {/if}
      <label class="champ">Titre<input bind:value={titre} placeholder="ex. CV développeur 2026" required /></label>
      <div class="pied">
        <button class="bouton" disabled={envoi}>Ajouter</button>
        <button type="button" class="bouton secondaire" onclick={() => (ajout = false)}>Annuler</button>
      </div>
    </form>
  </Modale>
{/if}

{#if renomme}
  <Modale titre="Renommer le document" onFermer={() => (renomme = null)}>
    <form
      class="formulaire"
      onsubmit={(e) => {
        e.preventDefault();
        const d = renomme!;
        renomme = null;
        void agir(() => api.renommerDocument(d.id, nouveauTitre));
      }}
    >
      <label class="champ">Titre<input bind:value={nouveauTitre} required /></label>
      <div class="pied"><button class="bouton">Enregistrer</button></div>
    </form>
  </Modale>
{/if}

{#if supprime}
  <Modale titre="Supprimer le document ?" onFermer={() => (supprime = null)}>
    <div class="formulaire">
      <p>« {supprime.titre} » sera retiré de la bibliothèque et son fichier effacé.</p>
      <div class="pied">
        <button
          class="bouton danger"
          onclick={() => {
            const d = supprime!;
            supprime = null;
            void agir(() => api.supprimerDocument(d.id), `« ${d.titre} » supprimé.`);
          }}>Supprimer</button
        >
        <button class="bouton secondaire" onclick={() => (supprime = null)}>Annuler</button>
      </div>
    </div>
  </Modale>
{/if}

<style>
  .ecran { display: flex; flex-direction: column; gap: 16px; max-width: 900px; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  h1 { margin: 0; }
  .aide { margin: 0; color: var(--texte-doux); font-size: 13px; }
  .message { margin: 0; color: var(--succes-texte); }
  .vide p { margin: 0 0 6px; }
  section { display: flex; flex-direction: column; gap: 8px; }
  h2 { margin: 8px 0 0; font-size: 16px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  li { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 14px 16px; flex-wrap: wrap; }
  .infos { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .sous { font-size: 13px; color: var(--texte-doux); word-break: break-all; }
  .actions { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .fichier { display: inline-flex; align-items: center; cursor: pointer; }
  .fichier input { display: none; }
  .formulaire { display: flex; flex-direction: column; gap: 14px; min-width: min(480px, 80vw); }
  .formulaire p { margin: 0; }
  .pied { display: flex; gap: 8px; }
  .danger { background: var(--danger-texte); }
</style>

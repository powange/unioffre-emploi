<script lang="ts">
  import { onMount } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, dansTauri } from "../lib/api";
  import { ETAPES, type CarteSuivi, type OffreVue, type StatutCandidature } from "../lib/types";
  import Modale from "./Modale.svelte";

  /** `carteId` : candidature à ouvrir à l'arrivée sur l'écran (depuis « Aujourd'hui »). */
  let { onChange, carteId = null }: { onChange?: () => void; carteId?: number | null } = $props();

  const COLONNES = Object.keys(ETAPES) as StatutCandidature[];

  let cartes = $state<CarteSuivi[]>([]);
  let erreur = $state<string | null>(null);
  /** Colonne survolée pendant un glisser-déposer. */
  let survol = $state<StatutCandidature | null>(null);
  let glissee = $state<number | null>(null);

  /** Carte ouverte (détail), ou fenêtre d'ajout d'offres. */
  let ouverte = $state<CarteSuivi | null>(null);
  let ajout = $state(false);

  async function charger() {
    if (!dansTauri) return;
    try {
      cartes = await api.cartesSuivi();
      erreur = null;
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(async () => {
    await charger();
    const c = cartes.find((x) => x.id === carteId);
    if (c) ouvrir(c);
  });

  const colonne = (s: StatutCandidature) => cartes.filter((c) => c.statut === s);

  async function deplacer(id: number, statut: StatutCandidature) {
    const c = cartes.find((x) => x.id === id);
    if (!c || c.statut === statut) return;
    // Déplacement immédiat à l'écran, puis enregistrement.
    cartes = [{ ...c, statut }, ...cartes.filter((x) => x.id !== id)];
    try {
      await api.deplacerCandidature(id, statut);
      await charger();
      onChange?.();
    } catch (e) {
      erreur = String(e);
      await charger();
    }
  }

  function date(d: string | null): string | null {
    if (!d) return null;
    const [a, m, j] = d.split("-");
    return `${j}/${m}/${a}`;
  }

  function info(c: CarteSuivi): string {
    return [
      c.lieu,
      c.relance_le ? `relancée le ${date(c.relance_le)}` : c.postulee_le && `postulée le ${date(c.postulee_le)}`,
      c.entretien_le && `entretien le ${date(c.entretien_le.slice(0, 10))} à ${c.entretien_le.slice(11, 16).replace(":", " h ")}`,
    ]
      .filter(Boolean)
      .join(" · ");
  }

  // --- Fenêtre de détail ---
  let etape = $state<StatutCandidature>("a_postuler");
  let postuleeLe = $state("");
  let canal = $state("");
  let note = $state("");
  /** Valeur d'un champ datetime-local (AAAA-MM-JJTHH:MM). */
  let entretienLe = $state("");
  let envoi = $state(false);

  function ouvrir(c: CarteSuivi) {
    ouverte = c;
    etape = c.statut;
    postuleeLe = c.postulee_le ?? "";
    canal = c.canal ?? "";
    note = c.note ?? "";
    entretienLe = c.entretien_le?.slice(0, 16) ?? "";
  }

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    if (!ouverte) return;
    envoi = true;
    try {
      if (etape !== ouverte.statut) await api.deplacerCandidature(ouverte.id, etape);
      // Une date posée au passage en « Postulée » est conservée si le champ est vide.
      const apres = (await api.cartesSuivi()).find((x) => x.id === ouverte!.id);
      await api.completerCandidature(
        ouverte.id,
        postuleeLe || apres?.postulee_le || null,
        canal || null,
        note || null,
        entretienLe ? `${entretienLe.slice(0, 16)}:00` : null,
      );
      ouverte = null;
      await charger();
      onChange?.();
    } catch (err) {
      erreur = String(err);
    } finally {
      envoi = false;
    }
  }

  async function relance() {
    if (!ouverte) return;
    try {
      await api.noterRelance(ouverte.id);
      ouverte = null;
      await charger();
      onChange?.();
    } catch (err) {
      erreur = String(err);
    }
  }

  async function retirer() {
    if (!ouverte) return;
    try {
      await api.retirerDuSuivi(ouverte.id);
      ouverte = null;
      await charger();
      onChange?.();
    } catch (err) {
      erreur = String(err);
    }
  }

  // --- Fenêtre d'ajout d'offres ---
  let offres = $state<OffreVue[]>([]);
  let requete = $state("");
  async function chercherOffres() {
    offres = (await api.rechercher(requete)).filter((o) => !o.suivi);
  }
  async function ouvrirAjout() {
    ajout = true;
    requete = "";
    await chercherOffres();
  }
  async function suivre(o: OffreVue) {
    await api.suivreOffre(o.id);
    offres = offres.filter((x) => x.id !== o.id);
    await charger();
    onChange?.();
  }
</script>

<div class="ecran">
  <div class="entete">
    <h1>Suivi des candidatures</h1>
    {#if dansTauri}<button class="bouton" onclick={ouvrirAjout}>Ajouter des offres</button>{/if}
  </div>
  <p class="aide">Faites glisser une carte d'une colonne à l'autre, ou cliquez dessus pour la détailler.</p>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}

  <div class="tableau">
    {#each COLONNES as s (s)}
      <section
        class="colonne"
        class:survol={survol === s}
        aria-label={ETAPES[s]}
        ondragover={(e) => {
          if (glissee == null) return;
          e.preventDefault();
          if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
          survol = s;
        }}
        ondragleave={(e) => {
          if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) survol = null;
        }}
        ondrop={(e) => {
          e.preventDefault();
          const id = glissee ?? Number(e.dataTransfer?.getData("text/plain"));
          survol = null;
          glissee = null;
          if (id) void deplacer(id, s);
        }}
      >
        <h2>{ETAPES[s]}<span>{colonne(s).length}</span></h2>
        {#each colonne(s) as c (c.id)}
          <button
            class="carte-suivi"
            class:glissee={glissee === c.id}
            draggable="true"
            ondragstart={(e) => {
              glissee = c.id;
              e.dataTransfer?.setData("text/plain", String(c.id));
              if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
            }}
            ondragend={() => {
              glissee = null;
              survol = null;
            }}
            onclick={() => ouvrir(c)}
          >
            <span class="titre">{c.intitule}</span>
            {#if c.employeur}<span class="employeur">{c.employeur}</span>{/if}
            {#if info(c)}<span class="info">{info(c)}</span>{/if}
          </button>
        {/each}
        {#if s === "a_postuler" && cartes.length === 0}
          <p class="vide">
            {dansTauri
              ? "Ajoutez des offres avec « Ajouter des offres », ou depuis « Mes offres » (bouton « Suivre »)."
              : "Aperçu navigateur : lancez l'appli pour accéder à vos candidatures."}
          </p>
        {/if}
      </section>
    {/each}
  </div>
</div>

{#if ouverte}
  <Modale titre={ouverte.intitule} onFermer={() => (ouverte = null)}>
    <form class="detail" onsubmit={enregistrer}>
      <p class="sous-titre">{[ouverte.employeur, ouverte.lieu].filter(Boolean).join(" · ")}</p>
      <div class="liens">
        {#if ouverte.url_candidature}
          <button type="button" class="bouton" onclick={() => openUrl(ouverte!.url_candidature!)}>Postuler ↗</button>
        {/if}
        {#if ouverte.url}
          <button type="button" class="bouton secondaire" onclick={() => openUrl(ouverte!.url!)}>Voir l'annonce ↗</button>
        {/if}
      </div>
      <div class="grille">
        <label class="champ">Étape
          <select bind:value={etape}>
            {#each COLONNES as s (s)}<option value={s}>{ETAPES[s]}</option>{/each}
          </select>
        </label>
        <label class="champ">Date de candidature<input type="date" bind:value={postuleeLe} /></label>
        <label class="champ">Entretien prévu le<input type="datetime-local" bind:value={entretienLe} /></label>
        <label class="champ">Canal utilisé<input bind:value={canal} placeholder="ex. site de l'employeur, France Travail, e-mail au recruteur" /></label>
        <label class="champ large">Notes<textarea bind:value={note} placeholder="Contact, prochaine étape, impressions…"></textarea></label>
      </div>
      {#if ouverte.relance_le}<p class="aide">Relancée le {date(ouverte.relance_le)}.</p>{/if}
      <div class="pied">
        <span class="actions">
          <button class="bouton" disabled={envoi}>Enregistrer</button>
          {#if ouverte.statut === "postulee" || ouverte.statut === "relancee"}
            <button type="button" class="bouton secondaire" onclick={relance} title="Passe la carte en « Relancée » et repousse le prochain rappel d'une semaine">J'ai relancé aujourd'hui</button>
          {/if}
        </span>
        <button type="button" class="bouton secondaire" onclick={retirer} title="L'offre reste dans « Mes offres »">Retirer du suivi</button>
      </div>
    </form>
  </Modale>
{/if}

{#if ajout}
  <Modale titre="Ajouter des offres au suivi" onFermer={() => (ajout = false)}>
    <div class="ajout">
      <label class="champ">Rechercher dans mes offres
        <input type="search" bind:value={requete} oninput={chercherOffres} placeholder="ex. développeur" />
      </label>
      {#if offres.length === 0}
        <p class="aide">{requete ? "Aucune offre à ajouter ne correspond." : "Toutes vos offres sont déjà suivies, ou vous n'en avez pas encore."}</p>
      {:else}
        <ul>
          {#each offres as o (o.id)}
            <li>
              <span><strong>{o.intitule}</strong>{#if o.employeur} · {o.employeur}{/if}{#if o.lieu} · {o.lieu}{/if}</span>
              <button class="bouton secondaire" onclick={() => suivre(o)}>Ajouter</button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </Modale>
{/if}

<style>
  .ecran { display: flex; flex-direction: column; gap: 12px; width: 100%; min-width: 0; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .aide { margin: 0; color: var(--texte-doux); font-size: 13px; }
  .tableau { display: flex; gap: 12px; overflow-x: auto; padding-bottom: 8px; align-items: stretch; min-height: calc(100vh - 190px); }
  .colonne {
    flex: 1 0 210px; background: var(--neutre-pale); border-radius: 12px; padding: 12px;
    display: flex; flex-direction: column; gap: 10px; min-height: 200px; border: 2px dashed transparent;
  }
  .colonne.survol { border-color: var(--accent); background: var(--accent-tres-pale); }
  .colonne h2 { margin: 0; font-size: 14px; display: flex; justify-content: space-between; }
  .colonne h2 span { color: var(--texte-doux); }
  .carte-suivi {
    text-align: left; background: var(--surface); border: 1px solid var(--bordure); border-radius: 10px;
    padding: 12px; display: flex; flex-direction: column; gap: 4px; color: inherit; cursor: grab;
  }
  .carte-suivi:hover { border-color: var(--accent); }
  .carte-suivi.glissee { opacity: .5; }
  .titre { font-weight: 600; }
  .employeur { color: var(--texte-2); font-size: 13px; }
  .info { color: var(--texte-doux); font-size: 12px; }
  .vide { margin: 0; color: var(--texte-doux); font-size: 13px; }
  .detail { display: flex; flex-direction: column; gap: 14px; }
  .sous-titre { margin: 0; color: var(--texte-2); }
  .liens { display: flex; gap: 8px; flex-wrap: wrap; }
  .grille { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .large { grid-column: 1 / -1; }
  .pied { display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .ajout { display: flex; flex-direction: column; gap: 12px; }
  .ajout ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .ajout li { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 8px 0; border-bottom: 1px solid var(--bordure); }
</style>

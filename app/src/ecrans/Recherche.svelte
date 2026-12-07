<script lang="ts">
  import { onMount } from "svelte";
  import { api, dansTauri } from "../lib/api";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import {
    CONTRATS, ETAPES, SOURCES, STATUTS, TELETRAVAIL, annonceDeVue, nomsPlateformes,
    type OffreVue, type SourceVue, type StatutOffre,
  } from "../lib/types";
  import FormulaireOffre from "./FormulaireOffre.svelte";
  import FicheOffre from "./FicheOffre.svelte";
  import ImportLien from "./ImportLien.svelte";
  import Modale from "./Modale.svelte";
  import type { AnnonceBrute } from "../lib/types";
  import RechercheFederee from "./RechercheFederee.svelte";
  import BadgeScore from "./BadgeScore.svelte";
  import LogoPlateforme from "./LogoPlateforme.svelte";
  import PanneauNavigateur from "./PanneauNavigateur.svelte";
  import { navigateur } from "../lib/navigateur.svelte";
  import { PERIODES, TRIS, appliquer, filtres } from "../lib/filtres.svelte";

  /** `ficheId` : offre à ouvrir à l'arrivée sur l'écran (depuis « Aujourd'hui »). */
  let {
    onChange,
    ficheId = null,
    onOuvrirReglages,
  }: { onChange: () => void; ficheId?: number | null; onOuvrirReglages?: () => void } = $props();

  let requete = $state("");
  let offres = $state<OffreVue[]>([]);
  /** Offres affichées : filtrées et triées selon la barre de filtres. */
  const visibles = $derived(appliquer(offres, filtres.valeur));
  /** Plateformes présentes dans mes offres (pour le filtre). */
  const plateformesConnues = $derived(
    [...new Set(offres.flatMap((o) => o.sources.map((s) => s.source)))].filter((s) => s !== "manuelle"),
  );
  let erreur = $state<string | null>(null);
  /** Fenêtre modale ouverte : import par lien ou saisie à la main. */
  let modale = $state<
    | null
    | { type: "import"; aCompleter: AnnonceBrute | null; n: number }
    | { type: "saisie" }
    | { type: "edition"; id: number; annonce: AnnonceBrute; sources: SourceVue[]; n: number }
    | { type: "suppression"; id: number; intitule: string; employeur: string | null }
    | { type: "fiche"; offre: OffreVue }
  >(null);

  /** Ouvre la fiche de lecture de l'offre (relue en base pour être à jour). */
  async function voir(id: number) {
    try {
      modale = { type: "fiche", offre: await api.lireOffre(id) };
    } catch (e) {
      erreur = String(e);
    }
  }

  /** Clic sur la carte, hors boutons, liens et listes : ouvre la fiche. */
  function clicCarte(e: MouseEvent, id: number) {
    const cible = e.target as HTMLElement;
    if (cible.closest("button, a, select, input, label, textarea")) return;
    if (window.getSelection()?.toString()) return; // sélection de texte en cours
    void voir(id);
  }
  let suppressionEnCours = $state(false);

  /** Supprime l'offre après confirmation (ses candidatures et annonces liées aussi). */
  async function supprimer(id: number) {
    suppressionEnCours = true;
    try {
      await api.supprimer(id);
      modale = null;
      await apresAjout();
    } catch (e) {
      erreur = String(e);
      modale = null;
    } finally {
      suppressionEnCours = false;
    }
  }
  let n = 0;

  // Offre du panneau illisible : la fenêtre d'import s'ouvre pour la compléter.
  $effect(() => {
    const v = navigateur.aVerifier;
    if (v) modale = { type: "import", aCompleter: v.annonce, n: ++n };
  });

  /** Ouvre l'offre enregistrée dans le formulaire de modification. */
  async function modifier(id: number) {
    try {
      const o = await api.lireOffre(id);
      modale = { type: "edition", id, annonce: annonceDeVue(o), sources: o.sources, n: ++n };
    } catch (e) {
      erreur = String(e);
    }
  }

  // « Modifier » dans la barre du panneau, juste après un import.
  $effect(() => {
    const m = navigateur.aModifier;
    if (m) void modifier(m.id);
  });

  async function apresAjout() {
    await charger();
    onChange();
  }

  async function charger() {
    if (!dansTauri) return;
    try {
      offres = await api.rechercher(requete);
      erreur = null;
    } catch (e) {
      erreur = String(e);
    }
  }

  /** Résultat de la dernière recherche de doublons. */
  let doublons = $state<string | null>(null);
  let chercheDoublons = $state(false);

  /** Repasse toutes les offres au rapprochement : les ressemblances s'affichent sur les cartes. */
  async function chercherDoublons() {
    chercheDoublons = true;
    try {
      const n = await api.chercherDoublons();
      doublons = n === 0 ? "Aucun nouveau doublon trouvé." : `${n} offre${n > 1 ? "s semblent" : " semble"} en double : voir les cartes signalées.`;
      await charger();
    } catch (e) {
      erreur = String(e);
    } finally {
      chercheDoublons = false;
    }
  }

  /** Même offre sur deux plateformes : `absorbee` rejoint `gardee` (ses annonces, ses liens). */
  async function fusionner(gardee: number, absorbee: number) {
    try {
      await api.fusionnerOffres(gardee, absorbee);
      await apresAjout();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function ignorerSemblable(offreId: number, semblableId: number) {
    try {
      await api.ignorerSemblable(offreId, semblableId);
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  /** Annonce rattachée à tort : elle devient une offre à part. */
  async function separer(offreId: number, annonceId: number) {
    try {
      await api.separerAnnonce(annonceId);
      await apresAjout();
      await modifier(offreId);
    } catch (e) {
      erreur = String(e);
    }
  }

  /** Plateformes réelles (la saisie manuelle n'est pas une provenance). */
  const plateformes = (sources: SourceVue[]) => sources.filter((s) => s.source !== "manuelle");

  async function suivre(o: OffreVue) {
    try {
      await api.suivreOffre(o.id);
      await charger();
    } catch (e) {
      erreur = String(e);
    }
  }

  async function changerStatut(o: OffreVue, statut: StatutOffre) {
    await api.changerStatut(o.id, statut);
    await charger();
  }

  function salaire(o: OffreVue): string | null {
    const s = o.salaire;
    if (!s || (s.min == null && s.max == null)) return null;
    const k = (n: number) => `${Math.round(n / 1000)} k€`;
    if (s.min != null && s.max != null) return `${k(s.min)} – ${k(s.max)}`;
    return k((s.min ?? s.max)!);
  }

  onMount(() => {
    void charger();
    if (ficheId !== null) void voir(ficheId);
  });

  // Offre importée d'un clic depuis le panneau : liste et compteur à jour.
  $effect(() => {
    if (navigateur.imports === 0) return;
    void charger().then(onChange);
  });

  /** Informations complémentaires affichées sous l'offre. */
  function complements(o: OffreVue): string[] {
    const d = o.details;
    return [
      d.experience && `Expérience : ${d.experience}`,
      d.qualification,
      d.duree_contrat && `Durée : ${d.duree_contrat}`,
      d.duree_travail,
      !o.salaire && d.salaire_texte && `Salaire : ${d.salaire_texte}`,
      d.metier && (d.code_rome ? `${d.metier} (${d.code_rome})` : d.metier),
    ].filter((x): x is string => !!x);
  }
</script>

<div class="ecran" class:partage={navigateur.ouvert}>
<div class="colonne">
  <div class="entete">
    <h1>Recherche d'offres</h1>
    <div class="boutons">
      {#if dansTauri}
        <button class="bouton" onclick={() => (modale = { type: "import", aCompleter: null, n: ++n })}>Importer une offre</button>
      {/if}
      <button class="bouton secondaire" onclick={() => (modale = { type: "saisie" })}>Saisir une offre à la main</button>
    </div>
  </div>

  {#if dansTauri}
    <RechercheFederee {onOuvrirReglages} />
  {/if}

  {#if modale?.type === "import"}
    {#key modale.n}
      <Modale titre="Importer une offre" onFermer={() => (modale = null)}>
        <ImportLien aCompleter={modale.aCompleter} onImportee={apresAjout} />
      </Modale>
    {/key}
  {:else if modale?.type === "saisie"}
    <Modale titre="Saisir une offre à la main" onFermer={() => (modale = null)}>
      <FormulaireOffre
        titre="Nouvelle offre"
        onEnregistree={async () => {
          modale = null;
          await apresAjout();
        }}
      />
    </Modale>
  {:else if modale?.type === "edition"}
    {#key modale.n}
      <Modale titre="Modifier l'offre" onFermer={() => (modale = null)}>
        {#if plateformes(modale.sources).length}
          <div class="provenance-edition">
            <span class="provenance">Importée depuis</span>
            {#each plateformes(modale.sources) as s (s.annonce_id)}
              <span class="pastille source">
                <LogoPlateforme source={s.source} taille={14} />{SOURCES[s.source]}
                {#if s.url}
                  <button class="lien-mini" title="Ouvrir l'annonce d'origine" onclick={() => openUrl(s.url!)}>Voir l'annonce ↗</button>
                {/if}
                {#if modale.sources.length > 1}
                  <button
                    class="lien-mini"
                    title="Ce n'est pas la même offre : en faire une offre à part"
                    onclick={() => modale?.type === "edition" && separer(modale.id, s.annonce_id)}>Séparer</button>
                {/if}
              </span>
            {/each}
          </div>
        {/if}
        <FormulaireOffre
          titre={modale.annonce.intitule}
          initial={modale.annonce}
          offreId={modale.id}
          onSupprimer={() => {
            if (modale?.type === "edition")
              modale = { type: "suppression", id: modale.id, intitule: modale.annonce.intitule, employeur: modale.annonce.employeur_nom };
          }}
          onEnregistree={async () => {
            modale = null;
            await apresAjout();
          }}
        />
      </Modale>
    {/key}
  {:else if modale?.type === "fiche"}
    {#key modale.offre.id}
      <Modale titre={modale.offre.intitule} onFermer={() => (modale = null)}>
        <FicheOffre
          offre={modale.offre}
          position={visibles.findIndex((x) => modale?.type === "fiche" && x.id === modale.offre.id)}
          total={visibles.length}
          onAller={(pas) => {
            if (modale?.type !== "fiche") return;
            const i = visibles.findIndex((x) => modale?.type === "fiche" && x.id === modale.offre.id);
            const cible = visibles[i + pas];
            if (cible) void voir(cible.id);
          }}
          onStatut={async (statut) => {
            if (modale?.type !== "fiche") return;
            const id = modale.offre.id;
            await changerStatut(modale.offre, statut);
            await voir(id);
          }}
          onModifier={() => modale?.type === "fiche" && modifier(modale.offre.id)}
          onSuivre={async () => {
            if (modale?.type !== "fiche") return;
            const id = modale.offre.id;
            await suivre(modale.offre);
            await voir(id);
          }}
        />
      </Modale>
    {/key}
  {:else if modale?.type === "suppression"}
    <Modale titre="Supprimer l'offre ?" onFermer={() => (modale = null)}>
      <div class="confirmation">
        <p>
          <strong>{modale.intitule}</strong>{#if modale.employeur}{" "}chez {modale.employeur}{/if} sera supprimée de vos offres,
          avec son suivi de candidature. Cette action est définitive.
        </p>
        <div class="boutons">
          <button class="bouton secondaire" onclick={() => (modale = null)}>Annuler</button>
          <button
            class="bouton supprimer"
            disabled={suppressionEnCours}
            onclick={() => modale?.type === "suppression" && supprimer(modale.id)}>Supprimer</button>
        </div>
      </div>
    </Modale>
  {/if}

  <h2>Mes offres</h2>
  <label class="champ">
    Rechercher dans mes offres
    <input type="search" bind:value={requete} oninput={charger} placeholder="ex. développeur Rust" />
  </label>

  {#if dansTauri && offres.length}
    <div class="filtres" role="group" aria-label="Filtres">
      <label class="champ mini">Statut
        <select bind:value={filtres.valeur.statut} onchange={() => filtres.enregistrer()}>
          <option value="toutes">Tous</option>
          <option value="en_cours">En cours (hors refusées et archivées)</option>
          {#each Object.entries(STATUTS) as [code, st] (code)}<option value={code}>{st.libelle}</option>{/each}
        </select>
      </label>
      <label class="champ mini">Plateforme
        <select bind:value={filtres.valeur.source} onchange={() => filtres.enregistrer()}>
          <option value="toutes">Toutes</option>
          {#each plateformesConnues as src (src)}<option value={src}>{SOURCES[src]}</option>{/each}
        </select>
      </label>
      <label class="champ mini">Contrat
        <select bind:value={filtres.valeur.contrat} onchange={() => filtres.enregistrer()}>
          <option value="tous">Tous</option>
          {#each Object.entries(CONTRATS) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
        </select>
      </label>
      <label class="champ mini">Télétravail
        <select bind:value={filtres.valeur.teletravail} onchange={() => filtres.enregistrer()}>
          <option value="tous">Tous</option>
          {#each Object.entries(TELETRAVAIL) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
        </select>
      </label>
      <label class="champ mini">Date
        <select bind:value={filtres.valeur.periode} onchange={() => filtres.enregistrer()}>
          {#each Object.entries(PERIODES) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
        </select>
      </label>
      <label class="champ mini">Trier par
        <select bind:value={filtres.valeur.tri} onchange={() => filtres.enregistrer()}>
          {#each Object.entries(TRIS) as [code, lib] (code)}<option value={code}>{lib}</option>{/each}
        </select>
      </label>
    </div>
    <div class="compte">
      {visibles.length === offres.length ? `${offres.length} offre${offres.length > 1 ? "s" : ""}` : `${visibles.length} offre${visibles.length > 1 ? "s" : ""} sur ${offres.length}`}
      {#if filtres.actifs}<button class="lien-mini" onclick={() => filtres.reinitialiser()}>Retirer les filtres</button>{/if}
      <button
        class="lien-mini"
        disabled={chercheDoublons}
        title="Comparer toutes mes offres pour repérer la même offre importée deux fois"
        onclick={chercherDoublons}>{chercheDoublons ? "Recherche…" : "Chercher les doublons"}</button>
      {#if doublons}<span role="status">{doublons}</span>{/if}
      <div class="vues" role="radiogroup" aria-label="Affichage">
        <button
          class="bouton secondaire"
          class:choisie={filtres.valeur.vue === "cartes"}
          role="radio"
          aria-checked={filtres.valeur.vue === "cartes"}
          title="Afficher en cartes détaillées"
          onclick={() => { filtres.valeur.vue = "cartes"; filtres.enregistrer(); }}>Cartes</button>
        <button
          class="bouton secondaire"
          class:choisie={filtres.valeur.vue === "liste"}
          role="radio"
          aria-checked={filtres.valeur.vue === "liste"}
          title="Afficher une ligne par offre"
          onclick={() => { filtres.valeur.vue = "liste"; filtres.enregistrer(); }}>Liste</button>
      </div>
    </div>
  {/if}

  {#if !dansTauri}
    <p class="vide">Aperçu navigateur : lancez l'appli avec <code>npm run tauri dev</code> pour accéder à la base.</p>
  {:else if erreur}
    <p class="vide" role="alert">Erreur : {erreur}</p>
  {:else if offres.length === 0}
    <p class="vide">
      {requete ? "Aucune offre ne correspond." : "Aucune offre pour l'instant. Recherchez sur les plateformes ci-dessus, ou utilisez « Importer une offre »."}
    </p>
  {:else}
    {#if visibles.length === 0}
      <p class="vide">Aucune offre ne correspond à ces filtres. <button class="lien-mini" onclick={() => filtres.reinitialiser()}>Retirer les filtres</button></p>
    {:else if filtres.valeur.vue === "liste"}
      <div class="tableau" role="table" aria-label="Mes offres">
        <div class="rang entete-tableau" role="row">
          <span role="columnheader">Offre</span><span role="columnheader">Lieu</span><span role="columnheader">Contrat</span>
          <span role="columnheader">Salaire</span><span role="columnheader">Plateformes</span><span role="columnheader">Statut</span>
        </div>
        {#each visibles as o (o.id)}
          <button class="rang" role="row" title="Voir le détail de l'offre" onclick={() => voir(o.id)}>
            <span role="cell" class="cellule-offre"><strong>{o.intitule}</strong>{#if o.employeur}<span class="doux">{o.employeur}</span>{/if}</span>
            <span role="cell">{o.lieu ?? "—"}</span>
            <span role="cell">{o.contrat ? CONTRATS[o.contrat] : "—"}{#if o.teletravail && o.teletravail !== "sur_site"}<span class="doux">{" · "}{TELETRAVAIL[o.teletravail]}</span>{/if}</span>
            <span role="cell">{salaire(o) ?? "—"}</span>
            <span role="cell" class="logos">{#each plateformes(o.sources) as src (src.annonce_id)}<span title={SOURCES[src.source]}><LogoPlateforme source={src.source} taille={16} /></span>{/each}</span>
            <span role="cell" class="statut-score"><span class="pastille" style:background={STATUTS[o.statut].fond} style:color={STATUTS[o.statut].texte}>{STATUTS[o.statut].libelle}</span><BadgeScore offre={o} /></span>
          </button>
        {/each}
      </div>
    {:else}
    <ul class="liste">
      {#each visibles as o (o.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <li class="carte offre" onclick={(e) => clicCarte(e, o.id)}>
          <div class="ligne">
            <h2><button class="titre-offre" title="Voir le détail de l'offre" onclick={() => voir(o.id)}>{o.intitule}</button></h2>
            <span class="statut-score">
              <BadgeScore offre={o} />
              <span class="pastille" style:background={STATUTS[o.statut].fond} style:color={STATUTS[o.statut].texte}>
                {STATUTS[o.statut].libelle}
              </span>
            </span>
          </div>
          <div class="details">
            {#if o.employeur}<strong>{o.employeur}</strong>{/if}
            {#if o.lieu}<span>{o.lieu}</span>{/if}
            {#if o.contrat}<span>{CONTRATS[o.contrat]}</span>{/if}
            {#if o.teletravail}<span>{TELETRAVAIL[o.teletravail]}</span>{/if}
            {#if salaire(o)}<span>{salaire(o)}</span>{/if}
          </div>
          {#if complements(o).length}
            <div class="complements">{#each complements(o) as c (c)}<span>{c}</span>{/each}</div>
          {/if}
          {#if o.description}<p class="description">{o.description}</p>{/if}
          {#each o.semblables as sem (sem.id)}
            <div class="semblable" role="note">
              <span>
                Semble être la même offre que <strong>{sem.intitule}</strong>{#if sem.employeur}{" "}chez {sem.employeur}{/if}{#if plateformes(sem.sources).length}, déjà importée depuis {nomsPlateformes(plateformes(sem.sources).map((x) => x.source))}{/if}.
              </span>
              <span class="boutons">
                <button class="bouton petit" title="Réunir les deux : une seule offre, avec le lien de chaque plateforme" onclick={() => fusionner(sem.id, o.id)}>Fusionner</button>
                <button class="bouton secondaire petit" onclick={() => ignorerSemblable(o.id, sem.id)}>Ce sont deux offres</button>
              </span>
            </div>
          {/each}
          <div class="actions">
            <div class="sources">
              {#if o.details.url_candidature}
                <button class="pastille postuler" title="Ouvrir le lien de candidature" onclick={() => openUrl(o.details.url_candidature!)}>Postuler ↗</button>
              {/if}
              {#if plateformes(o.sources).length}
                <span class="provenance">{plateformes(o.sources).length > 1 ? `Sur ${plateformes(o.sources).length} plateformes :` : "Importée depuis"}</span>
              {/if}
              {#each plateformes(o.sources) as s (s.annonce_id)}
                {#if s.url}
                  <button class="pastille source lien-source" title="Ouvrir l'annonce d'origine sur {SOURCES[s.source]}" onclick={() => openUrl(s.url!)}><LogoPlateforme source={s.source} taille={14} />{SOURCES[s.source]} ↗</button>
                {:else}
                  <span class="pastille source"><LogoPlateforme source={s.source} taille={14} />{SOURCES[s.source]}</span>
                {/if}
              {/each}
            </div>
            <div class="droite">
            {#if o.suivi}
              <span class="pastille suivie" title="Cette offre est dans le suivi des candidatures">Suivi : {ETAPES[o.suivi]}</span>
            {:else}
              <button class="bouton secondaire" title="Ajouter au suivi des candidatures (colonne « À postuler »)" onclick={() => suivre(o)}>Suivre</button>
            {/if}
            <button class="bouton secondaire" onclick={() => modifier(o.id)}>Modifier</button>
            <button
              class="bouton secondaire icone-supprimer"
              title="Supprimer l'offre"
              aria-label="Supprimer l'offre"
              onclick={() => (modale = { type: "suppression", id: o.id, intitule: o.intitule, employeur: o.employeur })}>🗑</button>
            <label class="champ statut">
              Statut
              <select value={o.statut} onchange={(e) => changerStatut(o, e.currentTarget.value as StatutOffre)}>
                {#each Object.entries(STATUTS) as [code, s] (code)}
                  <option value={code}>{s.libelle}</option>
                {/each}
              </select>
            </label>
            </div>
          </div>
        </li>
      {/each}
    </ul>
    {/if}
  {/if}
</div>
{#if navigateur.ouvert}
  <PanneauNavigateur />
{/if}
</div>

<style>
  .ecran { width: 100%; }
  .colonne { display: flex; flex-direction: column; gap: 20px; }
  /* Panneau ouvert : la recherche à gauche (défilante), la plateforme à droite. */
  .ecran.partage {
    max-width: none; height: calc(100vh - 64px); display: grid; gap: 20px;
    grid-template-columns: minmax(340px, 30%) 1fr;
  }
  .partage .colonne { overflow-y: auto; min-height: 0; padding-right: 4px; }
  .source { display: inline-flex; align-items: center; gap: 6px; }
  .complements { display: flex; flex-wrap: wrap; gap: 6px; }
  .complements span { font-size: 13px; padding: 2px 8px; border-radius: 6px; background: var(--neutre-pale); color: var(--texte-2); }
  .postuler { border: 0; cursor: pointer; background: var(--accent); color: #fff; }
  .entete { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .boutons { display: flex; gap: 8px; flex-wrap: wrap; }
  .vide { color: var(--texte-doux); }
  .liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 12px; }
  .offre { display: flex; flex-direction: column; gap: 8px; cursor: pointer; transition: border-color 0.15s, box-shadow 0.15s; }
  .offre:hover { border-color: var(--accent); box-shadow: 0 2px 10px rgba(31, 91, 214, 0.12); }
  .titre-offre {
    all: unset; cursor: pointer; font: inherit; color: inherit; text-align: left;
  }
  .titre-offre:hover, .titre-offre:focus-visible { color: var(--accent-fonce); text-decoration: underline; }
  .ligne { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .details { display: flex; flex-wrap: wrap; gap: 6px 16px; color: var(--texte-2); }
  .description {
    margin: 0; color: var(--texte-doux); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2;
    -webkit-box-orient: vertical; overflow: hidden; white-space: pre-line;
  }
  .actions { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .sources { display: flex; gap: 6px; flex-wrap: wrap; }
  .lien-source { border: 0; cursor: pointer; }
  .sources { align-items: center; }
  .provenance { font-size: 13px; color: var(--texte-doux); }
  .provenance-edition { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; margin-bottom: 12px; }
  .lien-mini {
    border: 0; background: none; padding: 0 0 0 6px; cursor: pointer; font: inherit; font-size: 12px;
    color: var(--accent-fonce); text-decoration: underline;
  }
  .semblable {
    display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap;
    padding: 8px 12px; border-radius: var(--rayon); background: var(--alerte-fond);
    color: var(--alerte-texte); font-size: 14px;
  }
  .petit { height: 32px; padding: 0 12px; font-size: 13px; }
  .lien-source:hover { background: var(--accent-pale); color: var(--accent-fonce); }
  .droite { display: flex; align-items: center; gap: 12px; }
  .droite .bouton { height: 36px; }
  .suivie { background: var(--violet-fond); color: var(--violet-texte); }
  .icone-supprimer { padding: 0 10px; }
  .icone-supprimer:hover { color: var(--danger-texte); background: var(--danger-fond); }
  .filtres { display: flex; flex-wrap: wrap; gap: 10px 12px; align-items: flex-end; }
  .mini { font-size: 12px; gap: 4px; }
  .mini select { height: 34px; font-size: 13px; padding: 0 8px; }
  .vues { display: flex; margin-left: auto; }
  .vues .bouton { height: 34px; padding: 0 12px; font-size: 13px; border-radius: 0; }
  .vues .bouton:first-child { border-radius: 8px 0 0 8px; }
  .vues .bouton:last-child { border-radius: 0 8px 8px 0; margin-left: -1px; }
  .vues .choisie { background: var(--accent); color: #fff; border-color: var(--accent); }
  .compte { margin: -4px 0 0; font-size: 13px; color: var(--texte-doux); display: flex; gap: 12px; align-items: center; }
  .tableau { display: flex; flex-direction: column; border: 1px solid var(--bordure); border-radius: var(--rayon); overflow: hidden; background: var(--surface); }
  .rang {
    display: grid; grid-template-columns: minmax(220px, 3fr) minmax(100px, 1.3fr) minmax(80px, 1fr) minmax(80px, 1fr) 90px 150px;
    gap: 12px; align-items: center; padding: 10px 14px; border: 0; border-top: 1px solid var(--bordure);
    background: none; color: var(--texte); font: inherit; font-size: 14px; text-align: left; cursor: pointer;
  }
  .statut-score { display: inline-flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .rang:hover, .rang:focus-visible { background: var(--accent-tres-pale); }
  .entete-tableau { border-top: 0; cursor: default; font-size: 12px; color: var(--texte-doux); text-transform: uppercase; letter-spacing: 0.04em; }
  .entete-tableau:hover { background: none; }
  .cellule-offre { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .cellule-offre strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .doux { color: var(--texte-doux); font-size: 13px; }
  .logos { display: flex; gap: 4px; }
  .partage .rang { grid-template-columns: minmax(160px, 1fr) 150px; }
  .partage .rang > :nth-child(2), .partage .rang > :nth-child(3), .partage .rang > :nth-child(4), .partage .rang > :nth-child(5) { display: none; }
  .confirmation { display: flex; flex-direction: column; gap: 16px; }
  .confirmation p { margin: 0; }
  .confirmation .boutons { justify-content: flex-end; }
  .supprimer { background: var(--danger-texte); border-color: var(--danger-texte); }
  .statut { flex-direction: row; align-items: center; }
  .statut select { height: 36px; }
</style>

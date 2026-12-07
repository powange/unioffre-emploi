<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { CONTRATS, ETAPES, SOURCES, STATUTS, TELETRAVAIL, type OffreVue, type StatutOffre } from "../lib/types";
  import LogoPlateforme from "./LogoPlateforme.svelte";
  import { api, dansTauri } from "../lib/api";
  import { correspondance, niveau, profil } from "../lib/profil.svelte";
  import type { Entreprise } from "../lib/types";

  // Fiche de lecture d'une offre : tout ce qui est connu, présenté pour être lu
  // (la modification reste dans le formulaire, ouvert par « Modifier »).
  let {
    offre: o,
    position = -1,
    total = 0,
    onAller,
    onStatut,
    onModifier,
    onSuivre,
  }: {
    offre: OffreVue;
    /** Rang de l'offre dans la liste affichée (-1 si elle n'y est pas). */
    position?: number;
    total?: number;
    /** Passe à l'offre précédente (-1) ou suivante (+1) de la liste. */
    onAller?: (pas: -1 | 1) => void;
    onStatut?: (statut: StatutOffre) => void;
    onModifier: () => void;
    onSuivre: () => void;
  } = $props();

  const precedente = $derived(position > 0);
  const suivante = $derived(position >= 0 && position < total - 1);

  /** ← et → parcourent la liste, sauf pendant une saisie. */
  function touche(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, select, textarea")) return;
    if (e.key === "ArrowLeft" && precedente) onAller?.(-1);
    if (e.key === "ArrowRight" && suivante) onAller?.(1);
  }

  const d = $derived(o.details);

  const corresp = $derived(profil.rempli ? correspondance(o, profil.valeur) : null);

  // Fiche de l'entreprise au registre officiel, à la demande.
  let registre = $state<Entreprise[] | null>(null);
  let registreErreur = $state<string | null>(null);
  let registreEnCours = $state(false);
  let registrePour = $state<number | null>(null);
  $effect(() => {
    // Nouvelle offre affichée (← →) : on repart de zéro.
    if (registrePour !== o.id) {
      registre = null;
      registreErreur = null;
    }
  });
  async function chercherRegistre() {
    if (!o.employeur) return;
    registreEnCours = true;
    registreErreur = null;
    try {
      registre = await api.ficheEntreprise(o.employeur);
      registrePour = o.id;
    } catch (e) {
      registreErreur = String(e);
    } finally {
      registreEnCours = false;
    }
  }
  const plateformes = $derived(o.sources.filter((s) => s.source !== "manuelle"));

  const euros = (n: number) => `${n.toLocaleString("fr-FR")} €`;
  const salaire = $derived.by(() => {
    const s = o.salaire;
    if (!s || (s.min == null && s.max == null)) return d.salaire_texte;
    if (s.min != null && s.max != null && s.min !== s.max) return `${euros(s.min)} – ${euros(s.max)} par an`;
    return `${euros((s.min ?? s.max)!)} par an`;
  });

  /** « 2026-12-04 » ou « 2026-12-04T10:00:00Z » → « 4 décembre 2026 ». */
  function date(v: string | null): string | null {
    if (!v) return null;
    const t = new Date(v.length === 10 ? `${v}T12:00:00` : v);
    return Number.isNaN(t.getTime()) ? v : t.toLocaleDateString("fr-FR", { day: "numeric", month: "long", year: "numeric" });
  }

  /** Liste écrite en ligne (« PHP, Symfony ; SQL ») ou ligne par ligne → éléments. */
  function elements(v: string | null): string[] {
    if (!v) return [];
    const parLigne = v.split(/\n+/).map((x) => x.replace(/^[-•·*]\s*/, "").trim()).filter(Boolean);
    const morceaux = parLigne.length > 1 ? parLigne : v.split(/[;,]\s*/).map((x) => x.trim()).filter(Boolean);
    return morceaux.every((x) => x.length <= 60) ? morceaux : [];
  }

  const metier = $derived(d.metier ? (d.code_rome ? `${d.metier} (${d.code_rome})` : d.metier) : d.code_rome);
  const contrat = $derived(
    o.contrat ? (d.duree_contrat ? `${CONTRATS[o.contrat]} · ${d.duree_contrat}` : CONTRATS[o.contrat]) : d.duree_contrat,
  );

  /** Le poste en bref : seules les lignes renseignées sont affichées. */
  const poste = $derived(
    [
      ["Expérience", d.experience],
      ["Formation", d.qualification],
      ["Métier", metier],
      ["Durée du travail", d.duree_travail],
      ["Horaires", d.horaires],
      ["Salaire affiché", o.salaire && d.salaire_texte ? d.salaire_texte : null],
    ].filter((l): l is [string, string] => !!l[1]),
  );
  const dates = $derived(
    [
      ["Publiée le", date(o.publiee_le)],
      ["Mise à jour le", date(d.mise_a_jour_le)],
      ["Candidature avant le", date(d.limite_le)],
      ["Importée le", date(o.creee_le)],
      ["N° d'offre", d.numero],
    ].filter((l): l is [string, string] => !!l[1]),
  );
  const entreprise = $derived(
    [
      ["Secteur", d.employeur_secteur],
      ["Effectif", d.employeur_effectif],
    ].filter((l): l is [string, string] => !!l[1]),
  );
  const competences = $derived(elements(d.competences));
  const avantages = $derived(elements(d.avantages));
</script>

<svelte:window onkeydown={touche} />

<article class="fiche">
  {#if onAller && total > 1 && position >= 0}
    <nav class="parcours" aria-label="Parcourir les offres">
      <button class="bouton secondaire petit" disabled={!precedente} title="Offre précédente (←)" onclick={() => onAller(-1)}>‹ Précédente</button>
      <span>{position + 1} / {total}</span>
      <button class="bouton secondaire petit" disabled={!suivante} title="Offre suivante (→)" onclick={() => onAller(1)}>Suivante ›</button>
    </nav>
  {/if}
  <header class="tete">
    <div class="employeur">
      {#if o.employeur}<strong>{o.employeur}</strong>{:else}<span class="doux">Employeur non communiqué</span>{/if}
      {#if d.employeur_site}
        <button class="lien" onclick={() => openUrl(d.employeur_site!)}>Site de l'entreprise ↗</button>
      {/if}
    </div>
    <div class="faits">
      {#if o.lieu}<span class="fait"><span aria-hidden="true">📍</span>{o.lieu}</span>{/if}
      {#if contrat}<span class="fait"><span aria-hidden="true">📄</span>{contrat}</span>{/if}
      {#if o.teletravail}<span class="fait"><span aria-hidden="true">🏠</span>{TELETRAVAIL[o.teletravail]}</span>{/if}
      {#if salaire}<span class="fait"><span aria-hidden="true">💶</span>{salaire}</span>{/if}
    </div>
    <div class="etats">
      {#if onStatut}
        <label class="statut">
          <span class="doux">Statut</span>
          <select
            value={o.statut}
            style:background={STATUTS[o.statut].fond}
            style:color={STATUTS[o.statut].texte}
            onchange={(e) => onStatut(e.currentTarget.value as StatutOffre)}>
            {#each Object.entries(STATUTS) as [code, st] (code)}<option value={code}>{st.libelle}</option>{/each}
          </select>
        </label>
      {:else}
        <span class="pastille" style:background={STATUTS[o.statut].fond} style:color={STATUTS[o.statut].texte}>{STATUTS[o.statut].libelle}</span>
      {/if}
      {#if o.suivi}<span class="pastille suivie">Suivi : {ETAPES[o.suivi]}</span>{/if}
    </div>
  </header>

  <div class="actions">
    {#if d.url_candidature}
      <button class="bouton" onclick={() => openUrl(d.url_candidature!)}>Postuler ↗</button>
    {/if}
    {#each plateformes as s (s.annonce_id)}
      {#if s.url}
        <button class="bouton secondaire source" title="Ouvrir l'annonce d'origine" onclick={() => openUrl(s.url!)}>
          <LogoPlateforme source={s.source} taille={16} />Voir sur {SOURCES[s.source]} ↗
        </button>
      {/if}
    {/each}
    <span class="espace"></span>
    {#if !o.suivi}<button class="bouton secondaire" onclick={onSuivre}>Suivre</button>{/if}
    <button class="bouton secondaire" onclick={onModifier}>Modifier</button>
  </div>

  <div class="corps">
    <div class="principal">
      {#if o.description}
        <section>
          <h3>Description du poste</h3>
          <p class="texte">{o.description}</p>
        </section>
      {:else}
        <p class="doux">Pas de description enregistrée pour cette offre.</p>
      {/if}

      {#if competences.length || d.competences}
        <section>
          <h3>Compétences demandées</h3>
          {#if competences.length}
            <ul class="etiquettes">{#each competences as c (c)}<li>{c}</li>{/each}</ul>
          {:else}
            <p class="texte">{d.competences}</p>
          {/if}
        </section>
      {/if}

      {#if avantages.length || d.avantages}
        <section>
          <h3>Avantages</h3>
          {#if avantages.length}
            <ul class="etiquettes avantages">{#each avantages as a (a)}<li>{a}</li>{/each}</ul>
          {:else}
            <p class="texte">{d.avantages}</p>
          {/if}
        </section>
      {/if}

      {#if d.employeur_description || entreprise.length}
        <section>
          <h3>L'entreprise{o.employeur ? ` : ${o.employeur}` : ""}</h3>
          {#if entreprise.length}
            <dl class="grille">
              {#each entreprise as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
            </dl>
          {/if}
          {#if d.employeur_description}<p class="texte">{d.employeur_description}</p>{/if}
        </section>
      {/if}

      {#if o.note}
        <section class="note">
          <h3>Ma note</h3>
          <p class="texte">{o.note}</p>
        </section>
      {/if}
    </div>

    <aside class="cote">
      {#if corresp && corresp.score !== null}
        <section class="encadre">
          <h3>Correspondance avec votre profil <span class="score {niveau(corresp.score)}">{corresp.score} %</span></h3>
          <ul class="criteres">
            {#each corresp.criteres as c (c.libelle)}
              <li class:ok={c.ok === true} class:ko={c.ok === false}>{c.ok === true ? "✓" : c.ok === false ? "✗" : "?"} {c.libelle}</li>
            {/each}
          </ul>
          {#if corresp.trouves.length}<p class="mots">Trouvés : {corresp.trouves.join(", ")}</p>{/if}
          {#if corresp.manquants.length}<p class="mots doux">Absents : {corresp.manquants.join(", ")}</p>{/if}
        </section>
      {/if}
      {#if poste.length}
        <section class="encadre">
          <h3>Le poste en bref</h3>
          <dl>
            {#each poste as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
          </dl>
        </section>
      {/if}
      {#if dates.length}
        <section class="encadre">
          <h3>Dates</h3>
          <dl>
            {#each dates as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
          </dl>
        </section>
      {/if}
      {#if plateformes.length}
        <section class="encadre">
          <h3>{plateformes.length > 1 ? `Publiée sur ${plateformes.length} plateformes` : "Importée depuis"}</h3>
          <ul class="plateformes">
            {#each plateformes as s (s.annonce_id)}
              <li>
                <LogoPlateforme source={s.source} taille={16} />
                {#if s.url}
                  <button class="lien" onclick={() => openUrl(s.url!)}>{SOURCES[s.source]} ↗</button>
                {:else}
                  {SOURCES[s.source]}
                {/if}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      {#if o.employeur && dansTauri}
        <section class="encadre">
          <h3>Registre des entreprises</h3>
          {#if registre === null}
            <button class="lien" disabled={registreEnCours} onclick={chercherRegistre}>
              {registreEnCours ? "Recherche…" : `Chercher « ${o.employeur} »`}
            </button>
            <p class="mots doux">SIREN, siège, activité et effectif, d'après la base officielle de l'État.</p>
          {:else if registre.length === 0}
            <p class="mots doux">Aucune entreprise trouvée sous ce nom (cabinet de recrutement ou nom commercial ?).</p>
          {:else}
            <ul class="registre">
              {#each registre.slice(0, 3) as e (e.siren)}
                <li>
                  <button class="lien" onclick={() => openUrl(`https://annuaire-entreprises.data.gouv.fr/entreprise/${e.siren}`)}>{e.nom} ↗</button>
                  <span class="doux">{[e.adresse, e.tranche_effectif, e.code_naf && `APE ${e.code_naf}`].filter(Boolean).join(" · ")}</span>
                </li>
              {/each}
            </ul>
          {/if}
          {#if registreErreur}<p class="mots ko">{registreErreur}</p>{/if}
        </section>
      {/if}
    </aside>
  </div>
</article>

<style>
  .score { margin-left: 6px; padding: 2px 8px; border-radius: 999px; font-size: 12px; }
  .score.fort { background: var(--succes-fond); color: var(--succes-texte); }
  .score.moyen { background: var(--alerte-fond); color: var(--alerte-texte); }
  .score.faible { background: var(--neutre-pale); color: var(--texte-doux); }
  .criteres { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .criteres .ok { color: var(--succes-texte); }
  .criteres .ko, .ko { color: var(--danger-texte); }
  .mots { margin: 6px 0 0; font-size: 12px; }
  .registre { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; font-size: 13px; }
  .registre li { display: flex; flex-direction: column; gap: 2px; align-items: flex-start; }
  .fiche { display: flex; flex-direction: column; gap: 18px; }
  .tete { display: flex; flex-direction: column; gap: 10px; }
  .employeur { display: flex; align-items: baseline; gap: 12px; flex-wrap: wrap; font-size: 17px; }
  .faits { display: flex; flex-wrap: wrap; gap: 8px; }
  .fait {
    display: inline-flex; align-items: center; gap: 6px; padding: 5px 12px; border-radius: 999px;
    background: var(--neutre-pale); color: var(--texte); font-size: 14px;
  }
  .etats { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .statut { display: inline-flex; align-items: center; gap: 8px; font-size: 13px; }
  .statut select { height: 30px; border-radius: 999px; border: 0; padding: 0 10px; font: inherit; font-weight: 600; cursor: pointer; }
  .parcours { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin-top: -8px; font-size: 13px; color: var(--texte-doux); }
  .petit { height: 30px; padding: 0 10px; font-size: 13px; }
  .suivie { background: var(--violet-fond); color: var(--violet-texte); }
  .actions {
    display: flex; flex-wrap: wrap; gap: 8px; align-items: center;
    padding: 12px 0; border-top: 1px solid var(--bordure); border-bottom: 1px solid var(--bordure);
  }
  .actions .bouton { height: 36px; }
  .source { display: inline-flex; align-items: center; gap: 6px; }
  .espace { flex: 1; }
  .corps { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 24px; align-items: start; }
  @media (max-width: 820px) { .corps { grid-template-columns: 1fr; } }
  .principal { display: flex; flex-direction: column; gap: 22px; min-width: 0; }
  .cote { display: flex; flex-direction: column; gap: 12px; }
  h3 { margin: 0 0 8px; font-size: 15px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--texte-doux); }
  .texte { margin: 0; white-space: pre-line; line-height: 1.6; font-size: 15px; max-width: 72ch; overflow-wrap: anywhere; }
  .doux { color: var(--texte-doux); }
  .etiquettes { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 6px; }
  .etiquettes li { padding: 4px 10px; border-radius: 6px; background: var(--accent-pale); color: var(--accent-fonce); font-size: 14px; }
  .avantages li { background: var(--succes-fond); color: var(--succes-texte); }
  .encadre { padding: 14px 16px; border-radius: var(--rayon); background: var(--accent-tres-pale); border: 1px solid var(--bordure); }
  .encadre h3 { font-size: 13px; }
  dl { margin: 0; display: flex; flex-direction: column; gap: 8px; }
  dt { font-size: 12px; color: var(--texte-doux); }
  dd { margin: 0; font-size: 14px; font-weight: 500; overflow-wrap: anywhere; }
  .grille { display: grid; grid-template-columns: max-content 1fr; gap: 6px 16px; margin-bottom: 10px; }
  .grille dt { font-size: 14px; }
  .plateformes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .plateformes li { display: flex; align-items: center; gap: 8px; font-size: 14px; }
  .lien {
    border: 0; background: none; padding: 0; cursor: pointer; font: inherit; font-size: 14px;
    color: var(--accent-fonce); text-decoration: underline;
  }
  .note { padding: 12px 16px; border-radius: var(--rayon); background: var(--alerte-fond); color: var(--alerte-texte); }
  .note h3 { color: inherit; }
</style>

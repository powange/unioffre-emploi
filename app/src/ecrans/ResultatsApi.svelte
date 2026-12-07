<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api } from "../lib/api";
  import { navigateur } from "../lib/navigateur.svelte";
  import { CONTRATS, SOURCES, type ResultatService, type ServiceApi, type Trouvee } from "../lib/types";
  import LogoPlateforme from "./LogoPlateforme.svelte";

  let { resultats, onOuvrirReglages }: { resultats: ResultatService[]; onOuvrirReglages?: () => void } = $props();

  const NOMS: Record<ServiceApi, string> = { france_travail: "France Travail", adzuna: "Adzuna", jooble: "Jooble" };

  /** Toutes les annonces, les plus récentes d'abord. */
  const annonces = $derived(
    resultats
      .flatMap((r) => r.annonces)
      .sort((a, b) => (b.annonce.publiee_le ?? "").localeCompare(a.annonce.publiee_le ?? "")),
  );
  const configures = $derived(resultats.filter((r) => r.configure));
  let etats = $state<Record<string, "encours" | "ajoutee" | "deja" | string>>({});

  const cle = (t: Trouvee) => `${t.annonce.source}:${t.annonce.id_source}`;

  async function importer(t: Trouvee) {
    const k = cle(t);
    etats[k] = "encours";
    try {
      const r = await api.importer(t.annonce);
      etats[k] = r.deja_importee ? "deja" : "ajoutee";
      navigateur.imports++;
    } catch (e) {
      etats[k] = `Erreur : ${e}`;
    }
  }

  function bilan(r: ResultatService): string {
    if (r.erreur) return `${NOMS[r.service]} : erreur`;
    const n = r.annonces.length;
    const sur = r.total && r.total > n ? ` sur ${r.total}` : "";
    return `${NOMS[r.service]} : ${n} offre${n > 1 ? "s" : ""}${sur}`;
  }

  function date(d: string | null): string {
    if (!d) return "";
    const jours = Math.round((Date.now() - new Date(`${d}T12:00:00`).getTime()) / 86_400_000);
    if (jours <= 0) return "aujourd'hui";
    if (jours === 1) return "hier";
    return `il y a ${jours} j`;
  }
</script>

<div class="resultats">
  {#if configures.length === 0}
    <p class="note">
      Aucune clé d'API n'est renseignée. Ajoutez celles de France Travail, Adzuna ou Jooble dans
      <button class="bouton lien" onclick={onOuvrirReglages}>Réglages › Clés d'API</button> pour voir les offres ici.
    </p>
  {:else}
    <p class="bilan">
      {#each configures as r, i (r.service)}{i > 0 ? " · " : ""}<span class:ko={r.erreur}>{bilan(r)}</span>{/each}
    </p>
    {#each configures.filter((r) => r.erreur) as r (r.service)}
      <p class="erreur" role="alert">{NOMS[r.service]} : {r.erreur}</p>
    {/each}
  {/if}

  {#if annonces.length}
    <ul>
      {#each annonces as t (cle(t))}
        {@const a = t.annonce}
        {@const e = etats[cle(t)]}
        <li>
          <div class="infos">
            <span class="titre">{a.intitule}</span>
            <span class="sous">
              {[a.employeur_nom, a.lieu, a.contrat && CONTRATS[a.contrat], date(a.publiee_le)].filter(Boolean).join(" · ")}
            </span>
            {#if a.description}<span class="extrait">{a.description.slice(0, 220)}{a.description.length > 220 ? "…" : ""}</span>{/if}
          </div>
          <div class="actions">
            {#if a.source}<span class="source" title={SOURCES[a.source]}><LogoPlateforme source={a.source} />{SOURCES[a.source]}</span>{/if}
            {#if a.url}<button class="bouton lien" onclick={() => openUrl(a.url!)}>Voir ↗</button>{/if}
            {#if e === "ajoutee"}<span class="ok">Ajoutée</span>
            {:else if e === "deja" || (t.offre_id !== null && !e)}<span class="ok">Dans mes offres</span>
            {:else}
              <button class="bouton secondaire" disabled={e === "encours"} onclick={() => importer(t)}>＋ Importer</button>
            {/if}
            {#if e && e.startsWith("Erreur")}<span class="ko">{e}</span>{/if}
          </div>
        </li>
      {/each}
    </ul>
  {:else if configures.length && !configures.some((r) => r.erreur)}
    <p class="doux">Aucune offre ne correspond dans les API.</p>
  {/if}
</div>

<style>
  .resultats { display: flex; flex-direction: column; gap: 10px; }
  .bilan, .doux, .erreur { margin: 0; font-size: 13px; color: var(--texte-doux); }
  .erreur, .ko { color: var(--danger-texte); }
  .note { margin: 0; font-size: 13px; padding: 8px 12px; border-radius: 8px; background: var(--alerte-fond); color: var(--alerte-texte); }
  .note .bouton { height: auto; padding: 0; color: inherit; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  li { display: flex; gap: 16px; justify-content: space-between; align-items: center; padding: 12px 0; border-top: 1px solid var(--bordure); }
  .infos { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .titre { font-weight: 600; }
  .sous { font-size: 13px; color: var(--texte-2); }
  .extrait { font-size: 12px; color: var(--texte-doux); }
  .actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; flex-wrap: wrap; justify-content: flex-end; }
  .source { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-doux); }
  .ok { font-size: 13px; font-weight: 600; color: var(--succes-texte); }
</style>

<script lang="ts">
  import { onMount } from "svelte";
  import { api, dansTauri } from "../lib/api";
  import { SOURCES, type Bilan, type Source } from "../lib/types";

  let b = $state<Bilan | null>(null);
  onMount(async () => {
    if (dansTauri) b = await api.bilan().catch(() => null);
  });

  const taux = $derived(b && b.envoyees ? Math.round((100 * b.reponses) / b.envoyees) : null);
  const max = $derived(b ? Math.max(1, ...b.par_semaine.map(([, n]) => n)) : 1);
  const semaine = (d: string) => new Date(`${d}T12:00:00`).toLocaleDateString("fr-FR", { day: "numeric", month: "short" });
  const nomSource = (s: string) => SOURCES[s as Source] ?? s;
</script>

{#if b && b.envoyees > 0}
  <section class="bilan">
    <h2>Bilan</h2>
    <div class="tuiles">
      <div class="tuile"><strong>{b.envoyees}</strong><span>candidature{b.envoyees > 1 ? "s" : ""} envoyée{b.envoyees > 1 ? "s" : ""} ({b.envoyees_30j} sur 30 jours)</span></div>
      <div class="tuile"><strong>{taux} %</strong><span>de réponses ({b.reponses})</span></div>
      <div class="tuile"><strong>{b.entretiens}</strong><span>entretien{b.entretiens > 1 ? "s" : ""} obtenu{b.entretiens > 1 ? "s" : ""}{#if b.offres_recues}{" · "}{b.offres_recues} offre{b.offres_recues > 1 ? "s" : ""} reçue{b.offres_recues > 1 ? "s" : ""}{/if}</span></div>
    </div>
    <div class="deux">
      <figure class="carte">
        <figcaption>Candidatures envoyées par semaine</figcaption>
        <div class="barres" role="img" aria-label={b.par_semaine.map(([d, n]) => `semaine du ${semaine(d)} : ${n}`).join(", ")}>
          {#each b.par_semaine as [d, n] (d)}
            <div class="colonne" title={`Semaine du ${semaine(d)} : ${n} candidature${n > 1 ? "s" : ""}`}>
              <span class="valeur">{n || ""}</span>
              <span class="barre" style:height={`${(100 * n) / max}%`}></span>
              <span class="axe">{semaine(d)}</span>
            </div>
          {/each}
        </div>
      </figure>
      <figure class="carte">
        <figcaption>Par plateforme d'origine</figcaption>
        <table>
          <thead><tr><th>Plateforme</th><th>Envoyées</th><th>Entretiens</th></tr></thead>
          <tbody>
            {#each b.par_source as [s, n, e] (s)}
              <tr><td>{nomSource(s)}</td><td>{n}</td><td>{e}</td></tr>
            {/each}
          </tbody>
        </table>
      </figure>
    </div>
  </section>
{/if}

<style>
  .bilan { display: flex; flex-direction: column; gap: 10px; }
  h2 { margin: 0; font-size: 16px; }
  .tuiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px; }
  .tuile { display: flex; flex-direction: column; gap: 2px; padding: 14px 16px; background: var(--surface); border: 1px solid var(--bordure); border-radius: 12px; }
  .tuile strong { font-size: 22px; }
  .tuile span { font-size: 13px; color: var(--texte-2); }
  .deux { display: grid; grid-template-columns: 3fr 2fr; gap: 12px; }
  figure { margin: 0; display: flex; flex-direction: column; gap: 10px; padding: 16px; }
  figcaption { font-weight: 600; font-size: 14px; }
  .barres { display: flex; align-items: stretch; gap: 8px; height: 140px; border-bottom: 1px solid var(--bordure); padding-bottom: 0; }
  .colonne { flex: 1; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 4px; position: relative; padding-bottom: 20px; }
  .colonne:hover .barre { opacity: .8; }
  .barre { width: 60%; max-width: 28px; min-height: 0; background: var(--accent); border-radius: 4px 4px 0 0; }
  .valeur { font-size: 12px; color: var(--texte-2); }
  .axe { position: absolute; bottom: 0; font-size: 11px; color: var(--texte-doux); white-space: nowrap; }
  table { border-collapse: collapse; font-size: 13px; }
  th, td { text-align: left; padding: 6px 8px; border-bottom: 1px solid var(--bordure); }
  th { color: var(--texte-doux); font-weight: 600; font-size: 12px; }
  td + td, th + th { text-align: right; }
  @media (max-width: 900px) { .deux { grid-template-columns: 1fr; } }
</style>

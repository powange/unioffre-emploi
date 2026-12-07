<script lang="ts">
  import { onMount } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, dansTauri } from "../lib/api";
  import type { EtatService, ServiceApi } from "../lib/types";

  const INFOS: Record<ServiceApi, { nom: string; lien: string; libelleLien: string; etapes: string[] }> = {
    france_travail: {
      nom: "France Travail",
      lien: "https://francetravail.io/inscription",
      libelleLien: "Créer un compte sur francetravail.io",
      etapes: [
        "Créez un compte (gratuit) sur francetravail.io, puis connectez-vous.",
        "Dans « Mon espace », créez une application (nom : Unioffre Emploi, usage personnel).",
        "Abonnez l'application à l'API « Offres d'emploi v2 ».",
        "Copiez l'identifiant client et la clé secrète de l'application ci-dessous.",
      ],
    },
    adzuna: {
      nom: "Adzuna",
      lien: "https://developer.adzuna.com/signup",
      libelleLien: "Créer un compte développeur Adzuna",
      etapes: [
        "Inscrivez-vous sur developer.adzuna.com (usage : recherche d'emploi personnelle).",
        "Dans le tableau de bord, ouvrez « API Access Details ».",
        "Copiez l'Application ID et l'Application Key ci-dessous.",
      ],
    },
    jooble: {
      nom: "Jooble",
      lien: "https://fr.jooble.org/api/about",
      libelleLien: "Demander une clé sur fr.jooble.org",
      etapes: [
        "Remplissez le formulaire sur fr.jooble.org (la clé est liée au pays : passez bien par le site français).",
        "La clé arrive par e-mail ; collez-la ci-dessous.",
      ],
    },
  };

  let etats = $state<EtatService[]>([]);
  let saisies = $state<Record<string, string>>({});
  let messages = $state<Partial<Record<ServiceApi, { ok: boolean; texte: string }>>>({});
  let occupe = $state<ServiceApi | null>(null);
  let erreur = $state<string | null>(null);

  async function charger() {
    try {
      etats = await api.etatCles();
    } catch (e) {
      erreur = String(e);
    }
  }
  onMount(() => {
    if (dansTauri) void charger();
  });

  const cle = (s: ServiceApi, champ: string) => `${s}.${champ}`;

  async function enregistrer(e: EtatService) {
    occupe = e.service;
    messages[e.service] = undefined;
    try {
      for (const c of e.champs) {
        const v = saisies[cle(e.service, c.champ)];
        if (v !== undefined && v.trim()) await api.enregistrerCle(e.service, c.champ, v);
      }
      for (const c of e.champs) saisies[cle(e.service, c.champ)] = "";
      await charger();
      const complet = etats.find((x) => x.service === e.service)?.complet;
      if (complet) await tester(e.service);
    } catch (err) {
      messages[e.service] = { ok: false, texte: String(err) };
    } finally {
      occupe = null;
    }
  }

  async function tester(s: ServiceApi) {
    occupe = s;
    try {
      messages[s] = { ok: true, texte: await api.testerCle(s) };
    } catch (err) {
      messages[s] = { ok: false, texte: String(err) };
    } finally {
      occupe = null;
    }
  }

  async function effacer(e: EtatService) {
    occupe = e.service;
    try {
      for (const c of e.champs) await api.enregistrerCle(e.service, c.champ, "");
      messages[e.service] = { ok: true, texte: "Clés supprimées." };
      await charger();
    } catch (err) {
      messages[e.service] = { ok: false, texte: String(err) };
    } finally {
      occupe = null;
    }
  }
</script>

<section class="carte bloc">
  <h2>Clés d'API</h2>
  <p class="doux">
    Ces services donnent accès à leurs offres par une API officielle, avec une clé gratuite à votre nom. Les clés sont
    rangées dans le Gestionnaire d'identifiants de Windows, jamais dans un fichier.
  </p>
  {#if erreur}<p role="alert">Erreur : {erreur}</p>{/if}
  {#each etats as e (e.service)}
    {@const info = INFOS[e.service]}
    <div class="service">
      <div class="titre">
        <h3>{info.nom}</h3>
        <span class="pastille" class:ok={e.complet}>{e.complet ? "Configuré" : "Non configuré"}</span>
      </div>
      <details>
        <summary>Comment obtenir la clé</summary>
        <ol>{#each info.etapes as etape (etape)}<li>{etape}</li>{/each}</ol>
        <button class="bouton lien" onclick={() => openUrl(info.lien)}>{info.libelleLien} ↗</button>
      </details>
      <div class="champs">
        {#each e.champs as c (c.champ)}
          <label class="champ">
            {c.libelle}
            <input
              type="password"
              autocomplete="off"
              spellcheck="false"
              placeholder={c.apercu ? `${c.apercu} (enregistré)` : "à coller ici"}
              bind:value={saisies[cle(e.service, c.champ)]}
            />
          </label>
        {/each}
      </div>
      <div class="actions">
        <button class="bouton" disabled={occupe !== null} onclick={() => enregistrer(e)}>Enregistrer</button>
        <button class="bouton secondaire" disabled={occupe !== null || !e.complet} onclick={() => tester(e.service)}>
          {occupe === e.service ? "Test…" : "Tester"}
        </button>
        {#if e.champs.some((c) => c.apercu)}
          <button class="bouton secondaire" disabled={occupe !== null} onclick={() => effacer(e)}>Supprimer</button>
        {/if}
      </div>
      {#if messages[e.service]}
        <p class="message" class:echec={!messages[e.service]!.ok} role="status">{messages[e.service]!.texte}</p>
      {/if}
    </div>
  {/each}
</section>

<style>
  .bloc { display: flex; flex-direction: column; gap: 12px; }
  .bloc p { margin: 0; }
  .doux { color: var(--texte-doux); }
  .service { border-top: 1px solid var(--bordure); padding-top: 12px; display: flex; flex-direction: column; gap: 10px; }
  .titre { display: flex; align-items: center; gap: 12px; }
  .titre h3 { margin: 0; font-size: 16px; }
  .pastille.ok { background: var(--succes-fond); color: var(--succes-texte); }
  details summary { cursor: pointer; color: var(--accent-fonce); font-weight: 600; }
  details ol { margin: 8px 0; padding-left: 20px; color: var(--texte-2); }
  .champs { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .message { color: var(--succes-texte); }
  .message.echec { color: var(--danger-texte); }
</style>

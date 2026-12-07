<script module lang="ts">
  import { api, dansTauri } from "../lib/api";
  import type { Source } from "../lib/types";

  // Un seul téléchargement par plateforme et par session (l'appli garde aussi un cache disque).
  const logos = new Map<Source, Promise<string | null>>();

  function logo(source: Source): Promise<string | null> {
    if (!dansTauri) return Promise.resolve(null);
    let p = logos.get(source);
    if (!p) {
      p = api.logoPlateforme(source).catch(() => null);
      logos.set(source, p);
    }
    return p;
  }
</script>

<script lang="ts">
  import { SOURCES } from "../lib/types";

  let { source, taille = 18 }: { source: Source; taille?: number } = $props();

  let image = $state<string | null>(null);
  let illisible = $state(false);

  $effect(() => {
    const s = source;
    image = null;
    illisible = false;
    void logo(s).then((l) => {
      if (s === source) image = l;
    });
  });
</script>

{#if image && !illisible}
  <img class="logo" src={image} alt="" width={taille} height={taille} onerror={() => (illisible = true)} />
{:else}
  <span class="logo initiale" style:width="{taille}px" style:height="{taille}px" style:font-size="{Math.round(taille * 0.6)}px" aria-hidden="true">
    {SOURCES[source].charAt(0)}
  </span>
{/if}

<style>
  .logo { flex: 0 0 auto; border-radius: 4px; object-fit: contain; vertical-align: middle; }
  img.logo { background: #fff; }
  .initiale {
    display: inline-flex; align-items: center; justify-content: center; font-weight: 700;
    background: var(--accent-pale); color: var(--accent-fonce);
  }
</style>

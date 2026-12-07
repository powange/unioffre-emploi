// Script ajouté par Unioffre Emploi aux pages des plateformes ouvertes dans
// le panneau de recherche. Il pose un bouton « Importer » sur chaque offre
// affichée ; un clic de l'utilisateur envoie à l'appli ce qui est déjà à
// l'écran (lien, titre, texte visible, JSON-LD de la page). Il ne parcourt
// rien de lui-même, ne charge aucune page et ne clique sur rien.
(() => {
  if (window.top !== window || window.__unioffre) return;

  const ENVOI = "https://unioffre-import.invalid/importer?d=";
  const TEXTE_MAX = 40000;
  const MOTIFS = [
    /^https:\/\/([a-z]+\.)?linkedin\.com\/jobs\/view\/\d+/,
    /^https:\/\/www\.hellowork\.com\/[a-z-]+\/emplois\/\d+\.html/,
    /^https:\/\/www\.welcometothejungle\.com\/[a-z]{2}\/companies\/[^/]+\/jobs\/[^/?#]+/,
    /^https:\/\/candidat\.francetravail\.fr\/offres\/recherche\/detail\/[A-Za-z0-9]+/,
  ];
  const lienOffre = (href) => {
    try {
      const u = new URL(href, location.href);
      const propre = u.origin + u.pathname;
      return MOTIFS.some((m) => m.test(propre)) ? propre : null;
    } catch {
      return null;
    }
  };
  /** Offre sélectionnée sur une page de résultats LinkedIn (panneau de droite). */
  const offreCourante = () => {
    const id = new URL(location.href).searchParams.get("currentJobId");
    if (location.hostname.endsWith("linkedin.com") && id && /^\d+$/.test(id)) {
      return `https://www.linkedin.com/jobs/view/${id}/`;
    }
    return lienOffre(location.href);
  };

  const nbLiensOffre = (el) => new Set([...el.querySelectorAll("a[href]")].map((a) => lienOffre(a.href)).filter(Boolean)).size;
  const sansBarre = (u) => u.replace(/\/+$/, "");
  const propre = (t) => (t || "").replace(/[ \t ]+/g, " ").replace(/\n\s*\n+/g, "\n").trim();
  /** Texte visible sans les libellés de nos propres boutons. */
  const sansBoutons = (t) => propre(t).split("\n")
    .filter((l) => !/^(＋ Importer|Import…|✓ Importée|✓ Déjà importée|✓ Offre complétée|✓ Ajoutée à l'offre|À vérifier dans l'appli|Échec – réessayer)/.test(l.trim()))
    .join("\n");
  const boutons = new Map();
  let compteur = 0;

  function base64url(texte) {
    const octets = new TextEncoder().encode(texte);
    let bin = "";
    for (let i = 0; i < octets.length; i += 8192) {
      bin += String.fromCharCode.apply(null, octets.subarray(i, i + 8192));
    }
    return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  }

  function envoyer(donnees, bouton) {
    const cle = `b${++compteur}`;
    if (bouton) {
      boutons.set(cle, bouton);
      bouton.dataset.etat = "envoi";
      bouton.textContent = "Import…";
    }
    const b64 = base64url(JSON.stringify({ ...donnees, cle }));
    // Navigation interceptée et annulée par l'appli : la page ne change pas.
    location.assign(ENVOI + b64);
  }

  /** Appelé par l'appli pour afficher le résultat sur le bouton. */
  function etat(cle, resultat, message) {
    const b = boutons.get(cle);
    if (!b) return;
    const libelle = { ok: "✓ Importée", doublon: "✓ Déjà importée", completee: "✓ Offre complétée", ajoutee: "✓ Ajoutée à l'offre", verifier: "À vérifier dans l'appli", erreur: "Échec – réessayer" }[resultat] || resultat;
    // Les autres boutons de la même offre (carte de la liste, bouton flottant) suivent.
    const memes = ["ok", "doublon", "completee", "ajoutee"].includes(resultat) && b.dataset.url
      ? [...document.querySelectorAll(".unioffre-bouton")].filter((x) => x.dataset.url && sansBarre(x.dataset.url) === sansBarre(b.dataset.url))
      : [];
    for (const x of new Set([b, ...memes])) {
      x.dataset.etat = resultat;
      x.textContent = x === b || resultat !== "completee" ? libelle : "✓ Importée";
      x.title = message || "";
    }
  }

  const STYLE = `
    .unioffre-bouton { all: initial; box-sizing: border-box; display: inline-flex; align-items: center; gap: 4px;
      font: 600 12px/1 "Segoe UI", system-ui, sans-serif; color: #fff; background: #1F5BD6; border-radius: 999px;
      padding: 6px 10px; margin: 6px 0; cursor: pointer; white-space: nowrap; box-shadow: 0 1px 3px rgba(0,0,0,.25);
      position: relative; z-index: 2147483000; }
    .unioffre-bouton:hover { background: #1747a8; }
    .unioffre-bouton[data-etat="ok"], .unioffre-bouton[data-etat="doublon"], .unioffre-bouton[data-etat="completee"], .unioffre-bouton[data-etat="ajoutee"] { background: #1c7c4a; }
    .unioffre-bouton[data-etat="verifier"] { background: #9a6700; }
    .unioffre-bouton[data-etat="erreur"] { background: #b42318; }
    .unioffre-flottant { position: fixed; right: 20px; bottom: 20px; padding: 12px 18px; font-size: 14px; margin: 0; }
  `;

  function bouton(libelle, auClic) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "unioffre-bouton";
    b.textContent = libelle;
    for (const evt of ["mousedown", "mouseup", "pointerdown", "pointerup"]) {
      b.addEventListener(evt, (e) => e.stopPropagation(), true);
    }
    b.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      auClic(b);
    }, true);
    return b;
  }

  /** Bloc de la carte de résultat qui contient le lien : le plus grand
   *  ancêtre qui reste court (une carte, pas toute la liste). */
  function carteDe(a) {
    const CARTE = "li, article, [data-job-id], [data-occludable-job-id]";
    const proche = a.closest(CARTE);
    if (proche && nbLiensOffre(proche) <= 1) return proche;
    // Sinon : le plus grand ancêtre qui ne contient que cette offre.
    let carte = a;
    while (carte.parentElement && carte.parentElement !== document.body && nbLiensOffre(carte.parentElement) <= 1) {
      carte = carte.parentElement;
    }
    return carte === a ? a.parentElement : carte;
  }

  /** Ajoute un bouton à chaque carte d'offre des listes de résultats. */
  function poserBoutonsCartes() {
    const courante = offreCourante();
    for (const a of document.querySelectorAll("a[href]")) {
      if (a.dataset.unioffre) continue;
      const lien = lienOffre(a.href);
      if (!lien) continue;
      a.dataset.unioffre = "1";
      if (courante && sansBarre(lien) === sansBarre(courante)) continue; // offre affichée : bouton flottant
      const carte = carteDe(a);
      if (!carte || carte.querySelector(".unioffre-bouton")) continue;
      // Le lien couvre parfois toute la carte : on prend son titre (h2/h3…), sinon sa première ligne.
      const h = a.querySelector("h1, h2, h3, h4, [class*='title' i]") || carte.querySelector("h2, h3, h4");
      const titre = propre(h && h.innerText).split("\n")[0] || propre(a.innerText).split("\n")[0] || propre(a.getAttribute("aria-label"));
      const b = bouton("＋ Importer", (b) =>
        envoyer({ url: lien, titre, texte: sansBoutons(carte.innerText).slice(0, 4000), jsonld: [], carte: true }, b));
      b.dataset.url = lien;
      a.insertAdjacentElement("afterend", b);
    }
    // LinkedIn connecté : cartes sans lien d'offre, mais avec leur numéro.
    if (location.hostname.endsWith("linkedin.com")) {
      for (const carte of document.querySelectorAll("[data-occludable-job-id], [data-job-id]")) {
        const id = carte.getAttribute("data-occludable-job-id") || carte.getAttribute("data-job-id");
        if (!/^\d+$/.test(id || "") || carte.querySelector(".unioffre-bouton") || carte.parentElement.closest("[data-occludable-job-id], [data-job-id]")) continue;
        const lien = `https://www.linkedin.com/jobs/view/${id}/`;
        if (courante && sansBarre(lien) === sansBarre(courante)) continue;
        const texte = sansBoutons(carte.innerText);
        if (!texte) continue; // carte pas encore affichée (chargement différé)
        const titre = texte.split("\n")[0];
        const b = bouton("＋ Importer", (b) =>
          envoyer({ url: lien, titre, texte: sansBoutons(carte.innerText).slice(0, 4000), jsonld: [], carte: true }, b));
        b.dataset.url = lien;
        carte.appendChild(b);
      }
    }
  }

  const LINKEDIN = ".jobs-search__job-details, .job-view-layout, .jobs-details";

  /** Titre de l'offre affichée : le titre (h1/h2) repris par le titre de l'onglet, sinon le premier h1. */
  function titreElement() {
    const onglet = document.title.toLowerCase();
    const titres = [...document.querySelectorAll("h1, h2")].filter((h) => propre(h.innerText).length > 3);
    const repris = titres.filter((h) => onglet.includes(propre(h.innerText).toLowerCase()));
    // Le titre de la carte dans la liste peut aussi correspondre : on préfère celui du détail.
    return repris.find((h) => !h.closest("a[href], li")) || repris[0] || document.querySelector("h1");
  }


  /** Zone de l'offre affichée : le plus grand bloc autour de son titre qui ne
   *  contient pas la liste des résultats (volet de détail, page d'offre). */
  /** Bloc qui affiche le numéro de l'offre (« Offre n° 217FWLM ») et un titre :
   *  c'est le volet de détail, même quand la liste reste visible à côté. */
  function zoneParNumero() {
    const url = offreCourante();
    const id = url && sansBarre(url).split("/").pop();
    if (!id || id.length < 5) return null;
    const marcheur = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = marcheur.nextNode(); n; n = marcheur.nextNode()) {
      if (!n.nodeValue.includes(id) || n.parentElement.closest("a[href], script, style")) continue;
      let zone = n.parentElement;
      while (zone.parentElement && zone.parentElement !== document.body && !zone.querySelector("h1, h2")) {
        zone = zone.parentElement;
      }
      while (zone.parentElement && zone.parentElement !== document.body && nbLiensOffre(zone.parentElement) <= 1) {
        zone = zone.parentElement;
      }
      if (zone.querySelector("h1, h2") && nbLiensOffre(zone) <= 1) return zone;
    }
    return null;
  }

  /** Volet rendu dans un composant à racine fantôme ouverte (shadow DOM), comme
   *  le détail des offres France Travail : invisible pour querySelector et
   *  innerText de la page, on le lit dans le composant qui affiche le numéro. */
  function zoneOmbre() {
    const url = offreCourante();
    const id = url && sansBarre(url).split("/").pop();
    if (!id || id.length < 5) return null;
    for (const hote of document.querySelectorAll("*")) {
      const racine = hote.shadowRoot;
      if (!racine) continue;
      const texte = [...racine.children]
        .filter((c) => !/^(STYLE|SCRIPT|LINK|TEMPLATE)$/.test(c.tagName))
        .map((c) => c.innerText || "")
        .join("\n");
      const titre = racine.querySelector("h1, h2, h3");
      if (titre && texte.includes(id)) return { titre: propre(titre.innerText), texte };
    }
    return null;
  }

  const RE_APROPOS = /^(À propos de l[’']offre d[’']emploi|About the job)$/i;
  const RE_POSTULER = /^(Postuler|Candidature simplifiée|Apply|Easy Apply)\b/i;
  const RE_FIN_LINKEDIN = /^(Accéder aux données|À propos de l[’']entreprise|About the company|Plus d[’']offres|More jobs|Offres d[’']emploi similaires|Similar jobs|Les recherches d[’']emploi|Rechercher plus rapidement)/i;

  /** Plus petit bloc qui contient a et b. */
  function ancetreCommun(a, b) {
    const chaine = new Set();
    for (let x = a; x; x = x.parentElement) chaine.add(x);
    for (let y = b; y; y = y.parentElement) if (chaine.has(y)) return y;
    return null;
  }

  /** Volet de détail LinkedIn, repéré par son contenu (les classes changent
   *  sans prévenir) : le bloc qui contient à la fois le bouton « Postuler » et
   *  la rubrique « À propos de l'offre d'emploi ». */
  function voletLinkedIn() {
    if (!location.hostname.endsWith("linkedin.com")) return null;
    let apropos = null;
    const marcheur = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = marcheur.nextNode(); n; n = marcheur.nextNode()) {
      if (RE_APROPOS.test(n.nodeValue.trim())) {
        apropos = n.parentElement;
        break;
      }
    }
    const postuler = [...document.querySelectorAll("button, a[href]")]
      .filter((b) => !b.classList.contains("unioffre-bouton") && RE_POSTULER.test(propre(b.innerText)) && b.getClientRects().length)
      .find((b) => !b.closest("li"));
    const volet = apropos && postuler ? ancetreCommun(apropos, postuler) : null;
    if (volet && volet !== document.body && volet !== document.documentElement) return { volet, postuler };
    const ancien = document.querySelector(LINKEDIN);
    return ancien ? { volet: ancien, postuler } : null;
  }

  /** Titre du volet : le plus grand texte situé avant le bouton « Postuler ». */
  function titreVolet(volet, postuler) {
    let meilleur = null;
    let taille = 0;
    for (const el of volet.querySelectorAll("h1, h2, h3, a, span, div, p, strong")) {
      if (postuler && el.compareDocumentPosition(postuler) & Node.DOCUMENT_POSITION_PRECEDING) break;
      const direct = [...el.childNodes].filter((c) => c.nodeType === Node.TEXT_NODE).map((c) => c.nodeValue).join(" ").trim();
      if (direct.length < 4 || direct.length > 200) continue;
      const t = parseFloat(getComputedStyle(el).fontSize) || 0;
      if (t > taille) {
        taille = t;
        meilleur = propre(el.innerText);
      }
    }
    return meilleur;
  }

  /** Texte utile du volet LinkedIn : l'en-tête de l'offre (avant « Postuler »)
   *  et la rubrique « À propos de l'offre d'emploi », sans les encarts
   *  (profil, Premium, personnes à contacter, offres similaires). */
  function texteLinkedIn(volet, titre) {
    const lignes = sansBoutons(volet.innerText).split("\n").map((l) => l.trim()).filter(Boolean);
    const iPostuler = lignes.findIndex((l) => /^(Postuler|Candidature simplifiée|Apply|Easy Apply)/i.test(l));
    const iApropos = lignes.findIndex((l) => RE_APROPOS.test(l));
    const entete = lignes.slice(0, iPostuler > 0 ? iPostuler : Math.min(8, lignes.length)).filter((l) => l !== titre);
    let corps = iApropos >= 0 ? lignes.slice(iApropos) : lignes.slice(Math.max(iPostuler, 0));
    const iFin = corps.findIndex((l, i) => i > 0 && RE_FIN_LINKEDIN.test(l));
    if (iFin > 0) corps = corps.slice(0, iFin);
    corps = corps.filter((l) => !/^(…\s*)?(plus|voir plus|afficher plus|see more|…)$/i.test(l));
    return [titre, ...entete, ...corps].filter(Boolean).join("\n");
  }

  function zoneOffre() {
    const li = document.querySelector(LINKEDIN);
    if (li) return li;
    const parNumero = zoneParNumero();
    if (parNumero) return parNumero;
    const t = titreElement();
    if (!t) return document.querySelector("main") || document.body;
    let zone = t;
    while (zone.parentElement && zone.parentElement !== document.body && nbLiensOffre(zone.parentElement) <= 1) {
      zone = zone.parentElement;
    }
    return zone;
  }

  function importerPage(b) {
    const url = offreCourante();
    if (!url) return false;
    const ombre = zoneOmbre();
    if (ombre) {
      envoyer({ url, titre: ombre.titre, texte: sansBoutons(ombre.texte).slice(0, TEXTE_MAX), jsonld: [], carte: false }, b || flottant);
      return true;
    }
    const linkedin = voletLinkedIn();
    if (linkedin) {
      const titre = titreVolet(linkedin.volet, linkedin.postuler) || propre(document.title).split("|")[0].trim();
      envoyer({ url, titre, texte: texteLinkedIn(linkedin.volet, titre).slice(0, TEXTE_MAX), jsonld: [], carte: false }, b || flottant);
      return true;
    }
    const zone = zoneOffre();
    const t = zone.querySelector("h1, h2") || titreElement();
    // Le JSON-LD n'est fiable que sur une page dédiée à l'offre (pas un volet de liste).
    const jsonld = document.querySelector(LINKEDIN) ? [] : [...document.querySelectorAll('script[type="application/ld+json"]')]
      .map((s) => s.textContent || "")
      .filter((x) => x.includes("JobPosting"));
    envoyer({
      url,
      titre: propre(t && t.innerText) || propre(document.title),
      texte: sansBoutons(zone.innerText).slice(0, TEXTE_MAX),
      jsonld,
      carte: false,
    }, b || flottant);
    return true;
  }

  let flottant = null;
  function poserBoutonFlottant() {
    const url = offreCourante();
    if (url && !flottant) {
      flottant = bouton("＋ Importer cette offre dans Unioffre", (b) => importerPage(b));
      flottant.classList.add("unioffre-flottant");
      document.body.appendChild(flottant);
      flottant.dataset.url = url;
    } else if (flottant && (!url || flottant.dataset.url !== url)) {
      flottant.remove();
      flottant = null;
      if (url) poserBoutonFlottant();
    }
  }

  let attente = 0;
  function analyser() {
    clearTimeout(attente);
    attente = setTimeout(() => {
      if (!document.body) return;
      poserBoutonsCartes();
      poserBoutonFlottant();
      preremplirWttj();
    }, 300);
  }

  window.__unioffre = { etat, importerPage: () => importerPage(null) };

  /** Résultats WTTJ : les préférences de recherche calculées par l'appli
   *  arrivent dans le fragment du lien (jamais envoyé au site). On les pose
   *  dans le cookie que remplit le formulaire « Trouver un job » de WTTJ,
   *  puis on recharge la page pour qu'elle les applique. */
  function preferencesWttj() {
    if (!location.hostname.endsWith("welcometothejungle.com") || !location.hash.startsWith("#unioffre-prefs=")) return false;
    try {
      const b64 = location.hash.slice("#unioffre-prefs=".length).replace(/-/g, "+").replace(/_/g, "/");
      const json = new TextDecoder().decode(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0)));
      JSON.parse(json);
      document.cookie = `wttj_signup_preferences=${encodeURIComponent(json)}; domain=.welcometothejungle.com; path=/; max-age=2592000; samesite=lax`;
    } catch {
      return false;
    }
    history.replaceState(null, "", location.pathname);
    location.reload();
    return true;
  }
  if (preferencesWttj()) return;

  /** Parcours « Trouver un job » de WTTJ, qui n'accepte plus la recherche par
   *  lien : préremplit le champ de l'étape (intitulé, puis lieu) avec ce que
   *  l'utilisateur a saisi dans l'appli. Il choisit lui-même la suggestion. */
  function preremplirWttj() {
    if (!location.hostname.endsWith("welcometothejungle.com") || !location.pathname.includes("/get-started/")) return;
    const p = new URLSearchParams(location.search);
    for (const [cle, nom] of [["query", "unioffre-wttj-mots"], ["aroundQuery", "unioffre-wttj-lieu"]]) {
      if (p.get(cle)) sessionStorage.setItem(nom, p.get(cle));
    }
    const etape = location.pathname.includes("job-title") ? "unioffre-wttj-mots"
      : /location|localisation/.test(location.pathname) ? "unioffre-wttj-lieu" : null;
    const valeur = etape && sessionStorage.getItem(etape);
    if (!valeur) return;
    const champ = [...document.querySelectorAll('input[type="text"], input:not([type])')]
      .find((i) => i.offsetParent && !i.value && !i.dataset.unioffre);
    if (!champ) return;
    champ.dataset.unioffre = "1";
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(champ, valeur);
    champ.dispatchEvent(new Event("input", { bubbles: true }));
    sessionStorage.removeItem(etape);
  }

  function demarrer() {
    const style = document.createElement("style");
    style.textContent = STYLE;
    document.head.appendChild(style);
    analyser();
    new MutationObserver(analyser).observe(document.body, { childList: true, subtree: true });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", demarrer);
  else demarrer();
})();

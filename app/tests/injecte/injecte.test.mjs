// Tests du script injecté dans les pages des plateformes (injecte.js), sur des
// pages de référence enregistrées : un site qui change de structure doit faire
// échouer ces tests, pas importer silencieusement un encart de la page.
//
// Lancer : npm run test:injecte (Chromium de Playwright requis).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const ici = (chemin) => fileURLToPath(new URL(chemin, import.meta.url));
const SCRIPT = ici("../../src-tauri/src/injecte.js");
let navigateur;

before(async () => {
  navigateur = await chromium.launch();
});
after(async () => {
  await navigateur?.close();
});

/** Ouvre `url` servie par la page de référence, avec le script injecté ; renvoie la page et les envois. */
async function ouvrir(url, fichier) {
  const page = await navigateur.newPage({ viewport: { width: 1400, height: 1000 } });
  const envois = [];
  await page.route("https://unioffre-import.invalid/**", (r) => {
    const d = new URL(r.request().url()).searchParams.get("d");
    envois.push(JSON.parse(Buffer.from(d, "base64url").toString()));
    return r.abort();
  });
  const html = readFileSync(ici(`pages/${fichier}`), "utf8");
  await page.route(/^https:\/\/(www\.|candidat\.)?(linkedin|francetravail|hellowork|welcometothejungle)\.(com|fr)\//, (r) =>
    r.fulfill({ contentType: "text/html; charset=utf-8", body: html }),
  );
  await page.addInitScript({ path: SCRIPT });
  await page.goto(url);
  await page.waitForTimeout(700);
  return { page, envois };
}

const boutons = (page) => page.$$eval(".unioffre-bouton", (bs) => bs.map((b) => ({ texte: b.textContent, url: b.dataset.url })));

async function importer(page, envois) {
  await page.evaluate(() => window.__unioffre.importerPage());
  await page.waitForTimeout(200);
  assert.equal(envois.length, 1, "un envoi attendu");
  return envois[0];
}

test("LinkedIn connecté : le volet de l'offre, pas l'encart de la liste", async () => {
  const { page, envois } = await ouvrir("https://www.linkedin.com/jobs/search/?currentJobId=4312345678&keywords=php", "linkedin-connecte.html");
  const b = await boutons(page);
  assert.ok(b.some((x) => x.url === "https://www.linkedin.com/jobs/view/4311111111/" && x.texte.includes("Importer")), "bouton sur la carte");
  const e = await importer(page, envois);
  assert.equal(e.url, "https://www.linkedin.com/jobs/view/4312345678/");
  assert.equal(e.titre, "Développeur Back-End PHP H/F");
  assert.equal(e.carte, false);
  assert.match(e.texte, /^Développeur Back-End PHP H\/F\nSynanto\n/);
  assert.match(e.texte, /Synanto est une ESN/);
  assert.doesNotMatch(e.texte, /Ces résultats sont-ils utiles|Personnes que vous pouvez contacter|Accéder aux données/);
  await page.close();
});

test("France Travail : le volet de détail en shadow DOM", async () => {
  const { page, envois } = await ouvrir("https://candidat.francetravail.fr/offres/recherche/detail/217ABCD", "francetravail-detail.html");
  const e = await importer(page, envois);
  assert.equal(e.url, "https://candidat.francetravail.fr/offres/recherche/detail/217ABCD");
  assert.equal(e.titre, "Comptable H/F");
  assert.match(e.texte, /comptabilité générale/);
  assert.match(e.texte, /SOCIETE Y/);
  assert.doesNotMatch(e.texte, /Assistant comptable/);
  await page.close();
});

test("HelloWork : un bouton par carte de la liste, envoi de la carte", async () => {
  const { page, envois } = await ouvrir("https://www.hellowork.com/fr-fr/emploi/recherche.html?k=php", "hellowork-liste.html");
  const b = await boutons(page);
  assert.equal(b.length, 2);
  await page.click(".unioffre-bouton >> nth=0");
  await page.waitForTimeout(200);
  assert.equal(envois.length, 1);
  assert.equal(envois[0].url, "https://www.hellowork.com/fr-fr/emplois/71234567.html");
  assert.equal(envois[0].titre, "Développeur PHP H/F");
  assert.equal(envois[0].carte, true);
  assert.match(envois[0].texte, /Synanto/);
  assert.doesNotMatch(envois[0].texte, /Cabinet Z/);
  await page.close();
});

test("Welcome to the Jungle : fiche avec JSON-LD", async () => {
  const { page, envois } = await ouvrir("https://www.welcometothejungle.com/fr/companies/nordlys/jobs/developpeur-rust_lyon", "wttj-fiche.html");
  const e = await importer(page, envois);
  assert.equal(e.titre, "Développeur Rust");
  assert.equal(e.jsonld.length, 1);
  assert.match(e.jsonld[0], /JobPosting/);
  await page.close();
});

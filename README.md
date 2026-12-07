# Unioffre Emploi

Application de bureau Windows, écrite en Rust, qui rassemble les offres d'emploi de plusieurs plateformes, reconnaît qu'une même offre publiée à plusieurs endroits n'est qu'une seule offre, et suit chaque candidature de bout en bout.

Toutes les données restent sur le PC (un fichier SQLite), sans compte ni serveur. Une copie est faite chaque jour au démarrage (`sauvegardes/`, les 7 dernières sont gardées).

## Ce que fait l'appli

| Écran | Contenu |
|---|---|
| Aujourd'hui | Relances dues (7 jours sans réponse), entretiens à venir, dates limites proches, bilan des candidatures |
| Recherche | Recherche dans les API (France Travail, Adzuna, Jooble, avec les clés de l'utilisateur) ; pages des plateformes dans un panneau intégré avec un bouton « Importer » par offre ; « Mes offres » avec filtres, tri, score de correspondance, fiche de lecture et fusion des doublons |
| Suivi des candidatures | Tableau en 7 colonnes (glisser-déposer), date d'entretien, relances, documents joints, export Excel et impression PDF |
| Documents et CV | Profil de recherche (compétences, contrats, télétravail, salaire), CV et lettres avec leurs versions, CV en ligne |
| Réglages | Mise à jour, démarrage avec Windows, thème, connexions aux plateformes, clés d'API (Gestionnaire d'identifiants Windows), dossier des données |

Une même offre vue sur plusieurs plateformes n'est enregistrée qu'une fois : l'annonce est rattachée à l'offre existante (même employeur, intitulé proche, même ville, contrat compatible), et les cas douteux sont proposés à la fusion.

## Structure

| Dossier | Rôle |
|---|---|
| `crates/core` | Types métier : offre, annonce, employeur, candidature, statuts |
| `crates/dedup` | Normalisation, empreintes MinHash et score de rapprochement entre annonces |
| `crates/storage` | Base SQLite locale, migrations, recherche plein texte FTS5 |
| `crates/sources` | Entrée des annonces : pages (schema.org JobPosting, volets affichés), texte collé, réponses des API d'offres |
| `crates/enrich` | Fiche employeur via l'API Recherche d'entreprises (data.gouv) |
| `app/` | Interface Svelte + TypeScript |
| `app/src-tauri` | Coquille Tauri 2 qui assemble les crates |

Aucun scraping automatisé : les sources passent par les API officielles et par les pages que l'utilisateur ouvre lui-même et importe d'un clic. L'appli ne postule, ne se connecte et n'envoie jamais rien à sa place.

## Import d'une offre par son lien

Coller le lien d'une offre dans l'écran Recherche : l'appli lit cette seule page, affiche un aperçu modifiable, puis l'enregistre en reconnaissant les doublons (même identifiant de plateforme ou même lien).

| Plateforme | Ce que la page fournit |
|---|---|
| HelloWork, Welcome to the Jungle, sites carrière | Bloc schema.org `JobPosting` : intitulé, employeur, lieu, contrat, salaire, description |
| France Travail | Le détail est chargé dans le navigateur : la page brute ne donne que l'intitulé, le lieu, le contrat et le salaire. L'API officielle (sur demande) donnera le reste. |
| LinkedIn | Exige une connexion : l'appli propose de coller le texte de l'offre (Ctrl+A, Ctrl+C), qu'elle analyse et rattache au lien. |

## Développer

Prérequis : Rust stable, Node 22, et sous Windows le runtime WebView2 (présent sur Windows 10/11).

```sh
cd app
npm install
npm run tauri dev      # lance l'appli avec rechargement à chaud
```

Tests et vérifications :

```sh
cargo test                       # crates métier
cargo clippy --workspace --all-targets -- -D warnings
cd app && npm run check          # types TypeScript / Svelte
npm run test:injecte             # script injecté dans les pages (Playwright, pages types de tests/injecte/pages)
```

## Publier une version

La mise à jour automatique lit `latest.json` sur la dernière release GitHub et vérifie la signature de l'installeur avec la clé publique intégrée dans `app/src-tauri/tauri.conf.json`.

1. Dans une PR, monter la version dans `Cargo.toml` (`[workspace.package] version`) et `app/package.json` (les deux doivent être identiques), et ajouter la section `## X.Y.Z` de `NOUVEAUTES.md` : elle devient la note de version affichée par « Voir les nouveautés ».
2. Fusionner la PR sur `main` : le workflow `release.yml` voit qu'aucun tag `vX.Y.Z` n'existe pour cette version, compile l'installeur Windows, le signe, crée le tag et publie la release avec `latest.json`.

Le workflow peut aussi être relancé à la main (onglet Actions, « Run workflow »). Une fusion qui ne change pas la version ne publie rien.

Secrets GitHub requis : `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

> **La clé privée de mise à jour doit être sauvegardée hors ligne.** Si elle est perdue, les applis déjà installées ne pourront plus recevoir de mise à jour.

Une version avec un suffixe (`0.2.0-beta.1`) est publiée comme pré-version.

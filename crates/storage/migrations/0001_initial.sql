-- Schéma initial d'Unioffre Emploi.

CREATE TABLE employeurs (
    id          INTEGER PRIMARY KEY,
    nom         TEXT NOT NULL,
    nom_norme   TEXT NOT NULL,
    siret       TEXT UNIQUE,
    site_web    TEXT,
    adresse     TEXT,
    secteur     TEXT,
    effectif    TEXT,
    note        TEXT
);
CREATE INDEX employeurs_nom_norme ON employeurs(nom_norme);

CREATE TABLE offres (
    id                INTEGER PRIMARY KEY,
    intitule          TEXT NOT NULL,
    employeur_id      INTEGER REFERENCES employeurs(id) ON DELETE SET NULL,
    employeur_masque  INTEGER NOT NULL DEFAULT 0,
    lieu              TEXT,
    code_commune      TEXT,
    contrat           TEXT,
    teletravail       TEXT,
    salaire_min       INTEGER,
    salaire_max       INTEGER,
    description       TEXT,
    publiee_le        TEXT,
    statut            TEXT NOT NULL DEFAULT 'nouvelle',
    note              TEXT,
    creee_le          TEXT NOT NULL,
    modifiee_le       TEXT NOT NULL
);
CREATE INDEX offres_statut ON offres(statut);

CREATE TABLE annonces (
    id               INTEGER PRIMARY KEY,
    offre_id         INTEGER NOT NULL REFERENCES offres(id) ON DELETE CASCADE,
    source           TEXT NOT NULL,
    id_source        TEXT,
    url              TEXT,
    url_candidature  TEXT,
    reference        TEXT,
    intitule         TEXT NOT NULL,
    employeur_nom    TEXT,
    lieu             TEXT,
    description      TEXT,
    publiee_le       TEXT,
    vue_le           TEXT NOT NULL,
    minhash          BLOB,
    UNIQUE (source, id_source)
);
CREATE INDEX annonces_offre ON annonces(offre_id);
CREATE INDEX annonces_url_candidature ON annonces(url_candidature);

CREATE TABLE documents (
    id            INTEGER PRIMARY KEY,
    nature        TEXT NOT NULL,
    titre         TEXT NOT NULL,
    emplacement   TEXT NOT NULL,
    version       INTEGER NOT NULL DEFAULT 1,
    mis_a_jour_le TEXT NOT NULL
);

CREATE TABLE candidatures (
    id           INTEGER PRIMARY KEY,
    offre_id     INTEGER NOT NULL REFERENCES offres(id) ON DELETE CASCADE,
    statut       TEXT NOT NULL DEFAULT 'a_postuler',
    postulee_le  TEXT,
    annonce_id   INTEGER REFERENCES annonces(id) ON DELETE SET NULL,
    canal        TEXT,
    relance_le   TEXT,
    note         TEXT
);
CREATE INDEX candidatures_offre ON candidatures(offre_id);

-- Documents réellement envoyés, figés à la date d'envoi.
CREATE TABLE candidature_documents (
    candidature_id INTEGER NOT NULL REFERENCES candidatures(id) ON DELETE CASCADE,
    document_id    INTEGER NOT NULL REFERENCES documents(id),
    version        INTEGER NOT NULL,
    PRIMARY KEY (candidature_id, document_id)
);

-- Décisions de l'utilisateur sur le rapprochement (fusionner / séparer), mémorisées.
CREATE TABLE decisions_dedup (
    annonce_a  INTEGER NOT NULL REFERENCES annonces(id) ON DELETE CASCADE,
    annonce_b  INTEGER NOT NULL REFERENCES annonces(id) ON DELETE CASCADE,
    meme_offre INTEGER NOT NULL,
    decide_le  TEXT NOT NULL,
    PRIMARY KEY (annonce_a, annonce_b)
);

-- Recherche plein texte en français, insensible aux accents.
CREATE VIRTUAL TABLE offres_fts USING fts5(
    intitule, employeur, lieu, description,
    content='',
    contentless_delete=1,
    tokenize='unicode61 remove_diacritics 2'
);

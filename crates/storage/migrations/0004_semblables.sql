-- Offres qui semblent être la même offre publiée sur une autre plateforme,
-- à confirmer par l'utilisateur (fusionner, ou garder séparées).
CREATE TABLE offres_semblables (
    offre_id     INTEGER NOT NULL REFERENCES offres(id) ON DELETE CASCADE,
    semblable_id INTEGER NOT NULL REFERENCES offres(id) ON DELETE CASCADE,
    score        REAL NOT NULL,
    PRIMARY KEY (offre_id, semblable_id)
);
CREATE INDEX offres_semblables_semblable ON offres_semblables(semblable_id);

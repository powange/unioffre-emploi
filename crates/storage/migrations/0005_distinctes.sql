-- Paires d'offres que l'utilisateur a déclarées différentes : elles ne sont
-- plus proposées à la fusion (offre_a < offre_b).
CREATE TABLE offres_distinctes (
    offre_a INTEGER NOT NULL REFERENCES offres(id) ON DELETE CASCADE,
    offre_b INTEGER NOT NULL REFERENCES offres(id) ON DELETE CASCADE,
    PRIMARY KEY (offre_a, offre_b)
);

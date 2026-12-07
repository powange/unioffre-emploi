-- Suivi des candidatures : une seule candidature par offre, triées par dernier mouvement.
ALTER TABLE candidatures ADD COLUMN modifiee_le TEXT;
DROP INDEX IF EXISTS candidatures_offre;
CREATE UNIQUE INDEX candidatures_offre ON candidatures(offre_id);

-- A score replacement clears its previous witnesses through an invoker trigger.
DO $grant$ BEGIN
  IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'wfsim_pipeline') THEN
    GRANT SELECT (identity, ruler, mode), DELETE ON relation_measurement_witnesses TO wfsim_pipeline;
  END IF;
  IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'wfsim_factoryd') THEN
    GRANT INSERT ON record_recent_compute_credits TO wfsim_factoryd;
    GRANT INSERT, SELECT ON record_review_attribution TO wfsim_factoryd;
  END IF;
END $grant$;

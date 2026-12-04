-- Install as the library owner. The pipeline can read a bounded simulation
-- prefix and append prices without changing tasks, leases, or existing prices.
BEGIN;
SET LOCAL ROLE wfsim;
SET LOCAL lock_timeout='2s';
SET LOCAL statement_timeout='15s';
CREATE OR REPLACE FUNCTION public.rcs_reference_inputs(e text,m text)
RETURNS TABLE(id text,request text) LANGUAGE sql STABLE SECURITY DEFINER
SET search_path=pg_catalog,public,pg_temp AS $$
  WITH head AS MATERIALIZED (
    SELECT q.id,q.verb,q.waits,q.required_engine,
           coalesce(q.zone,factory_default_zone(q.producer)) z,coalesce(q.zone_position,q.task_id) pos
    FROM state_compute_scheduling q WHERE q.state='open'
    ORDER BY coalesce(q.zone,factory_default_zone(q.producer)),coalesce(q.zone_position,q.task_id),q.id LIMIT 1024
  )
  SELECT h.id,s.request FROM head h JOIN entity_compute_specs s ON s.id=h.id
  WHERE h.verb='simulate' AND h.waits=0 AND (h.required_engine IS NULL OR h.required_engine=e)
    AND e ~ '^[0-9a-f]{12}$' AND m ~ '^[0-9a-f]{64}$'
    AND NOT EXISTS (SELECT FROM state_compute_rcs_prices p WHERE (p.engine,p.model,p.computation)=(e,m,h.id))
  ORDER BY md5(h.id || to_char(now() AT TIME ZONE 'UTC','YYYY-MM-DD-HH24')) LIMIT 32
$$;
CREATE OR REPLACE FUNCTION public.rcs_reference_store(e text,m text,prices jsonb)
RETURNS integer LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE added integer;
BEGIN
  -- Pipeline clients may bind an already encoded batch as a JSON scalar.
  IF jsonb_typeof(prices) = 'string' AND octet_length(prices::text) <= 8192 THEN
    prices := (prices #>> '{}')::jsonb;
  END IF;
  IF e IS NULL OR m IS NULL OR e !~ '^[0-9a-f]{12}$' OR m !~ '^[0-9a-f]{64}$'
    OR jsonb_typeof(prices) IS DISTINCT FROM 'array' OR jsonb_array_length(prices)>32
  THEN RAISE EXCEPTION 'Invalid reference price batch'; END IF;
  INSERT INTO state_compute_rcs_prices(engine,model,computation,rcs_ms)
    SELECT e,m,s.id,p.rcs_ms FROM jsonb_to_recordset(prices) p(task text,rcs_ms bigint)
    JOIN entity_compute_specs s ON s.id=p.task AND s.verb='simulate'
    ON CONFLICT(engine,model,computation) DO NOTHING;
  GET DIAGNOSTICS added = ROW_COUNT;
  RETURN added;
END $$;
REVOKE ALL ON FUNCTION public.rcs_reference_inputs(text,text),public.rcs_reference_store(text,text,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION public.rcs_reference_inputs(text,text),public.rcs_reference_store(text,text,jsonb) TO wfsim_pipeline;
COMMIT;

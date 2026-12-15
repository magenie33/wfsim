-- Install as the library owner. The pipeline can read a bounded simulation
-- prefix, renew estimates and append prices without changing tasks, leases or direct measurements.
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
  ), pool AS MATERIALIZED (
    SELECT h.id,s.request,factory_rcs_family(s.request) AS family,
      md5(h.id || to_char(now() AT TIME ZONE 'UTC','YYYY-MM-DD-HH24')) AS shuffle
    FROM head h JOIN entity_compute_specs s ON s.id=h.id
    WHERE h.verb='simulate' AND h.waits=0 AND (h.required_engine IS NULL OR h.required_engine=e)
      AND e ~ '^[0-9a-f]{12}$' AND m ~ '^[0-9a-f]{64}$'
      AND NOT EXISTS (SELECT FROM state_compute_rcs_prices p WHERE (p.engine,p.model,p.computation)=(e,m,h.id))
  ), ranked AS (
    SELECT p.*,row_number() OVER (PARTITION BY p.family ORDER BY p.shuffle) AS turn,
      row_number() OVER (ORDER BY p.shuffle) AS audit,
      x.rcs_ms IS NULL AS uncertain, x.tail_error
    FROM pool p LEFT JOIN state_compute_rcs_estimates x
      ON x.engine=e AND x.model=m AND x.family=p.family AND x.expires_at>to_char((now()) AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
  )
  SELECT r.id,r.request FROM ranked r
  ORDER BY (r.audit<=8) DESC,r.turn,r.uncertain DESC,r.tail_error DESC NULLS FIRST,r.shuffle LIMIT 32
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
-- Only the reference pipeline can renew predictions. No volunteer wall times enter this fit.
CREATE OR REPLACE FUNCTION public.rcs_reference_refresh(e text,m text)
RETURNS integer LANGUAGE plpgsql SECURITY DEFINER
SET search_path=pg_catalog,public,pg_temp SET jit=off AS $$
DECLARE promoted integer;
BEGIN
  IF e IS NULL OR m IS NULL OR e !~ '^[0-9a-f]{12}$' OR m !~ '^[0-9a-f]{64}$'
    THEN RAISE EXCEPTION 'Invalid reference version'; END IF;
  PERFORM pg_advisory_xact_lock(hashtext('rcs_reference_refresh'),hashtext(e));
  -- Replace one snapshot atomically. Lost support removes the estimate.
  DELETE FROM state_compute_rcs_estimates WHERE engine=e;
  WITH anchors AS MATERIALIZED (
    SELECT computation,rcs_ms FROM state_compute_rcs_prices
    WHERE engine=e AND model=m ORDER BY computation LIMIT 4096
  ), recent AS MATERIALIZED (
    SELECT id FROM state_compute_scheduling WHERE state='fact' AND verb='simulate'
      AND fact_at>=to_char((now()-interval '1 hour') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
    ORDER BY fact_at DESC LIMIT 2048
  ), evidence AS MATERIALIZED (
    SELECT q.id, factory_rcs_family(s.request) AS family, a.rcs_ms,
      proof.work, left(md5(q.id),1) IN ('0','1','2','3') AS holdout
    FROM (SELECT computation AS id FROM anchors UNION SELECT id FROM recent) inputs
    JOIN state_compute_scheduling q ON q.id=inputs.id
    JOIN entity_compute_specs s ON s.id=q.id
    JOIN entity_compute_results r ON r.id=q.result_id AND r.task_id=q.task_id AND r.engine=e
    LEFT JOIN anchors a ON a.computation=q.id
    JOIN LATERAL (
      SELECT min(x.work) AS work FROM record_candidate_answers x
      WHERE x.task_id=q.task_id AND x.question=q.id AND x.engine=e AND x.canon=r.canon
        AND x.official=0 AND x.void=0 AND x.credited=1 AND x.origin='native'
      HAVING count(DISTINCT x.device)>=2 AND min(x.work)>0 AND min(x.work)=max(x.work)
    ) proof ON true
    WHERE q.verb='simulate' AND q.state='fact' AND q.fact_engine=e
      AND (a.rcs_ms IS NOT NULL OR NOT EXISTS (SELECT FROM state_compute_rcs_prices p
        WHERE p.engine=e AND p.model=m AND p.computation=q.id))
  ), samples AS MATERIALIZED (
    SELECT family, family::jsonb->>0 AS weapon, work,rcs_ms,holdout FROM evidence WHERE family IS NOT NULL
  ), scales AS (
    SELECT weapon,count(*) AS training,percentile_cont(0.5) WITHIN GROUP (ORDER BY rcs_ms::float8/work) AS scale
    FROM samples WHERE rcs_ms IS NOT NULL AND NOT holdout GROUP BY weapon
  ), fits AS (
    SELECT family,weapon,count(*) AS training,percentile_cont(0.5) WITHIN GROUP (ORDER BY work) AS typical
    FROM samples WHERE rcs_ms IS NULL AND NOT holdout GROUP BY family,weapon
  ), checks AS (
    -- Separate unseen official prices from unseen community work. Each prediction uses only its training split.
    SELECT true AS reference,a.weapon AS key,a.rcs_ms AS actual,a.work*s.scale AS predicted
    FROM samples a JOIN scales s USING(weapon) WHERE a.rcs_ms IS NOT NULL AND a.holdout
    UNION ALL
    SELECT false,a.family,a.work,f.typical
    FROM samples a JOIN fits f USING(family) WHERE a.rcs_ms IS NULL AND a.holdout
  ), validation AS (
    SELECT reference,key,count(*) AS n,
      percentile_cont(0.5) WITHIN GROUP (ORDER BY abs(predicted/actual-1)) AS med,
      percentile_cont(0.9) WITHIN GROUP (ORDER BY abs(predicted/actual-1)) AS tail,
      abs(sum(predicted)/sum(actual)-1) AS bias
    FROM checks GROUP BY reference,key
  ), qualified AS (
    SELECT *,n>=8 AND med<=0.25 AND tail<=0.50 AND bias<=0.20 AS ok FROM validation
  ), written AS (
    INSERT INTO state_compute_rcs_estimates(engine,model,family,rcs_ms,training,validation,reference_training,
      reference_validation,median_error,tail_error,bias,refreshed_at,expires_at)
    SELECT e,m,f.family,CASE WHEN f.training>=24 AND s.training>=24 AND v.ok AND ref.ok
      AND round(f.typical*s.scale) BETWEEN 1 AND 86400000 THEN round(f.typical*s.scale)::bigint END,
      f.training,coalesce(v.n,0),coalesce(s.training,0),coalesce(ref.n,0),
      greatest(v.med,ref.med),greatest(v.tail,ref.tail),greatest(v.bias,ref.bias),
      to_char((now()) AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
      to_char((now()+interval '3 hours') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
    FROM fits f LEFT JOIN scales s USING(weapon)
    LEFT JOIN qualified v ON NOT v.reference AND v.key=f.family
    LEFT JOIN qualified ref ON ref.reference AND ref.key=f.weapon
    RETURNING rcs_ms
  )
  SELECT count(rcs_ms) INTO promoted FROM written;
  RETURN promoted;
END $$;
REVOKE ALL ON FUNCTION public.rcs_reference_refresh(text,text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION public.rcs_reference_refresh(text,text) TO wfsim_pipeline;
COMMIT;

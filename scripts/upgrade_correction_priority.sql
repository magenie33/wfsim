-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Run as the schema owner with psql -v ON_ERROR_STOP=1.
-- Repeat -v prepare=true until zero, apply without flags, then repeat -v promote=true until zero.
BEGIN;
SET LOCAL lock_timeout='750ms';
SET LOCAL statement_timeout='12s';
SET LOCAL jit=off;
SELECT set_config('search_path',quote_ident(current_schema())||',pg_catalog,pg_temp',true) AS path \gset
\if :{?prepare}
-- Preserve existing expression-index keys before changing their immutable fallback.
WITH page AS MATERIALIZED (
  SELECT id FROM state_compute_scheduling
  WHERE factory_default_zone('board_review')=1 AND producer='board_review' AND zone IS NULL LIMIT 256
), locked AS MATERIALIZED (
  SELECT s.id FROM page JOIN state_compute_scheduling s USING(id) ORDER BY s.id FOR UPDATE OF s SKIP LOCKED
), changed AS (
  UPDATE state_compute_scheduling s SET zone=1 FROM locked
  WHERE s.id=locked.id AND s.zone IS NULL AND s.producer='board_review' RETURNING 1
) SELECT count(*) FROM changed;
\elif :{?promote}
DO $$ BEGIN
 IF factory_default_zone('board_review')<>0 THEN RAISE EXCEPTION 'apply the correction priority upgrade first'; END IF;
END $$;
WITH flows AS MATERIALIZED (
 SELECT s.id FROM state_build_workflows s JOIN entity_build_workflows e USING(id)
 WHERE e.kind='correction' AND s.state='active' AND s.zone=1 ORDER BY s.id LIMIT 128 FOR UPDATE OF s
), updated AS (
 UPDATE state_build_workflows s SET zone=0 FROM flows WHERE s.id=flows.id RETURNING s.id
) SELECT count(*) AS workflows FROM updated;
WITH page AS MATERIALIZED (
 SELECT a.kind,a.key FROM state_build_admission_work a WHERE a.zone=1 AND (
   (a.kind='intake' AND EXISTS(SELECT 1 FROM entity_build_intake_intents i WHERE i.id=a.key
    AND i.input#>>'{observation,valid}'='true' AND jsonb_typeof(i.input->'system_source') IS DISTINCT FROM 'object'))
   OR (a.kind='expansion' AND EXISTS(SELECT 1 FROM entity_build_workflow_expansions x JOIN entity_build_workflows e
    ON e.id=x.workflow WHERE x.id=a.key AND e.kind='correction')))
 ORDER BY a.kind,a.key LIMIT 128 FOR UPDATE OF a
), updated AS (
 UPDATE state_build_admission_work a SET zone=0 FROM page WHERE (a.kind,a.key)=(page.kind,page.key) RETURNING 1
) SELECT count(*) AS admission FROM updated;
WITH candidates AS MATERIALIZED (
 SELECT d.producer,d.ref,d.question FROM relation_task_consumers d
 WHERE d.producer='board_review' AND d.state='live' AND coalesce(d.zone,1)=1
 UNION ALL
 SELECT d.producer,d.ref,d.question FROM state_build_workflows s JOIN entity_build_workflows e USING(id)
 JOIN state_build_workflow_nodes n ON n.workflow=s.id
 JOIN relation_task_consumers d ON d.question=n.computation AND d.ref=s.id||'|'||n.id
 WHERE e.kind='correction' AND s.state='active' AND s.zone=0
 AND d.producer='build_workflow' AND d.state='live' AND coalesce(d.zone,1)=1
), page AS MATERIALIZED (
 SELECT d.producer,d.ref,d.question FROM candidates c JOIN relation_task_consumers d
 USING(producer,ref,question) WHERE d.state='live' AND coalesce(d.zone,1)=1
 ORDER BY d.question,d.producer,d.ref LIMIT 128 FOR UPDATE OF d
), updated AS (
 UPDATE relation_task_consumers d SET zone=0,zone_position=nextval('compute_queue_position')
 FROM page WHERE (d.producer,d.ref,d.question)=(page.producer,page.ref,page.question) RETURNING d.question
) SELECT array_agg(DISTINCT question ORDER BY question)::text AS questions FROM updated \gset
\if :{?questions}
SELECT count(factory_restate(q)) AS dispatch FROM unnest(:'questions'::text[]) q;
\else
SELECT 0 AS dispatch;
\endif
\else
DO $upgrade$
DECLARE spec record; definition text; converted text; request_zone text;
BEGIN
 SELECT pg_get_expr(d.adbin,d.adrelid) INTO STRICT request_zone FROM pg_attrdef d
 JOIN pg_attribute a ON (a.attrelid,a.attnum)=(d.adrelid,d.adnum)
 WHERE a.attrelid='entity_board_requests'::regclass AND a.attname='zone' AND a.attgenerated='s';
 IF request_zone LIKE '%CASE kind%WHEN ''missing''::text THEN 0%ELSE 1%END%' THEN
  ALTER TABLE entity_board_requests ALTER COLUMN zone SET EXPRESSION AS (0::bigint);
 ELSIF request_zone NOT IN ('(0)::bigint','0::bigint','0') THEN
  RAISE EXCEPTION 'unrecognized requested intake zone: %',request_zone;
 END IF;
 IF factory_default_zone('board_review')=1 THEN
  LOCK TABLE state_compute_scheduling IN SHARE MODE;
  IF EXISTS(SELECT FROM state_compute_scheduling WHERE producer='board_review' AND zone IS NULL) THEN
   RAISE EXCEPTION 'materialize the remaining legacy review index keys first';
  END IF;
 END IF;
 FOR spec IN SELECT * FROM (VALUES
  ('factory_default_zone(text)',E'IN (''user_calculation'',''chat'',''survey'') THEN 0\n    WHEN $1=''board_review'' THEN 1',
   'IN (''user_calculation'',''chat'',''survey'',''board_review'') THEN 0'),
  ('board_request_retry(text,uuid,text,boolean)','clock_timestamp()+interval ''30seconds''',
   $rule$clock_timestamp()+interval '30 seconds' * CASE
      WHEN NOT $4 AND $3='requested correction awaits matching native engine'
      THEN least(720,1 << least(greatest(attempts-1,0),10)::int) ELSE 1 END$rule$),
  ('build_intake_register(text)','reason:=prior.kind;priority:=prior.zone;',
   'reason:=prior.kind;priority:=CASE WHEN prior.kind=''correction'' THEN factory_default_zone(''board_review'') ELSE prior.zone END;'),
  ('build_intake_register(text)','reason:=''correction'';priority:=1;',
   'reason:=''correction'';priority:=factory_default_zone(''board_review'');'),
  ('build_intake_batch(text)','WHEN input#>>''{observation,valid}''=''true'' THEN 1 ELSE 3 END;',
   'WHEN input#>>''{observation,valid}''=''true'' THEN factory_default_zone(''board_review'') ELSE 3 END;')
 ) v(signature,old_rule,new_rule) LOOP
  definition:=pg_get_functiondef(spec.signature::regprocedure);
  IF strpos(definition,spec.new_rule)>0 AND strpos(definition,spec.old_rule)=0 THEN CONTINUE; END IF;
  converted:=replace(definition,spec.old_rule,spec.new_rule);
  IF length(definition)-length(replace(definition,spec.old_rule,''))<>length(spec.old_rule) THEN
   RAISE EXCEPTION 'unrecognized priority rule in %',spec.signature;
  END IF;
  EXECUTE converted;
 END LOOP;
END $upgrade$;
\endif
COMMIT;

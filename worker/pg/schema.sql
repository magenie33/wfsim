-- THE FACT FACTORY (database `wfsim`; docs/BOARD.md §"The fact factory"): the
-- volunteers, the work they are credited, and the questions they answer. The
-- library's other tables are in library.sql, in the same database.
--
-- Instants are ISO-ms TEXT (docs/NAMING.md §9) and every text column is
-- COLLATE "C", so they compare byte by byte whatever the database's locale.
-- Every whole number is BIGINT: work sums past 2^31. Applied by the role that
-- owns the tables:
--
--   psql -d wfsim -f worker/pg/schema.sql

-- A VERIFYING CLIENT, by the random id its browser made for itself — joined to
-- no submission, and to an account only where its owner claimed it (`devices`,
-- in `wfsim_accounts`). Kept so a client caught once can be refused and
-- everything it agreed to re-checked. `compute_ms` is the time its fights took
-- on its machine, summed; `work` the work of every fact it measured, summed
-- (docs/BOARD.md §"Contribution").
CREATE TABLE IF NOT EXISTS entity_compute_devices (
  id            TEXT COLLATE "C" PRIMARY KEY,
  agreed        BIGINT NOT NULL DEFAULT 0,
  banned        BIGINT NOT NULL DEFAULT 0,
  seen          TEXT COLLATE "C" NOT NULL,
  compute_ms    BIGINT NOT NULL DEFAULT 0,
  work          BIGINT NOT NULL DEFAULT 0,
  last_at       TEXT COLLATE "C",
  -- THE READER'S YES: the statement version they agreed to, and when.
  consent_v     BIGINT,
  consent_at    TEXT COLLATE "C",
  -- A REFUSAL IS A COOL-DOWN: how many this client has had, and when the last
  -- one ends (scripts/live_orders.mjs `ban`).
  refusals      BIGINT NOT NULL DEFAULT 0,
  refused_until TEXT COLLATE "C",
  -- …and the facts it has been part of since its last refusal, which forgive
  -- one each `FACTS_PER_REFUSAL_FORGIVEN` (worker/tasks.js).
  clean         BIGINT NOT NULL DEFAULT 0,
  -- WHEN IT LAST ASKED FOR WORK, on which engine and with how many cores free,
  -- to the minute — what tells an idle page from a closed one (verify.js `askedOf`).
  asked_at      TEXT COLLATE "C",
  asked_engine  TEXT COLLATE "C",
  asked_lanes   BIGINT,
  -- THE SOONEST A PROTOCOL 8 SYNC IS HANDED WORK AGAIN (worker/sync.js): a sync
  -- before it is served its results and renewals and nothing new.
  next_at       TEXT COLLATE "C"
);
CREATE INDEX IF NOT EXISTS verifiers_last ON entity_compute_devices (last_at);
CREATE INDEX IF NOT EXISTS verifiers_asked ON entity_compute_devices (asked_at);
ALTER TABLE entity_compute_devices ADD COLUMN IF NOT EXISTS signatures BIGINT NOT NULL DEFAULT 0;

-- THE OFFICIAL POOL: work that was credited and then left its holder — a
-- deleted account's (`deleted_account`), or taken back from a refused client
-- (`refused`). Points are compute and stay counted; the pool holds no name.
CREATE TABLE IF NOT EXISTS record_unowned_credit_transfers (
  at     TEXT COLLATE "C" NOT NULL,
  source TEXT COLLATE "C" NOT NULL,
  work   BIGINT NOT NULL
);

-- THE SAME WORK BY THE HOUR IT WAS CREDITED, for the rankings' recent periods
-- (docs/BOARD.md §"Contribution"). A refused client's hours count for nothing,
-- as its total does: the ranking reads them through `entity_compute_devices.banned`.
CREATE TABLE IF NOT EXISTS record_hourly_compute_totals (
  verifier TEXT COLLATE "C" NOT NULL,
  -- THE UTC HOUR, `YYYY-MM-DDTHH`: a reader's own "today" is whole hours of it
  -- in their time zone, and the rankings' days are its prefix.
  hour     TEXT COLLATE "C" NOT NULL,
  work     BIGINT NOT NULL DEFAULT 0,
  -- …AND WHAT THE BROWSER SENT IN THAT HOUR: results, and what their fights took.
  tasks    BIGINT NOT NULL DEFAULT 0,
  ms       BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY (verifier, hour)
);
CREATE INDEX IF NOT EXISTS verifier_hours_by_hour ON record_hourly_compute_totals (hour);
ALTER TABLE record_hourly_compute_totals ADD COLUMN IF NOT EXISTS signatures BIGINT NOT NULL DEFAULT 0;

-- WHAT A DEVICE ASKED FOR, by the UTC hour (docs/BOARD.md §"Outages"): `asks`
-- the server saw; `idle` the asks that brought nothing and `idle_lanes` the
-- cores they left waiting; `failed` those that never reached the server. The
-- last three are the page's own count, sent with its next ask that lands.
CREATE TABLE IF NOT EXISTS record_hourly_work_requests (
  verifier   TEXT COLLATE "C" NOT NULL,
  hour       TEXT COLLATE "C" NOT NULL,
  asks       BIGINT NOT NULL DEFAULT 0,
  idle       BIGINT NOT NULL DEFAULT 0,
  idle_lanes BIGINT NOT NULL DEFAULT 0,
  failed     BIGINT NOT NULL DEFAULT 0,
  -- …AND BY ROAD (docs/DISTRIBUTION.md §"The relay"): the asks the relay
  -- carried, and the page's asks each road dropped before the other was tried.
  relayed      BIGINT NOT NULL DEFAULT 0,
  relay_failed BIGINT NOT NULL DEFAULT 0,
  direct_failed BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY (verifier, hour)
);
CREATE INDEX IF NOT EXISTS verifier_asks_by_hour ON record_hourly_work_requests (hour);

-- WHEN THE FACTORY WAS PAUSED OR ITS WATCHDOG FOUND SOMETHING WRONG, from the
-- first sight to the last (docs/BOARD.md §"Outages"): `pause`, or `alert:<cause>`.
CREATE TABLE IF NOT EXISTS record_factory_incidents (
  kind       TEXT COLLATE "C" NOT NULL,
  started_at TEXT COLLATE "C" NOT NULL,
  last_at    TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (kind, started_at)
);

-- POINTS GIVEN BY HAND, an outage's compensation among them: each is ALSO in
-- `verifier_hours`, written in the same transaction, and this says which part
-- of an hour it was and why (`reason`, an id the ledger names).
CREATE TABLE IF NOT EXISTS record_compute_credit_adjustments (
  id       BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  verifier TEXT COLLATE "C" NOT NULL,
  hour     TEXT COLLATE "C" NOT NULL,
  work     BIGINT NOT NULL,
  reason   TEXT COLLATE "C" NOT NULL,
  at       TEXT COLLATE "C" NOT NULL
);
CREATE INDEX IF NOT EXISTS adjustments_by_verifier ON record_compute_credit_adjustments (verifier, hour);

-- Computations name frozen inputs; tasks name execution rounds; results survive both queues and task cleanup.
CREATE TABLE IF NOT EXISTS entity_compute_specs (
  id TEXT COLLATE "C" PRIMARY KEY,
  verb TEXT COLLATE "C" NOT NULL,
  request TEXT COLLATE "C" NOT NULL,
  UNIQUE (id, verb)
);
CREATE TABLE IF NOT EXISTS entity_compute_tasks (
  id BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  computation TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_specs(id),
  generation BIGINT NOT NULL,
  created_at TEXT COLLATE "C" NOT NULL,
  reason TEXT COLLATE "C" NOT NULL,
  origin TEXT COLLATE "C" NOT NULL DEFAULT 'native',
  requested_engine TEXT COLLATE "C",
  UNIQUE (computation, generation),
  UNIQUE (id, computation)
);
-- Each admission preserves its source independently of mutable delivery state.
CREATE TABLE IF NOT EXISTS relation_compute_task_sources (
  task_id BIGINT NOT NULL REFERENCES entity_compute_tasks(id) ON DELETE CASCADE,
  producer TEXT COLLATE "C" NOT NULL CHECK (length(btrim(producer)) > 0),
  ref TEXT COLLATE "C" NOT NULL CHECK (length(btrim(ref)) > 0),
  trigger_id TEXT COLLATE "C" NOT NULL CHECK (length(btrim(trigger_id)) > 0),
  asked_at TEXT COLLATE "C" NOT NULL,
  payload TEXT COLLATE "C" NOT NULL CHECK (jsonb_typeof(payload::jsonb) = 'object'),
  PRIMARY KEY (task_id, producer, ref, trigger_id)
);
CREATE INDEX IF NOT EXISTS compute_task_sources_ref ON relation_compute_task_sources(producer,ref,task_id);
ALTER TABLE relation_compute_task_sources ADD COLUMN IF NOT EXISTS requirements JSONB NOT NULL DEFAULT '{}';


CREATE TABLE IF NOT EXISTS entity_compute_results (
  id BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  computation TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_specs(id),
  task_id BIGINT NOT NULL,
  canon TEXT COLLATE "C" NOT NULL,
  engine TEXT COLLATE "C" NOT NULL,
  accepted_at TEXT COLLATE "C" NOT NULL,
  proof_archive TEXT COLLATE "C",
  proof_digest TEXT COLLATE "C",
  FOREIGN KEY (task_id, computation) REFERENCES entity_compute_tasks(id, computation),
  UNIQUE (id, computation, engine, accepted_at)
);
CREATE INDEX IF NOT EXISTS compute_results_by_task ON entity_compute_results(task_id, id);
CREATE INDEX IF NOT EXISTS compute_results_by_computation ON entity_compute_results(computation, id);
CREATE TABLE IF NOT EXISTS record_compute_result_proofs (
  result_id BIGINT PRIMARY KEY REFERENCES entity_compute_results(id) ON DELETE CASCADE,
  witnesses TEXT COLLATE "C" NOT NULL
);
CREATE OR REPLACE FUNCTION compute_immutable_content() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_TABLE_NAME IN ('entity_compute_specs','record_compute_result_proofs') THEN
    IF NEW IS DISTINCT FROM OLD THEN RAISE EXCEPTION 'frozen computation input is immutable'; END IF;
  ELSIF TG_TABLE_NAME='entity_compute_results' THEN
    IF (NEW.id,NEW.computation,NEW.task_id,NEW.canon,NEW.engine,NEW.accepted_at)
      IS DISTINCT FROM (OLD.id,OLD.computation,OLD.task_id,OLD.canon,OLD.engine,OLD.accepted_at) THEN
      RAISE EXCEPTION 'accepted result content is immutable';
    END IF;
  END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS compute_immutable_input ON entity_compute_specs;
CREATE TRIGGER compute_immutable_input BEFORE UPDATE ON entity_compute_specs
  FOR EACH ROW EXECUTE FUNCTION compute_immutable_content();
DROP TRIGGER IF EXISTS compute_immutable_result ON entity_compute_results;
CREATE TRIGGER compute_immutable_result BEFORE UPDATE ON entity_compute_results
  FOR EACH ROW EXECUTE FUNCTION compute_immutable_content();
DROP TRIGGER IF EXISTS compute_immutable_proof ON record_compute_result_proofs;
CREATE TRIGGER compute_immutable_proof BEFORE UPDATE ON record_compute_result_proofs
  FOR EACH ROW EXECUTE FUNCTION compute_immutable_content();
CREATE TABLE IF NOT EXISTS record_compute_result_selections (
  id BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  computation TEXT COLLATE "C" NOT NULL,
  task_id BIGINT NOT NULL,
  -- Historical keys survive an output's explicitly expired access policy.
  result_id BIGINT,
  previous_result_id BIGINT,
  reason TEXT COLLATE "C" NOT NULL,
  at TEXT COLLATE "C" NOT NULL
);
CREATE INDEX IF NOT EXISTS compute_selections_by_computation ON record_compute_result_selections(computation, id);
-- Existing expression indexes must retain their historical review keys at upgrade.
DO $correction_zone$
BEGIN
  IF to_regprocedure('factory_default_zone(text)') IS NOT NULL THEN
    IF factory_default_zone('board_review')=1 AND to_regclass('compute_scheduling_zone') IS NOT NULL THEN
      RAISE EXCEPTION 'run scripts/upgrade_correction_priority.sql before installing the task schema';
    END IF;
  END IF;
END $correction_zone$;
CREATE OR REPLACE FUNCTION factory_default_zone(text) RETURNS bigint
LANGUAGE sql IMMUTABLE AS $$
  SELECT CASE WHEN $1 IN ('user_calculation','chat','survey','board_review') THEN 0 ELSE 3 END::bigint
$$;
CREATE SEQUENCE IF NOT EXISTS compute_queue_position;
SELECT setval('compute_queue_position',GREATEST((SELECT coalesce(max(id),0) FROM entity_compute_tasks),
  (SELECT last_value FROM compute_queue_position)),true);
CREATE TABLE IF NOT EXISTS state_compute_scheduling (
  id TEXT COLLATE "C" PRIMARY KEY,
  -- This dispatch key is a constrained copy of the immutable specification's verb.
  verb TEXT COLLATE "C" NOT NULL,
  task_id BIGINT NOT NULL,
  state TEXT COLLATE "C" NOT NULL,
  due_at TEXT COLLATE "C" NOT NULL,
  waits BIGINT NOT NULL DEFAULT 0,
  opened_at TEXT COLLATE "C" NOT NULL,
  lanes TEXT COLLATE "C",
  lease TEXT COLLATE "C",
  lease_until TEXT COLLATE "C",
  leased_to TEXT COLLATE "C",
  leased_at TEXT COLLATE "C",
  lease_prev TEXT COLLATE "C",
  leased_to_prev TEXT COLLATE "C",
  lease_prev_until TEXT COLLATE "C",
  needs BIGINT,
  odd BIGINT NOT NULL DEFAULT 0,
  producer TEXT COLLATE "C" NOT NULL DEFAULT '',
  initiator TEXT COLLATE "C",
  withdrawn_at TEXT COLLATE "C",
  result_id BIGINT,
  fact_engine TEXT COLLATE "C",
  fact_at TEXT COLLATE "C",
  FOREIGN KEY (id, verb) REFERENCES entity_compute_specs(id, verb),
  FOREIGN KEY (task_id, id) REFERENCES entity_compute_tasks(id, computation),
  -- Selection metadata cannot disagree with the referenced authoritative result.
  FOREIGN KEY (result_id, id, fact_engine, fact_at)
    REFERENCES entity_compute_results(id, computation, engine, accepted_at),
  CHECK ((result_id IS NULL AND fact_engine IS NULL AND fact_at IS NULL)
      OR (result_id IS NOT NULL AND fact_engine IS NOT NULL AND fact_at IS NOT NULL))
);
-- Reference prices are scoped to an engine and an approved calibration model.
CREATE TABLE IF NOT EXISTS state_compute_rcs_prices (
  engine TEXT COLLATE "C" NOT NULL,
  model TEXT COLLATE "C" NOT NULL,
  computation TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_specs(id) ON DELETE CASCADE,
  rcs_ms BIGINT NOT NULL CHECK (rcs_ms BETWEEN 1 AND 86400000),
  PRIMARY KEY (engine, model, computation)
);
CREATE INDEX IF NOT EXISTS compute_rcs_prices_computation ON state_compute_rcs_prices(computation);
-- A prediction is scoped to one reference model and expires independently of direct measurements.
CREATE TABLE IF NOT EXISTS state_compute_rcs_estimates (
  engine text COLLATE "C" NOT NULL,
  model text COLLATE "C" NOT NULL,
  family text COLLATE "C" NOT NULL,
  rcs_ms bigint CHECK (rcs_ms BETWEEN 1 AND 86400000),
  training integer NOT NULL,
  validation integer NOT NULL,
  reference_training integer NOT NULL,
  reference_validation integer NOT NULL,
  median_error double precision,
  tail_error double precision,
  bias double precision,
  refreshed_at text COLLATE "C" NOT NULL,
  expires_at text COLLATE "C" NOT NULL,
  PRIMARY KEY (engine,model,family)
);

CREATE OR REPLACE FUNCTION factory_rcs_family(text) RETURNS text LANGUAGE sql IMMUTABLE STRICT AS $$
  SELECT CASE WHEN length(j#>>'{record,weapon}') BETWEEN 1 AND 128
    AND length(j->>'ruler') BETWEEN 1 AND 256 AND length(j->>'mode') BETWEEN 1 AND 64
    THEN jsonb_build_array(j#>>'{record,weapon}',j->>'ruler',j->>'mode')::text END
  FROM (SELECT CASE WHEN $1 IS JSON OBJECT THEN $1::jsonb END j OFFSET 0) input
$$;

-- The same price sizes receipts, unexpired leases and FIFO candidates.
CREATE OR REPLACE FUNCTION factory_rcs_costs(text,text,text[],text)
RETURNS TABLE(computation text,rcs_ms bigint) LANGUAGE sql STABLE STRICT ROWS 500 AS $$
  WITH requested AS MATERIALIZED (SELECT DISTINCT unnest($3) AS id),
  prices AS MATERIALIZED (
    SELECT i.id,p.rcs_ms FROM requested i
    LEFT JOIN LATERAL (SELECT p.rcs_ms FROM state_compute_rcs_prices p
      WHERE p.engine=$1 AND p.model=$2 AND p.computation=i.id OFFSET 0) p ON true
  ), estimates AS MATERIALIZED (
    SELECT e.family,e.rcs_ms FROM state_compute_rcs_estimates e WHERE e.engine=$1 AND e.model=$2
      AND e.rcs_ms IS NOT NULL AND e.refreshed_at<=$4 AND e.expires_at>$4
  )
  SELECT id,rcs_ms FROM prices WHERE rcs_ms IS NOT NULL
  UNION ALL
  SELECT p.id,e.rcs_ms FROM prices p
    JOIN LATERAL (SELECT s.request FROM entity_compute_specs s WHERE s.id=p.id AND s.verb='simulate' OFFSET 0) s ON true
    JOIN estimates e ON e.family=factory_rcs_family(s.request)
    WHERE p.rcs_ms IS NULL
$$;

ALTER TABLE state_compute_scheduling ADD COLUMN IF NOT EXISTS zone BIGINT;
ALTER TABLE state_compute_scheduling ADD COLUMN IF NOT EXISTS zone_position BIGINT;
ALTER TABLE state_compute_scheduling ADD COLUMN IF NOT EXISTS required_capability TEXT COLLATE "C";
ALTER TABLE state_compute_scheduling ADD COLUMN IF NOT EXISTS required_engine TEXT COLLATE "C";
CREATE INDEX IF NOT EXISTS compute_scheduling_zone ON state_compute_scheduling
  (state,coalesce(zone,factory_default_zone(producer)),coalesce(zone_position,task_id),id);
CREATE INDEX IF NOT EXISTS compute_scheduling_order ON state_compute_scheduling(state, waits DESC, due_at, id);
CREATE INDEX IF NOT EXISTS compute_scheduling_holder ON state_compute_scheduling(leased_to);
CREATE INDEX IF NOT EXISTS compute_scheduling_lease ON state_compute_scheduling(lease);
CREATE INDEX IF NOT EXISTS compute_scheduling_open_lease_end ON state_compute_scheduling(lease_until)
  WHERE state='open' AND waits=0 AND lease_until IS NOT NULL;
CREATE INDEX IF NOT EXISTS compute_scheduling_fact_at ON state_compute_scheduling(fact_at, verb);
CREATE INDEX IF NOT EXISTS compute_scheduling_shadow_page ON state_compute_scheduling(fact_at, id)
  WHERE state IN ('fact', 'spot') AND fact_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS compute_scheduling_open_verb ON state_compute_scheduling(verb) WHERE state='open';
CREATE INDEX IF NOT EXISTS compute_scheduling_odd_at ON state_compute_scheduling(fact_at) WHERE odd=1;
CREATE INDEX IF NOT EXISTS compute_scheduling_dispatched ON state_compute_scheduling(id)
  WHERE state='open' AND verb='simulate' AND (leased_at IS NOT NULL OR lease IS NOT NULL);
CREATE INDEX IF NOT EXISTS compute_scheduling_withdrawn ON state_compute_scheduling(opened_at) WHERE state='withdrawn';
ALTER TABLE state_compute_scheduling SET (autovacuum_analyze_scale_factor=0, autovacuum_analyze_threshold=50000);

CREATE TABLE IF NOT EXISTS state_compute_order_stock_holds (
  task_id bigint PRIMARY KEY REFERENCES entity_compute_tasks(id),
  window_key text COLLATE "C" NOT NULL
);
REVOKE ALL ON state_compute_order_stock_holds FROM PUBLIC;

-- Promotion into a human-priority zone carries its own dispatch position.
CREATE OR REPLACE FUNCTION compute_order_stock_dispatchable(bigint,bigint) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT $2<3 OR NOT EXISTS(SELECT FROM state_compute_order_stock_holds WHERE task_id=$1)
$$;

CREATE OR REPLACE FUNCTION compute_open_task(text,text,text,text,boolean DEFAULT false) RETURNS bigint
LANGUAGE plpgsql AS $$
DECLARE held state_compute_scheduling%ROWTYPE; next_task bigint; next_generation bigint; cancelled text;
BEGIN
  PERFORM compute_order_cut_lock();
  SELECT * INTO held FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF NOT FOUND THEN RETURN NULL; END IF;
  cancelled:=compute_order_cancelled(held.id,held.task_id,coalesce(held.zone,factory_default_zone(held.producer)),coalesce(held.zone_position,held.task_id),held.state);
  IF cancelled IS NOT NULL THEN
    IF $2<>'new_user_request' THEN RETURN NULL; END IF;
    INSERT INTO record_compute_order_cancellations VALUES(held.id,held.task_id,cancelled,$4) ON CONFLICT DO NOTHING;
    UPDATE relation_task_consumers SET state='withdrawn',delivery_at=NULL WHERE question=held.id AND state='live';
    UPDATE state_build_workflow_nodes SET state='skipped',error='cancelled by order cut' WHERE computation=held.id AND task_id=held.task_id AND state='queued';
  END IF;
  IF held.state='open' AND NOT $5 THEN RETURN held.task_id; END IF;
  SELECT COALESCE(max(generation),0)+1 INTO next_generation FROM entity_compute_tasks WHERE computation=$1;
  INSERT INTO entity_compute_tasks(computation,generation,created_at,reason,requested_engine)
    VALUES ($1,next_generation,$4,$2,$3) RETURNING id INTO next_task;
  UPDATE state_compute_scheduling SET task_id=next_task,state='open',opened_at=$4,
    zone_position=CASE WHEN compute_round_occupied(held.id,held.task_id) THEN coalesce(held.zone_position,held.task_id) ELSE nextval('compute_queue_position') END,
    lease=NULL,lease_until=NULL,leased_to=NULL,leased_at=NULL,
    lease_prev=NULL,leased_to_prev=NULL,lease_prev_until=NULL,needs=NULL,odd=0,withdrawn_at=NULL,required_engine=NULL,
    result_id=CASE WHEN $5 THEN NULL ELSE result_id END,
    fact_engine=CASE WHEN $5 THEN NULL ELSE fact_engine END,
    fact_at=CASE WHEN $5 THEN NULL ELSE fact_at END WHERE id=$1;
  INSERT INTO relation_compute_task_sources(task_id,producer,ref,trigger_id,asked_at,payload,requirements)
    SELECT next_task,producer,ref,trigger_id,asked_at,payload,requirements FROM relation_compute_task_sources WHERE task_id=held.task_id AND cancelled IS NULL;
  IF $2 IN('official_correction','refused_evidence','input_invalidated') THEN
    INSERT INTO relation_compute_task_sources(task_id,producer,ref,trigger_id,asked_at,payload)
      VALUES(next_task,'system',$2||':'||$1,$2||':'||held.task_id::text,$4,
        jsonb_build_object('reason',$2,'previous_task',held.task_id,'requested_engine',$3)::text);
  END IF;
  IF $5 AND held.result_id IS NOT NULL THEN
    INSERT INTO record_compute_result_selections(computation,task_id,previous_result_id,reason,at)
      VALUES ($1,next_task,held.result_id,$2,$4);
  END IF;
  UPDATE state_build_workflow_nodes node SET task_id=next_task
    WHERE node.computation=$1 AND node.task_id=held.task_id AND node.state='queued'
      AND EXISTS(SELECT 1 FROM state_build_workflows f WHERE f.id=node.workflow AND f.state='active');
  RETURN next_task;
END $$;

CREATE OR REPLACE FUNCTION compute_register_tasks(text,text,text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE x record; held state_compute_scheduling%ROWTYPE; next_task bigint; spec entity_compute_specs%ROWTYPE;
BEGIN
  PERFORM compute_order_cut_lock();
  FOR x IN SELECT * FROM jsonb_to_recordset($1::jsonb) AS x(id text,verb text,request text,due_at text,
    lanes text,waits bigint,producer text,initiator text,zone bigint,position bigint,capability text) ORDER BY id LOOP
    INSERT INTO entity_compute_specs(id,verb,request) VALUES(x.id,x.verb,x.request) ON CONFLICT(id) DO NOTHING;
    SELECT * INTO spec FROM entity_compute_specs WHERE id=x.id FOR UPDATE;
    IF spec.verb IS DISTINCT FROM x.verb OR spec.request::jsonb IS DISTINCT FROM x.request::jsonb THEN
      RAISE EXCEPTION 'computation identity has different frozen input';
    END IF;
    SELECT * INTO held FROM state_compute_scheduling WHERE id=x.id FOR UPDATE;
    IF NOT FOUND THEN
      IF EXISTS(SELECT 1 FROM compute_order_cut() c WHERE $3<=c.cut_at AND coalesce(x.zone,factory_default_zone(x.producer))>=c.keep_zone
        AND EXISTS(SELECT 1 FROM entity_compute_tasks t WHERE t.computation=x.id AND t.id<=c.task_cutoff)) THEN CONTINUE;END IF;
      INSERT INTO entity_compute_tasks(computation,generation,created_at,reason,requested_engine)
        SELECT x.id,COALESCE(max(generation),0)+1,$3,'request',$2 FROM entity_compute_tasks WHERE computation=x.id
        RETURNING id INTO next_task;
      INSERT INTO state_compute_scheduling(id,verb,task_id,state,due_at,opened_at,lanes,waits,producer,initiator,zone,zone_position,required_capability)
        VALUES(x.id,x.verb,next_task,'open',x.due_at,$3,x.lanes,x.waits,x.producer,x.initiator,
          coalesce(x.zone,factory_default_zone(x.producer)),coalesce(x.position,nextval('compute_queue_position')),x.capability);
    ELSE
      IF compute_order_cancelled(held.id,held.task_id,coalesce(held.zone,factory_default_zone(held.producer)),coalesce(held.zone_position,held.task_id),held.state) IS NOT NULL THEN CONTINUE; END IF;
      IF held.state='withdrawn' AND NOT EXISTS(SELECT 1 FROM record_refusal_withdrawals WHERE question=x.id AND engine=$2) THEN
        PERFORM compute_open_task(x.id,'renewed_request',$2,$3);
        held.due_at:=x.due_at;
        held.waits:=x.waits;
        held.producer:=x.producer;
        held.initiator:=x.initiator;
      END IF;
      UPDATE state_compute_scheduling SET due_at=LEAST(held.due_at,x.due_at),
        required_capability=coalesce(required_capability,x.capability),
        zone=CASE WHEN held.state='withdrawn' THEN coalesce(x.zone,factory_default_zone(x.producer)) ELSE
          least(coalesce(held.zone,factory_default_zone(held.producer)),coalesce(x.zone,factory_default_zone(x.producer))) END,
        zone_position=CASE WHEN coalesce(x.zone,factory_default_zone(x.producer))<coalesce(held.zone,factory_default_zone(held.producer))
          THEN coalesce(x.position,nextval('compute_queue_position')) ELSE zone_position END,
        producer=CASE WHEN x.due_at<held.due_at THEN x.producer ELSE held.producer END,
        initiator=CASE WHEN x.due_at<held.due_at THEN x.initiator ELSE held.initiator END,
        waits=GREATEST(held.waits,x.waits),lanes=COALESCE(held.lanes,x.lanes) WHERE id=x.id;
    END IF;
  END LOOP;
END $$;

CREATE OR REPLACE FUNCTION compute_admit_tasks(text,text,text,text) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE s jsonb; d jsonb; prepared jsonb:='[]'; q record; source record; opened text[]:='{}'; previous_question text; affected text[]:='{}'; decision bigint; admitted jsonb:='[]';
BEGIN
  s := $1::jsonb; d := $2::jsonb;
  IF jsonb_typeof(s)<>'array' OR jsonb_typeof(d)<>'array' OR jsonb_array_length(s)>250
    OR jsonb_array_length(d)>250 OR $4 IS NULL THEN RAISE EXCEPTION 'invalid compute admission'; END IF;
  IF EXISTS(SELECT 1 FROM jsonb_array_elements(d) x WHERE
      coalesce(length(btrim(x->>'producer')),0)=0 OR coalesce(length(btrim(x->>'ref')),0)=0
      OR coalesce(length(btrim(x->>'trigger_id')),0)=0 OR coalesce(jsonb_typeof((x->>'payload')::jsonb),'null')<>'object'
      OR NOT EXISTS(SELECT 1 FROM jsonb_array_elements(s) y WHERE y->>'id'=x->>'question'))
    OR EXISTS(SELECT 1 FROM jsonb_array_elements(s) x WHERE NOT EXISTS(
      SELECT 1 FROM jsonb_array_elements(d) y WHERE y->>'question'=x->>'id'))
    THEN RAISE EXCEPTION 'a compute task requires a source'; END IF;
  PERFORM compute_order_cut_lock();
  IF EXISTS(SELECT 1 FROM record_compute_order_cut_activations) THEN
  d:=coalesce((SELECT jsonb_agg(value) FROM jsonb_array_elements(d) WHERE NOT compute_order_source_cancelled(
    value->>'question',value->>'producer',value->>'ref',value->>'trigger_id')),'[]'::jsonb);
  s:=coalesce((SELECT jsonb_agg(value) FROM jsonb_array_elements(s) x WHERE EXISTS(
    SELECT 1 FROM jsonb_array_elements(d) y WHERE y->>'question'=x.value->>'id')),'[]'::jsonb);
  FOR q IN SELECT * FROM jsonb_to_recordset(s) AS x(id text,producer text,zone bigint) ORDER BY id LOOP
    decision:=compute_order_admission(q.id,d,coalesce(q.zone,factory_default_zone(q.producer)),$4);
    IF decision=0 THEN CONTINUE; END IF;
    IF decision=2 THEN PERFORM compute_open_task(q.id,'new_user_request',$3,$4,true); END IF;
    admitted:=admitted||(SELECT jsonb_agg(value) FROM jsonb_array_elements(s) WHERE value->>'id'=q.id);
  END LOOP;
  s:=admitted;
  d:=coalesce((SELECT jsonb_agg(incoming.data) FROM jsonb_array_elements(d) incoming(data) WHERE EXISTS(
    SELECT 1 FROM jsonb_array_elements(s) chosen(data) WHERE chosen.data->>'id'=incoming.data->>'question')),'[]'::jsonb);
  IF jsonb_array_length(s)=0 THEN RETURN; END IF;
  END IF;
  FOR source IN SELECT value FROM jsonb_array_elements(s) ORDER BY coalesce((value->>'ordinal')::bigint,0) LOOP
    prepared:=prepared||jsonb_build_array(source.value||jsonb_build_object(
      'zone',(SELECT min(coalesce((y->>'zone')::bigint,factory_default_zone(y->>'producer')))
        FROM jsonb_array_elements(d) y WHERE y->>'question'=source.value->>'id'),
      'position',coalesce(
        (SELECT min((y->>'position')::bigint) FROM jsonb_array_elements(d) y
          WHERE y->>'question'=source.value->>'id' AND y->>'position' IS NOT NULL
            AND coalesce((y->>'zone')::bigint,factory_default_zone(y->>'producer'))=(
              SELECT min(coalesce((z->>'zone')::bigint,factory_default_zone(z->>'producer')))
              FROM jsonb_array_elements(d) z WHERE z->>'question'=source.value->>'id')),
        coalesce((source.value->>'position')::bigint,nextval('compute_queue_position')))));
  END LOOP;
  PERFORM compute_register_tasks(prepared::text,$3,$4);
  FOR q IN SELECT DISTINCT ON(x.id) x.id,x.reason,x.invalidate FROM jsonb_to_recordset(s) AS x(id text,force boolean,invalidate boolean,reason text)
      JOIN state_compute_scheduling a ON a.id=x.id WHERE
      (x.force AND a.state IN ('fact','spot'))
      OR (x.invalidate AND a.state IN ('open','disputed','nondeterministic','fact','spot')) ORDER BY x.id LOOP
    IF NOT EXISTS(SELECT 1 FROM jsonb_array_elements(d) x JOIN state_compute_scheduling a ON a.id=q.id
      JOIN entity_compute_tasks t ON t.computation=a.id
      JOIN relation_compute_task_sources p ON p.task_id=t.id AND p.producer=x->>'producer'
        AND p.ref=x->>'ref' AND p.trigger_id=x->>'trigger_id' WHERE x->>'question'=q.id) THEN
      PERFORM compute_open_task(q.id,CASE WHEN q.invalidate THEN 'input_invalidated' WHEN q.reason='retention_expired' THEN q.reason ELSE 'requested_recalculation' END,$3,$4,true);
      opened:=array_append(opened,q.id);
    END IF;
  END LOOP;
  UPDATE state_compute_scheduling target SET required_engine=nullif($3,'')
    FROM jsonb_to_recordset(s) x(id text,force boolean,invalidate boolean)
    WHERE target.id=x.id AND (x.force OR x.invalidate) AND nullif($3,'') IS NOT NULL
      AND EXISTS(SELECT 1 FROM jsonb_array_elements(d) incoming WHERE incoming->>'question'=target.id
        AND NOT EXISTS(SELECT 1 FROM relation_compute_task_sources previous JOIN entity_compute_tasks t ON t.id=previous.task_id
          WHERE t.computation=target.id AND previous.producer=incoming->>'producer' AND previous.ref=incoming->>'ref'
            AND previous.trigger_id=incoming->>'trigger_id'));
  FOR source IN SELECT * FROM jsonb_to_recordset(d) AS x(producer text,ref text,question text,
      trigger_id text,ordinal bigint,asked_at text,due_at text,waits bigint,payload text,initiator text,zone bigint,position bigint,force boolean,invalidate boolean)
      ORDER BY producer,ref,ordinal,trigger_id LOOP
    SELECT * INTO STRICT q FROM state_compute_scheduling WHERE id=source.question;
    SELECT question INTO previous_question FROM relation_task_consumers
      WHERE producer=source.producer AND ref=source.ref FOR UPDATE;
    IF previous_question IS NOT NULL THEN affected:=array_append(affected,previous_question); END IF;
    IF EXISTS(SELECT 1 FROM relation_compute_task_sources p WHERE p.task_id=q.task_id AND p.producer=source.producer
      AND p.ref=source.ref AND p.trigger_id=source.trigger_id AND
        (p.payload::jsonb IS DISTINCT FROM source.payload::jsonb)) THEN
      RAISE EXCEPTION 'compute source identity conflict' USING ERRCODE='23505';
    END IF;
    INSERT INTO relation_compute_task_sources(task_id,producer,ref,trigger_id,asked_at,payload,requirements)
      SELECT q.task_id,source.producer,source.ref,source.trigger_id,coalesce(source.asked_at,$4),source.payload,
        jsonb_build_object('force',coalesce(source.force,x.force,false),'invalidate',coalesce(source.invalidate,x.invalidate,false),'engine',$3,'zone',source.zone,'position',source.position)
      FROM jsonb_to_recordset(s) x(id text,force boolean,invalidate boolean) WHERE x.id=source.question
      ON CONFLICT DO NOTHING;
    INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at,waits,payload,initiator,delivery_at,zone,zone_position)
      VALUES(source.producer,source.ref,source.question,'live',coalesce(source.asked_at,$4),source.due_at,source.waits,source.payload,source.initiator,
        CASE WHEN q.state IN ('fact','spot') THEN $4 END,coalesce(source.zone,factory_default_zone(source.producer)),source.position)
      ON CONFLICT(producer,ref) DO UPDATE SET question=excluded.question,state='live',asked_at=excluded.asked_at,
        due_at=excluded.due_at,waits=excluded.waits,payload=excluded.payload,served_at=NULL,
        initiator=excluded.initiator,delivery_at=excluded.delivery_at,
        zone=CASE WHEN excluded.zone_position IS NOT NULL THEN excluded.zone
          WHEN relation_task_consumers.question=excluded.question AND relation_task_consumers.state='live'
            THEN least(relation_task_consumers.zone,excluded.zone) ELSE excluded.zone END,
        zone_position=CASE WHEN excluded.zone_position IS NOT NULL THEN excluded.zone_position
          WHEN relation_task_consumers.question=excluded.question AND relation_task_consumers.state='live'
            THEN relation_task_consumers.zone_position ELSE NULL END;
  END LOOP;
  PERFORM factory_restate(id) FROM (SELECT DISTINCT unnest(affected) id
    UNION SELECT value->>'id' FROM jsonb_array_elements(s)) changed ORDER BY id;
  INSERT INTO state_producer_compute_usage(producer,used)
    SELECT DISTINCT demand.value->>'producer',coalesce((SELECT min(used) FROM state_producer_compute_usage),0)
    FROM jsonb_array_elements(d) demand(value)
    WHERE NOT EXISTS (SELECT 1 FROM state_producer_compute_usage existing WHERE existing.producer=demand.value->>'producer')
    ON CONFLICT DO NOTHING;
END $$;

CREATE OR REPLACE FUNCTION compute_accept_result(text,bigint,text,text,text,text,text,bigint,text) RETURNS bigint
LANGUAGE plpgsql AS $$
DECLARE held state_compute_scheduling%ROWTYPE; result_key bigint;
BEGIN
  SELECT * INTO held FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF NOT FOUND OR $2 IS NULL OR held.task_id<>$2 OR held.state<>$3
    OR (held.required_engine IS NOT NULL AND held.required_engine<>$6) THEN
    RAISE EXCEPTION 'compute task changed before result acceptance' USING ERRCODE='40001';
  END IF;
  IF $4 NOT IN ('fact','spot') OR $5 IS NULL OR $6 IS NULL OR $7 IS NULL
     OR jsonb_typeof($9::jsonb)<>'array' THEN RAISE EXCEPTION 'invalid accepted result'; END IF;
  INSERT INTO entity_compute_results(computation,task_id,canon,engine,accepted_at)
    VALUES($1,$2,$5,$6,$7) RETURNING id INTO result_key;
  INSERT INTO record_compute_result_proofs(result_id,witnesses) VALUES(result_key,$9);
  UPDATE state_compute_scheduling SET result_id=result_key,fact_engine=$6,fact_at=$7,state=$4,odd=$8 WHERE id=$1;
  INSERT INTO record_compute_result_selections(computation,task_id,result_id,previous_result_id,reason,at)
    VALUES($1,$2,result_key,held.result_id,'accepted',$7);
  IF held.verb IN ('simulate_report','optimize_report') THEN PERFORM compute_select_report($1,$6,$7); END IF;
  RETURN result_key;
END $$;

CREATE OR REPLACE FUNCTION compute_withdrawn_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.state='withdrawn' THEN
    IF TG_OP='INSERT' OR OLD.state IS DISTINCT FROM NEW.state THEN
      NEW.withdrawn_at:=COALESCE(NEW.withdrawn_at,to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'));
    END IF;
  ELSE NEW.withdrawn_at:=NULL;
  END IF;
  IF TG_OP='UPDATE' AND NEW.state='open' AND OLD.state<>'open' AND NEW.task_id=OLD.task_id THEN
    RAISE EXCEPTION 'reopening requires a new compute task';
  END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS compute_withdrawn_at ON state_compute_scheduling;
CREATE TRIGGER compute_withdrawn_at BEFORE INSERT OR UPDATE ON state_compute_scheduling
  FOR EACH ROW EXECUTE FUNCTION compute_withdrawn_at();

CREATE TABLE IF NOT EXISTS relation_task_consumers (
  producer  TEXT COLLATE "C" NOT NULL,
  ref       TEXT COLLATE "C" NOT NULL,
  question  TEXT COLLATE "C" NOT NULL,
  -- live | served | withdrawn
  state     TEXT COLLATE "C" NOT NULL,
  asked_at  TEXT COLLATE "C" NOT NULL,
  due_at    TEXT COLLATE "C" NOT NULL,
  waits     BIGINT NOT NULL DEFAULT 0,
  -- What the producer's consumer needs back, which the factory never reads.
  payload   TEXT COLLATE "C" NOT NULL DEFAULT '{}',
  served_at TEXT COLLATE "C",
  PRIMARY KEY (producer, ref)
);
CREATE INDEX IF NOT EXISTS demands_by_question ON relation_task_consumers (question, state);
CREATE INDEX IF NOT EXISTS demands_producer_question ON relation_task_consumers (producer, question);
-- A ROW'S DEMAND BY ITS REF ALONE, whichever producer (worker/verify.js `mine`).
CREATE INDEX IF NOT EXISTS demands_by_ref ON relation_task_consumers (ref);
CREATE INDEX IF NOT EXISTS demands_live ON relation_task_consumers (state, producer);
-- THE QUESTIONS SOMEBODY STILL WAITS ON, a tenth of every demand: a redelivery
-- starts here, not from every settled question (worker/tasks.js `redeliver`).
CREATE INDEX IF NOT EXISTS demands_live_question ON relation_task_consumers (question) WHERE state = 'live';
ALTER TABLE relation_task_consumers ADD COLUMN IF NOT EXISTS delivery_at TEXT COLLATE "C";
ALTER TABLE relation_task_consumers ADD COLUMN IF NOT EXISTS zone BIGINT;
ALTER TABLE relation_task_consumers ADD COLUMN IF NOT EXISTS zone_position BIGINT;
DO $queue_zone$ BEGIN
  IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='state_compute_scheduling'::regclass AND conname='compute_zone_bounds') THEN
    ALTER TABLE state_compute_scheduling ADD CONSTRAINT compute_zone_bounds CHECK(zone BETWEEN 0 AND 99) NOT VALID;
  END IF;
  IF NOT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='relation_task_consumers'::regclass AND conname='consumer_zone_bounds') THEN
    ALTER TABLE relation_task_consumers ADD CONSTRAINT consumer_zone_bounds CHECK(zone BETWEEN 0 AND 99) NOT VALID;
  END IF;
END $queue_zone$;
CREATE INDEX IF NOT EXISTS demands_delivery ON relation_task_consumers (delivery_at, question) WHERE state = 'live' AND delivery_at IS NOT NULL;
-- THE LIVE DEMANDS PAST DUE, a thousand of a million and a half (worker/tasks.js
-- `audit`): the planner prices `due_at` over every state, where served rows are
-- all past due, so without its own index it scans every live row.
CREATE INDEX IF NOT EXISTS demands_live_due ON relation_task_consumers (due_at) WHERE state = 'live';

CREATE TABLE IF NOT EXISTS record_candidate_answers (
  id         BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  question   TEXT COLLATE "C" NOT NULL,
  task_id    BIGINT REFERENCES entity_compute_tasks(id),
  origin     TEXT COLLATE "C" NOT NULL DEFAULT 'native',
  engine     TEXT COLLATE "C" NOT NULL,
  -- THE WITNESS: its device id, its owner then (the device itself when unclaimed),
  -- the salted hash of its network (verify.js `netOf`), and whether it is official.
  device     TEXT COLLATE "C" NOT NULL,
  owner      TEXT COLLATE "C" NOT NULL,
  net        TEXT COLLATE "C" NOT NULL DEFAULT '',
  official   BIGINT NOT NULL DEFAULT 0,
  -- The verb's canonical answer, which agreement compares byte for byte, and the
  -- whole result the consumers read (a build, a score).
  canon      TEXT COLLATE "C" NOT NULL,
  result     TEXT COLLATE "C" NOT NULL,
  work       BIGINT NOT NULL,
  compute_ms BIGINT,
  at         TEXT COLLATE "C" NOT NULL,
  -- 1 when it is one of a fact's witnesses, credited; 2 COVERED, an agreeing
  -- answer whose owner or network a witness already is, never to be paid
  -- (worker/tasks.js `repay`); `void` when its witness was refused, after
  -- which it counts for nothing.
  credited   BIGINT NOT NULL DEFAULT 0,
  void       BIGINT NOT NULL DEFAULT 0,
  -- WHAT IT COST, to fit what a point is worth and never credited: the engine's
  -- work counts (`WORK_COUNTERS`, and a search's own), and the cores it ran on.
  counts     TEXT COLLATE "C",
  lanes      BIGINT
);
ALTER TABLE record_candidate_answers ADD COLUMN IF NOT EXISTS credit_work BIGINT;
ALTER TABLE record_candidate_answers ADD COLUMN IF NOT EXISTS credit_position BIGINT;
ALTER TABLE entity_compute_devices ADD COLUMN IF NOT EXISTS calculations BIGINT NOT NULL DEFAULT 0;
ALTER TABLE entity_compute_devices ADD COLUMN IF NOT EXISTS verifications BIGINT NOT NULL DEFAULT 0;
ALTER TABLE record_hourly_compute_totals ADD COLUMN IF NOT EXISTS calculations BIGINT NOT NULL DEFAULT 0;
ALTER TABLE record_hourly_compute_totals ADD COLUMN IF NOT EXISTS verifications BIGINT NOT NULL DEFAULT 0;
CREATE TABLE IF NOT EXISTS record_recent_compute_credits (
  answer_id BIGINT PRIMARY KEY,
  verifier TEXT COLLATE "C" NOT NULL,
  credited_at TEXT COLLATE "C" NOT NULL,
  position BIGINT NOT NULL,
  work BIGINT NOT NULL,
  kind TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS recent_credits_device ON record_recent_compute_credits(verifier,credited_at DESC,answer_id DESC);
CREATE INDEX IF NOT EXISTS recent_credits_expiry ON record_recent_compute_credits(credited_at);
ALTER TABLE record_candidate_answers ADD COLUMN IF NOT EXISTS credit_at TEXT COLLATE "C";
CREATE INDEX IF NOT EXISTS answers_credit_pending ON record_candidate_answers (credit_at, id)
  WHERE credit_work IS NOT NULL AND credited = 0 AND void = 0 AND official = 0;
CREATE INDEX IF NOT EXISTS answers_by_question ON record_candidate_answers (question, engine);
CREATE INDEX IF NOT EXISTS answers_by_device ON record_candidate_answers (device, at);
-- A DEVICE'S ANSWERS THAT EARNED NOTHING, the ledger's few among its many
-- (worker/contribution.js `ledgerOf`).
CREATE INDEX IF NOT EXISTS answers_unpaid_by_device ON record_candidate_answers (device, at) WHERE credited = 0 AND official = 0;
-- ONE VOLUNTEER ANSWER per question, device and engine: a send repeated or raced
-- is one witness, never two rows (worker/tasks.js `recordMany`). Official
-- witnesses may answer a question again, so they are left out.
CREATE UNIQUE INDEX IF NOT EXISTS answers_once ON record_candidate_answers (task_id, device, engine) WHERE official = 0;
-- WHEN AN ENGINE'S UNIT OF WORK BEGAN, one seek (worker/fair.js `tableOf`).
CREATE INDEX IF NOT EXISTS answers_by_engine ON record_candidate_answers (engine, at);
-- THE ANSWERS OF THE LAST HOURS, whatever engine, and their questions without
-- a visit to the table (worker/tasks.js `audit`): `answers_by_engine` holds `at`
-- second, so a time range alone walked all of it, past the role's timeout.
CREATE INDEX IF NOT EXISTS answers_by_at ON record_candidate_answers (at, question);

CREATE TABLE IF NOT EXISTS relation_task_answer_evidence (
  task_id BIGINT NOT NULL REFERENCES entity_compute_tasks(id),
  answer_id BIGINT NOT NULL REFERENCES record_candidate_answers(id) ON DELETE CASCADE,
  role TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (task_id,answer_id)
);
CREATE INDEX IF NOT EXISTS task_answer_evidence_by_answer ON relation_task_answer_evidence(answer_id);
CREATE OR REPLACE VIEW state_compute_candidate_answers AS
  SELECT a.* FROM record_candidate_answers a JOIN relation_task_answer_evidence e ON e.answer_id=a.id
    JOIN state_compute_scheduling s ON s.task_id=e.task_id AND s.id=a.question;
CREATE OR REPLACE FUNCTION compute_answer_task() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_OP='INSERT' AND NEW.task_id IS NULL THEN
    SELECT task_id INTO NEW.task_id FROM state_compute_scheduling WHERE id=NEW.question FOR UPDATE;
    IF EXISTS(SELECT 1 FROM record_compute_task_reissues WHERE computation=NEW.question) THEN
      RAISE EXCEPTION 'reissued computation requires a captured task' USING ERRCODE='40001'; END IF;
  END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS compute_answer_task ON record_candidate_answers;
CREATE TRIGGER compute_answer_task BEFORE INSERT ON record_candidate_answers
  FOR EACH ROW EXECUTE FUNCTION compute_answer_task();
CREATE OR REPLACE FUNCTION compute_answer_evidence() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.task_id IS NOT NULL THEN
    INSERT INTO relation_task_answer_evidence(task_id,answer_id,role) VALUES(NEW.task_id,NEW.id,'submission') ON CONFLICT DO NOTHING;
  END IF;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS compute_answer_evidence ON record_candidate_answers;
CREATE TRIGGER compute_answer_evidence AFTER INSERT ON record_candidate_answers
  FOR EACH ROW EXECUTE FUNCTION compute_answer_evidence();
CREATE OR REPLACE FUNCTION compute_carried_evidence() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.reason='engine_recalibration' THEN
    INSERT INTO relation_task_answer_evidence(task_id,answer_id,role)
      SELECT NEW.id,a.id,'previous_engine' FROM state_compute_scheduling s
        JOIN relation_task_answer_evidence e ON e.task_id=s.task_id
        JOIN record_candidate_answers a ON a.id=e.answer_id
      WHERE s.id=NEW.computation AND a.engine IS DISTINCT FROM NEW.requested_engine AND a.void=0 ON CONFLICT DO NOTHING;
  END IF;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS compute_carried_evidence ON entity_compute_tasks;
CREATE TRIGGER compute_carried_evidence AFTER INSERT ON entity_compute_tasks
  FOR EACH ROW EXECUTE FUNCTION compute_carried_evidence();
-- AN OPEN QUESTION A VOLUNTEER HAS ANSWERED, on any engine: one more agreeing
-- answer makes it a fact, so a pack hands these out first (sync.sql
-- `factory_take`). Kept by the triggers in sync.sql, a row while its question
-- is open, so the pick reads a few thousand rows, never every answer.
CREATE TABLE IF NOT EXISTS state_task_answer_heads (
  question TEXT COLLATE "C" NOT NULL,
  engine   TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (question, engine)
);
DROP INDEX IF EXISTS led_questions_by_engine;

-- WHAT THE WATCHDOG SAID, a round at most hourly, one row a finding under one
-- `at` (worker/factory.js `watchdog`): read here by whoever fixes it, never
-- sent to anyone. Kept thirty days.
CREATE TABLE IF NOT EXISTS record_monitor_findings (
  at    TEXT COLLATE "C" NOT NULL,
  cause TEXT COLLATE "C" NOT NULL,
  said  TEXT NOT NULL,
  PRIMARY KEY (cause, at)
);

-- THE FACTORY'S DIALS (worker/dials.js): a value the owner set, overriding the
-- code's default within the code's bounds, and every change ever made to one.
CREATE TABLE IF NOT EXISTS state_factory_parameters (
  name   TEXT COLLATE "C" PRIMARY KEY,
  value  DOUBLE PRECISION NOT NULL,
  set_by TEXT COLLATE "C" NOT NULL,
  set_at TEXT COLLATE "C" NOT NULL
);
CREATE TABLE IF NOT EXISTS record_factory_parameter_changes (
  id           BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  name         TEXT COLLATE "C" NOT NULL,
  value_before DOUBLE PRECISION,
  value_after  DOUBLE PRECISION NOT NULL,
  set_by       TEXT COLLATE "C" NOT NULL,
  set_at       TEXT COLLATE "C" NOT NULL
);
CREATE INDEX IF NOT EXISTS factory_dial_log_by_name ON record_factory_parameter_changes (name, set_at);

-- THE SETTLER'S TABLES (worker/settler.js, scripts/factoryd.mjs; docs/BOARD.md
-- §"The settler"). The daemon beside the database writes them; while it runs in
-- shadow nothing the worker decides reads them.
-- A QUESTION WITH NEW ANSWERS, waiting for the settler (dial `settle_async`).
-- `claim` is the pass settling it; an answer landing meanwhile clears it, so the
-- pass that read before that answer does not take the row away unsettled.
CREATE TABLE IF NOT EXISTS state_pending_verifications (
  question   TEXT COLLATE "C" NOT NULL,
  engine     TEXT COLLATE "C" NOT NULL,
  peer       TEXT COLLATE "C" NOT NULL DEFAULT '',
  joined     BIGINT NOT NULL DEFAULT 0,
  queued_at  TEXT COLLATE "C" NOT NULL,
  claim      TEXT COLLATE "C",
  claimed_at TEXT COLLATE "C",
  PRIMARY KEY (question, engine, peer)
);
ALTER TABLE state_pending_verifications ADD COLUMN IF NOT EXISTS claim TEXT COLLATE "C";
ALTER TABLE state_pending_verifications ADD COLUMN IF NOT EXISTS claimed_at TEXT COLLATE "C";
CREATE INDEX IF NOT EXISTS settle_queue_by_age ON state_pending_verifications (queued_at);
CREATE TABLE IF NOT EXISTS state_task_pipeline_controls (
  name TEXT COLLATE "C" PRIMARY KEY,
  paused BOOLEAN NOT NULL DEFAULT false,
  changed_at TEXT COLLATE "C" NOT NULL,
  changed_by TEXT COLLATE "C" NOT NULL
);
CREATE TABLE IF NOT EXISTS state_task_pipeline_progress (
  name TEXT COLLATE "C" PRIMARY KEY,
  at TEXT COLLATE "C" NOT NULL,
  processed BIGINT NOT NULL DEFAULT 0,
  failures BIGINT NOT NULL DEFAULT 0,
  elapsed_ms DOUBLE PRECISION NOT NULL DEFAULT 0,
  runtime TEXT COLLATE "C" NOT NULL,
  error TEXT
);
CREATE OR REPLACE FUNCTION task_pipeline_notify() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_NARGS=0 THEN PERFORM pg_notify('wfsim_task_pipeline',NEW.name);
  ELSE PERFORM pg_notify('wfsim_task_pipeline',TG_ARGV[0]); END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS pipeline_control_resumed ON state_task_pipeline_controls;
CREATE TRIGGER pipeline_control_resumed AFTER INSERT OR UPDATE OF paused ON state_task_pipeline_controls
  FOR EACH ROW WHEN(NOT NEW.paused) EXECUTE FUNCTION task_pipeline_notify();
DROP TRIGGER IF EXISTS pipeline_verification_ready ON state_pending_verifications;
CREATE TRIGGER pipeline_verification_ready AFTER INSERT OR UPDATE ON state_pending_verifications
  FOR EACH ROW WHEN(NEW.claim IS NULL) EXECUTE FUNCTION task_pipeline_notify('verification');
DROP TRIGGER IF EXISTS pipeline_delivery_ready ON relation_task_consumers;
CREATE TRIGGER pipeline_delivery_ready AFTER INSERT OR UPDATE OF delivery_at,state ON relation_task_consumers
  FOR EACH ROW WHEN(NEW.state='live' AND NEW.delivery_at IS NOT NULL) EXECUTE FUNCTION task_pipeline_notify('delivery');
DROP TRIGGER IF EXISTS pipeline_contribution_ready ON record_candidate_answers;
CREATE TRIGGER pipeline_contribution_ready AFTER INSERT OR UPDATE OF credit_work ON record_candidate_answers
  FOR EACH ROW WHEN(NEW.credit_work IS NOT NULL AND NEW.credited=0 AND NEW.void=0 AND NEW.official=0)
  EXECUTE FUNCTION task_pipeline_notify('contribution');
-- THE FACTORY AT ONE MOMENT, one row: what is open and who is on, and the
-- daemon's own heartbeat and the commit it runs.
CREATE TABLE IF NOT EXISTS state_factory_snapshot (
  id                 BIGINT PRIMARY KEY CHECK (id = 1),
  at                 TEXT COLLATE "C" NOT NULL,
  engine             TEXT COLLATE "C",
  release            TEXT COLLATE "C",
  open               BIGINT NOT NULL,
  urgent             BIGINT NOT NULL,
  asking             BIGINT NOT NULL,
  computing          BIGINT NOT NULL,
  queue_rows         BIGINT NOT NULL,
  settle_queue_rows  BIGINT NOT NULL,
  daemon_at          TEXT COLLATE "C" NOT NULL,
  daemon_commit      TEXT COLLATE "C" NOT NULL
);
-- THE FAIR-SHARE TABLE (worker/fair.js `tableOf`) as the daemon worked it out,
-- per engine and account, and when.
CREATE TABLE IF NOT EXISTS state_compute_fair_shares (
  engine  TEXT COLLATE "C" NOT NULL,
  account TEXT COLLATE "C" NOT NULL,
  target  DOUBLE PRECISION NOT NULL,
  share   DOUBLE PRECISION NOT NULL,
  ratio   DOUBLE PRECISION NOT NULL,
  at      TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (engine, account)
);
-- WHAT THE SETTLER FOUND, one row per kind, its body JSON: the shadow's
-- comparisons, and later the findings the watchdog tells the owner.
CREATE TABLE IF NOT EXISTS state_factory_findings (
  kind TEXT COLLATE "C" PRIMARY KEY,
  body TEXT COLLATE "C" NOT NULL,
  at   TEXT COLLATE "C" NOT NULL
);
-- PROTOCOL 8 (worker/sync.js). A database laid before it gains the column here.
ALTER TABLE entity_compute_devices ADD COLUMN IF NOT EXISTS next_at TEXT COLLATE "C";
-- A QUESTION A CLIENT'S ENGINE REFUSED (`/api/board/order` answered ok: false),
-- by device and engine: not handed to that device again, and withdrawn once
-- `refusals_to_withdraw` owners refused it on the served engine.
CREATE TABLE IF NOT EXISTS record_engine_refusals (
  question TEXT COLLATE "C" NOT NULL,
  device   TEXT COLLATE "C" NOT NULL,
  owner    TEXT COLLATE "C" NOT NULL,
  engine   TEXT COLLATE "C" NOT NULL,
  step     TEXT COLLATE "C" NOT NULL,
  at       TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (question, device, engine)
);
CREATE INDEX IF NOT EXISTS engine_refusals_by_engine ON record_engine_refusals (question, engine);
-- …AND A QUESTION THEY WITHDREW, which the watchdog tells the owner.
CREATE TABLE IF NOT EXISTS record_refusal_withdrawals (
  question TEXT COLLATE "C" PRIMARY KEY,
  engine   TEXT COLLATE "C" NOT NULL,
  owners   BIGINT NOT NULL,
  at       TEXT COLLATE "C" NOT NULL
);
-- FAIR SHARE BETWEEN PRODUCERS (worker/tasks.js §"Order", docs/BOARD.md
-- §"Fair share between producers"): a question's PRODUCER is its earliest-due
-- live demand's, kept where `due_at` is; each producer's head is one probe.
ALTER TABLE state_compute_scheduling ADD COLUMN IF NOT EXISTS producer TEXT COLLATE "C" NOT NULL DEFAULT '';
-- WHO ASKED (docs/BOARD.md §"Who asked"): 'system', 'anonymous', 'user:<code>' or
-- 'bot:<code>', NULL where it was not recorded. A question's is its earliest-due
-- live demand's, as its producer is; a code is erased once the ask is over.
ALTER TABLE state_compute_scheduling ADD COLUMN IF NOT EXISTS initiator TEXT COLLATE "C";
ALTER TABLE relation_task_consumers ADD COLUMN IF NOT EXISTS initiator TEXT COLLATE "C";
-- HOW FAR A PASS OVER TIME HAS READ, by name (worker/tasks.js `redeliver`).
CREATE TABLE IF NOT EXISTS state_factory_progress (
  name    TEXT COLLATE "C" PRIMARY KEY,
  through TEXT COLLATE "C" NOT NULL
);

-- MERIT SPENT ON A ROW (docs/BOARD.md §"Merit priority"): the demand it moved,
-- the code that paid, the price held, and the deadline it had (`natural_due`)
-- and was given (`boosted_due`). `state` held → charged | refunded, and a
-- settled hold keeps no code.
CREATE TABLE IF NOT EXISTS state_compute_priority_holds (
  id          BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  producer    TEXT COLLATE "C" NOT NULL,
  ref         TEXT COLLATE "C" NOT NULL,
  code        TEXT COLLATE "C" NOT NULL,
  price       BIGINT NOT NULL,
  natural_due TEXT COLLATE "C" NOT NULL,
  boosted_due TEXT COLLATE "C" NOT NULL,
  at          TEXT COLLATE "C" NOT NULL,
  state       TEXT COLLATE "C" NOT NULL DEFAULT 'held'
);
CREATE INDEX IF NOT EXISTS merit_holds_held ON state_compute_priority_holds (state, at) WHERE state = 'held';

CREATE TABLE IF NOT EXISTS state_merit_priority_tasks (
  id             BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  computation    TEXT COLLATE "C" NOT NULL,
  task_id        BIGINT NOT NULL,
  source_kind    TEXT COLLATE "C" NOT NULL CHECK (source_kind IN ('personal', 'campaign')),
  source_ref     TEXT COLLATE "C" NOT NULL,
  payer_code     TEXT COLLATE "C" NOT NULL,
  ruler          TEXT COLLATE "C" NOT NULL DEFAULT '',
  mode           TEXT COLLATE "C" NOT NULL DEFAULT '',
  reserved_merit BIGINT NOT NULL CHECK (reserved_merit > 0),
  actual_merit   BIGINT CHECK (actual_merit IS NULL OR actual_merit >= 0),
  state          TEXT COLLATE "C" NOT NULL DEFAULT 'staged' CHECK (state IN ('staged', 'promoted', 'charged', 'refunded')),
  created_at     TEXT COLLATE "C" NOT NULL,
  promoted_at    TEXT COLLATE "C",
  settled_at     TEXT COLLATE "C",
  UNIQUE (computation, task_id)
);
CREATE INDEX IF NOT EXISTS merit_priority_staged ON state_merit_priority_tasks (source_kind, id) WHERE state = 'staged';
CREATE INDEX IF NOT EXISTS merit_priority_active ON state_merit_priority_tasks (state, created_at) WHERE state IN ('staged', 'promoted');

DO $merit_priority_grants$
BEGIN
  IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'wfsim_factoryd') THEN
    GRANT SELECT, INSERT, UPDATE ON state_merit_priority_tasks TO wfsim_factoryd;
    GRANT USAGE, SELECT ON SEQUENCE state_merit_priority_tasks_id_seq TO wfsim_factoryd;
  END IF;
END $merit_priority_grants$;
-- …THE CODES STILL KEPT, found without a scan by the pass that erases them.
CREATE INDEX IF NOT EXISTS questions_coded ON state_compute_scheduling (state) WHERE initiator LIKE 'user:%' OR initiator LIKE 'bot:%';
CREATE INDEX IF NOT EXISTS demands_coded ON relation_task_consumers (state) WHERE initiator LIKE 'user:%' OR initiator LIKE 'bot:%';
CREATE INDEX IF NOT EXISTS questions_by_producer ON state_compute_scheduling (state, producer, waits DESC, due_at, id);
-- …AND WHAT EACH HAS USED: compute charged at hand-out (`used`, ms over
-- `weight`), at `answer_ms`, the running mean of its answers' fights.
CREATE TABLE IF NOT EXISTS state_producer_compute_usage (
  producer  TEXT COLLATE "C" PRIMARY KEY,
  used      DOUBLE PRECISION NOT NULL DEFAULT 0,
  answer_ms DOUBLE PRECISION NOT NULL DEFAULT 0,
  weight    DOUBLE PRECISION NOT NULL DEFAULT 1
);

-- A browser secret owns a request; reports are shared immutable factory facts.
CREATE TABLE IF NOT EXISTS entity_user_calculation_requests (
  id TEXT COLLATE "C" PRIMARY KEY,
  task TEXT COLLATE "C" NOT NULL,
  owner TEXT COLLATE "C" NOT NULL,
  kind TEXT COLLATE "C" NOT NULL,
  engine TEXT COLLATE "C" NOT NULL,
  question TEXT COLLATE "C" NOT NULL,
  state TEXT COLLATE "C" NOT NULL,
  created_at TEXT COLLATE "C" NOT NULL,
  completed_at TEXT COLLATE "C",
  expires_at TEXT COLLATE "C" NOT NULL
);
ALTER TABLE entity_user_calculation_requests ADD COLUMN IF NOT EXISTS result_engine TEXT COLLATE "C";
CREATE INDEX IF NOT EXISTS user_calculations_owner ON entity_user_calculation_requests (owner, state);
CREATE INDEX IF NOT EXISTS user_calculations_expiry ON entity_user_calculation_requests (expires_at);
CREATE OR REPLACE FUNCTION compute_admit_user_request(text,text,text,text,text,text,text,text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE stored entity_user_calculation_requests%ROWTYPE;
BEGIN
  PERFORM pg_advisory_xact_lock(hashtextextended('user-calculation:'||$1,0));
  IF EXISTS(SELECT 1 FROM state_request_cancellation_tombstones WHERE id=$1 AND owner=$3) THEN
    RAISE EXCEPTION 'user calculation already cancelled';
  END IF;
  INSERT INTO entity_user_calculation_requests(id,task,owner,kind,engine,question,state,created_at,expires_at)
    VALUES($1,$2,$3,$4,$5,$6,'waiting',$7,$8) ON CONFLICT(id) DO NOTHING;
  SELECT * INTO stored FROM entity_user_calculation_requests WHERE id=$1 FOR UPDATE;
  IF stored.task<>$2 OR stored.owner<>$3 OR stored.question<>$6 THEN
    RAISE EXCEPTION 'user calculation identity conflict' USING ERRCODE='23505';
  END IF;
END $$;
CREATE OR REPLACE FUNCTION compute_cancel_user_request(text,text,text,text) RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE changed bigint;
BEGIN
  PERFORM pg_advisory_xact_lock(hashtextextended('user-calculation:'||$1,0));
  INSERT INTO state_request_cancellation_tombstones(id,owner,expires_at) VALUES($1,$2,$4) ON CONFLICT DO NOTHING;
  UPDATE entity_user_calculation_requests SET state='cancelled',completed_at=$3 WHERE id=$1 AND owner=$2 AND state='waiting';
  GET DIAGNOSTICS changed=ROW_COUNT;
  RETURN changed>0;
END $$;
UPDATE entity_user_calculation_requests SET expires_at=to_char(((CASE WHEN state='succeeded' THEN COALESCE(completed_at,created_at)
  ELSE created_at END)::timestamptz + interval '14 days') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
  WHERE kind IN ('optimization','appraisal') AND expires_at>to_char(((CASE WHEN state='succeeded' THEN COALESCE(completed_at,created_at)
    ELSE created_at END)::timestamptz + interval '14 days') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"');
CREATE TABLE IF NOT EXISTS entity_calculation_reports (
  id BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
  result_id BIGINT UNIQUE REFERENCES entity_compute_results(id) ON DELETE CASCADE,
  question TEXT COLLATE "C" NOT NULL,
  engine TEXT COLLATE "C" NOT NULL,
  at TEXT COLLATE "C" NOT NULL,
  origin TEXT COLLATE "C" NOT NULL DEFAULT 'accepted',
  body TEXT COLLATE "C",
  UNIQUE (id,question,engine,at),
  FOREIGN KEY (result_id,question,engine,at) REFERENCES entity_compute_results(id,computation,engine,accepted_at),
  CHECK ((origin='accepted' AND result_id IS NOT NULL AND body IS NULL)
    OR (origin='imported' AND result_id IS NULL AND body IS NOT NULL))
);
CREATE TABLE IF NOT EXISTS state_calculation_report_selection (
  question TEXT COLLATE "C" NOT NULL,
  engine TEXT COLLATE "C" NOT NULL,
  report_id BIGINT NOT NULL,
  at TEXT COLLATE "C" NOT NULL,
  retained_from TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (question,engine),
  FOREIGN KEY (report_id,question,engine,at) REFERENCES entity_calculation_reports(id,question,engine,at) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS relation_calculation_report_access (
  id TEXT COLLATE "C" PRIMARY KEY,
  owner TEXT COLLATE "C" NOT NULL,
  question TEXT COLLATE "C" NOT NULL,
  engine TEXT COLLATE "C" NOT NULL,
  task TEXT COLLATE "C" NOT NULL,
  kind TEXT COLLATE "C" NOT NULL,
  created_at TEXT COLLATE "C" NOT NULL,
  completed_at TEXT COLLATE "C" NOT NULL,
  expires_at TEXT COLLATE "C" NOT NULL
);
CREATE INDEX IF NOT EXISTS report_access_by_result ON relation_calculation_report_access(question,engine,expires_at);
CREATE INDEX IF NOT EXISTS report_access_by_owner ON relation_calculation_report_access(owner,id);
CREATE INDEX IF NOT EXISTS report_access_expiry ON relation_calculation_report_access(expires_at);
CREATE OR REPLACE VIEW state_current_calculation_reports AS
  SELECT h.question,h.engine,CASE WHEN p.origin='accepted' THEN (r.canon::jsonb->'report')::text ELSE p.body END AS result,
    h.at,h.report_id,h.retained_from,p.origin
    FROM state_calculation_report_selection h JOIN entity_calculation_reports p ON p.id=h.report_id
      LEFT JOIN entity_compute_results r ON r.id=p.result_id;
CREATE OR REPLACE FUNCTION compute_select_report(text,text,text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE selected entity_compute_results%ROWTYPE; report_key bigint; renewed boolean;
BEGIN
  SELECT r.* INTO selected FROM state_compute_scheduling s JOIN entity_compute_results r ON r.id=s.result_id
    WHERE s.id=$1 AND r.engine=$2 AND r.accepted_at=$3 FOR UPDATE OF s;
  IF NOT FOUND OR jsonb_typeof(selected.canon::jsonb->'report') NOT IN ('object','array') THEN
    RAISE EXCEPTION 'report must reference the currently accepted output';
  END IF;
  SELECT reason='retention_expired' INTO renewed FROM entity_compute_tasks WHERE id=selected.task_id;
  INSERT INTO entity_calculation_reports(result_id,question,engine,at) VALUES(selected.id,$1,$2,$3) ON CONFLICT(result_id) DO NOTHING;
  SELECT id INTO report_key FROM entity_calculation_reports WHERE result_id=selected.id;
  INSERT INTO state_calculation_report_selection(question,engine,report_id,at,retained_from) VALUES($1,$2,report_key,$3,$3)
    ON CONFLICT(question,engine) DO UPDATE SET report_id=excluded.report_id,at=excluded.at,
      retained_from=CASE WHEN renewed AND state_calculation_report_selection.report_id<>excluded.report_id
        THEN excluded.retained_from ELSE state_calculation_report_selection.retained_from END;
END $$;

CREATE TABLE IF NOT EXISTS state_request_cancellation_tombstones (
  id TEXT COLLATE "C" NOT NULL,
  owner TEXT COLLATE "C" NOT NULL,
  expires_at TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (id, owner)
);

-- Public provenance contains equipment ids and witnesses, never a private request or report.
CREATE TABLE IF NOT EXISTS state_public_computation_summaries (
  question TEXT COLLATE "C" PRIMARY KEY,
  kind TEXT COLLATE "C" NOT NULL,
  engine TEXT COLLATE "C" NOT NULL,
  weapon TEXT COLLATE "C",
  completed_at TEXT COLLATE "C" NOT NULL,
  expires_at TEXT COLLATE "C" NOT NULL
);
CREATE INDEX IF NOT EXISTS computation_records_expiry ON state_public_computation_summaries (expires_at);
CREATE TABLE IF NOT EXISTS relation_computation_witnesses (
  question TEXT COLLATE "C" NOT NULL REFERENCES state_public_computation_summaries(question) ON DELETE CASCADE,
  owner TEXT COLLATE "C" NOT NULL,
  device TEXT COLLATE "C" NOT NULL,
  official BIGINT NOT NULL,
  completed_at TEXT COLLATE "C" NOT NULL,
  credited_at TEXT COLLATE "C" NOT NULL,
  position BIGINT NOT NULL,
  PRIMARY KEY (question, device)
);
CREATE INDEX IF NOT EXISTS computation_witnesses_owner ON relation_computation_witnesses (owner, question);
CREATE INDEX IF NOT EXISTS computation_witnesses_device ON relation_computation_witnesses (device, question);

-- Source checks follow durable business requests and plans, independent of initiator labels.
CREATE OR REPLACE FUNCTION compute_source_exists(text,text,text,text) RETURNS boolean LANGUAGE plpgsql STABLE AS $$
DECLARE p jsonb;
BEGIN
  IF $1='build_workflow' THEN
    RETURN EXISTS(SELECT 1 FROM state_build_workflow_nodes n JOIN entity_build_workflows f ON f.id=n.workflow
      WHERE n.workflow=split_part($2,'|',1) AND n.id=split_part($2,'|',2) AND n.definition->>'computation'=$4);
  END IF;
  IF $1='user_calculation' THEN RETURN EXISTS(SELECT 1 FROM entity_user_calculation_requests t WHERE t.id=$2 AND t.question=$4);
  ELSIF $1='family_build' THEN RETURN EXISTS(SELECT 1 FROM entity_family_search_requests t WHERE t.id=$2);
  ELSIF $1 IN ('chat','survey') THEN RETURN EXISTS(SELECT 1 FROM entity_appraisal_requests a WHERE a.code=$2 AND a.request IS NOT NULL);
  END IF;
  BEGIN p:=$3::jsonb; EXCEPTION WHEN invalid_text_representation THEN RETURN false; END;
  IF $1='board_review' THEN RETURN EXISTS(SELECT 1 FROM entity_measurement_reviews r WHERE r.id=p->>'review' AND r.ref=$2 AND r.question=$4);
  ELSIF $1='board_order' THEN
    RETURN to_regclass('relation_board_order_items') IS NOT NULL
      AND EXISTS(SELECT 1 FROM relation_board_order_items i JOIN entity_board_orders o ON o.id=i.order_id
        WHERE i.order_id=split_part($2,'|',1) AND i.ordinal=NULLIF(split_part($2,'|',2),'')::bigint AND i.computation=$4);
  ELSIF $1 IN ('new_build','survey_build','refresh','sweep') THEN
    RETURN $2=(p->>'identity')||'|'||(p->>'ruler')||'|'||(p->>'mode')
      AND EXISTS(SELECT 1 FROM entity_compute_batches b WHERE b.id=p->>'batch')
      AND EXISTS(SELECT 1 FROM entity_weapon_builds b WHERE b.id=p->>'identity');
  END IF;
  RETURN false;
END $$;
CREATE OR REPLACE FUNCTION compute_task_has_source(text) RETURNS boolean LANGUAGE plpgsql STABLE AS $$
BEGIN
  RETURN EXISTS(SELECT 1 FROM relation_task_consumers d WHERE d.question=$1 AND d.state='live'
    AND compute_source_exists(d.producer,d.ref,d.payload,$1))
    OR EXISTS(SELECT 1 FROM state_build_workflow_nodes n JOIN state_build_workflows f ON f.id=n.workflow WHERE n.computation=$1 AND f.state='active');
END $$;
CREATE TABLE IF NOT EXISTS record_compute_queue_removals (
  task_id BIGINT PRIMARY KEY,
  computation TEXT COLLATE "C" NOT NULL,
  removed_at TEXT COLLATE "C" NOT NULL,
  reason TEXT COLLATE "C" NOT NULL CHECK(reason='untraceable_source'),
  snapshot TEXT COLLATE "C" NOT NULL CHECK(jsonb_typeof(snapshot::jsonb)='object')
);
CREATE OR REPLACE FUNCTION compute_remove_untraced(text,bigint,text) RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE q state_compute_scheduling%ROWTYPE; detail jsonb;
BEGIN
  PERFORM compute_order_cut_lock();
  SELECT * INTO q FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF compute_order_cancelled(q.id,q.task_id,coalesce(q.zone,factory_default_zone(q.producer)),coalesce(q.zone_position,q.task_id),q.state) IS NOT NULL THEN RETURN false; END IF;
  IF NOT FOUND OR q.state<>'open' OR q.task_id<>$2 THEN RETURN false; END IF;
  IF compute_task_has_source(q.id) THEN RETURN false; END IF;
  detail:=jsonb_build_object('scheduling',to_jsonb(q)-'initiator'-'leased_to'-'leased_to_prev','consumers',coalesce((SELECT jsonb_agg(to_jsonb(d)-'initiator' ORDER BY d.producer,d.ref)
    FROM relation_task_consumers d WHERE d.question=q.id),'[]'::jsonb));
  INSERT INTO record_compute_queue_removals(task_id,computation,removed_at,reason,snapshot)
    VALUES(q.task_id,q.id,$3,'untraceable_source',detail::text);
  UPDATE relation_task_consumers SET state='withdrawn',delivery_at=NULL WHERE question=q.id AND state='live';
  UPDATE state_compute_scheduling SET state='withdrawn',withdrawn_at=$3,lease=NULL,lease_until=NULL,leased_to=NULL,
    leased_at=NULL,lease_prev=NULL,leased_to_prev=NULL,lease_prev_until=NULL WHERE id=q.id;
  RETURN true;
END $$;
REVOKE ALL ON FUNCTION compute_remove_untraced(text,bigint,text) FROM PUBLIC;

CREATE TABLE IF NOT EXISTS record_compute_identity_changes (
  task_id BIGINT PRIMARY KEY,
  previous_computation TEXT COLLATE "C" NOT NULL,
  computation TEXT COLLATE "C" NOT NULL,
  replacement_task_id BIGINT NOT NULL,
  changed_at TEXT COLLATE "C" NOT NULL,
  snapshot TEXT COLLATE "C" NOT NULL CHECK(jsonb_typeof(snapshot::jsonb)='object')
);
-- The operator supplies normalized inputs; application writers are fenced during this cutover.
CREATE OR REPLACE FUNCTION compute_rekey_active(text,bigint,text,text,text,text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE q state_compute_scheduling%ROWTYPE; spec jsonb; demand record; target text; replacement bigint; detail jsonb; prior record;
BEGIN
  PERFORM compute_order_cut_lock();
  spec:=$3::jsonb->0; target:=spec->>'id';
  SELECT * INTO prior FROM record_compute_identity_changes WHERE task_id=$2;
  IF FOUND THEN
    IF prior.previous_computation<>$1 OR prior.computation<>target THEN RAISE EXCEPTION 'different identity migration'; END IF;
    RETURN prior.replacement_task_id;
  END IF;
  SELECT * INTO q FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF compute_order_cancelled(q.id,q.task_id,coalesce(q.zone,factory_default_zone(q.producer)),coalesce(q.zone_position,q.task_id),q.state) IS NOT NULL THEN RETURN NULL; END IF;
  IF NOT FOUND OR q.task_id<>$2 OR q.state<>'open' OR target IS NULL OR target=q.id THEN
    RAISE EXCEPTION 'compute task changed before identity migration' USING ERRCODE='40001';
  END IF;
  IF q.lease_until>=$6 OR q.lease_prev_until>=$6 OR EXISTS(SELECT 1 FROM state_pending_verifications WHERE question=q.id)
    OR EXISTS(SELECT 1 FROM state_build_workflow_nodes n JOIN state_build_workflows f ON f.id=n.workflow WHERE n.computation=q.id AND f.state='active') THEN
    RAISE EXCEPTION 'running or finishing computation must retain its identity' USING ERRCODE='40001';
  END IF;
  IF NOT compute_task_has_source(q.id) THEN RAISE EXCEPTION 'untraceable task cannot be migrated'; END IF;
  IF coalesce((SELECT jsonb_agg(to_jsonb(d) ORDER BY d.producer,d.ref) FROM relation_task_consumers d WHERE d.question=q.id AND d.state='live'),'[]'::jsonb)
      IS DISTINCT FROM $5::jsonb THEN RAISE EXCEPTION 'compute sources changed before identity migration' USING ERRCODE='40001'; END IF;
  detail:=jsonb_build_object('scheduling',to_jsonb(q)-'initiator'-'leased_to'-'leased_to_prev','input',(SELECT to_jsonb(s) FROM entity_compute_specs s WHERE s.id=q.id),
    'consumers',(SELECT jsonb_agg(x-'initiator') FROM jsonb_array_elements($5::jsonb) x),'user_requests',coalesce((SELECT jsonb_agg(to_jsonb(t)-'owner') FROM entity_user_calculation_requests t WHERE t.question=q.id),'[]'::jsonb),
    'family_requests',coalesce((SELECT jsonb_agg(to_jsonb(t)) FROM entity_family_search_requests t WHERE EXISTS
      (SELECT 1 FROM relation_task_consumers d WHERE d.question=q.id AND d.producer='family_build' AND d.ref=t.id)),'[]'::jsonb),
    'appraisal_requests',coalesce((SELECT jsonb_agg(to_jsonb(a)) FROM entity_appraisal_requests a WHERE EXISTS
      (SELECT 1 FROM relation_task_consumers d WHERE d.question=q.id AND d.producer IN ('chat','survey') AND d.ref=a.code)),'[]'::jsonb));
  UPDATE state_compute_scheduling SET state='withdrawn',withdrawn_at=$6,lease=NULL,lease_until=NULL,leased_to=NULL,
    leased_at=NULL,lease_prev=NULL,leased_to_prev=NULL,lease_prev_until=NULL WHERE id=q.id;
  UPDATE relation_task_consumers SET state='withdrawn',delivery_at=NULL WHERE question=q.id AND state='live';
  FOR demand IN SELECT * FROM jsonb_to_recordset($4::jsonb) AS x(producer text,ref text,payload text,context text) LOOP
    IF demand.producer='user_calculation' THEN
      UPDATE entity_user_calculation_requests SET question=target WHERE id=demand.ref AND question=q.id AND state='waiting';
    ELSIF demand.producer='family_build' THEN
      UPDATE entity_family_search_requests SET request=spec->>'request',context=coalesce(demand.context,context)
        WHERE id=demand.ref AND state='waiting';
    ELSIF demand.producer IN ('chat','survey') THEN
      UPDATE entity_appraisal_requests SET request=jsonb_build_object('request',(spec->>'request')::jsonb->'request',
        'context',coalesce(demand.context::jsonb,request::jsonb->'context'))::text WHERE code=demand.ref;
    ELSIF demand.producer='board_review' THEN
      UPDATE entity_measurement_reviews SET question=target,task_id=NULL WHERE id=demand.payload::jsonb->>'review' AND question=q.id AND state='waiting';
    END IF;
  END LOOP;
  PERFORM compute_admit_tasks($3,$4,coalesce(spec->>'requested_engine',q.fact_engine),$6);
  SELECT task_id INTO STRICT replacement FROM state_compute_scheduling WHERE id=target;
  INSERT INTO relation_compute_task_sources(task_id,producer,ref,trigger_id,asked_at,payload,requirements)
    SELECT replacement,producer,ref,trigger_id,asked_at,payload,requirements FROM relation_compute_task_sources WHERE task_id=q.task_id
    ON CONFLICT DO NOTHING;
  UPDATE entity_measurement_reviews SET task_id=replacement WHERE question=target AND task_id IS NULL AND state='waiting';
  INSERT INTO record_compute_identity_changes(task_id,previous_computation,computation,replacement_task_id,changed_at,snapshot)
    VALUES(q.task_id,q.id,target,replacement,$6,detail::text);
  RETURN replacement;
END $$;
REVOKE ALL ON FUNCTION compute_rekey_active(text,bigint,text,text,text,text) FROM PUBLIC;

CREATE TABLE IF NOT EXISTS record_compute_task_reissues (
  task_id BIGINT PRIMARY KEY,
  computation TEXT COLLATE "C" NOT NULL,
  replacement_task_id BIGINT NOT NULL UNIQUE,
  operation TEXT COLLATE "C" NOT NULL,
  changed_at TEXT COLLATE "C" NOT NULL,
  snapshot JSONB NOT NULL
);
CREATE INDEX IF NOT EXISTS compute_reissues_computation ON record_compute_task_reissues(computation);
CREATE OR REPLACE FUNCTION compute_reissue_task(text,bigint,text,text,text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE q state_compute_scheduling%ROWTYPE; prior record; replacement bigint; consumers jsonb; pending jsonb;
BEGIN
  PERFORM compute_order_cut_lock();
  IF coalesce(length(btrim($3)),0)=0 OR coalesce(length(btrim($4)),0)=0 OR $5 IS NULL THEN
    RAISE EXCEPTION 'invalid task reissue'; END IF;
  SELECT * INTO q FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF compute_order_cancelled(q.id,q.task_id,coalesce(q.zone,factory_default_zone(q.producer)),coalesce(q.zone_position,q.task_id),q.state) IS NOT NULL THEN RETURN NULL; END IF;
  SELECT * INTO prior FROM record_compute_task_reissues WHERE task_id=$2;
  IF FOUND THEN
    IF prior.computation<>$1 OR prior.operation<>$3 THEN RAISE EXCEPTION 'different task reissue'; END IF;
    RETURN prior.replacement_task_id;
  END IF;
  IF q.id IS NULL OR q.task_id<>$2 OR q.state NOT IN('open','disputed','nondeterministic') OR q.result_id IS NOT NULL THEN
    RAISE EXCEPTION 'task is no longer unfinished' USING ERRCODE='40001'; END IF;
  PERFORM 1 FROM relation_task_consumers WHERE question=q.id AND state='live' ORDER BY producer,ref FOR UPDATE;
  SELECT coalesce(jsonb_agg(to_jsonb(d) ORDER BY producer,ref),'[]'::jsonb) INTO consumers
    FROM relation_task_consumers d WHERE question=q.id AND state='live';
  IF jsonb_array_length(consumers)=0 OR EXISTS(SELECT 1 FROM jsonb_array_elements(consumers) d
      WHERE NOT compute_source_exists(d->>'producer',d->>'ref',d->>'payload',q.id)) THEN
    RAISE EXCEPTION 'task reissue requires traceable live sources'; END IF;
  SELECT coalesce(jsonb_agg(to_jsonb(v) ORDER BY engine,peer),'[]'::jsonb) INTO pending
    FROM state_pending_verifications v WHERE question=q.id;
  INSERT INTO relation_compute_task_sources(task_id,producer,ref,trigger_id,asked_at,payload,requirements)
    SELECT q.task_id,d->>'producer',d->>'ref','reissue:'||$3||':'||q.task_id::text,d->>'asked_at',d->>'payload',
      jsonb_build_object('captured_by','task_reissue','operation',$3,'due_at',d->>'due_at','zone',d->'zone')
    FROM jsonb_array_elements(consumers) d WHERE NOT EXISTS(SELECT 1 FROM relation_compute_task_sources s
      WHERE s.task_id=q.task_id AND s.producer=d->>'producer' AND s.ref=d->>'ref');
  replacement:=compute_open_task(q.id,'pipeline_reissue',$4,$5,true);
  UPDATE state_compute_scheduling SET due_at=q.due_at,waits=q.waits,producer=q.producer,initiator=q.initiator,
    zone=q.zone,zone_position=coalesce(q.zone_position,q.task_id),required_capability=q.required_capability,required_engine=q.required_engine
    WHERE id=q.id;
  UPDATE entity_measurement_reviews SET task_id=replacement WHERE question=q.id AND task_id=q.task_id AND state='waiting';
  DELETE FROM state_pending_verifications WHERE question=q.id;
  INSERT INTO record_compute_task_reissues(task_id,computation,replacement_task_id,operation,changed_at,snapshot)
    VALUES(q.task_id,q.id,replacement,$3,$5,jsonb_build_object('scheduling',to_jsonb(q),'consumers',consumers,'verification',pending));
  RETURN replacement;
END $$;
REVOKE ALL ON FUNCTION compute_reissue_task(text,bigint,text,text,text) FROM PUBLIC;

-- A cut keeps its captured order and evidence manifest independently of physical queue rows.
CREATE TABLE IF NOT EXISTS entity_compute_order_cuts (
  id TEXT COLLATE "C" PRIMARY KEY,
  cut_at TEXT COLLATE "C" NOT NULL,
  task_cutoff BIGINT NOT NULL CHECK(task_cutoff>0),
  keep_zone BIGINT NOT NULL CHECK(keep_zone BETWEEN 0 AND 99),
  keep_position BIGINT NOT NULL,
  keep_id TEXT COLLATE "C" NOT NULL,
  created_at TEXT COLLATE "C" NOT NULL,
  source JSONB NOT NULL CHECK(jsonb_typeof(source)='object')
);
CREATE TABLE IF NOT EXISTS relation_compute_order_cut_protection (
  cut_id TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_order_cuts(id),
  question TEXT COLLATE "C" NOT NULL,
  kind TEXT COLLATE "C" NOT NULL CHECK(kind IN('manifest','issued')),
  PRIMARY KEY(cut_id,question)
);
CREATE TABLE IF NOT EXISTS record_compute_order_cut_activations (
  cut_id TEXT COLLATE "C" PRIMARY KEY REFERENCES entity_compute_order_cuts(id),
  activated_at TEXT COLLATE "C" NOT NULL,
  manifest_count BIGINT NOT NULL,
  manifest_sha256 TEXT COLLATE "C" NOT NULL,
  protected_count BIGINT NOT NULL,
  protected_sha256 TEXT COLLATE "C" NOT NULL
);
CREATE TABLE IF NOT EXISTS record_compute_order_cut_captures (
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  cut_id TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_order_cuts(id),
  completed_at TEXT COLLATE "C" NOT NULL,
  snapshot TEXT COLLATE "C" NOT NULL,
  protected_count BIGINT NOT NULL,
  protected_sha256 TEXT COLLATE "C" NOT NULL
);
CREATE INDEX IF NOT EXISTS order_cut_captures ON record_compute_order_cut_captures(cut_id,id);
CREATE TABLE IF NOT EXISTS record_compute_order_cancellations (
  question TEXT COLLATE "C" NOT NULL,
  task_id BIGINT NOT NULL REFERENCES entity_compute_tasks(id),
  cut_id TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_order_cuts(id),
  at TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY(question,task_id)
);

CREATE OR REPLACE FUNCTION compute_order_cut() RETURNS SETOF entity_compute_order_cuts
LANGUAGE sql STABLE SECURITY DEFINER ROWS 1 SET search_path FROM CURRENT AS $$
  SELECT c.* FROM entity_compute_order_cuts c JOIN record_compute_order_cut_activations a ON a.cut_id=c.id
$$;

CREATE OR REPLACE FUNCTION compute_order_cut_protections() RETURNS SETOF relation_compute_order_cut_protection
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT p.* FROM relation_compute_order_cut_protection p JOIN record_compute_order_cut_activations a ON a.cut_id=p.cut_id
$$;

CREATE OR REPLACE FUNCTION compute_order_cut_epoch() RETURNS text LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT max(activated_at) FROM record_compute_order_cut_activations
$$;

CREATE OR REPLACE FUNCTION compute_order_cut_lock() RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  PERFORM pg_advisory_xact_lock_shared(hashtextextended('compute-order-cut:'||current_schema(),0));
END $$;

CREATE OR REPLACE FUNCTION compute_order_existing_evidence(text,bigint,text) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT EXISTS(SELECT 1 FROM state_compute_scheduling q WHERE q.id=$1 AND q.task_id=$2 AND
    (q.lease IS NOT NULL OR q.leased_at IS NOT NULL OR q.leased_to IS NOT NULL OR q.lease_until IS NOT NULL
      OR q.lease_prev IS NOT NULL OR q.leased_to_prev IS NOT NULL OR q.lease_prev_until IS NOT NULL
      OR q.result_id IS NOT NULL OR q.fact_at IS NOT NULL OR q.fact_engine IS NOT NULL))
    OR EXISTS(SELECT 1 FROM record_candidate_answers WHERE question=$1)
    OR EXISTS(SELECT 1 FROM entity_compute_results WHERE computation=$1)
    OR EXISTS(SELECT 1 FROM state_pending_verifications WHERE question=$1)
    OR EXISTS(SELECT 1 FROM entity_compute_tasks WHERE computation=$1 AND (id<>$2 OR generation<>1))
    OR EXISTS(SELECT 1 FROM relation_task_consumers WHERE question=$1 AND
      (delivery_at IS NOT NULL OR served_at IS NOT NULL OR state='served' OR asked_at>$3))
$$;

CREATE OR REPLACE FUNCTION compute_order_cancelled(text,bigint,bigint,bigint,text) RETURNS text
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT c.id FROM compute_order_cut() c WHERE
    EXISTS(SELECT 1 FROM record_compute_order_cancellations r WHERE r.question=$1 AND r.task_id=$2 AND r.cut_id=c.id)
    OR ($5 IN('open','withdrawn') AND $2<=c.task_cutoff AND ($3,$4,$1)>(c.keep_zone,c.keep_position,c.keep_id)
      AND NOT EXISTS(SELECT 1 FROM relation_compute_order_cut_protection p WHERE p.cut_id=c.id AND p.question=$1)
      AND NOT compute_order_existing_evidence($1,$2,c.cut_at))
  LIMIT 1
$$;

-- Disjoint indexed ranges keep an empty eligible prefix from walking the cancelled tail.
CREATE OR REPLACE VIEW state_compute_effective_open AS
  SELECT s.* FROM state_compute_scheduling s WHERE s.state='open' AND NOT EXISTS(SELECT 1 FROM compute_order_cut())
  UNION ALL
  SELECT s.* FROM state_compute_scheduling s WHERE s.state='open' AND EXISTS(SELECT 1 FROM compute_order_cut())
    AND (coalesce(s.zone,factory_default_zone(s.producer)),coalesce(s.zone_position,s.task_id),s.id)
      <=(SELECT c.keep_zone,c.keep_position,c.keep_id FROM compute_order_cut() c)
  UNION ALL
  SELECT t.computation AS id,s.verb,s.task_id,s.state,s.due_at,s.waits,s.opened_at,s.lanes,s.lease,s.lease_until,
    s.leased_to,s.leased_at,s.lease_prev,s.leased_to_prev,s.lease_prev_until,s.needs,s.odd,s.producer,s.initiator,
    s.withdrawn_at,s.result_id,s.fact_engine,s.fact_at,s.zone,s.zone_position,s.required_capability,s.required_engine
  FROM entity_compute_tasks t CROSS JOIN LATERAL (
    SELECT s.* FROM state_compute_scheduling s WHERE s.id=t.computation AND s.task_id=t.id AND s.state='open' OFFSET 0
  ) s
    WHERE t.id>(SELECT task_cutoff FROM compute_order_cut())
      AND (coalesce(s.zone,factory_default_zone(s.producer)),coalesce(s.zone_position,s.task_id),s.id)
        >(SELECT c.keep_zone,c.keep_position,c.keep_id FROM compute_order_cut() c)
  UNION ALL
  SELECT p.question AS id,s.verb,s.task_id,s.state,s.due_at,s.waits,s.opened_at,s.lanes,s.lease,s.lease_until,
    s.leased_to,s.leased_at,s.lease_prev,s.leased_to_prev,s.lease_prev_until,s.needs,s.odd,s.producer,s.initiator,
    s.withdrawn_at,s.result_id,s.fact_engine,s.fact_at,s.zone,s.zone_position,s.required_capability,s.required_engine
  FROM relation_compute_order_cut_protection p CROSS JOIN LATERAL (
    SELECT s.* FROM state_compute_scheduling s WHERE s.id=p.question AND s.state='open' OFFSET 0
  ) s
    WHERE p.cut_id=(SELECT id FROM compute_order_cut()) AND s.task_id<=(SELECT task_cutoff FROM compute_order_cut())
      AND (coalesce(s.zone,factory_default_zone(s.producer)),coalesce(s.zone_position,s.task_id),s.id)
        >(SELECT c.keep_zone,c.keep_position,c.keep_id FROM compute_order_cut() c);

CREATE OR REPLACE FUNCTION compute_order_pending_cancelled(bigint,bigint,text,text) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT EXISTS(SELECT 1 FROM compute_order_cut() c WHERE $4<=c.cut_at
    AND ($1,$2,$3)>(c.keep_zone,c.keep_position,c.keep_id))
$$;

CREATE OR REPLACE FUNCTION compute_order_cut_stage(jsonb) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE p jsonb:=$1; b jsonb:=p->'keep_boundary';
BEGIN
  PERFORM pg_advisory_xact_lock(hashtextextended('compute-order-cut:'||current_schema(),0));
  IF EXISTS(SELECT 1 FROM entity_compute_order_cuts) THEN RAISE EXCEPTION 'an order cut already exists'; END IF;
  IF nullif(p->>'id','') IS NULL OR p->>'cut_at' IS NULL OR (p->>'task_cutoff')::bigint<1
    OR jsonb_typeof(b) IS DISTINCT FROM 'array' OR jsonb_array_length(b)<>3
    OR jsonb_typeof(p->'source') IS DISTINCT FROM 'object' THEN RAISE EXCEPTION 'invalid order cut'; END IF;
  INSERT INTO entity_compute_order_cuts VALUES(p->>'id',to_char((p->>'cut_at')::timestamptz AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),(p->>'task_cutoff')::bigint,
    (b->>0)::bigint,(b->>1)::bigint,b->>2,
    to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),p->'source');
END $$;

CREATE OR REPLACE FUNCTION compute_order_cut_protect(text,jsonb) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  PERFORM pg_advisory_xact_lock_shared(hashtextextended('compute-order-cut:'||current_schema(),0));
  IF NOT EXISTS(SELECT 1 FROM entity_compute_order_cuts WHERE id=$1)
    OR EXISTS(SELECT 1 FROM record_compute_order_cut_activations WHERE cut_id=$1)
    OR jsonb_typeof($2) IS DISTINCT FROM 'array' OR jsonb_array_length($2)>1000000 THEN
    RAISE EXCEPTION 'invalid order protection manifest'; END IF;
  INSERT INTO relation_compute_order_cut_protection(cut_id,question,kind)
    SELECT $1,value,'manifest' FROM jsonb_array_elements_text($2) ON CONFLICT(cut_id,question) DO UPDATE SET kind='manifest';
END $$;

CREATE OR REPLACE FUNCTION compute_order_cut_indexes_ready() RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT count(*)=2 FROM pg_index i JOIN pg_class c ON c.oid=i.indexrelid JOIN pg_am am ON am.oid=c.relam
    WHERE c.relnamespace=(SELECT oid FROM pg_namespace WHERE nspname=current_schema()) AND i.indisvalid AND i.indisready
      AND NOT i.indisunique AND i.indnatts=1 AND i.indnkeyatts=1 AND am.amname='btree' AND (
      c.relname='compute_order_execution_evidence' AND i.indrelid='state_compute_scheduling'::regclass
        AND pg_get_indexdef(i.indexrelid,1,true)='id' AND
        regexp_replace(pg_get_expr(i.indpred,i.indrelid),'[[:space:]()]','','g')=
        regexp_replace('lease IS NOT NULL OR leased_at IS NOT NULL OR leased_to IS NOT NULL OR lease_until IS NOT NULL
          OR lease_prev IS NOT NULL OR leased_to_prev IS NOT NULL OR lease_prev_until IS NOT NULL
          OR result_id IS NOT NULL OR fact_at IS NOT NULL OR fact_engine IS NOT NULL','[[:space:]()]','','g')
      OR c.relname='compute_order_prior_rounds' AND i.indrelid='entity_compute_tasks'::regclass
        AND pg_get_indexdef(i.indexrelid,1,true)='computation'
        AND regexp_replace(pg_get_expr(i.indpred,i.indrelid),'[[:space:]()]','','g')='generation<>1')
$$;

-- Positive evidence is read through sparse indexes, never through the cancelled tail.
CREATE OR REPLACE FUNCTION compute_order_cut_capture(text) RETURNS bigint
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE n bigint;total bigint;digest text;started_snapshot text;
BEGIN
  PERFORM compute_order_cut_lock();
  IF NOT EXISTS(SELECT 1 FROM entity_compute_order_cuts WHERE id=$1) OR EXISTS(
    SELECT 1 FROM record_compute_order_cut_activations) THEN RAISE EXCEPTION 'order cut capture changed';END IF;
  IF NOT compute_order_cut_indexes_ready() THEN RAISE EXCEPTION 'order cut online indexes must be installed and valid';END IF;
  started_snapshot:=pg_current_snapshot()::text;
  INSERT INTO relation_compute_order_cut_protection(cut_id,question,kind)
    SELECT c.id,q.id,'issued' FROM entity_compute_order_cuts c JOIN (
      SELECT id FROM state_compute_scheduling WHERE lease IS NOT NULL OR leased_at IS NOT NULL OR leased_to IS NOT NULL OR lease_until IS NOT NULL
        OR lease_prev IS NOT NULL OR leased_to_prev IS NOT NULL OR lease_prev_until IS NOT NULL
        OR result_id IS NOT NULL OR fact_at IS NOT NULL OR fact_engine IS NOT NULL
      UNION SELECT computation FROM entity_compute_tasks WHERE generation<>1
      UNION SELECT question FROM record_candidate_answers
      UNION SELECT computation FROM entity_compute_results
      UNION SELECT question FROM state_pending_verifications
      UNION SELECT question FROM relation_task_consumers WHERE state='live' AND delivery_at IS NOT NULL
      UNION SELECT question FROM relation_task_consumers WHERE state='served'
    ) positive ON true CROSS JOIN LATERAL(SELECT q.* FROM state_compute_scheduling q WHERE q.id=positive.id OFFSET 0) q
    WHERE c.id=$1 AND q.task_id<=c.task_cutoff AND q.state IN('open','withdrawn')
      AND (coalesce(q.zone,factory_default_zone(q.producer)),coalesce(q.zone_position,q.task_id),q.id)>(c.keep_zone,c.keep_position,c.keep_id)
    ON CONFLICT DO NOTHING;
  GET DIAGNOSTICS n=ROW_COUNT;
  SELECT count(*),encode(sha256(convert_to(coalesce(string_agg(question,E'\n' ORDER BY question),''),'UTF8')),'hex')
    INTO total,digest FROM relation_compute_order_cut_protection WHERE cut_id=$1;
  INSERT INTO record_compute_order_cut_captures(cut_id,completed_at,snapshot,protected_count,protected_sha256)
    VALUES($1,to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),started_snapshot,total,digest);
  RETURN n;
END $$;
REVOKE ALL ON FUNCTION compute_order_cut_capture(text) FROM PUBLIC;

CREATE OR REPLACE FUNCTION compute_order_cut_activate(text,bigint,text) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE n bigint; digest text;captured bigint;captured_digest text;
BEGIN
  IF NOT EXISTS(SELECT 1 FROM record_compute_order_cut_captures WHERE cut_id=$1) THEN
    RAISE EXCEPTION 'completed preparing capture required';END IF;
  IF NOT pg_try_advisory_xact_lock(hashtextextended('compute-order-cut:'||current_schema(),0)) THEN
    RAISE EXCEPTION 'order cut writes in flight; retry activation' USING ERRCODE='55P03';END IF;
  IF NOT EXISTS(SELECT 1 FROM entity_compute_order_cuts WHERE id=$1)
    OR EXISTS(SELECT 1 FROM record_compute_order_cut_activations) THEN RAISE EXCEPTION 'order cut activation changed'; END IF;
  IF to_regprocedure('factory_candidates(text,bigint,bigint,text,text,text,text,text,bigint,bigint,text,text,bigint,text,text,text,boolean)') IS NULL
    OR position('compute_order_cut_lock' IN pg_get_functiondef('compute_open_task(text,text,text,text,boolean)'::regprocedure))=0
    OR position('compute_order_cut_lock' IN pg_get_functiondef('compute_register_tasks(text,text,text)'::regprocedure))=0
    OR position('compute_order_cancelled' IN pg_get_functiondef('compute_reissue_task(text,bigint,text,text,text)'::regprocedure))=0
    OR (position('state_board_effective_pending_work' IN pg_get_functiondef('inventory_inputs(text,text,text)'::regprocedure))=0
      AND (position('FROM state_board_pending_work b WHERE b.build_id=k.id OFFSET 0' IN pg_get_functiondef('inventory_inputs(text,text,text)'::regprocedure))=0
        OR position('FROM state_compute_work q WHERE q.id=k.id OFFSET 0' IN pg_get_functiondef('inventory_inputs(text,text,text)'::regprocedure))=0)) THEN
    RAISE EXCEPTION 'complete order cut runtime upgrade required'; END IF;
  SELECT count(*),encode(sha256(convert_to(coalesce(string_agg(question,E'\n' ORDER BY question),''),'UTF8')),'hex')
    INTO n,digest FROM relation_compute_order_cut_protection WHERE cut_id=$1 AND kind='manifest';
  IF n IS DISTINCT FROM $2 OR digest IS DISTINCT FROM $3 THEN RAISE EXCEPTION 'order protection manifest changed'; END IF;
  IF NOT compute_order_cut_indexes_ready() THEN RAISE EXCEPTION 'order cut online indexes must be installed and valid';END IF;
  SELECT count(*),encode(sha256(convert_to(coalesce(string_agg(question,E'\n' ORDER BY question),''),'UTF8')),'hex')
    INTO captured,captured_digest FROM relation_compute_order_cut_protection WHERE cut_id=$1;
  IF captured<(SELECT protected_count FROM record_compute_order_cut_captures WHERE cut_id=$1 ORDER BY id DESC LIMIT 1) THEN
    RAISE EXCEPTION 'captured protection membership shrank';END IF;
  UPDATE state_factory_snapshot SET at='' WHERE id=1;
  INSERT INTO record_compute_order_cut_activations VALUES($1,
    to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),n,digest,captured,captured_digest);
END $$;

CREATE OR REPLACE FUNCTION compute_order_write_guard() RETURNS trigger
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE c record; cancelled text; held state_compute_scheduling%ROWTYPE; key text;
BEGIN
  PERFORM compute_order_cut_lock();
  IF TG_TABLE_NAME='state_compute_scheduling' AND TG_OP='UPDATE' THEN
    IF NEW.lease IS NOT NULL AND (NEW.lease,NEW.leased_to) IS DISTINCT FROM (OLD.lease,OLD.leased_to)
      AND coalesce(NEW.zone,factory_default_zone(NEW.producer))>=3 THEN
      PERFORM 1 FROM state_compute_order_stock_holds WHERE task_id=NEW.task_id;
      IF FOUND THEN RETURN NULL; END IF;
    END IF;
  END IF;
  IF NOT EXISTS(SELECT 1 FROM entity_compute_order_cuts) THEN RETURN NEW; END IF;
  IF TG_TABLE_NAME='state_compute_scheduling' THEN
    IF TG_OP='INSERT' THEN held:=NEW;ELSE held:=OLD;END IF;
  ELSE
    key:=coalesce(to_jsonb(NEW)->>'computation',to_jsonb(NEW)->>'question');
    SELECT * INTO held FROM state_compute_scheduling WHERE id=key FOR UPDATE;
    IF NOT FOUND THEN RETURN NEW; END IF;
  END IF;
  cancelled:=compute_order_cancelled(held.id,held.task_id,coalesce(held.zone,factory_default_zone(held.producer)),
    coalesce(held.zone_position,held.task_id),held.state);
  IF cancelled IS NOT NULL THEN
    INSERT INTO record_compute_order_cancellations VALUES(held.id,held.task_id,cancelled,
      to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')) ON CONFLICT DO NOTHING;
    IF TG_TABLE_NAME='state_compute_scheduling' THEN
      IF TG_OP='UPDATE' AND NEW.task_id<>OLD.task_id AND EXISTS(SELECT 1 FROM entity_compute_tasks t
        WHERE t.id=NEW.task_id AND t.computation=OLD.id AND t.reason='new_user_request') THEN RETURN NEW; END IF;
      RETURN NULL;
    END IF;
  ELSE
    FOR c IN SELECT cut.* FROM entity_compute_order_cuts cut WHERE NOT EXISTS(
      SELECT 1 FROM record_compute_order_cut_activations a WHERE a.cut_id=cut.id)
      AND held.task_id<=cut.task_cutoff
      AND (coalesce(held.zone,factory_default_zone(held.producer)),coalesce(held.zone_position,held.task_id),held.id)
        >(cut.keep_zone,cut.keep_position,cut.keep_id) LOOP
      IF TG_TABLE_NAME<>'state_compute_scheduling' THEN
        INSERT INTO relation_compute_order_cut_protection VALUES(c.id,held.id,'issued') ON CONFLICT DO NOTHING;
      ELSIF NEW.lease IS NOT NULL OR NEW.leased_at IS NOT NULL OR NEW.lease_prev IS NOT NULL OR NEW.result_id IS NOT NULL THEN
        INSERT INTO relation_compute_order_cut_protection VALUES(c.id,held.id,'issued') ON CONFLICT DO NOTHING;
      END IF;
    END LOOP;
  END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS compute_order_write ON state_compute_scheduling;
CREATE TRIGGER compute_order_write BEFORE INSERT OR UPDATE ON state_compute_scheduling FOR EACH ROW EXECUTE FUNCTION compute_order_write_guard();
DROP TRIGGER IF EXISTS compute_order_answer ON record_candidate_answers;
CREATE TRIGGER compute_order_answer BEFORE INSERT ON record_candidate_answers FOR EACH ROW EXECUTE FUNCTION compute_order_write_guard();
DROP TRIGGER IF EXISTS compute_order_result ON entity_compute_results;
CREATE TRIGGER compute_order_result BEFORE INSERT ON entity_compute_results FOR EACH ROW EXECUTE FUNCTION compute_order_write_guard();

REVOKE ALL ON FUNCTION compute_order_cut_stage(jsonb),compute_order_cut_protect(text,jsonb),compute_order_cut_activate(text,bigint,text) FROM PUBLIC;

CREATE OR REPLACE FUNCTION compute_order_source_cancelled(text,text,text,text) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT EXISTS(SELECT 1 FROM relation_compute_task_sources p JOIN entity_compute_tasks t ON t.id=p.task_id
    LEFT JOIN state_compute_scheduling q ON q.id=t.computation AND q.task_id=t.id
    WHERE t.computation=$1 AND (p.producer,p.ref,p.trigger_id)=($2,$3,$4) AND
      (EXISTS(SELECT 1 FROM record_compute_order_cancellations r WHERE r.question=t.computation AND r.task_id=t.id)
        OR compute_order_cancelled(q.id,q.task_id,coalesce(q.zone,factory_default_zone(q.producer)),coalesce(q.zone_position,q.task_id),q.state) IS NOT NULL))
$$;

CREATE OR REPLACE FUNCTION compute_order_admission(text,jsonb,bigint,text) RETURNS bigint
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE c entity_compute_order_cuts%ROWTYPE; q state_compute_scheduling%ROWTYPE; cancelled boolean;
BEGIN
  SELECT * INTO c FROM compute_order_cut();
  IF NOT FOUND THEN RETURN 1; END IF;
  SELECT * INTO q FROM state_compute_scheduling WHERE id=$1;
  cancelled:=FOUND AND compute_order_cancelled(q.id,q.task_id,coalesce(q.zone,factory_default_zone(q.producer)),
    coalesce(q.zone_position,q.task_id),q.state) IS NOT NULL;
  IF NOT cancelled AND q.id IS NOT NULL THEN RETURN 1; END IF;
  IF EXISTS(SELECT 1 FROM jsonb_to_recordset($2) d(question text,producer text,ref text,trigger_id text,zone bigint,asked_at text)
      WHERE d.question=$1 AND coalesce(d.zone,factory_default_zone(d.producer))<c.keep_zone
        AND coalesce(d.asked_at,$4)>c.cut_at
        AND NOT EXISTS(SELECT 1 FROM (SELECT id FROM entity_compute_tasks WHERE computation=$1 OFFSET 0) t
          CROSS JOIN LATERAL(SELECT 1 FROM relation_compute_task_sources p
            WHERE (p.task_id,p.producer,p.ref,p.trigger_id)=(t.id,d.producer,d.ref,d.trigger_id) OFFSET 0) source)) THEN
    RETURN CASE WHEN q.id IS NULL THEN 1 ELSE 2 END;
  END IF;
  IF cancelled OR ($3>=c.keep_zone AND EXISTS(
    SELECT 1 FROM jsonb_to_recordset($2) d(question text,producer text,ref text,trigger_id text,asked_at text)
      WHERE d.question=$1 AND (coalesce(d.asked_at,$4)<=c.cut_at OR EXISTS(
        SELECT 1 FROM (SELECT id FROM entity_compute_tasks WHERE computation=$1 OFFSET 0) t
        CROSS JOIN LATERAL(SELECT 1 FROM relation_compute_task_sources p
          WHERE (p.task_id,p.producer,p.ref,p.trigger_id)=(t.id,d.producer,d.ref,d.trigger_id) OFFSET 0) source)))) THEN RETURN 0; END IF;
  RETURN 1;
END $$;

-- One base relation keeps ordinary lease updates and row locks on scheduling alone.
CREATE OR REPLACE VIEW state_compute_work AS
  SELECT s.id,s.verb,(SELECT d.request FROM entity_compute_specs d WHERE d.id=s.id) AS request,
    s.state,s.due_at,s.waits,s.opened_at,s.lanes,s.lease,s.lease_until,s.leased_to,s.leased_at,
    s.lease_prev,s.leased_to_prev,s.lease_prev_until,s.needs,
    (SELECT r.canon FROM entity_compute_results r WHERE r.id=s.result_id) AS canon,
    s.fact_engine,s.fact_at,s.odd,s.withdrawn_at,
    COALESCE((SELECT p.witnesses FROM record_compute_result_proofs p WHERE p.result_id=s.result_id),'[]') AS witnesses,
    s.producer,s.initiator,s.task_id,s.result_id,
    coalesce(s.zone,factory_default_zone(s.producer)) AS zone,coalesce(s.zone_position,s.task_id) AS zone_position,s.required_capability,s.required_engine
  FROM state_compute_scheduling s
  WHERE (SELECT compute_order_cut_epoch()) IS NULL OR compute_order_cancelled(s.id,s.task_id,coalesce(s.zone,factory_default_zone(s.producer)),
    coalesce(s.zone_position,s.task_id),s.state) IS NULL;

-- Effective reads use indexed open ranges; the original view remains the writable relation.
CREATE OR REPLACE VIEW state_compute_effective_work AS
  SELECT live.id,w.verb,w.request,live.state,w.due_at,live.waits,w.opened_at,w.lanes,w.lease,live.lease_until,
    w.leased_to,w.leased_at,w.lease_prev,w.leased_to_prev,w.lease_prev_until,w.needs,w.canon,w.fact_engine,w.fact_at,
    w.odd,w.withdrawn_at,w.witnesses,w.producer,w.initiator,w.task_id,w.result_id,w.zone,w.zone_position,
    w.required_capability,w.required_engine
  FROM state_compute_effective_open live CROSS JOIN LATERAL (
    SELECT w.* FROM state_compute_work w WHERE w.id=live.id OFFSET 0
  ) w
  UNION ALL SELECT w.* FROM state_compute_work w WHERE w.state<'open'
  UNION ALL SELECT w.* FROM state_compute_work w WHERE w.state>'open';

CREATE OR REPLACE FUNCTION compute_order_cut_immutable() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  IF TG_TABLE_NAME='relation_compute_order_cut_protection' AND TG_OP<>'DELETE' AND NOT EXISTS(
    SELECT 1 FROM record_compute_order_cut_activations WHERE cut_id=NEW.cut_id) THEN
    IF TG_OP='UPDATE' AND (NEW.cut_id,NEW.question) IS DISTINCT FROM (OLD.cut_id,OLD.question) THEN
      RAISE EXCEPTION 'captured protection identity is immutable';END IF;
    RETURN NEW;
  END IF;
  RAISE EXCEPTION 'activated order cancellation is immutable';
END $$;
DROP TRIGGER IF EXISTS order_cut_retained ON entity_compute_order_cuts;
CREATE TRIGGER order_cut_retained BEFORE UPDATE OR DELETE ON entity_compute_order_cuts FOR EACH ROW EXECUTE FUNCTION compute_order_cut_immutable();
DROP TRIGGER IF EXISTS order_cut_activation_retained ON record_compute_order_cut_activations;
CREATE TRIGGER order_cut_activation_retained BEFORE UPDATE OR DELETE ON record_compute_order_cut_activations FOR EACH ROW EXECUTE FUNCTION compute_order_cut_immutable();
DROP TRIGGER IF EXISTS order_cut_protection_retained ON relation_compute_order_cut_protection;
CREATE TRIGGER order_cut_protection_retained BEFORE INSERT OR UPDATE OR DELETE ON relation_compute_order_cut_protection FOR EACH ROW EXECUTE FUNCTION compute_order_cut_immutable();

DROP TRIGGER IF EXISTS order_cut_capture_retained ON record_compute_order_cut_captures;
CREATE TRIGGER order_cut_capture_retained BEFORE UPDATE OR DELETE ON record_compute_order_cut_captures FOR EACH ROW EXECUTE FUNCTION compute_order_cut_immutable();

-- Dispatch phases are a projection of the current round's linked evidence.
-- An anchor represents first computation for engines without a valid answer.
CREATE TABLE IF NOT EXISTS state_compute_dispatch_phases (
  question text COLLATE "C" NOT NULL REFERENCES state_compute_scheduling(id) ON DELETE CASCADE,
  task_id bigint NOT NULL,
  engine text COLLATE "C" NOT NULL,
  witness_owner text COLLATE "C" NOT NULL,
  witness_net text COLLATE "C" NOT NULL,
  anchor boolean NOT NULL,
  zone bigint NOT NULL,
  position bigint NOT NULL,
  PRIMARY KEY(question,engine)
);
CREATE INDEX IF NOT EXISTS dispatch_phase_fifo ON state_compute_dispatch_phases
  (zone,engine,anchor,witness_owner,witness_net,position,question);
CREATE TABLE IF NOT EXISTS state_compute_dispatch_build (
  id integer PRIMARY KEY CHECK(id=1), cursor_id text COLLATE "C", ready boolean NOT NULL
);
INSERT INTO state_compute_dispatch_build
  SELECT 1,NULL,NOT EXISTS(SELECT 1 FROM state_compute_scheduling WHERE state='open' LIMIT 1)
  ON CONFLICT DO NOTHING;

CREATE OR REPLACE FUNCTION factory_refresh_phase(text) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE s state_compute_scheduling%ROWTYPE; z bigint; pos bigint;
BEGIN
  SELECT * INTO s FROM state_compute_scheduling WHERE id=$1 FOR NO KEY UPDATE;
  DELETE FROM state_compute_dispatch_phases WHERE question=$1;
  IF s.state IS DISTINCT FROM 'open' THEN RETURN; END IF;
  z:=coalesce(s.zone,factory_default_zone(s.producer)); pos:=coalesce(s.zone_position,s.task_id);
  IF EXISTS(SELECT 1 FROM compute_order_cut() c WHERE s.task_id<=c.task_cutoff
    AND (z,pos,s.id)>(c.keep_zone,c.keep_position,c.keep_id)
    AND NOT EXISTS(SELECT FROM relation_compute_order_cut_protection p WHERE p.cut_id=c.id AND p.question=s.id))
    OR compute_order_cancelled(s.id,s.task_id,z,pos,s.state) IS NOT NULL THEN RETURN; END IF;
  INSERT INTO state_compute_dispatch_phases(question,task_id,engine,witness_owner,witness_net,anchor,zone,position)
    SELECT s.id,s.task_id,a.engine,a.owner,a.net,row_number() OVER(ORDER BY a.id DESC)=1,z,pos
    FROM (SELECT DISTINCT ON (r.engine) r.engine,r.id,r.owner,r.net
      FROM relation_task_answer_evidence e JOIN record_candidate_answers r ON r.id=e.answer_id
      WHERE e.task_id=s.task_id AND r.question=s.id AND r.void=0 AND r.official=0
      ORDER BY r.engine,r.id) a;
  IF NOT FOUND THEN
    INSERT INTO state_compute_dispatch_phases VALUES(s.id,s.task_id,'','','',true,z,pos);
  END IF;
END $$;
REVOKE ALL ON FUNCTION factory_refresh_phase(text) FROM PUBLIC;

CREATE OR REPLACE FUNCTION factory_phase_schedule_event() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  IF TG_OP='UPDATE' AND (NEW.state,NEW.task_id,NEW.zone,NEW.zone_position,NEW.producer)
      IS NOT DISTINCT FROM (OLD.state,OLD.task_id,OLD.zone,OLD.zone_position,OLD.producer) THEN RETURN NULL; END IF;
  PERFORM factory_refresh_phase(NEW.id);
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS dispatch_phase_schedule ON state_compute_scheduling;
CREATE TRIGGER dispatch_phase_schedule AFTER INSERT OR UPDATE OF state,task_id,zone,zone_position,producer
  ON state_compute_scheduling FOR EACH ROW EXECUTE FUNCTION factory_phase_schedule_event();

CREATE OR REPLACE FUNCTION factory_phase_evidence_event() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  IF TG_OP<>'INSERT' THEN PERFORM factory_refresh_phase(s.id) FROM entity_compute_tasks t
    JOIN state_compute_scheduling s ON s.id=t.computation AND s.task_id=t.id WHERE t.id=OLD.task_id; END IF;
  IF TG_OP<>'DELETE' THEN PERFORM factory_refresh_phase(s.id) FROM entity_compute_tasks t
    JOIN state_compute_scheduling s ON s.id=t.computation AND s.task_id=t.id WHERE t.id=NEW.task_id; END IF;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS dispatch_phase_evidence ON relation_task_answer_evidence;
CREATE TRIGGER dispatch_phase_evidence AFTER INSERT OR DELETE OR UPDATE OF task_id,answer_id
  ON relation_task_answer_evidence FOR EACH ROW EXECUTE FUNCTION factory_phase_evidence_event();

CREATE OR REPLACE FUNCTION factory_phase_answer_event() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  PERFORM factory_refresh_phase(s.id) FROM relation_task_answer_evidence e JOIN entity_compute_tasks t ON t.id=e.task_id
    JOIN state_compute_scheduling s ON s.id=t.computation AND s.task_id=t.id WHERE e.answer_id=NEW.id;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS dispatch_phase_answer ON record_candidate_answers;
CREATE TRIGGER dispatch_phase_answer AFTER UPDATE OF void,official,owner,net,engine,question ON record_candidate_answers
  FOR EACH ROW EXECUTE FUNCTION factory_phase_answer_event();

CREATE OR REPLACE FUNCTION factory_phase_cancellation_event() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  IF TG_OP<>'INSERT' THEN PERFORM factory_refresh_phase(OLD.question); END IF;
  IF TG_OP<>'DELETE' THEN PERFORM factory_refresh_phase(NEW.question); END IF;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS dispatch_phase_cancellation ON record_compute_order_cancellations;
CREATE TRIGGER dispatch_phase_cancellation AFTER INSERT OR UPDATE OR DELETE ON record_compute_order_cancellations
  FOR EACH ROW EXECUTE FUNCTION factory_phase_cancellation_event();

CREATE OR REPLACE FUNCTION factory_phase_cut_event() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  UPDATE state_compute_dispatch_build SET ready=false,cursor_id=NULL WHERE id=1;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS dispatch_phase_cut ON record_compute_order_cut_activations;
CREATE TRIGGER dispatch_phase_cut AFTER INSERT ON record_compute_order_cut_activations
  FOR EACH ROW EXECUTE FUNCTION factory_phase_cut_event();

CREATE OR REPLACE FUNCTION factory_build_phase_page(integer) RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE progress state_compute_dispatch_build%ROWTYPE; entry record; previous text; n integer:=0;
BEGIN
  IF $1 IS NULL OR $1 NOT BETWEEN 1 AND 1000 THEN RAISE EXCEPTION 'invalid dispatch build page'; END IF;
  PERFORM compute_order_cut_lock();
  SELECT * INTO STRICT progress FROM state_compute_dispatch_build WHERE id=1 FOR UPDATE;
  IF progress.ready THEN RETURN true; END IF;
  previous:=progress.cursor_id;
  FOR entry IN
    WITH page AS MATERIALIZED (
      SELECT s.id,s.state,s.task_id,coalesce(s.zone,factory_default_zone(s.producer)) z,coalesce(s.zone_position,s.task_id) pos
      FROM state_compute_scheduling s WHERE s.id>=coalesce(previous,'') AND (previous IS NULL OR s.id<>previous) ORDER BY s.id LIMIT $1
    ), cut AS MATERIALIZED (SELECT * FROM compute_order_cut())
    SELECT p.id, p.state='open' AND (NOT EXISTS(SELECT FROM cut c WHERE p.task_id<=c.task_cutoff
      AND (p.z,p.pos,p.id)>(c.keep_zone,c.keep_position,c.keep_id))
      OR EXISTS(SELECT FROM relation_compute_order_cut_protection h JOIN cut c ON c.id=h.cut_id WHERE h.question=p.id)
      OR EXISTS(SELECT FROM state_compute_dispatch_phases d WHERE d.question=p.id)) AS recheck
    FROM page p ORDER BY p.id
  LOOP
    IF entry.recheck THEN PERFORM factory_refresh_phase(entry.id); END IF;
    previous:=entry.id; n:=n+1;
  END LOOP;
  UPDATE state_compute_dispatch_build SET cursor_id=previous,ready=(n<$1) WHERE id=1;
  RETURN n<$1;
END $$;
REVOKE ALL ON FUNCTION factory_build_phase_page(integer) FROM PUBLIC;

-- One seek per witness group, regardless of the number of tasks answered by that group.
CREATE OR REPLACE FUNCTION factory_phase_groups()
RETURNS TABLE(zone bigint,engine text,anchor boolean,witness_owner text,witness_net text)
LANGUAGE sql STABLE AS $$
  WITH RECURSIVE g AS (
    (SELECT p.zone,p.engine,p.anchor,p.witness_owner,p.witness_net FROM state_compute_dispatch_phases p
       ORDER BY 1,2,3,4,5 LIMIT 1)
    UNION ALL
    SELECT n.* FROM g CROSS JOIN LATERAL (
      SELECT p.zone,p.engine,p.anchor,p.witness_owner,p.witness_net FROM state_compute_dispatch_phases p
      WHERE (p.zone,p.engine,p.anchor,p.witness_owner,p.witness_net)>(g.zone,g.engine,g.anchor,g.witness_owner,g.witness_net)
      ORDER BY 1,2,3,4,5 LIMIT 1) n)
  SELECT * FROM g
$$;

CREATE OR REPLACE FUNCTION factory_phase_stock(served text, at_time text, wanted bigint, review boolean)
RETURNS bigint LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT CASE WHEN (SELECT ready FROM state_compute_dispatch_build WHERE id=1) THEN (
    SELECT count(*) FROM (
      SELECT hit.question FROM factory_phase_groups() g CROSS JOIN LATERAL (
        SELECT p.question FROM state_compute_dispatch_phases p
        JOIN state_compute_scheduling s ON s.id=p.question AND s.task_id=p.task_id
        WHERE (p.zone,p.engine,p.anchor,p.witness_owner,p.witness_net)=(g.zone,g.engine,g.anchor,g.witness_owner,g.witness_net)
          AND (review OR g.engine='' OR NOT EXISTS(SELECT 1 FROM state_compute_dispatch_phases h
            WHERE h.question=p.question AND h.engine=served))
          AND s.state='open' AND s.waits=0 AND (s.lease_until IS NULL OR s.lease_until<at_time)
          AND (s.required_engine IS NULL OR s.required_engine=served)
          AND (s.required_capability IS NULL OR s.required_capability='fixed-board-input-v1')
          AND s.lanes IS NULL AND s.verb IN('simulate','optimize')
          AND compute_order_stock_dispatchable(s.task_id,p.zone)
          AND compute_order_cancelled(s.id,s.task_id,p.zone,p.position,s.state) IS NULL
        LIMIT wanted
      ) hit WHERE (review AND g.engine=served) OR (NOT review AND g.engine<>served AND g.anchor)
      LIMIT wanted
    ) bounded
  ) END
$$;

-- Count completed first computations over the observation window, including
-- rounds already settled. A second answer in the same window contributes once.
CREATE OR REPLACE FUNCTION factory_first_completions(served text,since_at text,until_at text)
RETURNS bigint LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  WITH recent AS MATERIALIZED (
    SELECT DISTINCT a.task_id,a.question FROM record_candidate_answers a
    WHERE a.engine=served AND a.at>=since_at AND a.at<until_at AND a.official=0 AND a.void=0 AND a.task_id IS NOT NULL)
  SELECT count(*) FROM recent r WHERE NOT EXISTS (
    SELECT 1 FROM relation_task_answer_evidence e JOIN record_candidate_answers a ON a.id=e.answer_id
    WHERE e.task_id=r.task_id AND a.question=r.question AND a.engine=served AND a.at<since_at AND a.official=0 AND a.void=0)
$$;

CREATE OR REPLACE FUNCTION factory_current_review(q text, served text)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  SELECT CASE WHEN (SELECT ready FROM state_compute_dispatch_build WHERE id=1)
    THEN EXISTS(SELECT FROM state_compute_dispatch_phases p WHERE p.question=q AND p.engine=served)
    ELSE EXISTS(SELECT FROM state_compute_candidate_answers a WHERE a.question=q AND a.engine=served AND a.void=0 AND a.official=0) END
$$;

CREATE OR REPLACE FUNCTION factory_only_own_reviews(served text, owner_id text, network_id text)
RETURNS boolean LANGUAGE sql STABLE AS $$
  WITH g AS MATERIALIZED (SELECT * FROM factory_phase_groups())
  SELECT (SELECT ready FROM state_compute_dispatch_build WHERE id=1)
    AND EXISTS(SELECT FROM g WHERE engine=served)
    AND NOT EXISTS(SELECT FROM g WHERE engine=served AND witness_owner<>owner_id AND (network_id='' OR witness_net<>network_id))
    AND NOT EXISTS(SELECT FROM g WHERE anchor AND engine<>served AND EXISTS(
      SELECT FROM state_compute_dispatch_phases p WHERE
        (p.zone,p.engine,p.anchor,p.witness_owner,p.witness_net)=(g.zone,g.engine,g.anchor,g.witness_owner,g.witness_net)
        AND NOT EXISTS(SELECT FROM state_compute_dispatch_phases h WHERE h.question=p.question AND h.engine=served)))
$$;

-- No profile, account or receipt key belongs in a build, page or witness.
CREATE TABLE IF NOT EXISTS record_private_explorations (
  request_id TEXT COLLATE "C" PRIMARY KEY,
  holder TEXT COLLATE "C" NOT NULL,
  submitted_at TEXT COLLATE "C" NOT NULL,
  build JSONB NOT NULL,
  phase TEXT NOT NULL DEFAULT 'pending',
  weapon TEXT COLLATE "C" NOT NULL,
  ruler TEXT COLLATE "C" NOT NULL,
  mode TEXT COLLATE "C" NOT NULL,
  prefer BOOLEAN NOT NULL DEFAULT false,
  identity TEXT COLLATE "C",
  first_entry BOOLEAN,
  mods_key TEXT COLLATE "C",
  question TEXT COLLATE "C",
  task_id BIGINT,
  score DOUBLE PRECISION,
  metric TEXT,
  measured_at TEXT,
  measured_by TEXT,
  best_place BIGINT,
  ranked_score DOUBLE PRECISION,
  ranked_at TEXT,
  ranked_engine TEXT,
  previous_best DOUBLE PRECISION,
  record_score DOUBLE PRECISION,
  record_at TEXT
);
REVOKE ALL ON record_private_explorations FROM PUBLIC;
CREATE INDEX IF NOT EXISTS exploration_history ON record_private_explorations(holder,submitted_at DESC,request_id DESC);
CREATE INDEX IF NOT EXISTS exploration_waiting ON record_private_explorations(holder,submitted_at DESC)
 WHERE prefer AND task_id IS NOT NULL AND score IS NULL;
CREATE INDEX IF NOT EXISTS exploration_measure ON record_private_explorations(identity,ruler,mode) WHERE score IS NULL;
CREATE INDEX IF NOT EXISTS exploration_ranks ON record_private_explorations(weapon,ruler,mode,mods_key) WHERE best_place IS DISTINCT FROM 1;

CREATE TABLE IF NOT EXISTS entity_compute_campaigns (
  id TEXT COLLATE "C" PRIMARY KEY,
  weapon TEXT COLLATE "C" NOT NULL,
  ruler TEXT COLLATE "C" NOT NULL,
  kind TEXT COLLATE "C" NOT NULL CHECK (kind IN ('official', 'community')),
  order_id TEXT COLLATE "C",
  state TEXT COLLATE "C" NOT NULL DEFAULT 'active' CHECK (state IN ('active', 'completed', 'archived')),
  pinned BOOLEAN NOT NULL DEFAULT false,
  why TEXT COLLATE "C" NOT NULL DEFAULT '' CHECK (kind = 'official' OR why = ''),
  creator_code TEXT COLLATE "C" NOT NULL DEFAULT '',
  total_tasks BIGINT NOT NULL DEFAULT 0 CHECK (total_tasks >= 0),
  settled_tasks BIGINT NOT NULL DEFAULT 0 CHECK (settled_tasks >= 0),
  open_tasks BIGINT NOT NULL DEFAULT 0 CHECK (open_tasks >= 0),
  participant_count BIGINT NOT NULL DEFAULT 0 CHECK (participant_count >= 0),
  wish_count BIGINT NOT NULL DEFAULT 0 CHECK (wish_count >= 0),
  merit_escrowed BIGINT NOT NULL DEFAULT 0 CHECK (merit_escrowed >= 0),
  merit_spent BIGINT NOT NULL DEFAULT 0 CHECK (merit_spent >= 0),
  created_at TEXT COLLATE "C" NOT NULL,
  updated_at TEXT COLLATE "C" NOT NULL,
  last_progress_at TEXT COLLATE "C" NOT NULL,
  completed_at TEXT COLLATE "C"
);
CREATE UNIQUE INDEX IF NOT EXISTS compute_campaigns_active_scope ON entity_compute_campaigns (weapon, ruler) WHERE state = 'active';
CREATE INDEX IF NOT EXISTS compute_campaigns_listing ON entity_compute_campaigns (state, pinned DESC, kind, participant_count DESC, created_at DESC);

CREATE TABLE IF NOT EXISTS state_campaign_open_tasks (
  campaign_id TEXT COLLATE "C" NOT NULL REFERENCES entity_compute_campaigns(id) ON DELETE CASCADE,
  question TEXT COLLATE "C" NOT NULL,
  task_id BIGINT NOT NULL,
  position BIGINT NOT NULL,
  PRIMARY KEY (campaign_id, question)
);
CREATE INDEX IF NOT EXISTS campaign_open_tasks_pick ON state_campaign_open_tasks (campaign_id, position, question);

CREATE TABLE IF NOT EXISTS state_campaign_preferred_leases (
  question TEXT COLLATE "C" NOT NULL,
  task_id BIGINT NOT NULL,
  lease TEXT COLLATE "C" NOT NULL,
  campaign_id TEXT COLLATE "C" NOT NULL,
  leased_at TEXT COLLATE "C" NOT NULL,
  PRIMARY KEY (question, task_id, lease)
);
CREATE INDEX IF NOT EXISTS campaign_preferred_leases_task ON state_campaign_preferred_leases (question, task_id);

DO $compute_campaigns_grants$
BEGIN
  IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'wfsim_factoryd') THEN
    GRANT SELECT, INSERT, UPDATE, DELETE ON entity_compute_campaigns, state_campaign_open_tasks, state_campaign_preferred_leases TO wfsim_factoryd;
  END IF;
END $compute_campaigns_grants$;

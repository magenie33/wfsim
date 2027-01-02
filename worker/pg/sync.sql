-- THE FACT FACTORY'S CHOICES IN THE DATABASE (docs/BOARD.md §"The sync in the
-- database"): which question a witness may take and in what order, who is
-- asking, a question restated from its demands, and protocol 8's whole sync as
-- one call (`board_sync`). worker/tasks.js and worker/sync.js call these and
-- state none of it again, so the JS path and the procedure hand out by one rule.
-- Applied after schema.sql and library.sql, by the role that owns the tables,
-- and again whenever it changes — every statement replaces what it defines:
--
--   psql -d wfsim -f worker/pg/sync.sql
--
-- Instants are ISO-ms text (schema.sql); arguments are positional, as a column
-- of the same name would shadow a named one inside a SQL function.

-- Changing an accepted canonical output is a fresh round, including official corrections.
CREATE OR REPLACE FUNCTION compute_result_round() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE selected entity_compute_results%ROWTYPE;
BEGIN
  SELECT r.* INTO selected FROM state_compute_scheduling s JOIN entity_compute_results r ON r.id=s.result_id
    WHERE s.id=NEW.computation AND s.task_id=NEW.task_id AND r.task_id=NEW.task_id FOR UPDATE OF s;
  IF FOUND AND (selected.canon,selected.engine) IS DISTINCT FROM (NEW.canon,NEW.engine) THEN
    RAISE EXCEPTION 'changing an accepted output requires a new compute task';
  END IF;
  RETURN NEW;
END $$;
DROP TRIGGER IF EXISTS compute_result_round ON entity_compute_results;
CREATE TRIGGER compute_result_round BEFORE INSERT ON entity_compute_results
  FOR EACH ROW EXECUTE FUNCTION compute_result_round();

CREATE OR REPLACE FUNCTION compute_prepare_correction(text,bigint,text,text,text,text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE held state_compute_scheduling%ROWTYPE; selected entity_compute_results%ROWTYPE; next_task bigint;
BEGIN
  SELECT * INTO held FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF NOT FOUND OR held.task_id IS DISTINCT FROM $2 THEN
    RAISE EXCEPTION 'compute task changed before correction' USING ERRCODE='40001';
  END IF;
  SELECT * INTO selected FROM entity_compute_results WHERE id=held.result_id AND task_id=held.task_id;
  IF NOT FOUND OR (selected.canon,selected.engine) IS NOT DISTINCT FROM ($3,$4) THEN RETURN held.task_id; END IF;
  next_task:=compute_open_task($1,'official_correction',$4,$5,true);
  INSERT INTO relation_task_answer_evidence(task_id,answer_id,role)
    SELECT next_task,a.id,'accepted_correction' FROM record_candidate_answers a
      JOIN relation_task_answer_evidence e ON e.answer_id=a.id AND e.task_id=held.task_id
    WHERE a.question=$1 AND a.id IN(SELECT value::bigint FROM jsonb_array_elements_text($6::jsonb)) AND a.void=0
    ON CONFLICT DO NOTHING;
  RETURN next_task;
END $$;

-- A LEASE ANOTHER MAY TAKE: none, run out, or held past the ceiling (dial
-- `row_ceiling_ms`, here in seconds) at instant $3.
CREATE OR REPLACE FUNCTION factory_takeable(text, text, text, bigint) RETURNS boolean
LANGUAGE sql STABLE AS $$
  SELECT $1 IS NULL OR $1 < $3
    OR $2 < to_char(($3::timestamptz AT TIME ZONE 'UTC') - make_interval(secs => $4), 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
$$;

-- …AND TAKING ONE keeps the holder computing longest as the one before, its
-- answer still counted: one still beating there stays, else the one taken from
-- if it still beats; a lease run out keeps nobody. Arguments: the row's
-- lease_prev, leased_to_prev, lease_prev_until, lease, leased_to, lease_until,
-- and the instant; set as `(lease_prev, leased_to_prev, lease_prev_until)`.
CREATE OR REPLACE FUNCTION factory_supersede(text, text, text, text, text, text, text)
RETURNS TABLE (lease_prev text, leased_to_prev text, lease_prev_until text)
LANGUAGE sql IMMUTABLE AS $$
  SELECT CASE WHEN $3 >= $7 THEN $1 WHEN $6 >= $7 THEN $4 END,
         CASE WHEN $3 >= $7 THEN $2 WHEN $6 >= $7 THEN $5 END,
         CASE WHEN $3 >= $7 THEN $3 WHEN $6 >= $7 THEN $6 END;
$$;

-- WHO HAS HAD THEIR SHARE (docs/BOARD.md §"Who asked"): each coded initiator
-- holding more live leases at $1 than dial `initiator_share_pct` of all of them,
-- and more than `initiator_floor_rows`. Off (none) while the share is 0; the
-- dials are read here as worker/dials.js states them, an unset one its default.
CREATE OR REPLACE FUNCTION factory_capped(text) RETURNS SETOF text LANGUAGE sql STABLE AS $$
  WITH d AS (SELECT COALESCE((SELECT value FROM state_factory_parameters WHERE name = 'initiator_share_pct'), 0) AS pct,
                    COALESCE((SELECT value FROM state_factory_parameters WHERE name = 'initiator_floor_rows'), 50) AS floor),
  held AS MATERIALIZED (SELECT initiator FROM state_compute_work WHERE leased_to IS NOT NULL AND lease_until > $1)
  SELECT h.initiator FROM held h
  WHERE (SELECT pct FROM d) > 0 AND (h.initiator LIKE 'user:%' OR h.initiator LIKE 'bot:%')
  GROUP BY h.initiator
  HAVING count(*) > GREATEST((SELECT floor FROM d), (SELECT pct FROM d) / 100 * (SELECT count(*) FROM held))
$$;

-- A dispatch candidate already carries its current task identity. A round may
-- explicitly inherit evidence originally submitted to another round.
CREATE OR REPLACE FUNCTION factory_task_answers(text,bigint) RETURNS SETOF record_candidate_answers
LANGUAGE sql STABLE AS $$
  SELECT a.* FROM relation_task_answer_evidence e
    JOIN record_candidate_answers a ON a.id=e.answer_id
    WHERE e.task_id=$2 AND a.question=$1
$$;

-- WHAT A WITNESS MAY ANSWER, whatever the state (the caller names it, so the
-- order's index is used): a question leased to nobody it must wait for, with
-- the cores a first answer needs at its age, not answered on this engine by any
-- of its owner's devices nor its network, not refused by its engine, due before
-- $8 when given, not asked by an initiator past its share (`factory_capped`),
-- and not just queued for the settler (dial `settle_grace_ms`).
-- $1 at, $2 official, $3 lanes, $4 engine, $5 siblings (json), $6 owner,
-- $7 net, $8 before, $9 row ceiling and $10 settle grace in seconds.
-- Keep the lane answer lookup correlated instead of hashing the entire history.
CREATE OR REPLACE FUNCTION factory_eligible(text, bigint, bigint, text, text, text, text, text, bigint, bigint)
RETURNS SETOF state_compute_work LANGUAGE sql STABLE AS $$
  SELECT q.* FROM state_compute_work q
  WHERE factory_takeable(q.lease_until, q.leased_at, $1, $9)
    AND compute_order_stock_dispatchable(q.task_id,q.zone)
    AND (q.required_engine IS NULL OR q.required_engine=$4)
    AND ($2=1 OR q.required_capability IS NULL OR $5::jsonb ? ('cap:'||q.required_capability))
    AND (q.verb NOT IN ('simulate_report', 'optimize_report') OR $5::jsonb ? 'cap:calculation-reports-v1')
    AND ($2 = 1 OR q.lanes IS NULL OR EXISTS (SELECT 1 FROM (SELECT 1 FROM factory_task_answers(q.id,q.task_id) x OFFSET 0) answered)
         OR $3 >= (SELECT min((t ->> 'lanes')::numeric) FROM jsonb_array_elements(q.lanes::jsonb) t
                   WHERE (t ->> 'after_ms')::numeric <= extract(epoch FROM ($1::timestamptz - q.opened_at::timestamptz)) * 1000))
    -- Read this question before filtering its engine: a newly released engine
    -- absent from ANALYZE can otherwise scan its whole day of answers per pick.
    AND NOT EXISTS (SELECT 1 FROM (SELECT a.engine, a.device, a.owner, a.net FROM factory_task_answers(q.id,q.task_id) a OFFSET 0) a
          WHERE a.engine = $4
            AND (a.device IN (SELECT value FROM jsonb_array_elements_text($5::jsonb)) OR a.owner = $6 OR ($7 <> '' AND a.net = $7)))
    AND NOT EXISTS (SELECT 1 FROM record_engine_refusals r WHERE r.question = q.id AND r.engine = $4
          AND r.device IN (SELECT value FROM jsonb_array_elements_text($5::jsonb)))
    AND ($8 IS NULL OR q.due_at < $8)
    AND (q.initiator IS NULL OR q.initiator NOT IN (SELECT factory_capped($1)))
    AND NOT EXISTS (SELECT 1 FROM state_pending_verifications s WHERE s.question = q.id
          AND s.queued_at > to_char(($1::timestamptz AT TIME ZONE 'UTC') - make_interval(secs => $10), 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))
$$;

-- Phase buckets are ordered within a business zone. The cap is applied to eligible
-- rows in each bucket before merging FIFO prefixes. Only the final prefix is locked.
CREATE OR REPLACE FUNCTION factory_phase_candidates(at_time text, lanes bigint, served text, siblings text,
  owner_id text, network_id text, due_before text, ceiling_s bigint, grace_s bigint, verbs text,
  wanted bigint, excluded text, from_producer text, lock_rows boolean, picked_ids text[])
RETURNS SETOF state_compute_work LANGUAGE plpgsql SET jit=off AS $$
DECLARE tier record; item record; remaining bigint:=wanted; last_pos bigint; last_id text; scanned bigint;
BEGIN
  FOR tier IN
    SELECT g.zone,(g.engine=served) reviewing,jsonb_agg(to_jsonb(g)) buckets FROM factory_phase_groups() g
    WHERE (g.engine=served AND g.witness_owner<>owner_id AND (network_id='' OR g.witness_net<>network_id))
      OR (g.engine<>served AND g.anchor)
    GROUP BY g.zone,(g.engine=served) ORDER BY g.zone,(g.engine=served) DESC
  LOOP
    last_pos:=NULL; last_id:=NULL;
    LOOP
      scanned:=0;
      FOR item IN
        WITH candidates AS MATERIALIZED (
          SELECT hit.* FROM jsonb_to_recordset(tier.buckets) AS b(engine text,anchor boolean,witness_owner text,witness_net text)
          CROSS JOIN LATERAL (
            SELECT p.position,p.question,ROW(q.*)::state_compute_work AS picked
            FROM state_compute_dispatch_phases p
            CROSS JOIN LATERAL (SELECT e.* FROM factory_eligible(at_time,0,lanes,served,siblings,owner_id,network_id,
              due_before,ceiling_s,grace_s) e WHERE e.id=p.question AND e.task_id=p.task_id AND e.state='open' OFFSET 0) q
            WHERE (p.zone,p.engine,p.anchor,p.witness_owner,p.witness_net)=(tier.zone,b.engine,b.anchor,b.witness_owner,b.witness_net)
              AND p.question <> ALL(picked_ids)
              AND (last_pos IS NULL OR (p.position,p.question)>(last_pos,last_id COLLATE "C"))
              AND (tier.reviewing OR b.engine='' OR NOT EXISTS(SELECT FROM state_compute_dispatch_phases current
                WHERE current.question=p.question AND current.engine=served))
              AND (verbs IS NULL OR q.waits=0 AND verbs::jsonb ? q.verb)
              AND (from_producer IS NULL OR q.producer=from_producer)
              AND (excluded IS NULL OR coalesce(q.request::jsonb#>>'{record,weapon}',q.request::jsonb->>'weapon')
                NOT IN(SELECT jsonb_array_elements_text(excluded::jsonb)))
            ORDER BY p.position,p.question LIMIT remaining
          ) hit ORDER BY hit.position,hit.question LIMIT remaining)
        SELECT c.* FROM candidates c ORDER BY c.position,c.question
      LOOP
        scanned:=scanned+1; last_pos:=item.position; last_id:=item.question;
        IF lock_rows THEN
          PERFORM 1 FROM state_compute_scheduling s WHERE s.id=item.question AND s.task_id=(item.picked).task_id
            AND s.state='open' AND factory_takeable(s.lease_until,s.leased_at,at_time,ceiling_s) FOR UPDATE SKIP LOCKED;
          IF NOT FOUND THEN CONTINUE; END IF;
          IF NOT EXISTS(SELECT 1 FROM factory_eligible(at_time,0,lanes,served,siblings,owner_id,network_id,
            due_before,ceiling_s,grace_s) e WHERE e.id=item.question AND e.task_id=(item.picked).task_id AND e.state='open'
              AND e.zone=tier.zone AND e.zone_position=item.position
              AND (verbs IS NULL OR e.waits=0 AND verbs::jsonb ? e.verb)
              AND (from_producer IS NULL OR e.producer=from_producer)) THEN CONTINUE; END IF;
          IF tier.reviewing<>EXISTS(SELECT FROM state_compute_dispatch_phases h WHERE h.question=item.question
            AND h.engine=served) THEN CONTINUE; END IF;
        END IF;
        RETURN NEXT item.picked;
        remaining:=remaining-1; IF remaining=0 THEN RETURN; END IF;
      END LOOP;
      EXIT WHEN scanned=0 OR NOT lock_rows;
    END LOOP;
  END LOOP;
END $$;

-- Executable work is selected by zone, then its position within that zone.
-- Each disjoint range applies eligibility, FIFO and its bound before the final merge.
-- Filter open state after the point lookup so the open index is not scanned per task.
CREATE OR REPLACE FUNCTION factory_candidates(text,bigint,bigint,text,text,text,text,text,bigint,bigint,text,text,bigint,text,text,text,boolean)
RETURNS SETOF state_compute_work LANGUAGE plpgsql SET jit=off AS $function$
DECLARE personal record; prefix_pick text;tail_pick text;found_count bigint;remaining bigint:=$13;cutoff bigint;indexed_tail boolean:=false;
allow_preference boolean:=$2=0 AND $17 AND $12 IS NOT NULL AND $14 IS NULL AND $15 IS NULL AND $16 IS NULL
    AND $11::jsonb ? 'open';
explorer text; preferred_campaign text; yield0 boolean; preferred state_compute_work; picked_ids text[]:='{}';
post_cut_pick text:=$post$
    (SELECT candidate.* FROM LATERAL(SELECT q.* FROM (
        SELECT guard.id,guard.task_id,coalesce(guard.zone,factory_default_zone(guard.producer)) AS zone,
          coalesce(guard.zone_position,guard.task_id) AS position FROM entity_compute_tasks t
          CROSS JOIN LATERAL (SELECT g.* FROM state_compute_scheduling g
            WHERE g.id=t.computation AND g.task_id=t.id OFFSET 0) guard
        WHERE t.id>$17::bigint
          AND guard.state='open'
          AND (coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id)
            >(SELECT keep_zone,keep_position,keep_id FROM cut)
        ORDER BY zone,position,guard.id OFFSET 0) ordered
      CROSS JOIN LATERAL(SELECT g.* FROM state_compute_scheduling g WHERE g.id=ordered.id OFFSET 0) guard
      CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q
      WHERE q.task_id=ordered.task_id AND q.state='open'
        AND (q.zone,q.zone_position,q.id)>(SELECT keep_zone,keep_position,keep_id FROM cut)
      ORDER BY ordered.zone,ordered.position,ordered.id LIMIT $13 /* lock */) candidate)
$post$;
pick text:=$pick$
  WITH cut AS MATERIALIZED(SELECT * FROM compute_order_cut()),
    eligible AS NOT MATERIALIZED(SELECT q.* FROM /* source */ q
      WHERE q.state IN(SELECT jsonb_array_elements_text($11::jsonb)) AND q.id <> ALL($18)
        AND ($2=0 OR q.state<>'open' OR q.due_at<$1)
        AND ($12 IS NULL OR q.waits=0 AND q.verb IN(SELECT jsonb_array_elements_text($12::jsonb)))
        AND ($14 IS NULL OR coalesce(q.request::jsonb#>>'{record,weapon}',q.request::jsonb->>'weapon') NOT IN(SELECT jsonb_array_elements_text($14::jsonb)))
        AND ($16 IS NULL OR q.producer=$16)
        -- An additional lead cannot make a related device independent. Two
        -- independent matching divergent answers complete that engine's work.
        AND ($15 IS NULL OR EXISTS (
          WITH prior AS MATERIALIZED (
            SELECT id,engine,device,owner,net,canon,official FROM factory_task_answers(q.id,q.task_id)
            WHERE void=0 AND engine IN ($4,$15)
          )
          SELECT FROM prior lead WHERE lead.engine=$15
            AND NOT EXISTS (SELECT FROM prior peer WHERE peer.owner=$6 OR ($7<>'' AND peer.net=$7)
              OR $5::jsonb ? peer.device)
            AND NOT EXISTS (
              SELECT FROM prior a JOIN prior b ON a.id<b.id AND a.engine=b.engine AND a.canon=b.canon
                AND a.owner<>b.owner AND (a.net='' OR a.net<>b.net)
              WHERE a.engine=$4 AND a.official=0 AND b.official=0 AND
                CASE WHEN lead.canon IS JSON OBJECT AND a.canon IS JSON OBJECT
                  THEN lead.canon::jsonb-'work'<>a.canon::jsonb-'work' ELSE lead.canon<>a.canon END
            )
        )))
  SELECT chosen.* FROM (
    (SELECT candidate.* FROM LATERAL(SELECT q.* FROM state_compute_scheduling guard CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q
      WHERE /* state */ AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9) AND ($12 IS NULL OR guard.waits=0) AND NOT EXISTS(SELECT 1 FROM cut) ORDER BY coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id LIMIT $13 /* lock */) candidate)
    UNION ALL
    (SELECT candidate.* FROM LATERAL(SELECT q.* FROM state_compute_scheduling guard CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q
      WHERE /* prefix enabled */ true AND EXISTS(SELECT 1 FROM cut) AND guard.state='open' AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9) AND ($12 IS NULL OR guard.waits=0)
        AND (coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id)<=(SELECT keep_zone,keep_position,keep_id FROM cut)
      ORDER BY coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id LIMIT $13 /* lock */) candidate)
    UNION ALL
    /* post-cut candidates */
    UNION ALL
    (SELECT candidate.* FROM LATERAL(SELECT q.* FROM (
        SELECT guard.id,guard.task_id,coalesce(guard.zone,factory_default_zone(guard.producer)) AS zone,
          coalesce(guard.zone_position,guard.task_id) AS position FROM compute_order_cut_protections() p
          JOIN state_compute_scheduling guard ON guard.id=p.question
        WHERE p.cut_id=(SELECT id FROM cut) AND guard.task_id<=(SELECT task_cutoff FROM cut) AND guard.state='open'
          AND (coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id)
            >(SELECT keep_zone,keep_position,keep_id FROM cut)
        ORDER BY zone,position,guard.id OFFSET 0) ordered
      CROSS JOIN LATERAL(SELECT g.* FROM state_compute_scheduling g WHERE g.id=ordered.id OFFSET 0) guard
      CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q
      WHERE q.task_id<=(SELECT task_cutoff FROM cut) AND q.task_id=ordered.task_id AND q.state='open'
        AND (q.zone,q.zone_position,q.id)>(SELECT keep_zone,keep_position,keep_id FROM cut)
      ORDER BY ordered.zone,ordered.position,ordered.id LIMIT $13 /* lock */) candidate)
    UNION ALL
    (SELECT candidate.* FROM LATERAL(SELECT q.* FROM state_compute_scheduling guard CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q
      WHERE $2=1 AND EXISTS(SELECT 1 FROM cut) AND guard.state<>'open' AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9)
      ORDER BY coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id LIMIT $13 /* lock */) candidate)
  ) chosen ORDER BY chosen.zone,chosen.zone_position,chosen.id LIMIT $13
$pick$;
BEGIN
  IF $13 IS NULL OR $13<1 OR $13>100000 THEN RAISE EXCEPTION 'invalid candidate bound';END IF;
  -- A linked volunteer may take their own unleased first calculation.
  -- This changes only that device's next ordinary pack. No reservation or queue write.
  IF allow_preference THEN
    SELECT val INTO explorer FROM jsonb_array_elements_text($5::jsonb) val WHERE val LIKE 'explore:%' LIMIT 1;
  END IF;
  IF explorer IS NOT NULL THEN
    FOR personal IN
      WITH recent AS MATERIALIZED (
        SELECT e.question,e.task_id FROM record_private_explorations e
        WHERE e.holder=explorer AND e.prefer AND e.score IS NULL AND e.task_id IS NOT NULL
          AND e.submitted_at >= to_char(($1::timestamptz - interval '24 hours') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
        ORDER BY e.submitted_at DESC LIMIT 64
      )
      SELECT DISTINCT question,task_id FROM recent ORDER BY task_id,question
    LOOP
      RETURN QUERY SELECT q.* FROM state_compute_scheduling guard
        CROSS JOIN LATERAL (SELECT e.* FROM factory_eligible($1,0,$3,$4,$5,$6,$7,$8,$9,$10) e
          WHERE e.id=personal.question AND e.task_id=personal.task_id OFFSET 0) q
        WHERE guard.id=q.id AND guard.task_id=q.task_id AND guard.state='open'
          AND (guard.lease_until IS NULL OR guard.lease_until<=$1)
          AND q.waits=0 AND $12::jsonb ? q.verb
          AND NOT EXISTS(SELECT FROM factory_task_answers(q.id,q.task_id) a WHERE a.void=0)
        FOR UPDATE OF guard SKIP LOCKED;
      IF FOUND THEN RETURN; END IF;
    END LOOP;
  END IF;
  -- Campaign preference uses the same eligibility rules for both witnesses.
  IF allow_preference THEN
    SELECT substr(val,10) INTO preferred_campaign FROM jsonb_array_elements_text($5::jsonb) val
      WHERE val LIKE 'campaign:%' LIMIT 1;
    yield0:=$5::jsonb ? 'campaign_yield0';
    IF preferred_campaign IS NOT NULL AND NOT (yield0 AND EXISTS (
      SELECT FROM state_compute_scheduling guard
      CROSS JOIN LATERAL (SELECT e.* FROM factory_eligible($1,0,$3,$4,$5,$6,$7,$8,$9,$10) e
        WHERE e.id=guard.id AND e.task_id=guard.task_id OFFSET 0) q
      WHERE guard.state='open' AND coalesce(guard.zone,factory_default_zone(guard.producer))=0
        AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9) AND q.waits=0 AND $12::jsonb ? q.verb
    )) THEN
      FOR preferred IN
        SELECT q.* FROM state_campaign_open_tasks t
        JOIN state_compute_scheduling guard ON (guard.id,guard.task_id)=(t.question,t.task_id)
        CROSS JOIN LATERAL (SELECT e.* FROM factory_eligible($1,0,$3,$4,$5,$6,$7,$8,$9,$10) e
          WHERE e.id=t.question AND e.task_id=t.task_id OFFSET 0) q
        WHERE t.campaign_id=preferred_campaign AND guard.state='open'
          AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9) AND q.waits=0 AND $12::jsonb ? q.verb
        ORDER BY t.position,t.question LIMIT remaining FOR UPDATE OF guard SKIP LOCKED
      LOOP
        RETURN NEXT preferred;
        remaining:=remaining-1;
        IF remaining<=0 THEN RETURN; END IF;
        picked_ids:=array_append(picked_ids,preferred.id);
      END LOOP;
    END IF;
  END IF;
  IF $2=0 AND $15 IS NULL AND (SELECT ready FROM state_compute_dispatch_build WHERE id=1) THEN
    IF NOT coalesce($11::jsonb ? 'open',false) THEN RETURN; END IF;
    RETURN QUERY SELECT * FROM factory_phase_candidates($1,$3,$4,$5,$6,$7,$8,$9,$10,$12,remaining,$14,$16,$17,picked_ids);
    RETURN;
  END IF;
  SELECT c.task_cutoff INTO cutoff FROM compute_order_cut() c;
  IF cutoff IS NULL THEN
    pick:=split_part(pick,'  SELECT chosen.* FROM (',1)||
      'SELECT q.* FROM state_compute_scheduling guard CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q WHERE /* state */ AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9) AND ($12 IS NULL OR guard.waits=0) ORDER BY coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id LIMIT $13 /* lock */';
  ELSIF $2=0 AND $15 IS NULL THEN
    -- A cut can reuse an index covering an earlier cutoff. An index missing earlier IDs cannot serve this cut.
    SELECT EXISTS(SELECT 1 FROM pg_index i WHERE i.indexrelid=to_regclass('compute_scheduling_stock_epoch_zone')
      AND i.indrelid=to_regclass('state_compute_scheduling') AND i.indisready AND i.indisvalid
      AND substring(pg_get_expr(i.indpred,i.indrelid) FROM 'task_id > ''?([0-9]+)')::bigint<=cutoff) INTO indexed_tail;
    IF indexed_tail THEN
      post_cut_pick:=$indexed$
      (SELECT candidate.* FROM LATERAL(SELECT q.* FROM state_compute_scheduling guard
        CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE (e.id,e.task_id)=(guard.id,guard.task_id) OFFSET 0) q
        WHERE guard.state='open' AND guard.task_id>/* stock cutoff */
          AND (coalesce(guard.zone,factory_default_zone(guard.producer))::numeric,coalesce(guard.zone_position,guard.task_id),guard.id)
            >(SELECT keep_zone::numeric,keep_position,keep_id FROM cut)
          AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9) AND ($12 IS NULL OR guard.waits=0)
        ORDER BY coalesce(guard.zone,factory_default_zone(guard.producer))::numeric,coalesce(guard.zone_position,guard.task_id),guard.id
        LIMIT $13 /* lock */) candidate)
      $indexed$;
      post_cut_pick:=replace(post_cut_pick,'/* stock cutoff */',cutoff::text);
    END IF;
  END IF;
  pick:=replace(pick,'/* post-cut candidates */',post_cut_pick);
  pick:=replace(pick,'/* source */',CASE WHEN $15 IS NULL THEN
    'factory_eligible($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)' ELSE
    '(SELECT e.* FROM state_task_answer_heads h CROSS JOIN LATERAL(SELECT e.* FROM factory_eligible($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) e WHERE e.id=h.question OFFSET 0) e WHERE h.engine=$15)' END);
  IF $15 IS NOT NULL THEN
    pick:=replace(pick,'FROM state_compute_scheduling guard CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q',
      'FROM eligible q JOIN state_compute_scheduling guard ON guard.id=q.id');
  END IF;
  pick:=replace(pick,'/* state */',CASE WHEN $2=0 THEN 'guard.state=''open''' ELSE 'guard.state IN(SELECT jsonb_array_elements_text($11::jsonb))' END);
  pick:=replace(pick,'/* lock */',CASE WHEN $17 THEN 'FOR UPDATE OF guard SKIP LOCKED' ELSE '' END);
  IF $2=0 AND cutoff IS NOT NULL AND $15 IS NOT NULL THEN
    -- Resolve the cut on served answer heads before touching the stock tail.
    pick:=split_part(pick,'  SELECT chosen.* FROM (',1)||$grace$
      SELECT q.* FROM eligible q JOIN state_compute_scheduling guard ON guard.id=q.id
      WHERE guard.state='open' AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9)
        AND ($12 IS NULL OR guard.waits=0)
        AND (guard.task_id>$17
          OR (q.zone,q.zone_position,q.id)<=(SELECT keep_zone,keep_position,keep_id FROM cut)
          OR guard.id IN(SELECT p.question FROM compute_order_cut_protections() p))
      ORDER BY q.zone,q.zone_position,q.id LIMIT $13 /* grace lock */
$grace$;
    pick:=replace(pick,'/* grace lock */',CASE WHEN $17 THEN 'FOR UPDATE OF guard SKIP LOCKED' ELSE '' END);
    RETURN QUERY EXECUTE pick USING $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,remaining,$14,$15,$16,cutoff,picked_ids;
    RETURN;
  END IF;
  IF $2=0 AND cutoff IS NOT NULL THEN
    prefix_pick:=split_part(pick,'  SELECT chosen.* FROM (',1)||$prefix$
      SELECT q.* FROM state_compute_scheduling guard
        CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q
      WHERE guard.state='open' AND (guard.required_engine IS NULL OR guard.required_engine=$4)
        AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9)
        AND ($12 IS NULL OR guard.waits=0)
        AND (coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id)
          <=(SELECT keep_zone,keep_position,keep_id FROM cut)
      ORDER BY coalesce(guard.zone,factory_default_zone(guard.producer)),coalesce(guard.zone_position,guard.task_id),guard.id
      LIMIT $13 /* lock */
$prefix$;
    IF $15 IS NOT NULL THEN
      prefix_pick:=replace(prefix_pick,'FROM state_compute_scheduling guard
        CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE e.id=guard.id OFFSET 0) q',
        'FROM eligible q JOIN state_compute_scheduling guard ON guard.id=q.id');
    END IF;
    prefix_pick:=replace(prefix_pick,'/* lock */',CASE WHEN $17 THEN 'FOR UPDATE OF guard SKIP LOCKED' ELSE '' END);
    RETURN QUERY EXECUTE prefix_pick USING $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,remaining,$14,$15,$16,cutoff,picked_ids;
    GET DIAGNOSTICS found_count=ROW_COUNT;
    remaining:=remaining-found_count;
    IF remaining<=0 THEN RETURN;END IF;
    pick:=replace(pick,'/* prefix enabled */ true','false');
    IF NOT indexed_tail AND $15 IS NULL AND remaining<=1024 THEN
      -- A full pack from the first indexed range is final; a sparse range uses the exact merge.
      tail_pick:=split_part(pick,'  SELECT chosen.* FROM (',1)||$tail$
      , tail AS MATERIALIZED (
        SELECT s.id,s.task_id,coalesce(s.zone,factory_default_zone(s.producer)) z,coalesce(s.zone_position,s.task_id) pos
        FROM state_compute_scheduling s WHERE s.state='open'
          AND (coalesce(s.zone,factory_default_zone(s.producer)),coalesce(s.zone_position,s.task_id),s.id)
            >(SELECT keep_zone,keep_position,keep_id FROM cut)
        ORDER BY coalesce(s.zone,factory_default_zone(s.producer)),coalesce(s.zone_position,s.task_id),s.id
        LIMIT greatest(1024::bigint,8*$13)
      ), taken AS MATERIALIZED (
        SELECT ROW(q.*)::state_compute_work picked,t.z,t.pos,t.id
        FROM tail t CROSS JOIN LATERAL(SELECT s.* FROM state_compute_scheduling s WHERE (s.id,s.task_id)=(t.id,t.task_id) OFFSET 0) guard
        CROSS JOIN LATERAL(SELECT e.* FROM eligible e WHERE (e.id,e.task_id)=(guard.id,guard.task_id) OFFSET 0) q
        WHERE guard.state='open' AND factory_takeable(guard.lease_until,guard.leased_at,$1,$9)
          AND (guard.task_id>(SELECT task_cutoff FROM cut)
            OR guard.id IN(SELECT p.question FROM compute_order_cut_protections() p))
          AND ($12 IS NULL OR guard.waits=0)
        ORDER BY t.z,t.pos,t.id LIMIT $13 /* lock */
      )
      SELECT (t.picked).* FROM taken t WHERE (SELECT count(*) FROM taken)=$13 ORDER BY t.z,t.pos,t.id
$tail$;
      tail_pick:=replace(tail_pick,'/* lock */',CASE WHEN $17 THEN 'FOR UPDATE OF guard SKIP LOCKED' ELSE '' END);
      RETURN QUERY EXECUTE tail_pick USING $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,remaining,$14,$15,$16,cutoff,picked_ids;
      GET DIAGNOSTICS found_count=ROW_COUNT;
      IF found_count=remaining THEN RETURN;END IF;
    END IF;
  END IF;
  RETURN QUERY EXECUTE pick USING $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,remaining,$14,$15,$16,cutoff,picked_ids;
END $function$;

CREATE OR REPLACE FUNCTION factory_head(text, bigint, bigint, text, text, text, text, text, bigint, bigint, text, text)
RETURNS TABLE (id text, verb text, request text, state text, due_at text, waits bigint, producer text)
LANGUAGE sql STABLE AS $$
  SELECT q.id,q.verb,q.request,q.state,q.due_at,q.waits,q.producer
    FROM factory_candidates($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,
      CASE WHEN $2=0 THEN '["open"]' ELSE ('["open"]'::jsonb||coalesce($11::jsonb,'[]'::jsonb))::text END,$12,1,NULL,NULL,NULL,false) q
$$;
CREATE OR REPLACE FUNCTION factory_head(text, bigint, bigint, text, text, text, text, text, bigint, bigint, text)
RETURNS TABLE (id text, verb text, request text, state text, due_at text, waits bigint, producer text)
LANGUAGE sql STABLE AS $$
  SELECT * FROM factory_head($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NULL::text)
$$;

-- A PACK'S ROWS, locked: up to $14 open questions nobody waits on, of a packable
-- verb ($10, json), in the order. AN OLDER ENGINE STILL ACCEPTED is handed only
-- rows of a weapon outside $11 (json); ONE WHOSE CODE MOVED only a row a served
-- answer ($12) of another owner and network leads; $13 keeps to one producer.
-- The pick skips rows another pick holds (two asks at once deadlocked), and the
-- row itself is checked again once locked, as another may have taken it since.
-- $1 at, $2 lanes, $3 engine, $4 siblings, $5 owner, $6 net, $7 before, $8, $9 as above.
-- Grace picks start at the served engine's answer heads: walking the open
-- queue to find sparse served answers makes a release's grace picks unbounded.
-- The lateral fence keeps eligibility and witness checks local to each head;
-- both paths retain zone order and FIFO among their eligible candidates.
CREATE OR REPLACE FUNCTION factory_take(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint)
RETURNS SETOF text LANGUAGE sql AS $$
  SELECT q.id FROM factory_candidates($1,0,$2,$3,$4,$5,$6,$7,$8,$9,'["open"]',$10,$14,$11,$12,$13,true) q
$$;

-- A consumer transaction may apply only the fact and demand it read.
CREATE OR REPLACE FUNCTION factory_delivery_guard(text,text,text,text,text,text,text,bigint) RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  PERFORM 1 FROM state_compute_work WHERE id=$1 AND state IN ('fact','spot')
    AND canon IS NOT DISTINCT FROM $2 AND fact_engine IS NOT DISTINCT FROM $3
    AND ($8 IS NULL OR task_id=$8) AND (required_engine IS NULL OR required_engine=$3) FOR UPDATE;
  IF NOT FOUND THEN RAISE EXCEPTION 'stale task delivery' USING ERRCODE='WS002'; END IF;
  PERFORM 1 FROM relation_task_consumers WHERE producer=$4 AND ref=$5 AND question=$1 AND asked_at=$6 AND payload=$7 AND state='live' FOR UPDATE;
  IF NOT FOUND THEN RAISE EXCEPTION 'stale task delivery' USING ERRCODE='WS002'; END IF;
END $$;
CREATE OR REPLACE FUNCTION factory_delivery_guard(text,text,text,text,text,text,text) RETURNS void LANGUAGE sql AS $$
  SELECT factory_delivery_guard($1,$2,$3,$4,$5,$6,$7,NULL::bigint)
$$;

-- THE LED QUESTIONS KEPT (schema.sql `led_questions`): a volunteer's answer on an
-- open question adds its row, the question leaving `open` drops every row of it.
-- An answer voided later leaves its row: the pick reads no answers, which on
-- every pack scanned the engine's whole day of them, and a row it moves up
-- early costs only its place.
-- AS THE TABLES' OWNER (SECURITY DEFINER): a trigger runs as whoever wrote the
-- row, and the settler's role, denied the table, had every settlement refused.
CREATE OR REPLACE FUNCTION led_answered() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER AS $$
BEGIN
  INSERT INTO state_task_answer_heads (question, engine)
    SELECT NEW.question, NEW.engine WHERE EXISTS (SELECT 1 FROM state_compute_work q WHERE q.id = NEW.question AND q.state = 'open')
    ON CONFLICT DO NOTHING;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS answers_led ON record_candidate_answers;
CREATE TRIGGER answers_led AFTER INSERT ON record_candidate_answers
  FOR EACH ROW WHEN (NEW.void = 0 AND NEW.official = 0) EXECUTE FUNCTION led_answered();
CREATE OR REPLACE FUNCTION led_closed() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER AS $$
BEGIN
  DELETE FROM state_task_answer_heads WHERE question = NEW.id;
  RETURN NULL;
END $$;
DROP TRIGGER IF EXISTS questions_led ON state_compute_scheduling;
CREATE TRIGGER questions_led AFTER UPDATE OF state ON state_compute_scheduling
  FOR EACH ROW WHEN (OLD.state = 'open' AND NEW.state <> 'open') EXECUTE FUNCTION led_closed();

-- Protocol 8 claims use the same device lock as board_sync. The current
-- lease count limits overlapping retries to the client's remaining wire room.
CREATE OR REPLACE FUNCTION factory_pack_room(text,text,bigint,bigint) RETURNS bigint
LANGUAGE plpgsql AS $$
DECLARE n bigint;
BEGIN
  IF NOT pg_try_advisory_xact_lock(hashtextextended($1,0)) THEN RETURN 0; END IF;
  SELECT count(*) INTO n FROM state_compute_scheduling WHERE leased_to=$1 AND lease_until>$2;
  IF n+$3<=$4 THEN RETURN $3; END IF;
  SELECT count(*) INTO n FROM state_compute_work WHERE leased_to=$1 AND lease_until>$2;
  RETURN greatest(0,least($3,$4-n));
END $$;

-- Only speculative grants share this budget. The transaction releases its slot
-- together with its candidate row locks, including on rollback or disconnect.
CREATE OR REPLACE FUNCTION factory_admit_spare(integer) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE i integer;
BEGIN
  IF $1 NOT BETWEEN 1 AND 32 OR $1 IS NULL THEN RAISE EXCEPTION 'invalid spare pick limit'; END IF;
  FOR i IN 0..($1-1) LOOP
    IF pg_try_advisory_xact_lock(hashtext('wfsim-spare-pick'), (pg_backend_pid() % $1 + i) % $1) THEN RETURN; END IF;
  END LOOP;
  RAISE EXCEPTION 'spare picks at capacity' USING ERRCODE='WS003';
END $$;

-- …LEASED TOGETHER as $15 until $16 to device $17 — unless it holds $18 packs
-- already.
CREATE OR REPLACE FUNCTION factory_take_pack_zoned(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint,
  text, text, text, bigint)
RETURNS TABLE (id text, verb text, request text, due_at text, producer text, zone bigint, zone_position bigint) LANGUAGE sql AS $$
  UPDATE state_compute_work q SET (lease_prev, leased_to_prev, lease_prev_until) = (SELECT * FROM factory_supersede(q.lease_prev,
      q.leased_to_prev, q.lease_prev_until, q.lease, q.leased_to, q.lease_until, $1)),
    lease = $15, lease_until = $16, leased_to = $17, leased_at = $1
  WHERE q.id IN (SELECT factory_take($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14))
    AND factory_takeable(q.lease_until,q.leased_at,$1,$9)
    AND (SELECT count(DISTINCT h.lease) FROM state_compute_work h WHERE h.leased_to = $17 AND h.lease_until > $1 AND h.lease <> $15) < $18
  RETURNING q.id, q.verb, q.request, q.due_at, q.producer, q.zone, q.zone_position
$$;

-- Use the same locked candidate ordering and lease guard as row-count dispatch.
CREATE OR REPLACE FUNCTION factory_take_pack_rcs(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint,
  text, text, text, bigint, text)
RETURNS TABLE (id text, verb text, request text, due_at text, producer text, zone bigint, zone_position bigint) LANGUAGE sql AS $$
  WITH policy AS MATERIALIZED (SELECT $19::jsonb AS body),
  queue AS MATERIALIZED (
    SELECT q.id,q.ordinality
    FROM factory_candidates($1,0,$2,$3,$4,$5,$6,$7,$8,$9,'["open"]',$10,$14,$11,$12,$13,true) WITH ORDINALITY q
  ), candidates AS MATERIALIZED (
    SELECT q.id, price.rcs_ms,
      row_number() OVER queue_order AS position,
      sum(coalesce(price.rcs_ms,0)) OVER queue_order - coalesce(price.rcs_ms,0) AS previous_ms,
      count(*) FILTER (WHERE price.rcs_ms IS NULL OR price.rcs_ms > (policy.body->>'target_rcs_ms')::bigint)
        OVER queue_order AS barriers,
      first_value(price.rcs_ms) OVER queue_order AS first_price,
      (policy.body->>'target_rcs_ms')::bigint AS target_ms,
      (policy.body->>'max_rcs_ms')::bigint AS max_ms,
      (policy.body->>'remaining_rcs_ms')::bigint AS remaining_ms,
      (policy.body->>'fallback_rows')::bigint AS fallback_rows
    FROM queue q CROSS JOIN policy
    LEFT JOIN factory_rcs_costs($3,policy.body->>'model',ARRAY(SELECT id FROM queue),$1) price ON price.computation=q.id
    WINDOW queue_order AS (ORDER BY q.ordinality ROWS UNBOUNDED PRECEDING)
  )
  UPDATE state_compute_work q SET (lease_prev, leased_to_prev, lease_prev_until) = (SELECT * FROM factory_supersede(q.lease_prev,
      q.leased_to_prev, q.lease_prev_until, q.lease, q.leased_to, q.lease_until, $1)),
    lease = $15, lease_until = $16, leased_to = $17, leased_at = $1
  WHERE q.id IN (SELECT c.id FROM candidates c WHERE
    (c.position <= c.fallback_rows AND c.first_price IS NULL)
    OR (c.position = 1 AND c.first_price IS NOT NULL AND (c.remaining_ms IS NULL OR c.first_price<=c.remaining_ms))
    OR (c.barriers = 0 AND c.previous_ms < c.target_ms AND c.previous_ms + c.rcs_ms <= c.max_ms))
    AND factory_takeable(q.lease_until,q.leased_at,$1,$9)
    AND (SELECT count(DISTINCT h.lease) FROM state_compute_work h WHERE h.leased_to = $17 AND h.lease_until > $1 AND h.lease <> $15) < $18
  RETURNING q.id, q.verb, q.request, q.due_at, q.producer, q.zone, q.zone_position
$$;

CREATE OR REPLACE FUNCTION factory_take_pack(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint,
  text, text, text, bigint)
RETURNS TABLE (id text, verb text, request text, due_at text, producer text) LANGUAGE sql AS $$
  SELECT t.id,t.verb,t.request,t.due_at,t.producer FROM factory_take_pack_zoned($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18) t
$$;

-- …EACH PRODUCER CHARGED ITS ROWS at its mean fight over its weight ($1: [{ p, n }]).
CREATE OR REPLACE FUNCTION factory_charge(text) RETURNS void LANGUAGE sql AS $$
  SELECT 1 FROM state_producer_compute_usage WHERE producer IN (SELECT p FROM jsonb_to_recordset($1::jsonb) AS x(p text)) ORDER BY producer FOR UPDATE;
  UPDATE state_producer_compute_usage u SET used = u.used + u.answer_ms * x.n / u.weight
  FROM jsonb_to_recordset($1::jsonb) AS x(p text, n bigint) WHERE u.producer = x.p
$$;

-- …BOTH IN ONE STATEMENT, the pick before the charge's lock.
CREATE OR REPLACE FUNCTION factory_lease_pack_zoned(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint,
  text, text, text, bigint)
RETURNS TABLE (id text, verb text, request text, due_at text, producer text, zone bigint, zone_position bigint) LANGUAGE sql AS $$
  WITH taken AS MATERIALIZED (SELECT * FROM factory_take_pack_zoned($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)),
  charged AS MATERIALIZED (SELECT factory_charge((SELECT jsonb_agg(jsonb_build_object('p', c.producer, 'n', c.n) ORDER BY c.producer)
    FROM (SELECT t.producer, count(*) AS n FROM taken t GROUP BY t.producer) c)::text))
  SELECT t.id, t.verb, t.request, t.due_at, t.producer, t.zone, t.zone_position FROM taken t CROSS JOIN charged
$$;

CREATE OR REPLACE FUNCTION factory_lease_pack_rcs(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint,
  text, text, text, bigint, text)
RETURNS TABLE (id text, verb text, request text, due_at text, producer text, zone bigint, zone_position bigint) LANGUAGE sql AS $$
  WITH taken AS MATERIALIZED (SELECT * FROM factory_take_pack_rcs($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)),
  charged AS MATERIALIZED (SELECT factory_charge((SELECT jsonb_agg(jsonb_build_object('p', c.producer, 'n', c.n) ORDER BY c.producer)
    FROM (SELECT t.producer, count(*) AS n FROM taken t GROUP BY t.producer) c)::text))
  SELECT t.id, t.verb, t.request, t.due_at, t.producer, t.zone, t.zone_position FROM taken t CROSS JOIN charged
$$;

CREATE OR REPLACE FUNCTION factory_lease_pack(text, bigint, text, text, text, text, text, bigint, bigint, text, text, text, text, bigint,
  text, text, text, bigint)
RETURNS TABLE (id text, verb text, request text, due_at text, producer text) LANGUAGE sql AS $$
  SELECT t.id,t.verb,t.request,t.due_at,t.producer FROM factory_lease_pack_zoned($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18) t
$$;

-- WHO IS ASKING: an id that asked since $1, OR one holding a live lease at $2 —
-- a protocol 8 client deep in a ten-minute pack asks only as it ends, and
-- counting it out would hand its share of the last rows to the fast.
CREATE OR REPLACE FUNCTION factory_asking(text, text) RETURNS SETOF text LANGUAGE sql STABLE AS $$
  SELECT id FROM entity_compute_devices WHERE asked_at > $1
  UNION SELECT leased_to FROM state_compute_work WHERE leased_to IS NOT NULL AND lease_until > $2
$$;

-- Prove a small queue against its same-snapshot balances. Large queues count
-- the exceptions to ready work from the same exact balance.
CREATE OR REPLACE FUNCTION factory_queue_signal(text) RETURNS TABLE (exact boolean, ready bigint, urgent bigint)
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path FROM CURRENT SET jit=off AS $$
BEGIN
  IF to_regclass('state_queue_zone_seed') IS NULL OR to_regclass('state_queue_zone_changes') IS NULL
    OR to_regclass('state_compute_order_stock_holds') IS NULL
    OR to_regprocedure('compute_order_stock_dispatchable(bigint,bigint)') IS NULL THEN RETURN; END IF;
  RETURN QUERY
  WITH active_cut AS MATERIALIZED(SELECT * FROM compute_order_cut()),
  epoch AS MATERIALIZED(SELECT coalesce(compute_order_cut_epoch(),'') AS at),
  seed AS MATERIALIZED(SELECT s.zones FROM state_queue_zone_seed s,epoch e WHERE s.epoch=e.at),
  pieces AS (
    SELECT (v->>0)::smallint AS zone,(v->>1)::bigint AS n FROM seed,jsonb_array_elements(seed.zones) AS v
    UNION ALL
    SELECT d.zone,d.n FROM state_queue_zone_changes d,epoch e WHERE d.epoch=e.at
  ), zones AS MATERIALIZED (
    SELECT p.zone,sum(p.n)::bigint AS n FROM pieces p GROUP BY p.zone HAVING sum(p.n)<>0
  ), size AS MATERIALIZED (
    SELECT coalesce(sum(z.n),0)::bigint AS n FROM seed s LEFT JOIN zones z ON true
    GROUP BY s.zones HAVING coalesce(min(z.n),1)>0
  ), small AS MATERIALIZED (
    SELECT n FROM size WHERE n<=2048
  ), large AS MATERIALIZED (
    SELECT n FROM size WHERE n>2048 AND (SELECT count(*) FROM active_cut)<=1
      AND EXISTS(SELECT 1 FROM pg_index i WHERE i.indexrelid=to_regclass('compute_scheduling_open_lease_end')
        AND i.indrelid=to_regclass('state_compute_scheduling') AND i.indisready AND i.indisvalid)
  ), candidates AS MATERIALIZED (
    SELECT candidate.* FROM small sz CROSS JOIN zones z CROSS JOIN LATERAL (
      SELECT s.id,s.task_id,s.waits,s.lease_until,coalesce(s.zone,factory_default_zone(s.producer)) AS zone,
        coalesce(s.zone_position,s.task_id) AS position
      FROM state_compute_scheduling s WHERE s.state='open' AND coalesce(s.zone,factory_default_zone(s.producer))=z.zone
      ORDER BY coalesce(s.zone,factory_default_zone(s.producer)) DESC,coalesce(s.zone_position,s.task_id) DESC,s.id DESC
      LIMIT z.n+16
    ) candidate
  ), effective AS (
    SELECT r.* FROM candidates r LEFT JOIN active_cut c ON true
    WHERE c.id IS NULL OR (
      (r.task_id>c.task_cutoff OR (r.zone,r.position,r.id)<=(c.keep_zone,c.keep_position,c.keep_id)
        OR EXISTS(SELECT 1 FROM relation_compute_order_cut_protection p WHERE p.cut_id=c.id AND p.question=r.id))
      AND NOT EXISTS(SELECT 1 FROM record_compute_order_cancellations a WHERE (a.question,a.task_id,a.cut_id)=(r.id,r.task_id,c.id)))
  ), exceptions AS MATERIALIZED (
    SELECT r.* FROM large CROSS JOIN LATERAL (
      SELECT s.id,s.task_id,s.waits,s.zone,s.zone_position,s.producer FROM state_compute_scheduling s WHERE s.state='open' AND s.waits>0
      UNION ALL
      SELECT s.id,s.task_id,s.waits,s.zone,s.zone_position,s.producer FROM state_compute_scheduling s WHERE s.state='open' AND s.waits<0
      UNION ALL
      SELECT s.id,s.task_id,s.waits,s.zone,s.zone_position,s.producer FROM state_compute_scheduling s
        WHERE s.state='open' AND s.waits=0 AND s.lease_until>=$1
      UNION ALL
      SELECT s.id,s.task_id,s.waits,s.zone,s.zone_position,s.producer FROM state_compute_order_stock_holds h
        CROSS JOIN LATERAL(SELECT q.* FROM state_compute_scheduling q WHERE q.task_id=h.task_id AND q.id=(
          SELECT t.computation FROM entity_compute_tasks t WHERE t.id=h.task_id OFFSET 0) OFFSET 0) s
        WHERE s.state='open' AND s.waits=0 AND (s.lease_until IS NULL OR s.lease_until<$1)
          AND coalesce(s.zone,factory_default_zone(s.producer))>=3
    ) r
  ), unavailable AS (
    SELECT count(*) AS n,count(*) FILTER(WHERE r.waits>0
      AND compute_order_stock_dispatchable(r.task_id,coalesce(r.zone,factory_default_zone(r.producer)))) AS urgent
    FROM exceptions r LEFT JOIN active_cut c ON true
    WHERE c.id IS NULL OR (
      (r.task_id>c.task_cutoff OR (coalesce(r.zone,factory_default_zone(r.producer)),coalesce(r.zone_position,r.task_id),r.id)
        <=(c.keep_zone,c.keep_position,c.keep_id)
        OR EXISTS(SELECT 1 FROM relation_compute_order_cut_protection p WHERE p.cut_id=c.id AND p.question=r.id))
      AND NOT EXISTS(SELECT 1 FROM record_compute_order_cancellations a WHERE (a.question,a.task_id,a.cut_id)=(r.id,r.task_id,c.id)))
  )
  SELECT EXISTS(SELECT 1 FROM small) AND NOT EXISTS(
      SELECT 1 FROM zones z LEFT JOIN (SELECT e.zone,count(*) AS n FROM effective e GROUP BY e.zone) q USING (zone)
      WHERE z.n IS DISTINCT FROM q.n),
    count(*) FILTER(WHERE r.waits=0 AND (r.lease_until IS NULL OR r.lease_until<$1)
      AND compute_order_stock_dispatchable(r.task_id,r.zone)),
    count(*) FILTER(WHERE r.waits>0 AND compute_order_stock_dispatchable(r.task_id,r.zone))
  FROM effective r HAVING NOT EXISTS(SELECT 1 FROM large)
  UNION ALL
  SELECT u.n<=l.n,greatest(0,l.n-u.n),u.urgent FROM large l CROSS JOIN unavailable u;
END
$$;

-- Cache freshness follows the database statement clock. A request can start
-- before a newer sample replaces the previous one. The canonical fallback still
-- counts leases against the request clock. A cut or a larger pack can invalidate
-- the cache. $2 is unused.
CREATE OR REPLACE FUNCTION factory_open(text, bigint, text, bigint) RETURNS TABLE (open bigint, asking bigint)
LANGUAGE plpgsql STABLE AS $$
BEGIN
  RETURN QUERY
  WITH epoch AS MATERIALIZED(SELECT compute_order_cut_epoch() AS at),
  raw AS MATERIALIZED(SELECT at,CASE WHEN pg_input_is_valid(body,'jsonb') AND body IS JSON OBJECT THEN body::jsonb END AS body
    FROM state_factory_findings WHERE kind='factory_availability'),
  parsed AS MATERIALIZED(SELECT at,
    body->>'v'='1' AND jsonb_typeof(body->'v')='number'
      AND jsonb_typeof(body->'epoch') IN('null','string') AS valid,
    body->>'epoch' AS epoch,
    CASE WHEN jsonb_typeof(body->'open')='number' AND body->>'open' ~ '^[0-9]{1,16}$' THEN(body->>'open')::bigint END AS open,
    CASE WHEN jsonb_typeof(body->'asking')='number' AND body->>'asking' ~ '^[0-9]{1,16}$' THEN(body->>'asking')::bigint END AS asking,
    CASE WHEN jsonb_typeof(body->'pack_max')='number' AND body->>'pack_max' ~ '^[0-9]{1,16}$' THEN(body->>'pack_max')::bigint END AS pack_max
    FROM raw),
  fast AS MATERIALIZED(SELECT f.open,f.asking FROM parsed f,epoch e WHERE f.valid
    AND f.epoch IS NOT DISTINCT FROM e.at AND f.open BETWEEN 0 AND 9007199254740991
    AND f.asking BETWEEN 0 AND 9007199254740991 AND f.pack_max BETWEEN 1 AND 9007199254740991 AND (f.pack_max >= $4 OR f.open::numeric < greatest(1,f.asking)::numeric * f.pack_max)
    AND f.at ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{3}Z$'
    AND pg_input_is_valid(f.at,'timestamp with time zone')
    AND f.at <= to_char(statement_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
    AND f.at >= to_char((statement_timestamp() AT TIME ZONE 'UTC') - interval '60 seconds','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))
  SELECT f.open,f.asking FROM fast f;
  IF FOUND THEN RETURN; END IF;

  RETURN QUERY
  SELECT f.open,f.asking FROM state_factory_snapshot f WHERE f.id=1
    AND f.at>=coalesce(compute_order_cut_epoch(),'')
    AND f.at <= to_char(statement_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
    AND f.at >= to_char((statement_timestamp() AT TIME ZONE 'UTC') - interval '60 seconds','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"');
  IF FOUND THEN RETURN; END IF;

  IF to_regprocedure('factory_queue_signal(text)') IS NOT NULL THEN
    RETURN QUERY
    WITH q AS MATERIALIZED (SELECT s.ready FROM factory_queue_signal($1) s WHERE s.exact),
      a AS (SELECT count(*) AS n FROM factory_asking($3,$1))
    SELECT least(q.ready,GREATEST(1,a.n)*$4),a.n FROM q CROSS JOIN a;
    IF FOUND THEN RETURN; END IF;
  END IF;

  RETURN QUERY
  WITH a AS (SELECT count(*) AS n FROM factory_asking($3, $1))
  SELECT (SELECT count(*) FROM (SELECT 1 FROM state_compute_effective_open WHERE waits = 0
      AND (lease_until IS NULL OR lease_until < $1)
      LIMIT GREATEST(1, (SELECT n FROM a)) * $4) o), (SELECT n FROM a);
END;
$$;

-- A device's delivered work per wall millisecond. Both sync paths call this
-- after accepting answers and returning unnamed leases. No per-device timer.
CREATE OR REPLACE FUNCTION factory_refill(text, text, text, jsonb)
RETURNS TABLE(demand bigint, row_cap bigint, price jsonb, pick_cap bigint)
LANGUAGE plpgsql STABLE ROWS 1 AS $$
DECLARE
  dev ALIAS FOR $1;
  eng ALIAS FOR $2;
  stamp ALIAS FOR $3;
  cfg ALIAS FOR $4;
  horizon bigint := (cfg->>'horizon')::bigint;
  low_ms bigint := (cfg->>'low')::bigint;
  slots bigint := (cfg->>'slots')::bigint;
  want_ms bigint := (cfg->>'want')::bigint;
  hint bigint := (cfg->>'pace')::bigint;
  boot bigint := (cfg->>'first')::bigint;
  sample record;
  held record;
  buffer_ms double precision;
  grant_ms double precision;
  row_ms double precision;
  rate double precision;
  remaining bigint;
  budget bigint;
BEGIN
  demand := (cfg->>'rows')::bigint;
  pick_cap := (cfg->>'max')::bigint;
  price := cfg->'rcs';
  row_cap := greatest(1,least(demand,pick_cap));
  IF horizon IS NULL THEN RETURN NEXT; RETURN; END IF;

  IF price->>'adaptive'='true' THEN
    SELECT price || jsonb_build_object('model',e.model) INTO price FROM state_compute_rcs_estimates e
      WHERE e.engine=eng AND e.rcs_ms IS NOT NULL AND e.refreshed_at<=stamp AND e.expires_at>stamp
      LIMIT 1;
  END IF;

  -- The device/time index bounds the read to one maximum upload plus a
  -- baseline. The oldest batch may be partial and only anchors the clock.
  WITH recent AS MATERIALIZED (
    SELECT a.at,a.question,a.engine,a.void,a.official,a.origin FROM record_candidate_answers a
    WHERE a.device=dev AND a.at<=stamp AND a.at>=(cfg->>'since')
    ORDER BY a.at DESC LIMIT coalesce((cfg->>'sample_limit')::integer,1)
  ), observed AS MATERIALIZED (
    SELECT a.at,p.rcs_ms AS cost FROM recent a
    LEFT JOIN factory_rcs_costs(eng,price->>'model',CASE WHEN price IS NOT NULL THEN ARRAY(SELECT question FROM recent) END,stamp) p
      ON p.computation=a.question
    WHERE a.engine=eng AND a.void=0 AND a.official=0 AND a.origin='native'
      AND pg_input_is_valid(a.at,'timestamptz')
  ), batches AS (
    SELECT at,count(*) AS n,CASE WHEN count(cost)=count(*) THEN sum(cost) END AS cost
    FROM observed GROUP BY at
  ), spans AS (
    SELECT n,cost,1000*extract(epoch FROM at::timestamptz-lag(at::timestamptz) OVER (ORDER BY at)) AS ms,
      exp(-1000.0*extract(epoch FROM stamp::timestamptz-at::timestamptz)::float8/low_ms) AS weight
    FROM batches
  )
  SELECT sum(ms*weight)/sum(n*weight) AS pace,
    sum(cost*weight)/(sum(ms*weight) FILTER (WHERE cost IS NOT NULL)) AS speed,
    avg(ms)+stddev_pop(ms) AS cadence
  INTO sample FROM spans WHERE ms>0;

  IF sample.pace IS NULL THEN
    pick_cap := least(pick_cap,boot);
    row_cap := least(pick_cap,greatest(1,demand));
    IF hint>0 THEN row_cap := least(row_cap,greatest(1,horizon/slots/hint)); END IF;
    RETURN NEXT; RETURN;
  END IF;

  -- A slower local measurement can shorten the buffer immediately. A fast
  -- claim alone cannot raise observed throughput.
  row_ms := greatest(sample.pace,hint);
  buffer_ms := least(horizon,greatest(low_ms,slots*sample.cadence));
  grant_ms := least(want_ms,buffer_ms/slots);
  demand := least((cfg->>'row_max')::bigint,greatest(1,floor(want_ms/row_ms)));
  WITH live AS MATERIALIZED (
    SELECT s.id FROM state_compute_scheduling s WHERE s.leased_to=dev AND s.lease_until>stamp
  )
  SELECT count(*) AS n,count(p.rcs_ms) AS priced,coalesce(sum(p.rcs_ms),0) AS cost INTO held FROM live
    LEFT JOIN factory_rcs_costs(eng,price->>'model',CASE WHEN sample.speed IS NOT NULL THEN ARRAY(SELECT id FROM live) END,stamp) p
      ON p.computation=live.id;
  row_cap := least(demand,greatest(1,floor(grant_ms/row_ms)),
    greatest(0,greatest(1,floor(buffer_ms/row_ms))-held.n));
  IF price IS NOT NULL AND sample.speed IS NOT NULL AND held.n=held.priced THEN
    rate := sample.speed*sample.pace/row_ms;
    remaining := greatest(1,floor(buffer_ms*rate))-held.cost;
    budget := least((price->>'target_rcs_ms')::bigint,greatest(1,floor(grant_ms*rate)),remaining);
    IF budget<=0 THEN pick_cap := 0;
    ELSE
      price := price || jsonb_build_object('target_rcs_ms',budget,
        'max_rcs_ms',least((price->>'max_rcs_ms')::bigint,remaining),
        'remaining_rcs_ms',CASE WHEN held.n>0 THEN remaining END);
    END IF;
  ELSE
    price := NULL;
  END IF;
  RETURN NEXT;
END $$;

-- Current source intent owns zone; explicit positions retain order, while unpositioned zone promotions join the destination tail.
CREATE OR REPLACE FUNCTION factory_restate(text) RETURNS void LANGUAGE sql AS $$
  UPDATE state_compute_scheduling q SET due_at=l.due,waits=l.waits,producer=l.producer,initiator=l.initiator,
    zone=l.zone,zone_position=CASE WHEN l.pos IS NOT NULL THEN l.pos
      WHEN coalesce(q.zone,factory_default_zone(q.producer))<>l.zone THEN nextval('compute_queue_position')
      ELSE coalesce(q.zone_position,q.task_id) END
    FROM (SELECT min(d.due_at) due,max(d.waits) waits,count(*) n,
      min(coalesce(d.zone,factory_default_zone(d.producer))) zone,
      (array_agg(CASE WHEN d.zone_position IS NOT NULL THEN d.zone_position
        WHEN coalesce(d.zone,factory_default_zone(d.producer))=cur.q_zone THEN cur.q_pos END
        ORDER BY coalesce(d.zone,factory_default_zone(d.producer)),
          CASE WHEN d.zone_position IS NOT NULL THEN d.zone_position
            WHEN coalesce(d.zone,factory_default_zone(d.producer))=cur.q_zone THEN cur.q_pos END NULLS LAST,
          d.asked_at,d.producer))[1] pos,
      (array_agg(d.producer ORDER BY coalesce(d.zone,factory_default_zone(d.producer)),
        CASE WHEN d.zone_position IS NOT NULL THEN d.zone_position
          WHEN coalesce(d.zone,factory_default_zone(d.producer))=cur.q_zone THEN cur.q_pos END NULLS LAST,
        d.asked_at,d.producer))[1] producer,
      (array_agg(d.initiator ORDER BY coalesce(d.zone,factory_default_zone(d.producer)),
        CASE WHEN d.zone_position IS NOT NULL THEN d.zone_position
          WHEN coalesce(d.zone,factory_default_zone(d.producer))=cur.q_zone THEN cur.q_pos END NULLS LAST,
        d.asked_at,d.producer))[1] initiator
      FROM relation_task_consumers d,
        (SELECT coalesce(zone,factory_default_zone(producer)) q_zone,coalesce(zone_position,task_id) q_pos
          FROM state_compute_scheduling WHERE id=$1) cur
      WHERE d.question=$1 AND d.state='live') l WHERE q.id=$1 AND l.n>0;
  UPDATE state_compute_scheduling SET state='withdrawn',lease=NULL,lease_until=NULL,leased_to=NULL
    WHERE id=$1 AND state='open' AND NOT EXISTS(SELECT 1 FROM relation_task_consumers WHERE question=$1 AND state='live');
$$;

-- COVERED (`record_candidate_answers.credited = 2`): on the questions $1 (json), an agreeing answer
-- still unpaid whose owner or network a paid witness of the same answer already
-- is — no witness rule can ever pay it. Marked where the witnesses are paid
-- (worker/tasks.js `credit`); returns how many.
CREATE OR REPLACE FUNCTION factory_cover(text) RETURNS bigint LANGUAGE sql AS $$
  WITH c AS (UPDATE record_candidate_answers a SET credited = 2
      WHERE a.question IN (SELECT jsonb_array_elements_text($1::jsonb)) AND a.credited = 0 AND a.void = 0 AND a.official = 0
        AND EXISTS (SELECT 1 FROM record_candidate_answers w WHERE w.question = a.question AND w.credited = 1 AND w.void = 0 AND w.official = 0
                    AND w.canon = a.canon AND (w.owner = a.owner OR (coalesce(a.net, '') <> '' AND w.net = a.net)))
      RETURNING 1)
  SELECT count(*) FROM c
$$;

-- AN ASK THAT IS OVER KEEPS NO CODE: a demand no longer live and a question no
-- longer open lose a user or bot initiator (the settler's pass, dial
-- `initiator_forget_ms`). The rows erased.
CREATE OR REPLACE FUNCTION factory_forget_codes() RETURNS bigint LANGUAGE sql AS $$
  -- Separate ranges skip the active state through the existing state indexes;
  -- a not-equal filter would walk active rows before reaching a bounded batch.
  WITH d_before AS MATERIALIZED (SELECT producer,ref FROM relation_task_consumers
       WHERE (initiator LIKE 'user:%' OR initiator LIKE 'bot:%') AND state < 'live' FOR UPDATE SKIP LOCKED),
  d_after AS MATERIALIZED (SELECT producer,ref FROM relation_task_consumers
       WHERE (initiator LIKE 'user:%' OR initiator LIKE 'bot:%') AND state > 'live' FOR UPDATE SKIP LOCKED),
  ds AS MATERIALIZED (SELECT * FROM d_before UNION ALL SELECT * FROM d_after LIMIT 1000),
  q_before AS MATERIALIZED (SELECT id FROM state_compute_work
       WHERE (initiator LIKE 'user:%' OR initiator LIKE 'bot:%') AND state < 'open' FOR UPDATE SKIP LOCKED),
  q_after AS MATERIALIZED (SELECT id FROM state_compute_work
       WHERE (initiator LIKE 'user:%' OR initiator LIKE 'bot:%') AND state > 'open' FOR UPDATE SKIP LOCKED),
  qs AS MATERIALIZED (SELECT * FROM q_before UNION ALL SELECT * FROM q_after LIMIT 1000),
  d AS (UPDATE relation_task_consumers x SET initiator = NULL FROM ds
          WHERE x.producer=ds.producer AND x.ref=ds.ref AND x.state <> 'live' RETURNING 1),
  q AS (UPDATE state_compute_work x SET initiator = NULL FROM qs
          WHERE x.id=qs.id AND x.state <> 'open' RETURNING 1)
  SELECT (SELECT count(*) FROM d) + (SELECT count(*) FROM q)
$$;

-- A release change cannot create work or replace an active computation.
CREATE OR REPLACE FUNCTION factory_moot_checks(text, bigint) RETURNS bigint
LANGUAGE sql SECURITY DEFINER AS $$ SELECT 0::bigint $$;

-- Delivery and credit must finish before task detail can expire. Recent asks
-- and answers restart its window; refusal markers still prevent unsafe re-asks.
-- Scope pending-credit checks by question before filtering: the global partial
-- credit index can look empty to the planner while retaining many old entries.
CREATE OR REPLACE FUNCTION factory_past_safe(text, text) RETURNS boolean LANGUAGE plpgsql STABLE AS $$
BEGIN
  RETURN NOT EXISTS (SELECT 1 FROM state_build_workflow_nodes n JOIN state_build_workflows f ON f.id=n.workflow
       WHERE n.computation=$1 AND f.state='active')
     AND (to_regclass('relation_board_order_items') IS NULL
       OR NOT EXISTS (SELECT 1 FROM relation_board_order_items i JOIN entity_board_orders o ON o.id=i.order_id
         WHERE i.computation=$1 AND i.state IN ('pending','queued') AND o.state IN ('admitting','active')))
     AND NOT EXISTS (SELECT 1 FROM relation_task_consumers d WHERE d.question = $1
                        AND (d.state = 'live' OR d.asked_at >= $2 OR d.served_at >= $2))
     AND NOT EXISTS (SELECT 1 FROM (SELECT at FROM record_candidate_answers WHERE question=$1 OFFSET 0) a WHERE a.at >= $2)
     AND NOT EXISTS (SELECT 1 FROM
          (SELECT credit_work,credited,void,official FROM record_candidate_answers WHERE question=$1 OFFSET 0) a
          WHERE a.credit_work IS NOT NULL AND a.credited = 0 AND a.void = 0 AND a.official = 0)
     AND NOT EXISTS (SELECT 1 FROM record_refusal_withdrawals r WHERE r.question = $1)
     AND NOT EXISTS (SELECT 1 FROM state_pending_verifications s WHERE s.question = $1)
     AND NOT EXISTS (SELECT 1 FROM entity_measurement_reviews r WHERE r.question = $1 AND EXISTS
          (SELECT 1 FROM state_board_measurement_selection s WHERE s.identity = r.identity AND s.ruler = r.ruler AND s.mode = r.mode AND s.review_id = r.id))
     AND NOT EXISTS (SELECT 1 FROM state_compute_work q WHERE q.id = $1 AND (q.lease_until >= $2 OR q.lease_prev_until >= $2))
     AND NOT EXISTS (SELECT 1 FROM (SELECT * FROM record_candidate_answers WHERE question=$1 OFFSET 0) a
          CROSS JOIN (SELECT state,canon,fact_at FROM state_compute_work WHERE id=$1 OFFSET 0) q
          WHERE q.state = 'fact' AND a.credited = 0 AND a.void = 0 AND a.official = 0
            AND a.canon = q.canon AND a.at <= q.fact_at
            AND NOT EXISTS (SELECT 1 FROM (SELECT * FROM record_candidate_answers WHERE question=a.question OFFSET 0) c
                              WHERE c.credited = 1 AND c.void = 0 AND c.official = 0
                              AND (c.owner = a.owner OR (coalesce(a.net, '') <> '' AND c.net = a.net))));
END $$;

-- Unarchived callers cannot remove history. The private archive service calls
-- factory_forget_archived only after the object and manifest pass readback.
CREATE OR REPLACE FUNCTION factory_forget_past(text, text, text, bigint) RETURNS bigint
LANGUAGE plpgsql SECURITY DEFINER AS $$
BEGIN
  RETURN 0;
END $$;

-- Each archive contains every column of the rows its cleanup can remove.
CREATE OR REPLACE FUNCTION factory_task_detail(text) RETURNS jsonb LANGUAGE plpgsql STABLE AS $$
BEGIN
  RETURN (SELECT jsonb_build_object('question',to_jsonb(q),
    'sources',coalesce((SELECT jsonb_agg(to_jsonb(p) ORDER BY p.task_id,p.producer,p.ref,p.trigger_id) FROM relation_compute_task_sources p JOIN entity_compute_tasks t ON t.id=p.task_id WHERE t.computation=q.id),'[]'::jsonb),
    'answers',coalesce((SELECT jsonb_agg(to_jsonb(a) ORDER BY a.id) FROM record_candidate_answers a WHERE a.question=q.id),'[]'::jsonb),
    'demands',coalesce((SELECT jsonb_agg(to_jsonb(d) ORDER BY d.producer,d.ref) FROM relation_task_consumers d WHERE d.question=q.id),'[]'::jsonb),
    'engine_refusals',coalesce((SELECT jsonb_agg(to_jsonb(e) ORDER BY e.device,e.engine) FROM record_engine_refusals e WHERE e.question=q.id),'[]'::jsonb),
    'led_questions',coalesce((SELECT jsonb_agg(to_jsonb(l) ORDER BY l.engine) FROM state_task_answer_heads l WHERE l.question=q.id),'[]'::jsonb))
  FROM state_compute_work q WHERE q.id=$1);
END $$;

CREATE OR REPLACE FUNCTION factory_archive_candidates(text,bigint) RETURNS jsonb LANGUAGE sql STABLE AS $$
  SELECT coalesce(jsonb_agg(factory_task_detail(t.id)),'[]'::jsonb) FROM (
    SELECT q.id FROM state_compute_work q
     WHERE ((q.state='fact' AND q.fact_at<$1) OR
       (q.state='withdrawn' AND q.opened_at<$1 AND coalesce(q.withdrawn_at,q.opened_at)<$1))
       AND factory_past_safe(q.id,$1)
     LIMIT LEAST(GREATEST($2,0),5000)) t
$$;

-- Lock and recheck the exact archived rows with a fresh statement snapshot.
-- A new ask, credit update or changed result leaves the current detail intact.
CREATE OR REPLACE FUNCTION factory_forget_archived(text,jsonb,text,text) RETURNS jsonb LANGUAGE plpgsql AS $$
DECLARE v text[];
BEGIN
  IF coalesce($3,'') !~ '^r2:wfsim-pg-backup/task-details-v1/[0-9]{8}/[a-f0-9]{32}/manifest[.]json$'
     OR coalesce($4,'') !~ '^[a-f0-9]{64}$' OR coalesce(jsonb_typeof($2),'')<>'array' OR jsonb_array_length($2)>100 THEN
    RAISE EXCEPTION 'invalid verified task archive';
  END IF;
  SELECT coalesce(array_agg(t.id), '{}') INTO v FROM (
    SELECT q.id FROM state_compute_work q JOIN jsonb_array_elements($2) a ON q.id=a#>>'{question,id}'
     WHERE ((q.state = 'fact' AND q.fact_at < $1) OR (q.state = 'withdrawn' AND q.opened_at < $1 AND coalesce(q.withdrawn_at, q.opened_at) < $1))
       AND factory_past_safe(q.id, $1)
     ORDER BY q.id FOR UPDATE OF q SKIP LOCKED) t;
  SELECT coalesce(array_agg(q.id), '{}') INTO v FROM state_compute_work q WHERE q.id = ANY (v)
     AND ((q.state = 'fact' AND q.fact_at < $1) OR (q.state = 'withdrawn' AND q.opened_at < $1 AND coalesce(q.withdrawn_at, q.opened_at) < $1))
     AND factory_past_safe(q.id, $1)
     AND EXISTS (SELECT 1 FROM jsonb_array_elements($2) a WHERE a#>>'{question,id}'=q.id AND a=factory_task_detail(q.id));
  IF cardinality(v) = 0 THEN RETURN '[]'::jsonb; END IF;
  DELETE FROM record_candidate_answers WHERE question = ANY (v);
  DELETE FROM relation_task_consumers WHERE question = ANY (v) AND state <> 'live';
  DELETE FROM record_engine_refusals WHERE question = ANY (v);
  DELETE FROM state_pending_verifications WHERE question = ANY (v);
  DELETE FROM state_task_answer_heads WHERE question = ANY (v);
  DELETE FROM state_compute_work WHERE id = ANY (v) AND state IN ('fact', 'withdrawn');
  RETURN to_jsonb(v);
END $$;
REVOKE ALL ON FUNCTION factory_task_detail(text),factory_archive_candidates(text,bigint),
  factory_forget_archived(text,jsonb,text,text) FROM PUBLIC;

-- The named calibration read shares one query between the API and official jobs.
-- Cursor pages avoid rescanning earlier groups; bodies are optional for sampling.
SELECT set_config('search_path',quote_ident(current_schema())||',pg_catalog,pg_temp',false);
CREATE OR REPLACE FUNCTION factory_calibration_page(text,text,text,bigint,bigint,boolean,boolean)
RETURNS jsonb LANGUAGE plpgsql STABLE SECURITY DEFINER
SET search_path FROM CURRENT SET plan_cache_mode = force_custom_plan AS $$
BEGIN
  -- Each cursor has different selectivity; its bounds must shape the page plan.
  RETURN (
  SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY t.id),'[]'::jsonb) FROM (
    SELECT q.id,CASE WHEN $6 THEN q.request ELSE NULL END AS request,
           max(a.work) AS work,max(a.counts) AS counts,
           '['||string_agg(to_json(a.device)::text,',' ORDER BY a.id)||']' AS devices
      FROM state_compute_work q JOIN record_candidate_answers a ON a.question=q.id
     WHERE q.verb='simulate' AND q.id >= $3 AND (q.id > $3 OR $7)
       AND a.question >= $3
       AND a.credited=1 AND a.official=0 AND a.void=0 AND a.at>$1 AND a.at<=$2
     GROUP BY q.id,q.request ORDER BY q.id
     LIMIT LEAST(GREATEST($5,1),2000) OFFSET GREATEST($4,0)
  ) t);
END;
$$;
REVOKE ALL ON FUNCTION factory_calibration_page(text,text,text,bigint,bigint,boolean,boolean) FROM PUBLIC;

-- A BOARD ROW STILL OWED (worker/board_tasks.js): `queue` holds it.
CREATE OR REPLACE FUNCTION board_owed(text, text, text) RETURNS boolean LANGUAGE sql STABLE AS $$
  WITH cut AS MATERIALIZED(SELECT * FROM compute_order_cut())
  SELECT EXISTS(SELECT 1 FROM state_board_pending_work b WHERE (b.build_id,b.ruler,b.mode)=($1,$2,$3)
    AND (NOT EXISTS(SELECT 1 FROM cut) OR EXISTS(
      SELECT 1 FROM LATERAL (
        SELECT d.question,d.ref,d.state FROM relation_task_consumers d
          WHERE d.producer IN('new_build','survey_build','refresh','sweep') AND d.ref=b.build_id||'|'||b.ruler||'|'||b.mode
        UNION ALL SELECT d.question,d.ref,d.state FROM relation_task_consumers d
          WHERE d.producer IN('new_build','survey_build','refresh','sweep')
            AND d.ref>=b.build_id||'|'||b.ruler||'|'||b.mode||'|' AND d.ref<b.build_id||'|'||b.ruler||'|'||b.mode||'}'
        UNION ALL SELECT d.question,d.ref,d.state FROM relation_task_consumers d
          WHERE d.producer IN('new_build','survey_build','refresh','sweep') AND b.mode='' AND d.ref=b.build_id||'|'||b.ruler
        UNION ALL SELECT d.question,d.ref,d.state FROM relation_task_consumers d
          WHERE d.producer IN('new_build','survey_build','refresh','sweep') AND b.ruler='' AND b.mode='' AND d.ref=b.build_id
        OFFSET 0
      ) d CROSS JOIN LATERAL(SELECT 1 FROM state_compute_effective_work w WHERE w.id=d.question OFFSET 0) current
      WHERE d.state='live' AND (split_part(d.ref,'|',1),split_part(d.ref,'|',2),split_part(d.ref,'|',3))=(b.build_id,b.ruler,b.mode)
    ) OR (EXISTS(SELECT 1 FROM cut c JOIN entity_compute_batches batch ON batch.id=b.batch AND batch.at>c.cut_at)
      AND NOT EXISTS(SELECT 1 FROM LATERAL (
        SELECT d.question,d.state FROM relation_task_consumers d
          WHERE d.producer IN('new_build','survey_build','refresh','sweep') AND d.ref=b.build_id||'|'||b.ruler||'|'||b.mode OFFSET 0
      ) d CROSS JOIN LATERAL(SELECT 1 FROM state_compute_work w WHERE w.id=d.question OFFSET 0) current
        WHERE d.state='live'))))
$$;

-- Inventory exposes task identity and lifecycle, never requests or witnesses.
SELECT set_config('search_path',quote_ident(current_schema())||',pg_catalog,pg_temp',false);
CREATE OR REPLACE FUNCTION factory_inventory_rows(text, text[])
RETURNS TABLE(id text, verb text, state text, fact_engine text, kind text, served_answered boolean)
LANGUAGE sql STABLE SECURITY DEFINER SET search_path FROM CURRENT AS $$
  WITH other_live AS MATERIALIZED (
    SELECT d.question,min(d.producer) kind FROM state_compute_effective_work current JOIN relation_task_consumers d ON d.question=current.id
    WHERE d.state='live' AND NOT (d.producer=ANY($2)) GROUP BY d.question)
  SELECT q.id,q.verb,q.state,q.fact_engine,l.kind,
    CASE WHEN q.state IN ('disputed','nondeterministic')
      THEN EXISTS(SELECT 1 FROM record_candidate_answers a WHERE a.question=q.id AND a.engine=$1) ELSE false END
  FROM state_compute_effective_work q LEFT JOIN other_live l ON l.question=q.id
  WHERE q.state<>'withdrawn' AND ((q.state IN ('fact','spot') AND q.fact_engine=$1)
    OR q.state IN ('disputed','nondeterministic') OR l.question IS NOT NULL)
  UNION ALL SELECT r.question,'','refused',r.engine,NULL,false FROM record_refusal_withdrawals r
    WHERE r.engine=$1 AND NOT EXISTS(SELECT 1 FROM state_compute_work q WHERE q.id=r.question AND q.state<>'withdrawn')
$$;
REVOKE ALL ON FUNCTION factory_inventory_rows(text,text[]) FROM PUBLIC;

CREATE OR REPLACE FUNCTION board_review_wanted(text, text) RETURNS boolean LANGUAGE sql STABLE AS $$
  SELECT EXISTS (SELECT 1 FROM entity_measurement_reviews r JOIN state_board_measurement_selection s ON s.identity = r.identity AND s.ruler = r.ruler AND s.mode = r.mode
    WHERE r.ref = $1 AND r.question = $2 AND r.state = 'waiting')
$$;

CREATE OR REPLACE FUNCTION board_order_wanted(text, text) RETURNS boolean LANGUAGE sql STABLE AS $$
  SELECT EXISTS (SELECT 1 FROM relation_board_order_items i JOIN entity_board_orders o ON o.id = i.order_id
    WHERE i.order_id = split_part($1, '|', 1) AND i.ordinal = NULLIF(split_part($1, '|', 2), '')::bigint
      AND i.computation = $2 AND i.state = 'queued' AND o.state IN ('admitting', 'active'))
$$;

-- A CLIENT THAT ASKS (worker/verify.js `/work`, worker/sync.js): remembered by
-- its id, its yes kept when given ($4, $5), a refusal lifted once over at $3,
-- its day ($2).
CREATE OR REPLACE FUNCTION verifier_seen(text, text, text, bigint, text) RETURNS void LANGUAGE sql AS $$
  INSERT INTO entity_compute_devices (id, seen) VALUES ($1, $2) ON CONFLICT DO NOTHING;
  UPDATE entity_compute_devices SET consent_v = $4, consent_at = $5
    WHERE id = $1 AND $4 IS NOT NULL AND (consent_v IS DISTINCT FROM $4 OR consent_at IS DISTINCT FROM $5);
  UPDATE entity_compute_devices SET banned = 0 WHERE id = $1 AND banned = 1 AND (refused_until IS NULL OR refused_until <= $3);
  UPDATE entity_compute_devices SET seen = $2 WHERE id = $1 AND seen IS DISTINCT FROM $2;
$$;

-- …ON, its engine and free cores ($3, $4) kept, written at $2 at most once
-- since $5 unless they changed (worker/verify.js `askedOf`).
CREATE OR REPLACE FUNCTION verifier_asked(text, text, text, bigint, text) RETURNS void LANGUAGE sql AS $$
  UPDATE entity_compute_devices SET asked_at = $2, asked_engine = $3, asked_lanes = coalesce($4, asked_lanes)
    WHERE id = $1 AND (asked_at IS NULL OR asked_at < $5 OR asked_engine IS DISTINCT FROM $3
      OR ($4 IS NOT NULL AND asked_lanes IS DISTINCT FROM $4))
$$;

-- …AND WHAT IT ASKED FOR, by the hour (worker/verify.js `asksOf`), added to.
CREATE OR REPLACE FUNCTION verifier_asks(text) RETURNS void LANGUAGE sql AS $$
  INSERT INTO record_hourly_work_requests AS h (verifier, hour, asks, idle, idle_lanes, failed, relayed, relay_failed, direct_failed)
  SELECT x.verifier, x.hour, x.asks, x.idle, x.idle_lanes, x.failed, x.relayed, x.relay_failed, x.direct_failed
  FROM jsonb_to_recordset($1::jsonb) AS x(verifier text, hour text, asks bigint, idle bigint, idle_lanes bigint, failed bigint,
    relayed bigint, relay_failed bigint, direct_failed bigint)
  ON CONFLICT (verifier, hour) DO UPDATE SET asks = h.asks + excluded.asks, idle = h.idle + excluded.idle,
    idle_lanes = h.idle_lanes + excluded.idle_lanes, failed = h.failed + excluded.failed,
    relayed = h.relayed + excluded.relayed, relay_failed = h.relay_failed + excluded.relay_failed,
    direct_failed = h.direct_failed + excluded.direct_failed
$$;

-- THE ROWS OF $3 (json) A PACK'S LEASE $1 STILL HOLDS for device $2 at $4 — or,
-- $5 = 1, held still though run out — or held before (worker/tasks.js `answerPack`).
CREATE OR REPLACE FUNCTION factory_held(text, text, text, text, bigint) RETURNS SETOF state_compute_work LANGUAGE sql STABLE AS $$
  SELECT * FROM state_compute_work WHERE id IN (SELECT value FROM jsonb_array_elements_text($3::jsonb))
    AND ((lease = $1 AND leased_to = $2 AND ($5 = 1 OR lease_until >= $4)) OR (lease_prev = $1 AND leased_to_prev = $2))
$$;

-- …AND THOSE DEVICE $1 ALREADY ANSWERED on engine $2: a send repeated is not a second witness.
CREATE OR REPLACE FUNCTION factory_given(text, text, text) RETURNS SETOF text LANGUAGE sql STABLE AS $$
  SELECT DISTINCT question FROM state_compute_candidate_answers WHERE device = $1 AND engine = $2 AND question IN (SELECT jsonb_array_elements_text($3::jsonb))
$$;

-- ONE ANSWER WRITTEN, unless its device gave one on this engine already, the
-- unique index `answers_once` the last word on a race. Columns in table order.
CREATE OR REPLACE FUNCTION factory_answer(text, text, text, text, text, bigint, text, text, bigint, bigint, text, bigint, text, bigint)
RETURNS void LANGUAGE plpgsql AS $$
DECLARE held bigint;
BEGIN
  SELECT task_id INTO held FROM state_compute_scheduling WHERE id=$1 FOR UPDATE;
  IF held IS NULL OR $14 IS NULL OR held IS DISTINCT FROM $14 THEN
    RAISE EXCEPTION 'compute task changed before candidate reception' USING ERRCODE='40001';
  END IF;
  INSERT INTO record_candidate_answers (question,engine,device,owner,net,official,canon,result,work,compute_ms,counts,lanes,at,task_id)
  SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14
  WHERE $6=1 OR NOT EXISTS(SELECT 1 FROM state_compute_candidate_answers x WHERE x.question=$1 AND x.device=$3 AND x.engine=$2)
  ON CONFLICT (task_id,device,engine) WHERE official=0 DO NOTHING;
END;
$$;

-- EVERY WRITER OF PRODUCER_USE LOCKS ITS ROWS IN PRODUCER ORDER first (this,
-- the pack's charge, board_sync): one statement taking them in its plan's order
-- deadlocked against another taking them in its own.
-- WHAT ANSWERS COST, folded into each producer's mean: `n` answers of `ms` in
-- all move it as `n` folds of share $2 would ($1: [{ p, ms, n }]).
CREATE OR REPLACE FUNCTION factory_learn(text, double precision) RETURNS void LANGUAGE sql AS $$
  SELECT 1 FROM state_producer_compute_usage WHERE producer IN (SELECT p FROM jsonb_to_recordset($1::jsonb) AS x(p text)) ORDER BY producer FOR UPDATE;
  UPDATE state_producer_compute_usage u SET answer_ms = CASE WHEN u.answer_ms = 0 THEN x.ms / x.n
      ELSE u.answer_ms * power(1 - $2, x.n) + x.ms / x.n * (1 - power(1 - $2, x.n)) END
  FROM jsonb_to_recordset($1::jsonb) AS x(p text, ms double precision, n double precision) WHERE u.producer = x.p
$$;

-- QUESTIONS $1 (json) QUEUED FOR THE SETTLER on engine $2 beside peer $3; an
-- answer on a row a settler pass holds clears its claim.
CREATE OR REPLACE FUNCTION factory_queue(text, text, text, bigint, text) RETURNS void LANGUAGE sql AS $$
  INSERT INTO state_pending_verifications (question, engine, peer, joined, queued_at)
  SELECT value, $2, $3, $4, $5 FROM jsonb_array_elements_text($1::jsonb)
  ORDER BY value COLLATE "C"
  ON CONFLICT (question, engine, peer) DO UPDATE SET claim = NULL, claimed_at = NULL
$$;

-- A result batch holds its locks within one call, in the settler's question order.
-- Candidate reception, settlement queue and cost learning commit together.
CREATE OR REPLACE FUNCTION factory_record_answers(text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE p jsonb := $1::jsonb; a jsonb;
BEGIN
  IF jsonb_typeof(p) IS DISTINCT FROM 'object' OR jsonb_typeof(p -> 'rows') IS DISTINCT FROM 'array'
      OR nullif(p ->> 'device','') IS NULL THEN
    RAISE EXCEPTION 'invalid answer batch envelope' USING ERRCODE='22023';
  END IF;
  PERFORM pg_advisory_xact_lock(hashtextextended(p ->> 'device', 0));
  FOR a IN SELECT x.a FROM jsonb_array_elements(p -> 'rows') WITH ORDINALITY x(a,k)
      ORDER BY x.a ->> 'question' COLLATE "C", x.k LOOP
    PERFORM factory_answer(a ->> 'question', a ->> 'engine', p ->> 'device', p ->> 'owner', p ->> 'net',
      (p ->> 'official')::bigint, a ->> 'canon', a ->> 'result', (a ->> 'work')::bigint,
      (a ->> 'compute_ms')::bigint, a ->> 'counts', (a ->> 'lanes')::bigint, p ->> 'at', (a ->> 'task_id')::bigint);
  END LOOP;
  IF jsonb_typeof(p -> 'queue') = 'object' THEN
    PERFORM factory_queue((SELECT jsonb_agg(x.row ->> 'question') FROM jsonb_array_elements(p -> 'rows') x(row))::text,
      p #>> '{queue,engine}', p #>> '{queue,peer}', (p #>> '{queue,joined}')::bigint, p ->> 'at');
  END IF;
  IF jsonb_array_length(p -> 'learn') > 0 THEN
    PERFORM factory_learn((p -> 'learn')::text, (p ->> 'share')::double precision);
  END IF;
END $$;

-- WHEN A VOLUNTEER LAST ANSWERED and what it spent ($2 ms on $3 tasks), in its hour.
CREATE OR REPLACE FUNCTION verifier_worked(text, bigint, bigint, text) RETURNS void LANGUAGE sql AS $$
  UPDATE entity_compute_devices SET compute_ms = compute_ms + $2, last_at = $4 WHERE id = $1;
  INSERT INTO record_hourly_compute_totals AS h (verifier, hour, tasks, ms) VALUES ($1, substr($4, 1, 13), $3, $2)
    ON CONFLICT (verifier, hour) DO UPDATE SET tasks = h.tasks + excluded.tasks, ms = h.ms + excluded.ms;
$$;

-- PROTOCOL 8'S RENEWAL: every row $1 ([{ lease, question }]) device $2 names
-- held until $3 at least, as its holder or as the holder before. The ids held.
-- Its rows are locked in id order first (worker/tasks.js `inIdOrder`): inside
-- `board_sync` it holds them while it takes others.
CREATE OR REPLACE FUNCTION factory_renew(text, text, text) RETURNS SETOF text LANGUAGE plpgsql AS $$
DECLARE x text;
BEGIN
  PERFORM 1 FROM state_compute_work q, jsonb_to_recordset($1::jsonb) AS r(lease text, question text)
    WHERE q.id = r.question AND ((q.lease = r.lease AND q.leased_to = $2) OR (q.lease_prev = r.lease AND q.leased_to_prev = $2))
    ORDER BY q.id FOR UPDATE OF q;
  FOR x IN UPDATE state_compute_work q SET lease_until = GREATEST(q.lease_until, $3) FROM jsonb_to_recordset($1::jsonb) AS r(lease text, question text)
      WHERE q.id = r.question AND q.lease = r.lease AND q.leased_to = $2 RETURNING q.id LOOP
    RETURN NEXT x;
  END LOOP;
  FOR x IN UPDATE state_compute_work q SET lease_prev_until = GREATEST(q.lease_prev_until, $3) FROM jsonb_to_recordset($1::jsonb) AS r(lease text, question text)
      WHERE q.id = r.question AND q.lease_prev = r.lease AND q.leased_to_prev = $2 RETURNING q.id LOOP
    RETURN NEXT x;
  END LOOP;
END $$;

-- …AND EVERY LIVE LEASE OF DEVICE $1 AT $2 ON A ROW IT NAMES NOWHERE ($3) goes back.
CREATE OR REPLACE FUNCTION factory_release_unnamed(text, text, text) RETURNS void LANGUAGE sql AS $$
  UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL
  WHERE id IN (SELECT id FROM state_compute_work WHERE leased_to = $1 AND lease_until > $2
    AND id NOT IN (SELECT value FROM jsonb_array_elements_text($3::jsonb)) ORDER BY id FOR UPDATE)
$$;

-- ROWS A CLIENT'S ENGINE REFUSED ($1: [{ question, step }]) by device $2 of
-- owner $3 on engine $4: kept and given back; on the served engine $5, one
-- refused by $6 owners is withdrawn and written down at $7. The ids withdrawn.
CREATE OR REPLACE FUNCTION factory_refuse(text, text, text, text, text, bigint, text) RETURNS SETOF text LANGUAGE plpgsql AS $$
DECLARE x record;
  o_id text;
BEGIN
  INSERT INTO record_engine_refusals (question, device, owner, engine, step, at)
    SELECT r.question, $2, $3, $4, r.step, $7 FROM jsonb_to_recordset($1::jsonb) AS r(question text, step text) ON CONFLICT DO NOTHING;
  UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL
    WHERE id IN (SELECT id FROM state_compute_work WHERE id IN (SELECT r.question FROM jsonb_to_recordset($1::jsonb) AS r(question text))
      AND leased_to = $2 ORDER BY id FOR UPDATE);
  IF $4 IS DISTINCT FROM $5 THEN RETURN; END IF;
  FOR x IN SELECT e.question, count(DISTINCT e.owner) AS owners FROM record_engine_refusals e
      WHERE e.question IN (SELECT r.question FROM jsonb_to_recordset($1::jsonb) AS r(question text)) AND e.engine = $5
      GROUP BY e.question HAVING count(DISTINCT e.owner) >= $6 ORDER BY e.question LOOP
    UPDATE relation_task_consumers SET state = 'withdrawn' WHERE question = x.question AND state = 'live';
    INSERT INTO record_refusal_withdrawals (question, engine, owners, at) VALUES (x.question, $5, x.owners, $7) ON CONFLICT (question) DO NOTHING;
    PERFORM factory_restate(x.question);
    FOR o_id IN
      WITH cancelled AS (
        UPDATE relation_board_order_items SET state = 'cancelled'
        WHERE computation = x.question AND state IN ('pending', 'queued')
        RETURNING order_id
      )
      SELECT DISTINCT order_id FROM cancelled ORDER BY order_id
    LOOP
      UPDATE entity_board_orders o SET state = 'completed', updated_at = $7
      WHERE o.id = o_id AND o.state = 'active' AND o.admitted_items >= o.total_items
        AND (SELECT i.ordinal FROM relation_board_order_items i
             WHERE i.order_id = o.id AND i.state IN ('pending', 'queued')
             ORDER BY i.state, i.ordinal LIMIT 1) IS NULL;
    END LOOP;
    RETURN NEXT x.question;
  END LOOP;
END $$;

-- WHERE EACH OF $2 (json) STANDS for device $1: its answers counted and credited.
CREATE OR REPLACE FUNCTION factory_states(text, text)
RETURNS TABLE (id text, state text, fact_at text, credited bigint, mine bigint) LANGUAGE sql STABLE AS $$
  SELECT q.id, q.state, q.fact_at,
    (SELECT max(a.credited) FROM record_candidate_answers a WHERE a.question = q.id AND a.device = $1 AND a.void = 0),
    (SELECT count(*) FROM record_candidate_answers a WHERE a.question = q.id AND a.device = $1 AND a.void = 0)
  FROM state_compute_work q WHERE q.id IN (SELECT value FROM jsonb_array_elements_text($2::jsonb)) ORDER BY q.id
$$;

-- WHAT DEVICE $1 EARNED THAT NO ACCOUNT HOLDS, as worker/contribution.js
-- `devicePointsOf` reads it: from hour $2 ('' all of it; NULL while an account
-- holds it), since days $3 and $4, and since hour $5 when given; work, not points.
CREATE OR REPLACE FUNCTION device_points(text, text, text, text, text) RETURNS jsonb LANGUAGE sql STABLE AS $$
  SELECT jsonb_build_object('held', $2 IS NULL,
    'work', CASE WHEN $2 IS NULL OR v.id IS NULL THEN 0 WHEN $2 = '' THEN v.work
      ELSE COALESCE((SELECT sum(h.work) FROM record_hourly_compute_totals h WHERE h.verifier = $1 AND h.hour >= $2), 0) END,
    'recent', CASE WHEN $2 IS NULL OR v.id IS NULL THEN 0
      ELSE COALESCE((SELECT sum(h.work) FROM record_hourly_compute_totals h WHERE h.verifier = $1 AND h.hour >= $2 AND h.hour >= $3), 0) END,
    'week', CASE WHEN $2 IS NULL OR v.id IS NULL THEN 0
      ELSE COALESCE((SELECT sum(h.work) FROM record_hourly_compute_totals h WHERE h.verifier = $1 AND h.hour >= $2 AND h.hour >= $4), 0) END,
    'today', CASE WHEN $5 IS NULL THEN NULL ELSE (SELECT jsonb_build_object('tasks', COALESCE(sum(h.tasks), 0),
      'ms', COALESCE(sum(h.ms), 0), 'work', COALESCE(sum(h.work), 0)) FROM record_hourly_compute_totals h WHERE h.verifier = $1 AND h.hour >= $5) END)
  FROM (SELECT 1) one LEFT JOIN entity_compute_devices v ON v.id = $1
$$;

-- PROTOCOL 8'S SYNC, ONE CALL AND ONE TRANSACTION (worker/sync.js, which builds
-- `p` and reads `r`; docs/BOARD.md §"The sync in the database"). The order and
-- every gate are worker/sync.js's JS path, step for step, so the two answer
-- alike (scripts/check_sync_proc.mjs). Whatever needs JS raises WS001 and
-- nothing is written: an answer the settler may not take, or a pack demand of
-- a producer whose wanting is not `board_owed`. `outcome` says which reply:
-- idle, busy, banned, early, full, alone (a waited-on head: worker/sync.js
-- leases it), or pack. `use` is what it owes producer_use (`board_sync`).
CREATE OR REPLACE PROCEDURE board_sync_steps(p jsonb, INOUT r jsonb) LANGUAGE plpgsql AS $$
DECLARE
  v_dev text := p ->> 'id';
  v_at text := p ->> 'at';
  v_engine text := p ->> 'engine';
  v_stale boolean := (p ->> 'stale')::boolean;
  v_owner text := p ->> 'owner';
  v_siblings text := p ->> 'siblings';
  v_net text := p ->> 'net';
  v_lanes bigint := (p ->> 'lanes')::bigint;
  v_ceiling bigint := (p ->> 'ceiling_s')::bigint;
  v_grace_s bigint := (p ->> 'grace_s')::bigint;
  v_grace boolean := jsonb_typeof(p -> 'grace') = 'object';
  v_lease text := p #>> '{pack,lease}';
  v_taken jsonb := COALESCE(p -> 'taken', '[]'::jsonb);
  v_dropped jsonb := COALESCE(p -> 'dropped', '[]'::jsonb);
  v_withdrawn jsonb := '[]'::jsonb;
  v_held jsonb := '[]'::jsonb;
  v_states jsonb := '[]'::jsonb;
  v_points jsonb;
  v_queued boolean := false;
  v_group jsonb;
  v_ids jsonb;
  v_ok jsonb;
  v_rows jsonb;
  v_kept jsonb := '[]'::jsonb;
  v_me record;
  v_holds record;
  v_head record;
  v_fair record;
  v_budget record;
  v_short boolean;
  v_rcs text;
  v_size bigint;
  v_next text;
  v_got jsonb;
  v_ds jsonb;
  v_unwanted jsonb := '[]'::jsonb;
  v_wanted jsonb;
  v_gone jsonb;
  v_x record;
  v_learn jsonb := '[]'::jsonb;
  v_have jsonb := '[]'::jsonb;
  v_charges jsonb := '[]'::jsonb;
  v_round bigint;
BEGIN
  -- ONE DEVICE'S SENDS ARE TAKEN ONE AT A TIME (worker/tasks.js `recordMany`).
  PERFORM pg_advisory_xact_lock(hashtextextended(v_dev, 0));
  PERFORM 1 FROM state_compute_scheduling q WHERE q.id IN (
    SELECT a ->> 'question' FROM jsonb_array_elements(COALESCE(p -> 'groups','[]'::jsonb)) g,
      LATERAL jsonb_array_elements(g -> 'rows') a
    UNION SELECT h ->> 'question' FROM jsonb_array_elements(COALESCE(p -> 'held','[]'::jsonb)) h
    UNION SELECT f ->> 'question' FROM jsonb_array_elements(COALESCE(p -> 'refused','[]'::jsonb)) f
    UNION SELECT s.id FROM state_compute_scheduling s WHERE s.leased_to=v_dev AND s.lease_until>v_at
  ) AND (q.leased_to=v_dev OR q.leased_to_prev=v_dev) ORDER BY q.id FOR UPDATE;
  IF (p ->> 'seen')::boolean THEN
    PERFORM verifier_seen(v_dev, p ->> 'day', v_at, (p ->> 'consent_v')::bigint, p ->> 'consent_at');
    PERFORM verifier_asked(v_dev, v_at, p #>> '{asked,engine}', (p #>> '{asked,lanes}')::bigint, p #>> '{asked,before}');
    IF jsonb_array_length(p -> 'asks') > 0 THEN PERFORM verifier_asks((p -> 'asks')::text); END IF;
  END IF;

  -- RESULTS, by the lease each was handed under (worker/tasks.js `answerPack`, `late`).
  FOR v_group IN SELECT value FROM jsonb_array_elements(COALESCE(p -> 'groups', '[]'::jsonb)) LOOP
    v_ids := (SELECT jsonb_agg(a ->> 'question') FROM jsonb_array_elements(v_group -> 'rows') a);
    v_ok := COALESCE((SELECT jsonb_agg(g) FROM factory_given(v_dev, v_engine, v_ids::text) g), '[]'::jsonb);
    v_rows := COALESCE((SELECT jsonb_agg(jsonb_build_object('a', x.a, 'id', q.id, 'verb', q.verb, 'producer', q.producer,'task_id',q.task_id) ORDER BY x.k)
        FROM jsonb_array_elements(v_group -> 'rows') WITH ORDINALITY x(a, k)
        JOIN factory_held(v_group ->> 'lease', v_dev, v_ids::text, v_at, 1) q ON q.id = x.a ->> 'question'
        WHERE NOT v_ok ? q.id), '[]'::jsonb);
    IF jsonb_array_length(v_rows) > 0 THEN
      IF EXISTS (SELECT 1 FROM jsonb_array_elements(v_rows) i
          WHERE NOT (p -> 'packable') ? (i ->> 'verb') OR NOT (p -> 'queueable') ? (i ->> 'producer')) THEN
        RAISE EXCEPTION 'board_sync: an answer the settler may not take' USING ERRCODE = 'WS001';
      END IF;
      FOR v_x IN SELECT value AS i FROM jsonb_array_elements(v_rows) ORDER BY value ->> 'id' COLLATE "C" LOOP
        PERFORM factory_answer(v_x.i ->> 'id', v_engine, v_dev, v_owner, v_net, 0, v_x.i #>> ARRAY['a', 'canons', v_x.i ->> 'verb'],
          v_x.i #>> '{a,result}', (v_x.i #>> '{a,work}')::bigint, (v_x.i #>> '{a,compute_ms}')::bigint, v_x.i #>> '{a,counts}',
          (v_x.i #>> '{a,lanes}')::bigint, v_at,(v_x.i ->> 'task_id')::bigint);
      END LOOP;
      v_learn := v_learn || COALESCE((SELECT jsonb_build_array(y.x)
        FROM (SELECT jsonb_agg(jsonb_build_object('p', l.producer, 'ms', l.ms, 'n', l.n) ORDER BY l.producer) AS x
          FROM (SELECT i ->> 'producer' AS producer, sum((i #>> '{a,compute_ms}')::bigint) AS ms, count(*) AS n
            FROM jsonb_array_elements(v_rows) i WHERE (i #>> '{a,compute_ms}')::bigint > 0 GROUP BY 1) l) y
        WHERE y.x IS NOT NULL), '[]'::jsonb);
      PERFORM factory_queue((SELECT jsonb_agg(i ->> 'id' ORDER BY k) FROM jsonb_array_elements(v_rows) WITH ORDINALITY x(i, k))::text,
        p #>> '{record,engine}', p #>> '{record,peer}', (p #>> '{record,joined}')::bigint, v_at);
      v_queued := true;
      PERFORM verifier_worked(v_dev, (SELECT COALESCE(sum((i #>> '{a,compute_ms}')::bigint), 0) FROM jsonb_array_elements(v_rows) i)::bigint,
        jsonb_array_length(v_rows)::bigint, v_at);
      v_ok := v_ok || (SELECT jsonb_agg(i ->> 'id') FROM jsonb_array_elements(v_rows) i);
    END IF;
    FOR v_x IN SELECT x.a ->> 'question' AS q FROM jsonb_array_elements(v_group -> 'rows') WITH ORDINALITY x(a, k) ORDER BY x.k LOOP
      IF v_ok ? v_x.q THEN v_taken := v_taken || to_jsonb(v_x.q);
      ELSE v_dropped := v_dropped || jsonb_build_object('question', v_x.q, 'why', 'not_held');
      END IF;
    END LOOP;
  END LOOP;

  -- ROWS ITS ENGINE REFUSED; RENEWED every row it names as held; ANY OTHER LIVE LEASE GOES BACK.
  IF NOT v_stale AND jsonb_array_length(p -> 'refused') > 0 THEN
    v_withdrawn := COALESCE((SELECT jsonb_agg(f.x ORDER BY f.k) FROM factory_refuse((p -> 'refused')::text, v_dev, v_owner, v_engine,
      p ->> 'served', (p ->> 'withdraw_at')::bigint, v_at) WITH ORDINALITY f(x, k)), '[]'::jsonb);
  END IF;
  v_rows := '[]'::jsonb;
  IF NOT v_stale THEN
    v_rows := COALESCE((SELECT jsonb_agg(x.h ORDER BY x.k) FROM jsonb_array_elements(p -> 'held') WITH ORDINALITY x(h, k)
      WHERE NOT v_taken ? (x.h ->> 'question')
        AND NOT EXISTS (SELECT 1 FROM jsonb_array_elements(p -> 'refused') f WHERE f ->> 'question' = x.h ->> 'question')), '[]'::jsonb);
  END IF;
  IF jsonb_array_length(v_rows) > 0 THEN
    v_kept := COALESCE((SELECT jsonb_agg(DISTINCT k) FROM factory_renew(v_rows::text, v_dev, p ->> 'renew_until') k), '[]'::jsonb);
  END IF;
  PERFORM factory_release_unnamed(v_dev, v_at, (v_kept || CASE WHEN NOT v_stale AND p ->> 'keep' IS NOT NULL
    THEN jsonb_build_array(p ->> 'keep') ELSE '[]'::jsonb END)::text);
  v_held := COALESCE((SELECT jsonb_agg(jsonb_build_object('question', x.h ->> 'question', 'held', v_kept ? (x.h ->> 'question')) ORDER BY x.k)
    FROM jsonb_array_elements(v_rows) WITH ORDINALITY x(h, k)), '[]'::jsonb);
  IF jsonb_array_length(p -> 'states') > 0 THEN
    v_states := COALESCE((SELECT jsonb_agg(to_jsonb(s)) FROM factory_states(v_dev, (p -> 'states')::text) s), '[]'::jsonb);
  END IF;
  IF jsonb_typeof(p -> 'points') = 'object' THEN
    v_points := device_points(v_dev, p #>> '{points,from}', p #>> '{points,recent_from}', p #>> '{points,week_from}', p #>> '{points,since_hour}');
  END IF;
  r := jsonb_build_object('taken', v_taken, 'dropped', v_dropped, 'withdrawn', v_withdrawn, 'held', v_held, 'states', v_states,
    'points', v_points, 'queued', v_queued, 'use', jsonb_build_object('learn', v_learn, 'charge', '[]'::jsonb));

  -- THE GATES, in worker/sync.js's order.
  SELECT banned, refused_until, last_at, next_at INTO v_me FROM entity_compute_devices WHERE id = v_dev;
  IF v_stale THEN
    UPDATE entity_compute_devices SET next_at = p ->> 'idle_at' WHERE id = v_dev;
    r := r || jsonb_build_object('outcome', 'stale');
    RETURN;
  END IF;
  IF v_me.banned <> 0 THEN
    r := r || jsonb_build_object('outcome', 'banned', 'until', v_me.refused_until);
    RETURN;
  END IF;
  IF NOT (p ->> 'consented')::boolean THEN
    UPDATE entity_compute_devices SET next_at = p ->> 'idle_at' WHERE id = v_dev;
    r := r || jsonb_build_object('outcome', 'idle');
    RETURN;
  END IF;
  IF v_me.next_at IS NOT NULL
      AND v_at < to_char((v_me.next_at::timestamptz - interval '2 seconds') AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') THEN
    r := r || jsonb_build_object('outcome', 'early', 'next_at', v_me.next_at);
    RETURN;
  END IF;
  IF (p ->> 'want')::bigint <= 0 THEN
    r := r || jsonb_build_object('outcome', 'full');
    RETURN;
  END IF;
  SELECT count(*) AS questions, count(DISTINCT lease) AS packs INTO v_holds FROM state_compute_work WHERE leased_to = v_dev AND lease_until > v_at;
  IF v_holds.packs >= (p ->> 'packs_held')::bigint THEN
    r := r || jsonb_build_object('outcome', 'full');
    RETURN;
  END IF;
  IF NOT v_grace AND v_holds.questions = 0 THEN
    SELECT * INTO v_head FROM factory_head(v_at, 0, v_lanes, v_engine, v_siblings, v_owner, v_net, NULL, v_ceiling, v_grace_s, p ->> 'official_states');
    IF NOT FOUND THEN
      UPDATE entity_compute_devices SET next_at = p ->> 'idle_at' WHERE id = v_dev;
      r := r || jsonb_build_object('outcome', CASE WHEN NOT v_grace AND factory_only_own_reviews(v_engine,v_owner,v_net) THEN 'independent' ELSE 'idle' END);
      RETURN;
    END IF;
    IF v_head.waits <> 0 OR NOT ((p -> 'packable') ? v_head.verb) THEN
      r := r || jsonb_build_object('outcome', 'alone');
      RETURN;
    END IF;
  END IF;
  SELECT * INTO v_budget FROM factory_refill(v_dev,v_engine,v_at,coalesce(p->'budget',
    jsonb_strip_nulls(jsonb_build_object('rows',p #> '{pack,by_pace}','max',p #> '{pack,max}','rcs',p #> '{pack,rcs}'))));
  v_rcs := v_budget.price::text;
  SELECT * INTO v_fair FROM factory_open(v_at, NULL, p #>> '{fair,asking_since}',
    greatest((p #>> '{fair,per}')::bigint,v_budget.demand));
  IF (p #>> '{fair,cap}')::bigint <> 0 AND v_fair.asking > (p #>> '{fair,cap}')::bigint
      AND NOT (v_me.last_at IS NOT NULL AND v_me.last_at > p #>> '{fair,cap_since}') THEN
    UPDATE entity_compute_devices SET next_at = p ->> 'idle_at' WHERE id = v_dev;
    IF NOT v_grace AND v_holds.questions > 0 THEN
      PERFORM 1 FROM factory_head(v_at, 0, v_lanes, v_engine, v_siblings, v_owner, v_net, NULL,
        v_ceiling, v_grace_s, p ->> 'official_states', (p -> 'packable')::text);
      IF NOT FOUND THEN
        r := r || jsonb_build_object('outcome', 'idle');
        RETURN;
      END IF;
    END IF;
    r := r || jsonb_build_object('outcome', 'busy');
    RETURN;
  END IF;
  -- WHILE WORK IS SHORT an account past its fair share (the dice are JS's) is handed nothing.
  v_short := v_fair.open / GREATEST(1, v_fair.asking) < greatest((p #>> '{fair,short_rows}')::bigint,v_budget.demand);
  IF (v_holds.packs>0 AND v_fair.open<v_fair.asking) OR (v_short AND ((p #>> '{fair,throttle}')::boolean OR ((p ->> 'two_spares')::boolean AND v_holds.packs >= 2))) THEN
    UPDATE entity_compute_devices SET next_at = p ->> 'idle_at' WHERE id = v_dev;
    r := r || jsonb_build_object('outcome', 'idle');
    RETURN;
  END IF;
  IF v_holds.packs > 0 AND (p ->> 'spare_slots')::integer > 0 THEN
    BEGIN
      PERFORM factory_admit_spare((p ->> 'spare_slots')::integer);
    EXCEPTION WHEN SQLSTATE 'WS003' THEN
      r := r || jsonb_build_object('outcome', 'defer_spare');
      RETURN;
    END;
  END IF;
  v_size := least(v_budget.row_cap,greatest(1,v_fair.open / greatest(1,v_fair.asking)));
  IF v_rcs IS NOT NULL AND NOT v_short AND NOT v_grace THEN
    v_rcs := (v_rcs::jsonb || jsonb_build_object('fallback_rows',v_size))::text;
    v_size := least(v_budget.pick_cap,v_fair.open / greatest(1,v_fair.asking));
  ELSE
    v_rcs := NULL;
  END IF;
  IF p ? 'held_row_limit' THEN v_size := least(v_size,greatest(0,(p->>'held_row_limit')::bigint-v_holds.questions)); END IF;
  IF v_size=0 THEN
    r := r || jsonb_build_object('outcome',CASE WHEN v_holds.questions>0 THEN 'defer_spare' ELSE 'full' END);
    RETURN;
  END IF;
  -- A PICK THAT WAS DEAD IS PICKED AGAIN, under the same lease, as
  -- worker/tasks.js `nextPack` does (`PICK_ROUNDS`): until the pack is full, a
  -- pick finds nothing dead, or PICK_ROUNDS picks. A row of the pick no longer owed
  -- is withdrawn where it is found and left out, its question restated once
  -- all are (`sift`). Each pick is charged as its own (`board_sync`).
  FOR v_round IN 1..8 LOOP
    EXIT WHEN jsonb_array_length(v_have) >= v_size;
    IF v_rcs IS NULL THEN
      v_got := COALESCE((SELECT jsonb_agg(to_jsonb(t)) FROM factory_take_pack_zoned(v_at, v_lanes, v_engine, v_siblings, v_owner, v_net, NULL, v_ceiling,
        v_grace_s, (p -> 'packable')::text, p #>> '{grace,exclude}', p #>> '{grace,join}', NULL::text,
        v_size - jsonb_array_length(v_have), v_lease, CASE WHEN v_short THEN p #>> '{pack,short_until}' ELSE p #>> '{pack,long_until}' END, v_dev,
        (p ->> 'packs_held')::bigint) t), '[]'::jsonb);
    ELSE
      v_got := COALESCE((SELECT jsonb_agg(to_jsonb(t)) FROM factory_take_pack_rcs(v_at, v_lanes, v_engine, v_siblings, v_owner, v_net, NULL, v_ceiling,
        v_grace_s, (p -> 'packable')::text, p #>> '{grace,exclude}', p #>> '{grace,join}', NULL::text,
        v_size - jsonb_array_length(v_have), v_lease, CASE WHEN v_short THEN p #>> '{pack,short_until}' ELSE p #>> '{pack,long_until}' END, v_dev,
        (p ->> 'packs_held')::bigint, v_rcs) t), '[]'::jsonb);
    END IF;
    EXIT WHEN jsonb_array_length(v_got) = 0;
    v_charges := v_charges || jsonb_build_array((SELECT jsonb_agg(jsonb_build_object('p', c.p, 'n', c.n) ORDER BY c.p)
      FROM (SELECT t ->> 'producer' AS p, count(*) AS n FROM jsonb_array_elements(v_got) t GROUP BY 1) c));
    v_ds := COALESCE((SELECT jsonb_agg(to_jsonb(d) ORDER BY d.k) FROM (
        SELECT d.question, d.producer, d.ref, d.payload, row_number() OVER (ORDER BY d.question, d.producer, d.ref) AS k
        FROM relation_task_consumers d JOIN state_compute_work q ON q.id = d.question WHERE q.lease = v_lease AND q.leased_to = v_dev AND d.state = 'live'
          AND q.id IN (SELECT t ->> 'id' FROM jsonb_array_elements(v_got) t)) d), '[]'::jsonb);
    IF EXISTS (SELECT 1 FROM jsonb_array_elements(v_ds) e WHERE NOT (p -> 'owed') ? (e ->> 'producer')) THEN
      RAISE EXCEPTION 'board_sync: a pack demand of a producer not owed in sql' USING ERRCODE = 'WS001';
    END IF;
    v_unwanted := COALESCE((SELECT jsonb_agg(jsonb_build_array(e ->> 'producer', e ->> 'ref', e ->> 'question')) FROM jsonb_array_elements(v_ds) e
      WHERE NOT CASE WHEN e ->> 'producer' = 'build_workflow' THEN build_workflow_wanted(e ->> 'ref',e ->> 'question')
        WHEN e ->> 'producer' = 'board_review' THEN board_review_wanted(e ->> 'ref', e ->> 'question')
        WHEN e ->> 'producer' = 'board_order' THEN board_order_wanted(e ->> 'ref', e ->> 'question')
        ELSE board_owed((e ->> 'payload')::jsonb ->> 'identity', (e ->> 'payload')::jsonb ->> 'ruler', (e ->> 'payload')::jsonb ->> 'mode') END),
      '[]'::jsonb);
    IF jsonb_array_length(v_unwanted) > 0 THEN
      UPDATE relation_task_consumers SET state = 'withdrawn' WHERE (producer, ref) IN (SELECT d.producer, d.ref FROM relation_task_consumers d
        JOIN jsonb_array_elements(v_unwanted) u ON d.producer = u ->> 0 AND d.ref = u ->> 1 ORDER BY d.producer, d.ref FOR UPDATE OF d);
      PERFORM factory_restate(g.id) FROM (SELECT DISTINCT u ->> 2 AS id FROM jsonb_array_elements(v_unwanted) u ORDER BY 1) g;
    END IF;
    v_wanted := COALESCE((SELECT jsonb_agg(e ORDER BY (e ->> 'k')::bigint) FROM jsonb_array_elements(v_ds) e
      WHERE NOT v_unwanted @> jsonb_build_array(jsonb_build_array(e ->> 'producer', e ->> 'ref', e ->> 'question'))), '[]'::jsonb);
    v_gone := COALESCE((SELECT jsonb_agg(t ->> 'id') FROM jsonb_array_elements(v_got) t
      WHERE NOT EXISTS (SELECT 1 FROM jsonb_array_elements(v_wanted) e WHERE e ->> 'question' = t ->> 'id')), '[]'::jsonb);
    IF jsonb_array_length(v_gone) > 0 THEN
      UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL
        WHERE id IN (SELECT id FROM state_compute_work WHERE id IN (SELECT jsonb_array_elements_text(v_gone)) AND lease = v_lease ORDER BY id FOR UPDATE);
      -- A ROW LEFT WITH NO LIVE DEMAND is withdrawn, not only given back: still
      -- open, it heads every pack's pick again and every sync is handed nothing.
      PERFORM factory_restate(g.id) FROM (SELECT DISTINCT jsonb_array_elements_text(v_gone) AS id ORDER BY 1) g;
    END IF;
    v_have := v_have || COALESCE((SELECT jsonb_agg(jsonb_build_object('question', t ->> 'id', 'verb', t ->> 'verb', 'request', t ->> 'request',
        'due_at', t ->> 'due_at', 'zone',(t->>'zone')::bigint,'zone_position',t->>'zone_position','review',(p #>> '{grace,join}') IS NOT NULL OR factory_current_review(t->>'id',v_engine),'demands', (SELECT COALESCE(jsonb_agg(jsonb_build_object('producer', e ->> 'producer', 'ref', e ->> 'ref',
          'payload', e ->> 'payload') ORDER BY (e ->> 'k')::bigint), '[]'::jsonb) FROM jsonb_array_elements(v_wanted) e WHERE e ->> 'question' = t ->> 'id')))
      FROM jsonb_array_elements(v_got) t WHERE NOT v_gone ? (t ->> 'id')), '[]'::jsonb);
    EXIT WHEN jsonb_array_length(v_gone) = 0 OR (v_rcs IS NOT NULL AND jsonb_array_length(v_have) > 0);
  END LOOP;
  r := jsonb_set(r, '{use,charge}', v_charges);
  v_got := COALESCE((SELECT jsonb_agg(t ORDER BY (t ->> 'zone')::bigint,(t ->> 'review')::boolean DESC,(t ->> 'zone_position')::bigint,t ->> 'question' COLLATE "C") FROM jsonb_array_elements(v_have) t), '[]'::jsonb);
  IF jsonb_array_length(v_got) = 0 THEN
    IF v_holds.questions>0 AND v_rcs::jsonb->>'remaining_rcs_ms' IS NOT NULL THEN
      r := r || jsonb_build_object('outcome','defer_spare');
      RETURN;
    END IF;
    UPDATE entity_compute_devices SET next_at = p ->> 'idle_at' WHERE id = v_dev;
    r := r || jsonb_build_object('outcome', CASE WHEN NOT v_grace AND factory_only_own_reviews(v_engine,v_owner,v_net) THEN 'independent' ELSE 'idle' END);
    RETURN;
  END IF;
  IF p #> '{pack,refill}' IS NULL THEN
    v_next := p ->> 'floor_at';
  ELSE
    v_next := to_char((v_at::timestamptz + make_interval(secs => round(
      LEAST((p #>> '{pack,refill,floor}')::numeric, GREATEST(0,
        jsonb_array_length(v_got) * (p #>> '{pack,refill,pace}')::numeric - (p #>> '{pack,refill,low}')::numeric))
        * (p #>> '{pack,refill,scale}')::numeric / 100) / 1000)) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"');
  END IF;
  UPDATE entity_compute_devices SET next_at = v_next WHERE id = v_dev;
  r := r || jsonb_build_object('outcome', 'pack', 'short', v_short, 'lease', v_lease, 'questions', v_got);
END $$;

-- …AND WHAT IT OWES PRODUCER_USE, WRITTEN LAST. Every sync writes those rows, so
-- a sync holding them from its answers through the pick of its pack made one
-- slow pick every other sync's lock timeout. They are locked whole, in producer
-- order, as two syncs taking them in opposite orders deadlocked.
CREATE OR REPLACE PROCEDURE board_sync(p jsonb, INOUT r jsonb) LANGUAGE plpgsql AS $$
DECLARE
  v_use jsonb;
  v_x record;
BEGIN
  CALL board_sync_steps(p, r);
  v_use := r -> 'use';
  r := r - 'use';
  IF jsonb_array_length(v_use -> 'learn') + jsonb_array_length(v_use -> 'charge') = 0 THEN RETURN; END IF;
  PERFORM 1 FROM state_producer_compute_usage ORDER BY producer FOR UPDATE;
  FOR v_x IN SELECT l FROM jsonb_array_elements(v_use -> 'learn') WITH ORDINALITY x(l, k) ORDER BY k LOOP
    PERFORM factory_learn(v_x.l::text, (p ->> 'share')::double precision);
  END LOOP;
  FOR v_x IN SELECT c FROM jsonb_array_elements(v_use -> 'charge') WITH ORDINALITY x(c, k) ORDER BY k LOOP
    PERFORM factory_charge(v_x.c::text);
  END LOOP;
END $$;

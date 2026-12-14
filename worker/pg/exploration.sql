-- A private reader can lag publication. It never holds up a board commit
-- to parse pages or compute a place. No submitting account enters this queue.
CREATE TABLE IF NOT EXISTS state_exploration_pages (
  weapon TEXT COLLATE "C" NOT NULL,
  ruler TEXT COLLATE "C" NOT NULL,
  revision TEXT COLLATE "C" NOT NULL,
  queued_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
  prior JSONB,
  cursor_at BIGINT NOT NULL DEFAULT 0,
  places JSONB NOT NULL DEFAULT '{}',
  PRIMARY KEY(weapon,ruler,revision)
);
REVOKE ALL ON state_exploration_pages FROM PUBLIC;
CREATE INDEX IF NOT EXISTS exploration_pages_due ON state_exploration_pages(queued_at);

-- Install as the library owner after requested intake and rank publication.
-- Library-only submissions have no ruler or executor. An intake grouping
-- several inputs cannot prove which one introduced the canonical record.
CREATE OR REPLACE FUNCTION exploration_library_only() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  IF NEW.state='refused' THEN
    UPDATE record_private_explorations SET phase='rejected' WHERE request_id=NEW.id AND ruler='';
  ELSE
    UPDATE record_private_explorations e SET phase='admitted',identity=i.build_id,
      first_entry=CASE WHEN NOT (i.input->>'admission_new')::boolean THEN false
        WHEN i.input->'from'=jsonb_build_array(NEW.id) THEN true END
    FROM relation_build_intake_sources s JOIN entity_build_intake_intents i ON i.id=s.intent
    WHERE e.request_id=NEW.id AND e.ruler='' AND s.source_id=NEW.id;
  END IF;
  RETURN NEW;
END $$;
REVOKE ALL ON FUNCTION exploration_library_only() FROM PUBLIC;
DROP TRIGGER IF EXISTS exploration_inbox ON record_build_inbox_payloads;
CREATE TRIGGER exploration_inbox AFTER UPDATE OF state ON record_build_inbox_payloads
 FOR EACH ROW WHEN (OLD.state='pending' AND NEW.state<>'pending') EXECUTE FUNCTION exploration_library_only();

-- Stage is the canonical insert decision, including a duplicate with no new work.
CREATE OR REPLACE FUNCTION exploration_admit() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  IF NOT EXISTS (SELECT FROM record_private_explorations WHERE request_id=NEW.id) THEN RETURN NEW; END IF;
  UPDATE record_private_explorations SET phase=NEW.phase WHERE request_id=NEW.id;
  IF NEW.phase='staged' AND OLD.phase='pending' THEN
    -- The mod digest bounds the page lookup. All axes must still match.
    UPDATE record_private_explorations e SET identity=i.build_id,mods_key=md5((b.record::jsonb->'mods')::text),
      first_entry=(i.input->>'admission_new')::boolean,question=p.definition#>>'{nodes,0,computation}'
    FROM entity_build_intake_intents i JOIN entity_build_intake_plans p ON p.id=i.plan_id
    JOIN entity_weapon_builds b ON b.id=i.build_id
    WHERE e.request_id=NEW.id AND i.id=NEW.intent AND p.definition#>>'{nodes,0,identity}'=i.build_id;
  END IF;
  IF NEW.phase='admitted' THEN
    UPDATE record_private_explorations e SET task_id=(
      SELECT s.task_id FROM state_compute_scheduling s WHERE s.id=e.question AND s.state='open'
        AND EXISTS(SELECT FROM state_build_workflow_nodes n WHERE n.workflow=NEW.workflow
          AND n.computation=s.id AND n.state='queued'))
    WHERE request_id=NEW.id AND prefer AND score IS NULL;
  END IF;
  UPDATE record_private_explorations e SET score=f.score,metric=f.metric,measured_at=f.finished_at,measured_by=f.measured_by
  FROM board_facts f WHERE e.request_id=NEW.id AND e.score IS NULL AND f.retired_at IS NULL
    AND (f.identity,f.ruler,f.mode)=(e.identity,e.ruler,e.mode);
  -- A duplicate already on the board may never cause a new publication.
  IF NEW.phase='admitted' THEN
    INSERT INTO state_exploration_pages(weapon,ruler,revision)
    SELECT h.weapon,h.ruler,h.revision FROM record_private_explorations e
      JOIN state_board_public_heads h USING(weapon,ruler)
      WHERE e.request_id=NEW.id AND NOT e.first_entry AND h.revision IS NOT NULL AND e.score IS NOT NULL
    ON CONFLICT DO NOTHING;
  END IF;
  RETURN NEW;
END $$;
REVOKE ALL ON FUNCTION exploration_admit() FROM PUBLIC;
DROP TRIGGER IF EXISTS exploration_admission ON state_board_requests;
CREATE TRIGGER exploration_admission AFTER UPDATE OF phase ON state_board_requests
 FOR EACH ROW WHEN (NEW.phase IS DISTINCT FROM OLD.phase OR NEW.phase='admitted') EXECUTE FUNCTION exploration_admit();

-- Keep the first measured result even when a later engine replaces it.
CREATE OR REPLACE FUNCTION exploration_measurement() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
BEGIN
  UPDATE record_private_explorations SET score=NEW.score,metric=NEW.metric,
    measured_at=NEW.finished_at,measured_by=NEW.measured_by
  WHERE (identity,ruler,mode)=(NEW.identity,NEW.ruler,NEW.mode) AND score IS NULL;
  RETURN NEW;
END $$;
REVOKE ALL ON FUNCTION exploration_measurement() FROM PUBLIC;
DROP TRIGGER IF EXISTS exploration_score ON state_board_measurement_selection;
CREATE TRIGGER exploration_score AFTER INSERT OR UPDATE OF finished_at,measurement_id ON state_board_measurement_selection
 FOR EACH ROW EXECUTE FUNCTION exploration_measurement();

-- Use the public read contract for both the original and indexed layouts.
-- Only exact matches of the canonical record can acquire a historical place.
CREATE OR REPLACE FUNCTION exploration_publication() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE previous_leaders jsonb;
BEGIN
  IF NEW.revision IS NULL OR (TG_OP='UPDATE' AND NEW.revision IS NOT DISTINCT FROM OLD.revision) THEN RETURN NEW; END IF;
  IF NOT EXISTS (SELECT FROM record_private_explorations e
    WHERE e.weapon=NEW.weapon AND e.ruler=NEW.ruler AND e.identity IS NOT NULL
      AND e.best_place IS DISTINCT FROM 1) THEN RETURN NEW; END IF;
  IF TG_OP='UPDATE' THEN
    SELECT p.leaders INTO previous_leaders FROM record_board_read_snapshots p
    JOIN record_board_read_snapshots s USING(weapon,ruler,engine)
    WHERE p.weapon=NEW.weapon AND p.ruler=NEW.ruler AND p.revision=OLD.revision AND s.revision=NEW.revision;
  END IF;
  INSERT INTO state_exploration_pages(weapon,ruler,revision,prior)
    VALUES(NEW.weapon,NEW.ruler,NEW.revision,previous_leaders) ON CONFLICT DO NOTHING;
  RETURN NEW;
END $$;
REVOKE ALL ON FUNCTION exploration_publication() FROM PUBLIC;
DROP TRIGGER IF EXISTS exploration_published ON state_board_public_heads;
CREATE TRIGGER exploration_published AFTER INSERT OR UPDATE OF revision ON state_board_public_heads
 FOR EACH ROW EXECUTE FUNCTION exploration_publication();

-- Snapshot pages arrive in descending score order. Carry ties across the cursor.
CREATE OR REPLACE FUNCTION exploration_advance() RETURNS boolean
LANGUAGE plpgsql SET search_path FROM CURRENT AS $$
DECLARE job state_exploration_pages%ROWTYPE; packet jsonb; running_places jsonb;
        item record; group_key text; place bigint; previous double precision;
BEGIN
  SELECT * INTO job FROM state_exploration_pages ORDER BY queued_at LIMIT 1 FOR UPDATE SKIP LOCKED;
  IF NOT FOUND THEN RETURN false; END IF;
  packet:=board_read_page(job.weapon,job.ruler,job.revision,job.cursor_at,128);
  running_places:=job.places;
  IF packet->>'ok'='true' THEN
    FOR item IN SELECT v AS page,coalesce(v->>'mode','base') AS mode,
      (v->>'riven' IS NOT NULL) AS riven,(v->>'score')::double precision AS score
      FROM jsonb_array_elements(packet->'rows') WITH ORDINALITY AS rows(v,n)
      ORDER BY n
    LOOP
      group_key:=item.mode||':'||item.riven;
      place:=coalesce((running_places->group_key->>'place')::bigint,0);
      IF (running_places->group_key->>'score')::double precision IS DISTINCT FROM item.score THEN
        place:=place+1;
        running_places:=jsonb_set(running_places,ARRAY[group_key],jsonb_build_object('place',place,'score',item.score));
      END IF;
      previous:=NULL;
      IF place=1 AND replace(item.page->>'measured_by','verified:','')=(packet->>'engine') THEN
        SELECT (v->>'score')::double precision INTO previous FROM jsonb_array_elements(job.prior) v
        WHERE coalesce(v->>'mode','base')=item.mode AND (v->>'riven' IS NOT NULL)=item.riven
          AND replace(v->>'measured_by','verified:','')=(packet->>'engine') LIMIT 1;
      END IF;
      UPDATE record_private_explorations e SET best_place=place,ranked_score=item.score,
        ranked_at=(packet->>'captured_at'),ranked_engine=(packet->>'engine'),
        previous_best=CASE WHEN e.first_entry AND item.score>previous THEN previous END,
        record_score=CASE WHEN e.first_entry AND item.score>previous THEN item.score END,
        record_at=CASE WHEN e.first_entry AND item.score>previous THEN (packet->>'captured_at') END
      FROM entity_weapon_builds b WHERE e.identity=b.id AND e.weapon=job.weapon AND e.ruler=job.ruler
        AND e.mode=item.mode AND e.mods_key=md5((item.page->'mods')::text)
        AND e.best_place IS DISTINCT FROM 1 AND e.submitted_at<=to_char(job.queued_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
        AND (e.best_place IS NULL OR e.best_place>place)
        AND (b.record::jsonb - ARRAY['weapon','riven_pos','riven_neg','riven_rolls']) ||
          jsonb_build_object('valence',coalesce(b.record::jsonb->>'valence','')) ||
          CASE WHEN b.record::jsonb ? 'riven_pos' THEN jsonb_build_object('riven',
            jsonb_build_object('bonuses',b.record::jsonb->'riven_pos','malus',b.record::jsonb->'riven_neg','rolls',b.record::jsonb->'riven_rolls'))
          ELSE '{}'::jsonb END =
          item.page - ARRAY['benchmark','mode','score','shown','measured_at','measured_by','unverified'];
    END LOOP;
  END IF;
  IF (packet->>'next')::bigint>job.cursor_at THEN
    UPDATE state_exploration_pages j SET cursor_at=(packet->>'next')::bigint,places=running_places
      WHERE (j.weapon,j.ruler,j.revision)=(job.weapon,job.ruler,job.revision);
  ELSE
    DELETE FROM state_exploration_pages j WHERE (j.weapon,j.ruler,j.revision)=(job.weapon,job.ruler,job.revision);
  END IF;
  RETURN true;
END $$;
REVOKE ALL ON FUNCTION exploration_advance() FROM PUBLIC;

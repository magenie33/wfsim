-- Bind $1 to the last scanned answer id and $2 to the batch size.
-- A single retained acceptance proof must match the paid answer and its credit hour.
WITH page AS MATERIALIZED (
  SELECT id,task_id,question,device,at,credit_position,credited,void,official
  FROM record_candidate_answers WHERE id>$1::bigint ORDER BY id LIMIT $2::bigint
), evidence AS MATERIALIZED (
  SELECT a.id,a.device,min(w.credited_at) AS stamp,min(w.position) AS pos
  FROM page a JOIN entity_compute_results r ON r.task_id=a.task_id AND r.computation=a.question
  JOIN record_compute_result_proofs p ON p.result_id=r.id
  CROSS JOIN LATERAL jsonb_to_recordset(p.witnesses::jsonb)
    w(device text,completed_at text,credited_at text,position bigint,official bigint)
  WHERE a.credited=1 AND a.void=0 AND a.official=0 AND a.credit_position IS NULL
    AND a.device=w.device AND a.at=w.completed_at AND w.official=0
    AND w.credited_at IS NOT NULL AND w.position>=0
  GROUP BY a.id,a.device HAVING count(*)=1
), available AS (
  SELECT e.*,left(stamp,13) AS hour,
    count(*) OVER (PARTITION BY e.device,left(stamp,13)) AS per_hour,
    count(*) OVER (PARTITION BY e.device) AS per_device
  FROM evidence e
), eligible AS MATERIALIZED (
  SELECT a.* FROM available a JOIN entity_compute_devices v ON v.id=a.device
  JOIN record_hourly_compute_totals h ON h.verifier=a.device AND h.hour=a.hour
  WHERE v.banned=0 AND v.signatures-v.calculations-v.verifications>=a.per_device
    AND h.signatures-h.calculations-h.verifications>=a.per_hour
  ORDER BY v.id,h.hour,a.id FOR UPDATE OF v,h
), marked AS (
  UPDATE record_candidate_answers a SET credit_position=e.pos FROM eligible e
  WHERE a.id=e.id AND a.credited=1 AND a.void=0 AND a.credit_position IS NULL
  RETURNING a.device,e.hour,e.pos
), delta AS (
  SELECT device,hour,count(*) FILTER (WHERE pos=0) AS c,count(*) FILTER (WHERE pos>0) AS v
  FROM marked GROUP BY device,hour
), hourly AS (
  UPDATE record_hourly_compute_totals h SET calculations=h.calculations+d.c,verifications=h.verifications+d.v
  FROM delta d WHERE h.verifier=d.device AND h.hour=d.hour
), totals AS (
  UPDATE entity_compute_devices t SET calculations=t.calculations+d.c,verifications=t.verifications+d.v
  FROM (SELECT device,sum(c) AS c,sum(v) AS v FROM delta GROUP BY device) d WHERE t.id=d.device
)
SELECT max(id) AS through,(SELECT count(*) FROM marked) AS classified FROM page;

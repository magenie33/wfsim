-- Remaining protocol packs for recently asking devices, compared with their own
-- fastest five-minute answer count over six complete windows. Batched returns
-- make this a buffer estimate. It does not measure client idle time.
BEGIN READ ONLY;
SET LOCAL statement_timeout = '8s';
SET LOCAL TIME ZONE 'UTC';
WITH clock AS (
  SELECT now() AS at, date_bin('5 minutes', now(), timestamptz '2000-01-01') AS cutoff
)
SELECT to_char(at,'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS at,
  to_char(at - interval '10 minutes','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS asking_since,
  to_char(cutoff,'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS upper_at,
  to_char(cutoff - interval '30 minutes','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS lower_at
FROM clock \gset
WITH packs AS (
  SELECT leased_to,lease,min(leased_at) AS issued,count(*) AS remaining
  FROM state_compute_scheduling WHERE leased_to IS NOT NULL AND lease_until > :'at'
  GROUP BY leased_to,lease
), ordered AS (
  SELECT *,row_number() OVER (PARTITION BY leased_to ORDER BY issued,lease) AS position FROM packs
), depth AS (
  SELECT leased_to,count(*) AS packs,sum(remaining) AS held,
    max(remaining) FILTER (WHERE position=2) AS spare,
    max(remaining) FILTER (WHERE position=3) AS extra
  FROM ordered GROUP BY leased_to
), windows AS (
  SELECT device,date_bin('5 minutes',at::timestamptz,timestamptz '2000-01-01') AS bucket,count(*) AS answers
  FROM record_candidate_answers WHERE at >= :'lower_at' AND at < :'upper_at'
    AND engine=:'engine' AND official=0 AND void=0 GROUP BY device,bucket
), speed AS (
  SELECT device,max(answers) AS peak FROM windows GROUP BY device HAVING count(*) >= 3
), sample AS (
  SELECT coalesce(packs,0) AS packs,held,extra,300.0 * spare / peak AS spare_seconds
  FROM entity_compute_devices d LEFT JOIN depth ON leased_to=d.id LEFT JOIN speed ON device=d.id
  WHERE d.asked_at >= :'asking_since' AND d.asked_engine=:'engine' AND d.banned=0
)
SELECT :'at' AS sampled_at,packs,count(*) AS devices,coalesce(sum(held),0) AS held_rows,
  coalesce(sum(extra),0) AS third_pack_rows,count(spare_seconds) AS matched_spares,
  round(percentile_disc(0.5) WITHIN GROUP (ORDER BY spare_seconds)) AS median_first_spare_s,
  count(*) FILTER (WHERE spare_seconds <= :'refill_p95_s'::numeric) AS within_refill_p95
FROM sample GROUP BY packs ORDER BY packs;
COMMIT;

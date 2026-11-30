-- One closed five-minute UTC window of completion evidence from the dispatch pilot cohort.
-- Run with psql -v window=YYYY-MM-DDTHH:MM:00Z -f scripts/pg/rcs_baseline.sql.
BEGIN READ ONLY;
SET LOCAL statement_timeout='4s';
SET LOCAL TIME ZONE 'UTC';
WITH bounds AS (
  SELECT date_bin('5 minutes', :'window'::timestamptz, timestamptz '2000-01-01') AS start_at
)
SELECT to_char(start_at,'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS lower_at,
  to_char(start_at + interval '5 minutes','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS upper_at
FROM bounds WHERE start_at + interval '5 minutes' <= now() \gset
WITH observed AS MATERIALIZED (
  SELECT a.engine, a.owner, a.device, a.question, a.compute_ms,
    ('x' || substr(encode(sha256(convert_to('rcs-pack-v1:' ||
      coalesce(nullif(a.owner,''),a.device),'UTF8')),'hex'),1,8))::bit(32)::bigint AS bucket
  FROM record_candidate_answers a
  WHERE a.at >= :'lower_at' AND a.at < :'upper_at' AND a.official=0 AND a.void=0
  ORDER BY a.at,a.question
)
SELECT :'lower_at' AS window_start, engine, count(*) AS completions,
  count(*) FILTER (WHERE bucket < 42949672.96) AS sampled_completions,
  count(DISTINCT coalesce(nullif(owner,''),device)) FILTER (WHERE bucket < 42949672.96) AS sampled_accounts_or_devices,
  count(DISTINCT question) FILTER (WHERE bucket < 42949672.96) AS sampled_tasks,
  percentile_disc(0.5) WITHIN GROUP (ORDER BY compute_ms)
    FILTER (WHERE bucket < 42949672.96 AND compute_ms > 0) AS sampled_median_device_ms
FROM observed GROUP BY engine ORDER BY engine;
COMMIT;

// SPDX-License-Identifier: AGPL-3.0-or-later
// One repeatable-read snapshot counts the disjoint dispatch ranges. Pages only
// return their zone totals and continuation, even for a full bootstrap.
const zone = 'coalesce(s.zone,factory_default_zone(s.producer))';
const position = 'coalesce(s.zone_position,s.task_id)';
const order = [zone, position, 's.id'].join(',');
const tail = '(s.z,s.pos,s.id)>($1::bigint,$2::bigint,$3::text)';

export async function sampleQueueZones(query, {pageRows = 8192} = {}) {
  if (!Number.isSafeInteger(pageRows) || pageRows < 1 || pageRows > 32768) throw Error('invalid queue page size');
  const [header] = await query(`SELECT compute_order_cut_epoch() epoch,
    (SELECT jsonb_build_object('id',c.id,'keep_zone',c.keep_zone::text,'keep_position',c.keep_position::text,
      'keep_id',c.keep_id,'task_cutoff',c.task_cutoff::text) FROM compute_order_cut() c) cut,
    to_char(transaction_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') at`);
  const {cut} = header, totals = new Map();
  let pages = 0;
  const scan = async (sql, initial, sign = 1) => {
    let cursor = null;
    for (;;) {
      const args = [...initial, ...(cursor ?? []), pageRows];
      const [page] = await query(sql(cursor, args.length), args);
      pages++;
      for (const [z, verb, count] of page.zones) {
        if (!Number.isInteger(z) || z < 0 || z > 99 || typeof verb !== 'string' || !verb || !Number.isSafeInteger(count)) throw Error('invalid queue zone');
        const verbs = totals.get(z) ?? new Map();
        verbs.set(verb, (verbs.get(verb) ?? 0) + sign * count);
        totals.set(z, verbs);
      }
      if (!page.next || page.n < pageRows) break;
      cursor = page.next;
    }
  };
  const summarise = (page, grouped, lastOrder, anchor, include = '') => `WITH page AS MATERIALIZED (${page}),
    grouped AS (SELECT z,verb,count(*) n FROM (${grouped}) live ${include} GROUP BY z,verb)
    SELECT (SELECT count(*)::int FROM page) n,
      coalesce((SELECT jsonb_agg(jsonb_build_array(z,verb,n)) FROM grouped),'[]') zones,
      (SELECT jsonb_build_array(${anchor}) FROM page ORDER BY ${lastOrder} LIMIT 1) next`;
  const boundary = cut ? [String(cut.keep_zone), String(cut.keep_position), cut.keep_id] : [];
  await scan((cursor, limit) => {
    const i = boundary.length + 1;
    return summarise(`SELECT ${zone} z,${position} pos,s.id,s.verb FROM state_compute_scheduling s
      WHERE s.state='open' ${cut ? 'AND (' + order + ')<=($1::bigint,$2::bigint,$3::text)' : ''}
      ${cursor ? 'AND (' + order + ')>($' + i + '::bigint,$' + (i+1) + '::bigint,$' + (i+2) + '::text)' : ''}
      ORDER BY ${order} LIMIT $${limit}::bigint`, 'SELECT z,verb FROM page','z DESC,pos DESC,id DESC','z::text,pos::text,id');
  }, boundary);
  if (cut) {
    const args = [...boundary, String(cut.task_cutoff), cut.id];
    const lookup = `(SELECT s.id,s.task_id,s.state,s.verb,${zone} z,${position} pos FROM state_compute_scheduling s WHERE s.id=p.question OFFSET 0) s WHERE s.state='open'`;
    await scan((cursor, limit) => summarise(`SELECT t.id,t.computation question FROM entity_compute_tasks t
      WHERE t.id>$4::bigint AND $5::text IS NOT NULL ${cursor ? 'AND t.id>$6::bigint' : ''}
      ORDER BY t.id LIMIT $${limit}::bigint`, `SELECT s.z,s.verb FROM page p CROSS JOIN LATERAL
      ${lookup} AND s.task_id=p.id AND ${tail}`, 'id DESC','id::text'),args);
    await scan((cursor, limit) => summarise(`SELECT question FROM relation_compute_order_cut_protection
      WHERE cut_id=$5::text ${cursor ? 'AND question>$6::text' : ''} ORDER BY question LIMIT $${limit}::bigint`,
      `SELECT s.z,s.verb FROM page p CROSS JOIN LATERAL ${lookup} AND s.task_id<=$4::bigint AND ${tail}`,
      'question DESC','question'),args);
    await scan((cursor, limit) => summarise(`SELECT question,task_id FROM record_compute_order_cancellations
      WHERE cut_id=$5::text ${cursor ? 'AND (question,task_id)>($6::text,$7::bigint)' : ''}
      ORDER BY question,task_id LIMIT $${limit}::bigint`, `SELECT s.z,s.verb FROM page p CROSS JOIN LATERAL
      ${lookup} AND s.task_id=p.task_id AND ((s.z,s.pos,s.id)<=($1::bigint,$2::bigint,$3::text) OR s.task_id>$4::bigint
        OR EXISTS(SELECT 1 FROM relation_compute_order_cut_protection e WHERE e.cut_id=$5 AND e.question=s.id))`,
      'question DESC,task_id DESC','question,task_id::text'),args,-1);
  }
  const workload = [], zones = [];
  for (const [zone, verbs] of [...totals].sort(([a],[b])=>a-b)) {
    let total = 0;
    for (const [verb,n] of [...verbs].sort(([a],[b])=>a.localeCompare(b))) {
      if (!Number.isSafeInteger(n) || n < 0) throw Error('invalid queue count');
      if (n) workload.push([zone,verb,n]);
      total += n;
    }
    if (total) zones.push([zone,total]);
  }
  return {at:header.at, order_epoch:header.epoch, zones, workload, pages};
}

// The offset and the writer balances are read from the same MVCC snapshot.
// A later read adds every committed transition exactly once, including changes
// committed while the initial indexed pages were being read.
export async function seedQueueZones(query, options) {
  const [isolation] = await query("SELECT current_setting('transaction_isolation') level");
  if (!['repeatable read', 'serializable'].includes(isolation.level)) throw Error('queue seed requires a stable snapshot');
  const sample = await sampleQueueZones(query, options);
  const typed=options?.typed!==false;
  const statement=typed ? `WITH changes AS MATERIALIZED (
    SELECT zone,verb,sum(n)::bigint n FROM state_queue_zone_changes WHERE epoch=$1 GROUP BY zone,verb
  ), pieces AS (
    SELECT (v->>0)::smallint zone,v->>1 verb,(v->>2)::bigint n FROM jsonb_array_elements($2::text::jsonb) v
    UNION ALL SELECT zone,verb,-n FROM changes
  ), offsets AS (SELECT zone,verb,sum(n)::bigint n FROM pieces GROUP BY zone,verb HAVING sum(n)<>0),
  totals AS (SELECT zone,sum(n)::bigint n FROM offsets GROUP BY zone HAVING sum(n)<>0)
  INSERT INTO state_queue_zone_seed(epoch,zones,sampled_at,workload)
    SELECT $1,(SELECT coalesce(jsonb_agg(jsonb_build_array(zone,n) ORDER BY zone),'[]') FROM totals),$3::timestamptz,
      (SELECT coalesce(jsonb_agg(jsonb_build_array(zone,verb,n) ORDER BY zone,verb),'[]') FROM offsets WHERE verb<>'')
    ON CONFLICT(epoch) DO UPDATE SET workload=excluded.workload WHERE state_queue_zone_seed.workload IS NULL
    RETURNING epoch` : `WITH totals AS (
    SELECT (v->>0)::smallint zone,(v->>1)::bigint n FROM jsonb_array_elements($2::text::jsonb) v
    UNION ALL SELECT zone,-sum(n)::bigint FROM state_queue_zone_changes WHERE epoch=$1 GROUP BY zone
  ), offsets AS (SELECT zone,sum(n)::bigint n FROM totals GROUP BY zone HAVING sum(n)<>0)
  INSERT INTO state_queue_zone_seed(epoch,zones,sampled_at)
    SELECT $1,coalesce(jsonb_agg(jsonb_build_array(zone,n) ORDER BY zone),'[]'),$3::timestamptz FROM offsets
    ON CONFLICT(epoch) DO NOTHING RETURNING epoch`;
  const rows=await query(statement,[sample.order_epoch??'',JSON.stringify(typed?sample.workload:sample.zones),sample.at]);
  return {...sample, installed:rows.length===1};
}

export const queueSchemaSql = `SELECT to_regclass('state_queue_zone_seed') IS NOT NULL installed,
  to_regclass('state_queue_clearance_days') IS NOT NULL typed,
  to_regclass('entity_board_orders') IS NOT NULL board_orders`;

const stagedBoardOrdersSql = `SELECT zone::smallint zone,sum(greatest(total_items-admitted_items,0))::bigint n
  FROM entity_board_orders WHERE state IN('admitting','active')
  GROUP BY zone HAVING sum(greatest(total_items-admitted_items,0))>0`;

export const zoneTotalsSql = `WITH epoch AS MATERIALIZED (SELECT compute_order_cut_epoch() at),
  seed AS MATERIALIZED (SELECT s.zones FROM state_queue_zone_seed s WHERE epoch=coalesce((SELECT at FROM epoch),'')),
  pieces AS (
    SELECT (v->>0)::smallint zone,(v->>1)::bigint n FROM seed CROSS JOIN LATERAL jsonb_array_elements(zones) v
    UNION ALL SELECT zone,n FROM state_queue_zone_changes WHERE epoch=coalesce((SELECT at FROM epoch),'')
  ), totals AS (SELECT zone,sum(n)::bigint n FROM pieces GROUP BY zone HAVING sum(n)<>0)
  SELECT (SELECT at FROM epoch) order_epoch,
    to_char(statement_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') counts_at,
    coalesce((SELECT jsonb_agg(jsonb_build_array(zone,n) ORDER BY zone) FROM totals),'[]') zones FROM seed`;

export async function queueSignalSql(db) {
  const { installed } = await db.prepare("SELECT to_regprocedure('factory_queue_signal(text)') IS NOT NULL installed").first();
  return installed
    ? 'queue_signal AS MATERIALIZED (SELECT * FROM factory_queue_signal($1::text))'
    : 'queue_signal AS (SELECT false AS exact,0::bigint AS ready,0::bigint AS urgent)';
}

export const queueZonesSql = `WITH epoch AS MATERIALIZED (SELECT compute_order_cut_epoch() at),
  seed AS MATERIALIZED (SELECT s.zones,s.workload FROM state_queue_zone_seed s WHERE epoch=coalesce((SELECT at FROM epoch),'')),
  changes AS MATERIALIZED (SELECT zone,verb,sum(n)::bigint n,sum(completed)::bigint completed
    FROM state_queue_zone_changes WHERE epoch=coalesce((SELECT at FROM epoch),'') GROUP BY zone,verb),
  pieces AS (
    SELECT (v->>0)::smallint zone,(v->>1)::bigint n FROM seed CROSS JOIN LATERAL jsonb_array_elements(zones) v
    UNION ALL SELECT zone,n FROM changes
  ), totals AS (SELECT zone,sum(n)::bigint n FROM pieces GROUP BY zone HAVING sum(n)<>0),
  workload AS (
    SELECT v->>1 verb,(v->>2)::bigint n FROM seed CROSS JOIN LATERAL jsonb_array_elements(workload) v
    UNION ALL SELECT verb,n FROM changes WHERE verb<>''
  ), verbs AS (SELECT verb,sum(n)::bigint n FROM workload GROUP BY verb HAVING sum(n)<>0),
  finished AS (SELECT verb,sum(completed)::bigint n FROM changes GROUP BY verb HAVING sum(completed)>0)
  SELECT (SELECT at FROM epoch) order_epoch,
    to_char(statement_timestamp() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') counts_at,
    coalesce((SELECT jsonb_agg(jsonb_build_array(zone,n) ORDER BY zone) FROM totals),'[]') zones,
    CASE WHEN seed.workload IS NOT NULL THEN coalesce((SELECT jsonb_object_agg(verb,n) FROM verbs),'{}') END verbs,
    coalesce((SELECT jsonb_object_agg(verb,n) FROM finished),'{}') completed FROM seed`;

export async function readQueueCounts(db,{requireWorkload=false}={}) {
  const schema=await db.prepare(queueSchemaSql).first();
  if (!schema?.installed) return undefined;
  if (requireWorkload && !schema.typed) return null;
  const base=schema.typed ? queueZonesSql : zoneTotalsSql;
  const sql=schema.board_orders
    ? `WITH base AS MATERIALIZED (${base}), staged_orders AS (${stagedBoardOrdersSql})
       SELECT base.*,coalesce((SELECT jsonb_agg(jsonb_build_array(zone,n) ORDER BY zone) FROM staged_orders),'[]') staged FROM base`
    : base;
  const row=await db.prepare(sql).first();
  if (!row) return null;
  return schema.board_orders ? row : {...row,staged:[]};
}

function parseZonePairs(pairs, label) {
  if (!Array.isArray(pairs)) throw Error(`missing ${label}`);
  let prior=-1;
  const map=new Map();
  for (const pair of pairs) {
    if (!Array.isArray(pair)||pair.length!==2) throw Error(`invalid ${label}`);
    const [zone,n]=pair;
    if (!Number.isInteger(zone)||zone<=prior||zone<0||zone>99||!Number.isSafeInteger(n)||n<=0) throw Error(`invalid ${label}`);
    prior=zone;
    map.set(zone,n);
  }
  return map;
}

export function queueOrders(zones, held = []) {
  const active = new Map(held.map(row=>[Number(row.zone),Number(row.n)]));
  const openMap = parseZonePairs(zones, 'queue zones');
  let total=0;
  const orders=[...openMap].map(([zone,n])=>{
    total+=n;
    return {kind:String(zone).padStart(2,'0'),zone,total:n,dispatched:Math.min(n,active.get(zone)??0)};
  });
  if (!Number.isSafeInteger(total)) throw Error('queue total exceeds the public format');
  return {orders,total};
}

export function queuePipeline(zones, staged = [], held = null) {
  const openMap = parseZonePairs(zones, 'queue zones');
  const stagedMap = parseZonePairs(staged, 'staged queue zones');
  const allZones = [...new Set([...openMap.keys(), ...stagedMap.keys()])].sort((a,b)=>a-b);
  const hasFleet = Array.isArray(held);
  const hasDetailedStates = hasFleet && held.every(row =>
    row && Number.isSafeInteger(Number(row.computing)) && Number(row.computing) >= 0
    && Number.isSafeInteger(Number(row.verifying)) && Number(row.verifying) >= 0);
  const fleetByZone = new Map((held ?? []).map(row => [Number(row.zone), {
    leased: Math.max(0, Number(row.n ?? 0)),
    computing: Math.max(0, Number(row.computing ?? 0)),
    verifying: Math.max(0, Number(row.verifying ?? 0)),
  }]));
  let activeTotal = 0, stagedTotal = 0, total = 0;
  const combinedZones = [], orders = [], activeOrders = [], zoneStates = [];
  const states = hasDetailedStates ? { computing: 0, verifying: 0, ready: 0, staged: 0 } : null;
  for (const zone of allZones) {
    const open = openMap.get(zone) ?? 0;
    const unreleased = stagedMap.get(zone) ?? 0;
    const zoneTotal = open + unreleased;
    if (!Number.isSafeInteger(zoneTotal) || zoneTotal <= 0) throw Error('invalid combined queue zone');
    activeTotal += open;
    stagedTotal += unreleased;
    total += zoneTotal;
    combinedZones.push([zone, zoneTotal]);
    const fleet = fleetByZone.get(zone);
    const dispatched = hasFleet ? Math.min(open, fleet?.leased ?? 0) : undefined;
    orders.push({ kind: String(zone).padStart(2, '0'), zone, total: zoneTotal, ...(hasFleet ? { dispatched } : {}) });
    if (open > 0) {
      activeOrders.push({ kind: String(zone).padStart(2, '0'), zone, total: open, ...(hasFleet ? { dispatched } : {}) });
    }
    if (hasDetailedStates) {
      const verifying = Math.min(open, fleet?.verifying ?? 0);
      const computing = Math.min(open - verifying, fleet?.computing ?? 0);
      const ready = open - verifying - computing;
      states.computing += computing;
      states.verifying += verifying;
      states.ready += ready;
      states.staged += unreleased;
      zoneStates.push({ zone, total: zoneTotal, computing, verifying, ready, staged: unreleased });
    } else {
      zoneStates.push({ zone, total: zoneTotal, active: open, staged: unreleased });
    }
  }
  if (![activeTotal, stagedTotal, total].every(Number.isSafeInteger)) throw Error('queue total exceeds the public format');
  return { total, activeTotal, stagedTotal, combinedZones, orders, activeOrders, states, zoneStates };
}

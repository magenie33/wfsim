// SPDX-License-Identifier: AGPL-3.0-or-later
// Canonical intake has already committed; each leased handoff advances only its own bounded work.
import {iso} from './instant.js';

// One rolling window belongs to the singleton daemon. A failed turn may have
// committed its first claim, so charge the reservation until it ages out.
export function admissionBudget({perMinute=120, perTurn=8, clock=()=>performance.now(), ready=()=>true}={}) {
  if (!Number.isSafeInteger(perMinute) || perMinute<1 || perMinute>60_000 ||
      !Number.isSafeInteger(perTurn) || perTurn<1 || perTurn>128) throw Error('invalid admission budget');
  const history=[];
  let used=0, next=0, busy=false, expansionFirst=false;
  return async run=>{
    const now=clock();
    if (busy || now<next) return false;
    while (history.length && history[0].at<=now-60_000) used-=history.shift().count;
    const limit=Math.min(perTurn,perMinute-used);
    if (!limit) return false;
    busy=true;
    try {
      if (!await ready()) {
        next=clock()+30_000;
        return false;
      }
      let count=limit;
      try {
        const result=await run(limit, expansionFirst);
        count=result.processed;
        if (count) expansionFirst=!expansionFirst;
        return result;
      } finally {
        if (count) {
          const at=clock();
          history.push({at,count});
          used+=count;
          next=at+60_000*count/perMinute;
        }
      }
    } catch (error) {
      next=Math.max(next,clock()+30_000);
      throw error;
    } finally {
      busy=false;
    }
  };
}

export async function admitBuildWork(env,now=Date.now(),{max=16,budget_ms=1000,expansionFirst=false}={}) {
  if(!Number.isSafeInteger(max)||max<1||max>128||!Number.isSafeInteger(budget_ms)||budget_ms<1||budget_ms>5000)
    throw Error('invalid build admission budget');
  const db=env.LIBRARY,start=performance.now();let processed=0;
  for(const kind of expansionFirst ? ['expansion','intake'] : ['intake','expansion']) {
    if(processed>=max || performance.now()-start>=budget_ms)break;
    const claimed=await db.prepare('SELECT build_admission_claim(?::text,?::text) claim').bind(kind,iso(now)).first();
    const job=claimed?.claim;if(!job)continue;
    try {
      const row=await db.prepare('SELECT build_admission_run(?::text,?::text,?::text,?::bigint,?::text) result')
        .bind(job.kind,job.key,job.lease,max-processed,iso(now)).first();
      processed+=Number(row.result.processed);
    }catch(error) {
      await db.prepare('SELECT build_admission_retry(?::text,?::text,?::text,?::text,?::text)')
        .bind(job.kind,job.key,job.lease,String(error.message||error).slice(0,1000),iso(now)).run().catch(()=>{});
      throw error;
    }
  }
  return processed;
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Catalog reads resolve the current selection. Cached rows are bound to one complete revision.
import {sha256} from './accounts.js';
const name=value=>typeof value==='string'&&/^[a-z0-9_]{1,160}$/.test(value);
const reply=(body,status=200,pinned=false)=>Response.json(body,{status,headers:{'cache-control':status!==200?'no-store':pinned?'public, max-age=10':'no-cache, must-revalidate','access-control-allow-origin':'*'}});

function conditionalCatalog(request,response) {
 const tag=response.headers.get('etag'),condition=request.headers.get('if-none-match');
 if(response.status!==200||!tag||!condition)return response;
 const matches=condition.split(',').some(value=>value.trim().replace(/^W\//,'')===tag);
 if(!matches&&condition.trim()!=='*')return response;
 return new Response(null,{status:304,headers:{etag:tag,'cache-control':response.headers.get('cache-control'),'access-control-allow-origin':'*'}});
}

export async function boardPagesRoute(request,env,ctx) {
 if(request.method!=='GET')return reply({ok:false,error:'GET only'},405);
 const url=new URL(request.url),params=url.searchParams,weapon=params.get('weapon'),ruler=params.get('ruler');
 const after=params.get('after')??'',revision=params.get('revision');
 if((weapon!==null&&!name(weapon))||(ruler!==null&&!name(ruler))
   ||(revision!==null&&!/^[a-f0-9]{64}$/.test(revision)))return reply({ok:false,error:'invalid board partition'},400);
 const catalog=url.pathname==='/api/board/pages/catalog',pinned=!catalog&&revision!==null;
 const cache=pinned&&globalThis.caches?.default,hit=cache&&await cache.match(request);
 if(hit)return hit;
 let data;
 try {
  if(catalog) {
   const scene=params.get('scene')??'',limit=params.get('limit');
   if((scene!==''&&!name(scene))||!/^[a-z0-9_/]*$/.test(after)||after.length>322)return reply({ok:false,error:'invalid board cursor'},400);
   const maximum=ruler?512:128;
   if(limit!==null&&(!/^[1-9][0-9]{0,2}$/.test(limit)||Number(limit)>maximum))
    return reply({ok:false,error:'invalid board catalog page size'},400);
   const size=limit===null?maximum:Number(limit),args=[weapon,scene,after,size];
   const statement=ruler?'SELECT board_read_catalog(?::text,?::text,?::text,?::bigint,?::text) page'
    :'SELECT board_read_catalog(?::text,?::text,?::text,?::bigint) page';
   const result=await env.LIBRARY.prepare(statement).bind(...(ruler?[...args,ruler]:args)).first();
   data=result.page;const all=data.partitions;
   data={...data,partitions:all.slice(0,size),next:all.length>size?all[size-1].weapon+'/'+all[size-1].ruler:null};
  }else{
   if(!weapon||!ruler||!/^(0|[1-9][0-9]{0,14})$/.test(after||'0'))return reply({ok:false,error:'invalid board cursor'},400);
   const pages=params.get('pages');
   if(pages!==null&&(!pinned||!/^[1-8]$/.test(pages)))return reply({ok:false,error:'invalid board page count'},400);
   if(Number(pages)>1){
    // A single statement keeps all slices on the same publication and withdrawal snapshot.
    const {results}=await env.LIBRARY.prepare(`SELECT board_read_page(?1::text,?2::text,?3::text,
      ?4::bigint+n*128,128::bigint) page FROM generate_series(0,?5::int-1) n ORDER BY n`)
      .bind(weapon,ruler,revision,after||'0',Number(pages)).all();
    data=results[0].page;
    if(data.ok){
     const rows=[...data.rows];
     let next=data.next;
     for(const {page} of results.slice(1)){
      if(next===null)break;
      if(!page.ok||page.after!==next||page.revision!==data.revision||page.count!==data.count)
       throw Error('inconsistent board page');
      rows.push(...page.rows);
      next=page.next;
     }
     data={...data,rows,next};
    }
   }else{
    const result=await env.LIBRARY.prepare('SELECT board_read_page(?::text,?::text,?::text,?::bigint,128::bigint) page')
     .bind(weapon,ruler,revision,after||'0').first();
    data=result.page;
   }
  }
 }catch(_){return reply({ok:false,error:'board query unavailable'},503);}
 const response=reply(data,data.ok?200:data.error==='revision_unavailable'?409:404,pinned);
 if(data.ok&&catalog)response.headers.set('etag','"'+await sha256(JSON.stringify(data))+'"');
 if(data.ok&&cache&&ctx?.waitUntil)ctx.waitUntil(cache.put(request,response.clone()));
 return conditionalCatalog(request,response);
}

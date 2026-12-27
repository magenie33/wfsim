// SPDX-License-Identifier: AGPL-3.0-or-later
// A board-stage request has one deadline across both pipe backpressure and its reply.
import {openInventoryOperator} from './inventory_operator.mjs';

export async function openBoardOperator(binary,options={}) {
 const timeoutMs=options.timeoutMs??60000;
 if(!Number.isSafeInteger(timeoutMs)||timeoutMs<1)throw Error('invalid board operator deadline');
 const operator=await openInventoryOperator(binary,{...options,timeoutMs}),call=operator.call;
 operator.call=async(...args)=>{
  let timer;
  try {
   return await Promise.race([call(...args),new Promise((_,reject)=>{
    timer=setTimeout(()=>reject(Object.assign(Error('board operator request deadline'),{code:'INVENTORY_OPERATOR_DEADLINE'})),timeoutMs);
   })]);
  }catch(error) {
   try {await operator.close();}catch(cause){error.cause??=cause;}
   throw error;
  }finally{clearTimeout(timer);}
 };
 return operator;
}

function rulerIndexMap(oldRulers,currentRulers) {
 if(!Array.isArray(oldRulers)||!Array.isArray(currentRulers)||!currentRulers.length)return null;
 const byId=new Map(currentRulers.map((r,i)=>[r.id,{i,scene:r.scene}]));
 const map=[];
 for(const r of oldRulers){
  const found=byId.get(r.id);
  if(!found||found.scene!==r.scene)return null;
  map.push(found.i);
 }
 return map;
}

function remapAdmitBits(hex,oldToCur) {
 if(typeof hex!=='string'||!/^[0-9a-f]+$/i.test(hex)||!oldToCur?.length)return hex;
 const src=BigInt('0x'+hex);
 let dst=0n;
 for(let i=0;i<oldToCur.length;i++)if(((src>>BigInt(i))&1n)!==0n)dst|=1n<<BigInt(oldToCur[i]);
 return dst.toString(16).padStart(Math.max(hex.length,32),'0');
}

export async function openRankInventoryOperator(binary,{policyBinary,policySha,describeBinary,describeSha}={}) {
 const native=await openBoardOperator(binary);
 let policy,current;
 try {
  const needsPolicy=!(!policyBinary&&!policySha&&native.contract.operators.includes('standard_riven'));
  if(needsPolicy){
   if(!policyBinary||!/^[a-f0-9]{64}$/.test(policySha||''))throw Error('pin the ranking riven policy binary');
   policy=await openBoardOperator(policyBinary);
   if(policy.adapter!==policySha||!policy.contract.operators.includes('standard_riven'))
    throw Error('ranking riven policy native contract changed');
  }
  if(describeBinary||describeSha){
   if(!describeBinary||!/^[a-f0-9]{64}$/.test(describeSha||''))throw Error('pin the ranking describe fallback binary');
   current=describeBinary===policyBinary&&policy?policy:await openBoardOperator(describeBinary);
   if(current.adapter!==describeSha||!current.contract.operators.includes('describe'))
    throw Error('ranking describe fallback native contract changed');
  }
  if(!policy&&!current)return native;
  const oldToCur=current&&current.contract.operators.includes('render')
   ?rulerIndexMap(native.contract.rulers,current.contract.rulers):null;
  const contract=oldToCur?{...native.contract,rulers:current.contract.rulers}:native.contract;
  const nativeRulers=new Set((native.contract.rulers||[]).map(r=>r.id));
  const call=async(op,items)=>{
   if(op==='standard_riven')return (policy||native).call(op,items);
   if(op==='describe'&&current){
    const preferred=await current.call(op,items);
    const missing=[];
    for(let i=0;i<preferred.length;i++)if(preferred[i]?.candidate===null)missing.push(i);
    if(!missing.length)return preferred;
    const fallback=await native.call(op,missing.map(i=>items[i]));
    const merged=preferred.slice();
    for(let i=0;i<missing.length;i++){
     if(fallback[i]?.candidate!==null){
      const row=fallback[i];
      merged[missing[i]]=oldToCur&&typeof row.admit==='string'?{...row,admit:remapAdmitBits(row.admit,oldToCur)}:row;
     }
    }
    return merged;
   }
   if(op==='render'&&oldToCur){
    const curIdx=[],natIdx=[];
    for(let i=0;i<items.length;i++)(nativeRulers.has(items[i]?.benchmark)?natIdx:curIdx).push(i);
    if(!curIdx.length)return native.call(op,items);
    if(!natIdx.length)return current.call(op,items);
    const [natOut,curOut]=await Promise.all([
     native.call(op,natIdx.map(i=>items[i])),
     current.call(op,curIdx.map(i=>items[i])),
    ]);
    const merged=new Array(items.length);
    for(let i=0;i<natIdx.length;i++)merged[natIdx[i]]=natOut[i];
    for(let i=0;i<curIdx.length;i++)merged[curIdx[i]]=curOut[i];
    return merged;
   }
   return native.call(op,items);
  };
  const close=async()=>{
   const ops=[native,policy,current!==policy?current:null].filter(Boolean);
   await Promise.all(ops.map(op=>op.close()));
  };
  return {...native,contract,policyAdapter:policy?.adapter,describeAdapter:current?.adapter,
   get healthy(){return native.healthy&&(!policy||policy.healthy)&&(!current||current.healthy);},
   call,close};
 }catch(error){
  const ops=[native,policy,current!==policy?current:null].filter(Boolean);
  await Promise.all(ops.map(op=>op.close()));throw error;
 }
}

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
  const call=async(op,items)=>{
   if(op==='standard_riven')return (policy||native).call(op,items);
   if(op==='describe'&&current){
    const preferred=await current.call(op,items);
    const missing=[];
    for(let i=0;i<preferred.length;i++)if(preferred[i]?.candidate===null)missing.push(i);
    if(!missing.length)return preferred;
    const fallback=await native.call(op,missing.map(i=>items[i]));
    const merged=preferred.slice();
    for(let i=0;i<missing.length;i++)if(fallback[i]?.candidate!==null)merged[missing[i]]=fallback[i];
    return merged;
   }
   return native.call(op,items);
  };
  const close=async()=>{
   const ops=[native,policy,current!==policy?current:null].filter(Boolean);
   await Promise.all(ops.map(op=>op.close()));
  };
  return {...native,policyAdapter:policy?.adapter,describeAdapter:current?.adapter,
   get healthy(){return native.healthy&&(!policy||policy.healthy)&&(!current||current.healthy);},
   call,close};
 }catch(error){
  const ops=[native,policy,current!==policy?current:null].filter(Boolean);
  await Promise.all(ops.map(op=>op.close()));throw error;
 }
}

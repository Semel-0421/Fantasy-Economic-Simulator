// Historical runner only. The desktop build replaces this entire module.
;(()=>{
const send=new Worker('engine43.js',{type:'module'})
const jobs=new Map()
let serial=0
const rpc=(op,arg)=>new Promise((resolve,reject)=>{const id=++serial;jobs.set(id,{resolve,reject});send.postMessage({id,op,arg})})
send.onmessage=({data:{id,value,error}})=>{const j=jobs.get(id);jobs.delete(id);error?j.reject(Error(error)):j.resolve(value)}
send.onerror=e=>{for(const j of jobs.values())j.reject(Error(e.message));jobs.clear();toast43('엔진 연결 오류 · '+e.message)}
const store43=async(value)=>{
 const db=await new Promise((resolve,reject)=>{const r=indexedDB.open('fes-live44',1);r.onupgradeneeded=()=>r.result.createObjectStore('saves');r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error)})
 return new Promise((resolve,reject)=>{
  const tx=db.transaction('saves',value?'readwrite':'readonly'),os=tx.objectStore('saves')
  const req=value?os.put(value,'manual'):os.get('manual')
  tx.oncomplete=()=>{db.close();resolve(req.result)}
  tx.onabort=()=>{db.close();reject(tx.error)}
 })
}
window.gamePort={
 available:true, rpc, read:()=>store43(),
 async save(metadata){
  const record={...metadata,bytes:await rpc('save')}
  await store43(record)
  return record
 },
 start:(id,seed,record)=>rpc('start',{seed,id,bytes:record?.bytes??null})
}
})()

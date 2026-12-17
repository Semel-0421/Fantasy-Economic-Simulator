const fs=require('node:fs'),assert=require('node:assert/strict'),path=require('node:path')
const source=path.resolve(__dirname,'../ux-v24/goal5')
function rate(prior,half=5){
 if(!Number.isInteger(prior)||prior<0||!Number.isFinite(half)||half<=0)throw RangeError()
 return .1+.1*2**(-prior/half)
}
function estimate(events,half=5){
 const screens=new Map(),times={legacy:0,curveOnly:0,read:0,input:0}
 let prev
 for(const event of events){
  const first=event.k!==prev
  if(!screens.has(event.k))screens.set(event.k,{visits:0,words:new Map(),read:0,input:0})
  const s=screens.get(event.k)
  if(prev!==undefined){
   const seconds=event.kind==='key'?.5:event.kind==='field'?1.5:.8
   times.input+=seconds
   screens.get(prev).input+=seconds
  }
  if(first)s.visits++
  const next=new Map()
  for(const word of event.words){
   if(!next.has(word))next.set(word,[])
   const copies=next.get(word)
   const prior=s.words.get(word)?.[copies.length]??0
   if(first||!prior){
    times.legacy+=s.visits>=10?.1:.2
    times.curveOnly+=rate(s.visits-1,half)
    const cost=rate(prior,half)
    times.read+=cost
    s.read+=cost
    copies.push(prior+1)
   }else copies.push(prior)
  }
  s.words=next
  prev=event.k
 }
 return {...times,total:times.read+times.input,screens}
}
module.exports={rate,estimate}
if(require.main===module){
 const rows=[],screens=[]
 for(const mode of ['keys','mixed']){
  const reference=require(path.join(source,mode,'compare.json')).sessions
  for(let i=0;i<15;i++){
   const run=i+(mode==='mixed'?15:0)
   const events=require(path.join(source,'run'+run+'.json'))
   assert.equal(events.at(-1).week-events[0].week,260)
   const t=estimate(events)
   assert(Math.abs(reference[i].dwell-t.legacy-t.input)<.01)
   rows.push({mode,goal:reference[i].role,run,old:reference[i].dwell,curve:t.curveOnly+t.input,new:t.total,fast:estimate(events,3).total,slow:estimate(events,10).total})
   for(const [key,s] of t.screens)screens.push([mode,run,reference[i].role,key,s.visits,s.read.toFixed(2),s.input.toFixed(2)])
  }
 }
 const csv=(name,data)=>fs.writeFileSync(path.join(__dirname,name+'.csv'),'\uFEFF'+data.map(r=>r.join(',')).join('\n'))
 csv('screens',[['입력','기록','목표','화면','방문','독해 초','입력 초'],...screens])
 const summary=[]
 for(const mode of ['keys','mixed','all']){
  const subset=rows.filter(r=>mode==='all'||r.mode===mode)
  for(const goal of [...new Set(subset.map(r=>r.goal)),'전체']){
   const group=subset.filter(r=>goal==='전체'||r.goal===goal)
   const values=['old','curve','new','fast','slow'].map(k=>(group.reduce((sum,r)=>sum+r[k],0)/60/group.length).toFixed(2))
   summary.push([mode,goal,group.length,...values])
  }
 }
 csv('comparison',[['입력','목표','횟수','기존 분','화면 곡선만 분','문구별 기본 분','빠른 학습 분','느린 학습 분'],...summary])
 console.log(summary.slice(-6))
}

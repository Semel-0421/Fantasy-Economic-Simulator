const fs=require('node:fs'),assert=require('node:assert/strict')
const {estimate}=require('../ux-v39/learning.cjs')
const read=file=>fs.readFileSync(file,'utf8')
const round=n=>Number(n.toFixed(2))
function audit(path){
 const rows=read(path+'/events.ndjson').trim().split(/\r?\n/).map(x=>JSON.parse(x))
 const end=rows.at(-1), steps=rows.slice(0,-1)
 const live=rows.filter(e=>Number.isInteger(e.week))
 const turns=[...new Set(live.map(e=>e.week))]
 assert.equal(rows[0].k,'start')
 assert.equal(rows.filter(e=>e.kind==='end').length,1)
 assert.equal(end.kind,'end')
 assert.equal(end.week,546)
 assert.deepEqual(turns,Array.from({length:521},(_,i)=>26+i))
 assert.ok(live.every((e,i)=>!i||e.week>=live[i-1].week))
 assert.ok(live.every(r=>r.words.join(' ').includes((1+Math.floor(r.week/52))+'년차 '+(r.week%52+1)+'주')))
 const times=estimate(rows.map((r,i)=>({...r,kind:i?rows[i-1].kind:'start'})))
 const screens=[...times.screens].map(([screen,s])=>({screen,visits:s.visits,inputs:steps.filter(e=>e.k===screen).length,minutes:round((s.read+s.input)/60)}))
 const shop=screens.find(s=>s.screen==='shop')
 const scores=[...read(path+'/score.ko.md').matchAll(/(\d+(?:\.\d+)?)\s*\/\s*10/g)].map(m=>+m[1])
 assert.equal(scores.length,8)
 assert.ok(scores.every(s=>s>=0&&s<=10))
 const actions={},kinds={}
 const page=(e,i)=>rows[i+1]?.k===e.k&&e.k==='shop'&&['다음','이전','PageUp','PageDown'].includes(e.action.trim())
 for(const e of steps){
  const a=e.action.trim().replace(/\s+/g,' ')
  actions[a]=(actions[a]||0)+1
  kinds[e.kind]=(kinds[e.kind]||0)+1
 }
 const paging=steps.filter(page).length
 const yearly=Array.from({length:10},(_,i)=>{
  const y=steps.filter(e=>e.week>=26+i*52&&e.week<78+i*52)
  return {year:i+1,inputs:y.length,shopPages:steps.filter((e,j)=>e.week>=26+i*52&&e.week<78+i*52&&page(e,j)).length}
 })
 const direct=steps.filter(e=>e.action.trim()==='다음 주'||e.kind==='key'&&e.action.toLowerCase()==='n').length
 const transitions=steps.filter((e,i)=>rows[i+1].week>e.week&&Number.isInteger(e.week)).length
 assert.equal(transitions,520)
 return {path,direct,transitions,weeks:turns.length-1,errors:JSON.parse(read(path+'/errors.json')),inputs:steps.length,kinds,read:times.read/60,input:times.input/60,total:times.total/60,scores,score:scores.reduce((a,b)=>a+b),paging,visits:shop?.visits||0,perVisit:shop?paging/shop.visits:null,screens,yearly,common:Object.entries(actions).sort((a,b)=>b[1]-a[1]).slice(0,24),opening:live[0].words.slice(0,15),closing:end.words.slice(0,16)}
}
const old=audit('../blind-v43/A'), ref=JSON.parse(read('../ux-v43/analysis.json'))
for(const key of ['score','inputs','total','input','read','weeks'])assert.equal(round(old[key]),ref[key])
assert.deepEqual(old.screens,ref.screens)
assert.equal(old.paging,469)
if(process.argv.includes('--baseline')){console.log(old.inputs,old.total,old.score,old.paging);process.exit()}
const runs=['A','B','C'].map(audit)
const mean=ns=>ns.reduce((a,b)=>a+b,0)/ns.length
const observations=read('C/events.ndjson').trim().split(/\r?\n/).map(line=>JSON.parse(line)).filter(e=>e.action==='다음 주')
const samples=['곡물 (하급)','곡물 (중급)','채소·과일 (중급)'].map(name=>{
 const data=observations.map(e=>e.words.join(' ').split(name+' 상점 재고 ')[1].split(' '))
 const price=data.map(r=>Number(r[3].replaceAll(',','')))
 assert.equal(data.length,520)
 return {name,weeks:data.length,outOfStock:data.filter(r=>r[0]==='0개').length,low:Math.min(...price),high:Math.max(...price)}
})
const comparison={}
for(const key of ['inputs','read','input','total','score','paging','visits','perVisit']){
 const series=runs.map(r=>r[key]),avg=mean(series.filter(n=>n!==null))
 comparison[key]=[old[key],...series,avg,avg-old[key],100*(avg/old[key]-1)].map(n=>n===null?null:round(n))
}
const scores=old.scores.map((s,i)=>[s,...runs.map(r=>r.scores[i]),round(mean(runs.map(r=>r.scores[i])))])
const all=[old,...runs]
const csv=['run,screen,visits,inputs,minutes',...all.flatMap(r=>r.screens.map(s=>[r.path,s.screen,s.visits,s.inputs,s.minutes].join(',')))]
fs.writeFileSync('screens.csv',csv.join('\n')+'\n')
fs.writeFileSync('comparison.json',JSON.stringify({comparison,scores,old,runs,samples},null,2))
console.table(comparison);console.table(scores)

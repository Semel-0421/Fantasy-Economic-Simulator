const assert=require('node:assert/strict')
const fs=require('node:fs')
const vm=require('node:vm')

const source=fs.readFileSync(__dirname+'/insights.js','utf8')
const sandbox={createInsights:null}
vm.runInNewContext(source+';this.createInsights=createInsights',sandbox)
const stage={innerHTML:''}
const buttons=(id,title,disabled=false)=>`<button id="${id}" ${disabled?'disabled':''}>${title}</button>`
const node={id:0,continent:'대륙'}
const trades=[51,52,53].map((orderWeek,i)=>({orderWeek,from:0,side:i?'sell':'buy',total:i?'9007199254740993':'9007199254740995',fills:[]}))
const v={insights:{reports:[],news:[],economy:[],history:[],routes:[]},atlas:{nodes:[node]},ledger:trades,journey:{active:false},node:0}
const api=sandbox.createInsights({stage,button:buttons,byId:id=>({setAttribute(){},focus(){},disabled:false}),safe:String,number:x=>String(x),label:r=>r.name,trips:{site:(_,id)=> '정착지 '+id},atlas:{place:n=>n.replace('',''),area:(_,i)=>'대륙 '+i}})
for(const [tab,expected] of [[0,['51주차','52주차']],[1,['1년 12월','2년 1월']],[2,['1년','2년']]]){
  api.reset(); api.click({closest:()=>({id:'reportTab'+tab})}); api.render(v)
  for(const text of expected)assert(stage.innerHTML.includes(text),`${tab}: ${text}`)
  assert(stage.innerHTML.includes('9007199254740995'))
}
v.ledger=[]
api.reset();api.render(v)
assert(stage.innerHTML.includes('아직 열람할 수 있는 기록이 없습니다.'))
v.insights.reports=Array.from({length:11},(_,i)=>({group:i,year:1,quarter:0,cash:'9007199254740993',loans:'0',bonds:'0'}))
api.reset();api.click({closest:()=>({id:'reportTab6'})});api.render(v)
assert.equal((stage.innerHTML.match(/기업 #/g)||[]).length,5)
api.click({closest:()=>({id:'reportNext'})});api.render(v)
assert(stage.innerHTML.includes('기업 #9'))
api.click({closest:()=>({id:'reportNext'})});api.render(v)
assert(stage.innerHTML.includes('기업 #10'))
const show=tab=>{
  api.click({closest:()=>({id:'reportTab'+tab})})
  api.render(v)
  return stage.innerHTML
}
v.ledger=[
  {receipt:4,orderWeek:3,from:0,side:'buy',name:'취소품',total:'888',fills:[{price:777}]},
  {action:'cancelPurchase',cancelledReceipt:4},
  {receipt:5,orderWeek:3,from:0,side:'buy',name:'보리',total:'133',fills:[{price:125}]}
]
assert.match(show(0),/1건.*매입 지출 133/)
assert.doesNotMatch(show(3),/취소품|777/)
assert.match(stage.innerHTML,/단가 125/)
const nodes=v.atlas.nodes
v.atlas.nodes=[{id:0,continent:3}]
assert.match(show(0),/대륙 3/)
assert.match(show(3),/대륙 3/)
v.atlas.nodes=nodes
v.goods=[{good:1,name:'보리'}]
v.knownQuotes=[
  {node:0,currency:0,weeksAgo:0,prices:[{good:1,price:119}]},
  {node:8,currency:1,weeksAgo:3,prices:[{good:1,price:149},{good:9,price:99}]}
]
assert.match(show(4),/보리.*정착지 0.*실시간.*119 코인/)
assert.match(stage.innerHTML,/정착지 8.*3주 전.*149 코인.*상품 #9/)
assert.doesNotMatch(stage.innerHTML,/125|777/)
api.market(8)
api.render(v)
assert.match(stage.innerHTML,/149 코인/)
assert.doesNotMatch(stage.innerHTML,/119 코인/)
v.journey.active=true
v.goods=[]
v.knownQuotes[0].weeksAgo=1
assert.match(show(4),/정착지 0.*1주 전.*119 코인/)
assert.doesNotMatch(stage.innerHTML,/실시간/)
v.knownQuotes=[]
assert.match(show(4),/아직 열람할 수 있는 기록이 없습니다/)
console.log('reports: period boundaries, exact totals, cancellations, live and remembered quotes, empty states and paging passed')

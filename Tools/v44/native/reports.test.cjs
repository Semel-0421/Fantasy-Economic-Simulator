const assert=require('node:assert/strict')
const fs=require('node:fs')
const vm=require('node:vm')

const source=fs.readFileSync(__dirname+'/insights.js','utf8')
const sandbox={createInsights:null,window:{}}
vm.runInNewContext(fs.readFileSync(__dirname+'/money.js','utf8'),sandbox)
vm.runInNewContext(fs.readFileSync(__dirname+'/journey.js','utf8'),sandbox)
vm.runInNewContext(source+';this.createInsights=createInsights',sandbox)
const stage={innerHTML:''}
const fields=new Map()
const byId=id=>{
  if(!fields.has(id))fields.set(id,{setAttribute(){},focus(){},disabled:false})
  return fields.get(id)
}
const buttons=(id,title,disabled=false)=>`<button id="${id}" ${disabled?'disabled':''}>${title}</button>`
const node={id:0,continent:'대륙'}
const trades=[51,52,53].map((orderWeek,i)=>({orderWeek,from:0,side:i?'sell':'buy',total:i?'9007199254740993':'9007199254740995',fills:[]}))
const v={insights:{reports:[],news:[],economy:[],history:[],routes:[]},atlas:{nodes:[node]},ledger:trades,journey:{active:false},node:0}
const api=sandbox.createInsights({stage,button:buttons,byId,safe:String,number:x=>String(x),label:r=>r.name,trips:{site:(_,id)=> '정착지 '+id},atlas:{place:n=>n.replace('',''),area:(level,i)=>(level===1?'국가 ':'대륙 ')+i}})
api.click({closest:()=>({id:'reportTab7'})})
for(const [kind,title] of Object.entries({
  Debasement:'주화 순도 인하',RecoinageStarted:'주화 재주조 시작',RecoinageCompleted:'주화 재주조 완료',
  StandardCoinChanged:'표준 주화 변경',EmergencyStarted:'비상사태 선포',EmergencyEnded:'비상사태 종료'
})){
  const news=[{kind,week:53,paper:'Gazette',continent:0,tone:'neutral'}]
  api.render({...v,insights:{...v.insights,news}})
  assert(stage.innerHTML.includes(title),kind)
}
for(const [kind,ko,en] of [
  ['NodeFinished','연구를 마쳤습니다','Research completed'],
  ['PatentKept','특허를 독점합니다','Patent holder keeps exclusive use'],
  ['RightSold','사용권을 판매합니다','Patent holder offers licenses'],
  ['EraEntered','새 시대에 접어들었습니다','A new era begins']
]){
  const news=[0,1].map(nation=>({kind,nation,week:53,paper:'Gazette',continent:0,tone:'neutral'}))
  const state={...v,bankHere:{nation:0},insights:{...v.insights,news}}
  api.render(state)
  assert.match(stage.innerHTML,new RegExp('국내 · 국가 0.*'+ko+'.*국외 · 국가 1.*'+ko,'s'),kind)
  sandbox.window.english=true
  api.render(state)
  assert.match(stage.innerHTML,new RegExp('Domestic · 국가 0.*'+en+'.*Abroad · 국가 1.*'+en,'s'),kind)
  sandbox.window.english=false
  api.render({...state,bankHere:{nation:-1}})
  assert.doesNotMatch(stage.innerHTML,/국내 ·|국외 ·|특허권 매각|대상 #/,kind)
}
for(const [tab,expected] of [[0,['51주차','52주차']],[1,['1년 12월','2년 1월']],[2,['1년','2년']]]){
  api.reset(); api.click({closest:()=>({id:'reportTab'+tab})}); api.render(v)
  for(const text of expected)assert(stage.innerHTML.includes(text),`${tab}: ${text}`)
  assert(stage.innerHTML.includes('90,071,992,547,409 골드 95 실버'))
}
const road={...v,onTheRoad:true,week:53,ledger:[{from:0,side:'buy',orderWeek:53,name:'Last town sale',fills:[{price:100}]}],
  knownQuotes:[{node:0,weeksAgo:2,prices:[{good:0,price:100}]}]}
api.reset(); api.click({closest:()=>({id:'reportTab3'})}); api.render(road)
assert.doesNotMatch(stage.innerHTML,/Last town sale/,'origin trades are no longer local on a bare tile')
api.click({closest:()=>({id:'reportTab4'})}); api.render(road)
assert.match(stage.innerHTML,/여행 중에는 마지막으로 확인한 시세만 표시됩니다/)
assert.match(stage.innerHTML,/2주 전/)
assert.doesNotMatch(stage.innerHTML,/실시간/)
v.insights.economy=[{group:1,region:'대륙',year:1,quarter:1,metric:'인구 가중 모형 고용률(만분율)',amount:'7500'},
  {group:1,region:'대륙',year:1,quarter:1,metric:'관측 임금 지급액(주화)',amount:'5030'},
  {group:1,region:'대륙',year:1,quarter:1,metric:'관측 임금 미지급 발생액(주화)',amount:'-120'}]
api.reset(); api.click({closest:()=>({id:'reportTab5'})}); api.render(v)
assert.match(stage.innerHTML,/인구 가중 모형 고용률\(만분율\)<\/span><span>7500/)
assert.match(stage.innerHTML,/관측 임금 지급액<\/span><span>50 골드 30 실버/)
assert.match(stage.innerHTML,/관측 임금 미지급 발생액<\/span><span>-1 골드 20 실버/)
v.money={cash:'5030',continent:0,nations:[{nation:0,solith:'27',argen:'38',bullionTarget:'5030',minted:'0'}]}
api.render(v)
assert.match(stage.innerHTML,/솔리스 27 · 아르젠 38<\/span><span>목표 50 골드 30 실버/)
delete v.money
api.showMacro([{kind:'world',name:null,releases:[{year:3,quarter:0,release_week:158,lines:[
  {key:'gdp',unit:'coins',value:'9007199254740993'},
  {key:'loan_real',unit:'permille',value:'-91'},
  {key:'velocity',unit:'ratio_q16',value:'81920'},
  {key:'dln_money',unit:'ratio_q16',value:'-1024'},
  {key:'unpriced_input_units',unit:'units',value:'6250'},
  {key:'retained_and_margin',unit:'coins',value:'-15073806'},
  {key:'product_subsidy',unit:'coins',value:'84'},
  {key:'road_toll',unit:'coins',value:'17'},
  {key:'company_tax',unit:'coins',value:'3'}
]}]}])
api.render(v)
assert.match(stage.innerHTML,/3년 연간/)
assert.match(stage.innerHTML,/159주차 공표/)
assert.match(stage.innerHTML,/GDP\(생산 측\)<\/span><span><bdi>90,071,992,547,409 골드<\/bdi> <bdi>93 실버<\/bdi><\/span>/)
assert.match(stage.innerHTML,/실질 대출 금리<\/span><span>-9.1%/)
assert.match(stage.innerHTML,/유통 속도<\/span><span>1.25/)
assert.match(stage.innerHTML,/M1 로그 변화<\/span><span>-0.015625/)
assert.match(stage.innerHTML,/참고 · 가격 없는 투입 수량\(개\)<\/span><span>6250/)
assert.doesNotMatch(stage.innerHTML,/디플레이터|관측 임금 지급액/)
api.click({closest:()=>({id:'reportNext'})});api.render(v)
assert.match(stage.innerHTML,/유보 이익과 유통 마진 \(잔차\).*참고 · 생산 보조금.*참고 · 도로 통행료.*참고 · 법인세/s)
sandbox.window.english=true
api.render(v)
assert.match(stage.innerHTML,/Retained earnings and trade margins \(balancing item\).*Memo · Production subsidy.*Memo · Road tolls.*Memo · Company tax/s)
sandbox.window.english=false
const calendar=[
  {year:1,quarter:1,release_week:15,status:'NoFigures'},
  {year:1,quarter:2,release_week:28,status:'Compiling'},
  {year:1,quarter:3,release_week:41,status:'Running'},
  {year:1,quarter:0,release_week:54,status:'Running'}
]
api.showMacro([{kind:'world',name:null,releases:[],calendar}])
api.render(v)
assert.match(stage.innerHTML,/공표할 자료가 없습니다\./)
assert.doesNotMatch(stage.innerHTML,/공표 예정/)
sandbox.window.english=true
api.render(v)
assert.match(stage.innerHTML,/No figures available/)
assert.doesNotMatch(stage.innerHTML,/Scheduled release/)
for(const [index,expected] of [
  [1,/Figures are being compiled.*Scheduled release: week 29/],
  [2,/Period still in progress.*Scheduled release: week 42/],
  [3,/Period still in progress.*Scheduled release: week 55/]
]){
  const period=byId('macroPeriod')
  period.value=String(index)
  period.onchange()
  assert.match(stage.innerHTML,expected)
  assert.doesNotMatch(stage.innerHTML,/GDP|No reports have been published/)
}
sandbox.window.english=false
api.showMacro([])
api.render(v)
assert.match(stage.innerHTML,/공표된 보고서가 없습니다\./)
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
assert.match(show(0),/1건.*매입 지출 1 골드 33 실버/)
assert.doesNotMatch(show(3),/취소품|7 골드 77 실버/)
assert.match(stage.innerHTML,/단가 1 골드 25 실버/)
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
assert.match(show(4),/보리.*정착지 0.*실시간.*1 골드 19 실버/)
assert.match(stage.innerHTML,/정착지 8.*3주 전.*1 골드 49 실버.*상품 #9/)
assert.doesNotMatch(stage.innerHTML,/1 골드 25 실버|7 골드 77 실버/)
// Leave an open publication through the map, then open a destination's prices.
api.showMacro([],true)
api.market(8)
api.render(v)
assert.match(stage.innerHTML,/1 골드 49 실버/)
assert.doesNotMatch(stage.innerHTML,/1 골드 19 실버/)
assert.equal(api.click({closest:()=>({id:'statistics'})}),false,'the desk must fetch a fresh release')
api.showMacro([],true)
api.click({closest:()=>({id:'closeMacroReports'})})
api.render(v)
assert.match(stage.innerHTML,/정착지 8 시세/)
assert.doesNotMatch(stage.innerHTML,/1 골드 19 실버/)
v.journey.active=true
v.goods=[]
v.knownQuotes[0].weeksAgo=1
assert.match(show(4),/정착지 0.*1주 전.*1 골드 19 실버/)
assert.doesNotMatch(stage.innerHTML,/실시간/)
v.knownQuotes=[]
assert.match(show(4),/아직 열람할 수 있는 기록이 없습니다/)
console.log('reports: period boundaries, exact totals, macro publication calendar, cancellations, live and remembered quotes, empty states and paging passed')
const queries=[]
const reader=sandbox.createInsights({stage,button:buttons,byId,safe:String,number:String,label:r=>r.name,
  trips:{},atlas:{place:String,area:(level,id)=>(level?'Nation ':'Continent ')+id},
  openReports:args=>queries.push(args)})
const press=id=>reader.click({closest:()=>({id})})
press('reportTab7')
assert.equal(queries.at(-1).section,'news')
reader.showMacro({kind:'news',rows:[{kind:'Debasement',week:53,paper:'Gazette',continent:0,nation:2,tone:'neutral'},
  {kind:'StandardCoinChanged',week:53,paper:'Gazette',continent:0,nation:2,tone:'neutral'}]},{section:'news'})
reader.render({...v,bankHere:{nation:0}})
assert.match(stage.innerHTML,/국외 · Nation 2.*주화 순도 인하.*Continent 0.*표준 주화 변경/s)
press('reportTab6')
reader.render(v)
assert.match(stage.innerHTML,/id="filing-0-1-0"/)
press('filing-0-1-0')
assert.deepEqual({...queries.at(-1)},{section:'filing',group:0,year:1,quarter:0})

const local={kind:'world',key:'world',releases:[{year:2,quarter:0,lines:[]}],
  scopes:[{kind:'world',key:'world'},{kind:'region',key:'region:42',name:'Far coast',parent:'Overseas'}]}
reader.showMacro([local],{})
reader.render(v)
assert.match(stage.innerHTML,/Far coast.*Overseas/)
byId('macroScope').value='1'
byId('macroScope').onchange()
assert.equal(queries.at(-1).scope,'region:42')
reader.showMacro({kind:'scope',report:{kind:'region',key:'region:42',name:'Far coast',
  releases:[{year:3,quarter:0,lines:[]}],calendar:[{year:2,quarter:0,status:'Compiling',release_week:92}]}},queries.at(-1))
reader.render(v)
assert.match(stage.innerHTML,/2년 연간.*공표 자료를 집계하고 있습니다/s)
assert.match(stage.innerHTML,/93주차 공표 예정/)

const {test}=require('node:test')
const assert=require('node:assert/strict')
const fs=require('node:fs'),vm=require('node:vm')

function setup(overrides={}){
  let offers=[]
  const listing={html(rows){offers=rows;return rows.map(r=>r.city).join('')},chosen(){return offers[0]},bind(){},reset(){}}
  const createJourney=vm.runInNewContext(fs.readFileSync(require.resolve('./journey.js'),'utf8')+'\ncreateJourney',{
    window:{v44Money:require('./money.js')},createListing:()=>listing
  })
  const stage={querySelector:()=>({})}
  const trips=createJourney({stage,atlas:{place:String},button:(id,text)=>'<button id="'+id+'">'+text+'</button>',
    icon:()=>'',label:r=>String(r.good),number:String,byId:()=>({focus(){}}),...overrides})
  return {trips,stage}
}

test('request status comes from the engine board while the retained node still points at town',()=>{
  const {trips,stage}=setup()
  const request={id:5,city:'Old Market',node:2,turnsAway:1,reward:10,deadline:9,good:1}
  const view={node:0,week:5,journey:{active:false},atlas:{routes:[]},goods:[],
    board:{onTheRoad:true,requests:[],lot:null}}
  trips.board(view)
  assert.match(stage.innerHTML,/이동 중에는 수락할 수 없습니다/)
  assert.doesNotMatch(stage.innerHTML,/previewTake/)
  trips.board({...view,holdings:{cart:[{good:1,qty:'3'}]},board:{...view.board,lot:{...request,qty:2,bond:2,barred:"2",eligible:"1"}}})
  assert.match(stage.innerHTML,/진행 중인 계약/)
  assert.match(stage.innerHTML,/Old Market/)
  assert.match(stage.innerHTML,/수레 보유량 · 3/)
  assert.match(stage.innerHTML,/납품 가능 · 1/)
  assert.match(stage.innerHTML,/납품 제외 · 2/)
  assert.match(stage.innerHTML,/의뢰가 올라온 장터/)
})

test('request terms keep the goods icon and distinguish building sites from towns',()=>{
  const {trips,stage}=setup({goodsIcon:r=>`<img alt="item ${r.good}">`})
  for(const [posterKind,poster] of ['시설','정착지','건설 현장','미확인'].entries()){
    const request={id:5,city:'Ashford',node:0,turnsAway:0,reward:10,deadline:9,good:1,minGrade:1,posterKind}
    trips.board({node:0,week:5,atlas:{routes:[]},board:{onTheRoad:false,requests:[request]}})
    assert.match(stage.innerHTML,/<h3><img alt="item 1">1 · 의뢰 5<\/h3>/)
    assert.ok(stage.innerHTML.includes(`<dt>의뢰인</dt><dd>${poster}</dd>`),poster)
  }
})

test('the board reads locked orders on the road and a guild filter can select guild zero',()=>{
  const {trips,stage}=setup()
  const local={id:1,city:'Nearby',node:0,turnsAway:1,reward:10,deadline:9,good:1,guild:1}
  const locked={...local,id:2,city:'Far Market',guild:0,turnsAway:6,refusal:'The request is too far away.'}
  const view={node:0,week:5,atlas:{routes:[]},board:{onTheRoad:false,requests:[local],elsewhere:[locked]}}
  trips.board(view)
  assert.match(stage.innerHTML,/NearbyFar Market/)
  assert.match(stage.innerHTML,/previewTake/)
  trips.reset(0)
  trips.board(view)
  assert.match(stage.innerHTML,/boardClearGuild/)
  assert.match(stage.innerHTML,/Far Market.*6주.*너무 멉니다/s)
  assert.doesNotMatch(stage.innerHTML,/Nearby|previewTake/)
  assert.equal(trips.payload(),null)
  trips.reset()
  trips.board({...view,board:{...view.board,onTheRoad:true}})
  assert.match(stage.innerHTML,/NearbyFar Market/)
  assert.match(stage.innerHTML,/이동 중에는 수락할 수 없습니다/)
  assert.doesNotMatch(stage.innerHTML,/previewTake/)
  assert.equal(trips.payload(),null)
  trips.board({...view,board:{onTheRoad:true,requests:[],elsewhere:[{...locked,turnsAway:-1,refusal:'No way leads to the request.'}]}})
  assert.match(stage.innerHTML,/Far Market.*이동 중에는 수락할 수 없습니다/s)
  assert.doesNotMatch(stage.innerHTML,/-1주|previewTake/)
  assert.equal(trips.payload(),null)
})

test('an itinerary announces arrival once and keeps the destination and contract result',()=>{
  const {trips}=setup()
  const v={atlas:{nodes:[{id:1,name:'Ashford'}]}}
  const row={action:'advance',closedLot:7,events:[{kind:'arrival',week:28,destination:1}]}
  assert.equal(trips.summary(v,{action:'advance'}),'한 주 경과')
  assert.equal(trips.summary(v,row),'도착 · Ashford · 계약 종료 #7')
  assert.equal(trips.summary(v,row,true),'Ashford · 계약 종료 #7')
  v.ledger=[row,{...row,action:'walkTiles'}]
  assert.equal(trips.visited(v,1,0),false)
  assert.equal(trips.visited(v,1,1),true)
  assert.equal(trips.visited(v,0),false)
})

test('weekly walking shows the engine allowance and the projected remainder',()=>{
  const {trips}=setup()
  assert.match(trips.walkStatus({leftPermille:742,queuedSteps:[],queuedLeftPermille:742}),/남은 시간 74\.2%/)
  const queued=trips.walkStatus({leftPermille:742,queuedSteps:[18,7],queuedLeftPermille:0})
  assert.match(queued,/대기 중인 도보 이동 · 18 → 7/)
  assert.match(queued,/대기 이동 후 남은 시간 0%/)
})

test('overland totals include insurance and tolls only in the currency charged',()=>{
  const {trips}=setup({atlas:{wallet:(_,i)=>['A','B'][i]}})
  const row={baseFee:'125',carriage:'50',guards:'20',insurance:'9',currency:0,
    tolls:[{currency:0,coins:'10'},{currency:1,coins:'35'}]}
  const bill=trips.charges({},row)
  assert.equal(bill.fare,204n)
  assert.equal(bill.paid,'A 2 골드 14 실버 / B 35 실버')
  assert.equal(bill.tolls,'A 10 실버 / B 35 실버')
  assert.equal(trips.charges({},{...row,insurance:undefined,tolls:[]}).paid,'A 1 골드 95 실버')
  const named={...row,makers:'17',insurer:0}
  assert.equal(trips.charges({},named).fare,221n)
  assert.equal(trips.charges({},named).paid,'A 2 골드 31 실버 / B 35 실버')
  assert.match(trips.makerFees(named),/생산자 몫 17 실버.*길드 #0/s)
  assert.equal(trips.chance(1),'0.002%')
  assert.equal(trips.chance(0),'0%')
})

test('an overlapping route offers both fares and blocks only the refused mode',()=>{
  const {trips}=setup({atlas:{wallet:()=> 'A',place:String},
    button:(id,text,no)=>'<button id="'+id+'"'+(no?' disabled':'')+'>'+text+'</button>'})
  const v={node:0,atlas:{nodes:[{id:0,name:'Port'},{id:1,name:'Bay'}]},journey:{wallets:['300']}}
  const land={way:'land',to:1,arrivalWeek:2,baseWeeks:1,weeks:1,fee:23,passage:0,guards:0,insurance:0,feeCurrency:0,toll:0,tollCurrency:0,affordable:true}
  const water={...land,way:'water',weeks:2,baseWeeks:2,arrivalWeek:3,passage:41,refusal:{code:'no_licence'}}
  const html=trips.compare(v,[land,water])
  assert.match(html,/육로[\s\S]*1주[\s\S]*23 실버[\s\S]*id="travel-land">/)
  assert.match(html,/해로[\s\S]*2주[\s\S]*41 실버[\s\S]*교역 면허[\s\S]*id="travel-water" disabled/)
})

test('walk quotes preserve the destination on repricing and separate currencies',()=>{
  const fields={walkTile:{},walkPreview:{},walkTiles:{}}
  const maps=[]
  const {trips}=setup({byId:id=>fields[id],atlas:{
    wallet:(_,i)=>['A','B'][i],tileName:id=>id===19?'Ashford':'숲',
    drawWalk:(_,path)=>maps.push([...path])
  }})
  const view={journey:{place:{tile:9}}}
  let dialog
  const confirm=(heading,body)=>{dialog=body}
  const route={tile:19,way:[14,19],timePermille:625,leftPermille:0,danger:8192,baseFee:'125',carriage:'50',
    guards:'20',makers:'17',currency:0,tolls:[{currency:0,coins:'10'},{currency:1,coins:'35'}]}
  const other={...route,tile:15,way:[15],tolls:[],danger:1,leftPermille:375}
  const order={tile:19,guards:true,available:[other,route]}
  trips.walk(view,order,confirm)
  assert.equal(fields.walkTile.value,'1')
  assert.match(dialog,/타일 19 · Ashford/)
  assert.match(dialog,/주간 마감 전/)
  assert.deepEqual(maps,[[9,14,19]])
  const output=fields.walkPreview.innerHTML
  assert.match(output,/9 → 14 → 19/)
  assert.match(output,/62\.5%.*0%.*12\.5%/s)
  assert.match(output,/생산자 몫.*17 실버.*지불 합계.*A 2 골드 22 실버.*B 35 실버/s)
  assert.doesNotMatch(output,/2 골드 57 실버/)
  fields.walkTile.value='0'
  fields.walkTile.onchange()
  assert.equal(order.tile,15)
  assert.match(fields.walkPreview.innerHTML,/37\.5%.*0\.002%/s)
  assert.deepEqual(maps.at(-1),[9,15])
  trips.walk(view,{tile:19,guards:true,available:[other]},confirm)
  assert.equal(fields.walkTile.value,'-1')
  assert.equal(fields.walkTiles.disabled,true,'lost destinations cannot silently select a different tile')
  assert.equal(maps.length,2)
  fields.walkTile.value='0'
  fields.walkTile.onchange()
  assert.equal(fields.walkTiles.disabled,false)
  trips.walk(view,{tile:19,guards:true,available:[]},confirm)
  assert.match(dialog,/도달할 타일이 없습니다/)
})

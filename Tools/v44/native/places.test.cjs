const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const vm=require('node:vm')
const money=require('./money.js')
const window={files:{'assets/facilities/mill.png':true},v44Money:money}
const context=vm.createContext({window})
for(const file of ['journey.js','banking.js','places.js'])vm.runInContext(fs.readFileSync(path.join(__dirname,file),'utf8'),context)
const {setting,frontage,recent}=window.v44Places
const village={id:5,kind:'village',terrain:'forest'}
const map=terrain=>({map_tiles:{node:[2,5],terrain:[6,terrain]}})
for(const [code,style] of ['meadow','meadow','forest','highland','highland','coast'].entries())
  assert.equal(setting(village,map(code),false),style)
assert.equal(setting(village,null,false),'forest')
assert.equal(setting(village,map(5),true),'port')
assert.equal(setting({...village,kind:'city'},map(0),false),'town')
assert.equal(window.v44Places.marketName('port'),'항구 시장')
assert.equal(window.v44Places.marketName('coast'),'해안 장터')
assert.equal(window.v44Places.marketName(undefined),'시장 시세')
const region='assets/scenes/regions/'
const pictures=['k0n1r0-v2-timber','k0n1r0-v2-solith','k0n1r0-v2-river-timber','k0n1r0-c2','k0n0r0-p2-river']
  .map(key=>region+key+'.webp')
for(const file of pictures)window.files[file]=file
const painted=(options={})=>{
  const {key='k0n1r0c0v2',kind='village',port=false,sea=port,river=false,ground=2,specialties=['timber']}=options
  return window.v44Places.regionalScene({id:5,kind},{id:5,key,port,specialties},ground,river,sea)
}
assert.equal(painted(),pictures[0])
for(const specialties of [['solith','timber'],['timber','solith']])
  assert.equal(painted({specialties}),pictures[1])
assert.equal(painted({river:true}),pictures[2])
assert.equal(painted({key:'k0n1r0c0',kind:'city'}),pictures[3])
assert.equal(painted({key:'k0n0r0c0',kind:'city',port:true,river:true}),pictures[4])
for(const options of [{key:'aur_n1_r1_v9'},{key:'k0n1r0c0'},{key:'k0n1r0c0v22'},{key:'k0n1r0c0v2/..'},
  {key:'k0n1r1c0v2'},{specialties:['solith_plate']},{specialties:[]},{ground:0},{ground:''},
  {ground:'2'},{sea:true},{port:true},{key:'k0n0r0c0',kind:'city',port:true,river:true,sea:false}])
  assert.equal(painted(options),'',JSON.stringify(options))
const market=[{name:'grain@low',stock:1},{name:'grain@mid',stock:0},{name:'fish@low',stock:2}]
const localGoods=window.v44Places.specialties(market,['grain','unknown'])
assert.deepEqual(localGoods,market.slice(0,2))
assert.deepEqual(window.v44Places.specialties(market,[]),[])
const owned={node:5,key:'mill',owned:true,id:41}
const facilities=[owned,{...owned,id:42,node:8},{...owned,id:43,owned:false,ask:'0'},
  {...owned,id:44,owned:false,ask:null,claim:true},{...owned,id:45,owned:false,key:'unknown',ask:null}]
const local={node:5,journey:{active:false},holdings:{facilities},ledger:[]}
const street=frontage(local,String)
const crossroads={...local,settlement:{places:[{key:'facility:41',kind:'facility'},{key:'land',kind:'land'},
  {key:'guild:12',kind:'guild'},{key:'guild:27',kind:'guild'}]},
  bankHere:{nation:0,postOffice:true,tradeBranch:false,postalBranch:false,nationalBranch:false}}
const stops=v=>window.v44Places.stops(v)
assert.equal(stops({...crossroads,journey:{active:true}}),'')
assert.equal(stops({...crossroads,story:{ended:true}}),'')
assert.equal(stops(local),'')
assert.match(stops(crossroads),/data-office="post"/)
assert.match(stops(crossroads),/data-place="land".*<details class="guildDoors"><summary>길드 2곳<\/summary>.*data-place="guild:12".*data-place="guild:27"/s)
const single=stops({...crossroads,settlement:{places:crossroads.settlement.places.slice(0,-1)}})
assert.match(single,/data-place="guild:12"/)
assert.doesNotMatch(single,/details/)
assert.doesNotMatch(stops(crossroads),/facility:41|data-office="(trade|national|postal)"/)
window.english=true
assert.match(stops(crossroads),/Post office.*Land.*Guilds · 2.*Guild #12.*Guild #27/s)
window.english=false
assert.match(street,/mill\.png/)
assert.doesNotMatch(street,/data-step/)
assert.match(frontage({...local,holdings:{facilities:Array.from({length:5},(_,id)=>({...owned,id}))}},String,4),/data-step="1"/)
assert.equal(frontage({...local,onTheRoad:true},String),'')
assert.equal(frontage({...local,board:{onTheRoad:true}},String),'')
assert.match(frontage({...local,holdings:{facilities:Array.from({length:7},(_,id)=>({...owned,id}))}},String),/data-step="1"/)
for(const id of [41,43,44])assert(street.includes('data-facility="'+id+'"'))
for(const id of [42,45])assert(!street.includes('data-facility="'+id+'"'))
assert.equal(frontage({...local,journey:{active:true}},String),'')
assert.equal(frontage({...local,story:{ended:true}},String),'')
const row={receipt:7,side:'buy',week:1,qty:2,holding:3,total:'123'}
const result=()=>recent(local,row,()=>'Fruit',String)
assert.match(result(),/id="receiptRow7"/)
assert.match(result(),/-1 골드 23 실버/)
assert.match(result(),/3개/)
const names={place:s=>s.replaceAll('&','&amp;'),wallet:(_,n)=>'Currency '+n}
function abroad(continent){
  const atlas={nodes:[{id:5,name:'Here',continent:1},{id:0,name:'Far & Away',continent}]}
  return recent({...local,atlas},{...row,from:0,orderWeek:2,week:3},()=>'Fruit',String,names)
}
assert.match(abroad(0),/최근 주문 · 2주차 · Far &amp; Away · Currency 0/)
assert.match(abroad('Aurelia'),/Far &amp; Away · Aurelia/)
assert.match(abroad(undefined),/Far &amp; Away · 통화 미상/)
assert.doesNotMatch(abroad(0),/Here|Currency 1|3주차/)
assert.doesNotMatch(result(),/undefined|null/)
const short={...row,requested:8,qty:6}
const partial=()=>recent(local,short,()=>'Fruit',String)
assert.match(partial(),/매입 · 부분 체결 · 6 \/ 8개/)
assert.doesNotMatch(result(),/부분 체결/)
assert.equal(window.v44Places.partial({...short,requested:6},String),'')
assert.equal(window.v44Places.partial({...short,qty:0},String),'')
window.english=true
assert.match(partial(),/Partial fill · 6 of 8/)
window.english=false
assert.match(recent(local,{...row,qty:'0'},()=>'Fruit',String),/미체결/)
local.ledger.push({action:'cancelPurchase',cancelledReceipt:7})
assert.match(result(),/취소됨/)
assert.doesNotMatch(partial(),/부분 체결/)
assert.doesNotMatch(result(),/-1 골드/)
assert.doesNotMatch(recent({...local,story:{}},row,()=>'Fruit',String),/receiptRow/)
for(const amount of ['-90233001115990217','0','100','101']){
  const html=money.columns(amount)
  assert.equal(html.replace(/<\/?bdi>/g,''),money.format(amount))
  assert.match(html,/^<bdi>[-\d,]+ (골드|실버)<\/bdi>/)
}
const {harvestLink,harvest}=window.v44Places
const field={key:'grain',startWeek:51,length:4,active:true,forecast:{shift:2,band:'Poor',drought:true,bumper:false}}
const town={...local,week:53}
const read=(v,rows=[field])=>harvest(v,item=>item.name,()=>'',rows)
assert.equal(harvestLink(local,String),'')
assert.equal(harvestLink({...town,onTheRoad:true},String,[field]),'')
assert.equal(read({...town,journey:{active:true}}),'')
assert.equal(harvestLink(town,String,[field]),'harvest')
const calendar=read(town)
assert.match(calendar,/2년 차 1주차/)
assert.match(calendar,/grain.*수확 중.*51주차.*4주간.*1주차.*2주 늦음.*흉작.*가뭄/s)
const tracks=[...calendar.matchAll(/<div class="harvestWeeks"[^>]*>(.*?)<\/div>/g)]
const positions=m=>Array.from(m[1].matchAll(/<i class="(.*?)"/g),([,style],i)=>style.includes('crop')?i+1:0).filter(Boolean)
assert.equal(tracks.length,2)
assert.deepEqual(positions(tracks[0]),[1,2,51,52])
assert.deepEqual(positions(tracks[1]),[1,2,3,4])
const vacant={...field,active:false,forecast:null,weeks_to_start:7}
const without=read(town,[vacant])
assert.match(without,/공개된 예보 없음/)
assert.doesNotMatch(without,/흉작|가뭄|7주/)
window.english=true
const early={...field,startWeek:1,forecast:{shift:-1,band:'Good',bumper:true}}
const english=read(town,[early])
assert.match(english,/Year 2, week 1.*In season.*Week 52.*1 week early.*Good.*Bumper/s)
assert.doesNotMatch(english,/[가-힣]/)
window.english=false
console.log('PASS settlement, local facilities, cancellation, money and the disclosed harvest calendar')

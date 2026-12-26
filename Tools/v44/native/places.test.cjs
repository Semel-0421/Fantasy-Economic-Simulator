const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const vm=require('node:vm')
const money=require('./money.js')
const window={files:{'assets/facilities/mill.png':true},v44Money:money}
vm.runInNewContext(fs.readFileSync(path.join(__dirname,'places.js'),'utf8'),{window})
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
const market=[{name:'grain@low',stock:1},{name:'grain@mid',stock:0},{name:'fish@low',stock:2}]
const localGoods=window.v44Places.specialties(market,['grain','unknown'])
assert.deepEqual(localGoods,market.slice(0,2))
assert.deepEqual(window.v44Places.specialties(market,[]),[])
const owned={node:5,key:'mill',owned:true,id:41}
const facilities=[owned,{...owned,id:42,node:8},{...owned,id:43,owned:false,ask:'0'},
  {...owned,id:44,owned:false,ask:null,claim:true},{...owned,id:45,owned:false,key:'unknown',ask:null}]
const local={node:5,holdings:{facilities},ledger:[]}
const street=frontage(local,String)
assert.match(street,/mill\.png/)
assert.doesNotMatch(street,/data-step/)
assert.match(frontage({...local,holdings:{facilities:Array.from({length:5},(_,id)=>({...owned,id}))}},String,4),/data-step="1"/)
assert.equal(frontage({...local,onTheRoad:true},String),'')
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
assert.match(recent(local,{...row,qty:'0'},()=>'Fruit',String),/미체결/)
local.ledger.push({action:'cancelPurchase',cancelledReceipt:7})
assert.match(result(),/취소됨/)
assert.doesNotMatch(result(),/-1 골드/)
assert.doesNotMatch(recent({...local,story:{}},row,()=>'Fruit',String),/receiptRow/)
for(const amount of ['-90233001115990217','0','100','101']){
  const html=money.columns(amount)
  assert.equal(html.replace(/<\/?bdi>/g,''),money.format(amount))
  assert.match(html,/^<bdi>[-\d,]+ (골드|실버)<\/bdi>/)
}
console.log('PASS settlement setting, local facility access, receipt cancellation, exact amount groups')

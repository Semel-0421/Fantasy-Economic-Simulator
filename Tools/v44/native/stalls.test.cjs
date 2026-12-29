const assert=require('node:assert/strict')
const vm=require('node:vm')
const path=require('node:path')
const fs=require('node:fs')
const read=p=>fs.readFileSync(path.resolve(__dirname,p),'utf8')
const table=(mode,file)=>read('../../../data/'+mode+'/'+file+'.csv').split(/\r?\n/)
  .filter(line=>line&&!line.startsWith('#')).slice(1).map(line=>line.split(','))
const saved=new Map()
const localStorage={getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v),removeItem:k=>saved.delete(k)}
const window={}
const ctx=vm.createContext({window,localStorage})
for(const file of ['journey','banking','portraits','places','locals','world-people'])
  vm.runInContext(read(file+'.js'),ctx)
const cast=ctx.createPortraits()
cast.open('start','human')
assert.equal(typeof cast.kind,'function','Counter staff must follow the current portrait mode')
for(const file of ['neighbours','shop-talk','stalls'])vm.runInContext(read(file+'.js'),ctx)
const {station,guests,preference}=window.v44Stalls
const fixture=(nodeKey,large=false)=>({
  large,week:1,node:8,journey:{active:false},settlement:{nodeKey,market:true,places:[]},
  holdings:{facilities:[]}
})
const free=fixture('aur_n1_r1_c1')
const here=station(free,'market')
assert.ok(here)
assert.equal(here.room,'market-01')
const connected={...free,atlas:{routes:[{terrain:3,from:4,to:free.node}]}}
assert.equal(station(connected,'market').room,'port-01')
const pier=fixture('bor_n1_r2_c1')
assert.equal(station(pier,'market',null,{port:true,sea:false}).room,'quay')
assert.equal(station(pier,'market',null,{port:true,sea:true}).room,'port-02')
assert.equal(station(pier,'market',null,{port:false,sea:false}).room,'market-02')
assert.equal(station({...connected,node:7},'market').room,'market-01')
const farmer=fixture('aur_n1_r1_c1_v1')
assert.equal(station({...farmer,atlas:connected.atlas},'market').room,'village-01')
farmer.holdings.facilities.push({id:0,node:8,key:'grain_farm',owned:true,level:1})
farmer.settlement.places.push({key:'facility:0',kind:'facility'})
assert.equal(station(farmer,'facility',0).roster.at(-1),'local','the assigned seed sorter fits the farm')
farmer.holdings.facilities[0].key='glassworks'
assert.ok(!station(farmer,'facility',0).roster.includes('local'))
assert.equal(station({...free,week:48},'market').roster[0],here.roster[0])
assert.equal(station({...free,story:{ended:true}},'market'),null)
assert.equal(station({...free,onTheRoad:true},'market'),null)
assert.equal(station({...free,settlement:null},'market'),null)
assert.equal(station({...free,settlement:{...free.settlement,market:false}},'market'),null)
assert.equal(station(fixture('k0n0r0c0'),'market'),null)
assert.equal(station(fixture('aur_n1_r1_c1/..'),'market'),null)
assert.equal(station(fixture('aur_n1_r1_c1',true),'market'),null)
assert.equal(station(free,'post'),null)
const maps={node:{international:true,unifiedExchange:true},port:true}
for(const where of ['international','exchange','shipbroker']){
  assert.equal(station(free,where),null,'the selected task alone does not establish a local office')
  assert.equal(station(free,where,null,maps).room,where)
  assert.equal(station({...free,onTheRoad:true},where,null,maps),null)
}
assert.equal(station(free,'international',null,{here:{internationalBank:true}}).room,'international')
const postal={...free,bankHere:{nation:0,postOffice:true,postalBranch:true}}
assert.notEqual(station(postal,'post').room,station(postal,'postal').room)
const villagePost={...postal,settlement:{...postal.settlement,nodeKey:'aur_n1_r1_v9'}}
assert.notEqual(station(postal,'post').roster[0],station(villagePost,'post').roster[0])
const clerk=ctx.createStallView({cast,locals:()=>[],safe:s=>s})
for(const [key,title] of [['international','국제은행 환전원'],['shipbroker','선박 중개인'],['exchange','거래소 중개인']]){
  const office=station(free,key,null,maps)
  const lead=office.team[0]
  assert.ok(preference(office,lead))
  assert.ok(clerk.render(free,key,null,maps).includes('<b>'+title+'</b>'),key)
  assert.ok(preference(office,null))
}
for(const nodeKey of ['aur_n1_r1_c1','aur_n1_r1_c2','aur_n1_r1_c1_v1','aur_n1_r1_v9','bor_n1_r2_c1']){
  for(const id of [1,2,3]){
    const stops=[{kind:'guild',key:'guild:'+id},{kind:'land',key:'land'}]
    const v={...free,settlement:{nodeKey,places:stops},bankHere:{...postal.bankHere,nationalBranch:true,tradeBranch:true}}
    const keepers=['post','postal','national','trade','guild','land','international','exchange','shipbroker'].map(k=>station(v,k,id,maps).roster[0])
    assert.equal(new Set(keepers).size,keepers.length,'A different welcome at each office')
    assert.ok(keepers.every(id=>!here.team.includes(id)),'market merchants do not staff the town offices')
  }
}
const grain={id:21,node:8,key:'grain_farm',owned:true,level:1}
// The six public doors in the starting village used to lead to just three faces.
const villageSites=[[1,'produce_farm'],[5,'hunting_lodge'],[7,'fibre_farm'],[11,'logging_camp'],[21,'luneth_grove'],[22,'luneth_grove']]
function firstFaces(sites){
  const v=fixture('aur_n1_r1_v9')
  v.holdings.facilities=sites.map(([id,key])=>({...grain,id,key}))
  v.settlement.places=sites.map(([id])=>({kind:'facility',key:'facility:'+id}))
  return sites.map(([id])=>preference(station(v,'facility',id)))
}
const greeters=firstFaces(villageSites)
assert.equal(new Set(greeters).size,6,'use the available staff before repeating a face')
assert.deepEqual(firstFaces(villageSites.toReversed()).reverse(),greeters)
const spaced=[21,24,27,30,33,36].map(id=>[id,'grain_farm'])
const shifts=firstFaces(spaced)
assert.equal(new Set(shifts.slice(0,3)).size,3)
assert.equal(new Set(shifts.slice(3)).size,3)
const second={...grain,id:22}
const doors=[grain,second].map(f=>({key:'facility:'+f.id,kind:'facility'}))
const workshop={...free,settlement:{...free.settlement,places:doors},holdings:{facilities:[grain,second]}}
const atWork=f=>station({...workshop,holdings:{facilities:[f]}},'facility',f.id)
assert.equal(station({...free,holdings:workshop.holdings},'facility',21),null,'no active door')
assert.equal(atWork({...grain,owned:false,claim:true,ask:null}),null,'warehouse claim only')
assert.equal(atWork({...grain,level:0}),null,'closed')
assert.ok(atWork({...grain,owned:false,ask:'1234'}),'an active local sale')
assert.equal(station(workshop,'facility',42),null)
assert.equal(station({...workshop,node:9},'facility',21),null,'a remote balance is not a local encounter')
const both=workshop.holdings.facilities.map(f=>station(workshop,'facility',f.id))
assert.notEqual(both[0].key,both[1].key)
assert.notEqual(both[0].roster[0],both[1].roster[0])
assert.equal(preference(both[0]),both[0].roster[0])
assert.ok(preference(both[0],both[0].roster[1]))
assert.equal(preference(station(workshop,'facility',21)),both[0].roster[1])
assert.equal(preference(both[1]),both[1].roster[0])
assert.ok(!preference(both[0],999),'never persist an out-of-role face')
assert.ok(preference(both[0],null))
assert.equal(preference(both[0]),both[0].roster[0])

const {stops,lines}=window.v44Neighbours
assert.equal(lines.length,70)
assert.equal(Object.keys(stops).length,1528)
const art=new Set(), voices=new Set(), interiors=new Set()
for(const mode of ['free','fullscale']){
  const keys=table(mode,'map_nodes').filter(row=>['City','Village'].includes(row[2]))
  const keepers=new Set()
  for(const [key,,category] of keys){
    const view=fixture(key,mode==='fullscale'), shop=station(view,'market')
    assert.ok(shop,key)
    assert.ok(shop.room.startsWith(category==='City'?'market-':'village-'))
    assert.equal(shop.roster.length,10)
    assert.equal(shop.roster.at(-1),'local')
    assert.equal(new Set(shop.roster).size,10)
    assert.ok([0,1,2].includes(shop.entry[5]),key)
    keepers.add(shop.roster[0])
    interiors.add(shop.room)
    assert.deepEqual(station({...view,week:100},'market'),shop)
    for(const index of [1,3]){
      const line=shop.entry[index],sprite=shop.entry[index+1]
      assert.ok(Number.isInteger(sprite)&&sprite>=0&&sprite<2410)
      assert.equal(lines[line].length,6)
      assert.ok(lines[line].every(t=>t.trim()))
      voices.add(line)
      art.add(sprite)
    }
  }
  assert.equal(keepers.size,9)
}
assert.deepEqual([art.size,voices.size,interiors.size],[2410,70,54])
for(const [race,role] of [['elf',17],['elf',18],['furry',13],['furry',24]]){
  const key=Object.keys(stops).find(k=>stops[k][1]===role)
  const view=fixture(key,key.startsWith('k')),place=station(view,'market')
  assert.ok(preference(place,'local'))
  cast.open('start',race)
  assert.match(clerk.render(view,'market'),/class="streetFigure fullPose"/)
  cast.open('start','human')
  assert.doesNotMatch(clerk.render(view,'market'),/fullPose/,'leave the human sprite sheets alone')
  assert.ok(preference(place,null))
}
const leadArt={stoneyard:'18-stoneyard',artifice_works:'21-artifice-works',malthouse:'23-malthouse'}
const work=new Set(), staff=new Set(),backdrops=new Set()
for(const [key] of table('free','facilities')){
  const f={...grain,key}
  const place=atWork(f)
  assert.ok(place,key)
  work.add(place.room)
  backdrops.add(place.backdrop)
  assert.equal(place.trade,key)
  assert.equal(new Set(place.team).size,3)
  for(const id of place.team){
    staff.add(id)
    assert.ok(preference(place,id))
    const artId=id===place.team[0]&&leadArt[key]||id
    const front=clerk.render({...workshop,holdings:{facilities:[f]}},'facility',f.id)
    assert.ok(front.includes('seller-human-'+artId+'.webp'),key+' '+id)
  }
  assert.ok(preference(place,null))
}
assert.deepEqual([work.size,staff.size,backdrops.size],[15,14,82])
assert.equal(atWork({...grain,owned:false,ask:null}),null)
assert.equal(atWork({...grain,key:'missing'}),null)
const guild={...free,settlement:{...free.settlement,places:[{key:'guild:4',kind:'guild'}]}}
assert.equal(station(guild,'guild',3),null)
assert.equal(station(guild,'guild',4).room,'guild')
assert.equal(station(guild,'land'),null)
const land={...free,settlement:{...free.settlement,places:[{key:'land',kind:'land'}]}}
assert.deepEqual(station(land,'land',NaN),station(land,'land'))
assert.ok(station(land,'land').roster.every(Number.isInteger))
assert.equal(station(free,'facility',NaN),null)
const script=window.v44ShopTalk
assert.equal(script.faces.length,28)
assert.equal(script.customs.length,27)
for(const i of [6,7])assert.equal(new Set(script.customs.map(row=>row[i])).size,27)
assert.equal(script.quay.length,2)
assert.deepEqual(Object.keys(script.trades).sort(),table('free','facilities').map(r=>r[0]).sort())
assert.deepEqual(Object.keys(script.offices).sort(),['exchange','guild','international','land','national','post','postal','shipbroker','trade'])
assert.equal(Object.keys(script.duties).length,24)
for(const pair of Object.values(script.duties)){
  assert.equal(pair.length,2)
  pair.forEach(r=>assert.equal(r.length,4))
}
for(const key of ['faces','customs','trades','offices']){
  for(const row of Object.values(script[key])){
    assert.equal(row.length,key==='customs'?8:4)
    row.forEach((line,i)=>assert.equal(Boolean(line.trim())&&(/[가-힣]/.test(line)===(i%2===0)),true,line))
  }
}
const people=window.worldPeople.filter(p=>['001','026','080','091','104','105','115'].includes(p.id))
const type=p=>p.id==='001'?'resident':p.id==='026'?'candidate':'record'
const ids=p=>Array.from(guests(p,people,type),g=>g.type+g.p.id)
assert.deepEqual(ids(here),['resident001','candidate026'],'a route entry alone is not proof of a trade')
assert.deepEqual(ids({type:'facility',room:'pit'}),['record104'])
assert.deepEqual(ids({type:'national',room:'national'}),['record080'])
assert.deepEqual(ids({type:'facility',room:'fields'}),[])
assert.deepEqual(ids({type:'guild',room:'guild'}),['candidate026'])
localStorage.getItem=()=>{throw Error('denied')}
localStorage.setItem=()=>{throw Error('denied')}
assert.equal(preference(here),here.roster[0])
assert.equal(preference(here,here.roster[1]),false)
console.log('PASS market cast, workshop roles, local doors, portrait preferences and both settlement lists')

// Check what the installer actually carries, including rare species and the last partial sprite sheet.
module.exports=files=>{
  const expected=new Set([...interiors,...backdrops,...Object.keys(script.offices),'transmutation','quay'])
  for(const room of interiors)if(room.startsWith('market-'))expected.add(room.replace('market-','port-'))
  for(const index of art)expected.add('street-'+Math.floor(index/40))
  for(const race of ['human','elf','furry']){
    script.faces.forEach((_,i)=>expected.add('seller-'+race+'-'+String(i+1).padStart(2,'0')))
    for(const artId of Object.values(leadArt))expected.add('seller-'+race+'-'+artId)
    if(race!=='human')for(const i of voices)expected.add('neighbour-'+race+'-'+(i<46?i:46+Math.floor((i-46)/3)))
  }
  const paths=[...expected].map(id=>'assets/counters/'+id+'.webp')
  assert.deepEqual(files.filter(f=>f.startsWith('assets/counters/')).sort(),paths.sort())
  window.files=Object.fromEntries(files.map(f=>[f,f]))
  for(const key of Object.keys(script.trades))
    assert.notEqual(window.v44Places.facilitySign(key),'assets/ui/icons/home.png',key)
}

// Places for a conversation, separate from counterparties, ownership and available commands.
window.v44Stalls=(()=>{
  const workplaces={
    fields:['grain_farm','produce_farm','fibre_farm'],
    groves:['saffra_garden','mirel_terrace','luneth_grove','varn_field','elowen_bog'],
    pasture:['ranch','hunting_lodge','dairy','tannery'],
    catch:['fishery','fish_salter','salt_works'],
    timber:['logging_camp','sawmill','joinery','cartwright','cooperage','charcoal_kiln'],
    pit:['quarry','clay_pit','mine','aether_mine','solith_mine','argen_mine','keshite_dig','dravine_pit','mythar_mine'],
    forge:['iron_smelter','copper_smelter','steelworks','wire_works','ironmonger','toolsmith','mythar_forge'],
    kitchen:['mill','butchery','bakery','porridge_kitchen','pickler','sausage_maker','cannery','spice_house'],
    cloth:['spinnery','weavery','silk_mill','tailor','cobbler','dye_works'],
    kiln:['stoneyard','brickworks','cement_kiln','potter','glassworks','glassblower'],
    press:['paper_mill','printing_house'],
    wheels:['gear_foundry','clockmaker','lampworks','engine_works','lathe_works','heavy_works','filament_works'],
    bench:['goldsmith','silversmith','lapidary','artifice_works'],
    still:['oil_press','chandlery','reagent_works','cell_works','aether_refinery','apothecary','elixir_house','perfumery','transmutation_works'],
    brew:['malthouse','brewery','tea_house']
  }
  const byTrade=new Map(Object.entries(workplaces).flatMap(([room,keys])=>keys.map(k=>[k,room])))
  const workers={
    fields:[10,11,16],groves:[10,22,23],pasture:[11,10,17],catch:[12,16,23],timber:[13,20,14],pit:[14,15,18],
    forge:[15,20,14],kitchen:[16,10,23],cloth:[17,11,19],kiln:[18,14,21],press:[19,17,13],
    wheels:[20,15,21],bench:[21,18,20],still:[22,18,23],brew:[23,16,22],
    // The same column serves each office in town. Guilds can rotate independently.
    post:[24,28,17],national:[25,26,19],postal:[19,25,24],trade:[26,24,28],guild:[27,21,23],land:[28,19,14],
    international:[18,12,26],shipbroker:[20,17,12],exchange:[15,18,25]
  }
  // Local sprites keep their recorded profession. A shared trade is required outside the market.
  const matching={
    bakery:[2,5],printing_house:[0,3,9],paper_mill:[3,9],dye_works:[8,38],tailor:[6,31],weavery:[29],
    grain_farm:[10,13,14],produce_farm:[10,13,23],fibre_farm:[13],mill:[11,14],ranch:[15,16,18,19,20,21,40],
    mirel_terrace:[22],dairy:[17,24],apothecary:[26],clay_pit:[27],potter:[27],fishery:[28,30],
    logging_camp:[35,39],joinery:[36,39],cooperage:[36],stoneyard:[22,41],porridge_kitchen:[42],
    hunting_lodge:[43],lapidary:[44]
  }
  const numbers=n=>String(n).padStart(2,'0')
  const rotate=(team,start)=>team.map((_,i)=>team[(start+i)%team.length])
  // Resolve in door order, independent of which listings the player opened first.
  function workplace(v,id,salt){
    const doors=new Set(v.settlement.places?.filter(p=>p.kind==='facility').map(p=>p.key))
    const local=(v.holdings?.facilities??[]).filter(f=>f.node===v.node&&f.id<=id&&f.level>0&&
      !f.claim&&(f.owned||f.ask!=null)&&doors.has('facility:'+f.id))
    const seen=[]
    for(const f of local.sort((a,b)=>a.id-b.id)){
      const room=byTrade.get(f.key)
      if(!room)continue
      const roster=rotate(workers[room],salt+f.id).sort((a,b)=>(seen[a]??0)-(seen[b]??0))
      if(f.id===id)return {room,trade:f.key,roster}
      seen[roster[0]]=(seen[roster[0]]??0)+1
    }
  }
  function station(v,type,id,scenery){
    const site=v.settlement, key=site?.nodeKey
    const entry=Object.hasOwn(window.v44Neighbours.stops,key)&&window.v44Neighbours.stops[key]
    if(typeof key!=='string'||!entry||!inSettlement(v)||v.story?.ended||key.startsWith('k')!==Boolean(v.large||v.story))return null
    const part=key.match(/^k(\d)n(\d)/)
    const country=part?3+5*Number(part[1])+Number(part[2]):key.startsWith('aur')?1:2
    const village=/v\d$/.test(key)
    const spot=(v.story?'story':v.large?'large':'free')+'/'+key+'/'
    const salt=entry[2]+country
    let room=type,unit=type,trade,roster
    if(type==='market'){
      if(!site.market)return null
      const sea=scenery?.sea??v.atlas?.routes?.some(r=>r.terrain===3&&(r.from===v.node||r.to===v.node))
      room=village?'village-'+numbers(country):sea?'port-'+numbers(country):scenery?.port?'quay':'market-'+numbers(country)
    }else if(type==='facility'){
      if(!Number.isSafeInteger(id)||id<0)return null
      const work=workplace(v,id,salt)
      if(!work)return null
      room=work.room
      trade=work.trade
      roster=work.roster
      unit+='-'+id+'-'+trade
    }else if(type==='land'||type==='guild'){
      if(type==='guild'&&(!Number.isSafeInteger(id)||id<0))return null
      unit=type==='guild'?'guild:'+id:type
      if(!site.places?.some(p=>p.kind===type&&p.key===unit))return null
    }else if(type==='international'){
      if(!(scenery?.node?.international??scenery?.here?.internationalBank))return null
    }else if(type==='shipbroker'){
      if(!scenery?.port)return null
    }else if(type==='exchange'){
      if(!scenery?.node?.unifiedExchange)return null
    }else if(!window.v44Banking?.offices(v).some(o=>o.key===type))return null
    const sequence=type==='market'?[1,2,3,4,5,6,7,8,9]:workers[room]
    roster??=rotate(sequence,type==='market'?entry[0]-1:entry[5]+(type==='guild'?id:0))
    if(type==='market'||matching[trade]?.includes(entry[1]))roster.push('local')
    const backdrop=trade?'work-'+trade.replaceAll('_','-'):room
    return {type,key:spot+unit,room,country,roster,salt,entry,trade,backdrop,team:sequence}
  }

  // A device preference is scoped to a particular location, never an economic save.
  function preference(place,next){
    const key='v44-counter-face/'+place.key
    if(next!=null && !place.roster.includes(next))return false
    try{
      if(next===null)localStorage.removeItem(key)
      else if(next!=null)localStorage.setItem(key,String(next))
      else{
        const raw=localStorage.getItem(key)
        const id=raw==='local'||raw?.startsWith('p')?raw:Number(raw)
        return place.roster.includes(id)?id:place.roster[0]
      }
      return true
    }catch{return next===undefined?place.roster[0]:false}
  }

  // Locals keep their own schedules and permissions. A name in a register isn't a staff assignment.
  const specialists={
    fields:[3,4,14,103,190],groves:[4,20,185,190],pasture:[184,187],catch:[13,19,107,189],timber:[16,17,106],
    pit:[104],forge:[193],kitchen:[3,14,23,76],cloth:[2,5,12,18,78,108,187,192],
    kiln:[11,15,21],press:[188],wheels:[7,25,105],bench:[10,191],still:[20,22,185],
    brew:[3,14],post:[100,188],postal:[80,100],national:[80,83],trade:[80,82],guild:[75],land:[94],
    international:[82],shipbroker:[17,89,107],exchange:[80,83]
  }
  function guests(place,people,encounterType){
    const market=place.type==='market'
    const list=[]
    for(const p of people){
      const type=encounterType(p)
      if(p.scope)continue
      if(market){
        if(type==='record')continue
      }else if(type==='candidate'){
        if(place.type!=='guild')continue
      }else if(!specialists[place.room]?.includes(Number(p.id)))continue
      list.push({p,type})
    }
    const rank={resident:0,candidate:1,record:2}
    return list.sort((a,b)=>rank[a.type]-rank[b.type])
  }

  return {station,preference,guests}
})()

function createStallView({stage,cast,locals,encounterType,confirmAction,meet,byId,safe}){
  const {station,preference,guests}=window.v44Stalls
  const {faces,customs,trades,offices,duties}=window.v44ShopTalk
  const root='assets/counters/'
  const fullPoses=new Set(['neighbour-elf-17','neighbour-elf-18','neighbour-furry-13','neighbour-furry-24'])
  const words=(ko,en)=>window.english?en:ko
  const line=(pair,start=0)=>safe(pair[start+(window.english?1:0)])
  const heading={resident:words('인사하기','Say hello'),candidate:words('면담','Interview'),record:words('기록 열람','Read entry')}
  let current
  function portrait(p,size='button'){
    return `<img class="neighbourPortrait" alt="" src="${cast.portrait(size,p.id)}">`
  }
  function partner(key){
    return current.people.find(({p})=>key==='p'+p.id)?.p
  }
  function face(key){
    if(key==='local')return {image:street(0),name:line(window.v44Neighbours.lines[current.entry[1]])}
    const p=partner(key)
    if(p)return {image:portrait(p,'popup'),name:safe(p.name),role:safe(p.job),person:p}
    const race=cast.kind((current.salt+key*7)%250)
    const {room,team,trade}=current
    const job=team.indexOf(key)
    const tools=job===0&&['stoneyard','artifice_works','malthouse'].includes(trade)?'-'+trade.replaceAll('_','-'):''
    const file=root+'seller-'+race+'-'+String(key).padStart(2,'0')+tools+'.webp'
    const part=current.type==='market'?faces[key-1]:duties[room][job-1]
    const name=part?line(part):line(trade?trades[trade]:offices[room],2)
    return {image:`<img class="staff" src="${file}" alt="">`,name,voice:part?line(part,2):''}
  }

  function render(v,type,id,scenery){
    const place=station(v,type,id,scenery)
    if(!place)return ''
    const people=guests(place,locals(),encounterType)
    const neighbours=people.filter(({type,p})=>type==='resident'&&p.weeks.length===1)
    place.roster.push(...neighbours.map(({p})=>'p'+p.id))
    current={...place,people,id,week:v.week}
    return box()
  }

  function box(){
    const {backdrop,type,trade}=current
    const choice=preference(current)
    const main=face(choice)
    const work=trade?`<img alt="" class="tradeSign" src="${window.v44Places.facilitySign(trade)}">`:''
    const next=type==='market'?nearby(choice):''
    return `<div id="stall" class="${type==='market'?'shopFront':'workFront'}" style="--interior:url(${root+backdrop}.webp)">
      <button id="talkHere" type="button" aria-haspopup="dialog"><span class="stallFace" aria-hidden="true">${main.image}</span>
        <span class="talkPlate">${work}<span><b>${main.name}</b><small>${words('말 걸기','Talk')}</small></span></span></button>${next}</div>`
  }

  function visitor(choice){
    return current.people.find(({p,type})=>type!=='record'&&'p'+p.id!==choice)
  }
  function nearRoad(choice){
    return choice==='local'?1:(current.week+current.salt)%2
  }
  function nearby(choice){
    const other=visitor(choice)
    const label=other?heading[other.type]:words('이웃 이야기','Local chatter')
    const clue=other?portrait(other.p):street(nearRoad(choice),true)
    return `<button id="byStall" type="button" aria-haspopup="dialog">${clue}<span>${label}</span></button>`
  }

  function street(road,small=false){
    const {entry}=current
    const index=entry[road?4:2], role=entry[road?3:1]
    const race=cast.kind(index%250)
    const human=race==='human'
    const file=human?'street-'+Math.floor(index/40):'neighbour-'+race+'-'+(role<46?role:46+Math.floor((role-46)/3))
    const tile=human?`;background-size:800% 500%;background-position:${index%8*100/7}% ${Math.floor(index%40/8)*25}%`:''
    const framing=fullPoses.has(file)?' fullPose':''
    const image=`<span aria-hidden="true" class="streetFigure${framing}" style="background-image:url(${root+file}.webp)${tile}"></span>`
    return small?`<span class="cameo">${image}</span>`:image
  }

  function dialogue(page){
    const {room,type,trade,week,entry,people,country,salt}=current
    const choice=preference(current)
    const main=face(choice)
    const crowd=people.filter(({p})=>p!==main.person).map(({p,type})=>
      `<button type="button" data-encounter="${p.id}">${portrait(p)}<span>${safe(p.name)} · ${safe(p.job)}<small>${heading[type]}</small></span></button>`).join('')
    const road=nearRoad(choice)
    const gossip=type==='market'?(choice==='local'?[1]:[road,1-road]).map(i=>`<button type="button" data-neighbour="${i}">${street(i,true)}<span>${
      line(window.v44Neighbours.lines[entry[i?3:1]])}<small>${i?words('길가에서','On the road'):words('이 마을에서','In town')}</small></span></button>`).join(''):''
    const chairs=current.roster.map(key=>{
      const host=face(key)
      const title=host.name.replaceAll('"','&quot;')
      const art=key==='local'?street(0,true):host.image
      return `<button type="button" data-chair="${key}" title="${title}" aria-label="${title}" aria-pressed="${key===choice}">${art}${type==='market'?'':'<span>'+host.name+'</span>'}</button>`
    }).join('')
    const around=room==='quay'?line(window.v44ShopTalk.quay):type==='market'
      ?line(customs[country-1],room.startsWith('village-')?2:room.startsWith('port-')?4:0)
      :line(trade?trades[trade]:offices[room])
    const guest=page??(choice==='local'?0:null)
    const local=guest==null?null:window.v44Neighbours.lines[entry[guest?3:1]]
    const talk=local?`<h3>${line(local)}</h3><p>${line(local,Math.floor((week+salt)/2)%2?2:4)}</p>`:
      main.person?`<h3>${main.name} · ${main.role}</h3><p>${words('마을에서 만난 주민','Local resident')}</p><button type="button" data-encounter="${main.person.id}">${heading.resident}</button>`:
        `<h3>${main.name}</h3><p>${around}</p>${main.voice?'<p>'+main.voice+'</p>':''}${type==='market'?'':`<p class="workday">${line(customs[country-1],6)}</p>`}`
    return `<div class="shopTalk">
      <div class="storyPair"><div class="speaker" style="--interior:url(${root+current.backdrop}.webp)">${local?street(guest):main.image}</div>
        <div aria-live="polite">${talk}</div></div>
      <div class="faceTitle"><strong>${words('이곳에서 먼저 볼 얼굴','Who greets you here')}</strong>
        <button type="button" id="defaultChair">${words('기본으로','Reset')}</button></div>
      <div class="chairs${type==='market'?'':' roles'}">${chairs}</div>
      <small id="chairNote" role="status">${words('이 기기에만 기억합니다. 거래와 고용에는 영향이 없어요.','Saved on this device. Trades and hiring stay the same.')}</small>
      ${crowd||gossip?`<div class="dropIns">${crowd}${gossip}</div>`:''}</div>`
  }

  function refresh(){
    if(byId('stall'))byId('stall').outerHTML=box()
  }
  function click(target){
    const {id,dataset}=target
    if(!byId('stall')||!current)return false
    if(id==='talkHere'||id==='byStall'){
      const choice=preference(current)
      const person=id==='byStall'&&visitor(choice)?.p
      const first=id==='byStall'&&!person?nearRoad(choice):null
      const title=current.trade?safe(window.names43.facilityName(current.trade))+' #'+current.id:
        current.type==='market'?words('장터 사람들','People at the market'):words('이곳 사람들','People here')
      confirmAction(title,`<div class="localList stallList">${dialogue(first)}</div>`,'',id,'닫기')
      if(person)meet(person)
      return true
    }
    const list=stage.querySelector('.stallList')
    if(!list)return false
    if(dataset.encounter){
      const found=current.people.find(({p})=>p.id===dataset.encounter)
      if(found)meet(found.p)
      return true
    }
    if(current.type==='market'&&['0','1'].includes(dataset.neighbour)){
      list.innerHTML=dialogue(Number(dataset.neighbour))
      list.querySelector('[data-neighbour="'+dataset.neighbour+'"]').focus()
      return true
    }
    if(id!=='defaultChair'&&dataset.chair==null)return false
    const key=current.roster.find(k=>String(k)===dataset.chair)
    if(id!=='defaultChair'&&key==null)return true
    if(!preference(current,id==='defaultChair'?null:key)){
      byId('chairNote').textContent=words('이 기기에 선택을 저장할 수 없습니다.','Could not save this choice on this device.')
      return true
    }
    refresh()
    list.innerHTML=dialogue()
    list.querySelector('.chairs [aria-pressed=true]').focus()
    return true
  }
  return {render,click,refresh}
}

// Travel uses engine edges, including when the recovery diagram is active.
function createAtlas({stage,button,icon,safe,label,goodsIcon,locals,encounterType,portrait}) {
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  // The small world numbers its towns; borrow written names from the large world's table.
  function townKey(name){
    const [,land,kind,digits]=/^(Aurelia|Borealis) (Region|City|Village|Hamlet) ([\d-]+)$/.exec(name)??[]
    if(!land)return name
    const [r,c,v]=digits.split('-').map(n=>n-1)
    const region=(land==='Aurelia'?'k0n0r':'k3n0r')+r
    return region+({Region:'',City:'c'+c,Village:'c'+c+'v'+v,Hamlet:'c0v4'})[kind]
  }
  const place = name=>safe(window.names43?.places.get(townKey(name)) ?? (window.english?name:name
    .replace('Aurelia','아우렐리아').replace('Borealis','보레알리스')
    .replace(' City ',' 도시 ').replace(' Village ',' 마을 ').replace(' Hamlet ',' 촌락 ')
    .replace(' Region ',' 지방 ').replace(' Kingdom',' 왕국')))
  const short = name=>place(name).replace(/^(아우렐리아|보레알리스) /,'')
  let destination=null, zoom=1, directory=0
  let query='', resultPage=0, ringPage=0, compact=false, browsing=null
  const filters={products:'',sites:'',people:''}
  let plans=[], criterion=0, guards=false, insurance=false
  // Browsing a different town must not replace an accepted itinerary.
  let itinerary=null, retained=[], arrival=''
  function select(id,choices=[],options={}){
    if(id!==destination || !choices[criterion])criterion=0
    destination=id
    plans=choices
    guards=!!options.guards
    insurance=!!options.insurance
  }
  function clearTrip(){
    itinerary=null
    retained=[]
    arrival=''
  }
  function pin(v){
    const legs=path(v)
    if(!legs.length)return
    clearTrip()
    itinerary={stops:[v.node,...legs.map(l=>l.to)],guards,insurance}
    retained=plans
  }
  const samePath=(a,b)=>a.length===b.length && a.every((edge,i)=>edge===b[i])
  function matching(choices,edges){
    return choices.findIndex(p=>samePath(p.edges,edges))
  }
  const byWater=terrain=>terrain===2 || terrain===3
  const routeAllowed=(edge,story)=>!story || !byWater(edge.terrain)
  function confirmedEdge(v,r){
    if(!v.journey?.active||r.from!==v.node||r.to!==v.journey.destination)return true
    const trip=v.ledger?.findLast(x=>x.action==='travel'||x.action==='plannedJourney')
    return !trip?.way || trip.action!=='travel' || byWater(r.terrain)===(trip.way==='water')
  }
  // Use the same ship for the quote and the journey.
  function vessel(v,terrain){
    if(terrain===2)return 'assets/scenes/river-barge.png'
    if(terrain!==3)return ''
    // A ship waiting at the far port does not cancel a fare already paid.
    const own=v.journey.shipAtPort && (!v.journey.active || v.ledger?.findLast(r=>r.action==='travel')?.passage===0)
    return own?'assets/scenes/merchant-sail.png':'assets/scenes/coastal-sail.png'
  }
  // Saved stops omit the way. Without a chosen one, restore the connection the engine takes by default.
  function directEdge(v,from,to,way){
    const edges=v.atlas.routes.flatMap((r,i)=>r.from===from && r.to===to && routeAllowed(r,v.story) && confirmedEdge(v,r) &&
      (!way || byWater(r.terrain)===(way==='water'))?[i]:[])
    return edges.find(i=>!geography?.nonDefaultRoutes?.includes(i)) ?? edges[0] ?? -1
  }
  function travelLeg(v,way){
    if(!v.journey.active){
      const leg=path(v)[0]
      return !way || !leg || byWater(leg.terrain)===(way==='water')?leg:v.atlas.routes[directEdge(v,leg.from,leg.to,way)]
    }
    const {place,destination}=v.journey
    if(place?.way?.length)return {terrain:0,turns:place.weeks}
    return v.atlas.routes[directEdge(v,v.node,destination)]
  }
  function savedEdges(v){
    const stops=itinerary.stops
    return stops.slice(1).map((to,i)=>directEdge(v,stops[i],to))
  }
  function resume(v){
    if(!itinerary)return
    const edges=savedEdges(v)
    const i=matching(retained,edges)
    const choices=edges.includes(-1)?[]:i<0?[{edges}]:retained
    select(itinerary.stops.at(-1),choices,itinerary)
    criterion=Math.max(0,i)
  }
  async function follow(v,port,loading){
    arrival=''
    if(loading){
      clearTrip()
      itinerary=v.itinerary?{...v.itinerary,stops:[...v.itinerary.stops]}:null
    }
    if(v.story?.ended)clearTrip()
    if(!itinerary)return ''
    const stops=itinerary.stops
    if(!loading && inSettlement(v) && stops[1]===v.node){
      stops.shift()
      if(stops.length===1){
        clearTrip()
        return '최종 목적지에 도착했습니다.'
      }
      arrival='경유지 도착'
    }
    if(stops.length<2 || stops[0]!==v.node || new Set(stops).size!==stops.length ||
       (v.journey.active && v.journey.destination!==stops[1]) || savedEdges(v).includes(-1)){
      clearTrip()
      return '현재 위치와 맞지 않아 경로 안내를 종료했습니다.'
    }
    retained=[]
    if(inSettlement(v)){
      try{
        retained=await port.rpc('mapRoutes',{...itinerary,destination:stops.at(-1)})
      }catch{ /* The completed move stands. Keep the original stops without stale prices. */ }
    }
    resume(v)
    return arrival
  }
  let world=null, fallback=false, camera=null
  let geography=null,playerPlace=null,landStamp='',territory=null
  async function prepare(view,port){
    geography=null
    territory=null
    playerPlace=null
    landStamp=''
    world=null
    fallback=false
    try{
      geography=await port.rpc('geography')
      if(typeof territoryIndex==='function')territory=territoryIndex(geography.map_tiles,geography.nodes)
      playerPlace=geography.player_place
      landStamp=JSON.stringify(geography.map_tiles?.land??null)
      if(typeof generateWorldMap!=='function'){fallback=true;return}
      world=await generateWorldMap(view,geography)
    }catch{
      fallback=true
    }
  }
  const kindLabel={city:'도시',village:'마을',region:'지방',nation:'국가',continent:'대륙'}
  const infoButton=id=>`<button class="btn" id="siteInfo" data-site="${id}">정착지 정보</button>`
  // Continents and nations are numbered in node order within their own level.
  // Without a level, i is a node id.
  function area(level,i){
    const nodes=level==null?geography?.nodes:geography?.nodes.filter(n=>n.level===level)
    const name=nodes?.[i]?.name||nodes?.[i]?.key
    if(name)return place(name)
    const continent=level===0
    const fallback=window.english?(continent?'Continent':'Nation'):kindLabel[continent?'continent':'nation']
    return fallback+' '+i
  }
  const wallet=(v,i)=>area(0,i)

  let listings=[], listingError=false, harvest=[]
  async function refresh(v,port){
    listings=[]
    listingError=false
    harvest=[]
    if(geography && Object.hasOwn(geography,'route_tiles')){
      try{
        const state=await port.rpc('atlasState')
        playerPlace=state.player_place
        harvest=state.harvest??[]
        geography={...geography,baseFees:state.baseFees,route_tiles:state.route_tiles}
        const stamp=JSON.stringify(state.land??null)
        if((stamp!==landStamp || !world) && typeof generateWorldMap==='function'){
          if(geography.map_tiles)geography.map_tiles={...geography.map_tiles,land:state.land}
          world=await generateWorldMap(v,geography)
          landStamp=stamp
          fallback=false
        }
      }catch{
        playerPlace=null
        geography={...geography,baseFees:null,route_tiles:null}
        world=null
        fallback=true
      }
    }
    if(inSettlement(v) && v.settlement?.bankBranch!=null){
      try{listings=await port.rpc('mapListings')}
      catch{listingError=true}
    }
  }
  function publicSites(v,id,node,local){
    const places=new Set()
    if(node?.port)places.add('항구')
    if(node?.international)places.add('국제은행')
    if(node?.unifiedExchange)places.add('통합 거래소')
    if(node?.branch||local?.bankBranch!=null)places.add('국립은행')
    if(local?.market)places.add('시장')
    const facilities=new Map()
    for(const p of local?.places??[]){
      const key=Number(p.key.split(':')[1])
      if(p.kind==='facility')facilities.set(key,'시설')
      if(p.kind==='guild')places.add('길드 #'+key)
      if(p.kind==='land')places.add('토지')
    }
    const listed=new Set()
    const name=key=>safe(window.names43?.facilityName(key)??key)
    for(const f of listings){
      if(f.node!==id)continue
      listed.add(f.id)
      facilities.set(f.id,name(f.key))
    }
    for(const f of v.holdings?.facilities??[]){
      if(f.node===id)facilities.set(f.id,name(f.key)+(f.owned?' (보유)':f.claim?' (회수 대상)':f.ask!=null?' (매물)':''))
    }
    for(const [key,text] of facilities)places.add(text+' #'+key+(listed.has(key)?' · 상장':''))
    return places
  }
  function roleOf(p){
    const type=encounterType(p)
    return type==='record'?'관할 기록':type==='candidate'?'구직자':p.role==='지역 대표'?'지역 대표':'주민'
  }
  const grounds=['평원','목초지','숲','구릉','산악','해안','수역']
  function tileName(index){
    const tiles=geography?.map_tiles
    const town=geography?.nodes[tiles?.node[index]]
    const name=town?.name?place(town.name):''
    return name || grounds[tiles?.terrain[index]] || '위치 미확인'
  }
  const workName=kind=>(window.english?
    ['Farmland','Mine','Harbour','Road','Paving','Highway','Temple','Wall','Checkpoint','Villa','Castle']:
    ['농지','광산','항구','도로 공사','포장 공사','간선도로 공사','사원','성벽','검문소','별장','성채'])[kind]??(window.english?'Works':'시설')
  function tileDetails(id,compact=false){
    const tiles=geography?.map_tiles
    const tile=tiles?.node.indexOf(id)
    if(tile==null || tile<0)return ''
    const land=tiles.land
    const holder=geography.nodes[land?.holder[tile]]
    const grade=land?.road[tile]??0
    const paving=land?.paving?.[tile]
    const ground=grounds[tiles.terrain[tile]]
    const features=[ground,tiles.river[tile]?'강':'',land?.shore[tile]?'외해 인접':'',
      holder?place(holder.name||holder.key):'',grade?['','도로','포장도로','간선도로'][grade]:'',
      grade>=2 && paving!=null?'포장 '+paving+'/4':''].filter(Boolean)
    const works=(land?.works??[]).filter(work=>work.tiles.includes(tile)).map(work=>{
      const name=workName(work.kind)
      const ownerNode=geography.nodes[work.holder?.Nation??work.holder?.House]
      const owner=ownerNode?place(ownerNode.name||ownerNode.key):work.holder==='Player'?'플레이어':'권리자 없음'
      return '<li>'+name+' · '+(work.finished?'완공':'공사 중 · 빨라도 '+(work.finished_by+1)+'주차 완공')+' · '+owner+
        (work.term==null?'':' · '+work.term+'주차까지')+(work.duty==='Upkeep'?' · 유지비 의무':'')+
        (work.lost_when==='PavingGone'?' · 포장 소실 시 권리 종료':'')+
        (work.level>0?' · '+(window.english?'Level ':'등급 ')+work.level:'')+
        (work.kind>=6 && work.condition!=null?' · '+(window.english?'Condition ':'상태 ')+work.condition/10+'%':'')+'</li>'
    })
    const list='<ul>'+works.join('')+'</ul>'
    const projects=!works.length?'':compact?'<details><summary>시설과 공사</summary>'+list+'</details>':'<h4>시설과 공사</h4>'+list
    const facts=(compact?features.map(term=>'<span>'+term+'</span>'):features).join(' · ')
    return '<section class="tileFacts" data-tile="'+tile+'" aria-label="지도 타일">'+
      (compact?'':'<h3>지도 타일</h3>')+'<p>'+facts+'</p>'+projects+'</section>'
  }
  const specialties=node=>node?.specialties?.map(name=>'<span>'+goodsIcon({name})+label({name})+'</span>').join(' · ')
  function details(v,id){
    const site=v.atlas.nodes.find(n=>n.id===id)
    const node=geography?.nodes[id]
    const local=id===v.node && inSettlement(v) ? v.settlement : null
    const chain=[]
    for(let p=node;p && p.parent>=0;){
      p=geography.nodes[p.parent]
      if(p)chain.unshift(place(v.large||v.story?p.key:p.name))
    }
    const terrain={coast:'해안',forest:'숲',hills:'구릉',mountain:'산악',pasture:'목초지',plains:'평원',aether_vein:'에테르 광맥'}
    const tags=(node?.tags??[site.terrain]).map(t=>terrain[t]).filter(Boolean)
    const products=specialties(node)
    const places=publicSites(v,id,node,local)
    const listed=listings.filter(f=>f.node===id && f.price!=null)
    const exchange=listed.length?'<h3>거래 가능한 상장 시설</h3><ul>'+listed.map(f=>{
      const name=safe(window.names43?.facilityName(f.key)??f.key)
      return '<li>'+name+' #'+f.id+' · '+wallet(v,f.continent)+' 주당 '+money(f.price)+
        ' · 매물 '+f.room+'주 · 보유 '+f.held+'주</li>'
    }).join('')+'</ul>':''
    const people=locals(node?.key??local?.nodeKey??'').map(p=>{
      const role=roleOf(p)
      return {role,html:`<div><img alt="" width="48" height="60" src="${portrait(p.id)}"><span>${safe(p.name)} · ${role}<br>${safe(p.job)}</span></div>`}
    })
    const order=['지역 대표','주민','구직자','관할 기록']
    people.sort((a,b)=>order.indexOf(a.role)-order.indexOf(b.role))
    const market=v.knownQuotes?.find(m=>m.node===id)
    const stamp=market && (id===v.node&&inSettlement(v)?'실시간':(market.seenWeek??v.week-market.weeksAgo)+'주차 관측 · '+market.weeksAgo+'주 전')
    const names=new Map((v.goods??[]).map(g=>[g.good,g.name]))
    const rows=market?.prices.map(p=>{
      const item=geography?.goods?.[p.good]??names.get(p.good)
      return `<tr><th scope="row">${item?goodsIcon({name:item})+label({name:item}):'상품 #'+p.good}</th><td>${money(p.price)}</td></tr>`
    }).join('')
    return {title:place(site.name)+' · '+kindLabel[site.kind],body:`<div class="siteDetails" tabindex="0" role="region" aria-label="정착지 정보">
      <p>${chain.join(' › ')||[site.continent,site.nation,site.region].filter(Boolean).map(safe).join(' › ')||'소속 미확인'} · ${tags.join(' · ')||'지형 미확인'}</p>
      ${tileDetails(id)}
      <h3>특산품</h3><p>${products||(node?'지정된 특산품 없음':'특산품 미확인')}</p>
      <h3>담당 인물 · ${v.week}주차</h3>
      ${!node&&!local?'<small>인물 배치 미확인</small>':people[0]?.role==='지역 대표'?'':'<small>배치된 지역 대표 없음</small>'}
      <div class="sitePeople">${people.map(p=>p.html).join('')}</div>
      <h3>공개 시설</h3>${listingError?'<small>상장 목록 조회 실패</small>':''}<p>${[...places].join(' · ')||'시설 정보 미확인'}</p>
      ${exchange}
      ${local?'':'<small>그 밖의 시설은 현지에서 확인하세요.</small>'}
      <h3>시세${market?' · '+stamp+' · '+wallet(v,market.currency):''}</h3>
      ${rows?'<table aria-label="관측 상품 가격"><tbody>'+rows+'</tbody></table>':'<p>확인한 시세가 없습니다.</p>'}</div>`}
  }

  function path(view) {
    const {atlas,node:start,story}=view
    if(!inSettlement(view) && !view.journey.active)return []
    if(destination==null) return []
    if(plans[criterion])return plans[criterion].edges.map(i=>atlas.routes[i])
    const outgoing=new Map()
    for(const edge of atlas.routes){
      if(!routeAllowed(edge,story)||!confirmedEdge(view,edge))continue
      if(!outgoing.has(edge.from)) outgoing.set(edge.from,[])
      outgoing.get(edge.from).push(edge)
    }
    const paths=new Map([[start,[]]])
    for(const [id,legs] of paths){
      if(id===destination) return legs
      for(const edge of outgoing.get(id)??[]){
        if(!paths.has(edge.to)) paths.set(edge.to,[...legs,edge])
      }
    }
    return []
  }
  function map(view,focus) {
    const {atlas,node}=view
    const moving=view.journey.active
    const inTown=inSettlement(view)
    const restore=!moving && destination==null && focus==='siteSearch'?browsing:null
    if(restore){zoom=restore.zoom;focus=restore.focus;browsing=null}
    if(moving){
      if(itinerary)resume(view)
      else select(view.journey.destination)
    }
    const local=view.large || !!view.story || atlas.nodes.length>100
    const all=new Map(atlas.nodes.map(n=>[n.id,n]))
    const selected=all.get(destination)
    const way=moving && view.journey.place?.way?.length?view.journey.place.way:null
    // The active tile journey replaces its trade leg. Only later pinned stops still use the book.
    const legs=way && !itinerary?[]:path(view)
    const tradeLegs=way?legs.slice(1):legs
    const neighbors=[...new Set(atlas.routes.filter(r=>r.from===node && r.to!==node).map(r=>r.to))]
    if(legs.length) ringPage=Math.floor(neighbors.indexOf(legs[0].to)/6)
    const rings=Math.max(1,Math.ceil(neighbors.length/6))
    ringPage=Math.min(ringPage,rings-1)
    const slots=[[7,3],[10,3],[9,1],[5,1],[4,3],[5,5],[9,5]]
    const visible=!world && local?[node,...neighbors.slice(ringPage*6,ringPage*6+6)].map(id=>all.get(id)):atlas.nodes
    const points=world?.points??new Map(visible.map((n,i)=>{
      const [col,row]=local?slots[i]:[Math.floor(n.x*14/100),Math.floor(n.y*7/100)]
      return [n.id,{...n,col,row,x:76+col*107+(row%2)*53,y:90+row*93}]
    }))
    const tiles=[]
    if(!world)for(let row=-1;row<=7;row++) for(let col=-1;col<=14;col++){
      const here=[...points.values()].find(n=>n.col===col && n.row===row)
      const sea=(!local && (col===6 || col===7)) || row<0 || row>6 || col<0 || col>13
      const tile=here?.terrain ?? (here?'plains':sea?'water':['pasture','forest','hills','plains'][(col*3+row)%4])
      tiles.push('<img alt="" style="left:'+(22+col*107+Math.abs(row%2)*53)+'px;top:'+(28+row*93)+'px" src="assets/map/terrain/'+tile+'.png">')
    }
    const edgeKey=(from,to,terrain)=>from+':'+to+':'+byWater(terrain)
    const edges=new Map(atlas.routes.map(r=>[edgeKey(r.from,r.to,r.terrain),r]))
    const chosen=new Set(tradeLegs)
    const ports=new Set([...atlas.routes.filter(r=>r.terrain===3).flatMap(r=>[r.from,r.to]),...(geography?.nodes??[]).filter(n=>n.port).map(n=>n.id)])
    const lines=[],highlight=[],course=[]
    let pathMissing=false
    function drawRoute(chain,terrain,active,paired){
      const segments=chain.slice(1).flatMap((b,i)=>world?worldSegments(chain[i],b,world.period):[[chain[i],b]])
      for(const [part,[a,b]] of segments.entries()){
        const cls='road'+terrain+(active?' chosen':'')
        const arrow=(paired && !active)||part!==segments.length-1?'':' marker-mid="url(#direction)"'
        const coords=`${a.x},${a.y} ${(a.x+b.x)/2},${(a.y+b.y)/2} ${b.x},${b.y}`
        const art=world?routeArt(a,b,terrain,active):''
        const casing=world?`<polyline class="track ${cls}" points="${coords}"/>`:''
        const stroke=`<polyline class="${cls}" points="${coords}"${arrow}/>`
        const layer=active?highlight:lines
        layer.push(casing+art+stroke)
      }
    }
    for(const [index,r] of atlas.routes.entries()){
      if(!points.has(r.from)||!points.has(r.to))continue
      const reverse=edges.get(edgeKey(r.to,r.from,r.terrain))
      const paired=!!reverse
      const active=chosen.has(r)
      if(!world && local){
        if(r.from!==node)continue
      }else if(paired && !active && (r.from>=r.to || chosen.has(reverse)))continue
      const from=points.get(r.from),to=points.get(r.to)
      const path=geography?.route_tiles?.[index]
      const route=world?.routePoint && path?.map(world.routePoint)
      // Frame the booked leg even when the engine withholds its tile path.
      if(active && (!moving || !way && r===legs[0])){
        course.push(from,to)
        for(const p of route??[])course.push(p)
      }
      if(!path?.length && (geography?.map_tiles || path && byWater(r.terrain))){
        if(active)pathMissing=true
        continue
      }
      // Two-way roads are already drawn on the tile layer.
      if(world?.tilePoint && geography.map_tiles?.land && !active && paired && r.terrain===0)continue
      drawRoute(route?.length?route:[from,to],r.terrain,active,paired)
    }
    const mapped=way && way[0]===points.get(node)?.tile &&
      way.at(-1)===points.get(view.journey.destination)?.tile && walkPoints(world,way).length>1
    if(mapped){
      for(const index of way)course.push(world.tilePoint(index))
      drawRoute(course,0,true,false)
    }else if(way){
      pathMissing=true
      if(points.has(node) && points.has(view.journey.destination))course.push(points.get(node),points.get(view.journey.destination))
    }
    lines.push(...highlight)
    const width=world?.width??1600,height=world?.height??745
    const currentTile=world?.tilePoint?.(playerPlace?.tile)
    const currentSettlement=inTown && (!currentTile || points.get(node)?.tile===playerPlace.tile)?node:null
    const markers=[...points.values()].map(p=>{
      const label=place(p.name)+(ports.has(p.id)?' · 항구':'')
      const atTown=p.id===currentSettlement
      return `<button ${moving?'disabled':''} id="site${p.id}" data-node="${p.id}" aria-label="${label}" aria-pressed="${p.id===destination}"
        style="left:${p.x}px;top:${p.y}px" class="site ${p.kind} ${ports.has(p.id)?'port ':''}${atTown?'here':''}">
        <img alt="" src="assets/map/towns/${p.kind}.png"><span>${!world && atTown?'현 위치 · ':''}${short(p.name)}</span></button>`
    })
    const quote=view.knownQuotes?.find(m=>m.node===destination)
    const stamp=inTown && destination===node?'실시간':quote?.weeksAgo+'주 전'
    const prices=quote?`<button class="btn" id="routePrices" data-market="${destination}">시세 · ${stamp}</button>`:'<small>시세 미확인</small>'
    const limit=view.journey.waitLimit
    const waitReason=limit==='carrying_goods'?'화물을 실은 상태에서는 대기할 수 없습니다.':
      limit==='week_spent'?'이번 주에는 이미 이동 또는 대기를 선택했습니다.':
      limit==='scenario_unsupported'?'시나리오에서는 대기할 수 없습니다.':''
    const fees=new Map()
    const steps=tradeLegs.map((l,i)=>{
      const fee=geography?.baseFees?.[atlas.routes.indexOf(l)]
      const currency=geography?.nodes[l.from]?.continent
      if(!moving && fee!=null)fees.set(currency,(fees.get(currency)??0n)+BigInt(fee))
      const image=!way && i===0 ? vessel(view,l.terrain)||'assets/scenes/covered-cart.png'
        : 'assets/map/caravans/'+(byWater(l.terrain)?'boat':'cart')+'.png'
      return `<p><img alt="" src="${image}">
        <span>${place(all.get(l.to).name)}</span><b>${['도로','산길','강','바다',window.english?'Trail':'오솔길'][l.terrain]} · ${l.turns}주
        ${moving||fee==null?'':'<br>기본 '+money(fee)}</b></p>`
    })
    const totals=[...fees].map(([i,sum])=>wallet(view,i)+' '+money(sum))
    const following=itinerary && destination===itinerary.stops.at(-1) &&
      legs.length===itinerary.stops.length-1 && legs.every((l,i)=>l.to===itinerary.stops[i+1])
    const stop=way?view.journey.destination:legs[0]?.to
    const next=stop!=null && place(all.get(stop).name)
    if(way){
      const count=way.length-1
      const distance=window.english?'Confirmed route · '+count+(count===1?'&nbsp;step':'&nbsp;steps'):'확정 육로 · '+count+'칸'
      steps.unshift('<p><img alt="" src="assets/map/caravans/cart.png"><span>'+next+'<b>'+
        (mapped?distance:'타일 경로 미공개')+'</b></span></p>')
    }
    const selectedPlan=plans[criterion]
    const oneFare=!moving && !following && legs.length===1 && selectedPlan?.cost!=null && selectedPlan.cost===selectedPlan.nextCost
    const comparison=plans.map((plan,i)=>{
      if(plan.cost==null)return ''
      if(matching(plans,plan.edges)!==i)return ''
      const titles=plans.flatMap((p,j)=>p.cost!=null&&samePath(p.edges,plan.edges)?[['최소 구간','최단 시간','최저 비용','기존 경로'][j]]:[])
      const weeks=plan.edges.reduce((sum,index)=>sum+atlas.routes[index].turns,0)
      return `<button id="plan${i}" data-plan="${i}" aria-pressed="${samePath(plan.edges,selectedPlan?.edges??[])}">
        <strong>${titles.map(t=>'<span>'+t+'</span>').join(' · ')}</strong>
        <span>${plan.edges.length}구간 · ${weeks}주 · ${money(plan.cost)}</span></button>`
    }).join('')
    const book=selected&&!inTown&&!moving?`<aside id="routeBook" class="paper">
      <div class="routeBody" tabindex="0" role="region" aria-label="이동 경로">
      <h2>${place(selected.name)}</h2><div class="siteLinks">${infoButton(selected.id)} ${prices}</div>
      </div><div class="tripControls">${button('closeRoute','장부 닫기')}</div></aside>`:selected?`<aside id="routeBook" class="paper">
      <div class="routeBody" tabindex="0" role="region" aria-label="이동 경로">
      <h2>${icon('compass')} 이동 경로</h2>
      ${oneFare?'':`<p>${arrival&&following?arrival:'출발'} · ${place(view.city)}</p><h3>최종 목적지 · ${place(selected.name)}</h3>`}
      ${next?`<div class="nextStop" role="status" tabindex="-1" id="nextStop">${oneFare?place(view.city):moving?'이동 중':following?'다음 구간':'첫 구간'} → ${next}
        ${moving||oneFare?'':selectedPlan?.nextCost!=null?'<br><span>다음 '+money(selectedPlan.nextCost)+'</span><span>남은 전체 '+money(selectedPlan.cost)+'</span>':' · 예상액 미확인'}</div>`:''}
      <div class="siteLinks">${infoButton(selected.id)} ${prices}</div>
      ${!moving?`<div class="tripOptions"><label><input type="checkbox" id="guards" ${guards?'checked':''}> 호위</label><label><input type="checkbox" id="insurance" ${insurance?'checked':''}> 보험</label></div>`:''}
      ${legs.length&&!moving?`<div class="routeChoices" role="group" aria-label="경로 비교">${comparison || (following?'기존 경로 유지 · 비용 재조회 필요':'경로 비교 불가 · 최소 구간 표시 중')}</div>`:''}
      <div class="legs" tabindex="0" role="region" aria-label="이동 구간">${steps.join('')||'경로 없음'}</div>
      ${legs.length&&!moving?`<p class="routeSummary">${comparison?wallet(view,view.journey.localContinent)+' 환산 · 현재 화물·선박·환율 기준':legs.length+'구간 · '+legs.reduce((sum,l)=>sum+l.turns,0)+'주'}
        ${totals.length && !(oneFare && fees.has(view.journey.localContinent))?'<br>기본 운임 · '+totals.join(' / '):''}</p>`:''}
      ${moving?`<p>이동 중 · ${view.journey.remaining}주 남음</p>
      <p>${tripTiming(view.journey.arrivalWeek)}</p>
      <div class="tripControls">${button('continueTrip','한 주 이동')}${button('waitRoad','한 주 대기',limit!==null)}</div>
      ${waitReason?'<p>'+waitReason+'</p>':''}
      ${mapped?'<canvas id="confirmedPath" width="340" height="190" aria-hidden="true"></canvas>':''}</div>`:
      `<p>${oneFare?'뱃삯·통행료·선택 비용 포함':legs.length?'뱃삯·통행료·선택 비용 포함 · 한 구간씩 출발합니다.':''}</p>
      </div>
      <div class="tripControls">
        ${following&&guards===itinerary.guards&&insurance===itinerary.insurance?
          button('reprice','비용 재계산'):button('pinRoute',itinerary?'경로 변경 적용':'경로 유지',!legs.length)}
        ${itinerary?button('endRoute','안내 종료'):''}
        ${button('closeRoute',itinerary?'목적지 찾기':'장부 닫기')} ${button('depart','한 구간 견적',!legs.length||!!view.story?.ended)}
      </div>`}</aside>`:`<aside class="paper${compact?' compact':''}" id="atlasIndex">
      <h2>목적지 찾기 <button id="toggleIndex" aria-expanded="${!compact}" aria-controls="siteResults">${compact?'목록 펼치기':'접기'}</button></h2>
      ${itinerary?button('resumeRoute','경로 계속 · '+place(all.get(itinerary.stops.at(-1)).name)):''}
      <input id="siteSearch" aria-label="목적지 검색" placeholder="지명 · 번호 · 특산품 · 시설">
      <div class="siteFilters">${Object.keys(filters).map((key,i)=>{
        const title=['특산품','공개 시설','담당 NPC · 직업'][i]
        return `<input id="filter-${key}" aria-label="${title}" placeholder="${title}">`
      }).join('')}<button id="clearFilters">초기화</button></div>
      <small>${view.week}주차 · 모든 조건 일치${listingError?' · 상장 조회 실패':''}</small>
      <div id="siteResults"></div><div class="indexNav"><button id="indexPrev">이전</button><span aria-live="polite"></span><button id="indexNext">다음</button></div>
      </aside>`
    stage.innerHTML=`<div id="land" class="${world?'generated ':local?'localMap ':''}${selected?'reading':''}"><div id="chart" style="width:${width}px;height:${height}px">
      <div class="landTiles">${tiles.join('')}</div>
      <svg viewBox="0 0 ${width} ${height}" aria-hidden="true"><defs><marker id="direction" viewBox="0 0 20 20" refX="10" refY="10" markerWidth="22" markerHeight="22" markerUnits="userSpaceOnUse" orient="auto"><path d="M2 2L18 10L2 18Z" fill="#fff0a1" stroke="#442536" stroke-width="2"/></marker></defs>
        ${world?`<path class="regionLine" d="${world.boundaries.region}"/><path class="nationLine" d="${world.boundaries.border}"/>`:''}
        ${lines.join('')}</svg>
      ${local||world?'':'<div class="continents"><b>아우렐리아</b><b>보레알리스</b></div>'}
      ${markers.join('')}${currentTile?'<span id="atlasPlayer" role="img" aria-label="'+(moving?(window.english?'Origin':'출발지'):'현 위치')+'" data-tile="'+playerPlace.tile+
        '" style="left:'+currentTile.x+'px;top:'+currentTile.y+'px"></span>':''}</div></div>${book}`
    const chart=stage.querySelector('#chart')
    if(world){
      chart.dataset.worldSeed=world.seed
      chart.querySelector('.landTiles').append(world.canvas)
      const inset=document.getElementById('confirmedPath')
      if(inset)drawWalkMap(inset,world,way)
      const land=chart.parentElement
      land.insertAdjacentHTML('afterend',`<div class="mapKey inset">
        <div id="siteCaption"></div><span class="borderKey">국경</span><span class="regionKey">지역 경계</span>
        <span class="roadKey"><img alt="" src="assets/map/caravans/cart.png">육로</span>
        <span class="seaKey"><img alt="" src="assets/map/caravans/boat.png">해로</span>
        <span class="${pathMissing?'missingKey':'chosenKey'}">${pathMissing?'타일 경로 미공개':'선택 경로'}</span>${world.tilePoint?'<span class="worksKey">이어진 선은 도로 · 점은 시설과 공사 · 밝은 길은 포장</span>':''}</div>`)
      const caption=stage.querySelector('#siteCaption')
      const describe=p=>{
        if(!p)return
        const nation=all.get(p.nationId)?.name||p.nation
        const region=all.get(p.regionId)?.name||p.region
        const area=[...new Set([nation,region].filter(name=>name && name!==p.name))].map(place)
        const status=p.id===currentSettlement?'현 위치':p.id===destination?'목적지':kindLabel[p.kind]
        caption.innerHTML=[status+' #'+p.id,place(p.name),ports.has(p.id)?'항구':'',...area].filter(Boolean).join(' · ')
      }
      const update=e=>{
        const site=e?.target.closest('.site')
        describe(points.get(site?Number(site.dataset.node):destination)??points.get(node))
      }
      chart.addEventListener('pointerover',update)
      chart.addEventListener('focusin',update)
      chart.onpointerleave=()=>update()
      chart.addEventListener('focusout',()=>update())
      update()
      if(territory && world.tilePoint)bindTerritories({
        chart,world,territory,nodes:geography.nodes,tiles:geography.map_tiles,reach:geography.reach,name:id=>area(null,id),
        centre:points.get(destination)?.tile??playerPlace?.tile??points.get(node)?.tile,
        pan:p=>position(p),story:view.story
      })
    }else if(fallback){
      stage.insertAdjacentHTML('beforeend','<div class="mapFallback" role="status">지형 생성 실패 · 경로 개략도 표시 중</div>')
    }
    {
      const targets=new Set([view.board.lot?.node,...(view.board.requests??[]).map(r=>r.node)])
      if(!selected){
        const input=stage.querySelector('#siteSearch')
        input.value=query
        const toggle=stage.querySelector('#toggleIndex')
        toggle.onclick=()=>{
          compact=!compact
          stage.querySelector('#atlasIndex').classList.toggle('compact',compact)
          toggle.setAttribute('aria-expanded',String(!compact))
          toggle.textContent=compact?'목록 펼치기':'접기'
        }
        const prev=stage.querySelector('#indexPrev'), next=stage.querySelector('#indexNext')
        const normalize=value=>(window.translateEnglish??String)(String(value)).normalize('NFC').toLowerCase().trim()
        const sorted=atlas.nodes.slice().sort((a,b)=>Number(targets.has(b.id))-Number(targets.has(a.id)))
        const index=sorted.map(n=>{
          const geo=geography?.nodes[n.id]
          const here=n.id===currentSettlement?view.settlement:null
          const sites=publicSites(view,n.id,geo,here)
          if(ports.has(n.id))sites.add('항구')
          if(n.internationalBank)sites.add('국제은행')
          const products=(geo?.specialties??[]).map(name=>label({name}))
          const people=locals(geo?.key??here?.nodeKey??'').map(p=>{
            return safe(p.name+' · '+p.job+' · '+roleOf(p))
          })
          const fields={products,sites:[...sites],people}
          const terms=[safe(n.name),place(n.name),String(n.id),kindLabel[n.kind],...Object.values(fields).flat()]
          return {n,fields,terms:terms.map(normalize)}
        })
        function results(){
          const key=normalize(query)
          const active=Object.entries(filters).filter(([,v])=>v.trim()).map(([k,v])=>[k,normalize(v)])
          const matches=index.filter(({terms,fields})=>terms.some(t=>t.includes(key)) &&
            active.every(([k,v])=>fields[k].some(t=>normalize(t).includes(v))))
          const count=Math.max(1,Math.ceil(matches.length/5))
          resultPage=Math.min(resultPage,count-1)
          stage.querySelector('#siteResults').innerHTML=matches.slice(resultPage*5,resultPage*5+5).map(({n,fields})=>{
            const hit=active.map(([k,v])=>fields[k].find(t=>normalize(t).includes(v)))
            const hint=hit.join(' / ')||(key&&Object.values(fields).flat().find(t=>normalize(t).includes(key)))||fields.sites[0]
            return `<button id="result${n.id}" data-node="${n.id}"><small>${view.board.lot?.node===n.id?'납품처 · ':targets.has(n.id)?'의뢰 · ':''}${kindLabel[n.kind]} #${n.id}${hint?' · '+hint:''}</small>${place(n.name)}</button>`}).join('') || '검색 결과가 없습니다.'
          prev.disabled=resultPage===0
          next.disabled=resultPage===count-1
          stage.querySelector('.indexNav span').textContent=matches.length+'곳 · '+(resultPage+1)+' / '+count
        }
        const inputs=[input,...stage.querySelectorAll('.siteFilters input')]
        stage.querySelector('#clearFilters').onclick=()=>{
          for(const field of inputs)field.value=''
          for(const k in filters)filters[k]=''
          query='';resultPage=0;results();input.focus()
        }
        for(const field of inputs){
          const changed=()=>{
            if(compact)toggle.click()
            if(field===input)query=field.value
            else filters[field.id.slice(7)]=field.value
            resultPage=0;results()
          }
          if(field!==input)field.value=filters[field.id.slice(7)]
          let imeComposing=false
          field.addEventListener('compositionstart',()=>{imeComposing=true})
          field.addEventListener('compositionend',()=>{imeComposing=false;changed()})
          field.oninput=e=>{if(imeComposing || e.isComposing) return;changed()}
          field.onkeydown=e=>{
            if(imeComposing || e.isComposing || e.keyCode===229)return
            if(e.key==='Enter' || e.key==='ArrowDown'){
              e.preventDefault()
              if(compact)toggle.click()
              const first=stage.querySelector('#siteResults button')
              if(e.key==='ArrowDown')first?.focus()
              else if(!e.repeat) first?.click()
            }
          }
        }
        prev.onclick=()=>{resultPage--;results()}
        next.onclick=()=>{resultPage++;results()}
        results()
      }
      if(local&&!world)stage.insertAdjacentHTML('beforeend',`<div class="ringNav">직행 목적지 ${neighbors.length}곳 · 경로 개략도
        ${rings>1 && !selected?`<button id="ringPrev" ${ringPage?'':'disabled'}>이전</button>${ringPage+1} / ${rings}<button id="ringNext" ${ringPage+1===rings?'disabled':''}>다음</button>`:''}</div>`)
      for(const b of stage.querySelectorAll('.ringNav button')) b.onclick=()=>{ringPage+=b.id==='ringPrev'?-1:1;map(view)}
    }
    const left=446
    const viewport=world?745-(stage.querySelector('.mapKey')?.offsetHeight||84):745
    const fit=Math.min((1600-left)/width,viewport/height)
    const zooming=focus==='larger' || focus==='smaller'
    const manual=!!world && !!camera && (zooming ||
      camera.manual && camera.destination===destination && samePath(legs,camera.legs))
    let scale=world?Math.max(fit,manual && !zooming?camera.scale:zoom):zoom*0.72
    let frame
    if(world && !manual && focus!=='locate' && course.length){
      let west=width,east=0,north=height,south=0
      for(const p of course){
        west=Math.min(west,p.x)
        east=Math.max(east,p.x)
        north=Math.min(north,p.y)
        south=Math.max(south,p.y)
      }
      scale=Math.max(fit,Math.min(scale,(1600-left-144)/Math.max(1,east-west),(viewport-124)/Math.max(1,south-north)))
      frame={x:(west+east)/2,y:(north+south)/2}
    }
    const draggable=world?scale>fit:zoom>1
    chart.classList.toggle('overview',!!world && scale<0.7)
    let x,y,drag
    function pan(dx,dy){
      // Every other tile row starts later or ends earlier: keep those gaps out of sight.
      const min=1600-(width-(world?27:0))*scale,max=left-(world?81:0)*scale,bottom=viewport-height*scale
      x=min>=max?(min+max)/2:Math.max(min,Math.min(max,dx))
      y=bottom>=0?bottom/2:Math.max(bottom,Math.min(0,dy))
      chart.style.transform='translate('+x+'px,'+y+'px) scale('+scale+')'
      camera={x:((1600+left)/2-x)/scale,y:(viewport/2-y)/scale,scale,destination,legs,manual:manual||!!drag}
    }
    const position=p=>pan((1600+left)/2-p.x*scale,viewport/2-p.y*scale)
    const centre=world?(!moving?points.get(destination):null)??currentTile??points.get(node):
      points.get(local?node:(moving?view.journey.destination:destination))??points.get(node)
    position(restore?.camera??(manual?camera:frame??centre))
    // Moving the map under a mouse press would lose the click.
    let pressed=Boolean(restore)
    chart.addEventListener('pointerdown',()=>{pressed=true;setTimeout(()=>{pressed=false})})
    // No onfocusin property exists: only a listener receives this event.
    chart.addEventListener('focusin',e=>{
      const p=points.get(Number(e.target.dataset.node))
      if(!p || !draggable || pressed)return
      const px=x+p.x*scale,py=y+p.y*scale
      if(e.target.matches(':focus-visible') || px<left+50 || px>1550 || py<50 || py>viewport-50)position(p)
    })
    chart.onpointerdown=e=>{
      if(!draggable || e.target.closest('button') || e.button!==0) return
      e.preventDefault()
      chart.setPointerCapture(e.pointerId)
      drag={x,y,px:e.clientX,py:e.clientY}
    }
    chart.onpointermove=e=>{
      if(!drag) return
      const ratio=1600/stage.getBoundingClientRect().width
      pan(drag.x+(e.clientX-drag.px)*ratio,drag.y+(e.clientY-drag.py)*ratio)
    }
    chart.onlostpointercapture=()=>{drag=null}
    chart.style.cursor=draggable?'grab':'default'
    if(focus && stage.querySelector('#routeBook'))document.getElementById(focus)?.scrollIntoView({block:'nearest'})
    // Returning to the origin puts the keyboard on it, not on the button.
    const target=document.getElementById((focus==='locate'?null:focus) ?? (moving?'continueTrip':following?'nextStop':selected?'closeRoute':'site'+node))
    target?.focus({preventScroll:true})
    pressed=false
    if(restore && target?.closest('#siteResults'))target.scrollIntoView({block:'nearest'})
    if(!focus && selected)stage.querySelector('.routeBody').scrollTop=0
  }
  function scenery(view,backdrop=stage){
    const here=view.atlas.nodes.find(n=>n.id===view.node)
    const node=geography?.nodes[here.id]
    const sea=view.atlas.routes.some(r=>r.terrain===3 && (r.from===here.id || r.to===here.id))
    const port=node?.port??sea
    // A port can lack a sea route. Only connected docks show boarding equipment.
    backdrop.dataset.sea=String(sea)
    backdrop.dataset.scenery=!view.large && (!sea || node?.port) ? node?.key??'' : ''
    backdrop.dataset.specialties=node?.specialties?.join(' ')??''
    // A village's terrain label can differ from the tile where the player arrived.
    const tiles=geography?.map_tiles
    const storyTile=view.story && playerPlace?.node===here.id && !playerPlace.on_the_road ? playerPlace.tile : undefined
    const tile=view.journey?.place?.tile??storyTile
    const ground=tiles?.node[tile]===here.id ? tiles.terrain[tile] : ''
    backdrop.dataset.ground=ground
    if(window.v44Places){
      backdrop.dataset.setting=window.v44Places.setting(here,geography,port)
      const file=view.large||view.story ? window.v44Places.regionalScene(here,node,ground,tiles?.river?.[tile],sea) : ''
      backdrop.style.setProperty('--square',file?'url('+file+')':'')
      backdrop.style.setProperty('--square-y',file?'82%':'')
    }
    return {here,node,sea,port}
  }
  function city(view,focus){
    const {localListings}=view.atlas
    const paging=focus==='older'||focus==='more'
    const {here,node,sea,port}=scenery(view)
    const products=specialties(node)
    const last=Math.max(0,Math.ceil(localListings.length/5)-1)
    directory=Math.min(directory,last)
    stage.innerHTML=`<div class="townSign ${port?'coast':here.kind}">
      <img alt="" src="assets/map/towns/${here.kind}.png">
      <div><small>${kindLabel[here.kind]}${sea?' · 바닷길 연결':port?' · 항구':''}${(node?.international??here.internationalBank)?' · 국제은행':''}</small>
      <strong>${place(view.city)}</strong></div>${window.v44Places?.harvestLink(view,button,harvest)??''}</div>
      <div class="cityPanel paper" tabindex="0" role="region" aria-label="정착지 정보">
      <h2>${icon('home')} ${place(view.city)}</h2>
      <div class="siteLinks">${infoButton(here.id)} <small>${[place(here.nation||''),short(here.region||'')].filter(Boolean).join('<br>')}</small></div>
      <div class="townActions">${button('market',icon('market')+'시장 들어가기')}
      ${!view.story?.ended && inSettlement(view) && view.settlement ? button('locals','현지 인물') : ''}</div>
      ${window.v44Places?.stops(view)??''}
      ${products?'<h3>특산품</h3><div class="localGoods">'+products+'</div>':''}
      ${localListings.length?`<details class="shareNotice"${paging?' open':''}>
        <summary>주식 상장 시설 ${localListings.length}곳</summary>
        <div class="businessList">${localListings.slice(directory*5,directory*5+5).map(f=>
          '<div>'+safe(window.names43?.facilityName(f.name)??f.name)+' <small>제'+f.facility+'호</small></div>').join('')}</div>
        ${last?`<div class="pagination">${button('older','이전',!directory)} ${directory+1} / ${last+1} ${button('more','다음',directory===last)}</div>`:''}
      </details>`:'<p class="shareNotice">주식 상장 시설 없음</p>'}
      ${tileDetails(here.id,true)}</div>
      ${window.v44Places?.frontage(view,safe)??''}`
    const list=stage.querySelector('details.shareNotice')
    for(const detail of stage.querySelectorAll('details.shareNotice,.tileFacts details')){
      detail.ontoggle=()=>{if(detail.open)detail.scrollIntoView({block:'nearest'})}
    }
    const target=document.getElementById(focus)??document.getElementById('market')
    const guilds=target?.closest('.guildDoors')
    if(guilds)guilds.open=true
    if(paging && target?.disabled)list.querySelector('button:enabled')?.focus()
    else target?.focus()
  }
  return {place,area,map,city,scenery,prepare,details,wallet,refresh,select,
    pin,resume,follow,clearTrip,tileName,
    get harvest(){return harvest},
    workName,
    get districts(){return {territory,world,nodes:geography?.nodes??[],tiles:geography?.map_tiles,reach:geography?.reach}},
    drawWalk:(canvas,tiles)=>drawWalkMap(canvas,world,tiles),
    products:id=>geography?.nodes[id]?.specialties??[],
    isMine:key=>(geography?.mines??['solith_mine','argen_mine']).includes(key),
    itinerary:()=>itinerary,
    repriceOptions(){
      const options={destination,guards,insurance}
      if(itinerary?.stops.at(-1)===destination)options.stops=itinerary.stops
      return options
    },
    updatePlans(v,choices,options){
      const edges=plans[criterion]?.edges
      const isSaved=options.stops && edges && samePath(edges,savedEdges(v))
      select(options.destination,choices,options)
      if(isSaved){
        if(guards===itinerary.guards && insurance===itinerary.insurance)retained=choices
        const index=matching(choices,edges)
        if(index<0){plans=[{edges}];criterion=0}
        else criterion=index
      }
    },
    choose(i){criterion=i},
    destination:()=>destination,
    remember(focus){if(destination==null)browsing={camera,zoom,focus}},
    reset(){camera=null;browsing=null;select(null);for(const k in filters)filters[k]='';zoom=1;directory=0;query='';resultPage=ringPage=0},


    travelLeg,vessel,
    firstLeg(view){return path(view)[0]?.to},
    scale(delta){
      const current=world && camera?camera.scale:zoom
      zoom=Math.max(world?0:1,Math.min(2,current+delta))
    },
    page(delta){directory+=delta}
  }
}

// Map, travel, chapters, people and saves in the built page against the real session.
// Needs `npm run build` and V44_CHROMIUM. Usage: node world-live.cjs [group ...]
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const {Bridge,Desk,patience} = require('./live-desk.cjs')
const {Trial} = require('./commands-live.cjs')
const {format:money} = require('./money.js')

const slots = dir=>fs.readdirSync(dir).filter(f=>f.endsWith('.slot')).sort()
const read = (dir,name)=>fs.readFileSync(path.join(dir,name))

function hasNationalBorder({map_tiles:tiles,nodes}){
  if(!tiles){
    const nations=nodes.filter(n=>n.level===1).map(n=>n.continent)
    return new Set(nations).size<nations.length
  }
  if(!tiles.land)return false
  const {cols,rows,wrap}=tiles
  const nations=tiles.land.holder.map(id=>{
    const holder=nodes[id]
    return holder?.level===2?holder.parent:holder?.id
  })
  return nations.some((nation,tile)=>{
    if(nation==null)return false
    const row=Math.floor(tile/cols),col=tile%cols
    const below=col+(row%2===0?-1:1)
    return [[row,col+1],[row+1,col],[row+1,below]].some(([r,c])=>{
      if(r>=rows || (!wrap && (c<0 || c>=cols)))return false
      const other=nations[r*cols+(c+cols)%cols]
      return other!=null && other!==nation
    })
  })
}

async function assertMapPlacement(page,geo,atlas){
  const drawn=await page.evaluate(()=>({
    sites:[...document.querySelectorAll('#chart .site')].map(n=>Number(n.dataset.node)),
    ports:[...document.querySelectorAll('#chart .site.port')].map(n=>Number(n.dataset.node)),
    nation:document.querySelector('.nationLine')?.getAttribute('d')?.length??0
  }))
  const ordered=values=>values.sort((a,b)=>a-b)
  const towns=geo.nodes.filter(n=>n.level===3 || n.level===4).map(n=>n.id)
  const anchored=geo.map_tiles?new Set(geo.map_tiles.node.filter(id=>id>=0)):null
  if(anchored)assert.deepEqual(towns.filter(id=>!anchored.has(id)),[],'settlements missing a tile')
  const sites=anchored?[...new Set([...towns,...anchored])]:atlas.nodes.map(n=>n.id)
  const ports=geo.nodes.filter(n=>n.port && (anchored || sites.includes(n.id))).map(n=>n.id)
  assert.deepEqual(ordered(drawn.sites),ordered(sites),'map marker IDs')
  assert.deepEqual(ordered(drawn.ports),ordered(ports),'map port IDs')
  assert.equal(drawn.nation>0,hasNationalBorder(geo),'map nation border')
  return {sites:drawn.sites.length,ports:drawn.ports.length,nation:drawn.nation}
}

class Atlas {
  constructor(desk){ this.desk=desk; this.page=desk.page }
  rpc(op,payload={}){ return this.page.evaluate(([op,p])=>window.gamePort.rpc(op,p),[op,payload]) }

  // Independent shortest path over the same directed routes.
  best(view,goal,step){
    const best = new Map([[view.node,0]])
    const queue = [view.node]
    while(queue.length){
      queue.sort((a,b)=>best.get(a)-best.get(b))
      const at = queue.shift()
      if(at===goal) return best.get(at)
      for(const r of this.out.get(at)??[]){
        const next = best.get(at)+step(r)
        if(next<(best.get(r.to)??Infinity)){ best.set(r.to,next); queue.push(r.to) }
      }
    }
    return null
  }

  async structure(view,continents){
    const {atlas} = view
    const geo = this.geo = await this.rpc('geography')
    this.out = new Map()
    for(const r of atlas.routes) this.out.set(r.from,[...(this.out.get(r.from)??[]),r])
    const ids = new Set(atlas.nodes.map(n=>n.id))
    for(const n of atlas.nodes){
      const g = geo.nodes[n.id]
      assert.equal(g.id,n.id)
      if(n.kind!=='continent') assert(g.parent>=0,'no parent '+n.id)
      assert.equal(['continent','nation','region','city','village'][g.level],n.kind)
    }
    assert.equal(geo.baseFees.length,atlas.routes.length)
    const sea = atlas.routes.filter(r=>r.terrain===3)
    for(const r of atlas.routes){
      assert(ids.has(r.from) && ids.has(r.to),'route to a hidden place')
      const crosses = geo.nodes[r.from].continent!==geo.nodes[r.to].continent
      if(r.terrain===3) assert(geo.nodes[r.from].port && geo.nodes[r.to].port,'sea route without ports')
      else assert(!crosses,'land route across continents')
    }
    assert.equal(new Set(geo.nodes.map(n=>n.continent)).size,continents)
    // Every town can be reached, so no continent is cut off.
    const seen = new Set([view.node]), stack = [view.node]
    while(stack.length) for(const r of this.out.get(stack.pop())??[]) if(!seen.has(r.to)){ seen.add(r.to); stack.push(r.to) }
    const towns = atlas.nodes.filter(n=>['city','village'].includes(n.kind))
    assert.deepEqual(towns.filter(n=>!seen.has(n.id)).map(n=>n.name),[])
    const placement = await assertMapPlacement(this.page,geo,atlas)
    const drawn = await this.page.evaluate(()=>({
      region:document.querySelector('.regionLine')?.getAttribute('d').length,
      sea:document.querySelectorAll('polyline.road3').length, land:document.querySelectorAll('polyline[class^="road"]:not(.road3)').length,
      canvas:!!document.querySelector('#land.generated canvas')
    }))
    assert(drawn.canvas && drawn.region,JSON.stringify(drawn))
    if(geo.route_tiles)assert.equal(drawn.sea,0,'no engine path for a sea route')
    if(!geo.map_tiles) assert(drawn.land,JSON.stringify(drawn))
    return {nodes:atlas.nodes.length,routes:atlas.routes.length,sea:sea.length,...drawn,...placement}
  }

  async listed(){
    const text = await this.page.innerText('.indexNav span')
    return Number(/^(\d+)곳/.exec(text)[1])
  }
  async filters(view){
    const {page} = this
    const names = await page.evaluate(()=>window.names43?Object.keys(window.names43):[])
    assert(names.length)
    const counts = {}
    const product = this.geo.nodes.flatMap(n=>n.level>=3?n.specialties:[])[0]
    const label = await page.evaluate(id=>window.names43.goodName(id),product)
    const expected = view.atlas.nodes.filter(n=>this.geo.nodes[n.id].specialties.includes(product)).length
    await page.fill('#filter-products',label)
    counts.product = [label,await this.listed(),expected]
    assert(counts.product[1]>=expected && expected>0,JSON.stringify(counts))
    await page.click('#clearFilters')
    await page.fill('#filter-sites','항구')
    counts.ports = [await this.listed(),view.atlas.nodes.filter(n=>this.geo.nodes[n.id].port).length]
    assert.equal(counts.ports[0],counts.ports[1])
    await page.fill('#filter-sites','국제은행')
    counts.international = [await this.listed(),view.atlas.nodes.filter(n=>this.geo.nodes[n.id].international).length]
    assert.equal(counts.international[0],counts.international[1])
    await page.click('#clearFilters')
    await page.fill('#filter-people','대표')
    counts.people = await this.listed()
    await page.fill('#filter-people','없는 사람')
    assert.equal(await this.listed(),0)
    await page.click('#clearFilters')
    return counts
  }

  async choose(id){
    if(await this.page.locator('#closeRoute').count()) await this.desk.click('#closeRoute')
    await this.page.click('#clearFilters')
    await this.page.fill('#siteSearch',String(id))
    while(!await this.page.locator('#siteResults [data-node="'+id+'"]').count()) await this.page.click('#indexNext')
    await this.page.click('#siteResults [data-node="'+id+'"]')
    await this.desk.idle()
    await this.page.waitForSelector('#routeBook')
  }

  // The three objectives, compared with an independent search and with every alternative shown.
  async objectives(view,goal){
    await this.choose(goal)
    const plans = await this.rpc('mapRoutes',{destination:goal,guards:false,insurance:false})
    const cost = p=>({legs:p.edges.length,weeks:p.edges.reduce((n,e)=>n+view.atlas.routes[e].turns,0),coins:Number(p.cost)})
    const [legs,weeks,coins] = plans.map(cost)
    assert.equal(legs.legs,this.best(view,goal,()=>1))
    assert.equal(weeks.weeks,this.best(view,goal,r=>r.turns))
    assert(coins.coins<=Math.min(legs.coins,weeks.coins))
    for(const p of plans){
      let at = view.node
      for(const e of p.edges){ assert.equal(view.atlas.routes[e].from,at); at = view.atlas.routes[e].to }
      assert.equal(at,goal)
    }
    // Objectives with one route share one button.
    const first = p=>plans.findIndex(q=>String(q.edges)===String(p.edges))
    assert.equal(await this.page.locator('.routeChoices [data-plan]').count(),new Set(plans.map(first)).size)
    const shown = []
    for(const p of plans) shown.push(await this.page.innerText('#plan'+first(p)))
    for(const [i,c] of [legs,weeks,coins].entries())
      assert(shown[i].includes(c.legs+'구간 · '+c.weeks+'주 · '+money(plans[i].cost,false)),shown[i])
    return {legs,weeks,coins,plans}
  }

  async ride(){
    while((await this.desk.view()).journey.active){
      await this.desk.click('#continueTrip')
      await this.desk.click('#advance')
    }
  }

  // Several legs: kept, saved and restored on the road, stop by stop, repriced, changed.
  async tour(view,goal,load){
    const {desk,page} = this
    const {plans} = await this.objectives(view,goal)
    const pick = plans.findIndex(p=>p.edges.length>=2)
    assert(pick>=0,'needs two legs')
    await desk.click('#plan'+pick)
    await desk.click('#pinRoute')
    const stops = [view.node,...plans[pick].edges.map(e=>view.atlas.routes[e].to)]
    const done = {stops}
    await desk.click('#depart')
    await desk.doubleClick('#travel')
    let now = await desk.view()
    assert.equal(now.journey.active,true)
    assert.equal(now.journey.destination,stops[1])
    await desk.keep()
    await desk.title()
    await desk.begin(load)
    const back = await desk.view()
    assert.deepEqual(back,now)
    assert.equal(back.journey.destination,stops[1])
    done.restored = (await page.innerText('#routeBook')).includes('이동 중')
    assert(done.restored)
    await this.ride()
    now = await desk.view()
    assert.equal(now.node,stops[1])
    const book = await page.innerText('#routeBook')
    assert(book.includes('경유지 도착') && book.includes('다음 구간'),book.slice(0,200))
    const ask = desk.bridge.log.length
    await desk.click('#reprice')
    assert(desk.bridge.log.slice(ask).some(r=>r.op==='mapRoutes' && r.payload.stops?.length===stops.length-1),'reprice asks for the remaining stops')
    // Looking at another town keeps the plan until the change is confirmed.
    const other = this.out.get(now.node).map(r=>r.to).find(id=>!stops.includes(id)) ?? stops[0]
    await this.choose(other)
    assert((await page.innerText('#pinRoute')).includes('경로 변경 적용'))
    await desk.click('#closeRoute')
    await desk.click('#resumeRoute')
    assert((await page.innerText('#nextStop')).includes('다음 구간'))
    await this.choose(other)
    await desk.click('#pinRoute')
    await desk.click('#depart')
    await desk.click('#travel')
    await this.ride()
    assert.equal((await desk.view()).node,other)
    done.changedTo = other
    done.notice = await desk.notice()
    assert(done.notice.includes('최종 목적지'),done.notice)
    return done
  }
}

// Weekly play of a chapter with the page's own buttons.
class Chapter {
  constructor(desk,id){ this.desk=desk; this.page=desk.page; this.id=id }
  async open(){
    await this.page.click('#stories')
    await this.page.click('[data-story="'+this.id+'"]')
    await this.page.waitForSelector('.storyPages',{timeout:40*patience})
    await this.page.evaluate(()=>document.fonts.ready.then(()=>{}))
    const fits=await this.page.locator('.storyPages>div').evaluateAll(panes=>
      panes.map(p=>p.scrollWidth<=p.clientWidth+1 && p.scrollHeight<=p.clientHeight+1))
    assert.deepEqual(fits,[true,true],'Chapter '+this.id+' goals and introduction must fit')
    return this.desk.view()
  }
  async toMap(){
    if((await this.desk.view()).story.ended) return false
    await this.desk.world()
    return true
  }
  async order(side,name,qty){
    const {desk,page} = this
    if(!await this.toMap()) return null
    await desk.click('#city')
    await desk.click('#market')
    await desk.click('#'+side+'Mode')
    const {good} = (await desk.view()).goods.find(g=>g.name===name)
    // Sold-out goods are listed only with the stock filter off.
    if(await page.locator('#inStock').count()) await page.uncheck('#inStock')
    while(!await page.locator('#item'+good).count()){
      if(await page.locator('#next:disabled').count()) return null
      await desk.click('#next')
    }
    await desk.click('#item'+good)
    await page.fill('#qty',String(qty))
    await desk.click('#preview')
    if(!await desk.dialog().count()) return null
    await desk.doubleClick('#'+side)
    return (await desk.view()).ledger.at(-1)
  }
  async hop(name,guards=false){
    const {desk} = this
    if(!await this.toMap()) return
    const target = (await desk.view()).atlas.nodes.find(n=>n.name===name).id
    await new Atlas(desk).choose(target)
    if(guards){ await desk.click('#guards'); await desk.click('#insurance') }
    await desk.click('#depart')
    await desk.click('#travel')
    while((await desk.view()).journey.active) await this.week()
    assert.equal((await desk.view()).node,target)
  }
  async week(){
    if((await this.desk.view()).story.ended) return false
    await this.desk.nextWeek()
    return true
  }
  async counter(op,value){
    const {desk,page} = this
    if(!await this.toMap()) return
    await desk.counter(op)
    await desk.click('#do'+op)
    if(value!=null){
      const units = page.locator('#units')
      await units.fill(await units.getAttribute('data-money-minimum')==null?String(value):money(value,false))
    }
  }
  async commit(){
    const {desk} = this
    await desk.click('#previewCounter')
    assert(await desk.dialog().count(),await desk.notice())
    await desk.doubleClick('#counter')
  }
  // Closed in the middle and resumed, the chapter goes on from the same week.
  async resume(){
    const {desk,page} = this
    const before = await desk.view()
    await desk.keep()
    await desk.bridge.send({restart:true})
    await desk.title()
    await page.click('#stories')
    await page.click('#storyResume')
    await page.waitForSelector('.storyPages',{timeout:40*patience})
    assert.deepEqual(await desk.view(),before)
  }
  async finish(weeks){
    while(await this.week());
    const {story,week} = await this.desk.view()
    assert.equal(story.ended,true)
    assert.equal(story.statement.weeks,weeks)
    const text = await this.page.innerText('.storyDesk')
    assert(text.includes('최종 결산') && text.includes('순이익'))
    assert(!/\bk\dn\d|@mid|\{\w+\}/.test(text),'raw keys: '+text.slice(0,300))
    assert((await this.desk.refusal('advance',{})).includes('종료'))
    return {week,goals:story.objectives.map(o=>[o.text.slice(0,50),o.done]),profit:story.statement.net_profit}
  }
}

async function fit(desk,large){
  const atlas = new Atlas(desk)
  const trial = new Trial(desk,'normal')
  await desk.begin(large?'startLarge':'start')
  const opening = await desk.view()
  assert.equal(opening.large===true,large)
  const goods = opening.goods.filter(g=>g.stock>=3 && g.price>0 && g.price*3<=opening.balance)
  const foods = goods.filter(g=>/^(cheese|pickles|bread|porridge|salt_fish|sausage)@/.test(g.name))
  const cargo = [...foods,...goods.filter(g=>!foods.includes(g))].slice(0,4)
  assert(cargo.length,'no available purchase in the opening market')
  for(const g of cargo) assert(await trial.trade('buy',g.good,3,{bad:false}),trial.rows.at(-1).error)
  const neighbors = opening.atlas.routes.filter(r=>r.from===opening.node).sort((a,b)=>a.turns-b.turns)
  let destination
  for(const edge of neighbors){
    const quote = await atlas.rpc('previewTravel',{destination:edge.to,guards:false,insurance:false}).catch(()=>null)
    if(quote?.affordable && !quote.refusal){ destination=edge.to; break }
  }
  assert(destination!=null,'no affordable departure from the opening market')
  await trial.go(destination,{record:true})
  await trial.arrive()
  assert.equal((await desk.view()).node,destination)
  // Buyers bid only for what they lack and can pay for, so a quiet market may need another week.
  let sale
  for(;;){
    for(const g of cargo){
      const board = sale?null:await atlas.rpc('tradeBoard',{good:g.good}).catch(()=>null)
      if(board?.saleable>0) sale=await trial.trade('sell',g.good,1,{bad:false})
    }
    if((await desk.view()).week>=opening.week+4) break
    await desk.nextWeek()
  }
  await desk.keep()
  const before = await desk.view()
  const enter = async()=>{
    await desk.world()
    await desk.click('#city')
    await desk.click('#market')
    return desk.page.innerText('#stage')
  }
  const market = await enter()
  await desk.bridge.send({restart:true})
  await desk.title()
  await desk.begin(large?'loadLarge':'load')
  assert.deepEqual(await desk.view(),before)
  assert.equal(await enter(),market)
  const result = {weeks:before.week-opening.week,bought:cargo.length,arrived:destination,
    sold:sale?1:0,restoredView:true,restoredMarket:true}
  assert(sale,JSON.stringify(result)+' · '+(trial.rows.at(-1).error??'no funded bid'))
  return result
}

async function atlasTiles(desk,large){
  await desk.begin(large?'startLarge':'start')
  const atlas = new Atlas(desk)
  const opening = await desk.view()
  const geo = await atlas.rpc('geography')
  const {map_tiles:tiles,player_place:home} = geo
  const dataset = large?'fullscale':'free'
  const [header,,...rows] = fs.readFileSync(path.join(__dirname,'../../../data',dataset,'map_tiles.csv'),'utf8').trimEnd().split(/\r?\n/)
  const [,cols,height] = header.match(/cols=(\d+) rows=(\d+)/).map(Number)
  assert.equal(tiles.cols,cols)
  assert.equal(tiles.rows,height)
  const terrain = ['plains','pasture','forest','hills','mountain','coast','water']
  const ids = new Map(geo.nodes.map(n=>[n.key,n.id]))
  for(const row of rows){
    const [q,r,ground,river,node,holder,,flow,shore] = row.split(',')
    const tile = Number(r)*cols+Number(q)+Math.floor(Number(r)/2)
    assert.equal(tiles.terrain[tile],terrain.indexOf(ground))
    assert.equal(tiles.node[tile],ids.get(node)??-1)
    assert.equal(tiles.river[tile],river==='1')
    assert.equal(tiles.land.holder[tile],ids.get(holder)??-1)
    const {road,paving:packed,road_joins:joins,water}=tiles.land
    const grade=road[tile],paving=packed[tile]
    assert(Number.isInteger(grade) && grade>=0 && grade<=3)
    assert(Number.isInteger(paving) && paving>=0 && paving<=(grade>=2?4:0))
    assert(Number.isInteger(joins[tile]) && joins[tile]>=0 && joins[tile]<64)
    assert(Number.isInteger(water[tile]) && (ground==='water'?water[tile]>=0:water[tile]===-1))
    assert.equal(tiles.land.flow[tile],flow===''?-1:Number(flow))
    assert.equal(tiles.land.shore[tile],shore==='1')
  }
  assert(tiles.land.works.some(w=>w.finished && w.tiles.length))
  assert.equal(tiles.node[home.tile],opening.node)
  const {page} = desk
  assert.equal(await page.locator('#chart').getAttribute('data-world-seed'),'engine')
  await assertMapPlacement(page,geo,opening.atlas)
  assert.equal(await page.locator('#atlasPlayer').getAttribute('data-tile'),String(home.tile))
  assert(await page.locator('.regionLine').getAttribute('d'))
  assert.equal(await page.locator('#chart canvas').count(),1)
  assert(tiles.land.road_joins.some(Boolean),'no joined roads')
  assert.equal(geo.route_tiles.length,opening.atlas.routes.length)
  assert(geo.route_tiles.some(path=>path.length>1),'no engine land route paths')
  assert.equal(await page.locator('polyline.road3').count(),0)
  assert(await page.locator('polyline.road0,polyline.road1,polyline.road4').count()>0)
  await desk.click('#city')
  assert.equal(await page.locator('.tileFacts').getAttribute('data-tile'),String(home.tile))
  const road=['','도로','포장도로','간선도로'][tiles.land.road[home.tile]]
  if(road) assert((await page.innerText('.tileFacts')).includes(road))
  if(large)return {tiles:tiles.node.length,works:tiles.land.works.length,home:home.tile}
  await desk.world()
  const edge = opening.atlas.routes.filter(e=>e.from===opening.node && e.terrain!==3)
    .sort((a,b)=>a.turns-b.turns)[0]
  assert(edge)
  await atlas.choose(edge.to)
  await desk.click('#depart')
  await desk.click('#travel')
  await atlas.ride()
  const arrived = await desk.view()
  const {player_place:place} = await atlas.rpc('atlasState')
  assert.equal(arrived.node,edge.to)
  assert.notEqual(place.tile,home.tile)
  assert.equal(tiles.node[place.tile],arrived.node)
  assert.equal(await page.locator('#atlasPlayer').getAttribute('data-tile'),String(place.tile))
  await desk.keep()
  await desk.bridge.send({restart:true})
  await desk.title()
  await desk.begin('load')
  assert.deepEqual(await desk.view(),arrived)
  assert.deepEqual((await atlas.rpc('atlasState')).player_place,place)
  assert.equal(await page.locator('#atlasPlayer').getAttribute('data-tile'),String(place.tile))
  return {tiles:tiles.node.length,works:tiles.land.works.length,home:home.tile,arrival:place.tile}
}

const groups = {
  atlasTiles:desk=>atlasTiles(desk,false),
  atlasLargeTiles:desk=>atlasTiles(desk,true),
  fitSmall:desk=>fit(desk,false),
  fitLarge:desk=>fit(desk,true),
  async small(desk){
    await desk.begin('start')
    const atlas = new Atlas(desk)
    const view = await desk.view()
    const map = await atlas.structure(view,2)
    const filters = await atlas.filters(view)
    const overseas = view.atlas.nodes.find(n=>atlas.geo.nodes[n.id].continent!==atlas.geo.nodes[view.node].continent && n.kind==='city')
    const {legs,weeks,coins} = await atlas.objectives(view,overseas.id)
    await desk.load([{do:'fund'}])
    const tour = await atlas.tour(await desk.view(),14,'load')
    return {map,filters,overseas:{to:overseas.name,legs,weeks,coins},tour}
  },
  async large(desk){
    await desk.begin('startLarge')
    const atlas = new Atlas(desk)
    const view = await desk.view()
    assert.equal(view.large,true)
    const map = await atlas.structure(view,5)
    const filters = await atlas.filters(view)
    const home = atlas.geo.nodes[view.node].continent
    const abroad = []
    for(const c of [0,1,2,3,4].filter(c=>c!==home)){
      const goal = view.atlas.nodes.find(n=>n.kind==='city' && n.continent===c)
      const {legs,weeks,coins} = await atlas.objectives(view,goal.id)
      abroad.push([goal.name,legs,weeks,coins])
    }
    const near = view.atlas.nodes.find(n=>atlas.best(view,n.id,()=>1)===2)
    const tour = await atlas.tour(view,near.id,'loadLarge')
    assert.deepEqual(slots(desk.bridge.dir),['large-p4-v2.slot'])
    return {map,filters,abroad,tour}
  },
  async chapter1(desk){
    const c = new Chapter(desk,1)
    await c.open()
    const bought = await c.order('buy','produce@mid',40)
    assert(bought.qty>0)
    await c.hop('k0n0r1c1')
    if(!await desk.page.locator('[data-contract]').count()) await desk.click('#objectives')
    await desk.click('[data-contract]')
    await desk.doubleClick('#acceptStory')
    assert.equal((await desk.view()).story.contracts[0].accepted,true)
    await c.resume()
    let sold = null
    for(let i=0;i<8 && !(sold=await c.order('sell','produce@mid',40));i++) await c.week()
    assert(sold?.qty>0,'produce never sold')
    assert((await c.order('buy','hand_tools@mid',6)).qty===6)
    await c.hop('k0n0r1c0')
    await c.hop('k0n0r1c4',true)
    await c.week()
    assert.equal((await desk.view()).story.contracts[0].delivered,true)
    return {trades:(await desk.view()).ledger.map(r=>[r.side,r.name,r.qty,r.total,r.week]),...await c.finish(20)}
  },
  async chapter2(desk){
    const c = new Chapter(desk,2)
    const v = await c.open()
    const atlas = new Atlas(desk)
    const geo = await atlas.rpc('geography')
    const home = geo.nodes.find(n=>n.key==='k0n0r1c3').id
    const workshop = (await atlas.rpc('mapListings')).find(row=>row.node===home && row.key==='toolsmith')
    await c.counter('BuyShare',20)
    const at = v.actions.find(a=>a.op==='BuyShare').options.findIndex(o=>o.args.facility===workshop?.id)
    assert(at>=0,'the chapter workshop is not listed')
    for(let i=0;i<Math.floor(at/5);i++) await desk.click('#choiceNext')
    await desk.page.selectOption('#choice',String(at))
    await desk.page.fill('#units','20')
    await c.commit()
    const scenario = fs.readFileSync(path.join(__dirname,'../../../data/scenarios/s2_shares_and_bonds.ron'),'utf8')
    const authored = /\(id:\s*"dividend",\s*trigger:\s*Week\((\d+)\),\s*effects:\s*\[\s*Dividend\(.*?per_share:\s*(\d+),\s*text:\s*("(?:[^"\\]|\\.)*")\)/s.exec(scenario)
    assert(authored,'the authored Chapter 2 dividend is missing')
    const [,dividendWeek,perShare,text] = authored
    let payout
    for(let before=await desk.view();before.story.statement.weeks<7;before=await desk.view()){
      if(before.story.statement.weeks+1===Number(dividendWeek)){
        const holding = (await atlas.rpc('mapListings')).find(row=>row.id===workshop.id)
        assert.equal(holding?.held,20)
        payout = {text:JSON.parse(text),turn:before.week,coins:(BigInt(perShare)*BigInt(holding.held)).toString()}
      }
      await c.week()
    }
    assert(payout,'the authored dividend week was not played')
    const news = []
    const beforeSale=await desk.view()
    news.push(...beforeSale.story.events.map(e=>[e.text.slice(0,60),e.coins]))
    assert.deepEqual(beforeSale.story.events.filter(e=>e.text===payout.text),[payout],JSON.stringify(news))
    await c.counter('SellShare',20)
    const saleIndex=beforeSale.actions.find(a=>a.op==='SellShare').options.findIndex(o=>o.args.facility===workshop.id)
    assert(saleIndex>=0,'the held workshop shares are not listed for sale')
    for(let i=0;i<Math.floor(saleIndex/5);i++) await desk.click('#choiceNext')
    await desk.page.selectOption('#choice',String(saleIndex))
    const quote=await atlas.rpc('previewCounter',{op:'SellShare',index:saleIndex,value:'20'})
    const sale=quote.shareSale
    assert(sale.toHouseholds>0 && sale.remaining>0)
    assert.equal(sale.filled,sale.toGroup+sale.toHouseholds)
    assert.equal(sale.requested,sale.filled+sale.remaining)
    assert.equal(sale.coins,(BigInt(sale.price)*BigInt(sale.filled)).toString())
    await desk.click('#previewCounter')
    assert((await desk.dialog().innerText()).includes('체결 '+sale.filled+'주'))
    assert((await desk.dialog().innerText()).includes('가계 '+sale.toHouseholds+'주'))
    await desk.doubleClick('#counter')
    const ledger=(await desk.view()).ledger.at(-1)
    assert.deepEqual(ledger.shareSale,sale)
    assert((await desk.notice()).includes('미체결 '+sale.remaining+'주 보유 유지'))
    await c.resume()
    while((await desk.view()).story.statement.weeks<9) await c.week()
    const {balance,actions} = await desk.view()
    const minimum=BigInt(actions.find(a=>a.op==='BuyBond').input.min)
    await c.counter('BuyBond',BigInt(balance)/minimum*minimum)
    await c.commit()
    const end=await c.finish(22)
    assert(end.goals.every(([,done])=>done))
    return {news,sale,...end}
  },
  async chapter3(desk){
    const c = new Chapter(desk,3)
    const v = await c.open()
    const good = 'solith_jewellery@mid'
    await c.counter('BuyTradeLicense')
    const kind = v.actions.find(a=>a.op==='BuyTradeLicense').options.findIndex(o=>o.args.kind===-1)
    await desk.page.selectOption('#choice',String(kind))
    await c.commit()
    const {stock,price} = (await desk.view()).goods.find(g=>g.name===good)
    assert(stock>0,'no jewellery after the trade licence')
    const bought = await c.order('buy',good,stock)
    assert(bought && bought.qty>0 && bought.qty<=stock)
    await c.hop('k0n1r1c1',true)
    await c.resume()
    for(const to of ['k0n1r1c0','k0n1r0c4','k0n1r0c1']) await c.hop(to,true)
    // A licence covers a good in every grade, so its option carries another grade's number.
    const now = await desk.view()
    assert.equal(now.goods.find(g=>g.name===good).holding,bought.qty)
    const jewellery = new Set(now.goods.filter(g=>g.name.startsWith('solith_jewellery@')).map(g=>g.good))
    const options = now.actions.find(a=>a.op==='BuyLicense').options
    await c.counter('BuyLicense')
    await desk.page.selectOption('#choice',String(options.findIndex(o=>jewellery.has(o.args.good))))
    await c.commit()
    let sold = 0
    while(!(await desk.view()).story.ended && sold<bought.qty){
      const row = await c.order('sell',good,bought.qty-sold)
      if(row) sold += row.qty
      else await c.week()
    }
    assert(sold>0 && sold<=bought.qty)
    assert.equal((await desk.view()).goods.find(g=>g.name===good).holding,bought.qty-sold)
    const end = await c.finish(30)
    assert(end.goals.length && end.goals.every(([,done])=>done))
    return {stock,price,bought:bought.qty,sold,...end}
  },
  async saves(desk){
    const {bridge,page} = desk
    const free = 'free-p4-v2.slot', story = 'story-p4-v2.slot'
    await desk.begin('start')
    await desk.nextWeek()
    await desk.keep()
    const first = read(bridge.dir,free), saved = await desk.view()
    await desk.nextWeek()
    // Unsaved progress is dropped, the saved week comes back after a restart.
    await bridge.send({restart:true})
    await desk.title()
    await desk.begin('load')
    assert.deepEqual(await desk.view(),saved)
    await desk.keep()
    assert.deepEqual(read(bridge.dir,free),first,'saving the same week again must write the same file')
    // A story has its own file.
    await desk.title()
    await new Chapter(desk,1).open()
    await desk.keep()
    assert.deepEqual(slots(bridge.dir),[free,story])
    assert.deepEqual(read(bridge.dir,free),first)
    // A copy in another profile runs on by itself.
    const copy = await Bridge.start()
    fs.copyFileSync(path.join(bridge.dir,free),path.join(copy.dir,free))
    const other = await Desk.open(copy)
    await other.begin('load')
    assert.deepEqual(await other.view(),saved)
    await other.nextWeek()
    await other.keep()
    assert.notDeepEqual(read(copy.dir,free),first)
    await other.close()
    copy.stop()
    assert.deepEqual(read(bridge.dir,free),first,'the original changed')
    // A damaged file is refused and stays as it is.
    const broken = Buffer.from(first)
    broken[broken.length>>1] ^= 255
    fs.writeFileSync(path.join(bridge.dir,free),broken)
    await bridge.send({restart:true})
    await desk.title()
    await page.click('#load')
    await desk.idle()
    const refusal = await page.innerText('#notice')
    assert(/[가-힣]/.test(refusal) && await page.locator('#ledger').count()===0,refusal)
    assert.deepEqual(read(bridge.dir,free),broken)
    return {slots:slots(bridge.dir),refusal}
  },
  async people(desk){
    const {page} = desk
    const result = {}
    await desk.begin('start')
    for(const species of ['human','elf','furry']){
      await desk.click('#settings')
      const options = await page.locator('#species option').evaluateAll(o=>o.map(x=>x.value))
      assert.deepEqual(options.slice().sort(),['elf','furry','human','random'],JSON.stringify(options))
      await page.selectOption('#species',species)
      await page.click('#dismiss')
      await desk.world()
      const met = []
      for(let week=0;week<6 && !met.length;week++){
        await desk.world()
        await desk.click('#city')
        await desk.click('#locals')
        const cards = await page.locator('.localCard').count()
        if(cards){
          const art = await page.locator('.localCard img').first().evaluate(async i=>{await i.decode();return [i.getAttribute('src'),i.naturalWidth]})
          assert(art[1]>0,art[0])
          await page.locator('.localCard').first().click()
          await desk.idle()
          await page.waitForSelector('#speech')
          const big = await page.locator('.conversation img').evaluate(async i=>{await i.decode();return [i.getAttribute('src'),i.naturalWidth]})
          assert(big[1]>0)
          met.push(await page.innerText('#question'),await page.innerText('#speech'),big[0])
        }
        await desk.click('#cancel')
        if(!met.length) await desk.nextWeek()
      }
      assert(met.length,'nobody in six weeks')
      result[species] = met
    }
    assert.equal(new Set(Object.values(result).map(m=>m[2])).size,3,'one portrait for several modes')
    return result
  }
}

async function main(){
  const queue = process.argv.slice(2)
  if(!queue.length) queue.push(...Object.keys(groups))
  let failed = 0
  await Promise.all(Array.from({length:3},async()=>{
    while(queue.length){
      const name = queue.shift()
      const bridge = await Bridge.start()
      const desk = await Desk.open(bridge)
      const from = Date.now()
      try {
        const result = await groups[name](desk)
        assert.deepEqual(desk.errors,[])
        console.log('PASS',name,Math.round((Date.now()-from)/1000)+'s',JSON.stringify(result))
      } catch(error){
        failed++
        console.log('FAIL',name,Math.round((Date.now()-from)/1000)+'s',error.stack.slice(0,1500),desk.errors)
        if(process.env.V44_LIVE_SHOTS) await desk.page.screenshot({path:path.join(process.env.V44_LIVE_SHOTS,'live-'+name+'.png')}).catch(()=>{})
      }
      await desk.close()
      bridge.stop()
    }
  }))
  process.exit(failed?1:0)
}
if(require.main===module)main()
module.exports={assertMapPlacement}

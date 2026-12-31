
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const vm = require('node:vm')

function atlasFixture(withLand,project,world={}){
  const element = {
    dataset:{},style:{},classList:{toggle(){}},insertAdjacentHTML(_,html){this.legend=html},
    addEventListener(type,callback){if(type==='pointerover')this.pointerover=callback},
    append(){},querySelector(){return this},querySelectorAll(){return []}
  }
  element.parentElement=element
  const looked={}
  const caption={},search={addEventListener(){}},results={}
  const sections={'#siteCaption':caption,'#siteSearch':search,'#siteResults':results}
  const stage={...element,querySelector(id){return sections[id]??element}}
  const sandbox={
    document:{getElementById(id){looked.last=id;return null}},
    window:{v44Money:{format:String}},
    generateWorldMap:async view=>({
      width:400,height:300,period:0,canvas:{},boundaries:{},seed:'fixture',
      points:new Map(view.atlas.nodes.map(n=>[n.id,{...n,x:100+n.id*20,y:100}])),
      tilePoint:project??(withLand?tile=>Number.isInteger(tile)?{x:100+tile*20,y:100}:null:null),
      routePoint:withLand?([x,y])=>({x,y}):null,...world
    }),
    worldSegments:(a,b)=>[[a,b]],
    routeArt:()=>''
  }
  vm.createContext(sandbox)
  vm.runInContext(fs.readFileSync(path.join(__dirname,'journey.js'),'utf8'),sandbox)
  vm.runInContext(fs.readFileSync(path.join(__dirname,'terrain.js'),'utf8'),sandbox)
  const source=fs.readFileSync(path.join(__dirname,'atlas.js'),'utf8')
  const createAtlas=vm.runInContext(source+'\ncreateAtlas',sandbox)
  const atlas=createAtlas({stage,button:()=>'',icon:()=>'',safe:String,locals:()=>[]})
  return {atlas,stage,element,caption,search,results,looked,window:sandbox.window}
}

async function refreshesRoutes(withLand, failOnce=false){
  const {atlas,stage,element}=atlasFixture(withLand)
  const nodes=[{id:0,name:'Start',kind:'city',continent:0,level:0},{id:1,name:'End',kind:'city'},
    {id:2,name:'Harbor',kind:'city'}]
  const view={story:withLand?null:{id:1},node:0,city:'Start',board:{},journey:{active:false,localContinent:0},
    atlas:{nodes,routes:[{from:0,to:1,turns:2,terrain:0},{from:0,to:2,turns:2,terrain:3},
      {from:1,to:2,turns:2,terrain:4}]}}
  const land=withLand?{road:[1]}:null
  const calls=[]
  let failing=failOnce
  const port={rpc:async op=>{
    calls.push(op)
    if(op==='geography')return {nodes,baseFees:[17,23,24],route_tiles:[[[100,100],[120,100]],[],[]],
      map_tiles:withLand?{land,node:[]}:null}
    if(op==='atlasState'){
      if(failing){failing=false;throw Error('temporary atlasState failure')}
      return {land,harvest:[{key:'grain'}],baseFees:[29,23,24],route_tiles:[[[100,100],[110,130],[120,100]],[],[]]}
    }
    throw Error(op)
  }}
  await atlas.prepare(view,port)
  atlas.select(1)
  atlas.map(view)
  assert.equal(stage.innerHTML.match(/기본 [0-9]+/)?.[0],'기본 17')
  assert.doesNotMatch(stage.innerHTML,/110,130/)
  assert.doesNotMatch(stage.innerHTML,/<polyline[^>]*class="(?:track )?road3/)
  if(failOnce){
    await atlas.refresh(view,port)
    assert.equal(atlas.harvest.length,0)
    atlas.map(view)
    assert.doesNotMatch(stage.innerHTML,/id="land" class="generated /)
  }
  await atlas.refresh(view,port)
  assert.equal(atlas.harvest[0].key,'grain')
  assert.equal(view.insights,undefined,'calendar data stays out of the replay view')
  atlas.map(view)
  assert.match(stage.innerHTML,/id="land" class="generated /,'a successful refresh restores the generated map')
  const rendered=[stage.innerHTML.match(/기본 [0-9]+/)?.[0],stage.innerHTML.includes('110,130')]
  assert.deepEqual(rendered,['기본 29',withLand],withLand?'live fee and route geometry with unchanged land':'live fee on a legacy map')
  if(withLand){
    atlas.select(2)
    atlas.map(view)
    assert.doesNotMatch(stage.innerHTML,/<polyline[^>]*class="(?:track )?road[34]/)
    assert.match(stage.innerHTML,/id="routeBook"/)
    const road={...view,onTheRoad:true,knownQuotes:[{node:view.node,weeksAgo:1,seenWeek:4,prices:[]}]}
    const location=atlas.details(road,view.node).body
    assert.match(location,/4주차 관측/)
    assert.doesNotMatch(location,/실시간/)
    atlas.select(1)
    atlas.map(road)
    assert.match(stage.innerHTML,/id="siteInfo"/)
    assert.doesNotMatch(stage.innerHTML,/id="guards"|id="insurance"|기본 29|경로 비교/)
    assert.match(element.legend,/이어진 선은 도로 · 점은 시설과 공사/)
  }
  assert.deepEqual(calls,failOnce?['geography','atlasState','atlasState']:['geography','atlasState'])
}

async function parallelWays(){
  const {atlas,stage,element}=atlasFixture(true)
  const nodes=['East','West'].map((name,id)=>({name,id,kind:'city'}))
  const routes=[3,0].flatMap(terrain=>[0,1].map(from=>({from,to:1-from,turns:1,terrain})))
  const route_tiles=routes.map(({from,to})=>[[100+20*from,100],[100+20*to,100]])
  const view={node:1,city:'West',board:{},journey:{active:false},atlas:{nodes,routes}}
  await atlas.prepare(view,{rpc:async()=>({nodes,route_tiles,map_tiles:{land:{}}})})
  const selected=()=>[...stage.innerHTML.matchAll(/<polyline class="road(\d) chosen"/g)].map(m=>m[1])
  atlas.select(0,[{edges:[3]}])
  atlas.map(view)
  assert.deepEqual(selected(),['0'])
  assert.match(stage.innerHTML,/<polyline class="road3"/)

  atlas.pin(view)
  view.journey={active:true,destination:0,remaining:1,arrivalWeek:2,waitLimit:null}
  view.ledger=[{action:'travel',way:'water'}]
  atlas.map(view)
  assert.deepEqual(selected(),['3'])
  view.ledger[0].way='land'
  route_tiles[1]=[]
  atlas.map(view)
  assert.deepEqual(selected(),['0'])
  assert.doesNotMatch(element.legend,/타일 경로 미공개/)

  // Opposite one-way routes with different carriers both need direction arrows.
  atlas.clearTrip()
  atlas.select(null)
  routes.splice(1,2)
  route_tiles.splice(1,2)
  atlas.map({...view,journey:{active:false}})
  for(const terrain of [0,3])assert.match(stage.innerHTML,new RegExp('<polyline class="road'+terrain+'" [^>]*marker-mid='))
}

async function voyageFrame(){
  const nodes=[{id:0,name:'Start',kind:'city',x:500,y:380},{id:1,name:'Harbor',kind:'city',x:2600,y:970}]
  const {atlas,stage,element,looked}=atlasFixture(true,undefined,{width:3400,height:2200,points:new Map(nodes.map(n=>[n.id,n]))})
  const routes=[{from:0,to:1,terrain:3,turns:4}]
  const view={node:0,city:'Start',board:{},journey:{active:false},atlas:{nodes,routes}}
  const frame=()=>element.style.transform.match(/-?[\d.]+/g).map(Number)
  for(const path of [[],[[500,380],[1400,1720],[2600,970]]]){
    atlas.reset()
    view.journey={active:false}
    await atlas.prepare(view,{rpc:async()=>({nodes,route_tiles:[path]})})
    atlas.select(1)
    atlas.map(view)
    const preview=frame()
    view.journey={active:true,destination:1,remaining:4,arrivalWeek:44,waitLimit:null}
    atlas.map(view)
    const [x,y,scale]=frame()
    for(const p of [...nodes,...path.map(([x,y])=>({x,y}))]){
      const left=x+p.x*scale,top=y+p.y*scale
      assert(left>446 && left<1600 && top>0 && top<661,'both ports and the known route must fit above the map key')
    }
    assert.deepEqual(frame(),preview,'departure must not jump back to the origin')
    view.journey.place={way:[90,91],tile:90}
    atlas.map(view)
    const [left,,factor]=frame()
    assert(nodes.every(n=>left+n.x*factor>446 && left+n.x*factor<1600),'unpublished tile paths still have endpoints')
    assert.doesNotMatch(stage.innerHTML,/road\d chosen/)
    delete view.journey.place
    atlas.map(view)
    assert.equal(stage.innerHTML.includes('road3 chosen'),!!path.length,'never guess a missing sea route')
    atlas.scale(.5)
    atlas.map(view,'larger')
    assert(frame()[2]>scale,'manual zoom remains available')
    atlas.reset()
    atlas.map(view,'locate')
    assert.equal(frame()[2],1,'origin button returns to local detail')
    view.journey={active:false}
    atlas.reset()
    atlas.map(view,'locate')
    assert.equal(looked.last,'site0','Enter opens the current settlement after returning to it')
    const plans=[{edges:[0]}]
    atlas.select(1,plans)
    atlas.map(view)
    atlas.scale(.5)
    atlas.map(view,'larger')
    const enlarged=frame()
    atlas.updatePlans(view,plans,{destination:1,guards:true})
    atlas.map(view,'guards')
    assert.deepEqual(frame(),enlarged,'repricing the same leg keeps manual zoom')
  }
}

async function transport(){
  const {atlas,stage}=atlasFixture(true)
  const nodes=[{id:0,name:'Start',kind:'city'},{id:1,name:'Ferry',kind:'village'},{id:2,name:'Port',kind:'city'}]
  const routes=[{from:0,to:1,turns:3,terrain:2},{from:0,to:2,turns:2,terrain:3},{from:0,to:2,turns:1,terrain:0},
    {from:1,to:2,turns:3,terrain:3}]
  const view={node:0,city:'Start',board:{},journey:{active:false,localContinent:0},atlas:{nodes,routes}}
  const port={rpc:async()=>({nodes,nonDefaultRoutes:[1],route_tiles:routes.map(()=>[[100,100],[120,100]])})}
  await atlas.prepare(view,port)
  atlas.select(1)
  atlas.map(view)
  assert.match(stage.innerHTML,/scenes\/river-barge\.png">\s*<span>Ferry/, 'preview the barge used at the crossing')
  atlas.select(1,[{edges:[0],nextCost:'200',cost:'200'}])
  atlas.map(view)
  assert.match(stage.innerHTML,/Start → Ferry/)
  assert.doesNotMatch(stage.innerHTML,/남은 전체/,'a one-leg quote already displays its full cost')
  assert.match(stage.innerHTML,/1구간 · 3주 · 200/)
  atlas.select(2,[{edges:[0,3]}])
  atlas.map(view)
  assert.match(stage.innerHTML,/river-barge\.png"[\s\S]*caravans\/boat\.png"/,'later legs have no confirmed ship yet')
  atlas.select(2,[{edges:[2]}])
  atlas.map(view)
  assert.match(stage.innerHTML,/road0 chosen/)
  assert.doesNotMatch(stage.innerHTML,/road3 chosen/,'same ports do not select both edges')
  assert.equal(atlas.travelLeg(view),routes[2])
  view.journey={active:true,destination:2,remaining:1}
  view.itinerary={stops:[0,2]}
  await atlas.follow(view,port,true)
  atlas.map(view)
  assert.equal(atlas.travelLeg(view),routes[2],'restore the executable leg even if the sea edge is listed first')
  assert.match(stage.innerHTML,/scenes\/covered-cart\.png">\s*<span>Port/)
  atlas.clearTrip()
  view.journey={active:true,destination:1,remaining:2}
  atlas.map(view)
  assert.equal(atlas.travelLeg(view),routes[0])
}

async function settlementWorks(){
  const {atlas,stage}=atlasFixture(true)
  const nodes=[{id:0,name:'Mill',kind:'village'}]
  const view={node:0,city:'Mill',board:{},journey:{active:false},atlas:{nodes,routes:[],localListings:[]}}
  const land={road:[2],paving:[3],holder:[-1],shore:[false],
    works:[{tiles:[0],kind:4,holder:'Player',finished:true,duty:'Upkeep'}]}
  const map_tiles={node:[0],river:[false],terrain:[0],land}
  await atlas.prepare(view,{rpc:async()=>({nodes,map_tiles})})
  atlas.city(view)
  assert.match(stage.innerHTML,/포장도로.*포장 3\/4.*<details><summary>시설과 공사<\/summary>.*포장 공사.*유지비 의무/)
  assert.match(atlas.details(view,0).body,/<h4>시설과 공사<\/h4>.*포장 공사/)
  land.paving[0]=0
  atlas.city(view)
  assert.match(stage.innerHTML,/포장도로.*포장 0\/4/)
  assert.match(atlas.details(view,0).body,/포장도로 · 포장 0\/4/)
  land.road[0]=1
  assert.doesNotMatch(atlas.details(view,0).body,/포장 0\/4/)
  land.works=[]
  atlas.city(view)
  assert.doesNotMatch(stage.innerHTML,/시설과 공사/)
}

async function acceptedTiles(){
  const {atlas,stage,element,window}=atlasFixture(true,tile=>({x:54+108*tile,y:93}))
  const nodes=['Start','End','Detour','Final'].map((name,id)=>({name,id,kind:'city',tile:[0,2,1,3][id]}))
  const place={tile:0,way:[0,1,2],weeks:1}
  const view={node:0,city:'Start',board:{},week:2,onTheRoad:true,
    journey:{active:true,destination:1,remaining:1,arrivalWeek:2,waitLimit:null,place},
    atlas:{nodes,routes:[[0,2],[2,1],[0,1],[1,3]].map(([from,to])=>({from,to,turns:9,terrain:0}))}}
  const route_tiles=[[[54,93],[72,125]],[[72,125],[270,93]],[[54,93],[108,186],[270,93]],[[270,93],[378,93]]]
  await atlas.prepare(view,{rpc:async()=>({nodes,player_place:place,map_tiles:{land:{}},route_tiles})})
  const chosen=()=>[...stage.innerHTML.matchAll(/<polyline class="road0 chosen" points="([^"]+)"/g)].map(m=>m[1])
  const exact=['54,93 108,93 162,93','162,93 216,93 270,93']
  atlas.map(view)
  assert.deepEqual(chosen(),exact)
  assert.match(stage.innerHTML,/확정 육로 · 2칸/)
  assert.match(stage.innerHTML,/id="confirmedPath"/)
  assert.doesNotMatch(stage.innerHTML,/도로 · 9주/)
  assert.match(stage.innerHTML,/id="atlasPlayer"[^>]+aria-label="출발지"/)
  window.english=true
  atlas.map(view)
  assert.match(stage.innerHTML,/2&nbsp;steps/)
  window.english=false
  for(const invalid of [[0,2],[1,2],[0,1]]){
    place.way=invalid
    atlas.map(view)
    assert.deepEqual(chosen(),[])
    assert.match(element.legend,/타일 경로 미공개/)
    assert.doesNotMatch(stage.innerHTML,/id="confirmedPath"/)
    assert.doesNotMatch(stage.innerHTML,/도로 · 9주/)
  }
  place.way=[0,1,2]
  atlas.select(3,[{edges:[2,3]}])
  atlas.pin({...view,onTheRoad:false,journey:{active:false}})
  atlas.map(view)
  assert.deepEqual(chosen().sort(),[...exact,'270,93 324,93 378,93'].sort())
  assert.match(stage.innerHTML,/최종 목적지 · Final/)
  assert.match(stage.innerHTML,/이동 중 → End/)
  assert.equal(stage.innerHTML.match(/도로 · 9주/g)?.length,1)
}

async function marksCurrentSettlement(){
  const {atlas,stage,element,caption,search,results}=atlasFixture(true)
  const nodes=[{id:0,name:'Start',kind:'city',tile:0},{id:1,name:'End',kind:'city',tile:1}]
  const town={node:0,city:'Start',board:{},week:1,onTheRoad:false,
    journey:{active:false,localContinent:0},settlement:{market:{}},atlas:{nodes,routes:[]}}
  const planned={...town,onTheRoad:true,journey:{...town.journey,active:true,destination:1}}
  const bare={...town,onTheRoad:true}
  const actual={}
  for(const [name,view,tile] of [['town',town,0],['planned',planned,0],['bare',bare,null]]){
    await atlas.prepare(view,{rpc:async()=>({nodes,player_place:tile==null?null:{tile}})})
    atlas.select(null)
    atlas.map(view)
    element.pointerover({target:{closest:()=>({dataset:{node:'0'}})}})
    const marker=/id="site0"[^>]*class="[^"]*\bhere"/.test(stage.innerHTML)
    const status=caption.innerHTML.split(' · ')[0]
    if(view.journey.active){actual[name]={marker,status};continue}
    search.value='시장'
    search.oninput({})
    actual[name]={marker,status,marketResult:/data-node="0"/.test(results.innerHTML)}
  }
  assert.deepEqual(actual,{
    town:{marker:true,status:'현 위치 #0',marketResult:true},
    planned:{marker:false,status:'도시 #0'},
    bare:{marker:false,status:'도시 #0',marketResult:false}
  })
}

async function worksDetails(){
  const {atlas}=atlasFixture(true)
  const nodes=[{id:0,name:'Ash House'},{id:1,name:'Mill',kind:'city'},{id:2,name:'North Kingdom'}]
  const view={node:1,week:2,journey:{active:false},atlas:{nodes:[nodes[1]],routes:[]}}
  const work={tiles:[0],kind:4,granted_by:[2],holder:{House:0},duty:'Upkeep',term:null,
    lost_when:'PavingGone',finished:false,finished_by:3}
  const land={road:[2],paving:[3],holder:[2],shore:[false],works:[work,
    {...work,holder:{Nation:2},finished:true,finished_by:-1},
    {...work,holder:'Player',finished:true,finished_by:3},
    {...work,holder:'Nobody',duty:'None',finished:true,finished_by:-1}]}
  const map_tiles={node:[1],terrain:[0],river:[false],land}
  await atlas.prepare(view,{rpc:async()=>({nodes,map_tiles})})
  const body=atlas.details(view,1).body
  assert.match(body,/포장 공사 · 공사 중 · 빨라도 4주차 완공 · Ash House · 유지비 의무 · 포장 소실 시 권리 종료/)
  assert.match(body,/포장 공사 · 완공 · North 왕국/)
  assert.match(body,/포장 공사 · 완공 · 플레이어/)
  assert.match(body,/포장 공사 · 완공 · 권리자 없음/)
}

async function pavingDetails(){
  const {atlas}=atlasFixture(true)
  const nodes=[0,1,2,3].map(id=>({id,name:'Site '+id,kind:'city'}))
  const view={node:0,week:1,journey:{active:false},atlas:{nodes,routes:[]}}
  const land={road:[3,2,1,3],paving:[0,3,0],holder:[-1,-1,-1,-1],shore:[]}
  const map_tiles={node:[0,1,2,3],terrain:[0,0,0,0],river:[],land}
  await atlas.prepare(view,{rpc:async()=>({nodes,map_tiles})})
  assert.match(atlas.details(view,0).body,/간선도로 · 포장 0\/4/)
  assert.match(atlas.details(view,1).body,/포장도로 · 포장 3\/4/)
  assert.doesNotMatch(atlas.details(view,2).body,/포장 0\/4/)
  land.paving[2]=2
  assert.doesNotMatch(atlas.details(view,2).body,/포장 2\/4/)
  assert.match(atlas.details(view,3).body,/간선도로<\/p>/)
  delete land.paving
  assert.match(atlas.details(view,0).body,/간선도로<\/p>/)
}

function roadMasks(){
  const source=fs.readFileSync(path.join(__dirname,'world-map.js'),'utf8')
  const paintWorks=vm.runInNewContext(source+'\npaintWorks')
  let ends=[]
  const ctx={beginPath(){},moveTo(){},lineTo(x,y){ends.push([x,y])},stroke(){},fillRect(){}}
  const pixel=({q,r})=>({x:(q+r/2)*108,y:r*93})
  for(const [direction,edge] of [[54,0],[27,46.5],[-27,46.5],[-54,0],[-27,-46.5],[27,-46.5]].entries()){
    paintWorks(ctx,{cols:1,land:{road:[1],road_joins:[1<<direction],paving:[0],works:[]}},pixel)
    assert(ends.length>0)
    assert.deepEqual(ends.map(point=>point.join(',')),ends.map(()=>edge.join(',')))
    ends=[]
  }
  paintWorks(ctx,{cols:1,land:{road:[1],road_joins:[0],paving:[0],works:[]}},pixel)
  assert.deepEqual(ends,[])
  paintWorks(ctx,{cols:1,land:{road:[0],road_joins:[1],paving:[0],works:[]}},pixel)
  assert.deepEqual(ends,[[54,0]])

  for(const road_joins of [[1],undefined]){
    const wear=(grade,quarters)=>{
      const widths=[]
      ctx.stroke=()=>widths.push(ctx.lineWidth)
      ctx.fillRect=(_x,_y,width)=>widths.push(width)
      paintWorks(ctx,{cols:1,land:{road:[grade],road_joins,paving:quarters==null?undefined:[quarters],works:[]}},pixel)
      return widths[2]??0
    }
    assert.equal(wear(1,0),0)
    assert.equal(wear(1,2),0)
    assert.equal(wear(3),0)
    assert.equal(wear(3,4),0)
    for(let left=0;left<4;left++)assert(wear(3,left)>wear(3,left+1),'wear grows as paving is lost')
  }
}

;(async()=>{
  let failed=0
  try{roadMasks()}catch(error){failed++;console.error(error.stack)}
  try{await worksDetails()}catch(error){failed++;console.error(error.stack)}
  try{await pavingDetails()}catch(error){failed++;console.error(error.stack)}
  try{await marksCurrentSettlement()}catch(error){failed++;console.error(error.stack)}
  try{
    await transport()
    await voyageFrame()
    await refreshesRoutes(true)
    await refreshesRoutes(false)
    await refreshesRoutes(false,true)
    await acceptedTiles()
    await parallelWays()
    await settlementWorks()
  }catch(error){failed++;console.error(error.message.slice(0,240))}
  assert.equal(failed,0)
  console.log('PASS atlas settlement projection, legend, direction masks, live route geometry and fees, and empty paths')
})().catch(error=>{console.error(error.message.slice(0,240));process.exitCode=1})

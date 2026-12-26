
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const vm = require('node:vm')

async function refreshesRoutes(withLand, failOnce=false){
  const element = {
    dataset:{},style:{},classList:{toggle(){}},insertAdjacentHTML(){},
    addEventListener(){},append(){},querySelector(){return this},querySelectorAll(){return []}
  }
  element.parentElement=element
  const stage={...element,querySelector(){return element}}
  const sandbox={
    document:{getElementById(){return null}},
    window:{v44Money:{format:String}},
    generateWorldMap:async view=>({
      width:400,height:300,period:0,canvas:{},boundaries:{},seed:'fixture',
      points:new Map(view.atlas.nodes.map(n=>[n.id,{...n,x:100+n.id*20,y:100}])),
      routePoint:withLand?([x,y])=>({x,y}):null
    }),
    worldSegments:(a,b)=>[[a,b]],
    routeArt:()=>''
  }
  vm.createContext(sandbox)
  vm.runInContext(fs.readFileSync(path.join(__dirname,'journey.js'),'utf8'),sandbox)
  const source=fs.readFileSync(path.join(__dirname,'atlas.js'),'utf8')
  const createAtlas=vm.runInContext(source+'\ncreateAtlas',sandbox)
  const atlas=createAtlas({stage,button:()=>'',icon:()=>'',safe:String,locals:()=>[]})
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
      return {land,baseFees:[29,23,24],route_tiles:[[[100,100],[110,130],[120,100]],[],[]]}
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
    atlas.map(view)
    assert.doesNotMatch(stage.innerHTML,/id="land" class="generated /)
  }
  await atlas.refresh(view,port)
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
  }
  assert.deepEqual(calls,failOnce?['geography','atlasState','atlasState']:['geography','atlasState'])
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
}

;(async()=>{
  let failed=0
  try{roadMasks()}catch(error){failed++;console.error(error.stack)}
  try{
    await refreshesRoutes(true)
    await refreshesRoutes(false)
    await refreshesRoutes(false,true)
  }catch(error){failed++;console.error(error.message.slice(0,240))}
  assert.equal(failed,0)
  console.log('PASS atlas direction masks, live route geometry and fees, and empty paths')
})().catch(error=>{console.error(error.message.slice(0,240));process.exitCode=1})

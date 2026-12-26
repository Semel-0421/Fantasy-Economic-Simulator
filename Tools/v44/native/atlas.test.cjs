
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const vm = require('node:vm')

async function refreshesRoutes(withLand){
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
  const source=fs.readFileSync(path.join(__dirname,'atlas.js'),'utf8')
  const createAtlas=vm.runInContext(source+'\ncreateAtlas',sandbox)
  const atlas=createAtlas({stage,button:()=>'',icon:()=>'',safe:String})
  const nodes=[{id:0,name:'Start',kind:'city',continent:0,level:0},{id:1,name:'End',kind:'city'}]
  const view={story:withLand?null:{id:1},node:0,city:'Start',board:{},journey:{active:false,localContinent:0},
    atlas:{nodes,routes:[{from:0,to:1,turns:2,terrain:0}]}}
  const land=withLand?{road:[1]}:null
  const calls=[]
  const port={rpc:async op=>{
    calls.push(op)
    if(op==='geography')return {nodes,baseFees:[17],route_tiles:[[[100,100],[120,100]]],
      map_tiles:withLand?{land}:null}
    if(op==='atlasState')return {land,baseFees:[29],route_tiles:[[[100,100],[110,130],[120,100]]]}
    throw Error(op)
  }}
  await atlas.prepare(view,port)
  atlas.select(1)
  atlas.map(view)
  assert.equal(stage.innerHTML.match(/기본 [0-9]+/)?.[0],'기본 17')
  assert.doesNotMatch(stage.innerHTML,/110,130/)
  await atlas.refresh(view,port)
  atlas.map(view)
  const rendered=[stage.innerHTML.match(/기본 [0-9]+/)?.[0],stage.innerHTML.includes('110,130')]
  assert.deepEqual(rendered,['기본 29',withLand],withLand?'live fee and route geometry with unchanged land':'live fee on a legacy map')
  assert.deepEqual(calls,['geography','atlasState'])
}

;(async()=>{
  await refreshesRoutes(true)
  await refreshesRoutes(false)
  console.log('PASS atlas refresh uses live route geometry and fees on engine and legacy chapter maps')
})().catch(error=>{console.error(error.message.slice(0,240));process.exitCode=1})

const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const vm=require('node:vm')
const code=['world-map.js','terrain.js'].map(file=>fs.readFileSync(path.join(__dirname,file),'utf8')).join('\n')
const {territoryIndex,engineLayout,terrainEdges,riverArt,walkPoints,paintRoads,paintRiver,riverCrossing,paintCrossing}=vm.runInNewContext(code+'\n;({territoryIndex,engineLayout,terrainEdges,riverArt,walkPoints,paintRoads,paintRiver,riverCrossing,paintCrossing})')

// Quote paths start on the current tile and cross the horizontal seam by one cell.
const world={period:432,tilePoint:i=>Number.isInteger(i)&&i>=0&&i<12?
  {x:81+(i%4)*108+(Math.floor(i/4)%2)*54,y:93+Math.floor(i/4)*93}:null}
const points=(route,source=world)=>Array.from(walkPoints(source,route),p=>[p.x,p.y])
assert.deepEqual(points([3,0,4,8]),[[405,93],[513,93],[567,186],[513,279]])
assert.deepEqual(points([0,3,7]),[[81,93],[-27,93],[27,186]])
assert.deepEqual(points([0,3],{...world,period:0}),[])
assert.deepEqual(points([3,1]),[])
assert.deepEqual(points([0,-1]),[])
assert.deepEqual(points([0,1],null),[])

// The bright section represents remaining paving on each half of a joined road.
function pavedLength(grade,quarters){
  const tile={index:0,edges:{road:1,neighbors:[{index:1}]}}
  const ink=[]
  const ctx={beginPath(){},moveTo(){},quadraticCurveTo(){},setLineDash(dash){this.dash=dash},
    stroke(){ink.push(this.dash?.[0]??54)}}
  paintRoads(ctx,{hexes:[tile]},{road:[grade],paving:quarters==null?undefined:[quarters]},()=>({x:0,y:0}))
  assert.deepEqual(Array.from(ctx.dash),[])
  return ink[2]??0
}
for(const grade of [2,3])for(let left=0;left<=4;left++)assert.equal(pavedLength(grade,left),54*left/4)
for(const grade of [0,1])assert.equal(pavedLength(grade,4),0)
assert.equal(pavedLength(3),0)

function grid(cols,rows,wrap){
  const empty=n=>Array(cols*rows).fill(n)
  return {cols,rows,wrap,node:empty(-1),terrain:empty(0),river:empty(false),
    land:{flow:empty(-1),holder:empty(-1),shore:empty(false),road:empty(0)}}
}
// The atlas reads assigned land, including disconnected holdings, without inventing radii.
{
  const t=grid(4,2,false)
  t.land.holder=[2,3,2,1,3,2,-1,-1]
  t.terrain[6]=t.terrain[7]=6
  t.node=[4,5,-1,-1,-1,6,-1,-1]
  const nodes=[0,1,2,2,3,3,4].map((level,id)=>({id,level,parent:[-1,0,1,1,2,3,4][id]}))
  const {land,realms}=territoryIndex(t,nodes)
  assert.deepEqual(Array.from(land.get(2).tiles),[0,2,5])
  assert.deepEqual(Array.from(land.get(2).places),[4,6])
  assert.deepEqual(Array.from(land.get(1).tiles),[3])
  assert.equal(realms.get(1),6)
  assert.equal(land.has(-1),false)
  assert.equal(territoryIndex({...t,land:null},nodes),null)
}
function draw(tiles){
  const layout=engineLayout(tiles,[])
  return Array.from(layout.hexes.values(),cell=>terrainEdges(cell,layout,tiles))
}

// Independent oracle in odd-row offset coordinates. Six arms can feed one hex.
const neighbors=[13,17,16,11,6,7]
for(let mask=0;mask<64;mask++){
  const t=grid(5,5,false)
  t.river[12]=true
  neighbors.forEach((other,i)=>{
    if(mask & (1<<i)){
      t.river[other]=true
      t.land.flow[other]=(i+3)%6
    }
  })
  const river=draw(t)
  assert.equal(river[12].river,mask)
  const arms=riverArt(mask).flatMap(name=>name.split('_').slice(1))
  assert.deepEqual([...arms].sort(),['e','se','sw','w','nw','ne'].filter((_,i)=>mask & (1<<i)).sort())
  for(const name of riverArt(mask))assert(fs.existsSync(path.join(__dirname,'../assets/map/overlays',name+'.png')),name)
  const beach=grid(5,5,false)
  beach.land.shore[12]=true
  neighbors.forEach((other,i)=>{if(mask & (1<<i))beach.terrain[other]=6})
  assert.equal(draw(beach)[12].shore,mask)
  beach.land.shore[12]=false
  assert.equal(draw(beach)[12].shore,0)
  const roads=grid(5,5,false)
  roads.land.road[12]=2
  neighbors.forEach((other,i)=>{if(mask & (1<<i))roads.land.road[other]=1+i%3})
  const explicit=grid(5,5,false)
  explicit.land.road_joins=Array(25).fill(0)
  explicit.land.road_joins[12]=mask
  // An engine join may reach a settlement with grade zero.
  assert.equal(draw(explicit)[12].road,mask)
  explicit.land.road.fill(2)
  assert.equal(draw(explicit)[12].road,mask)
  const network=draw(roads)
  assert.equal(network[12].road,mask)
  neighbors.forEach((other,i)=>assert.equal(Boolean(network[other].road & (1<<((i+3)%6))),Boolean(mask & (1<<i))))
  roads.land.road[12]=0
  assert.equal(draw(roads)[12].road,0)
  roads.land.road[12]=3
  roads.terrain[12]=6
  assert.equal(draw(roads)[12].road,0)
}
for(const wrap of [false,true]){
  const t=grid(5,3,wrap)
  t.terrain[5]=6
  t.river[9]=true
  t.land.flow[9]=0
  t.land.shore[9]=true
  const edge=draw(t)
  assert.equal(edge[9].shore,wrap?1:0)
  assert.equal(edge[9].river,wrap?1:0)
  assert.equal(edge[5].river,wrap?8:0)
  assert.equal(edge[5].shore,0)
  t.terrain[5]=0
  t.land.road[5]=1
  t.land.road[9]=2
  assert.equal(draw(t)[9].road,wrap?1:0)
}
// At an outlet, keep both river banks out of open water.
for(let i=0;i<6;i++){
  const t=grid(5,5,false)
  const sea=neighbors[i]
  t.terrain[sea]=6
  t.river[12]=true
  t.land.flow[12]=i
  t.land.shore[12]=true
  const mouth=draw(t)[sea]
  const marks=[]
  const ctx={fillRect(x,y,w,h){marks.push([x+w/2,y+h/2])},drawImage(){assert.fail('no river sprite in open water')}}
  paintRiver(ctx,{terrain:'water',edges:mouth},new Map(),0,0)
  assert(marks.length,'show the outlet')
  const [sx,sy]=[[-54,0],[-27,-46.5],[27,-46.5],[54,0],[27,46.5],[-27,46.5]][i]
  for(const [x,y] of marks)assert(Math.hypot(x-sx,y-sy)<=20,'keep ripples near the shore')
}

// A road following a river meets the same bank from either tile.
for(let i=0;i<6;i++){
  const t=grid(5,5,false),other=neighbors[i]
  t.river[other]=t.river[12]=true
  t.land.flow[12]=i
  t.land.road[other]=t.land.road[12]=1
  t.land.paving=Array(25).fill(0)
  const layout=engineLayout(t,[])
  for(const tile of layout.hexes.values())tile.edges=terrainEdges(tile,layout,t)
  const ends=[]
  const ctx={beginPath(){},moveTo(){},stroke(){},setLineDash(){},
    quadraticCurveTo(u,v,x,y){ends.push([x,y])}}
  paintRoads(ctx,layout,t.land,({q,r})=>({x:(q+r/2)*108,y:r*93}))
  assert.deepEqual(ends[0],ends[1])
  const [dx,dy]=[[54,0],[27,46.5],[-27,46.5],[-54,0],[-27,-46.5],[27,-46.5]][i]
  const offset=Math.hypot(ends[0][0]-216-dx,ends[0][1]-186-dy)
  assert(offset>15 && offset<23,'do not pave over the channel')
}

// Only two road arms on opposite banks can form a crossing.
assert.deepEqual(Array.from(riverCrossing(0b001001,0b100100)),[0,3])
assert.deepEqual(Array.from(riverCrossing(0b101101,0b100100)),[0,3])
assert.equal(riverCrossing(0b000011,0b100100),undefined)
assert.equal(riverCrossing(0b100100,0b100100),undefined)
assert.equal(riverCrossing(0b001001,0b000100),undefined)
assert.equal(riverCrossing(0b001001,0),undefined)

// At the large map's canvas scale the deck needs a visible center on both banks.
{
  const scale=4096/(144*108)
  const arms=new Set()
  paintCrossing({
    save(){},restore(){},translate(){},rotate(angle){this.arm=angle},
    fillRect(x,y,w,h){
      if(x===0 && y<0 && y+h>0 && w*scale>=5 && h*scale>=3)arms.add(this.arm)
    }
  },0,0,[0,3])
  assert.deepEqual([...arms],[0,Math.PI])
}

for(const map of ['free','fullscale']){
  const [size,,...rows]=fs.readFileSync(path.join(__dirname,'../../../data',map,'map_tiles.csv'),'utf8').trimEnd().split(/\r?\n/)
  const [,cols,height,wrap]=/cols=(\d+) rows=(\d+) wrap=(\d)/.exec(size).map(Number)
  const t=grid(cols,height,Boolean(wrap))
  for(const row of rows){
    const [q,r,type,river,,,road,flow,shore]=row.split(',')
    const index=Number(r)*cols+Number(q)+Math.floor(r/2)
    t.terrain[index]=['plains','pasture','forest','hills','mountain','coast','water'].indexOf(type)
    t.river[index]=river==='1'
    t.land.shore[index]=shore==='1'
    t.land.road[index]=Number(road)
    t.land.flow[index]=flow===''?-1:Number(flow)
  }
  const edges=draw(t)
  let flows=0
  for(const [index,edge] of edges.entries()){
    if(t.land.shore[index])assert(edge.shore,map+' coast '+index)
    for(const [i,other] of edge.neighbors.entries()){
      if(edge.road & (1<<i))assert(edges[other.index].road & (1<<((i+3)%6)),map+' road '+index)
    }
    const i=t.land.flow[index]
    if(i<0)continue
    flows++
    assert(edge.river & (1<<i),map+' outflow '+index)
    assert(edges[edge.neighbors[i].index].river & (1<<((i+3)%6)),map+' inflow '+index)
  }
  console.log(map,rows.length,'tiles,',flows,'directed flows')
}
console.log('PASS all 64 river, road and coast masks, open edges, wrap and engine maps')

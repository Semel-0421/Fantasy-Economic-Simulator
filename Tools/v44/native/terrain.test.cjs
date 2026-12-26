const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const vm=require('node:vm')
const code=['world-map.js','terrain.js'].map(file=>fs.readFileSync(path.join(__dirname,file),'utf8')).join('\n')
const {engineLayout,terrainEdges,riverArt}=vm.runInNewContext(code+'\n;({engineLayout,terrainEdges,riverArt})')

function grid(cols,rows,wrap){
  const empty=n=>Array(cols*rows).fill(n)
  return {cols,rows,wrap,node:empty(-1),terrain:empty(0),river:empty(false),
    land:{flow:empty(-1),holder:empty(-1),shore:empty(false),road:empty(0)}}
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

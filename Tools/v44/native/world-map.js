// The engine owns connectivity. The worker fits that graph to a seeded landscape.
async function generateWorldMap(view,source){
  const tiles=source.map_tiles
  let layout
  if(tiles) layout=engineLayout(tiles,source.nodes)
  else{
    const seed=view.story?'scenario-'+view.story.id:'free-'+source.seed
    const worker=new Worker('world-worker.js')
    try{
      layout=await new Promise((resolve,reject)=>{
        worker.onmessage=({data})=>data.layout?resolve(data.layout):reject(Error(data.error))
        worker.onerror=e=>reject(Error(e.message))
        worker.onmessageerror=()=>reject(Error('Invalid world data'))
        worker.postMessage({seed,map:{nodes:source.nodes,routes:view.atlas.routes}})
      })
    }finally{worker.terminate()}
  }

  const pixel=({q,r})=>({x:(q+r/2+0.75)*108,y:(r+1)*93})
  const period=tiles?.wrap===false?0:layout.cols*108
  const width=layout.cols*108+(tiles?108:54),height=(layout.rows+1)*93
  const points=new Map(),occupied=new Set()
  for(const n of view.atlas.nodes){
    const cell=layout.nodeHexes.get(n.id)
    if(!cell){
      if(tiles)continue
      throw Error('Missing map location '+n.id)
    }
    const key=cell.q+','+cell.r
    if(occupied.has(key))throw Error('Duplicate map location '+key)
    occupied.add(key)
    const tile=layout.hexes.get(key)
    points.set(n.id,{...n,...pixel(cell),tile:tile.index,nationId:tile.nation,regionId:tile.region})
  }
  if(!points.size)throw Error('Missing map locations')
  // Keep a single scaled terrain layer instead of a DOM image for each ocean cell.
  const canvas=document.createElement('canvas')
  const scale=Math.min(0.5,4096/Math.max(width,height))
  canvas.width=Math.ceil(width*scale)
  canvas.height=Math.ceil(height*scale)
  const ctx=canvas.getContext('2d')
  ctx.scale(canvas.width/width,canvas.height/height)
  const sprites=new Map()
  const terrain=new Set([...layout.hexes.values()].map(h=>h.terrain))
  const channels=new Set()
  if(tiles?.land){
    if(terrain.has('coast'))terrain.add('plains')
    for(const tile of layout.hexes.values()){
      tile.edges=terrainEdges(tile,layout,tiles)
      if(tile.terrain!=='water' && tile.edges.river)for(const name of riverArt(tile.edges.river))channels.add('overlays/'+name)
    }
  }
  const files=[...terrain].flatMap(t=>['terrain/'+t,'variants/'+t+'1','variants/'+t+'2'])
  files.push(...channels)
  for(const [dir] of hexSides){
    for(const type of ['shore','border','region'])files.push('overlays/'+type+'_'+dir)
  }
  await Promise.all(files.map(async file=>{
    const img=new Image()
    img.src='assets/map/'+file+'.png'
    try{
      await img.decode()
      sprites.set(file,img)
    }catch(error){
      if(file.startsWith('terrain/'))throw error
    }
  }))
  ctx.imageSmoothingEnabled=false
  for(const tile of layout.hexes.values()){
    const {x,y}=pixel(tile)
    // The old coast sprite always had water on its south side.
    const ground=tile.edges && tile.terrain==='coast'?'plains':tile.terrain
    const variant=((tile.q*31+tile.r*17+tile.q*tile.r*13)>>>0)%5
    const base=sprites.get('terrain/'+ground)
    const img=variant<2?sprites.get('variants/'+ground+(variant+1)):base
    ctx.drawImage(img??base,x-55,y-64,110,128)
    if(tile.water>=0){
      ctx.fillStyle=waterTints[tile.water%waterTints.length]
      ctx.beginPath()
      for(const [i,[dx,dy]] of hexCorners.entries()){
        if(i===0)ctx.moveTo(x+dx,y+dy)
        else ctx.lineTo(x+dx,y+dy)
      }
      ctx.fill()
    }
  }
  ctx.strokeStyle='#4896ac'
  ctx.lineWidth=6
  ctx.lineCap='round'
  ctx.beginPath()
  const connected=channels.size && [...channels].every(name=>sprites.has(name))
  for(const river of connected?[]:layout.rivers){
    const a=pixel(river.from),b=pixel(river.to)
    for(const [from,to] of worldSegments(a,b,period)){
      ctx.moveTo(from.x,from.y)
      ctx.lineTo(to.x,to.y)
    }
  }
  ctx.stroke()
  const boundaries={border:'',region:''}
  // Tile borders are inward-facing. Paint both banks of a shared boundary.
  for(const tile of layout.hexes.values()){
    if(tile.terrain==='water')continue
    const {x,y}=pixel(tile)
    for(const [i,[dir,dq,dr]] of hexSides.entries()){
      const r=tile.r+dr
      const q=tile.q+dq
      const col=q+Math.floor(r/2)
      const wrapped=period?q-Math.floor(col/layout.cols)*layout.cols:q
      const other=tile.edges?tile.edges.neighbors[i]:layout.hexes.get(wrapped+','+r)
      const edge=mapBoundary(tile,other)
      if(tile.edges){
        const shore=tile.edges.shore & (1<<i)
        if(edge==='shore' && !shore)continue
        paintFringe(ctx,tile,other,i,x,y,shore)
      }
      if(!edge)continue
      // Keep a single vector edge at overview scale, plus the copy at a wrapped seam.
      if(edge!=='shore' && (i<3 || q!==wrapped)){
        const [ax,ay]=hexCorners[i], [bx,by]=hexCorners[(i+1)%6]
        boundaries[edge]+=`M${x+ax} ${y+ay}L${x+bx} ${y+by}`
      }
      const img=sprites.get('overlays/'+edge+'_'+dir)
      if(img)ctx.drawImage(img,x-54,y-62,108,124)
    }
  }
  if(connected)for(const tile of layout.hexes.values()){
    if(!tile.edges.river)continue
    const {x,y}=pixel(tile)
    paintRiver(ctx,tile,sprites,x,y)
  }
  if(tiles?.land){
    paintWorks(ctx,tiles,pixel,layout)
  }
  return {width,height,period,points,canvas,boundaries,seed:layout.worldSeed,
    tilePoint:tiles?index=>Number.isInteger(index) && index>=0 && index<tiles.node.length
      ?pixel(axialTile(index,tiles.cols)):null:null,
    routePoint:tiles?([q,r])=>pixel({q,r}):null}

}

const tileTerrain=['plains','pasture','forest','hills','mountain','coast','water']
const waterTints=['#0a56821c','#2da4a34d','#193f7e40','#8eaed23d']

// The map file has already settled claims at frontiers. Keep its assignment and count
// direct crown land separately from the regions, even within a single nation.
function territoryIndex(tiles,nodes){
  const holders=tiles?.land?.holder
  if(!holders)return null
  const land=new Map(),realms=new Map()
  for(const [i,id] of holders.entries()){
    const owner=nodes[id]
    if(tiles.terrain[i]===6 || !owner || ![1,2].includes(owner.level))continue
    const nation=owner.level===1?id:owner.parent
    if(!land.has(id))land.set(id,{id,nation,tiles:[],places:[]})
    const part=land.get(id)
    part.tiles.push(i)
    if(tiles.node[i]>=0)part.places.push(tiles.node[i])
    realms.set(nation,(realms.get(nation)??0)+1)
  }
  return land.size?{land,realms}:null
}

function territoryPath(world,indices){
  return indices.map(tile=>{
    const {x,y}=world.tilePoint(tile)
    return 'M'+x+' '+(y-62)+'l54 31v62l-54 31-54-31v-62Z'
  }).join('')
}

function bindTerritories({chart,world,territory,nodes,tiles,reach,name,centre,pan,story}){
  const {land}=territory
  const words=(ko,en)=>window.english?en:ko
  const count=n=>n+words('칸',n===1?' tile':' tiles')
  const crown=id=>nodes[id].level===1
  const title=id=>crown(id)?name(id)+' · '+words('왕령 황무지','Crown waste'):name(id)
  const key=chart.parentElement.parentElement.querySelector('.mapKey')
  const caption=key.querySelector('#siteCaption')
  const list=[...land.keys()].sort((a,b)=>land.get(a).nation-land.get(b).nation || a-b)
  caption.insertAdjacentHTML('afterend',`<div class="landChoice">
    <button type="button" id="territoryToggle" aria-pressed="false" aria-controls="territorySelect">${words('영토 보기','Territories')}</button>
    <select id="territorySelect" hidden aria-label="${words('영토 선택','Choose territory')}">${list.map(i=>
      '<option value="'+i+'">'+title(i)+' · '+count(land.get(i).tiles.length)+'</option>').join('')}</select>
    ${story?'':'<button type="button" id="areaReport">'+words('지역 현황','Region report')+'</button>'}
  </div>`)
  const toggle=key.querySelector('#territoryToggle'),select=key.querySelector('#territorySelect')
  const report=key.querySelector('#areaReport')
  const svg=chart.querySelector('svg')
  const initial=caption.innerHTML
  let layer
  const highlightSite=id=>{
    const cells=reach?.bySettlement?.[id]
    layer.querySelector('.settlementWash').setAttribute('d',cells?territoryPath(world,cells):'')
    caption.innerHTML=cells?.length
      ?name(id)+' · '+words('배정 ','Assigned ')+count(cells.length)+' · '+title(Number(select.value))
      :title(Number(select.value))+' · '+words('정착지에 커서를 올리면 배정된 칸이 보입니다.','Point to a settlement to see its tiles.')
  }
  const focus=part=>{
    if(!part)return
    if(report)report.dataset.region=part.id
    select.value=String(part.id)
    if(!layer || layer.dataset.area===select.value)return
    const prior=layer.querySelector('.chosenLand')
    prior?.classList.remove('chosenLand')
    layer.querySelector('[data-owner="'+part.id+'"]').classList.add('chosenLand')
    layer.dataset.area=select.value
  }
  const here=land.get(tiles.land.holder[centre])??land.values().next().value
  const show=enabled=>{
    territory.enabled=enabled
    toggle.setAttribute('aria-pressed',String(enabled))
    select.hidden=!enabled
    chart.classList.toggle('political',enabled)
    if(enabled && !layer){
      // One path per landowner, below route ink and buttons, only when requested.
      svg.querySelector('defs').insertAdjacentHTML('afterend','<g class="landWash">'+list.map(id=>
        '<path data-owner="'+id+'" class="'+(crown(id)?'waste':'province')+'" d="'+territoryPath(world,land.get(id).tiles)+'"/>').join('')+'<path class="settlementWash"/></g>')
      layer=svg.querySelector('.landWash')
    }
    const district=enabled?land.get(territory.selected)??here:here
    focus(district)
    if(enabled)highlightSite(district.id===here.id?tiles.node[centre]:null)
    else caption.innerHTML=initial
  }
  toggle.onclick=()=>show(!territory.enabled)
  select.onchange=()=>{
    const part=land.get(Number(select.value))
    territory.selected=part.id
    focus(part)
    highlightSite(null)
    pan(world.points.get(part.places[0])??world.tilePoint(part.tiles[0]))
  }
  const highlight=e=>{
    if(!territory.enabled)return
    const site=e.target.closest('.site')
    if(site){
      const id=Number(site.dataset.node)
      const holder=tiles.land.holder[world.points.get(id)?.tile]
      if(land.has(holder)){
        territory.selected=holder
        focus(land.get(holder))
        highlightSite(id)
      }
    }else highlightSite(null)
  }
  chart.addEventListener('pointerover',highlight)
  chart.addEventListener('focusin',highlight)
  for(const event of ['pointerleave','focusout'])chart.addEventListener(event,()=>{
    if(territory.enabled)highlightSite(null)
  })
  show(Boolean(territory.enabled))
}

function axialTile(index,cols){
  const r=Math.floor(index/cols)
  return {q:index%cols-Math.floor(r/2),r}
}

function engineLayout(tiles,nodes){
  const {cols,rows,wrap,land}=tiles
  const hexes=new Map(),nodeHexes=new Map(),rivers=[]
  for(const [index,ground] of tiles.terrain.entries()){
    const cell=axialTile(index,cols)
    const holder=nodes[land?.holder[index]]
    const tile={...cell,index,terrain:tileTerrain[ground],shore:land?.shore[index],water:land?.water?.[index],
      region:holder?.level===2?holder.id:-1,
      nation:holder?.level===2?holder.parent:holder?.level===1?holder.id:-1}
    hexes.set(tile.q+','+tile.r,tile)
    if(tiles.node[index]>=0)nodeHexes.set(tiles.node[index],cell)
    const direction=hexSides[land?.flow[index]]
    if(direction){
      const r=cell.r+direction[2]
      const q=cell.q+direction[1]
      const col=q+Math.floor(r/2)
      const next=r>=0 && r<rows && (wrap || col>=0 && col<cols)
      rivers.push({from:cell,to:next?{q:wrap?q-Math.floor(col/cols)*cols:q,r}:{q:(q+cell.q)/2,r:(r+cell.r)/2}})
    }else if(tiles.river[index]){
      rivers.push({from:{q:cell.q-0.16,r:cell.r},to:{q:cell.q+0.16,r:cell.r}})
    }
  }
  return {cols,rows,hexes,nodeHexes,rivers,worldSeed:'engine'}
}

function paintWorks(ctx,tiles,pixel,layout){
  const {road,road_joins,paving,works}=tiles.land
  const at=index=>pixel(axialTile(index,tiles.cols))
  if(layout)paintRoads(ctx,layout,tiles.land,pixel)
  else for(const [tile,grade] of road.entries()){
    const {x,y}=at(tile)
    const quarters=paving?.[tile]
    const wear=grade>=2 && quarters!=null?(4-quarters)/4:0
    if(road_joins){
      const mask=road_joins[tile]
      if(!mask)continue
      ctx.beginPath()
      for(const [direction,[,q,r]] of hexSides.entries()){
        if(!(mask & (1<<direction)))continue
        ctx.moveTo(x,y)
        ctx.lineTo(x+(q+r/2)*54,y+r*46.5)
      }
      ctx.lineCap='round'
      ctx.strokeStyle='#492f21'
      ctx.lineWidth=10+grade*2
      ctx.stroke()
      ctx.strokeStyle=['#b7804b','#b7804b','#dfc69b','#f5e0bf'][grade]
      ctx.lineWidth=6+grade*2
      ctx.stroke()
      if(wear){
        ctx.strokeStyle='#725746'
        ctx.lineWidth*=wear
        ctx.stroke()
      }
      continue
    }
    if(!grade)continue
    const width=26+grade*9
    ctx.fillStyle='#492f21'
    ctx.fillRect(x-width/2-2,y-5,width+4,10)
    ctx.fillStyle=['','#b7804b','#dfc69b','#f5e0bf'][grade]
    ctx.fillRect(x-width/2,y-3,width,6)
    if(wear){
      ctx.fillStyle='#725746'
      ctx.fillRect(x-width/2,y-3,width*wear,6)
    }
  }
  for(const work of works){
    for(const tile of work.tiles){
      const {x,y}=at(tile)
      const dx=(work.kind%3-1)*14,dy=work.kind<3?-20:work.kind<6?17:work.kind<9?-37:35
      ctx.beginPath()
      ctx.arc(x+dx,y+dy,7,0,Math.PI*2)
      ctx.lineWidth=3
      ctx.strokeStyle='#352a22'
      ctx.stroke()
      ctx.fillStyle=work.finished?(['#b5cf80','#e4a58b','#83c8d4','#dbc078','#f1d48d','#ffe7be',
        '#fff5dc','#bac2d5','#ed8a59','#b7e39c','#efc34e'][work.kind]??'#ffdfab'):'#4e4138'
      ctx.fill()
    }
  }
}

// Draw both ends of a wrapped crossing instead of a line across the entire world.
function worldSegments(a,b,period){
  if(!period || Math.abs(a.x-b.x)<=period/2)return [[a,b]]
  const shift=a.x>b.x?period:-period
  return [[a,{x:b.x+shift,y:b.y}],[{x:a.x-shift,y:a.y},b]]
}

// Axial directions follow the same order as mapgen/hex.ts.
const hexCorners=[[54,-31],[54,31],[0,62],[-54,31],[-54,-31],[0,-62]]
const hexSides=[['e',1,0],['se',0,1],['sw',-1,1],['w',-1,0],['nw',0,-1],['ne',1,-1]]
function mapBoundary(a,b){
  if(!b || b.terrain==='water')return 'shore'
  if(a.nation<0 || b.nation<0)return null
  if(a.nation!==b.nation)return 'border'
  return a.region!==b.region && (a.index!=null || (a.region>=0 && b.region>=0))?'region':null
}

// The six directional sprites run from the centre of one tile to its edge.
function routeArt(a,b,terrain,active){
  const dx=b.x-a.x,dy=b.y-a.y
  const i=hexSides.findIndex(([,q,r])=>(q+r/2)*108===dx && r*93===dy)
  if(i<0 || (terrain!==0 && terrain!==3))return ''
  const type=terrain===3?'sea':active?'route':'road'
  return [a,b].map((p,j)=>{
    const dir=hexSides[(i+3*j)%6][0]
    return `<image x="${p.x-54}" y="${p.y-62}" width="108" height="124" preserveAspectRatio="none" href="assets/map/overlays/${type}_${dir}.png"/>`
  }).join('')
}

// Bit order is the engine's E, SE, SW, W, NW, NE. A river needs an explicit outlet.
function terrainEdges(tile,layout,tiles){
  const {land,river:wet}=tiles
  const water=tile.terrain==='water'
  let shore=0,river=0,road=0
  const neighbors=hexSides.map(([,dq,dr],i)=>{
    const r=tile.r+dr
    let q=tile.q+dq
    if(tiles.wrap)q-=Math.floor((q+Math.floor(r/2))/layout.cols)*layout.cols
    const other=layout.hexes.get(q+','+r)
    if(!other)return
    const sea=other.terrain==='water'
    if(!water && sea && tile.shore)shore|=1<<i
    const joins=land.road_joins
    if(!water && !sea && (joins?joins[tile.index] & (1<<i):land.road[tile.index] && land.road[other.index]))road|=1<<i
    if((wet[tile.index] && land.flow[tile.index]===i && (sea || wet[other.index])) ||
       (wet[other.index] && land.flow[other.index]===(i+3)%6 && (water || wet[tile.index])))river|=1<<i
    return other
  })
  return {neighbors,shore,river,road}
}

function riverArt(mask){
  const arms=hexSides.filter((_,i)=>mask & (1<<i)).map(([name])=>name)
  if(arms.length===2)return ['river_'+arms.join('_')]
  return arms.map(name=>'river_'+name)
}

// Break the straight boundary with small clusters on the adjoining side.
function paintFringe(ctx,tile,other,side,x,y,shore){
  if(!other || (tile.terrain===other.terrain && !shore))return
  const grove=tile.terrain==='forest' && ['plains','pasture','hills','coast'].includes(other.terrain)
  if(!shore && !grove)return
  const [a,b]=hexCorners[side],[c,d]=hexCorners[(side+1)%6]
  const seed=tile.index*13+side*41
  for(let k=0;k<9;k++){
    const t=(k+0.5)/9
    const u=a+(c-a)*t,v=b+(d-b)*t
    const noise=(seed+k*7+k*k)%11
    const scale=1+(noise+3)/54
    const px=x+Math.round(u*scale/4)*4,py=y+Math.round(v*scale/4)*4
    if(grove){
      if(noise>6)continue
      ctx.fillStyle='#468575'
      ctx.fillRect(px-3,py-3,8,8)
      ctx.fillStyle='#82bc89'
      ctx.fillRect(px-3,py-6,5,6)
    }else{
      ctx.fillStyle='#8ad2d0'
      ctx.fillRect(px-5,py-4,10,8)
      if(noise<4){
        ctx.fillStyle='#d0f8e5'
        ctx.fillRect(px-4,py-3,7,3)
      }
      if(tile.terrain==='coast'){
        ctx.fillStyle=noise>5?'#efbd86':'#ffda99'
        ctx.fillRect(x+Math.round(u*.8)-6,y+Math.round(v*.8)-5,13,12)
      }
    }
  }
}

function paintRiver(ctx,tile,sprites,x,y){
  const mask=tile.edges.river
  if(tile.terrain==='water'){
    // At each outlet only the water continues past the coastal edge.
    for(const [i,[,q,r]] of hexSides.entries()){
      if(!(mask & (1<<i)))continue
      const dx=q+r/2,dy=r*0.86
      const u=x+dx*54,v=y+r*46.5
      ctx.fillStyle='#64afc0'
      ctx.fillRect(u-dx*5-8,v-dy*5-8,16,16)
      ctx.fillStyle='#a4dfda'
      ctx.fillRect(u-dx*14-4,v-dy*14-2,9,4)
    }
    return
  }
  const arms=riverArt(mask)
  for(const name of arms){
    const img=sprites.get('overlays/'+name)
    if(img)ctx.drawImage(img,x-54,y-62,108,124)
  }
  if(arms.length>1){
    ctx.fillStyle='#64afc0'
    ctx.fillRect(x-9,y-9,18,18)
    ctx.fillStyle='#a4dfda'
    ctx.fillRect(x-5,y-3,10,4)
  }
}

// A crossing needs a road on each bank, independent of any road along the river.
function riverCrossing(road,river){
  if(!(river & (river-1)))return
  const ends=road & ~river
  const channels=hexSides.map((_,i)=>i).filter(i=>river & (1<<i))
  for(const gap of [3,2])for(let i=0;i<6;i++){
    const j=(i+gap)%6
    if(!(ends & (1<<i)) || !(ends & (1<<j)))continue
    const between=d=>(d-i+6)%6<gap
    if(channels.some(between) && channels.some(d=>!between(d)))return [i,j]
  }
}

function paintCrossing(ctx,x,y,sides){
  for(const i of sides){
    ctx.save()
    ctx.translate(x,y)
    ctx.rotate(i*Math.PI/3)
    ctx.fillStyle='#492438'
    ctx.fillRect(0,-13,21,26)
    ctx.fillStyle='#ffda8e'
    ctx.fillRect(0,-7,20,14)
    ctx.fillStyle='#af623b'
    ctx.fillRect(8,-7,4,14)
    for(const post of [-13,6]){
      ctx.fillStyle='#ffe7a8'
      ctx.fillRect(15,post,7,7)
    }
    ctx.restore()
  }
}

// Engine joins also include ungraded endpoints. Grade adjacency is for legacy maps.
// Draw both halves to the shared midpoint so widths can change at the edge.
function paintRoads(ctx,layout,land,pixel){
  ctx.lineCap='round'
  for(const pass of ['edge','earth','paving']){
    for(const tile of layout.hexes.values()){
      const grade=land.road[tile.index]
      const paving=grade>=2?land.paving?.[tile.index]:0
      if(!tile.edges.road && (land.road_joins || !grade))continue
      if(tile.terrain==='water' || (pass==='paving' && !paving))continue
      const {x,y}=pixel(tile)
      const width=4+grade*2
      ctx.lineWidth=width+(pass==='edge'?5:pass==='earth'?0:-3)
      ctx.strokeStyle=pass==='edge'?'#765040':pass==='earth'?'#d79760':grade===3?'#fff2c9':'#f9d49a'
      ctx.beginPath()
      if(!tile.edges.road){
        ctx.moveTo(x-5,y)
        ctx.lineTo(x+5,y)
      }
      if(pass==='paving')ctx.setLineDash(paving===4?[]:[54*paving/4,80])
      for(const [i,[,q,r]] of hexSides.entries()){
        if(!(tile.edges.road & (1<<i)))continue
        const dx=(q+r/2)*54,dy=r*46.5
        const alongRiver=tile.edges.river & (1<<i)
        // Stay on the right bank downstream. Both halves share this offset.
        const shift=alongRiver?(land.flow[tile.index]===i?1:-1)/3:0
        const bend=alongRiver?shift:(Math.min(tile.index,tile.edges.neighbors[i].index)%7-3)/22
        ctx.moveTo(x,y)
        ctx.quadraticCurveTo(x+dx/2-dy*bend,y+dy/2+dx*bend,x+dx-dy*shift,y+dy+dx*shift)
      }
      ctx.stroke()
      if(pass==='earth' && tile.edges.river){
        const across=riverCrossing(tile.edges.road,tile.edges.river)
        if(across)paintCrossing(ctx,x,y,across)
      }
    }
  }
  ctx.setLineDash([])
}

// The first point is where the player stands. The quoted steps exclude it.
function walkPoints(world,tiles){
  if(!world?.tilePoint)return []
  const points=[]
  for(const tile of tiles){
    let point=world.tilePoint(tile)
    if(!point)return []
    if(points.length){
      const previous=points.at(-1)
      point=worldSegments(previous,point,world.period)[0][1]
      const dx=Math.abs(point.x-previous.x),dy=Math.abs(point.y-previous.y)
      if(!((dx===108 && dy===0)||(dx===54 && dy===93)))return []
    }
    points.push(point)
  }
  return points
}

function drawWalkMap(canvas,world,tiles){
  const points=walkPoints(world,tiles)
  canvas.hidden=points.length<2
  if(canvas.hidden)return
  const ctx=canvas.getContext('2d')
  const {width:w,height:h}=canvas
  const xs=points.map(p=>p.x),ys=points.map(p=>p.y)
  const left=Math.min(...xs),right=Math.max(...xs),top=Math.min(...ys),bottom=Math.max(...ys)
  const scale=Math.min(.7,(w-80)/(right-left),(h-80)/(bottom-top))
  const x=(w-(right+left)*scale)/2,y=(h-(bottom+top)*scale)/2
  ctx.imageSmoothingEnabled=false
  ctx.clearRect(0,0,w,h)
  for(const shift of world.period?[-world.period,0,world.period]:[0]){
    ctx.drawImage(world.canvas,x+shift*scale,y,world.width*scale,world.height*scale)
  }
  ctx.lineJoin='round'
  ctx.beginPath()
  for(const p of points)ctx.lineTo(x+p.x*scale,y+p.y*scale)
  for(const [color,width] of [['#492636',11],['#ffdf75',5]]){
    ctx.strokeStyle=color
    ctx.lineWidth=width
    ctx.stroke()
  }
  for(const [p,end] of [[points[0],false],[points.at(-1),true]]){
    ctx.save()
    ctx.translate(x+p.x*scale,y+p.y*scale)
    ctx.beginPath()
    if(end){
      ctx.rotate(Math.PI/4)
      ctx.rect(-10,-10,20,20)
    }else ctx.arc(0,0,11,0,Math.PI*2)
    ctx.fillStyle=end?'#ffdf75':'#175953'
    ctx.fill()
    for(const [color,width] of [['#462433',6],['#fff4d7',2]]){
      ctx.strokeStyle=color
      ctx.lineWidth=width
      ctx.stroke()
    }
    ctx.restore()
  }
}

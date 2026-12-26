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

function paintRiver(ctx,mask,sprites,x,y){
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

// Engine joins also include ungraded endpoints. Grade adjacency is for legacy maps.
// Draw both halves to the shared midpoint so widths can change at the edge.
function paintRoads(ctx,layout,land,pixel){
  ctx.lineCap='round'
  for(const pass of ['edge','earth','paving']){
    for(const tile of layout.hexes.values()){
      const grade=land.road[tile.index]
      const paving=land.paving[tile.index]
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
        const bend=(Math.min(tile.index,tile.edges.neighbors[i].index)%7-3)/22
        ctx.moveTo(x,y)
        ctx.quadraticCurveTo(x+dx/2-dy*bend,y+dy/2+dx*bend,x+dx,y+dy)
      }
      ctx.stroke()
    }
  }
  ctx.setLineDash([])
}

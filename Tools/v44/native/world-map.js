// The engine owns connectivity. The worker fits that graph to a seeded landscape.
async function generateWorldMap(view,source){
  const seed=view.story?'scenario-'+view.story.id:'free-'+source.seed
  const worker=new Worker('world-worker.js')
  let layout
  try{
    layout=await new Promise((resolve,reject)=>{
      worker.onmessage=({data})=>data.layout?resolve(data.layout):reject(Error(data.error))
      worker.onerror=e=>reject(Error(e.message))
      worker.onmessageerror=()=>reject(Error('Invalid world data'))
      worker.postMessage({seed,map:{nodes:source.nodes,routes:view.atlas.routes}})
    })
  }finally{worker.terminate()}

  const pixel=({q,r})=>({x:(q+r/2+0.75)*108,y:(r+1)*93})
  const period=layout.cols*108
  const width=period+54,height=(layout.rows+1)*93
  const points=new Map(),occupied=new Set()
  for(const n of view.atlas.nodes){
    const cell=layout.nodeHexes.get(n.id)
    if(!cell)throw Error('Missing map location '+n.id)
    const key=cell.q+','+cell.r
    if(occupied.has(key))throw Error('Duplicate map location '+key)
    occupied.add(key)
    const tile=layout.hexes.get(key)
    points.set(n.id,{...n,...pixel(cell),nationId:tile.nation,regionId:tile.region})
  }
  // Keep a single scaled terrain layer instead of a DOM image for each ocean cell.
  const canvas=document.createElement('canvas')
  const scale=Math.min(0.5,4096/Math.max(width,height))
  canvas.width=Math.ceil(width*scale)
  canvas.height=Math.ceil(height*scale)
  const ctx=canvas.getContext('2d')
  ctx.scale(canvas.width/width,canvas.height/height)
  const sprites=new Map()
  const terrain=new Set([...layout.hexes.values()].map(h=>h.terrain))
  const files=[...terrain].flatMap(t=>['terrain/'+t,'variants/'+t+'1','variants/'+t+'2'])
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
    const variant=((tile.q*31+tile.r*17)>>>0)%7
    const base=sprites.get('terrain/'+tile.terrain)
    const img=variant<2?sprites.get('variants/'+tile.terrain+(variant+1)):base
    ctx.drawImage(img??base,x-55,y-64,110,128)
  }
  ctx.strokeStyle='#4896ac'
  ctx.lineWidth=6
  ctx.lineCap='round'
  ctx.beginPath()
  for(const river of layout.rivers){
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
      const wrapped=q-Math.floor(col/layout.cols)*layout.cols
      const other=layout.hexes.get(wrapped+','+r)
      const edge=mapBoundary(tile,other)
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
  return {width,height,period,points,canvas,boundaries,seed:layout.worldSeed}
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
  return a.region>=0 && b.region>=0 && a.region!==b.region?'region':null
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

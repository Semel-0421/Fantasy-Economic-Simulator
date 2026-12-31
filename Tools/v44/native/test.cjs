const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const {pathToFileURL} = require('node:url')
const {chromium} = require('playwright-core')
const dir = path.join(__dirname, 'dist')
// Check each local scene separately from the shared artwork count.
const overlays=['parcel','saffra-tray','solith-case','river-barge','covered-cart','draft-walk','draft-rest',
  'coastal-sail','merchant-sail','bow-foam'].map(name=>'assets/scenes/'+name+'.png')
const localArt=[
  'bread-gate','wheel-shed','stone-quay','net-mending','flatbread-oven','shaded-pier','tidal-lane',
  'tyre-trough','saffra-beds','solith-hills','luneth-yard','mirel-shed','turning-clay','argen-yard',
  'woodland-lane','varn-pasture','mountain-fleece','argen-wedge','argen-slate','mythar-chest','coil-jars',
  'elowen-cove','dravine-light','solith-pass','keshite-cloth','salt-crock','iron-pass','pasture-loom',
].map(name=>'assets/scenes/'+name+'.png').concat(overlays)
for(const file of localArt){
  const png=fs.readFileSync(path.join(dir,file))
  if(overlays.includes(file))assert.equal(png[25],6,'RGBA overlay '+file)
  else{
    const width=png.readUInt32BE(16),height=png.readUInt32BE(20)
    assert.ok(width>=1600 && height>=900 && Math.abs(width/height-16/9)<0.01,file)
  }
}
for(const scene of ['trade-road','stone-trail','river-bank','open-sea']){
  const file='assets/scenes/'+scene+'.webp'
  const art=fs.readFileSync(path.join(dir,file))
  assert.equal(art.toString('ascii',12,16),'VP8L',file)
  assert.ok(art.equals(fs.readFileSync(path.join(__dirname,'..',file))),file)
}
const files = fs.readdirSync(dir, {recursive:true}).map(f => f.replaceAll('\\','/')).filter(f=>!localArt.includes(f))
assert(!files.some(f=>/\.wasm$|engine43|legacy|\.csv$|\.ron$|\.cjs$/.test(f)))
assert.equal(files.filter(f=>f.endsWith('.png')&&!f.startsWith('advisors/')&&!f.startsWith('locals/')&&!f.startsWith('film/')).length,379)
assert(files.includes('assets/ui/research-house.png'))
assert.deepEqual(files.filter(f=>f.startsWith('film/')).sort(),files.includes('opening-film.js')?
  ['film/logo-edge.png','film/map.png','film/opening-r5.mp4']:['film/logo-edge.png'])
for(const scene of ['meadow','forest','highland','coast','post','exchange','auction']){
  const png=fs.readFileSync(path.join(dir,'assets/scenes/'+scene+'-pixel.png'))
  assert.deepEqual([png.readUInt32BE(16),png.readUInt32BE(20)],[1672,941],scene)
}
assert.deepEqual(fs.readFileSync(path.join(dir,'film/logo-edge.png')),fs.readFileSync(path.join(__dirname,'../../opening/public/title/logo-edge.png')))
assert.equal(files.filter(f=>f.startsWith('advisors/')&&f.endsWith('.png')).length,10)
assert(fs.readFileSync(path.join(dir,'index.html'),'utf8').includes('<script src="translate.js"></script>'))
assert(files.includes('world-worker.js'))
assert(files.includes('world-map.js'))
for (const file of files.filter(f=>f.endsWith('.js'))) {
  const script=fs.readFileSync(path.join(dir,file),'utf8')
  const workers=script.match(/new\s+Worker\s*\([^)]*\)/g)??[]
  assert.deepEqual(workers,file==='world-map.js'?["new Worker('world-worker.js')"]:[])
  assert.doesNotMatch(script,/indexedDB|WasmSim|localhost|127\.0\.0\.1/)
}
// Resolve the art from the checked-in geography, including city and village names shared by both maps.
const regional={}
for(const file of ['paths.js','places.js'])
  require('node:vm').runInNewContext(fs.readFileSync(path.join(dir,file),'utf8'),{window:regional})
const table=name=>fs.readFileSync(path.join(__dirname,'../../../data/fullscale/'+name+'.csv'),'utf8')
  .split(/\r?\n/).filter(line=>line&&!line.startsWith('#')).slice(1).map(line=>line.split(','))
const raw=table('specialties')
const settlements=new Map(table('map_nodes').map(([key,,level,,tags,,,,port],id)=>[
  key,{key,id,kind:level.toLowerCase(),port:port==='1',
    specialties:raw.filter(([tag])=>tags.split('|').includes(tag)).map(([,good])=>good)}
]))
const selected=new Set()
let covered=0
for(const [,,terrain,river,key] of table('map_tiles')){
  if(!key)continue
  const node=settlements.get(key)
  const ground=['plains','pasture','forest','hills','mountain','coast'].indexOf(terrain)
  const file=regional.v44Places.regionalScene(node,node,ground,river==='1',node.port)
  if(file){selected.add(file);covered++}
}
const backgrounds=files.filter(file=>file.startsWith('assets/scenes/regions/')&&file.endsWith('.webp'))
assert.deepEqual([...selected].sort(),backgrounds.sort(),'orphan or missing regional scene')
assert.deepEqual([covered,selected.size],[1500,404])
require('./stalls.test.cjs')(files)
for(const file of backgrounds){
  const webp=fs.readFileSync(path.join(dir,file))
  assert.equal(webp.readUInt32LE(4)+8,webp.length,file)
  assert.equal(webp.toString('ascii',8,16),'WEBPVP8 ',file)
  const w=webp.readUInt16LE(26)&16383,h=webp.readUInt16LE(28)&16383
  assert.ok(w>=1600&&h>=900&&Math.abs(w/h-16/9)<0.01,file)
}
const roster={}
require('node:vm').runInNewContext(fs.readFileSync(path.join(dir,'names.js'),'utf8'),{window:roster})
for(const world of ['free','fullscale']){
  for(const [file,lookup] of [['goods','goodName'],['facilities','facilityName']]){
    const rows=fs.readFileSync(path.join(__dirname,'../../../data',world,file+'.csv'),'utf8')
      .split(/\r?\n/).filter(line=>line.trim()&&!line.startsWith('#')).slice(1)
    assert(rows.length>0)
    for(const row of rows){
      const key=row.split(',')[0]
      assert.match(roster.names43[lookup](key),/[가-힣]/,world+' '+file+' '+key)
    }
  }
}
require('node:vm').runInNewContext(fs.readFileSync(path.join(dir,'locals.js'),'utf8'),{window:roster})
assert.equal(new Set(roster.localPeople.map(p=>p.id)).size,86)
assert.equal(roster.localPeople.filter(p=>p.second).length,2)
const sites=fs.readFileSync(path.join(__dirname,'../../../data/free/map_nodes.csv'),'utf8').trim().split(/\r?\n/)
  .map(line=>line.split(',')).filter(row=>['City','Village'].includes(row[2]))
assert.equal(sites.length,28)
assert.equal(roster.localPeople.filter(p=>p.weeks.length===4).length,78)
for(const [key] of sites)for(let i=0;i<4;i++){
  assert(roster.localPeople.some(p=>p.weeks[i%p.weeks.length]===key),key+' week '+(i+1))
}
for(const person of roster.localPeople){
  assert(person.weeks.every(key=>sites.some(row=>row[0]===key)))
  assert([1,4].includes(person.weeks.length))
}
require('node:vm').runInNewContext(fs.readFileSync(path.join(dir,'world-people.js'),'utf8'),{window:roster})
const world=roster.worldPeople
const nodes=new Set(fs.readFileSync(path.join(__dirname,'../../../data/fullscale/map_nodes.csv'),'utf8')
  .trim().split(/\r?\n/).slice(1).map(row=>row.split(',')[0]))
assert.equal(world.length,245)
assert.equal(new Set(world.map(p=>p.id)).size,245)
assert.equal(world.filter(p=>p.scope).length,75)
assert.equal(world.filter(p=>p.second).length,10)
assert.equal(world.filter(p=>p.role==='채용').length,100)
for(const person of world){
  assert(person.first && person.weeks.length)
  if(person.scope)assert(nodes.has(person.scope))
  else {
    assert(person.weeks.some(Boolean))
    assert(person.weeks.every(key=>!key||nodes.has(key)),person.name)
  }
}
for(let id=1;id<=250;id++)for(const prefix of ['','elf/','furry/']){
  for(const size of ['button','popup']){
    const png=fs.readFileSync(path.join(dir,'locals',prefix,size,String(id).padStart(3,'0')+'.png'))
    assert.deepEqual([png.readUInt32BE(16),png.readUInt32BE(20)],size==='button'?[80,100]:[224,280])
  }
}
async function test(){
  const browser = await chromium.launch({...(process.env.V44_CHROMIUM ? {executablePath:process.env.V44_CHROMIUM} : {channel:"msedge"})})
  try {
    for(const height of [720,800]){
      const page = await browser.newPage({viewport:{width:1280,height},offline:true})
      const errors=[]
      page.on('pageerror',e=>errors.push(e.message))
      page.on('requestfailed',r=>errors.push(r.url()))
      await page.goto(pathToFileURL(path.join(dir,'index.html')).href)
      await page.evaluate(()=>document.fonts.ready)
      assert.equal(await page.locator('.welcome button:disabled').count(),5)
      assert.match(await page.locator('.welcome').innerText(),/엔진 연결/)
      const logo=page.locator('.welcome .title43 img')
      assert.equal(await logo.count(),1)
      assert.deepEqual(await logo.evaluate(async img=>{await img.decode();return [img.naturalWidth,img.naturalHeight]}),[380,151])
      assert.doesNotMatch(await page.locator('footer').innerText(),/실제 엔진 연결판/)
      assert(await page.evaluate(()=>[...document.images].every(i=>i.naturalWidth>0)))
      const box=await page.locator('.welcome section').boundingBox()
      assert(box.y>=0 && box.y+box.height<=height && box.x>=0 && box.x+box.width<=1280)
      await page.keyboard.press('Tab')
      assert.equal(await page.evaluate(()=>document.activeElement.className),'help43')
      await page.keyboard.press('Enter')
      await page.locator('dialog[open]').waitFor()
      await page.keyboard.press('Escape')
      await page.waitForFunction(()=>!document.querySelector('dialog') && document.activeElement.className==='help43')
      await page.locator('.help43').click()
      await page.locator('dialog button').click()
      await page.waitForFunction(()=>!document.querySelector('dialog'))
      await page.evaluate(()=>document.activeElement.blur())
      await page.keyboard.press('Enter')
      await page.keyboard.press('n')
      assert.equal(await page.evaluate(()=>window.S.page),'start')
      assert.deepEqual(errors,[])
      await page.screenshot({path:path.join(__dirname,'title-'+height+'.png')})
      await page.close()
    }
  } finally { await browser.close() }
}
test().then(()=>console.log('Offline shell PASS'))

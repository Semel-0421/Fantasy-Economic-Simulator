// Build presentation assets only. No engine snapshot, build toolchain or server.
const fs = require('node:fs')
const path = require('node:path')
const {buildSync} = require('esbuild')
const root = path.resolve(__dirname, '..')
const out = path.join(__dirname, 'dist')
const input = file => path.join(root,file)
const output = file => path.join(out,file)
const read = file => fs.readFileSync(input(file),'utf8')
const write = (file,value) => fs.writeFileSync(output(file),value)
fs.rmSync(out,{recursive:true,force:true})
fs.mkdirSync(out)
const logo = '../opening/public/title/logo-edge.png'
const html = read('index.html').replace(logo,'film/logo-edge.png')
// Only the disconnected title uses the older game controllers.
const controllers = [...html.matchAll(/<script src="([\w.-]+\.js)"><\/script>/g)]
  .map(match=>match[1]).filter(file=>!['paths.js','sprites.js','translate.js','names.js','adapter.js'].includes(file))
let shell = html.replace('</head>','<link rel="stylesheet" href="desk.css"><link rel="stylesheet" href="atlas7.css"><link rel="stylesheet" href="insights.css"><link rel="stylesheet" href="research.css"><link rel="stylesheet" href="community.css"><link rel="stylesheet" href="story.css"><link rel="stylesheet" href="preferences.css"><link rel="stylesheet" href="stalls.css"></head>')
for (const file of controllers) shell = shell.replace(`<script src="${file}"></script>`,'')
if(require('./film-assets.cjs')(out)){
  shell=shell.replace('</head>','<link rel="stylesheet" href="opening-film.css"></head>')
    .replace('</body>','<script src="opening-film.js"></script></body>')
}
shell = shell.replace('<script src="paths.js">','<script src="money.js"></script><script src="english.js"></script><script src="paths.js">')
write('index.html',shell.replace('</body>',`<script src="portraits.js"></script><script src="preferences.js"></script><script src="statistics.js"></script><script src="insights.js"></script><script src="story.js"></script><script src="banking.js"></script><script src="counter-audit.js"></script><script src="counter.js"></script><script src="listing.js"></script><script src="company.js"></script><script src="research.js"></script><script src="community.js"></script><script src="journey.js"></script><script src="locals.js"></script><script src="world-people.js"></script><script src="people-en.js"></script><script src="places.js"></script><script src="terrain.js"></script><script src="world-map.js"></script><script src="atlas.js"></script><script src="moments.js"></script><script src="neighbours.js"></script><script src="shop-talk.js"></script><script src="stalls.js"></script><script src="settlements.js"></script><script src="desk.js" data-offline="${controllers.join(' ')}"></script></body>`))
for (const file of ['money.js','english.js','locals.js','world-people.js','people-en.js','story.js','story.css','statistics.js','insights.js','insights.css','research.js','research.css','community.js','community.css','portraits.js','preferences.js','preferences.css','atlas7.css','desk.css','settlements.js','desk.js','places.js','terrain.js','world-map.js','atlas.js','journey.js','listing.js','company.js','banking.js','counter-audit.js','counter.js','moments.js','neighbours.js','shop-talk.js','stalls.js','stalls.css']) fs.copyFileSync(path.join(__dirname,file),output(file))
for (const [,file] of html.matchAll(/(?:href|src)="([\w.-]+\.(?:css|js))"/g)) {
  if (['paths.js','names.js','translate.js'].includes(file)) continue
  const source = file==='adapter.js' ? path.join(__dirname,file) : input(file)
  fs.copyFileSync(source,output(file))
}
// The title also needs the artwork in source previews without the movie.
if (!fs.existsSync(output('film/logo-edge.png'))) {
  const png=fs.readFileSync(input(logo))
  if (png.subarray(0,8).toString('hex')!=='89504e470d0a1a0a') throw Error('Missing PNG or Git LFS object: '+logo)
  fs.mkdirSync(output('film'),{recursive:true})
  write('film/logo-edge.png',png)
}
fs.cpSync(path.join(__dirname,'advisors'),output('advisors'),{recursive:true})
fs.cpSync(path.join(__dirname,'locals'),output('locals'),{recursive:true})
buildSync({entryPoints:[path.join(__dirname,'mapgen/gen/layout_worker.ts')],
  bundle:true,platform:'browser',outfile:output('world-worker.js')})
const paths = {}
for (const dir of ['art','assets']) {
  for (const item of fs.readdirSync(input(dir),{recursive:true})) {
    const webp=item.endsWith('.webp')
    if (!item.endsWith('.png') && !webp) continue
    const key = dir+'/'+item.replaceAll('\\','/')
    const header=fs.readFileSync(input(key)).subarray(0,12)
    const valid=webp ? header.toString('ascii',0,4)==='RIFF' && header.toString('ascii',8)==='WEBP'
      : header.subarray(0,8).equals(Buffer.from('89504e470d0a1a0a','hex'))
    if (!valid) throw Error('Missing image or Git LFS object: '+key)
    fs.mkdirSync(path.dirname(output(key)),{recursive:true})
    fs.copyFileSync(input(key),output(key))
    if (dir==='assets') paths[key]=key
  }
}
const meter = 'assets/ui/controls/meter-empty.png'
if (!paths[meter]) throw Error(meter)
paths['assets/ui/panels/track.png']=meter
write('paths.js','window.files='+JSON.stringify(paths))
for (const file of fs.readdirSync(out).filter(f=>f.endsWith('.css'))) {
  for (const [,asset] of fs.readFileSync(output(file),'utf8').matchAll(/url\((?!data:)([^)]+)\)/g))
    if (!fs.existsSync(output(asset))) throw Error(file+' references '+asset)
}
function bundle(folder,filename,contents){
  const resolveDir=path.resolve(__dirname,'locale',folder)
  buildSync({stdin:{contents,resolveDir,loader:'ts'},bundle:true,outfile:output(filename)})
}
bundle('data','names.js',"import {names} from './name-data/ko';import {englishNames} from './name-data/en';import {createNames} from './name-generator';window.names43=createNames(window.english?englishNames:names)")
bundle('i18n','translate.js',"import {scenarioKo} from './scenario/ko';import {createScenarioTranslator} from './scenario-translator';import {normalizeScenarioMoneyText} from './scenario-money-text';window.translate43=createScenarioTranslator(scenarioKo);window.normalizeScenarioMoneyText=normalizeScenarioMoneyText")
console.log('Desktop UI built:',Object.keys(paths).length,'asset keys')

// Build presentation assets only. No engine snapshot, build toolchain or server.
const fs = require('node:fs')
const path = require('node:path')
const {buildSync} = require('../../../web/node_modules/esbuild')
const root = path.resolve(__dirname, '..')
const out = path.join(__dirname, 'dist')
const input = file => path.join(root,file)
const output = file => path.join(out,file)
const read = file => fs.readFileSync(input(file),'utf8')
const write = (file,value) => fs.writeFileSync(output(file),value)
fs.rmSync(out,{recursive:true,force:true})
fs.mkdirSync(out)
const html = read('index.html')
write('index.html',html)
for (const [,file] of html.matchAll(/(?:href|src)="([\w.-]+\.(?:css|js))"/g)) {
  if (['paths.js','names.js','translate.js'].includes(file)) continue
  const source = file==='adapter.js' ? path.join(__dirname,file) : input(file)
  fs.copyFileSync(source,output(file))
}
const paths = {}
for (const dir of ['art','assets']) {
  for (const item of fs.readdirSync(input(dir),{recursive:true})) {
    if (!item.endsWith('.png')) continue
    const key = dir+'/'+item.replaceAll('\\','/')
    if (!fs.readFileSync(input(key)).subarray(0,8).equals(Buffer.from('89504e470d0a1a0a','hex')))
      throw Error('Missing PNG or Git LFS object: '+key)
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
  for (const [,asset] of read(file).matchAll(/url\((?!data:)([^)]+)\)/g))
    if (!fs.existsSync(output(asset))) throw Error(file+' references '+asset)
}
function bundle(folder,filename,contents){
  const resolveDir=path.resolve(__dirname,'../../../web/src',folder)
  buildSync({stdin:{contents,resolveDir,loader:'ts'},bundle:true,outfile:output(filename)})
}
bundle('data','names.js',"import {names} from './name-data/ko';import {createNames} from './name-generator';window.names43=createNames(names)")
bundle('i18n','translate.js',"import {scenarioKo} from './scenario/ko';import {createScenarioTranslator} from './scenario-translator';window.translate43=createScenarioTranslator(scenarioKo)")
console.log('Desktop UI built:',Object.keys(paths).length,'asset keys')

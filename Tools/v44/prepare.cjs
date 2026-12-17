// Rebuild the isolated V44 review package without touching the checkout's engine.
const fs = require('node:fs')
const path = require('node:path')
const {execFileSync} = require('node:child_process')
const {createRequire} = require('node:module')
process.chdir(__dirname)
const pinned = '737cc8c553ed789f0afd220db53d0ce962bb1b7b'
const root = path.resolve('.snapshot')
const engine = path.join(root, 'engine')
const run = (bin, args, cwd=__dirname) => execFileSync(bin, args, {cwd, stdio:'inherit'})
const bindgen = process.env.WASM_BINDGEN || 'wasm-bindgen'
const version = execFileSync(bindgen, ['--version'], {encoding:'utf8'}).trim()
if (version !== 'wasm-bindgen 0.2.100') throw Error('Expected wasm-bindgen 0.2.100, found '+version)
const {buildSync} = createRequire(path.resolve('../../web/package.json'))('esbuild')
fs.mkdirSync(root,{recursive:true})
const archive = path.join(root,'source.tar')
run('git',['archive','--format=tar','-o',archive,pinned,'engine','web/src/data','web/src/i18n'],path.resolve('../..'))
run('tar',['-xf',archive,'-C',root])
fs.unlinkSync(archive)
const crate = path.join(engine,'fes-wasm')
const manifest = path.join(crate,'Cargo.toml')
const lib = path.join(crate,'src/lib.rs')
const read = p=>fs.readFileSync(p,'utf8').replaceAll('\r\n','\n')
fs.writeFileSync(manifest,read(manifest).replace('serde_json = { workspace = true }\n','').replace('[dependencies]','[dependencies]\nserde_json = { workspace = true }'))
fs.writeFileSync(lib,read(lib).replace('use fes_core::{Fx, NodeId};','mod operations;\nuse fes_core::{Fx, NodeId};').replace('            "purse" =>','            "operations" => to_js(&operations::view(ctx)),\n            "purse" =>'))
fs.copyFileSync('binding/operations.rs',path.join(crate,'src/operations.rs'))
const target = path.join(root,'target')
run('cargo',['build','--locked','-p','fes-wasm','--release','--target','wasm32-unknown-unknown','--target-dir',target],engine)
run(bindgen,['--target','web','--out-dir','pkg',path.join(target,'wasm32-unknown-unknown/release/fes_wasm.wasm')])
const bundle=(folder,outfile,contents)=>buildSync({stdin:{contents,resolveDir:path.join(root,'web/src',folder),loader:'ts'},bundle:true,outfile})
bundle('data','names.js',"import {names} from './name-data/ko';import {createNames} from './name-generator';window.names43=createNames(names)")
bundle('i18n','translate.js',"import {scenarioKo} from './scenario/ko';import {createScenarioTranslator} from './scenario-translator';window.translate43=createScenarioTranslator(scenarioKo)")
const paths={}
for(const rel of fs.readdirSync('assets',{recursive:true})){
 if(!rel.endsWith('.png')) continue
 const key='assets/'+rel.replaceAll('\\','/')
 paths[key]=key
}
paths['assets/ui/panels/track.png']='assets/ui/controls/meter-empty.png'
fs.writeFileSync('paths.js','window.files='+JSON.stringify(paths))
console.log('V44 ready',Object.keys(paths).length,'asset paths')

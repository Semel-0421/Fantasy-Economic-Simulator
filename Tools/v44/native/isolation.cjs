const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const {execFileSync} = require('node:child_process')
const read = file=>fs.readFileSync(path.join(__dirname,file),'utf8')
for(const dep of Object.keys(require('./package.json').devDependencies)){
  const local = fs.realpathSync(path.join(__dirname,'node_modules',dep))
  assert(fs.realpathSync(require.resolve(dep)).startsWith(local+path.sep), dep)
}
for(const file of ['build.cjs','adapter.js','test.cjs','smoke.cjs','adapter.test.cjs','package.json','tauri.conf.json','Cargo.toml']){
  assert.doesNotMatch(read(file),/\.\.[/\\].*(?:web|engine)[/\\]|wasm-bindgen|wasm32|prepare\.cjs|require\(['"][^'"]*engine43|new WasmSim/i,file)
}
// Check selected host dependencies. Lockfiles also include inactive targets.
const graph=execFileSync('cargo',['tree','--locked','-e','normal,build','--prefix','none'],{cwd:__dirname,encoding:'utf8'})
assert.doesNotMatch(graph,/^(?:wasm-bindgen\S*|web-sys|js-sys|fes-wasm) v/m)
console.log('Native dependencies PASS')

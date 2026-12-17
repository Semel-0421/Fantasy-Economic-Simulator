// Export a source-only desktop workspace. Refuse to merge into an existing folder.
const fs = require('node:fs')
const path = require('node:path')
const base = path.dirname(__dirname)
if (!process.argv[2]) throw Error('Supply a new destination directory')
const dest = path.resolve(process.argv[2])
const relative = path.relative(base,dest)
if (!relative || !(relative.startsWith('..'+path.sep) || path.isAbsolute(relative)))
  throw Error('Choose a location outside the source tree')
const generated = new Set(['names.js','paths.js','translate.js','adapter.js'])
const html = fs.readFileSync(path.join(base,'index.html'),'utf8')
const pages = [...html.matchAll(/(?:href|src)="([\w.-]+\.(?:css|js))"/g)]
  .map(match=>match[1]).filter(file=>!generated.has(file))
const native = [
  'package.json','package-lock.json','Cargo.toml','Cargo.lock','tauri.conf.json',
  'build.rs','src','icons','locale','build.cjs','adapter.js','adapter.test.cjs',
  'smoke.cjs','test.cjs','isolation.cjs','export.cjs','.gitignore','README.md','README.ko.md','commands.csv'
]
fs.mkdirSync(dest)
for (const rel of ['index.html', ...pages, ...native.map(f=>'native/'+f)]) {
  fs.cpSync(path.join(base,rel),path.join(dest,rel),{recursive:true})
}
for (const folder of ['art','assets']) {
  const source = path.join(base,folder)
  for (const file of fs.readdirSync(source,{recursive:true})) {
    if(file.endsWith('.png')) fs.cpSync(path.join(source,file),path.join(dest,folder,file))
  }
}
console.log(path.join(dest,'native'))

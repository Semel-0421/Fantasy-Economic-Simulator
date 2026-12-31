// Export a source-only desktop workspace. Refuse to merge into an existing folder.
const fs = require('node:fs')
const path = require('node:path')
const base = path.dirname(__dirname)
if (!process.argv[2]) throw Error('Supply a new destination directory')
const workspace = path.resolve(process.argv[2])
const dest = path.join(workspace,'Tools','v44')
const relative = path.relative(base,dest)
if (!relative || !(relative.startsWith('..'+path.sep) || path.isAbsolute(relative)))
  throw Error('Choose a location outside the source tree')
const generated = new Set(['names.js','paths.js','translate.js','adapter.js'])
const html = fs.readFileSync(path.join(base,'index.html'),'utf8')
const pages = [...html.matchAll(/(?:href|src)="([\w.-]+\.(?:css|js))"/g)]
  .map(match=>match[1]).filter(file=>!generated.has(file))
const native = [
  'film-assets.cjs','opening-film.js','opening-film.css','film.test.cjs',
  'Setup.cs','package.ps1','reports.test.cjs','package.json','package-lock.json','Cargo.toml','Cargo.lock','tauri.conf.json',
  'build.rs','src','icons','locale','mapgen','places.js','places.test.cjs','terrain.js','terrain.test.cjs','design.test.cjs','world-map.js','fixtures','contract.md','counter.test.cjs','journey.test.cjs','trip-live.cjs','community-live.cjs','profiles.test.cjs','live-desk.cjs','commands-live.cjs','world-live.cjs','movement-live.cjs','atlas.test.cjs','scenario-translation.test.cjs','build.cjs','adapter.js','adapter.test.cjs',
  'neighbours.js','shop-talk.js','stalls.js','stalls.css','stalls.test.cjs',
  'advisors','locals','locals.js','world-people.js','people-en.js','story.js','story.css','statistics.js','statistics.test.cjs','insights.js','insights.css','research.js','research.test.cjs','research.css','community.js','community.css','portraits.js','portraits.test.cjs','preferences.js','preferences.css','atlas7.css','banking.js','banking.test.cjs','counter-audit.js','counter-audit.test.cjs','counter.js','listing.js','company.js','journey.js','atlas.js','moments.js','settlements.js','settlements.test.cjs','desk.js','money.js','money.test.cjs','english.js','desk.css','desk.test.cjs','english.test.cjs','english-screens.test.cjs','opening.test.cjs','moments.test.cjs','smoke.cjs','test.cjs','isolation.cjs','export.cjs','.gitignore','CLOUD.md','CLOUD.ko.md','README.md','README.ko.md','commands.csv','command-links.ko.tsv'
]
fs.mkdirSync(workspace)
fs.mkdirSync(dest,{recursive:true})
const repo=path.resolve(base,'../..')
for(const rel of ['blender/captions.json','blender/fonts.json','blender/lines','public/title','public/fonts/grenzegotisch']){
  fs.cpSync(path.join(repo,'Tools/opening',rel),path.join(workspace,'Tools/opening',rel),{recursive:true})
}
for(const rel of ['data/free','data/fullscale','data/scenarios','engine/Cargo.toml','engine/Cargo.lock',
  'engine/fes-core','engine/fes-data','engine/fes-save','engine/fes-sim','engine/fes-golden']){
  const src=path.join(repo,rel)
  fs.cpSync(src,path.join(workspace,rel),{recursive:true,filter:file=>!['target','.env'].includes(path.basename(file))})
}
for (const rel of ['index.html', ...pages, ...native.map(f=>'native/'+f)]) {
  fs.cpSync(path.join(base,rel),path.join(dest,rel),{recursive:true})
}
for (const folder of ['art','assets']) {
  const source = path.join(base,folder)
  for (const file of fs.readdirSync(source,{recursive:true})) {
    if(file.endsWith('.png')||file.endsWith('.webp')) fs.cpSync(path.join(source,file),path.join(dest,folder,file))
  }
}
console.log(path.join(dest,'native'))

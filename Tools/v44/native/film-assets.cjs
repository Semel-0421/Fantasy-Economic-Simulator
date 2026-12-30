const fs=require('node:fs')
const path=require('node:path')
const {execFileSync}=require('node:child_process')
const {buildSync}=require('esbuild')

module.exports=function filmAssets(out){
  const source=path.resolve(__dirname,'../../opening')
  const movie=process.env.FES_OPENING_WEBM||path.join(source,'out/opening.webm')
  if(!process.env.FES_OPENING_WEBM&&!fs.existsSync(movie)){
    console.warn('Source-only preview without the opening. Supply Tools/opening/out/opening.webm or FES_OPENING_WEBM.')
    return false
  }
  const folder=path.join(out,'film')
  fs.mkdirSync(folder)
  fs.copyFileSync(movie,path.join(folder,'opening.webm'))
  // The skipped and motion-off paths need the exact last picture without starting a video.
  execFileSync('ffmpeg',['-nostdin','-v','error','-threads','1','-sseof','-0.25','-i',path.join(folder,'opening.webm'),
    '-an','-vf','reverse','-frames:v','1','-threads','1',path.join(folder,'last.png')],{timeout:60000,windowsHide:true})
  const font=require('../../opening/blender/fonts.json').en.begin.file
  for(const [from,to] of [[font,'begin-en.ttf'],[path.join(path.dirname(font),'OFL.txt'),'OFL.txt'],
    ...['logo.png','logo-edge.png','end-en.png'].map(file=>['public/title/'+file,file])]){
    const bytes=fs.readFileSync(path.join(source,from))
    if(bytes.subarray(0,42).toString().startsWith('version https://git-lfs.github.com/'))throw Error('Missing opening LFS object: '+from)
    fs.writeFileSync(path.join(folder,to),bytes)
  }
  buildSync({entryPoints:[path.join(__dirname,'opening-film.js')],bundle:true,outfile:path.join(out,'opening-film.js')})
  fs.copyFileSync(path.join(__dirname,'opening-film.css'),path.join(out,'opening-film.css'))
  return true
}

const fs=require('node:fs')
const path=require('node:path')
const {execFileSync}=require('node:child_process')
const {buildSync}=require('esbuild')

module.exports=function filmAssets(out){
  const movie=path.resolve(process.env.FES_OPENING_MP4||path.join(__dirname,'../../opening/out/FES-opening-48s-R5.mp4'))
  if(!process.env.FES_OPENING_MP4&&!fs.existsSync(movie)){
    if(process.env.FES_OPENING_WEBM)throw Error('Use FES_OPENING_MP4 with the finished 48-second R5 film.')
    console.warn('Source-only preview without R5. Supply Tools/opening/out/FES-opening-48s-R5.mp4 or FES_OPENING_MP4.')
    return false
  }
  const options={timeout:60000,windowsHide:true}
  const info=execFileSync('ffprobe',['-v','error','-show_streams','-of','json',movie],options)
  const {streams}=JSON.parse(info.toString())
  const v=streams.find(s=>s.codec_type==='video'),a=streams.find(s=>s.codec_type==='audio')
  if(v?.codec_name!=='h264'||v.width!==1600||v.height!==900||v.nb_frames!=='2880'||Number(v.duration)!==48||
    v.avg_frame_rate!=='60/1'||a?.codec_name!=='aac'||a.channels!==2||Number(a.duration)!==48)
    throw Error('Expected the full R5 film (1600x900, 48s, 2880 frames, stereo).')
  const folder=path.join(out,'film')
  fs.mkdirSync(folder)
  // Frame 2430 has all three routes, before the quill, lettering and full-screen logo.
  execFileSync('ffmpeg',['-nostdin','-v','error','-threads','1','-ss','40.5','-i',movie,
    '-an','-frames:v','1','-threads','1',path.join(folder,'map.png')],options)
  buildSync({entryPoints:[path.join(__dirname,'opening-film.js')],bundle:true,outfile:path.join(out,'opening-film.js')})
  fs.copyFileSync(path.join(__dirname,'opening-film.css'),path.join(out,'opening-film.css'))
  fs.copyFileSync(movie,path.join(folder,'opening-r5.mp4'))
  return true
}

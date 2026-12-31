// R5 contains its own English lettering, animated title and soundtrack.
const korean=require('../../opening/blender/lines/ko.json')
const seen='v44-plan4-opening-r5-seen'

function subtitles(layer,video){
  const caption=document.createElement('div')
  caption.className='filmCaption'
  layer.append(caption)
  video.addEventListener('timeupdate',()=>{
    const frame=Math.round(video.currentTime*60)
    const text=frame>=2450?korean.end:frame>=60&&frame<210?korean.begin:''
    if(caption.textContent!==text)caption.textContent=text
  })
}

window.v44Opening=async function(root,stage){
  stage.querySelector('.welcome').classList.add('filmMenu')
  try{
    if(localStorage.getItem(seen)==='1')return
  }catch{return}
  if(document.body.classList.contains('still')||matchMedia('(prefers-reduced-motion: reduce)').matches)return

  const layer=document.createElement('div')
  layer.id='openingFilm'
  const video=document.createElement('video')
  video.playsInline=true
  layer.append(video)
  await new Promise(resolve=>{
    const keys=new AbortController()
    const swallow=e=>{e.preventDefault();e.stopImmediatePropagation()}
    function finish(event){
      if(keys.signal.aborted)return
      if(event?.type==='keydown'){
        if(!['Escape','Enter',' '].includes(event.key))return
        const repeat=e=>{if(e.repeat)swallow(e)}
        window.addEventListener('keydown',repeat,true)
        window.addEventListener('keyup',()=>window.removeEventListener('keydown',repeat,true),{capture:true,once:true})
      }
      if(event)swallow(event)
      keys.abort()
      layer.remove()
      stage.hidden=false
      resolve()
      video.pause()
      video.removeAttribute('src')
      video.load()
    }
    for(const type of ['keydown','click'])window.addEventListener(type,finish,{capture:true,signal:keys.signal})
    video.addEventListener('playing',()=>{
      try{localStorage.setItem(seen,'1')}catch{}
    },{once:true,signal:keys.signal})
    video.onended=()=>finish()
    video.onerror=()=>finish()
    try{
      stage.hidden=true
      root.append(layer)
      if(!window.english)subtitles(layer,video)
      video.src='film/opening-r5.mp4'
      video.play().catch(()=>finish())
    }catch(error){
      console.error(error)
      finish()
    }
  })
}

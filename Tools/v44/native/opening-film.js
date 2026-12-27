// The film has no baked-in text. Its cue sheet uses the original 1600 × 900 stage at 60 fps.
const cues=require('../../opening/blender/captions.json')
const lines={ko:require('../../opening/blender/lines/ko.json'),en:require('../../opening/blender/lines/en.json')}
const english=require('../../opening/blender/fonts.json').en
const seen='v44-plan4-opening-seen'
const titleText='Why Save the World When You Can Buy It? — A Fantasy Economic Sandbox'

function artwork(file,alt){
  const img=new Image()
  img.src='film/'+file+'.png'
  img.alt=alt
  return img
}

function caption(layer,cue,lang){
  const box=document.createElement('div')
  const [x,y,w,h]=cue.box
  box.dataset.line=cue.id
  box.style.cssText='left:'+x+'px;top:'+y+'px;width:'+w+'px;height:'+h+'px'
  layer.append(box)
  const line=lines[lang][cue.id]
  if(lang==='en'&&english[cue.id].hand)box.append(artwork('end-en',line))
  else{
    const text=document.createElement('span')
    text.textContent=line
    box.append(text)
    if(lang==='en'){
      const {size,weight,colour,outline}=english[cue.id]
      text.style.font=weight+' '+size+'px/1.25 OpeningEnglish'
      text.style.color='rgb('+colour+')'
      text.style.webkitTextStroke=2*outline.width+'px rgb('+outline.colour+')'
    }
    const fit=()=>{text.style.transform='scale('+Math.min(1,(w-8)/text.offsetWidth,(h-8)/text.offsetHeight)+')'}
    fit()
    document.fonts.ready.then(fit)
  }
  return frame=>{
    if(cue.reveal==='fade')box.style.opacity=Math.max(0,Math.min(1,(frame-cue.from)/24,(cue.to-frame)/24))
    else{
      const fraction=Math.max(0,Math.min(1,(frame-cue.from)/(cue.revealUntil-cue.from)))
      box.style.clipPath='inset(0 '+(100-100*fraction)+'% 0 0)'
    }
  }
}

window.v44Opening=async function(root,stage){
  const lang=window.english?'en':'ko'
  const title=stage.querySelector('.title43')
  stage.querySelector('.welcome').classList.add('filmMenu')
  if(lang==='en')title.replaceChildren(artwork('logo-edge',titleText))
  try{
    if(localStorage.getItem(seen)==='1')return
  }catch{return}
  if(document.body.classList.contains('still')||matchMedia('(prefers-reduced-motion: reduce)').matches)return

  const layer=document.createElement('div')
  layer.id='openingFilm'
  const video=document.createElement('video')
  video.playsInline=true
  const heading=title.cloneNode(true)
  if(lang==='en')heading.replaceChildren(artwork('logo',titleText))
  layer.append(video,heading)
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
      const draw=cues.map(cue=>caption(layer,cue,lang))
      function tick(_,metadata){
        if(keys.signal.aborted)return
        const frame=Math.round((metadata?.mediaTime??video.currentTime)*60)
        heading.hidden=frame<2610
        for(const update of draw)update(frame)
        if(video.requestVideoFrameCallback)video.requestVideoFrameCallback(tick)
        else requestAnimationFrame(tick)
      }
      // The film's own mix is independent of the game's music and effects settings.
      video.src='film/opening.webm'
      tick()
      video.play().catch(()=>finish())
    }catch(error){
      console.error(error)
      finish()
    }
  })
}

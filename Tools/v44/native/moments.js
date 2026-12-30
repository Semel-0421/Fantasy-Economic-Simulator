// What a trade and a journey look like. Every number comes from the engine's answer; this file only shows it.
function createMoments({root,byId,number,safe,chime}){
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  const balance=()=> (window.english?'Cash ':'현금 ')+window.v44Money.cash(shown)
  // Milliseconds, tuned here only. gap: between coins. chain: a trade this soon after the last one only rolls the cash on.
  const feel={flight:420,gap:45,bigGap:80,roll:400,bigRoll:700,chain:2500,firstTrip:3000,trip:1000,firstArrival:1800,arrival:900,guard:250}
  const still=()=>document.body.classList.contains('still')||matchMedia('(prefers-reduced-motion: reduce)').matches
  const layer=document.createElement('div')
  layer.id='moments'
  layer.setAttribute('aria-hidden','true')
  root.append(layer)
  // A box on screen, in the scene's own 1600 x 900 pixels.
  function spot(box){
    const frame=root.getBoundingClientRect(),scale=frame.width/root.offsetWidth
    return {x:(box.left+box.width/2-frame.left)/scale,y:(box.top+box.height/2-frame.top)/scale}
  }
  const mix=(a,b,p)=>Math.round(a+(b-a)*p)
  let cash=null,shown=0n,coins=[],last=-Infinity
  function stop(){
    cash=null
    coins=[]
    layer.replaceChildren()
  }
  function frame(now){
    if(!cash)return
    const text=byId('cash')?.querySelector('bdi')
    if(!text)return stop()
    const p=Math.max(0,Math.min(1,(now-cash.start)/cash.length))
    shown=cash.from+(cash.to-cash.from)*BigInt(Math.round((1-(1-p)**3)*10000))/10000n
    text.textContent=balance()
    coins=coins.filter(coin=>{
      const q=(now-coin.start)/feel.flight
      if(q>=1){coin.img.remove();return false}
      coin.img.style.opacity=q<0?0:1
      if(q>=0)coin.img.style.transform='translate('+mix(coin.a.x,coin.b.x,q*q)+'px,'+(mix(coin.a.y,coin.b.y,q*q)-Math.round(Math.sin(q*Math.PI)*coin.lift))+'px)'
      return true
    })
    if(p<1||coins.length)requestAnimationFrame(frame)
    else cash=null
  }
  function trade({side,total,from,to,origin,held}){
    const amount=BigInt(total),sold=side==='sell',now=performance.now()
    const again=now-last<feel.chain
    last=now
    const fly=!still() && !again && !!origin && amount>0n
    const wait=fly?feel.flight:0
    // Plain coin sounds: a sale's receipt does not say what the goods had cost, so no sound claims a gain.
    chime((sold?[[988,.08],[1319,.2]]:[[880,.08],[659,.16]]).map(([hz,length],i)=>[hz,length,wait/1000+i*.08]))
    if(still())return stop()
    const old=BigInt(from)
    const rolling=cash!=null
    if(!rolling)shown=old
    const share=Number(amount*100n/(old>amount?old:amount>0n?amount:1n))/100
    cash={from:shown,to:BigInt(to),start:now+wait,length:share<.3?feel.roll:feel.bigRoll}
    const purse=spot(byId('cash').getBoundingClientRect())
    if(fly){
      const count=share<.05?3:share<.15?4:share<.3?5:share<.6?7:10,desk=spot(origin)
      for(let i=0;i<count;i++){
        const img=new Image()
        img.src='assets/ui/icons/coin.png'
        img.alt=''
        img.className='coin'
        img.style.opacity=0
        layer.append(img)
        const near={x:desk.x+(i*53%120)-60,y:desk.y+(i*37%80)-40}
        coins.push({img,start:now+i*(count>5?feel.bigGap:feel.gap),lift:40+i%3*24,...(sold?{a:near,b:purse}:{a:purse,b:near})})
      }
    }
    layer.querySelector('b')?.remove()
    const delta=document.createElement('b')
    delta.className=sold?'gain':'loss'
    delta.textContent=(sold?'+':'')+money(sold?amount:-amount)
    delta.style.left=Math.round(purse.x)+'px'
    delta.style.animationDelay=wait+'ms'
    delta.onanimationend=()=>delta.remove()
    layer.append(delta)
    if(held){
      held.style.animationDelay=wait+'ms'
      held.classList.add('bounce')
    }
    // Before this frame is painted, so the new total never flashes ahead of the coins.
    byId('cash').querySelector('bdi').textContent=balance()
    if(!rolling)requestAnimationFrame(frame)
  }
  // A scene over the whole window. Any key or press ends it as soon as the engine has answered.
  function scene(id,html,prepare){
    const box=document.createElement('div'),began=performance.now()
    let wake
    box.id=id
    box.setAttribute('role','status')
    box.innerHTML=html
    prepare?.(box)
    root.append(box)
    // Hides the dialog that was just confirmed; it would lie above the scene.
    root.classList.add('waiting')
    const press=event=>{
      if(event.type==='keydown'){
        if(event.altKey||event.ctrlKey||event.metaKey)return
        event.preventDefault()
        event.stopImmediatePropagation()
        if(event.repeat)return
      }
      // The second half of a double click on the button that opened the scene is no skip.
      if(performance.now()-began<feel.guard)return
      view.skipped=true
      // Later, so this press cannot land on a button of the screen that follows.
      setTimeout(()=>wake?.())
    }
    for(const type of ['pointerdown','keydown'])window.addEventListener(type,press,true)
    const deaf=()=>{for(const type of ['pointerdown','keydown'])window.removeEventListener(type,press,true)}
    const view={box,skipped:false,deaf,
      until:length=>view.skipped?null:new Promise(done=>{
        wake=done
        setTimeout(done,Math.max(0,length-(performance.now()-began)))
      }),
      clear(){
        deaf()
        box.remove()
        root.classList.remove('waiting')
      }}
    return view
  }
  const wagon=(paused=false)=>`<span class="wagon${paused||still()?'':' rolling'}"><img alt="" src="assets/scenes/covered-cart.png"></span>`
  // Joint masks use the original 1536 x 1024 resting painting. Keep its tack and outline at every scale.
  const source=new Image()
  source.src='assets/scenes/draft-rest.png'
  function walk(box){
    function paint(){
      if(!box.isConnected)return
      const canvas=document.createElement('canvas')
      canvas.width=512
      canvas.height=410
      const ctx=canvas.getContext('2d')
      if(!ctx)return
      const scale=344/source.width,style=getComputedStyle(box)
      const value=key=>Number(style.getPropertyValue(key))
      const strides=value('--strides')
      // One hoof stays planted while the wagon moves right and the road scrolls left.
      const reach=(value('--travel')+value('--scroll'))/strides/scale
      // Soften the thigh and shoulder where the painted coat overlaps the moving joint.
      function part(path,x,y,blend){
        const mask=new Path2D(path)
        let piece=source,left=0,top=0
        if(blend){
          left=x-144
          top=y-256
          piece=document.createElement('canvas')
          piece.width=288
          piece.height=320
          const layer=piece.getContext('2d')
          const shade=layer.createLinearGradient(0,blend-top,0,blend-top+62)
          shade.addColorStop(0,'transparent')
          shade.addColorStop(1,'black')
          layer.fillStyle=shade
          layer.fillRect(0,0,piece.width,piece.height)
          layer.globalCompositeOperation='source-in'
          layer.drawImage(source,-left,-top)
        }
        return (toX,toY,angle=0)=>{
          ctx.save()
          ctx.translate(toX,toY)
          ctx.rotate(angle)
          ctx.translate(-x,-y)
          ctx.clip(mask)
          ctx.drawImage(piece,left,top)
          ctx.restore()
        }
      }
      const tail=part('M200 280H488L475 336Q409 390 414 483L423 554 401 609 353 703V770H200Z',442,350)
      const body=part('M476 268H834L873 366Q914 427 1065 470L1074 518H1058L1054 546Q1020 586 950 579Q880 555 818 600Q692 633 585 576Q418 546 409 457Q411 384 476 322Z',929,433)
      const neck=part('M778 224L804 288Q820 375 883 431Q885 469 929 474Q1026 529 1068 517L1112 516H1330V60H778Z',929,433)
      const hind=[
        part('M443 505C441 462 497 444 542 443Q613 446 620 513Q621 544 585 589L542 665Q526 715 475 698Q430 675 457 622Q480 569 441 520Z',494,671,460),
        part('M449 663Q490 630 538 668L534 723Q542 761 561 792Q565 834 524 834Q480 838 467 794L471 761Q481 716 449 680Z',494,671),
        part('M467 798Q484 756 540 768L621 841V895H488L484 826 474 810Z',520,799)]
      const fore=[
        part('M809 551Q854 484 913 495Q979 506 958 558L907 682Q895 726 844 714Q804 705 824 645Q826 594 809 551Z',866,681,464),
        part('M822 677Q864 630 904 674Q878 760 887 795Q885 836 842 834Q802 834 798 796L822 717Z',866,681),
        part('M799 795Q810 754 879 770L928 836V896H790V805Z',845,797)]
      // Stance timing follows the walk in Rhodin et al. (2022), table 1. Swing shapes follow Muybridge 571 and 585.
      function leg(parts,phase,far){
        const front=parts===fore,stance=front ? .65 : .57
        const swing=Math.max(0,(phase-stance)/(1-stance))
        const lift=Math.sin(Math.PI*swing),early=Math.cos(Math.PI*swing)
        const arc=lift*lift*(2-lift)
        const step=reach*(stance/2-phase+swing*swing*(3-2*swing))
        const offset=far?(front?14:-14):0
        const x=(front?932:520)+step+offset
        // The heel comes up before the foot passes the standing leg. Unfold before landing.
        const pitch=arc*((front ? .77 : .45)+.87*early)
        const y=876-(far?12:0)-arc*(front?45:41)-26*Math.sin(pitch)
        const toe=front?14:27,height=front?79:77
        const ankleX=x-toe*Math.cos(pitch)+height*Math.sin(pitch)
        const ankleY=y-toe*Math.sin(pitch)-height*Math.cos(pitch)
        const angle=front ? .08-.0032*step+arc*(.08+.34*early) : -.17-.00285*step-.28*arc
        const shin=front?118:131
        const jointX=ankleX+shin*Math.sin(angle),jointY=ankleY-shin*Math.cos(angle)
        const rootX=(front?898:539)+step*.22+offset
        const upper=Math.atan2(rootX-jointX,jointY-(front?532-26*arc:475))
        parts[0](jointX,jointY,upper-(front ? .218 : .196))
        parts[1](jointX,jointY,angle-(front ? .179 : -.20))
        parts[2](ankleX,ankleY,pitch)
      }
      let last
      function draw(){
        if(!box.isConnected)return
        requestAnimationFrame(draw)
        const phase=value('--leg')*strides%1
        if(phase===last)return
        last=phase
        // The croup and head drop as the withers rise. Keep the trace pinned at the brass fitting.
        const beat=phase*2*Math.PI,weight=Math.cos(2*beat-.60)
        ctx.resetTransform()
        ctx.clearRect(0,0,canvas.width,canvas.height)
        ctx.setTransform(2*scale,0,0,2*scale,-80,-28)
        leg(hind,(phase+.5)%1,true)
        leg(fore,(phase+.25)%1,true)
        ctx.globalCompositeOperation='source-atop'
        ctx.fillStyle='#26142965'
        ctx.fillRect(0,0,source.width,source.height)
        ctx.globalCompositeOperation='source-over'
        tail(446,354+14*weight,.07*Math.sin(beat-.4))
        body(929,433-5*weight,-.04*weight)
        leg(hind,phase,false)
        leg(fore,(phase+.75)%1,false)
        neck(929,433-5*weight,.07*Math.cos(2*beat-.78))
      }
      draw()
      box.querySelector('.draft').append(canvas)
    }
    if(source.complete&&source.naturalWidth)paint()
    else source.addEventListener('load',paint,{once:true})
  }
  // Move inside one illustration. The edges of these paintings never need to tile.
  function trip({name,terrain,ownShip,week,first,from,to}){
    const length=first?feel.firstTrip:feel.trip
    const waiting=from===to
    const boat=terrain===2?'river-barge':terrain===3?(ownShip?'merchant-sail':'coastal-sail'):''
    const view=scene('trip',`<i class="far"></i>
      <div class="ride">${boat?`<img alt="" src="assets/scenes/${boat}.png">`:wagon(waiting)+'<span class="draft"></span>'}<i></i></div>
      <p><b>${waiting?'한 주 대기':'목적지'} · ${safe(name)}</b><small>${number(week)}주차</small></p>`)
    view.box.classList.add(terrain===2?'river':terrain===3?'sea':terrain===4?'trail':'land')
    view.box.classList.toggle('paused',waiting)
    view.box.style.setProperty('--leg',from)
    if(!waiting)view.box.animate([{'--leg':from},{'--leg':to}],{duration:length,fill:'forwards'})
    if(!waiting&&!boat)walk(view.box)
    chime([[392,.12,0],[523,.18,.12]])
    // Without a line the request failed: leave at once.
    view.settle=async line=>{
      if(!line)return
      view.box.querySelector('small').textContent=line
      await view.until(length)
      // The road stays behind the arrival that may follow, but must not swallow its keys.
      view.deaf()
    }
    return view
  }
  async function arrive({name,week,first,backdrop}){
    chime([[523,.12,0],[659,.12,.12],[784,.3,.24]])
    if(still())return
    const view=scene('arrival',`<b>${safe(name)}</b><small>${week}주차 · 도착</small>`,backdrop)
    await view.until(first?feel.firstArrival:feel.arrival)
    view.clear()
  }
  return {still,stop,trade,wagon,trip,arrive,refuse:()=>chime([[196,.16,0],[147,.24,.14]])}
}

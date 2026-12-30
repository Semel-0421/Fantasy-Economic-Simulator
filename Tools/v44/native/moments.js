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

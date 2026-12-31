// Trades and journeys in the built page, against a stand-in engine. V44_SHOTS=<folder> keeps pictures.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path')
const {chromium}=require('playwright-core')
const dist=path.join(__dirname,'dist')

function engine(){
  const sound=[]
  window.sound=sound
  // Pitch and wait of every tone, without a sound card.
  window.AudioContext=class{
    state='running';currentTime=0;destination={}
    createOscillator(){return {frequency:{set value(hz){sound.push(hz)}},connect:x=>x,start(){},stop(){}}}
    createGain(){return {gain:{setValueAtTime(){},linearRampToValueAtTime(){},exponentialRampToValueAtTime(){}},connect:x=>x}}
  }
  const goods=[{good:0,name:'cheese@low',price:9,stock:40,holding:3},{good:1,name:'wheat',price:4,stock:9,holding:0}]
  const nodes=[{id:0,name:'수도',kind:'city'},{id:1,name:'항구',kind:'village'},{id:2,name:'섬',kind:'city'}].map(n=>({...n,x:20+n.id*20,y:30}))
  const view={node:0,week:1,balance:500,city:'수도',goods,ledger:[],actions:[],accounts:[],knownQuotes:[],
    atlas:{nodes,routes:[{from:0,to:1,turns:1,terrain:0},{from:1,to:0,turns:1,terrain:0},{from:0,to:2,turns:2,terrain:3}],localListings:[]},
    board:{requests:[],lot:null},journey:{active:false,wallets:[500],localContinent:0},
    insights:{reports:[],news:[],economy:[],history:[],routes:[]},holdings:{company:null,companyCash:null,uses:[],cart:[],facilities:[]},
    settlement:{nodeKey:'capital',market:true,places:[{kind:'market',key:'market',actions:[]}]}}
  window.sim={view,fill:null,refuse:false,delay:20,story:false}
  const site=id=>nodes.find(n=>n.id===id).name
  Object.defineProperty(window,'gamePort',{set(){},get:()=>({connect:async()=>true,rpc:async(op,p)=>{
    await new Promise(done=>setTimeout(done,op==='advance'?sim.delay:20))
    if(op==='geography')throw Error('none')
    if(op==='freeEras')return [1,2,3,4]
    if(op.startsWith('read'))return false
    if(op==='start'){if(sim.river)view.atlas.routes[2].terrain=2
      if(sim.story)view.story={events:[],contracts:[],ended:false};return structuredClone(view)}
    if(op==='mapRoutes')return []
    if(op==='tradeBoard')return {good:p.good,buyMax:20,saleable:20,bids:[],cancellable:[]}
    if(op==='preview'||op==='buy'||op==='sell'){
      if(sim.refuse)throw Error('보유금이 부족합니다.')
      const side=op==='preview'?p.side??'buy':op
      const qty=sim.fill??p.qty,total=qty*(side==='sell'?29:3),good=goods[p.good]
      const row={side,good:p.good,name:good.name,requested:p.qty,qty,price:3,fills:[],fee:0,total,week:view.week,receipt:view.ledger.length+1}
      if(op!=='preview'){
        good.holding+=side==='sell'?-qty:qty
        view.balance+=side==='sell'?total:-total
        // In a scenario the week also costs something.
        if(view.story){view.week++;view.balance-=7}
        view.ledger.push(row)
      }
      Object.assign(row,{balance:view.balance,holding:good.holding})
      return structuredClone(op==='preview'?row:view)
    }
    const turns=view.atlas.routes.find(r=>r.from===view.node&&r.to===p?.destination)?.turns
    if(op==='previewTravel')return {to:p.destination,arrivalWeek:view.week+turns,baseWeeks:turns,weeks:turns,fee:6,passage:0,guards:0,insurance:0,feeCurrency:0,toll:3,tollCurrency:0,affordable:true}
    if(op==='travel'||op==='advance'||op==='wait'){
      if(sim.refuse)throw Error('출발할 수 없습니다.')
      const events=[],j=view.journey
      if(op==='travel'){
        Object.assign(j,{active:true,waitLimit:null,destination:p.destination,remaining:turns,arrivalWeek:view.week+turns})
        view.balance-=9;view.settlement=null
        if(p.destination===2){
          sim.passage=j.shipAtPort?0:20
          j.shipAtPort=true
        }
        events.push({kind:'departure'})
      }else if(op==='wait')j.arrivalWeek++
      else if(j.active && --j.remaining===0){
        j.active=false;view.node=j.destination;view.city=site(view.node)
        events.push({kind:'arrival',week:view.week,destination:view.node})
      }
      view.week++
      view.ledger.push({action:op,passage:sim.passage,orderWeek:view.week-1,week:view.week,destination:p?.destination,departureCost:6,toll:3,balance:view.balance,events})
      return structuredClone(view)
    }
    throw Error(op)
  }})})
}

async function test(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  const errors=[]
  const shot=async(page,name)=>process.env.V44_SHOTS && page.screenshot({path:path.join(process.env.V44_SHOTS,name+'.png')})
  async function open({options={},saved={},story=false,river=false,own=false}={}){
    const page=await browser.newPage({viewport:{width:1280,height:720},...options})
    page.setDefaultTimeout(8000)
    page.on('pageerror',error=>errors.push(error.message))
    await page.route('**/*',route=>{
      const file=path.join(dist,decodeURIComponent(new URL(route.request().url()).pathname).slice(1)||'index.html')
      return fs.existsSync(file)?route.fulfill({path:file}):route.fulfill({status:404,body:''})
    })
    await page.addInitScript(engine)
    await page.addInitScript(([saved,story,river,own])=>{
      sim.view.journey.shipAtPort=own
      sim.river=river
      sim.story=story
      localStorage.setItem('v44-plan4-options',JSON.stringify(saved))
      localStorage.setItem('v44-plan4-opening-r5-seen','1')
    },[saved,story,river,own])
    await page.goto('http://v44.test/')
    await page.waitForSelector('#start:enabled')
    await page.keyboard.press('Shift')
    await page.click('#start')
    await page.waitForSelector('#city, #map')
    // Record every value the cash shows, and the most coins and deltas seen at once.
    await page.evaluate(()=>{
      window.watch=()=>{
        window.seen={cash:[],coins:0,delta:null,bounce:0,trip:0,arrival:0}
        window.sound.length=0
      }
      watch()
      // Time the actual input and first interactive frame, excluding driver waits on either side.
      document.addEventListener('click',event=>{
        if(event.target.closest('#travel,#advance'))seen.confirmed=performance.now()
      },true)
      const cashPattern=window.english?/^Cash ([\d,]+) gold ([\d,]+) silver$/:/^현금 ([\d,]+)골드 ([\d,]+)실버$/
      const look=()=>{
        if(seen.confirmed!=null&&seen.readyAfter==null&&document.querySelector('#desk:not([inert])')){
          seen.readyAfter=performance.now()-seen.confirmed
        }
        const text=document.querySelector('#cash')?.textContent
        if(text){
          const [,goldText,silverText]=cashPattern.exec(text)
          const gold=Number(goldText.replaceAll(',',''))
          const silver=Number(silverText.replaceAll(',',''))
          const cash=String(gold*100+silver)
          if(seen.cash.at(-1)!==cash)seen.cash.push(cash)
        }
        seen.coins=Math.max(seen.coins,document.querySelectorAll('#moments .coin').length)
        seen.delta??=document.querySelector('#moments b')?.textContent??null
        seen.bounce=Math.max(seen.bounce,document.querySelectorAll('.bounce').length)
        for(const id of ['trip','arrival'])seen[id]=Math.max(seen[id],document.querySelectorAll('#'+id).length)
        requestAnimationFrame(look)
      }
      look()
    })
    return page
  }
  // The answer is drawn once the screen takes input again.
  const idle=page=>page.waitForSelector('#desk:not([inert])')
  const travelTime=async page=>{
    await idle(page)
    await page.waitForFunction(()=>seen.readyAfter!=null)
    return page.evaluate(()=>seen.readyAfter)
  }
  const settled=page=>page.waitForFunction(()=>!document.querySelector('#moments').children.length)
  const market=async page=>{await page.click('#city');await page.click('#market');await page.waitForSelector('#preview:enabled')}
  async function order(page,side,qty){
    await page.fill('#qty',String(qty))
    await page.click('#preview')
    await page.waitForSelector('#'+side)
    await page.evaluate(()=>watch())
    await page.click('#'+side)
    await page.waitForSelector('dialog',{state:'detached'})
    await idle(page)
  }
  const seen=page=>page.evaluate(()=>({...seen,sound:[...sound]}))
  const coin=988,paid=880,refused=196

  async function trades(){
    const page=await open()
    await market(page)
    await order(page,'buy',3)
    await page.waitForTimeout(250)
    await shot(page,'buy')
    await settled(page)
    let now=await seen(page)
    assert.equal(now.cash[0],'500','the old total stays until the first coin lands')
    assert.equal(now.cash.at(-1),'491')
    assert.deepEqual([now.coins,now.delta,now.bounce],[3,'-9 실버',1])
    assert(now.sound.includes(paid) && !now.sound.includes(coin))
    assert.match(await page.innerText('#notice'),/하급 3개를 사서 -9 실버$/)
    // A sale that is large against the cash: more coins.
    await page.waitForTimeout(2600)
    await page.click('#sellMode')
    await page.waitForSelector('#preview:enabled')
    await order(page,'sell',4)
    await page.waitForTimeout(650)
    await shot(page,'sell')
    // The next order is open while the coins fly, and only rolls the cash on.
    await page.fill('#qty','1')
    await page.click('#preview')
    await page.click('#sell')
    await page.waitForFunction(()=>document.querySelector('#notice').textContent.endsWith('+29 실버'))
    await settled(page)
    now=await seen(page)
    assert.equal(now.cash.at(-1),'636')
    assert(now.cash.length>4,'rolls: '+now.cash)
    assert(now.cash.every((n,i)=>!i||Number(n)>=Number(now.cash[i-1])),'never jumps back: '+now.cash)
    assert.equal(now.coins,5,'the second sale adds no coins')
    assert.equal(now.sound.filter(hz=>hz===coin).length,2)
    assert.match(await page.innerText('#notice'),/1개를 팔아 \+29 실버$/)
    // Refused, then unfilled: a low sound and nothing else.
    await page.evaluate(()=>{sim.refuse=true;watch()})
    await page.click('#preview')
    await page.waitForFunction(()=>document.querySelector('#notice').textContent.includes('부족'))
    now=await seen(page)
    assert(now.sound.includes(refused))
    assert.deepEqual([now.coins,now.delta,now.cash],[0,null,['636']])
    await page.close()
  }
  async function scenario(){
    const page=await open({story:true})
    await market(page)
    await page.evaluate(()=>{sim.fill=0})
    await order(page,'buy',2)
    await idle(page)
    let now=await seen(page)
    assert.deepEqual([now.coins,now.delta],[0,null],'nothing traded, no coins')
    assert(now.sound.includes(refused))
    assert.match(await page.innerText('#notice'),/미체결/)
    await page.evaluate(()=>{sim.fill=null})
    await order(page,'buy',2)
    await idle(page)
    await settled(page)
    now=await seen(page)
    assert.equal(now.cash.at(-1),'480','the cash ends on the engine\'s total, week included')
    assert.equal(now.delta,'-6 실버','the figure beside it is the trade alone')
    await page.close()
  }
  async function depart(page,to,vehicle){
    if(!await page.isVisible('#site'+to))await page.click('#map')
    await page.evaluate(to=>document.querySelector('[data-node="'+to+'"]').click(),to)
    await page.click('#depart')
    await page.waitForSelector('#travel')
    assert.equal(await page.locator('dialog:has(#travel)').evaluate(el=>getComputedStyle(el).filter),'none')
    if(vehicle){
      // WebView2 repaints an inherited scene URL on every change of --leg.
      await page.addStyleTag({content:'#trip .far {--scene:none}'})
      const icon=page.locator('#routeBook .legs img').first()
      assert.equal(await icon.getAttribute('src'),'assets/scenes/'+vehicle)
      assert.equal(await page.locator('#desk').evaluate(el=>getComputedStyle(el).backgroundImage.includes('river-bank.webp')),vehicle==='river-barge.png')
      assert.equal(await icon.evaluate(el=>getComputedStyle(el).imageRendering),'auto')
      assert.equal(await page.locator('#trip').count(),0,'prepare the vehicle before the player accepts the fare')
    }
    await page.evaluate(()=>watch())
    await page.click('#travel')
  }
  async function week(page){
    await page.click('#nextWeek')
    await page.waitForSelector('#advance')
    await page.evaluate(()=>watch())
    await page.click('#advance')
  }
  async function journeys(){
    const page=await open()
    assert.match(await page.locator('#desk').evaluate(el=>getComputedStyle(el).backgroundImage),/open-sea\.webp/)
    await depart(page,1,'covered-cart.png')
    await page.waitForSelector('#trip')
    assert.match(await page.innerText('#trip'),/목적지 · 항구/)
    const receipt=page.locator('#trip small').filter({hasText:'출발 비용'})
    assert.match(await receipt.innerText(),/^2주차 · 1주 남음 · 출발 비용 6 실버 · 통행증 3 실버$/)
    assert(!await page.isVisible('dialog'),'the quote must not cover the road')
    const widths=await page.locator('#trip img').evaluateAll(images=>Promise.all(images.map(async img=>{
      await img.decode()
      return img.naturalWidth
    })))
    assert.equal(widths.length,1,'no map markers enlarged over the landscape')
    assert(widths[0]>=384,'the wagon has its own full-size sprite')
    assert.match(await page.locator('#trip .far').evaluate(el=>getComputedStyle(el).backgroundImage),/trade-road\.webp/)
    assert.match(await page.locator('#trip .ride img').getAttribute('src'),/covered-cart\.png$/)
    await page.locator('#trip .wagon').evaluate(async wagon=>{
      const paint=getComputedStyle(wagon.querySelector('img'))
      if(paint.clipPath==='none'||paint.willChange!=='transform')throw Error('check the rolling wagon layer')
      if(!getComputedStyle(wagon).backgroundImage.includes('image/svg+xml'))throw Error('check the painted axle')
      const spokes=new Image()
      spokes.src=getComputedStyle(wagon,'::before').backgroundImage.slice(5,-2)
      await spokes.decode()
    })
    await page.waitForTimeout(170)
    const [rear,front]=await page.locator('#trip .wagon').evaluate(el=>['::before','::after']
      .map(side=>parseFloat(getComputedStyle(el,side).rotate)))
    assert(rear>0 && front>rear,'the smaller front wheel turns faster')
    const {frames:poses,contacts}=await page.locator('#trip .draft canvas').evaluate(async canvas=>{
      const trip=canvas.closest('#trip'),wagon=trip.querySelector('.wagon')
      const road=getComputedStyle(trip.querySelector('.far')),ride=getComputedStyle(trip.querySelector('.ride'))
      const [move]=trip.getAnimations()
      const saved=move.currentTime,frames=[]
      move.pause()
      // The near hind hoof stays planted over these twelve frames. Rewind to check both wheels too.
      for(let i=0;i<=12;i++){
        move.currentTime=(i%12)*1000/60
        await new Promise(requestAnimationFrame)
        const row=canvas.getContext('2d').getImageData(0,Math.floor(canvas.height*.88),canvas.width,1).data
        const heel=Math.floor(row.findIndex((alpha,k)=>k%4===3&&alpha>150)/4)
        const ground=parseFloat(ride.translate)-parseFloat(road.translate)
        frames.push([heel,ground+heel*canvas.offsetWidth/canvas.width,
          getComputedStyle(wagon,'::before').rotate,getComputedStyle(wagon,'::after').rotate])
      }
      // Count the near soles at road height as the hind foot pushes off before the forefoot.
      const contacts=[]
      for(const i of [6,24,37,55,57]){
        move.currentTime=i*1000/60
        await new Promise(requestAnimationFrame)
        const row=canvas.getContext('2d').getImageData(0,361,canvas.width,1).data
        const planted=(start,end)=>row.subarray(start*4,end*4).filter((v,k)=>k%4===3&&v>150).length>32
        contacts.push([planted(0,242),planted(242,canvas.width)])
      }
      move.currentTime=saved
      move.play()
      return {frames,contacts}
    })
    assert.deepEqual(contacts,[[true,false],[true,true],[false,true],[false,true],[false,false]])
    assert(poses.every(([heel,x])=>heel>=0&&Math.abs(x-poses[0][1])<=1),'the planted hoof tracks the road')
    assert.deepEqual(poses.pop().slice(2),poses[0].slice(2),'rewind restores both wheel angles')
    for(const index of [0,2,3])assert.equal(new Set(poses.map(p=>p[index])).size,12)
    await shot(page,'trip')
    let took=await travelTime(page)
    assert(took>=2950&&took<4200,'first way '+took)
    assert.equal((await seen(page)).arrival,0,'setting out is no arrival')
    assert.match(await page.innerText('#routeBook'),/2주차 말 도착 · 3주차부터 행동/)
    // The week that arrives: a short road, then the town.
    await week(page)
    await page.waitForSelector('#arrival')
    assert(!await page.isVisible('dialog'))
    assert.equal(await page.innerText('#arrival'),'항구\n2주차 말 도착 · 3주차부터 행동')
    assert.equal(await page.evaluate(()=>sim.view.week),3)
    await page.waitForTimeout(700)
    await shot(page,'arrival')
    took=await travelTime(page)
    assert(took>=2750&&took<4200,'first arrival '+took)
    // The arrival itself, after a road that was not skipped, answers to a key.
    await depart(page,0);await page.waitForSelector('#trip');await page.waitForTimeout(300);await page.keyboard.press('Space');await idle(page)
    await week(page)
    await page.waitForSelector('#arrival')
    await page.waitForTimeout(300)
    const from=Date.now()
    await page.keyboard.press('Space')
    await idle(page)
    took=Date.now()-from
    assert(took<1000,'arrival skipped '+took)
    await depart(page,1);await page.waitForSelector('#trip');await page.waitForTimeout(300);await page.keyboard.press('Space');await idle(page)
    await week(page);await page.waitForSelector('#trip');await page.waitForTimeout(300);await page.keyboard.press('Space');await idle(page)
    // Back, then the known way again.
    await depart(page,0);await page.waitForSelector('#trip');await page.waitForTimeout(300);await page.keyboard.press('Space');await idle(page)
    await week(page);await page.waitForSelector('#trip');await page.waitForTimeout(300);await page.mouse.click(640,360);await idle(page)
    assert.equal((await seen(page)).arrival,0,'one press ends the road and the arrival')
    assert.equal(await page.evaluate(()=>sim.view.node),0)
    await depart(page,1)
    took=await travelTime(page)
    assert(took>=950&&took<2200,'known way '+took)
    // A press while the engine still works waits for its answer, and reaches no button of the next screen.
    await page.evaluate(()=>{sim.delay=1200})
    await week(page)
    await page.waitForSelector('#trip')
    await page.waitForTimeout(400)
    await page.keyboard.press('Enter')
    assert.doesNotMatch(await page.innerText('#trip small'),/·/,'no result before the answer')
    took=await travelTime(page)
    assert(took>=1150&&took<2200,'skipped '+took)
    assert.equal(await page.locator('dialog').count(),0)
    assert.equal(await page.locator('#trip').count(),0)
    await page.evaluate(()=>{sim.delay=20})
    // A week in town shows no road.
    await week(page);await idle(page)
    assert.equal((await seen(page)).trip,0)
    // The engine refuses: the scene leaves at once, with the reason.
    await page.evaluate(()=>{sim.refuse=true})
    await depart(page,2)
    await page.waitForFunction(()=>document.querySelector('#notice').textContent.includes('출발할 수 없습니다'))
    assert(await travelTime(page)<2000)
    assert.equal(await page.locator('#trip').count(),0)
    await page.close()
  }
  async function checkWaves(page){
    const frames=await page.locator('#trip').evaluate(box=>{
      const [move]=box.getAnimations()
      const saved=move.currentTime
      move.pause()
      const frames=[0,1,2,0].map(i=>{
        move.currentTime=i*1000/60
        return ['.ride img','.ride i'].map(selector=>getComputedStyle(box.querySelector(selector)).transform)
      })
      move.currentTime=saved
      move.play()
      return frames
    })
    assert.deepEqual(frames[3],frames[0],'the same distance restores the same swell and wake')
    for(const index of [0,1])assert.equal(new Set(frames.map(f=>f[index])).size,3)
  }
  async function crossing(){
    const page=await open({river:true})
    await depart(page,2,'river-barge.png')
    await page.waitForSelector('#trip')
    assert.equal(await page.locator('#trip.river').count(),1)
    assert.match(await page.locator('#trip .ride img').getAttribute('src'),/river-barge\.png$/)
    assert.equal(await page.locator('#trip .ride img').evaluate(el=>getComputedStyle(el).imageRendering),'auto')
    assert.match(await page.locator('#trip .far').evaluate(el=>getComputedStyle(el).backgroundImage),/river-bank\.webp/)
    assert.equal(await page.locator('#trip p').evaluate(el=>getComputedStyle(el).willChange),'transform')
    assert.match(await page.locator('#trip .ride i').evaluate(el=>getComputedStyle(el).backgroundImage),/bow-foam\.png/)
    assert.equal(await page.locator('#trip .draft').count(),0)
    await checkWaves(page)
    await page.waitForTimeout(320)
    await page.keyboard.press('Space')
    await idle(page)
    assert.match(await page.locator('#routeBook .legs img').first().getAttribute('src'),/river-barge\.png$/)
    await page.click('#waitRoad')
    await page.click('#wait')
    await page.waitForSelector('#trip')
    assert.match(await page.innerText('#trip'),/한 주 대기/)
    assert.equal(await page.locator('#trip.river').count(),1)
    const moving=await page.locator('#trip').evaluate(el=>el.getAnimations({subtree:true})
      .map(a=>[a.animationName,a.effect.target.matches('.ride i')]))
    assert.deepEqual(moving,[['ripple',true]],'only water can move during a wait')
    await idle(page)
    assert.equal(await page.evaluate(()=>sim.view.journey.remaining),2)
    await week(page)
    await page.waitForSelector('#trip.river')
    await idle(page)
    await page.close()
  }
  async function voyage(){
    const page=await open({saved:{language:'en'},options:{viewport:{width:1920,height:1080}}})
    assert.match(await page.innerText('#cash'),/^Cash 5 gold 0 silver$/)
    await depart(page,2)
    await page.waitForSelector('#trip.sea img[src$="coastal-sail.png"]')
    assert.match(await page.locator('#trip .far').evaluate(el=>getComputedStyle(el).backgroundImage),/open-sea\.webp/)
    await page.waitForTimeout(1200)
    await shot(page,'voyage')
    assert.match((await page.innerText('#trip')).replace(/섬/g,''),/^[^가-힣]*2 weeks left · cost 6 silver · pass 3 silver[^가-힣]*$/)
    await page.keyboard.press('Escape')
    await idle(page)
    await page.close()
  }
  async function ships(){
    for(const own of [true,false]){
      // A ship waiting at the destination still costs passage from this port.
      const page=await open({own})
      const ship=own?'merchant-sail.png':'coastal-sail.png'
      await page.waitForFunction(name=>performance.getEntriesByType('resource').some(e=>e.name.endsWith('/'+name)),ship)
      await depart(page,2,ship)
      await page.waitForSelector('#trip.sea img[src$="'+ship+'"]')
      const layers=page.locator('#trip.sea .far,#trip.sea .ride>img')
      assert.deepEqual(await layers.evaluateAll(items=>items.map(el=>getComputedStyle(el).willChange)),['transform','transform'])
      await checkWaves(page)
      await page.waitForTimeout(490)
      if(own)await shot(page,'ship')
      await page.keyboard.press('Space')
      await idle(page)
      await week(page)
      await page.waitForSelector('#trip.sea img[src$="'+ship+'"]')
      await idle(page)
      await page.close()
    }
  }
  async function still(settings){
    const page=await open(settings)
    await market(page)
    await order(page,'buy',3)
    await idle(page)
    await page.waitForTimeout(700)
    let now=await seen(page)
    assert.deepEqual([now.cash,now.coins,now.delta,now.bounce],[['500','491'],0,null,0],'at once')
    assert(now.sound.includes(paid),'the sound stays')
    await depart(page,1)
    assert(await travelTime(page)<2000)
    await week(page)
    await idle(page)
    now=await seen(page)
    assert.deepEqual([now.trip,now.arrival],[0,0])
    assert.equal(await page.evaluate(()=>sim.view.node),1)
    await page.close()
  }
  try {
    // Each page measures animation frames and input timing. Run one at a time.
    await crossing()
    await trades()
    await scenario()
    await journeys()
    await voyage()
    await ships()
    await still({saved:{motion:false}})
    await still({options:{reducedMotion:'reduce'},saved:{motion:true}})
    assert.deepEqual(errors,[])
  } finally {await browser.close()}
}
test().then(()=>console.log('Trade and travel moments PASS')).catch(error=>{console.error(error);process.exit(1)})

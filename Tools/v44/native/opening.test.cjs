// The title entrance and the loading screen, against a stand-in engine.
const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const {chromium}=require('playwright-core')

async function test(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  const local=file=>({path:path.join(__dirname,file)})
  const shell=fs.readFileSync(path.join(__dirname,'../index.html'),'utf8')
  const open=async(options={},still=false,slow=false)=>{
    const page=await browser.newPage({viewport:{width:1280,height:720},offline:true,...options})
    page.setDefaultTimeout(8000)
    page.on('pageerror',error=>{throw error})
    await page.setContent(shell.slice(shell.indexOf('<main>'),shell.indexOf('</main>')+7))
    for(const [,file] of shell.matchAll(/href="([\w.-]+\.css)"/g))await page.addStyleTag(local('../'+file))
    for(const file of ['desk.css','preferences.css'])await page.addStyleTag(local(file))
    await page.evaluate(()=>{
      window.calls=[]
      window.gamePort={connect:async()=>true,rpc:async op=>{
        if(op==='freeEras')return [1,2,3,4]
        if(op.startsWith('read'))return true
        calls.push(op)
        // Hold the slow reply until the test has inspected the loading screen.
        if(op==='load')await new Promise(resolve=>{window.finishLoad=resolve})
        else await new Promise(resolve=>setTimeout(resolve,100))
        throw Error('열 수 없습니다.')
      }}
    })
    // A stored "Screen transitions: off"; this blank page has no storage of its own.
    // sprites.js has already put its own variables on the root by then.
    await page.evaluate(()=>document.documentElement.style.setProperty('--sprite26-0','none'))
    assert(!await page.isVisible('main'),'no unscaled frame before the title')
    if(slow)await page.evaluate(()=>{Image.prototype.decode=()=>new Promise(resolve=>{window.decoded=resolve})})
    if(still)await page.evaluate(()=>Object.defineProperty(window,'localStorage',{value:{getItem:()=>'{"motion":false}',setItem(){}}}))
    for(const file of ['money.js','portraits.js','preferences.js','story.js','insights.js','banking.js','counter-audit.js','counter.js','settlements.js','listing.js','company.js','research.js','community.js','journey.js','atlas.js','moments.js','world-people.js','desk.js'])await page.addScriptTag(local(file))
    return page
  }
  const entering=page=>page.locator('#desk.entering').count()
  try {
    // Before the page paints, the window shows this colour; without it Windows shows white.
    const [window]=require('./tauri.conf.json').app.windows
    let page=await open({},false,true)
    const paint=await page.evaluate(()=>getComputedStyle(document.body).backgroundColor.match(/\d+/g))
    assert.equal(window.visible,false)
    assert.equal(window.backgroundColor,'#'+paint.map(part=>Number(part).toString(16).padStart(2,'0')).join(''))
    assert.equal(await page.innerText('header'),'','the title is shown once')
    assert.deepEqual(await page.locator('#newSpecies option').evaluateAll(rows=>rows.map(o=>o.value)),['random','human','elf','furry'])
    assert.equal(await entering(page),1)
    const logo=page.locator('.welcome .title43 > img')
    assert.equal(await logo.count(),1)
    assert.equal(await page.innerText('.welcome .title43'),'')
    assert.deepEqual(await logo.evaluate(img=>{
      const title=img.parentElement,style=getComputedStyle(img)
      return [img.alt,title.offsetLeft,title.offsetTop,img.offsetWidth,img.offsetHeight,
        document.getElementById('start').closest('section').offsetLeft-title.offsetLeft-img.offsetWidth,
        style.imageRendering,style.pointerEvents]
    }),['Why Save the World When You Can Buy It? — A Fantasy Economic Sandbox',180,8,760,302,38,'pixelated','none'])
    const delays=await page.evaluate(()=>['.title43>img','.welcome>section',...[1,2,3,4,5,6].map(i=>'.welcome>section>:nth-child('+i+')'),'#guide']
      .map(part=>parseFloat(getComputedStyle(document.querySelector(part)).animationDelay)))
    assert(delays[0]>0 && delays.every((delay,i)=>!i||delay>delays[i-1]),'one after another: '+delays)
    await page.waitForSelector('#load:focus')
    assert(await page.evaluate(()=>getComputedStyle(document.querySelector('#load')).backgroundColor==='rgb(22, 95, 88)' &&
      getComputedStyle(document.querySelector('#start')).backgroundColor!=='rgb(22, 95, 88)'),'highlight the action Enter would activate')
    await page.keyboard.press('Enter')
    assert.equal(await entering(page),0)
    assert.deepEqual(await page.evaluate(()=>calls),[],'the skipping key must not press a row')
    assert.equal(await page.locator('.welcome section').evaluate(el=>getComputedStyle(el).opacity),'1')
    // The same key works at once afterwards. A slow failure shows the screen, blocks input, then clears.
    await page.evaluate(()=>{
      window.spans=[]
      window.early=[]
      const src=Object.getOwnPropertyDescriptor(HTMLImageElement.prototype,'src')
      Object.defineProperty(HTMLImageElement.prototype,'src',{...src,set(path){
        if(!document.getElementById('loading'))early.push(path)
        src.set.call(this,path)
      }})
      let from
      new MutationObserver(()=>{
        const box=document.querySelector('#loading')
        if(box && from==null)from=performance.now()
        if(!box && from!=null){spans.push(performance.now()-from);from=null}
      }).observe(document.querySelector('#desk'),{childList:true})
    })
    await page.keyboard.press('Enter')
    await page.waitForSelector('#loading')
    assert.equal(await page.evaluate(()=>document.querySelector('#desk').inert),true)
    assert(!await page.isVisible('.welcome section'))
    assert(!await page.isVisible('.title43'))
    assert.match(await page.innerText('#loading'),/불러오는 중/)
    assert.doesNotMatch(await page.innerText('#loading'),/%|처리 중/)
    assert(await page.evaluate(()=>early.includes('assets/scenes/ledger-pixel.png')),'request the ledger before showing the overlay')
    assert.equal(await page.locator('#loading img').count(),0,'the saved route can be on land or water')
    assert.match(await page.locator('#loading').evaluate(el=>getComputedStyle(el).backgroundImage),/ledger-pixel\.png/)
    const water=await page.locator('#loading').evaluate(el=>['::before','::after'].map(part=>getComputedStyle(el,part).backgroundImage))
    assert.match(water[0],/open-sea\.webp/)
    assert.match(water[1],/bow-foam\.png/)
    assert.deepEqual(await page.locator('#loading').evaluate(el=>el.getAnimations({subtree:true}).map(a=>a.animationName)),
      ['passDashes','passDashes'],'only the progress marks move during restore')
    await page.keyboard.press('Enter')
    await page.evaluate(()=>window.finishLoad())
    await page.waitForSelector('#loading',{state:'detached'})
    const spans=await page.evaluate(()=>window.spans)
    assert(spans.length===1 && spans[0]>=590,'shown for '+spans)
    assert.deepEqual(await page.evaluate(()=>calls),['load'])
    assert.match(await page.innerText('#notice'),/열 수 없습니다/)
    assert(await page.isVisible('#load:focus'))
    assert(await page.isVisible('.title43'))
    assert.equal(await page.evaluate(()=>document.querySelector('#desk').inert),false)
    // A quick answer never shows it.
    await page.click('#start')
    await page.locator('#start:focus').waitFor()
    await page.waitForTimeout(600)
    assert.equal(await page.evaluate(()=>window.spans.length),1)
    assert(await page.evaluate(()=>early.includes('assets/scenes/cart-pixel.png')),'request the cart as soon as a new game starts')
    assert.equal(await page.locator('#loading').count(),0)
    await page.close()

    // A picture that is slow to decode must not eat into the entrance.
    const slow=await open({},false,true)
    await slow.waitForTimeout(700)
    // Slot availability can start button shadow transitions while the title is still paused.
    const parts=await slow.evaluateHandle(()=>document.querySelector('#desk').getAnimations({subtree:true})
      .filter(a=>a instanceof CSSAnimation))
    assert.deepEqual(await parts.evaluate(list=>[...new Set(list.map(a=>a.animationName))].sort()),['enterPart','settleScene'])
    assert(await parts.evaluate(list=>list.every(a=>a.currentTime===0)))
    await slow.evaluate(()=>decoded())
    await slow.waitForFunction(list=>list.every(a=>a.currentTime>0),parts)
    await slow.close()

    // Keep the row hidden until the skip, regardless of how long the other page took.
    page=await open({},false,true)
    await page.waitForSelector('#start:enabled')
    assert.equal(await entering(page),1)
    const box=await page.locator('#start').boundingBox()
    const middle=[box.x+box.width/2,box.y+box.height/2]
    await page.mouse.click(...middle)
    assert.equal(await entering(page),0)
    assert.deepEqual(await page.evaluate(()=>calls),[],'the skipping click must not press a row')
    await page.mouse.click(...middle)
    assert.deepEqual(await page.evaluate(()=>calls),['start'])
    await page.close()

    // A press that never becomes a click must not cost the next one.
    page=await open({},false,true)
    await page.waitForSelector('#start:enabled')
    await page.mouse.move(...middle)
    await page.mouse.down({button:'right'})
    assert.equal(await entering(page),0)
    await page.mouse.up({button:'right'})
    await page.mouse.click(...middle)
    assert.deepEqual(await page.evaluate(()=>calls),['start'])
    await page.close()

    // The scene still settles after the menu is there: a row that can be seen acts on the first press or key.
    for(const act of [page=>page.mouse.click(...middle),async page=>{await page.focus('#start');await page.keyboard.press('Enter')}]){
      page=await open()
      await page.waitForSelector('#start:enabled')
      await page.waitForFunction(()=>document.querySelector('#desk').getAnimations({subtree:true}).every(part=>part.currentTime>0))
      await page.evaluate(()=>{for(const part of document.querySelector('#desk').getAnimations({subtree:true}))part.currentTime=2100})
      assert.equal(await entering(page),1)
      await act(page)
      assert.equal(await entering(page),0)
      assert.deepEqual(await page.evaluate(()=>calls),['start'])
      await page.close()
    }

    page=await open()
    const from=Date.now()
    await page.waitForSelector('#desk:not(.entering)')
    assert(Date.now()-from<3200)
    await page.close()

    for(const [options,still] of [[{reducedMotion:'reduce'},false],[{},true]]){
      page=await open(options,still)
      assert.equal(await entering(page),0,'motion off starts finished')
      await page.click('#load')
      await page.waitForSelector('#loading')
      assert.equal(await page.locator('#loading').evaluate(el=>el.getAnimations({subtree:true}).length),0)
      assert.match(await page.innerText('#loading'),/불러오는 중/)
      await page.evaluate(()=>window.finishLoad())
      await page.waitForSelector('#loading',{state:'detached'})
      await page.close()
    }
  } finally {await browser.close()}
}
test().then(()=>console.log('Opening and loading PASS'))

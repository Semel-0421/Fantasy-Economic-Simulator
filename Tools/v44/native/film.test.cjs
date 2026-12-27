// The same opening checks run in the native WebView and in Chromium.
const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const captions=require('../../opening/blender/captions.json')
const profileKey='v44-plan4-opening-seen'
const menu='#desk #start:enabled'

async function checkFilm(page){
  await page.emulateMedia({reducedMotion:'no-preference'})
  await page.addInitScript(()=>{
    window.filmEvents=[]
    document.addEventListener('keydown',e=>{if(e.repeat)window.filmEvents.push('repeat')},true)
    for(const name of ['playing','ended','error'])
      document.addEventListener(name,e=>{
        if(e.target.tagName!=='VIDEO')return
        window.filmEvents.push(name)
        if(name==='playing')e.target.dataset.playing='1'
      },true)
    document.addEventListener('timeupdate',e=>{
      if(e.target.tagName!=='VIDEO'||!e.target.isConnected)return
      const t=e.target.currentTime,film=e.target.parentElement
      const begin=film.querySelector('[data-line=begin]').style.opacity
      const end=parseFloat(film.querySelector('[data-line=end]').style.clipPath.split(' ')[1])
      const title=film.querySelector('.title43')
      if(t>1.5&&t<3&&begin==='1')window.filmEvents.push('begin')
      if(t>41&&t<43&&begin==='0'&&end>0&&end<100&&title.hidden)window.filmEvents.push('wipe')
      if(t>43.5&&end===0&&!title.hidden&&title.offsetLeft===420)window.filmEvents.push('title')
    },true)
  })
  const events=()=>page.evaluate(()=>window.filmEvents)
  const flag=()=>page.evaluate(key=>localStorage.getItem(key),profileKey)
  const restart=async(language,{motion=true,reset=true}={})=>{
    await page.evaluate(({language,motion,profileKey,reset})=>{
      if(reset)localStorage.removeItem(profileKey)
      localStorage.setItem('v44-plan4-options',JSON.stringify({language,motion,music:0}))
    },{language,motion,profileKey,reset})
    await page.reload({waitUntil:'domcontentloaded'})
    await page.waitForSelector('#openingFilm video, '+menu)
  }
  const playing=()=>page.waitForSelector('#openingFilm video[data-playing="1"]')
  const atMenu=async()=>{
    await page.waitForSelector(menu,{timeout:12000})
    assert.equal(await page.locator('video').count(),0)
    assert.match(await page.locator('#stage').evaluate(el=>getComputedStyle(el).backgroundImage),/film\/last\.png/)
    assert.equal(await page.locator('#start').evaluate(el=>document.activeElement===el),true)
  }
  const skipByKey=async key=>{
    await page.keyboard.down(key)
    await atMenu()
    await page.keyboard.down(key)
    await page.keyboard.up(key)
    assert(!(await events()).includes('repeat'),key+' repeated into the menu')
    await atMenu()
  }
  for(const language of ['ko','en']){
    await restart(language)
    const film=page.locator('#openingFilm')
    assert.equal(await film.count(),1,language+' first launch must play')
    assert(!await page.isVisible('#start'))
    await playing()
    assert.equal(await flag(),'1')
    const boxes=await film.evaluate(async el=>{
      await document.fonts.ready
      const v=el.querySelector('video')
      const bounds=el.getBoundingClientRect()
      return {muted:v.muted,volume:v.volume,width:bounds.width,height:bounds.height,
        lines:[...el.querySelectorAll('[data-line]')].map(box=>{
          const a=box.getBoundingClientRect(),b=box.firstElementChild.getBoundingClientRect()
          return {id:box.dataset.line,box:[box.offsetLeft,box.offsetTop,box.offsetWidth,box.offsetHeight],
            fits:b.width>0&&b.height>0&&b.left>=a.left-1&&b.right<=a.right+1&&b.top>=a.top-1&&b.bottom<=a.bottom+1}
        })}
    })
    assert.equal(boxes.muted,false)
    assert.equal(boxes.volume,1)
    assert(Math.abs(boxes.width*9-boxes.height*16)<2)
    assert.deepEqual(boxes.lines,captions.map(({id,box})=>({id,box,fits:true})))
    if(language==='ko'){
      for(const key of ['Alt','Control','Shift','Meta']){
        await page.keyboard.press(key)
        assert(await film.isVisible(),key+' must not skip')
      }
      // Dispatch in the page so F5 and media keys cannot reload the app or change system volume.
      for(const key of ['Tab','a','F5','AudioVolumeDown','MediaPlayPause','PrintScreen']){
        const passed=await film.evaluate((el,key)=>{
          let reached=false
          el.addEventListener('keydown',()=>{reached=true},{once:true})
          return el.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true}))&&reached
        },key)
        assert(passed,key+' must pass through')
        assert(await film.isVisible(),key+' must not skip')
      }
      await skipByKey('Enter')
      assert(!(await events()).includes('ended'))
      console.log('PASS Korean autoplay with sound before input, boxes, key passthrough and held Enter')
    }else{
      assert.equal(await film.locator('[data-line=end] img').getAttribute('src'),'film/end-en.png')
      assert.equal(await film.locator('.title43 img').getAttribute('src'),'film/logo.png')
      await page.waitForSelector(menu,{timeout:100000})
      await atMenu()
      const seen=new Set(await events())
      assert.deepEqual(seen,new Set(['playing','begin','wipe','title','ended']))
      const logo=page.locator('.welcome .title43 img')
      assert.equal(await logo.getAttribute('src'),'film/logo-edge.png')
      assert.deepEqual(await logo.evaluate(async img=>{
        await img.decode()
        return [img.naturalWidth,img.naturalHeight,img.offsetWidth,img.offsetHeight,
          img.parentElement.offsetLeft,img.parentElement.offsetTop,getComputedStyle(img).imageRendering]
      }),[380,151,760,302,180,8,'pixelated'])
      console.log('PASS English boxes, native ended event and menu logo')
    }
  }
  await page.reload({waitUntil:'domcontentloaded'})
  await atMenu()
  assert.deepEqual(await events(),[])
  await restart('ko',{motion:false})
  await atMenu()
  assert.deepEqual(await events(),[])
  assert.equal(await flag(),null)
  await restart('ko',{reset:false})
  await playing()
  await skipByKey('Space')
  await restart('en')
  await playing()
  await skipByKey('Escape')
  await restart('en')
  await page.locator('#openingFilm').click()
  await atMenu()
  console.log('PASS same profile, motion off then on, held Space, Escape and click skip')

  await page.addInitScript(()=>{
    HTMLVideoElement.prototype.play=()=>{
      window.filmEvents.push('refused')
      return Promise.reject(new Error('Playback refused'))
    }
  })
  await restart('ko')
  await atMenu()
  assert.deepEqual(await events(),['refused'])
  assert.equal(await flag(),null)
  const setupErrors=[]
  page.on('console',m=>{if(m.type()==='error')setupErrors.push(m.text())})
  await page.addInitScript(()=>{
    Object.defineProperty(document,'fonts',{get(){
      window.filmEvents.push('caption failure')
      throw Error('Font API unavailable')
    }})
  })
  await restart('ko')
  await atMenu()
  assert.deepEqual(await events(),['caption failure'])
  assert.match(setupErrors.join('\n'),/Font API unavailable/)
  assert.equal(await flag(),null)
  console.log('PASS refused playback and logged caption failure return to a usable menu without marking the film seen')
}

module.exports={checkFilm}

function checkMissingReleaseFilm(){
  if(process.platform!=='win32')return
  const dir=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'v44-package-'))
  try{
    fs.copyFileSync(path.join(__dirname,'package.ps1'),path.join(dir,'package.ps1'))
    assert.throws(()=>require('node:child_process').execFileSync('powershell.exe',
      ['-NoProfile','-NonInteractive','-File','package.ps1'],
      {cwd:dir,env:{...process.env,CARGO_TARGET_DIR:dir},windowsHide:true,stdio:'pipe'}),
      /Release requires dist\/film\/opening\.webm/)
  }finally{fs.rmSync(dir,{recursive:true,force:true})}
}

async function chromiumCheck(){
  checkMissingReleaseFilm()
  const dir=path.join(__dirname,'dist')
  const file=path.join(dir,'film/opening.webm')
  const source=process.env.FES_OPENING_WEBM||path.resolve(__dirname,'../../opening/out/opening.webm')
  if(!fs.existsSync(source)&&!fs.existsSync(file)){
    console.log('Opening media unavailable in this source-only build')
    return
  }
  assert(fs.existsSync(file),'The client build must copy opening.webm')
  assert(fs.readFileSync(file).equals(fs.readFileSync(source)))
  const {chromium}=require('playwright-core')
  const executable=process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'}
  const browser=await chromium.launch({...executable,args:['--autoplay-policy=no-user-gesture-required']})
  try{
    const page=await browser.newPage({viewport:{width:1280,height:800}})
    const errors=[]
    page.on('pageerror',err=>errors.push(err.message))
    await page.addInitScript(()=>{
      window.__TAURI__={core:{invoke:async(command,{req}={})=>command==='desktop'?
        {id:req.id,session:'film',version:0,ok:true,value:req.op==='hello'?3:false}:null}}
    })
    const types={'.html':'text/html; charset=utf-8','.css':'text/css','.js':'text/javascript',
      '.webm':'video/webm','.png':'image/png','.ttf':'font/ttf'}
    await page.route('**/*',route=>{
      const file=path.join(dir,new URL(route.request().url()).pathname)
      return route.fulfill({path:file,contentType:types[path.extname(file)]})
    })
    await page.goto('http://v44.test/index.html',{waitUntil:'domcontentloaded'})
    await checkFilm(page)
    assert.deepEqual(errors,[])
  }finally{await browser.close()}
}

if(require.main===module)chromiumCheck().catch(e=>{console.error(e);process.exitCode=1})

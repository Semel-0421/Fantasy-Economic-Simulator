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
    for(const name of ['playing','ended','error'])
      document.addEventListener(name,e=>{if(e.target.tagName==='VIDEO')window.filmEvents.push(name)},true)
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
  const restart=async(language,motion=true)=>{
    await page.evaluate(({language,motion,profileKey})=>{
      localStorage.removeItem(profileKey)
      localStorage.setItem('v44-plan4-options',JSON.stringify({language,motion,music:0}))
    },{language,motion,profileKey})
    await page.reload({waitUntil:'domcontentloaded'})
    await page.waitForSelector('#openingFilm video, '+menu)
  }
  const atMenu=async()=>{
    await page.waitForSelector(menu,{timeout:12000})
    assert.equal(await page.locator('video').count(),0)
    assert.match(await page.locator('#stage').evaluate(el=>getComputedStyle(el).backgroundImage),/film\/last\.png/)
    assert.equal(await page.locator('#start').evaluate(el=>document.activeElement===el),true)
  }
  for(const language of ['ko','en']){
    await restart(language)
    const film=page.locator('#openingFilm')
    assert.equal(await film.count(),1,language+' first launch must play')
    assert(!await page.isVisible('#start'))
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
      await page.keyboard.press('Enter')
      await atMenu()
      assert(!(await events()).includes('ended'))
      console.log('PASS Korean boxes and key skip')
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
  await restart('ko',false)
  await atMenu()
  assert.deepEqual(await events(),[])
  await restart('en')
  await page.locator('#openingFilm').click()
  await atMenu()
  console.log('PASS same profile, motion off and click skip')
}

module.exports={checkFilm}

async function chromiumCheck(){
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

// Windows smoke check against the embedded Tauri page, isolated from player profiles.
const {chromium} = require('playwright-core')
const fs = require('node:fs')
const path = require('node:path')
const {spawn} = require('node:child_process')
const assert = require('node:assert/strict')
const {format:money} = require('./money.js')
const {setTimeout:delay} = require('node:timers/promises')
const exe = process.argv[2]
assert(exe && path.isAbsolute(exe), 'node trip-live.cjs <absolute debug exe>')
assert(fs.readFileSync(exe).includes('FES_V44_TEST_DIR'), 'Require debug build with isolated profile support')
const profile = fs.mkdtempSync(path.join(require('node:os').tmpdir(),'fes-v44-trip-'))
console.log('Temporary profile',profile)

async function run(saved){
  const mode='trip'
  const userData=path.join(profile,mode+(saved?'resume':'first'))
  fs.mkdirSync(userData)

  const proc=spawn(exe,[],{windowsHide:true, cwd:profile, env:{
    ...process.env, FES_V44_TEST_DIR:path.join(profile,mode),
    WEBVIEW2_USER_DATA_FOLDER:userData,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'
  }})
  let browser
  try {
    const ports=[userData,path.join(userData,'EBWebView')].map(dir=>path.join(dir,'DevToolsActivePort'))
    const deadline=Date.now()+120000
    while(!ports.some(dir=>fs.existsSync(dir)) && proc.exitCode===null && Date.now()<deadline) await delay(250)
    const file=ports.find(dir=>fs.existsSync(dir))
    assert(file,'WebView2 unavailable, exit '+proc.exitCode)
    const [port,endpoint]=fs.readFileSync(file,'utf8').trim().split(/\r?\n/)
    assert(/^\d+$/.test(port) && endpoint.startsWith('/devtools/browser/'))
    browser=await chromium.connectOverCDP('ws://127.0.0.1:'+port+endpoint)
    const context=browser.contexts()[0]
    const page=context.pages()[0] || await context.waitForEvent('page')
    await context.setOffline(true)
    page.setDefaultTimeout(120000)

    const errors=[]
    page.on('pageerror',error=>errors.push(error.message))
    await page.waitForSelector('#desk:not(.entering) #start:enabled')
    assert.equal(new URL(page.url()).hostname,'tauri.localhost')
    assert(fs.existsSync(path.join(profile,mode,'plan4-v1','profile.lock')))
    await page.click(saved?'#load':'#start')
    await page.waitForSelector('#ledger')
    const rpc=(op,args)=>page.evaluate(([op,args])=>window.gamePort.rpc(op,args),[op,args])
    const read=async()=>{
      await page.waitForSelector('main:not([inert])')
      return rpc('view')
    }
    let state=await read()
    const routes=state.atlas.routes
    const depart=async to=>{
      await page.click('#depart')
      await page.waitForSelector('#travel')
      assert(await page.isEnabled('#travel'),await page.innerText('dialog'))
      await page.click('#travel')
      await page.waitForSelector('#continueTrip')
      state=await read()
      assert(state.journey.active)
      assert.equal(state.journey.destination,to)
    }
    const arrive=async to=>{
      while(state.journey.active){
        const remaining=state.journey.remaining
        await page.click('#continueTrip')
        await page.click('#advance')
        await page.locator('dialog').waitFor({state:'detached'})
        state=await read()
        assert(state.journey.remaining<remaining)
      }
      assert.equal(state.node,to)
    }
    if(!saved){
      const {nodes}=await rpc('geography')
      const local=id=>nodes[id].continent===state.journey.localContinent
      const neighbors=new Set(routes.filter(r=>r.from===state.node).map(r=>r.to))
      const targets=new Set(routes.filter(r=>neighbors.has(r.from)&&r.to!==state.node&&!neighbors.has(r.to)&&local(r.to)).map(r=>r.to))
      const choices=[]
      for(const destination of targets){
        const [plan]=await rpc('mapRoutes',{destination})
        if(!plan || plan.edges.length!==2)continue
        const legs=plan.edges.map(i=>routes[i])
        if(legs.every(r=>local(r.to)&&r.terrain<2))choices.push({destination,via:legs[0].to,cost:Number(plan.cost)})
      }
      const trip=choices.sort((a,b)=>a.cost-b.cost)[0]
      assert(trip,'No two-leg local land route')
      await page.focus('#site'+trip.destination)
      await page.click('#site'+trip.destination)
      await page.click('#plan0')
      await page.click('#pinRoute')
      await page.waitForSelector('#reprice')
      const title=await page.innerText('#routeBook h3')
      await depart(trip.via)
      await page.click('#save')
      await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
      assert(fs.existsSync(path.join(profile,mode,'plan4-v1','free-p4-v2.slot')))
      assert.deepEqual(errors,[])
      return {...trip,title,state:await read()}
    }
    assert.deepEqual(state,saved.state)
    const {via,destination,title}=saved
    assert.equal(await page.innerText('#routeBook h3'),title)
    assert.equal(await page.locator('.legs p').count(),2)
    await arrive(via)
    assert.match(await page.innerText('#notice'),/경유지 도착/)
    assert.equal(await page.locator('.legs p').count(),1)
    const plans=await rpc('mapRoutes',{destination,stops:[via,destination],guards:false,insurance:false})
    const plan=plans.find(p=>p.edges.length===1 && routes[p.edges[0]].to===destination)
    assert(plan)
    const verifyPrice=async()=>{
      assert.equal(await page.innerText('#routeBook h3'),title)
      assert.deepEqual(await page.locator('#nextStop span').allInnerTexts(),[
        '다음 '+money(plan.nextCost,false),'남은 전체 '+money(plan.cost,false)
      ])
    }
    await verifyPrice()
    const old=await page.locator('#reprice').elementHandle()
    await page.click('#reprice')
    await old.waitForElementState('hidden') // waitForFunction needs eval, which the page's CSP blocks
    await verifyPrice()
    await depart(destination)
    await arrive(destination)
    assert.match(await page.innerText('#notice'),/최종 목적지에 도착했습니다/)
    assert.equal(await page.locator('#routeBook,#resumeRoute').count(),0)
    assert.deepEqual(errors,[])
    console.log('Travel passed',via,destination,plan.cost,state.week)
  } finally {
    if(browser) await browser.close()
    if(proc.exitCode===null && proc.signalCode===null){
      const closed=new Promise(resolve=>proc.once('exit',resolve))
      proc.kill()
      await closed
    }
  }
}
run(null).then(run).catch(error=>{console.error(error);process.exitCode=1})

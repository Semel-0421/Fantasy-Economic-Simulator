// Run with node profiles.test.cjs against two debug builds. V44_OLD_EXE names the old one outside the V44 labs.
const {chromium} = require('playwright-core')
const fs = require('node:fs')
const path = require('node:path')
const {spawn} = require('node:child_process')
const assert = require('node:assert/strict')
const {setTimeout:delay} = require('node:timers/promises')

const lab = path.resolve(__dirname,'../../../..')
const target = process.env.CARGO_TARGET_DIR ? path.resolve(process.env.CARGO_TARGET_DIR) : path.join(__dirname,'target')
const temp = fs.mkdtempSync(path.join(target,'profiles-'))
const root = path.join(temp,'saves')
const old = {
  exe:process.env.V44_OLD_EXE || path.resolve(lab,'../v44-p4-lab1/preserved/v44-debug.exe'),
  dir:root, slot:'free-v1.slot', key:'v44-options', species:'elf'
}
const current = {
  exe:path.join(target,'debug/fes-v44-shell.exe'),
  dir:path.join(root,'plan4-v1'), slot:'free-p4-v2.slot', key:'v44-plan4-options', species:'furry'
}

async function withApp(app,run){
  assert(fs.existsSync(app.exe),app.exe)
  const cwd = fs.mkdtempSync(path.join(temp,app.key+'-'))
  const data = path.join(temp,app.key+'-webview')
  fs.mkdirSync(data,{recursive:true})
  for(const dir of [data,path.join(data,'EBWebView')]) fs.rmSync(path.join(dir,'DevToolsActivePort'),{force:true})
  const proc = spawn(app.exe,[],{windowsHide:true,cwd,env:{
    ...process.env,FES_V44_TEST_DIR:root,WEBVIEW2_USER_DATA_FOLDER:data,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'
  }})
  let browser
  try {
    const ports = [data,path.join(data,'EBWebView')].map(dir=>path.join(dir,'DevToolsActivePort'))
    const deadline = Date.now()+120000
    while(!ports.some(fs.existsSync) && proc.exitCode===null && Date.now()<deadline) await delay(250)
    const file = ports.find(fs.existsSync)
    assert(file,app.exe+' WebView2 unavailable, exit '+proc.exitCode)
    const [port,endpoint] = fs.readFileSync(file,'utf8').trim().split(/\r?\n/)
    assert(/^\d+$/.test(port) && endpoint.startsWith('/devtools/browser/'))
    browser = await chromium.connectOverCDP('ws://127.0.0.1:'+port+endpoint)
    const context = browser.contexts()[0]
    const page = context.pages()[0] || await context.waitForEvent('page')
    page.setDefaultTimeout(120000)
    await page.waitForSelector('#desk:not(.entering) #start:enabled')
    assert.equal(new URL(page.url()).hostname,'tauri.localhost')
    assert(fs.existsSync(path.join(app.dir,'profile.lock')),app.dir)
    await run(page)
  } finally {
    if(browser) await browser.close()
    if(proc.exitCode===null && proc.signalCode===null){
      const closed = new Promise(resolve=>proc.once('exit',resolve))
      proc.kill()
      await closed
    }
  }
}

const bytes = app=>fs.readFileSync(path.join(app.dir,app.slot))
async function exercise(page,app,other,resume){
  assert.equal(await page.isEnabled('#load'),resume)
  await page.click(resume?'#load':'#start')
  await page.waitForSelector('#ledger')
  const view = ()=>page.evaluate(()=>window.gamePort.rpc('view'))
  if(resume){
    await page.click('#settings')
    assert.equal(await page.inputValue('#species'),app.species)
    await page.click('#dismiss')
    assert.equal(await page.evaluate(k=>localStorage.getItem(k),other.key),null)
    assert.deepEqual(await view(),app.saved)
    return
  }
  await page.click('#settings')
  await page.selectOption('#species',app.species)
  await page.click('#dismiss')
  const options = key=>page.evaluate(k=>localStorage.getItem(k),key)
  assert.equal(JSON.parse(await options(app.key)).species,app===old?app.species:undefined)
  assert.equal(await options(other.key),null)
  if(app===old){
    await page.click('#nextWeek')
    await page.click('#advance')
    await page.locator('dialog').waitFor({state:'detached'})
  }
  await page.click('#save')
  await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
  app.saved = await view()
  app.bytes = bytes(app)
  assert(app.bytes.length>0)
}

async function check(){
  console.log('Isolated profiles',temp)
  for(const resume of [false,true]){
    await withApp(old,a=>withApp(current,async b=>{
      await exercise(a,old,current,resume)
      await exercise(b,current,old,resume)
      assert.notEqual(old.saved.week,current.saved.week)
    }))
    for(const app of [old,current]) assert(bytes(app).equals(app.bytes),app.slot+' changed')
    console.log(resume?'Both free saves resumed unchanged':'Concurrent locks, separate settings and free saves passed')
  }
}
check().catch(error=>{console.error(error);process.exitCode=1})

// Windows smoke check against the embedded Tauri page, isolated from player profiles.
const {chromium} = require('../../../web/node_modules/playwright')
const fs = require('node:fs')
const path = require('node:path')
const {spawn} = require('node:child_process')
const assert = require('node:assert/strict')
const {setTimeout:delay} = require('node:timers/promises')
const exe = path.resolve(process.argv[2] || path.join(__dirname,'target/debug/fes-v44-shell.exe'))
const profile = fs.mkdtempSync(path.join(__dirname,'target','검증-'))
async function run(){
  assert(fs.existsSync(exe))
  const proc=spawn(exe,[],{windowsHide:true, cwd:profile, env:{
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER:profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'
  }})
  let browser
  try {
    const ports=[profile,path.join(profile,'EBWebView')].map(dir=>path.join(dir,'DevToolsActivePort'))
    const deadline=Date.now()+120000
    while(!ports.some(dir=>fs.existsSync(dir)) && proc.exitCode===null && Date.now()<deadline) await delay(250)
    const file=ports.find(dir=>fs.existsSync(dir))
    assert(file,'WebView2 unavailable, exit '+proc.exitCode)
    const [port,endpoint]=fs.readFileSync(file,'utf8').trim().split(/\r?\n/)
    assert(/^\d+$/.test(port) && endpoint.startsWith('/devtools/browser/'))
    browser=await chromium.connectOverCDP('ws://127.0.0.1:'+port+endpoint)
    const context=browser.contexts()[0]
    const page=context.pages()[0] || await context.waitForEvent('page')
    await page.locator('.help43').waitFor({timeout:60000})
    assert.equal(new URL(page.url()).hostname,'tauri.localhost')
    assert.equal(await page.locator('.welcome button:disabled').count(),5)
    assert.match(await page.locator('footer').innerText(),/화면 확인용/)
    await page.waitForLoadState('load')
    await page.evaluate(()=>document.fonts.ready)
    assert(await page.evaluate(()=>document.fonts.check('22px pixel') && [...document.images].every(i=>i.naturalWidth>0)))
    await page.locator('.help43').focus()
    await page.keyboard.press('Enter')
    await page.locator('dialog button').waitFor()
    await page.keyboard.press('Escape')
    await page.waitForFunction(()=>document.activeElement.className==='help43')
    await page.screenshot({path:path.join(__dirname,'title-native.png')})
    console.log('Tauri shell PASS',await page.title())
  } finally {
    if(browser) await browser.close()
    if(proc.exitCode===null) proc.kill()
  }
}
run().catch(e=>{console.error(e.message);process.exitCode=1})

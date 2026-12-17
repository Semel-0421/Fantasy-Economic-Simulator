const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const {pathToFileURL} = require('node:url')
const {chromium} = require('playwright-core')
const dir = path.join(__dirname, 'dist')
const files = fs.readdirSync(dir, {recursive:true}).map(f => f.replaceAll('\\','/'))
assert(!files.some(f=>/\.wasm$|engine43|legacy|\.csv$|\.ron$|\.cjs$/.test(f)))
assert.equal(files.filter(f=>f.endsWith('.png')).length,371)
for (const file of files.filter(f=>f.endsWith('.js'))) {
  assert.doesNotMatch(fs.readFileSync(path.join(dir,file),'utf8'), /new Worker\(|indexedDB|WasmSim|localhost|127\.0\.0\.1/)
}
async function test(){
  const browser = await chromium.launch({...(process.env.V44_CHROMIUM ? {executablePath:process.env.V44_CHROMIUM} : {channel:"msedge"})})
  try {
    for(const height of [720,800]){
      const page = await browser.newPage({viewport:{width:1280,height},offline:true})
      const errors=[]
      page.on('pageerror',e=>errors.push(e.message))
      page.on('requestfailed',r=>errors.push(r.url()))
      await page.goto(pathToFileURL(path.join(dir,'index.html')).href)
      await page.evaluate(()=>document.fonts.ready)
      assert.equal(await page.locator('.welcome button:disabled').count(),5)
      assert.match(await page.locator('.welcome').innerText(),/엔진 연결/)
      assert.doesNotMatch(await page.locator('footer').innerText(),/실제 엔진 연결판/)
      assert(await page.evaluate(()=>[...document.images].every(i=>i.naturalWidth>0)))
      const box=await page.locator('.welcome section').boundingBox()
      assert(box.y>=0 && box.y+box.height<=height && box.x>=0 && box.x+box.width<=1280)
      await page.keyboard.press('Tab')
      assert.equal(await page.evaluate(()=>document.activeElement.className),'help43')
      await page.keyboard.press('Enter')
      await page.locator('dialog[open]').waitFor()
      await page.keyboard.press('Escape')
      await page.waitForFunction(()=>!document.querySelector('dialog') && document.activeElement.className==='help43')
      await page.locator('.help43').click()
      await page.locator('dialog button').click()
      await page.waitForFunction(()=>!document.querySelector('dialog'))
      await page.evaluate(()=>document.activeElement.blur())
      await page.keyboard.press('Enter')
      await page.keyboard.press('n')
      assert.equal(await page.evaluate(()=>window.S.page),'start')
      assert.deepEqual(errors,[])
      await page.screenshot({path:path.join(__dirname,'title-'+height+'.png')})
      await page.close()
    }
  } finally { await browser.close() }
}
test().then(()=>console.log('Offline shell PASS'))

// Runs the built desktop page in Chromium against the real Rust session, over src/bridge_tests.rs.
const fs = require('node:fs')
const net = require('node:net')
const os = require('node:os')
const path = require('node:path')
const readline = require('node:readline')
const {spawn} = require('node:child_process')
const assert = require('node:assert/strict')
const {chromium} = require('playwright-core')

const types = {'.html':'text/html','.js':'text/javascript','.css':'text/css','.png':'image/png','.webp':'image/webp'}
// How long one action may take (ms). Test builds check their books every week, so the large world and the
// chapters may need more. Preparing a new world gets 40 times as long.
const patience = Number(process.env.V44_LIVE_TIMEOUT)||15000

class Bridge {
  static async start(env={},dir=fs.mkdtempSync(path.join(os.tmpdir(),'v44-live-'))){
    const bridge = new Bridge()
    bridge.dir = dir
    bridge.log = []
    bridge.waiting = []
    // The five-continent world is slow in a debug build. V44_LIVE_PROFILE=release speeds it up.
    const profile = process.env.V44_LIVE_PROFILE==='release'?['--release']:[]
    bridge.proc = spawn('cargo',['test','--locked',...profile,'bridge_tests::serve','--','--ignored','--nocapture'],
      {cwd:__dirname,env:{...process.env,V44_BRIDGE_DIR:dir,...env},stdio:['ignore','pipe','pipe']})
    let errors = ''
    bridge.proc.stderr.on('data',text=>{errors=(errors+text).slice(-4000)})
    const port = await new Promise((resolve,reject)=>{
      readline.createInterface({input:bridge.proc.stdout}).on('line',line=>{
        const found = /BRIDGE (\d+)/.exec(line)
        if(found) resolve(Number(found[1]))
      })
      bridge.proc.on('exit',()=>{
        for(const {reject} of bridge.waiting) reject(Error('Bridge stopped: '+errors))
        reject(Error('Bridge stopped: '+errors))
      })
    })
    bridge.socket = net.connect(port,'127.0.0.1')
    readline.createInterface({input:bridge.socket}).on('line',line=>bridge.waiting.shift().resolve(JSON.parse(line)))
    return bridge
  }
  send(message){
    return new Promise((resolve,reject)=>{
      this.waiting.push({resolve,reject})
      this.socket.write(JSON.stringify(message)+'\n')
    })
  }
  async invoke(req){
    const reply = await this.send(req)
    this.log.push({op:req.op,payload:req.payload,ok:reply.ok,error:reply.error,id:req.id})
    return reply
  }
  async stage(steps,options={}){
    const reply = await this.send({stage:steps,...options})
    assert(!reply.failed,reply.failed)
    return reply
  }
  stop(){ this.socket.destroy(); this.proc.kill() }
}

class Desk {
  static async open(bridge,size={width:1280,height:720}){
    const desk = new Desk()
    desk.bridge = bridge
    desk.browser = await chromium.launch({executablePath:process.env.V44_CHROMIUM})
    const page = desk.page = await desk.browser.newPage({viewport:size})
    page.setDefaultTimeout(patience)
    desk.errors = []
    page.on('pageerror',error=>desk.errors.push(error.message))
    page.on('console',m=>{if(m.type()==='error')desk.errors.push(m.text().slice(0,200))})
    await page.exposeFunction('bridgeInvoke',req=>bridge.invoke(req))
    await page.addInitScript(()=>{
      localStorage.setItem('v44-plan4-opening-r5-seen','1')
      window.__TAURI__ = {core:{invoke:(command,args)=>command==='desktop'?window.bridgeInvoke(args.req):Promise.resolve(null)}}
    })
    await page.route('**/*',route=>{
      const file = path.join(__dirname,'dist',decodeURIComponent(new URL(route.request().url()).pathname))
      if(!fs.existsSync(file) || !fs.statSync(file).isFile()) return route.fulfill({status:404})
      return route.fulfill({body:fs.readFileSync(file),contentType:types[path.extname(file)]??'application/octet-stream'})
    })
    await desk.title()
    return desk
  }
  async title(){
    await this.page.goto('http://v44.test/index.html')
    await this.page.waitForSelector('#desk:not(.entering) #start:enabled')
  }
  async idle(){ await this.page.locator('main:not([inert])').waitFor() }
  async view(){
    await this.idle()
    return this.page.evaluate(()=>window.gamePort.rpc('view'))
  }
  notice(){ return this.page.innerText('#notice') }
  dialog(){ return this.page.locator('#stage dialog[open]') }
  async begin(id){
    await this.page.click('#'+id)
    await this.page.waitForSelector('#ledger',{timeout:40*patience})
    await this.idle()
  }
  // A staged save goes through the same load button as any other.
  async load(steps,options){
    await this.bridge.stage(steps,options)
    await this.title()
    await this.begin('load')
  }
  async click(selector){
    await this.idle()
    await this.page.click(selector)
    await this.idle()
  }
  async world(){ if(await this.page.locator('#map').count()) await this.click('#map') }
  // Saves through the game's own button.
  async keep(){
    await this.click('#save')
    if(await this.page.locator('#replace').count()) await this.click('#replace')
    await this.page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
  }
  refusal(op,payload){
    return this.page.evaluate(([op,p])=>window.gamePort.rpc(op,p).then(()=>null,e=>e.message),[op,payload])
  }
  async nextWeek(){
    await this.click('#nextWeek')
    await this.click('#advance')
  }
  // Two clicks in one task: the second must never reach the engine.
  async doubleClick(selector){
    await this.page.evaluate(s=>{const b=document.querySelector(s);b.click();b.click()},selector)
    await this.idle()
  }
  async counter(op){
    await this.click('#services')
    if(op) await this.page.evaluate(op=>{
      const select=document.getElementById('group')
      for(let i=0;i<select.options.length-1 && !document.getElementById('do'+op);i++){
        const field=document.getElementById('group')
        field.value=String(i)
        field.dispatchEvent(new Event('change'))
      }
    },op)
  }
  async close(){ await this.browser.close() }
}
module.exports = {Bridge,Desk,patience}

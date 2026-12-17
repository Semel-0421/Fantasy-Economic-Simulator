const fs=require('node:fs')
const {chromium}=require('../mockup/node_modules/playwright-core')
async function open(){
 const browser=await chromium.launch({executablePath:process.env.LOCALAPPDATA+'/ms-playwright/chromium_headless_shell-1255/chrome-headless-shell-win64/chrome-headless-shell.exe'})
 const p=await browser.newPage({viewport:{width:1280,height:720},reducedMotion:'reduce'})
 p.setDefaultTimeout(10000);p.setDefaultNavigationTimeout(120000)
 const file='events.ndjson'
 await p.exposeFunction('collectTiming',row=>fs.appendFileSync(file,JSON.stringify(row)+'\n'))
 await p.addInitScript(()=>{
 if(window!==top)return
 function visibleWords(doc){
  const root=doc.querySelector('dialog[open]')||doc.body
  const win=doc.defaultView,walker=doc.createTreeWalker(root,4),words=[],range=doc.createRange(),cache=new Map()
  function clip(node){
   if(!node||node===doc.body||node===root.parentElement)return [0,0,win.innerWidth,win.innerHeight]
   if(cache.has(node))return cache.get(node)
   const s=win.getComputedStyle(node),r=node.getBoundingClientRect()
   let box=clip(node.parentElement)
   if(s.visibility==='hidden'||s.display==='none'||s.opacity==='0'||node.classList.contains('oldScene'))box=[0,0,0,0]
   else if(s.overflowY!=='visible'||s.overflowX!=='visible')box=[Math.max(box[0],r.left),Math.max(box[1],r.top),Math.min(box[2],r.right),Math.min(box[3],r.bottom)]
   cache.set(node,box);return box
  }
  while(walker.nextNode()){
   const n=walker.currentNode,el=n.parentElement
   if(!el||['STYLE','SCRIPT','OPTION','TITLE','NOSCRIPT'].includes(el.tagName)||!n.length||n.length>5000||!n.data.trim())continue
   const [l,t,r,b]=clip(el)
   if(r<=l||b<=t)continue
   range.selectNodeContents(n)
   const a=range.getBoundingClientRect()
   if(a.right>l&&a.left<r&&a.bottom>t&&a.top<b&&a.height>1)words.push(...n.data.trim().split(/\s+/))
  }
  for(const el of root.querySelectorAll('input,select')){
   const r=el.getBoundingClientRect()
   if(!r.width||r.bottom<=0||r.top>=win.innerHeight)continue
   words.push(...(el.selectedOptions?.[0]?.textContent||el.value||el.placeholder||'').split(/\s+/))
  }
  return words.filter(w=>/[\p{L}\p{N}]/u.test(w))
 }
 let pending=Promise.resolve()
 const snapshot=(kind,action)=>{
  const words=visibleWords(document)
  for(const f of document.querySelectorAll('iframe')){
   if(f.getBoundingClientRect().width&&f.contentDocument?.body)words.push(...visibleWords(f.contentDocument))
  }
  const row={k:String(document.querySelector('#stage')?.dataset.view||'intro'),week:window.S?.turn??null,words,kind,action}
  pending=pending.then(()=>window.collectTiming(row))
  return pending
 }
 window.finishTiming=()=>snapshot('end','')
 const attached=new WeakSet()
 function attach(w){
  if(attached.has(w.document))return
  attached.add(w.document)
  for(const type of ['click','keydown','input','wheel']){
   w.addEventListener(type,e=>{
    if(!e.isTrusted||type==='click'&&!e.detail||type==='input'&&e.inputType!=='insertText'&&e.inputType!==undefined)return
    if(type==='keydown'&&e.target.matches?.('input,textarea')&&e.key.length===1)return
    snapshot(({click:'button',keydown:'key',input:'field',wheel:'wheel'})[type],e.key||e.target.closest?.('button')?.innerText?.slice(0,55)||type)
   },true)
  }
 }
 attach(window)
 document.addEventListener('load',e=>{if(e.target.tagName==='IFRAME'&&e.target.contentDocument)attach(e.target.contentWindow)},true)
 })
 await p.goto('http://127.0.0.1:47643/')
 const errors=[]
 p.on('pageerror',e=>errors.push(e.message))
 const finish=async()=>{await p.evaluate(()=>window.finishTiming());fs.writeFileSync('errors.json',JSON.stringify(errors));await browser.close()}
 return {p,finish}
}
module.exports={open}

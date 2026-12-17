const {chromium}=require('../../web/node_modules/playwright')
const assert=require('node:assert/strict'),fs=require('fs')
;(async()=>{
const b=await chromium.launch({executablePath:process.env.V44_CHROMIUM || undefined})
try{
const p=await b.newPage({viewport:{width:1280,height:720},locale:'ko-KR'})
const errors=[]
p.on('pageerror',e=>{errors.push(e.message);console.log(e.message)})
await p.goto('http://127.0.0.1:47644/')

await p.emulateMedia({reducedMotion:'reduce'})
p.setDefaultTimeout(5500)
const click=s=>p.locator(s).first().click()
const wait=()=>p.locator('#wait43').waitFor({state:'hidden',timeout:240000})
const key=k=>p.keyboard.press(k)
const btn=id=>click('[data-biz="'+id+'"]')
const snap=async name=>p.screenshot({path:'.snapshot/'+name+'.png'})
const state=()=>p.evaluate(()=>({turn:S.turn,node:S.purse.node,coins:S.purse.coins[S.purse.local_continent],id:S.ops.company,held:S.ops.facilities.filter(f=>f.owned),pending:S.pending.length,plots:S.ops.plots.held}))
const next=async()=>{await key('n');await wait()}
const field=(k,val)=>p.fill('[data-field="'+k+'"]',String(val))
const item=async (group,i)=>{await btn('tab:'+group);if(i>=5)await btn('forward');await btn('item:'+i)}
const order=async()=>{
 await btn('preview');await wait()
 if(!await p.locator('[data-biz=confirm]').count()){
  console.log('Rejected',await p.locator('.note44').innerText())
  return false
 }
 await btn('confirm');await wait();return true
}
await click('#start'+(process.argv[2]||'0'));await wait()
await p.locator('#stage[data-view=town],#stage[data-view=goals]').waitFor()
await key('f')

const a=await state()
console.log('start',a)
const issues=[]
let num=0
for(const group of ['회사','시설','지역','투자','길드']){
 await btn('tab:'+group)
 for(let pg=0;pg<2;pg++){
  const ids=await p.locator('.biz44 .entry').evaluateAll(items=>items.map(x=>x.dataset.biz))
  for(const id of ids){
   await btn(id);num++
   const title=await p.locator('.biz44 section:last-child h2').innerText()
   const bad=await p.locator('.biz44').evaluate(el=>{
    const form=el.querySelector('.form44'),n=el.querySelector('.note44'),last=el.children[1]
    return /undefined|NaN|\[object/.test(el.innerText)||form.getBoundingClientRect().bottom>n.getBoundingClientRect().top+1||last.scrollWidth>last.clientWidth+3||el.querySelectorAll('.entry').length>5
   })
   if(bad)issues.push(title)
   if(['회사 설립','시설 매입','정책 로비','공매도','길드 가입·갱신'].includes(title))await snap('action-'+num)
  }
  if(await p.locator('[data-biz=forward]').isDisabled())break
  await btn('forward')
 }
}
console.log('actions',num,'issues',issues);assert.equal(num,24)
await item('회사',0)
await field('cost',a.coins+1);await btn('preview');await wait()
assert.equal((await state()).pending,0);assert.equal(await p.locator('[data-biz=confirm]').count(),0)
await field('cost',25);await key('Enter');await wait();await snap('review44')
await key('Escape');assert.equal((await state()).pending,0)
assert.ok(await order());assert.equal((await state()).pending,1)
assert.equal((await state()).id,null)
await next();const founded=await state()
console.log('founded',founded)
assert.ok(founded.id>=0&&founded.id!=null)
assert.equal(founded.coins,a.coins-25)
await snap('founded44')
await item('지역',1)
if(await p.locator('[data-biz=preview]').isEnabled()&&await order()){
 await next();console.log('land',await state());assert.equal((await state()).plots,a.plots+1)
}
await key('l');await snap('ledger44')
await click('header button:last-child');await p.getByText('저장',{exact:true}).first().click();await wait()
const saved=await state()
await p.reload();await click('#start-1:enabled');await wait()
assert.deepEqual(await state(),saved)
await click('.sign[onclick*="work"]');await snap('restored44')
assert.deepEqual(issues,[])
assert.deepEqual(errors,[])
console.log('PASS')
}finally{await b.close()}})().catch(e=>{console.error(e.stack.slice(0,490));process.exitCode=1})

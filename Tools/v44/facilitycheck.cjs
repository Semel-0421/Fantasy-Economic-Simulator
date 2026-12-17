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
p.on('dialog',d=>d.accept())
await click('#start'+(process.argv[2]||'0'));await wait()
await p.locator('#stage[data-view=town],#stage[data-view=goals]').waitFor()
await key('f')

console.log('before',await state())
const offers=await p.evaluate(()=>S.ops.facilities.filter(f=>!f.owned).map(f=>[f.id,f.ask]))
console.log('list',offers.slice(0,6))
const i=offers.findIndex(x=>x[1]>0&&x[1]<(process.argv[2]==='3'?29500:9600))
if(i===-1)throw Error('No available local facility')
await item('회사',1)
for(let n=0;n<Math.floor(i/5);n++)await btn('next:facility')
await p.selectOption('[data-field=facility]',String(i));await snap('acquire44')
assert.ok(await order());await next()
const id=offers[i][0]
const own=async()=> (await state()).held.find(x=>x.id===id)
console.log('acquired',await own());assert.ok(await own())
await item('회사',0);await field('cost',100);assert.ok(await order());await next()
console.log('company',await state());assert.equal((await own()).group,(await state()).id)
await item('시설',0);await snap('cash44');const before=(await state()).coins
await field('amount',10);assert.ok(await order());await next();console.log('cash',before,(await state()).coins,await own())
await item('시설',1);await p.selectOption('[data-field=mode]','1');assert.ok(await order());await next()
console.log('control',await own());assert.equal((await own()).mode,1)
await item('시설',5);await snap('requests44')
await p.selectOption('[data-field=on]','0');assert.ok(await order());await next()
console.log('requests',await own());assert.equal((await own()).requests,true)
await item('지역',1)
if(await p.locator('[data-biz=preview]').isEnabled()&&await order()){
 await next();const plots=(await state()).plots;console.log('plots',plots)
 await item('지역',2);if(await order()){await next();assert.equal((await state()).plots,plots-1);console.log('resale pass')}
}
await item('회사',0);await snap('company44')
console.log('company balances',await p.evaluate(()=>[S.ops.companyCash,S.ops.headquarters]))
await item('시설',2)
const oldLevel=(await own()).level
if(await order()){await next();assert.equal((await own()).level,oldLevel+1);console.log('expansion',oldLevel,(await own()).level)}
await item('시설',3);await snap('switch44')
for(const [group,i] of [['길드',0],['투자',0],['지역',5],['지역',0],['지역',3],['투자',2],['지역',6]]){
 await item(group,i)
 const title=await p.locator('.biz44 section:last-child h2').innerText()
 if(await p.locator('[data-biz=preview]').isDisabled()){console.log('blocked',title);continue}
 if(group==='지역'&&i===0)await field('amount',20)
 await btn('preview');await wait()
 if(await p.locator('[data-biz=confirm]').count()){
  console.log('preview',title)
  if(group==='길드'||group==='투자'&&i===0||group==='지역'&&i===0){
   await btn('confirm');await wait();await next()
   console.log('processed',title,await p.evaluate(()=>S.records[0].events.map(e=>Object.keys(e)[0])))
  }else await btn('edit')
 }else console.log('refused',title,await p.locator('.note44').innerText())
}
assert.deepEqual(errors,[])
console.log('PASS')
}finally{await b.close()}})().catch(e=>{console.error(e.stack.slice(0,490));process.exitCode=1})

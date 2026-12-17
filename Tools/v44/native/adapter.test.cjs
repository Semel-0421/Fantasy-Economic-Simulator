const {test}=require('node:test')
const assert=require('node:assert/strict')
const vm=require('node:vm')
const fs=require('node:fs')
const context={window:{}}
vm.runInNewContext(fs.readFileSync(__dirname+'/adapter.js','utf8'),context)
test('unconnected desktop denies every operation including save',async()=>{
  const port=context.window.gamePort
  assert.equal(port.available,false)
  assert.equal(await port.read(),null)
  for (const op of ['view','next','queue','preview','accept','load','saveSlot'])
    await assert.rejects(port.rpc(op),/엔진 연결/)
  await assert.rejects(port.start(0,1),/엔진 연결/)
  await assert.rejects(port.save({}),/엔진 연결/)
})
test('only one pending request and no retry after a lost reply',async()=>{
  const calls=[]
  let fail
  const port=context.desktopAdapter({request(op){
    calls.push(op)
    return new Promise((_,reject)=>{fail=reject})
  }})
  const pending=port.rpc('queue',{})
  await assert.rejects(port.rpc('queue',{}),/처리/)
  await assert.rejects(port.save({}),/처리/)
  fail(Error('disconnected'))
  await assert.rejects(pending,/disconnected/)
  assert.deepEqual(calls,['queue'])
})
test('slot operations keep bytes out of the UI',async()=>{
  const calls=[]
  const port=context.desktopAdapter({async request(op,payload){
    calls.push([op,payload])
    return {ok:true,value:{turn:3}}
  }})
  await port.start(0,42)
  await port.start(1,42)
  await port.save({turn:3})
  await port.start(0,42,await port.read())
  assert.deepEqual(calls.map(c=>c[0]),['start','scenario','saveSlot','readSlot','load'])
  assert.deepEqual(Object.keys(calls.at(-1)[1]),['slot'])
})
test('invalid responses never count as accepted orders',async()=>{
  for (const reply of [null,{ok:false},{ok:true},{ok:true,value:false}]) {
    const port=context.desktopAdapter({request:async()=>reply})
    await assert.rejects(port.rpc('queue',{}))
  }
})

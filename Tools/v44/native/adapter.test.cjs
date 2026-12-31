const {test}=require('node:test')
const assert=require('node:assert/strict')
const vm=require('node:vm')
const fs=require('node:fs')
const context={window:{v44Money:require('./money.js')},setTimeout,clearTimeout}
vm.runInNewContext(fs.readFileSync(__dirname+'/adapter.js','utf8'),context)
test('disabled actions and refusals share Korean and English reasons for every M3 code',()=>{
  const {reasonText}=context.window.gamePort
  const english={window:{},localStorage:{getItem:()=>'{"language":"en"}'},
    document:{documentElement:{},body:{nodeType:1,getAttribute:()=>null,childNodes:[]}},
    MutationObserver:class{observe(){}}}
  vm.runInNewContext(fs.readFileSync(__dirname+'/english.js','utf8'),english)
  const {translateEnglish}=english.window
  const codes=`not_arrived invalid_quantity not_traded_here travelling no_licence cart_full
    no_funds no_stock no_bidder no_demand cancel_instead scenario_unsupported week_not_open
    queue_not_empty not_immediate request_conflict receipt_not_found receipt_expired
    receipt_not_in_cart remote_node not_travelling carrying_goods week_spent needs_company
    not_offered trade_on_continent unified_exchange_only old_save`.split(/\s+/)
  const fallback=reasonText('other')
  for(const code of codes){
    const message=reasonText({code,text:'Internal detail',args:{unknown:999}})
    assert.equal(message,reasonText(code))
    assert.notEqual(message,fallback,code)
    assert.match(message,/[가-힣]/)
    assert.doesNotMatch(message,/[a-z]|999/i)
    assert.doesNotMatch(translateEnglish(message),/[가-힣]/,code)
  }
  for(const room of [0,'0']) assert.match(reasonText({code:'no_demand',args:{room}}),/0개/)
  assert.equal(reasonText({code:'other',text:'오류 Internal detail'}),fallback)
  assert.equal(reasonText('constructor'),fallback)
  assert.equal(translateEnglish(fallback),'The request was refused.')
  const walking=reasonText({code:'no_licence',text:'Carrying cargo out of this nation needs its trade license.'},'walkTiles')
  assert.equal(walking,'이 화물을 운송하려면 경로에 필요한 무역 면허를 갖춰야 합니다.')
  assert.equal(translateEnglish(walking),'You need the trade licences required to carry these goods on this route.')
  assert.equal(reasonText('no_licence','sell'),'이 나라에서 해당 상품을 판매하려면 허가가 필요합니다.')
  const stopText='Stop at k0n1r1c1 first and ask about the road ahead.'
  const settlementText='A journey is planned in a settlement.'
  for(const op of ['previewTravel','travel']){
    const road=reasonText({code:'scenario_unsupported',text:stopText,args:{node:33}},op)
    assert.equal(road,'k0n1r1c1에 먼저 들러 앞으로 갈 길을 확인하세요.')
    assert.equal(translateEnglish(road),stopText)
    const settlement=reasonText({code:'travelling',text:settlementText},op)
    assert.equal(settlement,'정착지에서 여정을 계획하세요.')
    assert.equal(translateEnglish(settlement),'Plan the journey from a settlement.')
    const trail=reasonText({code:'other',text:'No insurance on a trail.'},op)
    assert.equal(trail,'오솔길에서는 보험에 가입할 수 없습니다.')
    assert.equal(translateEnglish(trail),'No insurance on a trail.')
    assert.equal(reasonText({code:'no_funds',text:stopText},op),reasonText('no_funds'))
    assert.equal(reasonText({code:'travelling',text:'Already travelling.'},op),reasonText('travelling'))
  }
  assert.equal(reasonText({code:'scenario_unsupported',text:stopText},'preview'),reasonText('scenario_unsupported'))
  assert.equal(reasonText({code:'travelling',text:settlementText},'preview'),reasonText('travelling'))
const spent=reasonText({code:'week_spent',text:'A full week is needed to depart after walking.'},'previewPlannedJourney')
assert.match(spent,/도보 이동 후에는 주간 마감/)
assert.match(translateEnglish(spent),/End this week of walking/)
  const margin = reasonText({code:'other',text:'The deposit at this bank does not cover the margin.'},'previewCounter')
  assert.equal(translateEnglish(margin),'Your deposit at this bank does not cover the short-sale margin.')
  const rejectedSale={code:'no_bidder',text:'Nobody can pay for a share this week.'}
  for(const op of ['previewCounter','counter']){
    const notice=reasonText(rejectedSale,op,{op:'SellShare'})
    assert.equal(notice,'이번 주에는 이 주식을 살 자금이 있는 매수자가 없습니다.')
    assert.equal(translateEnglish(notice),rejectedSale.text)
  }
  assert.equal(reasonText(rejectedSale,'sell'),reasonText('no_bidder'))
  const minBond=reasonText({code:'other',text:'Bonds trade from one gold up.'},'previewCounter')
  assert.equal(minBond,'채권은 1 골드부터 거래할 수 있습니다.')
  assert.equal(translateEnglish(minBond),'Bonds trade at a face value of 1 gold or more.')
})
test('a shared code names what is really missing',()=>{
  const {reasonText}=context.window.gamePort
  assert.match(reasonText({code:'cart_full'},'previewBusiness',{to_warehouse:true}),/^창고/)
  assert.match(reasonText({code:'cart_full'},'previewBusiness',{to_warehouse:false}),/^수레/)
  assert.match(reasonText({code:'no_funds',text:'You do not hold that many shares.'}),/은행주/)
  assert.match(reasonText({code:'no_funds',text:'You do not hold that many shares.'},'previewCounter',{op:'SellCompanyShare'}),/상회/)
  assert.match(reasonText({code:'other',text:'No more of this good can stand here.'},'previewShow'),/전시/)
  assert.match(reasonText({code:'no_funds',text:'You do not hold that many units.'}),/좌수/)
  assert.match(reasonText({code:'no_funds',text:'Not enough cash.'}),/자금/)
})
test('unconnected desktop denies every operation including save',async()=>{
  const port=context.window.gamePort
  assert.equal(port.available,false)
  assert.equal(await port.read(),null)
  for (const op of ['view','next','queue','preview','accept','load','saveSlot'])
    await assert.rejects(port.rpc(op),/엔진 연결/)
  await assert.rejects(port.start(0,1),/엔진 연결/)
  await assert.rejects(port.save({}),/엔진 연결/)
})
test('Tauri global alone, wrong protocol and wrong request id stay locked', async()=>{
  for (const reply of [null,{ok:true,value:3,id:2,session:'a',version:0},{ok:true,value:2,id:1,session:'a',version:0}]) {
    const port=context.desktopAdapter(async()=>reply)
    assert.equal(await port.connect(),false)
    await assert.rejects(port.rpc('buy'),/엔진 연결/)
  }
})
test('a pending purchase blocks a second charge and save',async()=>{
  let finish
  const port=context.desktopAdapter(async (_, {req})=>{
    if(req.op==='buy') await new Promise(resolve=>{finish=resolve})
    return {session:'a',id:req.id,version:0,ok:true,value:3}
  })
  await port.connect()
  const first=port.rpc('buy')
  await assert.rejects(port.rpc('buy'),/처리/)
  await assert.rejects(port.save(),/처리/)
  finish()
  await first
})
test('native handshake and receipt recovery never replay a purchase',async()=>{
  const seen=[]
  const port=context.desktopAdapter(async (_, {req})=>{
    seen.push(req.op)
    if(req.op==='buy') throw Error('lost')
    return {session:'a',id:req.id,version:req.op==='lastReply'?1:0,ok:true,value:req.op==='hello'?3:{week:2}}
  })
  assert.equal(port.available,false)
  assert(await port.connect())
  assert.equal((await port.rpc('buy',{good:1,qty:1})).week,2)
  assert.deepEqual(seen,['hello','buy','lastReply'])
})
test('a silent transport times out into receipt lookup, never a second buy',async()=>{
  const seen=[]
  const port=context.desktopAdapter(async (_, {req})=>{
    seen.push(req.op)
    if(req.op==='buy') return new Promise(()=>{})
    return {session:'a',id:req.id,version:req.op==='lastReply'?1:0,ok:true,value:req.op==='hello'?3:{week:2}}
  },10)
  assert(await port.connect())
  const result=await Promise.race([port.rpc('buy'),new Promise(resolve=>setTimeout(()=>resolve(null),150))])
  assert.equal(result?.week,2)
  assert.deepEqual(seen,['hello','buy','lastReply'])
})
test('sale recovery looks up a receipt after a lost acknowledgement',async()=>{
  const seen=[]
  const port=context.desktopAdapter(async (_, {req})=>{
    seen.push(req.op)
    if(req.op==='sell') throw Error('lost')
    return {session:'b',id:req.id,version:0,ok:true,value:req.op==='hello'?3:{week:3}}
  })
  await port.connect()
  assert.equal((await port.rpc('sell')).week,3)
  assert.deepEqual(seen,['hello','sell','lastReply'])
})
for(const op of ['wait','cancelPurchase','travel','take','advance','business','counter','show','storyStart','storyResume','contract']){
  test(op+' never replays a lost response',async()=>{
    const calls=[]
    const port=context.desktopAdapter(async (_, {req})=>{
      calls.push(req.op)
      if(req.op===op) throw Error('lost')
      if(req.op==='lastReply') assert.equal(req.payload.target,2)
      return {session:'b',id:req.id,version:0,ok:true,value:req.op==='hello'?3:{week:3}}
    })
    await port.connect()
    assert.equal((await port.rpc(op)).week,3)
    assert.deepEqual(calls,['hello',op,'lastReply'])
  })
}

test('a recovered refusal retains the wire fields and a readable notice',async()=>{
  const error={code:'no_demand',args:{room:0},text:'No funded buyer is bidding for this good here.'}
  const port=context.desktopAdapter(async (_, {req})=>{
    if(req.op==='sell') throw Error('lost')
    if(req.op==='hello') return {session:'a',id:req.id,version:0,ok:true,value:3}
    return {session:'a',id:req.id,version:0,ok:false,error}
  })
  assert(await port.connect())
  await assert.rejects(port.rpc('sell'),e=>{
    assert.equal(e.code,error.code)
    assert.equal(e.text,error.text)
    assert.deepEqual(e.args,error.args)
    assert.match(e.message,/매입/)
    return true
  })
})

test('uncoded shell notices remain readable and unknown engine text stays off screen',async()=>{
  let error={code:'other',args:{},text:'시장 정보가 변경되었습니다.'}
  const port=context.desktopAdapter(async (_, {req})=>({
    session:'a',id:req.id,version:0,ok:req.op==='hello',value:3,error
  }))
  assert(await port.connect())
  await assert.rejects(port.rpc('preview'),/시장 정보가 변경되었습니다/)
  error={code:'old_save',args:{},text:'Old save'}
  for(const op of ['load','storyResume']) await assert.rejects(port.rpc(op),/이전 버전.*열 수 없습니다/)
  error={code:'future',args:{price:'9007199254740993'},text:'Future refusal'}
  await assert.rejects(port.rpc('view'),e=>{
    assert.equal(e.message,'요청이 거절되었습니다.')
    assert.equal(e.args.price,'9007199254740993')
    return true
  })
})

test('only unknown trade receipts may return null',async()=>{
  const port=context.desktopAdapter(async (_, {req})=>({
    session:'a',id:req.id,version:0,ok:true,value:req.op==='hello'?3:null
  }))
  assert(await port.connect())
  assert.equal(await port.rpc('receipt',{receipt:99}),null)
  await assert.rejects(port.rpc('view'),/응답/)
})

test('bond issuance capacity accepts the old silver and new gold and silver wording',()=>{
  const {reasonText}=context.window.gamePort
  const english={window:{},localStorage:{getItem:()=>'{"language":"en"}'},
    document:{documentElement:{},body:{nodeType:0}},MutationObserver:class{observe(){}}}
  vm.runInNewContext(fs.readFileSync(__dirname+'/english.js','utf8'),english)
  for(const capacity of ['5030','50 gold 30 silver']){
    const reason=reasonText({code:'other',text:'The issuer may owe only '+capacity+' more.'},'previewCounter')
    assert.equal(reason,'발행인은 50 골드 30 실버까지만 더 빚질 수 있습니다.')
    assert.equal(english.window.translateEnglish(reason),'The issuer may owe only 50 gold 30 silver more.')
  }
})

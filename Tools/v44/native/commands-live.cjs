// Operates every engine command in the built page: preview, cancel, bad input, double confirm, ledger.
// Needs `npm run build` and V44_CHROMIUM. Usage: node commands-live.cjs [group ...] [--report file.json]
const assert = require('node:assert/strict')
const fs = require('node:fs')
const {Bridge,Desk} = require('./live-desk.cjs')
const {format:money,cash} = require('./money.js')

const BAD = ['','0','-1','1e3','1.5','가']
const HUGE = '9999999999999999999'
const sum = (view,type,name='')=>view.accounts.filter(r=>r[0]===type && r[1].includes(name))
  .reduce((n,r)=>n+BigInt(String(r[2]).replace(/[^\d-]/g,'')),0n)
const bank = (v,id)=>v.privateBanks.find(b=>b.bank===id)
const facility = (v,id)=>v.holdings.facilities.find(f=>f.id===id)
const holding = (v,good)=>v.goods.find(g=>g.good===good)?.holding ?? 0
const bankDebt = v=>v.accounts.filter(r=>r[0]==='대출').reduce((n,r)=>n+BigInt(r[2]),0n)

class Trial {
  constructor(desk,state){ this.desk=desk; this.page=desk.page; this.state=state; this.rows=[] }

  // One command through its own form. `effect` returns the changed values, or throws.
  async run(name,{open,submit,confirm,op,weeks=1,effect,bad=true,kind=name}){
    const {desk,page} = this
    const row = {command:name,state:this.state,checks:[]}
    this.rows.push(row)
    try {
      const before = await desk.view()
      await open()
      const units = page.locator('#units,#qty,#amount,#quantity,#cost').first()
      if(bad && await units.count()){
        const value = await units.inputValue()
        const monetary = await units.evaluate(e=>e.matches('[data-money-minimum],#amount,#cost'))
        const sent = desk.bridge.log.length
        for(const text of monetary?[...BAD,'1','1 gold 100 silver']:BAD){
          if(text==='0' && await units.evaluate(e=>new RegExp('^(?:'+e.pattern+')$').test('0'))) continue
          await units.fill(text)
          await desk.click(submit)
          assert.equal(await desk.dialog().count(),0,'accepted '+text)
        }
        assert.equal(desk.bridge.log.length,sent,'bad input reached the engine')
        await units.evaluate(e=>e.removeAttribute('maxlength'))
        await units.fill(monetary?HUGE+' silver':HUGE)
        await desk.click(submit)
        assert.equal(await desk.dialog().count(),0,'accepted an overflowing number')
        assert.deepEqual(await desk.view(),before)
        row.refusal = await desk.notice()
        row.checks.push('bad input')
        await units.fill(value)
      }
      await desk.click(submit)
      if(!await desk.dialog().count()) throw Error('refused: '+await desk.notice())
      row.quote = (await desk.dialog().innerText()).replace(/\s+/g,' ').slice(0,260)
      await desk.click('#cancel')
      assert.equal(await desk.dialog().count(),0)
      assert.deepEqual(await desk.view(),before,'preview or cancel changed the game')
      row.checks.push('cancel')
      await desk.click(submit)
      const sent = desk.bridge.log.length
      await desk.doubleClick(confirm)
      const writes = desk.bridge.log.slice(sent).filter(r=>r.op===op)
      assert.equal(writes.length,1,'double click sent '+writes.length)
      if(!writes[0].ok) throw Error('failed: '+JSON.stringify(writes[0].error))
      const after = await desk.view()
      assert.equal(after.week,before.week+weeks)
      assert.equal(after.ledger.length,before.ledger.length+1)
      const entry = after.ledger.at(-1)
      if(kind) assert([entry.kind,entry.action,entry.side].includes(kind),JSON.stringify(entry).slice(0,200))
      row.checks.push('double click')
      row.effect = effect(before,after,entry)
      row.result = (await desk.dialog().count() ? await desk.dialog().innerText() : await desk.notice()).replace(/\s+/g,' ')
      if(await desk.dialog().count()) await desk.click('#cancel')
      if(await page.locator('#ledger').count()) await desk.click('#ledger')
      // Both tables put the newest entry first. Many actions can share one order week.
      const table=entry.action?'.activityBook':'.bookDesk > table:first-of-type'
      const cells=await page.locator(table+' tbody tr').first().locator('td').allInnerTexts()
      row.ledger=cells.join(' ').replace(/\s+/g,' ')
      assert.equal(cells[0],String(entry.orderWeek??entry.week),'ledger order week')
      assert.equal(cells[entry.action?2:10],cash(entry.balance,false),'ledger cash after settlement')
      if(!entry.action){
        assert.equal(cells[5],String(entry.qty))
        assert.equal(cells.at(-1),'#'+entry.receipt)
      }else if(entry.action==='cancelPurchase')assert(cells[1].startsWith('매입 취소 #'+entry.cancelledReceipt+' ·'))
      else if(entry.action==='travel')assert.match(cells[1],/^(출발|도착) · /)
      row.checks.push('ledger row')
      await desk.click('#back')
      row.outcome = 'executed'
      return after
    } catch(error){
      row.outcome = 'failed'
      row.error = error.message.slice(0,600)
      if(await desk.dialog().count()) await desk.click('#cancel').catch(()=>{})
      return null
    }
  }

  counter(op,{target,value,...rest}){
    const {desk,page} = this
    return this.run(op,{submit:'#previewCounter',confirm:'#counter',op:'counter',...rest,open:async()=>{
      await desk.counter(op)
      await desk.click('#do'+op)
      const view = await desk.view()
      const action = view.actions.find(a=>a.op===op)
      const index = target ? action.options.findIndex(target) : 0
      assert(index>=0 && action.options.length,op+' has no target')
      for(let i=0;i<Math.floor(index/5);i++) await desk.click('#choiceNext')
      await page.selectOption('#choice',String(index))
      if(value!=null){
        const units = page.locator('#units')
        await units.fill(await units.getAttribute('data-money-minimum')==null?String(value):money(value,false))
      }
    }})
  }

  bank(op,{id,target=()=>true,value,...rest}){
    const {desk,page} = this
    return this.run(op,{submit:'#previewCounter',confirm:'#counter',op:'counter',...rest,open:async()=>{
      await desk.click('#services')
      await page.selectOption('#group',{label:'민간은행'})
      const view = await desk.view()
      const at = view.privateBanks.findIndex(b=>b.bank===id)
      await page.selectOption('#privateBank',String(at))
      const index = view.privateBanks[at].orders.findIndex(o=>o.op===op && target(o))
      assert(index>=0,op+' is not offered')
      await page.selectOption('#bankOrder',String(index))
      if(op==='SetBankPolicy'){
        for(const [i,rate] of value.entries())await page.fill('#bankPolicy'+i,String(rate))
      }else if(value!=null){
        const units = page.locator('#units')
        await units.fill(await units.getAttribute('data-money-minimum')==null?String(value):money(value,false))
      }
    }})
  }

  company(op,{tab='owned',id,fill=async()=>{},...rest}){
    const {desk,page} = this
    return this.run(op,{submit:'#previewBusiness',confirm:'#business',op:'business',...rest,open:async()=>{
      await desk.click('#company')
      await desk.click('#'+tab)
      if(id!=null){
        while(!await page.locator('#fac'+id).count()) await desk.click('#facNext')
        await desk.click('#fac'+id)
      }
      if(await page.locator('#operation').count()) await page.selectOption('#operation',op)
      await fill(page)
    }})
  }

  async market(side,good,qty){
    const {desk,page} = this
    await desk.world()
    await desk.click('#city')
    await desk.click('#market')
    if(side==='sell') await desk.click('#sellMode')
    // Sold-out goods are listed only with the stock filter off.
    if(await page.locator('#inStock').count()) await page.uncheck('#inStock')
    while(!await page.locator('#item'+good).count()) await desk.click('#next')
    await desk.click('#item'+good)
    await page.fill('#qty',String(qty))
  }
  trade(side,good,qty,rest={}){
    const sign = side==='buy'?1:-1
    return this.run(side==='buy'?'BuyGoods':'SellGoods',{open:()=>this.market(side,good,qty),submit:'#preview',confirm:'#'+side,op:side,
      kind:side,weeks:0,effect:(a,b,row)=>{
        assert.equal(holding(b,good)-holding(a,good),sign*row.qty)
        assert.equal(b.balance-a.balance,-sign*row.total)
        return {holding:[holding(a,good),holding(b,good)],balance:[a.balance,b.balance]}
      },...rest})
  }

  async go(node,{guards=false,record=false}={}){
    const {desk,page} = this
    const leg = {open:async()=>{
      await desk.world()
      if(await page.locator('#closeRoute').count()) await desk.click('#closeRoute')
      await page.fill('#siteSearch',String(node))
      await page.click('#siteResults [data-node="'+node+'"]')
      await desk.idle()
      if(guards) await page.check('#guards')
      await desk.idle()
    },submit:'#depart',confirm:'#travel',op:'travel',kind:'travel',effect:(a,b,row)=>{
      return {node:[a.node,b.node],active:b.journey.active,cost:row.departureCost,balance:[a.balance,b.balance]}
    }}
    const rows = this.rows
    if(!record) this.rows = []
    const done = await this.run('Travel',leg)
    const last = this.rows.at(-1)
    this.rows = rows
    assert(done,last.error)
    return done
  }
  async arrive(){
    while((await this.desk.view()).journey.active) await this.desk.nextWeek()
  }
}

const changed = read=>(a,b)=>{
  const pair = [read(a),read(b)].map(String)
  assert.notEqual(pair[0],pair[1],'no change: '+pair[0])
  return pair
}

const groups = {
  async start(t){
    await t.desk.begin('start')
    let v = await t.desk.view()
    const grain = v.goods.find(g=>g.name.startsWith('grain@') && g.stock>=5 && g.price*5<=v.balance).good
    v = await t.trade('buy',grain,5)
    const receipt = v.ledger.at(-1).receipt
    await t.run('CancelPurchase',{open:async()=>{await t.desk.click('#ledger')},submit:'#undoBuy'+receipt,confirm:'#cancelPurchase',
      op:'cancelPurchase',weeks:0,kind:'cancelPurchase',effect:(a,b,row)=>{
        assert.equal(holding(b,grain),holding(a,grain)-5)
        assert.equal(b.balance-a.balance,Number(row.refund))
        return {balance:[a.balance,b.balance],refund:row.refund}
      }})
    await t.trade('buy',grain,5)
    await t.desk.nextWeek()
    await t.counter('ConsignGoods',{value:3,weeks:0,effect:changed(v=>sum(v,'위탁'))})
    await t.counter('WithdrawConsignment',{value:1,weeks:0,effect:changed(v=>sum(v,'위탁'))})
    v = await t.desk.view()
    const local = v.privateBanks.find(b=>b.orders.some(o=>o.op==='SendMoneyOrder')).bank
    const other = v.privateBanks.find(b=>b.local && !b.main).bank
    await t.bank('SendMoneyOrder',{id:local,value:50,effect:changed(v=>bank(v,local).transfers.length)})
    await t.bank('SetMainBank',{id:other,effect:changed(v=>bank(v,other).main)})
    await t.counter('BuildRoad',{effect:(a,b,entry)=>{
      const site=entry.audit
      assert(site && BigInt(site.estimate)>0n,'missing road contract')
      assert(t.rows.at(-1).quote.includes(money(site.estimate,false)),t.rows.at(-1).quote)
      assert(BigInt(site.paid)>=0n && BigInt(site.remaining)>=0n)
      if(site.staged){
        assert(Number.isInteger(site.steps) && site.weeks>0 && site.steps<=site.weeks)
        assert.match(site.reserved,/^-?\d+$/)
      }else assert.equal(site.paid,site.estimate)
      return {site,balance:[a.balance,b.balance]}
    }})
  },

  async sell(t){
    await t.desk.begin('start')
    // Goods this hamlet has and the next city lacks.
    const goods = (await t.desk.view()).goods.filter(g=>/^(cheese|pickles|bread|porridge)@/.test(g.name) && g.stock>=3)
    for(const g of goods) assert(await t.trade('buy',g.good,3,{bad:false}))
    t.rows.length = 0
    await t.go(8,{record:true})
    await t.arrive()
    for(const g of goods){
      const qty = await t.page.evaluate(good=>window.gamePort.rpc('tradeBoard',{good}).then(b=>b.saleable,()=>0),g.good)
      if(qty){ await t.trade('sell',g.good,Math.min(qty,3)); return }
    }
    throw Error('no bid for the cargo')
  },

  async request(t){
    await t.desk.begin('start')
    for(let week=0;week<5;week++){
      const {board,balance,week:current} = await t.desk.view()
      const wanted = board.requests.find(r=>r.deadline>r.turnsAway+current+1 && Number(r.reward)<balance)
      if(wanted){
        await t.run('TakeRequest',{open:async()=>{
          await t.desk.click('#board')
          while(!await t.page.locator('#rq'+wanted.id).count()) await t.desk.click('#boardNext')
          await t.desk.click('#rq'+wanted.id)
        },submit:'#previewTake',confirm:'#take',op:'take',kind:'take',effect:(a,b)=>{
          assert.equal(b.board.lot.id,wanted.id)
          return {lot:b.board.lot,balance:[a.balance,b.balance]}
        }})
        return
      }
      await t.desk.nextWeek()
    }
    throw Error('no request in five weeks')
  },

  async company(t){
    await t.desk.begin('start')
    await t.company('FoundCompany',{tab:'overview',fill:p=>p.fill('#cost','1 gold'),effect:changed(v=>v.holdings.company)})
    await t.go(8)
    await t.arrive()
    await t.counter('BankTransfer',{value:50,effect:changed(v=>sum(v,'예금'))})
    await t.counter('BankTransfer',{target:o=>o.negative,value:10,effect:changed(v=>sum(v,'예금'))})
    await t.counter('Lobby',{value:10,effect:changed(v=>v.balance)})
    await t.go(9,{record:true})
    await t.run('WaitOnRoad',{open:()=>t.desk.world(),submit:'#waitRoad',confirm:'#wait',op:'wait',kind:'wait',
      effect:changed(v=>v.journey.arrivalWeek)})
  },

  async city(t){
    await t.desk.load([{do:'at',needs:['branch','international','exchange']},{do:'fund',coins:100000000},{do:'households'}])
    const v = await t.desk.view()
    const [postal,trade] = v.privateBanks.filter(b=>b.branch).map(b=>b.bank)
    await t.counter('Exchange',{value:40,effect:changed(v=>v.journey.wallets[1])})
    const bondMinimum = v.actions.find(a=>a.op==='BuyBond').input.min
    await t.counter('BuyBond',{value:bondMinimum*20,effect:changed(v=>sum(v,'채권'))})
    await t.counter('SellBond',{value:bondMinimum*10,effect:changed(v=>sum(v,'채권'))})
    await t.counter('BuyShare',{value:3,effect:changed(v=>sum(v,'주식','시설'))})
    await t.counter('SellShare',{value:3,effect:changed(v=>sum(v,'주식','시설'))})
    await t.bank('PrivateBankTransfer',{id:trade,value:30,effect:changed(v=>bank(v,trade).deposit)})
    await t.bank('PrivateBankTransfer',{id:trade,target:o=>o.arg<0,value:10,effect:changed(v=>bank(v,trade).deposit)})
    await t.bank('OpenTermDeposit',{id:trade,value:20,effect:changed(v=>bank(v,trade).terms.length)})
    await t.bank('BuyFundUnits',{id:trade,value:20000,effect:changed(v=>bank(v,trade).units)})
    // A fund pays what its coins allow. When it can pay nothing the units stay and the receipt says so.
    await t.bank('RedeemFundUnits',{id:trade,value:5,effect:(before,after,entry)=>{
      const [had,left]=[before,after].map(v=>Number(bank(v,trade).units)),paid=had-left
      assert.equal(entry.detail,paid===5?'신청 좌수 전액 환매':`5좌 중 ${paid}좌 환매`)
      return {units:[had,left],detail:entry.detail}
    }})
    await t.bank('BuyBankShare',{id:postal,value:1,effect:changed(v=>bank(v,postal).shares)})
  },

  async licence(t){
    await t.desk.begin('start')
    await t.go(8)
    await t.arrive()
    await t.counter('BuyTradeLicense',{effect:changed(v=>sum(v,'면허'))})
  }
}

// Conditions not met, or a payload the page would never send: a Korean reason and an unchanged game.
async function refuseAll(t,unmet){
  const {desk} = t
  const before = await desk.view()
  const refuse = async(command,op,payload,why)=>{
    const error = await desk.refusal(op,payload)
    assert(error,command+' accepted '+JSON.stringify(payload))
    assert(/[가-힣]/.test(error) && !/[a-z]{3}/i.test(error),command+': '+error)
    unmet.push([command,why,error])
  }
  for(const {op,options,input} of before.actions){
    const value = input?{value:'1'}:{}
    await refuse(op,'previewCounter',{op,index:options.length,...value},'no such target')
    await refuse(op,'counter',{op,index:-1,...value},'bad target')
    if(options.length) await refuse(op,'counter',{op,index:0,...(input?{}:{value:'1'}),extra:1},'extra field')
    if(options.length && input) await refuse(op,'previewCounter',{op,index:0,value:'9000000000000000000'},'too much')
  }
  for(const b of before.privateBanks) for(const [index,o] of b.orders.entries()){
    await refuse(o.op,'counter',{bank:b.bank,index,value:o.field?'0':'1',extra:1},'extra field')
    if(o.field) await refuse(o.op,'previewCounter',{bank:b.bank,index,value:'9000000000000000000'},'too much')
  }
  const npc = before.holdings.facilities.find(f=>!f.owned)?.id ?? 0
  const site = kind=>({kind,facility:npc})
  for(const p of [{...site('BuyFacility'),price:'1',axis:0},{...site('MoveFacilityCash'),amount:'1'},{...site('SetFacilityControl'),mode:1},
    {...site('SetFacilityRequests'),on:true},site('ExpandFacility'),{...site('ChangeMethod'),method:2},{...site('RepurposeFacility'),def_key:'mill'},site('BuyMiningRight'),
    {...site('MoveCargo'),good:0,quantity:'1',to_warehouse:true},{kind:'FoundCompany',headquarters:before.node,focus:0,cost:'9000000000000000000'}])
    for(const op of ['previewBusiness','business']) await refuse(p.kind,op,p,'not allowed here')
  await refuse('Travel','travel',{destination:before.node,guards:false,insurance:false},'already there')
  await refuse('WaitOnRoad','wait',{},'not travelling')
  await refuse('TakeRequest','take',{request:-1,quantity:'1'},'unknown request')
  await refuse('CancelPurchase','cancelPurchase',{receipt:999999},'unknown receipt')
  await refuse('BuyGoods','buy',{good:0,qty:0},'zero')
  await refuse('SellGoods','sell',{good:0,qty:1},'nothing held')
  assert.deepEqual(await desk.view(),before,'a refusal changed the game')
}

const staged = {
  async securities(t){
    const {desk} = t
    const {page} = desk
    await desk.load([{do:'at',needs:['branch','international','exchange']},{do:'fund',coins:100000000},{do:'households'},{do:'lendable'}])
    const rpc=op=>page.evaluate(op=>window.gamePort.rpc(op),op)
    const start=await desk.view()
    const published=await rpc('securities')
    const geo=await rpc('geography')
    const home=published.markets.find(m=>m.tradable===1)
    assert(published.exchanges.some(x=>x.node===start.node))
    assert(geo.nodes[start.node].unifiedExchange)
    assert(home && published.markets.some(m=>m.tradable===2))
    const map=await rpc('mapListings')
    const local=map.filter(f=>f.continent===home.continent)
    assert.deepEqual(local.map(f=>[f.id,f.node,f.price,f.room,f.held]),
      home.facilities.map(f=>[f.id,f.node,f.price,f.room,f.held]))

    const order=async(side,fleet,id,value)=>{
      const op=side+(fleet?'VentureShare':'Share')
      const field=fleet?'fleet':'facilities'
      const key=fleet?'venture':'facility'
      const held=async()=>((await rpc('securities')).markets.find(m=>m.continent===home.continent)[field]
        .find(r=>r.id===id)?.held??0)
      const previous=await held()
      await t.run(op,{submit:'#previewCounter',confirm:'#counter',op:'counter',bad:false,
        open:async()=>{
          await desk.click('#services')
          await page.selectOption('#group',fleet?'6':'5')
          const board=page.locator('#securitiesBoard')
          if(!await board.evaluate(node=>node.open)) await board.locator('summary').click()
          await page.selectOption('#securitiesMarket',String(home.continent))
          const market=(await rpc('securities')).markets.find(m=>m.continent===home.continent)
          await page.selectOption('#securityListing',String(market[field].findIndex(r=>r.id===id)))
          const view=await desk.view()
          const index=view.actions.find(a=>a.op===op).options.findIndex(x=>x.args[key]===id)
          assert(index>=0,op+' has no order for '+id)
          await desk.click('#securityOffer [data-task="'+op+'"][data-index="'+index+'"]')
          assert.equal(await page.inputValue('#choice'),String(index))
          await page.fill('#units',String(value))
        },
        effect:(_,after,row)=>({week:after.week,detail:row.detail})
      })
      assert.equal(t.rows.at(-1).outcome,'executed',JSON.stringify(t.rows.at(-1)))
      const result=t.rows.at(-1)
      assert.match(result.ledger,/주문 전/)
      if(side==='Buy'){
        assert.match(result.quote,/단가 통화.*지불 합계.*주문 직후 예상 현금/)
        assert(!result.quote.includes('환전 비용 포함'))
      }else if(fleet){
        assert.match(result.ledger,/주간 정산 전후/)
        assert.doesNotMatch(result.ledger,/실제 체결/)
      }
      const current=await held()
      assert(side==='Buy'?current>previous:current<previous,op+' did not change holding')
    }
    const facility=home.facilities.filter(r=>r.room>0)
      .reduce((best,r)=>!best || BigInt(r.price)<BigInt(best.price)?r:best,null)
    const fleet=home.fleet.find(r=>r.room>=4)
    assert(facility && fleet,'fixture needs a listed facility and a funded fleet listing')
    await order('Buy',false,facility.id,1)
    await order('Sell',false,facility.id,1)
    await order('Buy',true,fleet.id,4)
    await order('Sell',true,fleet.id,3)
  },
  async refusals(t){
    const unmet = []
    await t.desk.begin('start')
    await refuseAll(t,unmet)
    await t.desk.load([{do:'at',needs:['branch','exchange','port','land','seat','improvable']},{do:'fund'},{do:'cargo',good:3,units:5},{do:'bankControl'}])
    await refuseAll(t,unmet)
    const covered = new Set(unmet.map(r=>r[0]))
    t.rows.push({command:'(refusals)',outcome:'executed',effect:covered.size+' commands, '+unmet.length+' refusals',refused:unmet})
  },

  async property(t){
    await t.desk.load([{do:'at',needs:['branch','exchange','port','land','seat','improvable']},{do:'fund',coins:100000000},{do:'households'},{do:'cargo',good:0,units:20}])
    await t.counter('BuyPlot',{effect:(a,b)=>{const n=v=>Number(/보유 (\d+)필지/.exec(v.actions.find(x=>x.op==='BuyPlot').note)[1]);assert.equal(n(b),n(a)+1);return [n(a),n(b)]}})
    await t.counter('SellPlot',{effect:(a,b)=>{const n=v=>Number(/보유 (\d+)필지/.exec(v.actions.find(x=>x.op==='BuyPlot').note)[1]);assert.equal(n(b),n(a)-1);return [n(a),n(b)]}})
    await t.counter('BuyShip',{effect:changed(v=>v.actions.find(x=>x.op==='SellShip').options.length)})
    await t.counter('SellShip',{effect:changed(v=>v.actions.find(x=>x.op==='BuyShip').options.length)})
    await t.counter('BuyLicense',{effect:changed(v=>sum(v,'면허'))})
    await t.counter('JoinGuild',{effect:changed(v=>v.actions.find(x=>x.op==='MoveGuildHallCargo').options.length)})
    await t.counter('MoveGuildHallCargo',{target:o=>o.args.to_hall,value:4,effect:changed(v=>holding(v,0)||v.holdings.cart.find(c=>c.good===0)?.qty)})
    await t.counter('MoveGuildHallCargo',{target:o=>!o.args.to_hall,value:4,effect:changed(v=>holding(v,0)||v.holdings.cart.find(c=>c.good===0)?.qty)})
  },

  async facility(t){
    await t.desk.load([{do:'at',needs:['branch','improvable']},{do:'fund',coins:100000000},{do:'cargo',good:0,units:20}])
    const v = await t.desk.view()
    const move = (id,to_warehouse)=>({kind:'MoveCargo',facility:id,good:0,quantity:'3',to_warehouse})
    let id = null
    for(const site of v.holdings.facilities.filter(f=>!f.owned && f.ask && Number(f.ask)<=v.balance)){
      const kept = t.rows.length
      const done = await t.company('BuyFacility',{tab:'offers',id:site.id,effect:(a,b)=>{
        assert.equal(facility(b,site.id).owned,true)
        return {owned:[false,true],balance:[a.balance,b.balance],ask:site.ask}
      }})
      if(!done){
        // Occupied sites are refused with a reason. Keep the reason, look at the next one.
        const row = t.rows.pop()
        ;(t.refused??=[]).push(row.error)
        continue
      }
      const full = await t.desk.refusal('previewBusiness',move(site.id,true))
      if(!full){ id=site.id; break }
      assert.equal(full,'창고에 적재 공간이 부족합니다.')
      t.rows.length = kept+1
    }
    assert(id!=null,'no facility with room')
    const stock = v=>facility(v,id).stock.find(s=>s.good===0)?.qty??'0'
    await t.company('MoveCargo',{id,weeks:0,fill:async p=>{await p.selectOption('#cargo','0');await p.fill('#quantity','3')},effect:changed(stock)})
    await t.company('MoveCargo',{id,weeks:0,fill:async p=>{await p.selectOption('#direction','out');await p.selectOption('#cargo','0');await p.fill('#quantity','2')},effect:changed(stock)})
    await t.company('MoveFacilityCash',{id,fill:p=>p.fill('#amount','5 gold'),effect:changed(v=>facility(v,id).cash)})
    await t.company('MoveFacilityCash',{id,fill:async p=>{await p.selectOption('#cashFlow','out');await p.fill('#amount','1 gold')},effect:changed(v=>facility(v,id).cash)})
    await t.company('SetFacilityControl',{id,fill:p=>p.selectOption('#mode','1'),effect:changed(v=>facility(v,id).mode)})
    await t.company('SetFacilityRequests',{id,fill:p=>p.selectOption('#posting','1'),effect:changed(v=>facility(v,id).requests)})
    await t.company('ExpandFacility',{id,effect:changed(v=>facility(v,id).level)})
  },

  async methods(t){
    await t.page.selectOption('#startEra','2')
    await t.desk.begin('start')
    await t.desk.keep()
    await t.desk.load([{do:'at',needs:['improvable']},{do:'fund'},{do:'own'}],{from:'slot'})
    const site=(await t.desk.view()).holdings.facilities.find(f=>f.owned)
    const next=site.methods.find(m=>m.cost!=null)
    const locked=site.methods.find(m=>m.blocked?.kind==='notOpen')
    assert(next && locked,'expected a choice and a later method')
    await t.company('ChangeMethod',{id:site.id,fill:async p=>{
      await p.selectOption('#method',String(locked.era))
      assert(await p.isDisabled('#previewBusiness'))
      await p.selectOption('#method',String(next.era))
    },effect:(before,after,entry)=>{
      assert.equal(entry.cost,next.cost)
      assert.equal(facility(after,site.id).method,next.era)
      return [site.method,next.era]
    }})
  },

  async repurpose(t){
    await t.desk.load([{do:'at',needs:['improvable']},{do:'fund'},{do:'own',what:'improvable'}])
    const v = await t.desk.view()
    const site = v.holdings.facilities.find(f=>f.owned)
    for(let i=0;i<v.holdings.uses.length;i++){
      const use = v.holdings.uses[i]
      if(use===site.key) continue
      const reply = await t.page.evaluate(p=>window.gamePort.rpc('previewBusiness',p).then(()=>true,()=>false),{kind:'RepurposeFacility',facility:site.id,def_key:use})
      if(!reply) continue
      await t.company('RepurposeFacility',{id:site.id,fill:p=>p.selectOption('#use',String(i)),effect:changed(v=>facility(v,site.id).key)})
      return
    }
    throw Error('no other use')
  },

  async auction(t){
    await t.desk.load([{do:'at',needs:['improvable']},{do:'fund'},{do:'auction'}])
    const v = await t.desk.view()
    const lot = v.actions.find(a=>a.op==='Bid').options[0].args.facility
    await t.counter('Bid',{value:150,effect:changed(v=>v.actions.find(a=>a.op==='Bid').options[0]?.label)})
    for(let i=0;i<4 && !facility(await t.desk.view(),lot)?.owned;i++) await t.desk.nextWeek()
    assert.equal(facility(await t.desk.view(),lot).owned,true)
    t.rows.at(-1).effect.push('auction won, facility owned')
  },

  async loans(t){
    await t.desk.load([{do:'at',needs:['branch','international']},{do:'fund',coins:100000000}])
    await t.company('FoundCompany',{tab:'overview',fill:p=>p.fill('#cost','50 gold'),effect:changed(v=>v.holdings.company)})
    await t.counter('BankTransfer',{value:100000,effect:changed(v=>sum(v,'예금'))})
    const {actions,privateBanks,bankHere,shareIncome} = await t.desk.view()
    assert(bankHere.nationalBranch && bankHere.nationalOpen)
    assert(shareIncome.some(row=>row.nation===bankHere.nation))
    await t.desk.counter()
    await t.page.selectOption('#group',{label:'민간은행'})
    await t.page.locator('.counterList summary').filter({hasText:'대출 · 증거금 조건'}).press('Enter')
    const terms=await t.page.innerText('.counterList details[open] dl')
    assert.match(terms,/공시 정기예금 금리/)
    assert.match(terms,/증거금 조건/)
    if(actions.find(a=>a.op==='TakeLoan').options.length){
      await t.counter('TakeLoan',{value:1000,effect:changed(bankDebt)})
      await t.counter('RepayLoan',{value:300,effect:changed(bankDebt)})
    } else {
      console.log('Skipped national TakeLoan and RepayLoan: no national loan option is offered')
    }
    const lender = privateBanks.find(b=>b.branch && b.orders.some(o=>o.op==='TakeLoan'))
    assert(lender,'no private lender: '+privateBanks.filter(b=>b.branch).map(b=>b.refused+b.loanRoom))
    await t.bank('TakeLoan',{id:lender.bank,value:1000,effect:changed(v=>bank(v,lender.bank).debt)})
    const borrowed = await t.desk.view()
    const entered = borrowed.accounts.find(row=>row[0]==='대출' && row[3]===lender.lender)
    assert(entered)
    assert.equal(entered[2],bank(borrowed,lender.bank).debt)
    assert(bank(borrowed,lender.bank).loan)

    await t.bank('RepayLoan',{id:lender.bank,value:300,effect:changed(v=>bank(v,lender.bank).debt)})
  },

  async shorts(t){
    await t.desk.load([{do:'at',needs:['branch','exchange']},{do:'fund'},{do:'lendable'}])
    await t.company('FoundCompany',{tab:'overview',fill:p=>p.fill('#cost','1 gold'),effect:changed(v=>v.holdings.company)})
    const funding = (await t.desk.view()).privateBanks.find(b=>b.branch && !b.postal)
    assert(funding,'no local trade bank for margin')
    await t.bank('PrivateBankTransfer',{id:funding.bank,value:600000,effect:changed(v=>bank(v,funding.bank).deposit)})
    await t.counter('BuyShare',{value:1,effect:changed(v=>sum(v,'주식','시설'))})
    await t.counter('BuyVentureShare',{value:4,effect:changed(v=>sum(v,'주식','선단'))})
    // The households' payment is split by town and rounded down, so an order can fill one share short.
    const sold = read=>(a,b,entry)=>{
      const pair = [read(a),read(b)].map(Number)
      assert(pair[1]<pair[0],'not filled: '+(entry.detail??entry.position))
      return {held:pair,asked:Number(entry.value),shown:entry.detail??entry.position}
    }
    const ventures = v=>sum(v,'주식','선단')
    const one = await t.counter('SellVentureShare',{value:1,effect:(a,b,row)=>({held:[a,b].map(v=>String(ventures(v))),shown:row.detail})})
    assert(one)
    assert.match(t.rows.at(-1).result,/미체결|처리 완료/)
    await t.counter('SellVentureShare',{value:3,effect:sold(ventures)})
    const {bank:postal} = (await t.desk.view()).privateBanks.find(b=>b.branch && b.postal)
    await t.bank('BuyBankShare',{id:postal,value:4,effect:changed(v=>bank(v,postal).shares)})
    await t.bank('SellBankShare',{id:postal,value:3,effect:sold(v=>bank(v,postal).shares)})
    // A licence needs a year of trading.
    await t.desk.keep()
    await t.desk.load([],{from:'slot',weeks:52})
    await t.counter('BuyShortLicence',{target:o=>o.args.bank===funding.bank,effect:changed(v=>v.actions.find(a=>a.op==='BuyShortLicence').options.length)})
    await t.desk.keep()
    await t.desk.load([{do:'lendable'}],{from:'slot'})
    const v = await t.desk.view()
    const {args} = v.actions.find(a=>a.op==='SellShort').options.find(o=>o.args.bank===funding.bank)
    const same = o=>o.args.asset===args.asset && o.args.venture===args.venture
    await t.counter('SellShort',{target:same,value:2,effect:changed(v=>sum(v,'공매도'))})
    // Extreme orders still have to leave the position and its margin untouched.
    await t.desk.counter('SellShort')
    await t.desk.click('#doSellShort')
    const state = await t.desk.view()
    const at = state.actions.find(a=>a.op==='SellShort').options.findIndex(same)
    for(const value of ['2147483646','2147483647','2147483648']){
      const error = await t.page.evaluate(p=>window.gamePort.rpc('previewCounter',p).then(()=>null,e=>e.message),{op:'SellShort',index:at,value})
      assert(error,value+' was accepted')
    }
    assert.deepEqual(await t.desk.view(),state)
    t.rows.at(-1).checks.push('i32 overflow refused')
    await t.counter('CoverShort',{target:same,value:1,effect:changed(v=>sum(v,'공매도'))})
  },

  async mining(t){
    const needs = ['mine']
    const owned = async (left,extra=[])=>{
      await t.desk.load([{do:'at',needs},{do:'fund',coins:100000000},{do:'own',what:'mine'},{do:'right',left},...extra])
      return (await t.desk.view()).holdings.facilities.find(f=>f.owned)
    }
    const effect = id=>(a,b,row)=>{
      const pair = [a,b].map(v=>facility(v,id).rightThrough??null)
      assert.notDeepEqual(pair[0],pair[1])
      assert.equal(pair[1],row.validThrough)
      assert.equal(BigInt(a.balance)-BigInt(b.balance),BigInt(row.cost))
      return {right:pair,fee:row.cost,validThrough:row.validThrough,renewal:row.renewal,balance:[a.balance,b.balance]}
    }
    let site = await owned(null)
    await t.company('BuyMiningRight',{id:site.id,effect:effect(site.id)})
    const text = '광업권 만료까지 1년 넘게 남았습니다. 마지막 1년 동안 갱신할 수 있습니다.'
    const mine = id=>({kind:'BuyMiningRight',facility:id})
    assert.equal(await t.desk.refusal('previewBusiness',mine(site.id)),text)
    t.rows.at(-1).checks.push('early renewal refused')
    // Weeks left when the player acts: one too many, the first renewable, the last valid, lapsed.
    site = await owned(53)
    assert.equal(await t.desk.refusal('previewBusiness',mine(site.id)),text)
    for(const left of [52,1,0,-1]){
      site = await owned(left)
      await t.company('BuyMiningRight',{id:site.id,effect:(a,b,row)=>({left,...effect(site.id)(a,b,row)})})
    }
    for(const {effect,quote,result,ledger} of t.rows){
      const {fee,left,renewal}=effect
      // This mine has no output in the preceding year. Only the first right has a fee.
      if(left==null)assert(BigInt(fee)>0n)
      else assert.equal(fee,'0')
      assert.equal(renewal,left!=null && left>=0)
      const line=(renewal?'갱신':'취득')+' · 수수료 '+money(fee,false)
      for(const text of [quote,result,ledger])assert(text.includes(line),text)
    }
    site = await owned(null,[{do:'fund',coins:0}])
    const poor = await t.desk.refusal('previewBusiness',mine(site.id))
    assert.match(poor,/부족/)
    t.rows.at(-1).checks.push('no funds: '+poor)
  },

  async disclosure(t){
    await t.desk.load([{do:'at',needs:['branch']},{do:'fund'}])
    await t.company('FoundCompany',{tab:'overview',fill:p=>p.fill('#cost','50 gold'),effect:changed(v=>v.holdings.company)})
    await t.counter('SetDisclosure',{value:10,effect:(a,b,row)=>[row.target,row.value]})
  },

  async abroad(t){
    // The issuer is on the other continent: only that wallet may pay.
    await t.desk.load([{do:'at',needs:['branch','exchange']},{do:'fund',coins:0},{do:'fund',continent:1,coins:50000},{do:'companyRights',abroad:true}])
    for(const [kind,name] of [[1,'시설'],[2,'선단']]) await t.counter('TakeUpRight',{target:o=>o.args.issuer_kind===kind,value:2,
      effect:(a,b,row)=>{
        assert.equal(b.balance,0)
        assert(a.journey.wallets[1]>b.journey.wallets[1])
        return {wallets:[a.journey.wallets,b.journey.wallets],shares:changed(v=>sum(v,'주식',name))(a,b),detail:row.detail}
      }})
  },

  async rights(t){
    await t.desk.load([{do:'at',needs:['branch','exchange']},{do:'fund'},{do:'companyRights'},{do:'bankRight'},{do:'bankControl'}])
    const id = (await t.desk.view()).privateBanks.find(b=>b.branch && !b.postal).bank
    await t.counter('TakeUpRight',{target:o=>o.args.issuer_kind===1,value:2,effect:changed(v=>sum(v,'주식','시설'))})
    await t.counter('TakeUpRight',{target:o=>o.args.issuer_kind===2,value:2,effect:changed(v=>sum(v,'주식','선단'))})
    await t.bank('TakeUpRight',{id,value:2,effect:changed(v=>bank(v,id).shares)})
    const order=bank(await t.desk.view(),id).orders.find(o=>o.op==='SetBankPolicy')
    const value=order.current.map((rate,i)=>rate===order.max[i]?order.min[i]:order.max[i])
    await t.bank('SetBankPolicy',{id,value,bad:false,effect:(a,b,entry)=>{
      assert.deepEqual(entry.bankPolicy,{before:order.current,after:value})
      const now=bank(b,id).orders.find(o=>o.op==='SetBankPolicy').current
      assert.deepEqual(now,value)
      return [order.current,now]
    }})
  }
}

async function runGroup(name){
  // The game ships with this rule off. Only this group runs with it on.
  let bridge, desk
  const rows = []
  try {
    bridge = await Bridge.start(name==='disclosure'?{V44_BRIDGE_DISCLOSURE:'1'}:{})
    desk = await Desk.open(bridge)
    const trial = new Trial(desk,groups[name] && name!=='city'?'normal':'staged')
    trial.rows = rows
    await (groups[name]??staged[name])(trial)
  } catch(error){
    rows.push({command:name+' (group)',outcome:'failed',error:error.message.slice(0,600)})
  } finally {
    if(desk?.errors.length) rows.push({command:name+' (page)',outcome:'failed',error:desk.errors.join(' | ')})
    if(desk) await desk.close()
    bridge?.stop()
  }
  return rows.map(row=>({group:name,...row}))
}

async function main(){
  const args = process.argv.slice(2)
  const at = args.indexOf('--report')
  const file = at<0?null:args.splice(at,2)[1]
  const queue = args.length?args:[...Object.keys(groups),...Object.keys(staged)]
  const rows = []
  await Promise.all(Array.from({length:4},async()=>{
    while(queue.length){
      const done = await runGroup(queue.shift())
      for(const r of done) console.log(r.outcome,r.group,r.command,r.outcome==='executed'?JSON.stringify(r.effect).slice(0,160):r.error)
      rows.push(...done)
      if(file) fs.writeFileSync(file,JSON.stringify(rows,null,1))
    }
  }))
  const failed = rows.filter(r=>r.outcome!=='executed').length
  console.log(new Set(rows.filter(r=>r.outcome==='executed').map(r=>r.command)).size,'commands executed,',failed,'failed rows')
  process.exit(failed?1:0)
}
if(require.main===module) main()
module.exports = {Trial}

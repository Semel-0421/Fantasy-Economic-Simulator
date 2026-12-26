const assert = require('node:assert/strict')
const {Bridge,Desk} = require('./live-desk.cjs')

async function main(){
  const bridge = await Bridge.start()
  let desk
  try {
    desk = await Desk.open(bridge)
    await desk.load([{do:'at',needs:['seat','international']},{do:'fund'}])
    const before = await desk.view()
    assert.equal(before.money.cash,String(before.balance))
    await desk.click('#insights')
    await desk.click('#reportTab5')
    assert.match(await desk.page.innerText('.reportRows'),/현지 현금/)
    assert.match(await desk.page.innerText('.reportRows'),/표준 주화/)
    const trade = async op=>{
      await desk.counter(op)
      await desk.click('#do'+op)
      await desk.page.fill('#units','1골드')
      await desk.click('#previewCounter')
      assert.match(await desk.dialog().innerText(),/주문 직후 예상 현금/)
      await desk.click('#counter')
      const call = bridge.log.findLast(e=>e.op==='counter')
      assert.equal(call.ok,true)
      assert.equal(call.payload.value,'100')
      return desk.view()
    }
    const bought = await trade('BuyHoard')
    assert.equal(bought.money.hoards.find(h=>h.continent===bought.money.continent)?.amount,'100')
    await desk.counter()
    await desk.click('#accounts')
    const cash=await desk.page.evaluate(amount=>window.v44Money.cash(amount),bought.balance)
    assert.match(await desk.page.innerText('.counterForm'),new RegExp(cash))
    const sold = await trade('SellHoard')
    assert.equal(sold.money.hoards.filter(h=>h.continent===sold.money.continent).length,0)
    assert.deepEqual(desk.errors,[])
    console.log('Money: real coinage and wallet displayed; hoard buy, preview and sale settled.')
  } finally {
    await desk?.close()
    bridge.stop()
  }
}
main().catch(error=>{console.error(error);process.exitCode=1})

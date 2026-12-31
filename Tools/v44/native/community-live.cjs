const assert=require('node:assert/strict')
const {Bridge,Desk}=require('./live-desk.cjs')

async function run(){
  const bridge=await Bridge.start()
  let desk
  try{
    desk=await Desk.open(bridge)
    const {page}=desk
    const click=id=>desk.click(id)
    await desk.load([{do:'at',needs:['branch','improvable']},{do:'listedCompany'},{do:'fund'},{do:'households'}])
    const initial=await desk.view()
    await desk.world()
    await click('#territoryToggle')
    const site=page.locator(`#chart [data-node="${initial.node}"]`)
    await site.focus()
    const assigned=await page.evaluate(async()=>{
      const {reach}=await window.gamePort.rpc('geography')
      const id=Number(document.activeElement.dataset.node)
      return reach.bySettlement[id].length
    })
    assert(assigned>0)
    assert.equal((await page.locator('.settlementWash').getAttribute('d')).split('M').length-1,assigned)
    await click('#areaReport')
    const highlight=()=>page.locator('#districtMap').evaluate(canvas=>canvas.toDataURL())
    const normal=await highlight()
    await page.locator('#settlement'+initial.node).focus()
    assert((await highlight())!==normal,'Keyboard focus shows assigned tiles')
    await page.locator('#register-people').focus()
    assert((await highlight())===normal,'Moving away clears the settlement highlight')
    for(const key of ['people','guilds','houses','works','firms','display']){
      await click('#register-'+key)
      const panel=await page.innerText('#districtDetail')
      assert(panel.trim())
      assert.doesNotMatch(panel,/undefined|NaN|\[object Object\]/)
    }
    await click('#register-guilds')
    const first=page.locator('[data-requests-for]').first()
    const guild=Number(await first.getAttribute('data-requests-for'))
    await first.click()
    const all=[...initial.board.requests,...initial.board.elsewhere]
    const rows=await page.locator('[data-request]').evaluateAll(rows=>rows.map(b=>Number(b.dataset.request)))
    assert.equal(rows.length>0,all.some(row=>row.guild===guild))
    for(const id of rows)assert.equal(all.find(row=>row.id===id).guild,guild)
    await click('#boardClearGuild')
    assert.equal((await desk.view()).week,initial.week)
    await desk.counter('BuyCompanyShare')
    await click('#securitiesBoard summary')
    await page.waitForSelector('#companyOffer button')
    await page.locator('#companyOffer').scrollIntoViewIfNeeded()
    const orders=[['BuyCompanyShare','3','0','3'],['SellCompanyShare','2','3','1']]
    for(const [kind,count,before,after] of orders){
      if(kind==='SellCompanyShare')await click('#doSellCompanyShare')
      else await click('#companyOffer [data-task="BuyCompanyShare"]')
      await page.fill('#units',count)
      await click('#previewCounter')
      assert.doesNotMatch(await desk.dialog().innerText(),/undefined|NaN/)
      await desk.doubleClick('#counter')
      const view=await desk.view()
      const row=view.ledger.at(-1)
      assert.equal(row.kind,kind)
      assert.equal(row.companyTrade.requested,count)
      assert.equal(row.companyTrade.before,before)
      assert.equal(row.companyTrade.after,after)
    }
    const last=await desk.view()
    assert.equal(last.week,initial.week+orders.length)
    await desk.keep()
    await desk.title()
    await desk.begin('load')
    assert.deepEqual((await desk.view()).ledger,last.ledger)
    assert.deepEqual(desk.errors,[])
    console.log('PASS territory, community register, guild filter, company orders and restored ledger')
  }finally{
    await desk?.close()
    bridge.stop()
  }
}
run().catch(error=>{console.error(error);process.exitCode=1})

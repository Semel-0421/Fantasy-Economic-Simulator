// Runs in the built economy screen against the actual Rust session.
const assert = require('node:assert/strict')
const {Bridge,Desk} = require('./live-desk.cjs')
const {format} = require('./money.js')

async function check(desk){
  const page = desk.page
  const rpc=(op,payload={})=>page.evaluate(([op,payload])=>window.gamePort.rpc(op,payload),[op,payload])
  await desk.begin('start')
  // The free profile publishes with a two-week lag after the 52nd completed week.
  let state = await desk.view()
  assert(!Object.hasOwn(state.insights,'harvest'),'presentation must not change the saved replay view')
  const crops=(await rpc('atlasState')).harvest
  assert.deepEqual(crops.map(row=>row.key).sort(),['grain','produce'])
  for(const row of crops){
    assert.deepEqual(Object.keys(row).sort(),['active','forecast','key','length','startWeek'])
    assert(row.startWeek>0 && row.startWeek<=52 && row.length>0 && row.length<=52)
    if(row.forecast)assert.deepEqual(Object.keys(row.forecast).sort(),['band','bumper','drought','shift'])
  }
  await desk.click('#city')
  await desk.click('#harvest')
  const rows=page.locator('.harvestBook article')
  assert.equal(await rows.count(),crops.length)
  for(const [i,row] of crops.entries()){
    assert((await rows.nth(i).innerText()).includes(row.startWeek+'주차 · '+row.length+'주간'))
    assert.equal(await rows.nth(i).locator('.harvestWeeks').count(),row.forecast?2:1)
  }
  await page.keyboard.press('Escape')
  await page.waitForSelector('#harvest:focus')
  await desk.click('#insights')
  await desk.click('#reportTab7')
  await desk.click('#harvest')
  assert.equal(await rows.count(),crops.length)
  await desk.click('#cancel')
  await desk.world()
  assert.deepEqual(await desk.view(),state)
  while(state.week<54) state=await rpc('advance')
  assert.equal(state.week,54)
  const before = await rpc('macroReports')
  const world = before.find(scope=>scope.kind==='world')
  assert(world)
  assert(world.releases.some(r=>r.year===1 && r.quarter===3))
  assert(!world.releases.some(r=>r.year===1 && [0,4].includes(r.quarter)))
  assert.deepEqual(await desk.view(),state)

  state=await rpc('advance')
  assert.equal(state.week,55)
  await rpc('save',{itinerary:null})
  await desk.title()
  await desk.begin('load')
  await desk.click('#insights')
  await desk.click('#reportTab5')
  await desk.click('#macroReports')
  const published = await rpc('macroReports')
  const releases = published.find(scope=>scope.kind==='world').releases
  const annual = releases.findIndex(r=>r.year===1 && r.quarter===0)
  const lastQuarter = releases.findIndex(r=>r.year===1 && r.quarter===4)
  assert(annual>=0 && lastQuarter>=0)
  assert.deepEqual(await desk.view(),state)

  await desk.click('#statistics')
  await page.selectOption('#macroPeriod',String(lastQuarter))
  const scale=page.locator('.statPlot .scale small')
  assert.equal(await scale.count(),2)
  assert(await scale.evaluateAll(labels=>labels.every(el=>{
    const range=document.createRange()
    range.selectNodeContents(el)
    return range.getClientRects().length===1
  })),'The GDP axis split the amount or its unit')
  await desk.click('#macroSource')
  assert.equal(await page.inputValue('#macroPeriod'),String(lastQuarter))

  const cells=()=>page.locator('.reportRows > div').allTextContents()
  const next=page.locator('#reportNext')
  for(const index of [lastQuarter,annual]){
    await page.selectOption('#macroPeriod',String(index))
    const report=releases[index]
    const date=report.quarter?`${report.year}년 ${report.quarter}분기`:`${report.year}년 연간`
    const coin=key=>format(report.lines.find(line=>line.key===key && line.unit==='coins').value,false)
    const rows=await cells()
    while(await next.isEnabled()){
      await desk.click('#reportNext')
      rows.push(...await cells())
    }
    assert.equal(rows.length,report.lines.length)
    assert(rows.every(row=>row.includes(date)))
    assert(rows.some(row=>row.includes('GDP(생산 측)') && row.includes(coin('gdp'))))
    assert(rows.some(row=>row.includes('M1(주간 평균)') && row.includes(coin('m1'))))
  }
  const nation = published.findIndex(scope=>scope.kind==='nation')
  assert(nation>=0)
  await page.selectOption('#macroScope',String(nation))
  const localYear=published[nation].releases.findIndex(r=>r.year===1 && r.quarter===0)
  assert(localYear>=0)
  assert.equal(await page.inputValue('#macroPeriod'),String(localYear))
  const localRows=await cells()
  assert(localRows.length>0 && localRows.every(row=>row.includes('1년 연간')))
  assert.equal(desk.errors.length,0,desk.errors.join('\n'))
  console.log('macro reports: embargo, annual and quarterly publication, rendered engine GDP and M1, local scope, and read-only view passed')
}

async function main(){
  const bridge=await Bridge.start()
  const desk=await Desk.open(bridge).catch(error=>{bridge.stop();throw error})
  try{await check(desk)}
  finally{await desk.close();bridge.stop()}
}
main().catch(error=>{console.error(error);process.exitCode=1})

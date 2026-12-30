// Windows smoke check against the embedded Tauri page, isolated from player profiles.
const {chromium} = require('playwright-core')
const fs = require('node:fs')
const path = require('node:path')
const {spawn} = require('node:child_process')
const assert = require('node:assert/strict')
const {format:money,cash} = require('./money.js')
const {assertMapPlacement} = require('./world-live.cjs')
const {setTimeout:delay} = require('node:timers/promises')
const target = process.env.CARGO_TARGET_DIR ? path.resolve(process.env.CARGO_TARGET_DIR) : path.join(__dirname,'target')
const exe = path.resolve(process.argv[2] || path.join(target,'debug/fes-v44-shell.exe'))
const profile = fs.mkdtempSync(path.join(target,'검증-'))
async function checkWorldLayers(page,atlas){
  await page.waitForSelector('#land.generated #chart[data-world-seed] canvas')
  if(atlas)await assertMapPlacement(page,await page.evaluate(()=>window.gamePort.rpc('geography')),atlas)
  const metrics=await page.evaluate(()=>{
    const sites=[...document.querySelectorAll('#chart .site')]
    const boxes=sites.map(site=>site.getBoundingClientRect()).sort((a,b)=>a.left-b.left)
    const overlap=boxes.some((a,i)=>{
      for(let j=i+1;j<boxes.length && boxes[j].left<a.right;j++){
        if(boxes[j].top<a.bottom && boxes[j].bottom>a.top)return true
      }
      return false
    })
    const clipped=sites.some(site=>{
      const label=site.querySelector('span').getBoundingClientRect()
      const box=site.getBoundingClientRect()
      return label.width>0 && (label.left<box.left-1 || label.right>box.right+1)
    })
    return {overlap,clipped,caption:document.getElementById('siteCaption').textContent}
  })
  assert(!metrics.overlap && !metrics.clipped && metrics.caption)
  for(const selector of ['.nationLine','.regionLine']){
    assert(await page.locator('#chart '+selector).count()===1)
  }
  assert.equal(await page.locator('.mapKey .borderKey,.mapKey .regionKey,.mapKey .roadKey,.mapKey .seaKey').count(),4)
}
async function run(saved,mode='trade'){
  const userData=path.join(profile,mode+(saved?'resume':'first'))
  fs.mkdirSync(userData)
  assert(fs.existsSync(exe))
  const binary=mode==='upgrade'&&!saved?path.join(target,'baseline-24f0a4fe','fes-v44-shell.exe'):exe
  assert(fs.existsSync(binary),'Missing executable '+binary)
  const proc=spawn(binary,[],{windowsHide:true, cwd:profile, env:{
    ...process.env, FES_V44_TEST_DIR:path.join(profile,mode),
    WEBVIEW2_USER_DATA_FOLDER:userData,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --remote-debugging-address=127.0.0.1'
  }})
  let browser
  try {
    const ports=[userData,path.join(userData,'EBWebView')].map(dir=>path.join(dir,'DevToolsActivePort'))
    const deadline=Date.now()+120000
    while(!ports.some(dir=>fs.existsSync(dir)) && proc.exitCode===null && Date.now()<deadline) await delay(250)
    const file=ports.find(dir=>fs.existsSync(dir))
    assert(file,'WebView2 unavailable, exit '+proc.exitCode)
    const [port,endpoint]=fs.readFileSync(file,'utf8').trim().split(/\r?\n/)
    assert(/^\d+$/.test(port) && endpoint.startsWith('/devtools/browser/'))
    browser=await chromium.connectOverCDP('ws://127.0.0.1:'+port+endpoint)
    const context=browser.contexts()[0]
    if(mode==='installed'||mode==='opening')await context.setOffline(true)
    const page=context.pages()[0] || await context.waitForEvent('page')
    page.setDefaultTimeout(120000)
    page.on('pageerror', e=>console.error(e.message))
    page.on('console',m=>{if(m.type()==='error') console.error(m.text().slice(0,200))})
    try {
      await page.waitForSelector('#openingFilm, #desk:not(.entering) #start:enabled, .help43')
      assert.equal(new URL(page.url()).hostname,'tauri.localhost')
      if(mode==='opening')return await require('./film.test.cjs').checkFilm(page)
      if(await page.isVisible('#openingFilm'))await page.keyboard.press('Escape')
      await page.waitForSelector('#desk:not(.entering) #start:enabled, .help43')
      assert(await page.locator('#start').isEnabled({timeout:2000}))
      const read=async()=>{
        await page.locator('main:not([inert])').waitFor()
        return page.evaluate(()=>window.gamePort.rpc('view'))
      }
      const press=key=>page.keyboard.press(key)
      const snapshot=name=>page.screenshot({path:path.join(__dirname,'title-'+name+'.png')})
      const ready=async()=> {
        await page.locator('#ledger').waitFor()
        assert(await page.locator('#ledger').count(),await page.locator('#notice').innerText())
      }
      if(mode==='services' && !saved){
        await page.click('#guide')
        for(let i=0;i<5;i++){
          assert.equal(await page.innerText('#guideCount'),(i+1)+' / 5')
          await page.locator('#guideBody img').evaluate(img=>img.decode())
          if(i===0)await snapshot('guide')
          if(i!==4)await page.click('#guideNext')
        }
        await page.click('#dismiss')
        await page.locator('dialog').waitFor({state:'detached'})
        await page.focus('#start')
      }
      if(mode==='installed'){
        assert.match(await page.locator('#stage').evaluate(el=>getComputedStyle(el).backgroundImage),/film\/last\.png/)
        await page.click('#start')
        await ready()
        const opening=await read()
        assert(opening.week>0)
        await page.click('#city')
        await page.waitForSelector('#market')
        await page.click('#market')
        await page.waitForSelector('[data-good]')
        assert.deepEqual(await read(),opening)
        await snapshot('installed')
        console.log('Offline release startup and local market passed')
        return
      }
      if(mode==='upgrade' && saved){
        for(const [index,name,id] of [[0,'free','load'],[1,'story','storyResume']]){
          if(index) await page.click('#stories')
          assert(await page.isEnabled('#'+id))
          await page.click('#'+id)
          await page.locator('#notice').filter({hasText:'이전 버전의 저장 기록은 열 수 없습니다.'}).waitFor()
          assert(await page.isVisible('#'+id+':focus'))
          assert.deepEqual(fs.readFileSync(path.join(profile,mode,'plan4-v1',name+'-p4-v1.slot')),saved[index])
          await snapshot('old-'+name)
          console.log(name,'old save refused, focus and bytes preserved')
        }
        return
      }
      if(mode==='eras'){
        assert.equal(await page.inputValue('#startEra'),'1')
        await page.press('#startEra',saved?'ArrowDown':'End')
        assert.equal(await page.inputValue('#startEra'),saved?'2':'4')
        if(!saved)await snapshot('era4')
        await page.press(saved?'#load':'#start','Enter')
        await ready()
        const state=await read()
        assert.equal(state.startEra,4)
        if(saved){
          assert.deepEqual(state,saved)
          console.log('Restored Era 4 with Era 2 selected for new games')
          return
        }
        await page.click('#save')
        await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
        return state
      }
      if(mode==='largeProfile'){
        const dir=path.join(profile,mode,'plan4-v1')
        await page.click(saved?'#loadLarge':'#startLarge')
        await page.waitForSelector('#ledger',{timeout:630000})
        const state=await read()
        assert.equal(state.large,true)
        assert.equal(state.atlas.nodes.length,1580)
        const sites=new Map(state.atlas.nodes.map(node=>[node.id,node.kind]))
        const terrains=new Set()
        for(const {from,to,turns,terrain} of state.atlas.routes){
          assert(sites.has(from) && sites.has(to),`Unknown route endpoint: ${from} to ${to}`)
          assert(Number.isInteger(turns) && turns>0,`Invalid route duration: ${turns}`)
          assert(Number.isInteger(terrain) && terrain>=0 && terrain<=4,`Invalid route terrain: ${terrain}`)
          if(terrain===3)assert(sites.get(from)==='city' && sites.get(to)==='city',`Sea route needs two cities: ${from} to ${to}`)
          terrains.add(terrain)
        }
        assert(terrains.has(0) && terrains.has(3) && terrains.has(4),'Large map needs roads, sea routes and trails')
        if(saved){
          assert.deepEqual(state,saved)
          assert.deepEqual(fs.readdirSync(dir).filter(f=>f.endsWith('.slot')),['large-p4-v2.slot'])
          console.log('Large save restored',state.week,state.node)
          return
        }
        await page.click('#save')
        await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor({timeout:630000})
        return state
      }
      if(mode==='chapter'||mode==='world'){
        await page.click('#stories')
        assert.equal(await page.locator('[data-story]').count(),3)
        // The buttons can be ready before the card backgrounds have decoded.
        const scenes=await page.locator('.storyCards article').evaluateAll(cards=>Promise.all(cards.map(async card=>{
          const src=getComputedStyle(card,'::before').backgroundImage.match(/^url\("(.+)"\)$/)?.[1]
          if(!src)throw Error('Missing chapter illustration')
          const image=new Image()
          image.src=src
          await image.decode()
          return src
        })))
        assert.equal(new Set(scenes).size,3)
        await snapshot('chapters')
        await page.click(saved?'#storyResume':'[data-story="2"]')
        await page.waitForSelector('#objectives',{timeout:630000})
      } else {
        await page.locator(saved?'#load:focus':'#start:focus').waitFor()
        await press('Enter')
      }
      await ready()
      const start=await read()
      const save=async()=>{
        await page.click('#save')
        await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
        return read()
      }
      const step=async()=>{
        await page.click('#nextWeek')
        await page.click('#advance')
        await page.locator('dialog').waitFor({state:'detached'})
        return read()
      }
      if(mode==='world'||mode==='species'){
        const world=mode==='world'
        if(world){
          assert.equal(start.story.id,2)
          assert.equal(start.settlement.nodeKey,'k0n0r0c0')
          await page.click('#map')
        }
        const checkPicture=async(selector,path,size)=>{
          const image=page.locator(selector)
          await image.evaluate(img=>img.decode())
          assert.equal(await image.getAttribute('src'),path)
          assert.deepEqual(await image.evaluate(img=>[img.naturalWidth,img.naturalHeight]),size)
        }
        const meet=async(id,species)=>{
          const root='locals/'+(species==='human'?'':species+'/')
          await page.click('#city')
          await page.click('#locals')
          const card=world?'[data-resident="'+id+'"]':'[data-candidate="'+id+'"]'
          await checkPicture(card+' img',root+'button/'+id+'.png',[80,100])
          assert.equal(await page.locator('[data-record]').count(),world?2:0)
          if(world && id==='001'){
            assert.equal(await page.locator('[data-resident="089"]').count(),1)
            assert.equal(await page.locator('[data-candidate="026"]').count(),0)
          }
          await snapshot(mode+'-'+species+'-'+id+'-list')
          await page.click(card)
          const line=await page.evaluate(({world,id})=>(world?window.worldPeople:window.localPeople).find(p=>p.id===id).first,{world,id})
          assert.equal(await page.innerText('#speech'),line)
          await checkPicture('.conversation img',root+'popup/'+id+'.png',[224,280])
          await snapshot(mode+'-'+species+'-'+id)
          await page.click('#cancel')
          await page.click('#map')
          console.log('Met',mode,species,id)
        }
        for(const species of world?['human']:['human','elf','furry']){
          await page.click('#settings')
          if(world){
            assert.equal(await page.locator('#species').count(),0)
            assert.match(await page.innerText('.extras .castRow'),/고정/)
          }else{
            await page.selectOption('#species',species)
            assert.equal(await page.inputValue('#species'),species)
          }
          await page.click('#dismiss')
          assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('v44-plan4-options')).species),undefined)
          const guide=world?'elf':species
          const guideImage='locals/'+(guide==='human'?'':guide+'/')+'popup/056.png'
          await press('F3')
          await checkPicture('#guideBody img',guideImage,[224,280])
          await page.click('#dismiss')
          await page.click('#ask')
          await checkPicture('.advice img',guideImage,[224,280])
          await page.click('#dismiss')
          await meet(world?'001':'071',species)
          assert.deepEqual(await read(),start)
        }
        if(world){
          await checkWorldLayers(page,start.atlas)
          const village=start.atlas.nodes.find(n=>n.name==='k0n0r0c0v0')
          await page.focus('#site'+village.id)
          await page.click('#site'+village.id)
          await page.click('#depart')
          await page.click('#travel')
          await page.locator('dialog').waitFor({state:'detached'})
          let v=await read()
          assert(v.journey.active)
          if(await page.locator('.storyPages').count())await page.click('#map')
          assert(await page.isDisabled('#city'))
          while(v.journey.active){
            v=await step()
            if(await page.locator('.storyPages').count())await page.click('#map')
          }
          assert.equal(v.settlement.nodeKey,village.name)
          console.log('Arrived',v.week,village.name)
          await meet('108','furry')
        }
        return
      }
      if(mode==='encounters'){
        const people=await page.evaluate(()=>window.localPeople)
        assert.equal(people.length,86)
        let current=start
        const checkImage=async(selector,size)=>{
          const actual=await page.locator(selector).first().evaluate(async img=>{
            await img.decode()
            return [img.clientWidth,img.clientHeight]
          })
          assert.deepEqual(actual,size)
        }
        const close=async()=>{
          await page.click('#cancel')
          await page.locator('dialog').waitFor({state:'detached'})
          await page.click('#map')
        }
        async function travel(name){
          const target=start.atlas.nodes.find(n=>n.name===name)
          assert(target,name)
          const visited=new Set()
          while(current.node!==target.id){
            assert(!visited.has(current.node),'Route loop to '+name)
            visited.add(current.node)
            await page.focus('#site'+target.id)
            await page.click('#site'+target.id)
            await page.click('#depart')
            await page.waitForSelector('#travel')
            assert(await page.isEnabled('#travel'),await page.innerText('dialog'))
            await page.click('#travel')
            await page.locator('dialog').waitFor({state:'detached'})
            current=await read()
            while(current.journey.active){
              const remaining=current.journey.remaining
              current=await step()
              assert(current.journey.remaining<remaining)
            }
            console.log('Arrived',current.week,current.settlement.nodeKey,current.journey.wallets)
          }
        }
        if(saved)assert.deepEqual(start,saved)
        else {
          for(let i=0;i<4;i++){
            if(i)current=await step()
            assert.equal(current.week,start.week+i)
            await page.click('#city')
            await page.click('#locals')
            await page.waitForSelector('#cancel')
            const expected=people.filter(p=>p.weeks.length===4 && p.weeks[(current.week-1)%4]===start.settlement.nodeKey)
            const ids=await page.locator('[data-candidate]').evaluateAll(rows=>rows.map(row=>row.dataset.candidate))
            assert.deepEqual(ids.sort(),expected.map(p=>p.id).sort())
            if(expected.length){
              await checkImage('[data-candidate] img',[80,100])
              await page.click('[data-candidate="'+expected[0].id+'"]')
              assert.equal(await page.innerText('#speech'),expected[0].first)
            }
            console.log('Candidates',current.week,ids)
            await close()
          }
          // Fund both visits and the return legs after exchange fees.
          if(current.journey.localContinent===0){
            await travel('Aurelia City 1-1')
            await page.click('#services')
            await page.selectOption('#group','1')
            await page.click('#doExchange')
            await page.fill('#units','100 gold')
            await page.click('#previewCounter')
            await page.click('#counter')
            await page.locator('dialog').waitFor({state:'detached'})
            current=await read()
            assert(Number(current.journey.wallets[1])>=200,'Not enough local currency for the first inland leg')
            await page.click('#map')
          }
        }
        for(const [id,name,key] of [['188','Borealis Village 2-1-1','bor_n1_r2_c1_v1'],['185','Borealis Village 2-2-1','bor_n1_r2_c2_v1']]){
          await travel(name)
          assert.equal(current.settlement.nodeKey,key)
          const person=people.find(p=>p.id===id)
          assert.notEqual(person.first,person.second)
          await page.click('#city')
          await page.click('#locals')
          await checkImage('[data-resident] img',[80,100])
          if(!saved)await snapshot(id+'-list')
          await page.click('[data-resident="'+id+'"]')
          assert.equal(await page.innerText('#speech'),saved?person.second:person.first)
          await checkImage('.conversation img',[224,280])
          assert.equal(await page.locator('#speech').evaluate(el=>el.scrollWidth<=el.clientWidth),true)
          await snapshot(id+(saved?'-return':'-first'))
          await close()
          current=await read()
          assert.equal(current.greetings[key],saved?'return':'first')
          if(!saved){
            await page.click('#city')
            await page.click('#locals')
            await page.click('[data-resident="'+id+'"]')
            assert.equal(await page.innerText('#speech'),person.first)
            await close()
            assert.deepEqual(await read(),current)
          }
          console.log('Resident',id,current.week,current.greetings[key])
        }
        if(!saved)return await save()
        return
      }
      if(mode==='upgrade'){
        await save()
        await page.click('#home')
        await page.click('#confirmedHome')
        await page.click('#stories:enabled')
        await page.click('[data-story="2"]')
        await page.waitForSelector('#objectives',{timeout:630000})
        await save()
        // Deliberately import legacy copies into the test profile to verify refusal.
        const dir=path.join(profile,mode,'plan4-v1')
        fs.mkdirSync(dir,{recursive:true})
        return ['free','story'].map(name=>{
          const bytes=fs.readFileSync(path.join(profile,mode,name+'-v1.slot'))
          fs.writeFileSync(path.join(dir,name+'-p4-v1.slot'),bytes)
          return bytes
        })
      }
      if(mode==='safety'){
        if(saved){
          assert.deepEqual(start,saved)
          console.log('Recovered committed state after forced exit')
          return
        }
        const prior=await save()
        const endpoint=path.join(profile,mode,'plan4-v1','free-p4-v2.slot')
        const bytes=fs.readFileSync(endpoint)
        const second=spawn(exe,[],{windowsHide:true,cwd:profile,env:{
          ...process.env,FES_V44_TEST_DIR:path.join(profile,mode),
          WEBVIEW2_USER_DATA_FOLDER:path.join(profile,'another-window')
        }})
        try{
          const exit=await new Promise((resolve,reject)=>{
            const timeout=setTimeout(()=>reject(Error('A second writer is running')),20000)
            second.once('exit',code=>{clearTimeout(timeout);resolve(code)})
          })
          assert.equal(exit,0)
        }finally{if(second.exitCode===null)second.kill()}
        const advanced=await step()
        assert.equal(advanced.week,prior.week+1)
        await page.click('#save')
        await page.click('#cancel')
        assert.deepEqual(fs.readFileSync(endpoint),bytes)
        const exited=new Promise(resolve=>proc.once('exit',resolve))
        proc.kill()
        await exited
        return prior
      }
      if(mode==='chapter'){
        assert.equal(start.story.id,2)
        if(saved){
          assert.deepEqual(start,saved)
          const file=path.join(profile,mode,'plan4-v1','story-p4-v2.slot')
          const original=fs.readFileSync(file)
          await page.click('#save')
          await page.click('#cancel')
          assert.deepEqual(fs.readFileSync(file),original)
          await page.click('#save')
          await page.click('#replace')
          await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
          assert.deepEqual(await read(),saved)
          await page.click('#title')
          await page.click('#confirmedHome')
          await page.waitForSelector('#stories:enabled')
          await page.click('#stories')
          assert(await page.isEnabled('#storyResume'))
          console.log('Scenario restored',start.story.id,start.story.statement.weeks,start.balance)
          return
        }
        await page.waitForSelector('.storyPages',{timeout:4000})
        await snapshot('objectives')
        await page.click('#map')
        await checkWorldLayers(page)
        await page.waitForSelector('#siteSearch')
        await page.fill('#siteSearch','k0n0')
        assert(await page.locator('#siteResults [data-node]').count()<=5)
        await snapshot('chapter-map')
        const next=await step()
        assert.equal(next.story.statement.weeks,1)
        const savedState=await save()
        assert(!fs.existsSync(path.join(profile,mode,'plan4-v1','free-p4-v2.slot')))
        assert(fs.existsSync(path.join(profile,mode,'plan4-v1','story-p4-v2.slot')))
        console.log('Scenario saved',savedState.story.id,savedState.story.statement.weeks)
        return savedState
      }
      if(mode==='overview'){
        if(saved){assert.deepEqual(start,saved);return}
        await snapshot('hex')
        await press('F10')
        await page.waitForSelector('#music')
        await page.fill('#music','10')
        await page.fill('#music','0')
        await page.selectOption('#display','1280')
        await page.locator('.extras small').filter({hasText:'적용했습니다'}).waitFor({timeout:5000})
        await snapshot('settings')
        await page.click('#dismiss')
        await page.click('#company')
        await page.click('#ask')
        await page.locator('.advice img').evaluate(img=>img.decode())
        await snapshot('consult')
        await press('Escape')
        await page.locator('dialog').waitFor({state:'detached'})
        await page.focus('#ask')
        await press('F2')
        await page.waitForSelector('#reportTab0',{timeout:5000})
        for(let i=0;i<10;i++){
          await page.click('#reportTab'+i)
          assert(await page.locator('.reportRows > div').count()<=5)
          const clipped=await page.evaluate(()=>[...document.querySelectorAll('.insights, .insights nav, .insights button,main > header,main > footer')].filter(el=>el.scrollWidth>el.clientWidth+2||el.scrollHeight>el.clientHeight+2).map(el=>el.id||el.className))
          assert.deepEqual(clipped,[],'report '+i)
          if(i===7)await snapshot('press')
        }
        await page.keyboard.press('Escape')
        assert.deepEqual(await read(),start)
        console.log('Overview, consultation, settings and ten reports passed')
        return await save()
      }
      if(mode==='services'){
        if(saved){
          assert.deepEqual(start,saved)
          await page.click('#ledger')
          assert.match(await page.innerText('#stage'),/판매 위탁/)
          await snapshot('services-ledger')
          console.log('Restored consignment',JSON.stringify(start.ledger.at(-1)))
          return
        }
        assert.equal(start.actions.length,30)
        await page.click('#city')
        await page.click('#market')
        await page.click('#item4')
        await page.click('#preview')
        await page.click('#buy')
        await page.locator('#notice').filter({hasText:'사서 -'}).waitFor()
        const purchase=await read()
        assert.equal(purchase.week,start.week)
        const purchased=await step()
        assert.equal(purchased.week,start.week+1)
        await page.click('#services')
        const observed=new Set()
        for(let i=0;i<7;i++){
          await page.selectOption('#group',String(i))
          const buttons=await page.locator('[data-task]').evaluateAll(items=>items.map(x=>x.dataset.task))
          for(const op of buttons){
            assert(!observed.has(op),'Duplicate service '+op)
            observed.add(op)
            if(await page.isDisabled('#do'+op)){
              assert(['BankTransfer','TakeLoan','RepayLoan'].includes(op)&&purchased.holdings.company==null)
              continue
            }
            await page.click('#do'+op)
            const def=purchased.actions.find(x=>x.op===op)
            assert.equal(await page.locator('#choice option').count(),def.locked?0:Math.min(5,def.options.length))
            assert.equal(await page.locator('#previewCounter').count(),Number(!def.locked&&def.options.length>0))
            if(def.locked)assert.match(await page.innerText('.counterForm'),/사용할 수 없습니다/)
            const clipped=await page.evaluate(()=>[...document.querySelectorAll('main section, main button, main header')].filter(el=>
              el.scrollWidth>el.clientWidth+2 || el.scrollHeight>el.clientHeight+2).map(el=>el.id||el.className))
            assert.deepEqual(clipped,[],op+' layout')
          }
        }
        assert.deepEqual(observed,new Set(purchased.actions.map(action=>action.op)))
        await page.click('#accounts')
        assert(await page.locator('.assetRow').count()>0)
        await snapshot('accounts')
        await page.selectOption('#group','0')
        await page.click('#previewCounter')
        await page.waitForSelector('#counter')
        await press('Escape')
        await page.locator('#previewCounter:focus').waitFor()
        assert.deepEqual(await read(),purchased)
        await snapshot('services')
        await page.click('#previewCounter')
        await page.click('#counter')
        await page.locator('dialog').waitFor({state:'detached'})
        const result=await read()
        assert.equal(result.ledger.at(-1).kind,'ConsignGoods')
        assert.equal(result.week,purchased.week)
        assert.match(result.ledger.at(-1).detail,/위탁/)
        return await save()
      }
      if(mode==='company'){
        await page.click('#company')
        if(saved){
          assert.deepEqual(start,saved)
          await snapshot('company-restored')
          await page.click('#ledger')
          assert.match(await page.innerText('#stage'),/상회 설립/)
          console.log('Restored company', start.holdings.company, 'company cash',start.holdings.companyCash,'personal cash',start.balance)
          return
        }
        assert.equal(start.holdings.company,null)
        await page.fill('#cost','10 silver')
        await page.click('#previewBusiness')
        await page.waitForSelector('#business')
        await snapshot('company-preview')
        await press('Escape')
        await page.locator('#previewBusiness:focus').waitFor()
        assert.deepEqual(await read(),start)
        await page.click('#previewBusiness')
        await page.click('#business')
        await page.locator('dialog').waitFor({state:'detached'})
        const founded=await read()
        assert.notEqual(founded.holdings.company,null)
        assert.equal(founded.holdings.headquarters,start.node)
        assert.equal(founded.balance,start.balance-10)
        assert.equal(founded.week,start.week+1)
        assert.equal(founded.ledger.at(-1).kind,'FoundCompany')
        await page.click('#offers')
        await snapshot('company-offers')
        console.log('Local candidates',founded.holdings.facilities.map(f=>[f.id,f.ask]))
        return await save()
      }
      if(mode==='route'){
        if(saved){
          assert.deepEqual(start,saved)
          assert(await page.locator('#city').isDisabled())
          assert.equal(start.journey.waitLimit,null)
          assert.equal(start.settlement,null)
          const original=start.knownQuotes.find(q=>q.node===start.node)
          assert.equal(original.weeksAgo,1)
          for (const age of [2,3]){
            await page.click('#waitRoad')
            await page.waitForSelector('#wait')
            if(age===2){
              await press('Escape')
              await page.locator('#waitRoad:focus').waitFor()
              assert.deepEqual(await read(),start)
              await page.click('#waitRoad')
            }
            await page.click('#wait')
            await page.locator('dialog').waitFor({state:'detached'})
            const waited=await read()
            assert.equal(waited.ledger.at(-1).action,'wait')
            assert.equal(waited.journey.arrivalWeek,waited.week)
            assert.equal(waited.week,start.week+age-1)
            assert.equal(waited.settlement,null)
            assert.deepEqual(waited.goods,[])
            const old=waited.knownQuotes.find(q=>q.node===start.node)
            assert.equal(old.weeksAgo,age)
            assert.equal(old.seenWeek,original.seenWeek)
            assert.deepEqual(old.prices,original.prices)
          }
          await snapshot('waited')
          const arrived=await step()
          assert.equal(typeof arrived.settlement.nodeKey,'string')
          assert.equal(arrived.journey.waitLimit,'not_travelling')
          assert.equal(arrived.node,start.journey.destination)
          assert.equal(arrived.journey.active,false)
          assert.equal(arrived.ledger.at(-1).events.some(e=>e.kind==='arrival'),true)
          await page.click('#ledger')
          assert.match(await page.innerText('#stage'),/도착/)
          await snapshot('arrived')
          console.log('Resumed travel to',arrived.city,'week',arrived.week,'cash',arrived.balance)
          return
        }
        const route=start.atlas.routes.find(r=>r.from===start.node)
        await page.focus('#site'+route.to)
        await page.click('#site'+route.to)
        await page.check('#guards')
        await page.check('#insurance')
        await page.click('#depart')
        await page.waitForSelector('#travel')
        assert.match(await page.innerText('dialog'),/통행증/)
        assert.doesNotMatch(await page.innerText('dialog'),/조우 확률|undefined|NaN/)
        await snapshot('fare')
        await press('Escape')
        await page.locator('#depart:focus').waitFor()
        assert.deepEqual(await read(),start)
        await page.click('#depart')
        await page.click('#travel')
        await page.waitForSelector('#continueTrip')
        const underway=await read()
        assert(underway.journey.active)
        assert.equal(underway.journey.destination,route.to)
        const trip=underway.ledger.at(-1)
        assert.equal(trip.guards,true)
        assert.equal(trip.insurance,true)
        assert.equal(trip.departureCost,trip.events[0].departureCost)
        console.log('Travel',JSON.stringify(trip))
        await snapshot('on-road')
        return await save()
      }
      if(mode==='contract'){
        if(saved){
          assert.deepEqual(start,saved)
          await page.click('#board')
          assert.match(await page.innerText('#stage'),/진행 중인 계약/)
          assert.equal(await page.locator('#previewTake').count(),0)
          await snapshot('contract')
          if(start.board.lot.deadline<start.week){
            assert.match(await page.innerText('#stage'),/기한 경과/)
            const expired=await step()
            assert.equal(expired.board.lot,null)
            assert.equal(expired.ledger.at(-1).closedLot,start.board.lot.id)
            console.log('Closed overdue lot',expired.week,expired.balance)
          }
          console.log('Resumed contract',JSON.stringify(start.board.lot),'cash',start.balance)
          return
        }
        let current=start
        for(let i=0;!current.board.requests.length && i<4;i++) current=await step()
        assert(current.board.requests.length,'No nearby requests')
        await page.click('#board')
        await page.waitForSelector('#previewTake')
        await snapshot('requests')
        // The page lists reachable requests first. Take the board's first one, late or not.
        const wanted=current.board.requests[0].id
        while(!await page.locator('#rq'+wanted).count()) await page.click('#boardNext')
        await page.click('#rq'+wanted)
        assert(await page.locator('[data-request]').count()<=6)
        await page.fill('#qty','9999999999999999999')
        await page.click('#previewTake')
        await page.locator('#qty:focus').waitFor()
        assert.deepEqual(await read(),current)
        await page.fill('#qty','1')
        await page.click('#previewTake')
        await page.waitForSelector('#take')
        await snapshot('terms')
        await press('Escape')
        await page.locator('#previewTake:focus').waitFor()
        assert.deepEqual(await read(),current)
        await page.click('#previewTake')
        await page.click('#take')
        await page.locator('dialog').waitFor({state:'detached'})
        const contracted=await read()
        const lot=contracted.board.lot
        assert.equal(lot.id,wanted)
        assert.equal(lot.qty,'1')
        assert.equal(contracted.balance,current.balance-Number(lot.bond))
        return await save()
      }
      if(saved){
        assert.deepEqual(start,saved)
        await page.click('#ledger')
        const rows=page.locator('tbody tr')
        assert.equal(await rows.count(),saved.ledger.length)
        for (const [i,row] of [...saved.ledger].reverse().entries()){
          const cells=await rows.nth(i).locator('td').allTextContents()
          assert.equal(cells[2],row.side==='sell'?'매도':'매입')
          assert.deepEqual(cells.slice(4,6).map(Number),[row.requested,row.qty])
          const price=row.price==null?row.fills.map(f=>f.qty.toLocaleString('ko-KR')+'개 × '+money(f.price,false)).join(' · '):money(row.price,false)
          const fee=row.tax==null?money(row.fee,false)+' (세금 포함)':money(BigInt(row.fee)-BigInt(row.tax),false)
          assert.deepEqual(cells.slice(6,11),[price,fee,row.tax==null?'—':money(row.tax,false),money(row.total,false),cash(row.balance,false)])
          assert.equal(Number(cells[11].replaceAll(',','')),row.holding)
          assert.equal(cells[12],'#'+row.receipt)
        }
        await snapshot('ledger')
        const row=start.ledger[0]
        const receipt=id=>page.evaluate(receipt=>window.gamePort.rpc('receipt',{receipt}),id)
        assert.equal((await receipt(row.receipt)).status,'open')
        await page.click('#undoBuy'+row.receipt)
        await page.waitForSelector('#cancelPurchase')
        assert.equal(await page.innerText('#cancel'),'돌아가기')
        await page.click('#cancel')
        await page.locator('#undoBuy'+row.receipt+':focus').waitFor()
        assert.deepEqual(await read(),start)
        await page.click('#undoBuy'+row.receipt)
        await page.waitForSelector('#cancelPurchase')
        await snapshot('cancel-purchase')
        await page.click('#cancelPurchase')
        await page.locator('#notice').filter({hasText:'매입을 취소했습니다'}).waitFor()
        const refunded=await read()
        assert.equal(refunded.week,start.week)
        assert.equal(refunded.balance,start.balance+row.total)
        assert.equal(refunded.goods.find(g=>g.good===row.good).holding,row.holding-row.qty)
        assert.equal((await receipt(row.receipt)).status,'cancelled')
        assert.equal(await page.locator('#undoBuy'+row.receipt).count(),0)
        await snapshot('refunded')
        await page.click('#back')
        await page.click('#city')
        await page.click('#market')
        await page.click('#item'+row.good)
        await page.click('#preview')
        await page.click('#buy')
        await page.locator('#notice').filter({hasText:'사서 -'}).waitFor()
        const again=await read()
        assert.equal(again.balance,start.balance)
        assert.equal(again.week,start.week)
        const next=again.ledger.at(-1).receipt
        assert.notEqual(next,row.receipt)
        const closed=await step()
        assert.equal(closed.week,start.week+1)
        assert.equal((await receipt(next)).status,'closed')
        await page.click('#city')
        await page.click('#market')
        await page.click('#sellMode')
        await page.locator('#tradeBoard').filter({hasText:'현지 매입 수요'}).waitFor()
        assert(await page.isDisabled('#preview'))
        assert.deepEqual(await read(),closed)
        assert.doesNotMatch(await page.innerText('#notice'),/미리보기/)
        await snapshot('no-bid')
        console.log('Restored purchase, cancelled, bought again, advanced and checked no bid',start.week,start.balance,refunded.balance,closed.week)
        return
      }
      assert.equal(start.ledger.length,0)
      assert.equal(await page.locator('#chart [data-node]').count(),28)
      assert.equal(await page.locator('#routeBook').count(),0)
      await checkWorldLayers(page,start.atlas)
      assert(await page.locator('#chart .site.port').count()>=2)
      await snapshot('world')
      await page.click('#smaller')
      await checkWorldLayers(page)
      await page.click('#locate')
      await page.click('#larger')
      await page.click('#locate')
      const target=start.atlas.nodes.find(n=>n.continent!==start.atlas.nodes.find(p=>p.id===start.node).continent)
      await page.focus('#site'+target.id)
      await page.click('#site'+target.id)
      await page.locator('#closeRoute:focus').waitFor()
      assert.match(await page.innerText('#routeBook'),/바다 · 4주/)
      assert.equal(await page.locator('#chart polyline.chosen.road3').count(),0)
      assert.equal(await page.locator('.mapKey .missingKey').innerText(),'타일 경로 미공개')
      assert(await page.locator('#routeBook .legs img[src$="boat.png"]').count()>0)
      await snapshot('route')
      await press('Escape')
      await page.waitForSelector('#siteSearch')
      assert.equal(await page.evaluate(()=>document.activeElement.id),'site'+target.id)
      await page.click('#locate')
      await page.locator('#site'+start.node+':focus').waitFor()
      await press('Enter')
      await page.locator('#market:focus').waitFor()
      await snapshot('city')
      await press('Enter')
      await page.locator('#tradeBoard').filter({hasText:'매입 한도'}).waitFor()
      assert.deepEqual(await read(),start)
      await page.click('#sellMode')
      assert.equal(await page.locator('#preview').count(),0)
      await page.click('#buyMode')
      const size=Math.max(5,Math.min(9,Math.round(10*await page.evaluate(()=>Math.min(innerWidth/1600,innerHeight/900)))-3))
      assert.equal(await page.locator('[data-good]').count(),Math.min(size,start.goods.filter(g=>Number(g.stock)).length))
      await page.uncheck('#inStock')
      assert.equal(await page.locator('[data-good]').count(),Math.min(size,start.goods.length))
      await snapshot('market')
      const index=start.goods.findIndex(g=>g.stock>0 && g.price<=start.balance)
      assert(index>=0)
      const good=start.goods[index]
      for(let i=0;i<Math.floor(index/size);i++) await page.click('#next')
      await page.click('#item'+good.good)
      await page.locator('#preview:enabled').waitFor()
      assert.match(await page.innerText('#tradeBoard'),/매입 한도 [1-9]/)
      const terms=await page.evaluate(good=>window.gamePort.rpc('tradeBoard',{good}),good.good)
      await page.click('#fillLimit')
      assert.equal(await page.inputValue('#qty'),String(terms.buyMax))
      assert(await page.isVisible('#qty:focus'))
      assert.deepEqual(await read(),start)
      await snapshot('buy-limit')
      await page.fill('#qty','1')
      await press('Enter')
      await page.waitForSelector('#buy')
      await press('Escape')
      await page.locator('#preview:focus').waitFor()
      assert.deepEqual(await read(),start)
      await press('Enter')
      await page.waitForSelector('#buy')
      await snapshot('quote')
      await page.click('#buy')
      await page.locator('#notice').filter({hasText:'사서 -'}).waitFor()
      const result=await read()
      assert.equal(result.ledger.length,1)
      const row=result.ledger[0]
      assert((await page.innerText('#notice')).endsWith(row.qty+'개를 사서 '+money(-BigInt(row.total),false)))
      assert.equal(row.good,good.good)
      assert.equal(row.qty,1)
      assert.equal(row.total,row.price+row.fee)
      assert.equal(result.balance,start.balance-row.total)
      assert.equal(result.week,start.week)
      assert.equal(result.goods.find(g=>g.good===row.good).holding,good.holding+1)
      await snapshot('result')
      await page.click('#sellMode')
      assert.equal(await page.locator('[data-good]').count(),1)
      const review=page.locator('#tradeBoard #receiptRow'+row.receipt)
      await review.waitFor({timeout:30000})
      assert.equal(await page.locator('#receiptRow'+row.receipt).count(),1)
      assert.equal(await review.innerText(),'취소 조건 보기')
      assert(await page.isDisabled('#preview'))
      assert.equal(await page.locator('#sell').count(),0)
      await review.click()
      await page.waitForSelector('#cancelPurchase')
      await press('Escape')
      await page.locator('#receiptRow'+row.receipt+':focus').waitFor()
      assert.deepEqual(await read(),result)
      await snapshot('cancel-instead')
      const board=await page.evaluate(good=>window.gamePort.rpc('tradeBoard',{good}),row.good)
      assert.equal(board.weekOpen,true)
      assert.deepEqual(board.cancellable,[{receipt:row.receipt,units:1,refund:row.total}])
      await page.click('#save')
      await page.locator('#notice').filter({hasText:'저장했습니다'}).waitFor()
      assert(fs.existsSync(path.join(profile,mode,'plan4-v1','free-p4-v2.slot')))
      return result
    } catch(error){
      console.error((await page.locator('body').innerText({timeout:3000})).slice(-400))
      await page.screenshot({path:path.join(__dirname,'title-error.png')})
      throw error
    }
  } finally {
    if(browser) await browser.close()
    if(proc.exitCode===null && proc.signalCode===null){
      const closed=new Promise(resolve=>proc.once('exit',resolve))
      proc.kill()
      await closed
    }
  }
}
async function check(){
  const modes=process.env.FES_ENCOUNTERS==='1'?['encounters']:process.argv.slice(3)
  for(const mode of modes.length?modes:['opening','trade','route','contract','company','services','overview','chapter','safety']){
    if(path.basename(path.dirname(exe))==='release' && mode!=='installed')throw Error('Release checks must use installed mode')
    const saved=await run(null,mode)
    if(!['installed','world','species','opening'].includes(mode))await run(saved,mode)
  }
}
let completed=false
process.on('beforeExit',()=>{if(!completed && !process.exitCode){console.error('Smoke run ended before completion');process.exitCode=1}})
check().then(()=>{completed=true;console.log('Native smoke PASS')}).catch(e=>{console.error(e);process.exitCode=1})

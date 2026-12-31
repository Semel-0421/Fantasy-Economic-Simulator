const assert = require('node:assert/strict')
const path = require('node:path')
const fs = require('node:fs')
const {chromium} = require('playwright-core')

async function test(){
  const browser = await chromium.launch(process.env.V44_CHROMIUM ? {executablePath:process.env.V44_CHROMIUM} : {channel:'msedge'})
  try {
    const page = await browser.newPage({viewport:{width:1280,height:720},offline:true})
    page.setDefaultTimeout(15000)
    page.on('pageerror',error=>{throw error})
    const shell = fs.readFileSync(path.join(__dirname,'../index.html'),'utf8')
    await page.setContent(shell.slice(shell.indexOf('<main>'),shell.indexOf('</main>')+7))
    for (const [,file] of shell.matchAll(/href="([\w.-]+\.css)"/g))
      await page.addStyleTag({path:path.join(__dirname,'..',file)})
    for(const file of ['desk.css','atlas7.css','story.css','insights.css','research.css','community.css','preferences.css','stalls.css'])await page.addStyleTag({path:path.join(__dirname,file)})
    await page.evaluate(()=>document.fonts.ready)
    const drawn=new Set()
    const checkLayout = async()=>{
      for(const text of await page.evaluate(()=>{
        const walk=document.createTreeWalker(document.querySelector('main'),NodeFilter.SHOW_TEXT),out=[]
        while(walk.nextNode()) out.push(walk.currentNode.data)
        return out
      })) if(/[가-힣]/.test(text)) drawn.add(text)
      const clipped = await page.evaluate(()=>[...document.querySelectorAll('main button,main input,main section,main dialog')].filter(el=>{
        const box = el.getBoundingClientRect()
        const strip=el.matches('.frontage [data-facility]') && getComputedStyle(el.parentElement).overflowX==='auto'
        const bounds=strip?el.parentElement.getBoundingClientRect():box
        return box.top<0 || bounds.left<0 || box.bottom>innerHeight || bounds.right>innerWidth ||
          el.scrollWidth>el.clientWidth+1 || el.scrollHeight>el.clientHeight+1
      }).map(el=>[el.id||el.className,el.scrollHeight,el.clientHeight,el.scrollWidth,el.clientWidth]))
      assert.deepEqual(clipped,[])
    }
    const boards=['tradeBoard','tradeBoard-limited'].map(name=>require('./fixtures/'+name+'.json').value)
    await page.evaluate(boards=>{
      window.boards=boards
      const goods = Array.from({length:6},(_,good)=>({good,name:'상품 '+good,price:10,stock:5,holding:0}))
      const atlas={nodes:[{id:0,name:'수도',kind:'city',x:10,y:35},{id:1,name:'항구',kind:'village',x:25,y:20}],
        routes:[{from:0,to:1,turns:2,terrain:0}],localListings:[]}
      const requests=goods.map(g=>({...g,id:g.good,node:1,city:'항구',open:'3',deadline:5,turnsAway:1,reward:'11',minGrade:0,posterKind:1}))
      window.mapFixture=atlas
      const view = {node:0,atlas,board:{requests,lot:null},journey:{active:false,wallets:[100],localContinent:0},week:1,balance:100,city:'수도',goods,ledger:[]}
      view.holdings={company:null,companyCash:null,uses:['mill'],cart:[{good:1,name:'곡물',qty:'4'}],
        facilities:goods.map(g=>({id:g.good,node:0,key:'mill',level:1,owned:true,cash:'10',mode:0,requests:true,stock:[{good:2,name:'목재',qty:'3'}]}))}
      view.holdings.facilities.push({id:6,node:0,key:'mill',level:1,owned:false,claim:true,claimThrough:27,ask:null,stock:[{good:1,name:'곡물',qty:'3'}]},
        {id:7,node:0,key:'mill',level:2,owned:false,ask:'9007199254740993'})
      view.insights={reports:[],news:[],economy:[],history:[],routes:[]}
      view.actions=['ConsignGoods','WithdrawConsignment','JoinGuild','MoveGuildHallCargo'].map((op,i)=>({
        op,title:'업무 '+i,note:'수레 보유량을 확인하세요.',options:i?[]:goods.map(g=>({label:g.name})),
        input:{key:'quantity',label:'수량',min:1}}))
      view.knownQuotes=[{node:1,currency:0,weeksAgo:3,prices:[{good:1,price:149}]}]
      view.settlement={nodeKey:'capital',market:true,places:[{kind:'market',key:'market',actions:[]}]}
      view.accounts=[['예금','국가 1','9007199254740993']]
      window.testView=view
      window.orders = []
      window.gamePort = {connect:async()=>true, rpc:async(op,payload)=>{
        if(op==='freeEras')return [1,2,3,4]
        if(['start','startLarge','loadLarge'].includes(op))window.startArgs={op,payload:payload??{}}
        if(op==='geography')return {nodes:[{id:0,parent:-1,level:0,name:'알더미어',continent:0,key:'k0n0r0c0',specialties:[]},
          {id:1,parent:-1,continent:0,key:'k0n1r0c0',specialties:['비단']}],baseFees:[3,3],goods:[]}
        if(op==='mapRoutes')return [0,1,2].map(()=>({edges:[0],cost:'8'}))
        if(op==='readLarge') return !!window.largeSave
        if(op==='startLarge') return {...view,large:true,settlement:{nodeKey:'k0n0r0c0'},
          atlas:{...atlas,nodes:[atlas.nodes[0],{...atlas.nodes[1],name:'여울',internationalBank:true}],routes:[{from:0,to:1,terrain:3,turns:2},{from:1,to:0,terrain:3,turns:2}]}}
        if(op==='save') return window.largeSave={...view,large:true}
        if(op==='loadLarge') return window.largeSave
        if(op==='readSlot'||op==='readStory') return !!window.oldSlots
        if(op==='load'||op==='storyResume') throw Error('이전 버전의 저장 기록은 열 수 없습니다. 파일은 그대로 보관됩니다.')
        if(op==='start'){
          await new Promise(resolve=>setTimeout(resolve,600))
          return view
        }
        if(op==='receipt'){
          if(window.missingReceipt)return null
          const buy=payload.receipt===17
          return {id:payload.receipt,good:5,week:buy?2:3,side:buy?'buy':'sell',
            status:buy?(window.receiptClosed?'closed':'open'):'closed',requested:2,filled:2,
          fills:[{units:2,unitPrice:10,currency:0}],gross:'20',buyerCosts:buy?'1':'0',
          wallet:buy?[{currency:0,amount:'-21'},{currency:1,amount:'3'}]:[],basis:buy?{amount:'21',currency:0}:null,
            sellerCharges:buy?'0':'1',tax:buy?'0':'3',net:buy?'-21':'16',deposit:'0'}
        }
        if(op==='tradeBoard'){
          window.lastBoard=payload
          return {...boards[window.limited?1:0],good:payload.good,cancellable:[{receipt:17,units:2,refund:'21'}]}
        }
        if(op==='previewCounter'){
          window.draft=payload
          return {title:'위탁',target:'상품 5',value:payload.value,field:'수량',before:'100'}
        }
        if(op==='research')return {
      company:3,cash:'40000000',currency:0,country:'Aurelia',nation:0,turn:40,weeks:52,pay:'20000',points:'150',royalty:25,upkeep:'1450',
      trades:['tools','animal'],terms:[1,2,4,8].map(years=>({years,extra:years*10})),
      techs:[
        {tech:0,trade:0,era:2,finished:-1,open:true,before:[],points:'32000',of:'80000',worth_a_year:'512040',givers:[['State','19500'],[{Group:3},'12500']],opens:['mill']},
        {tech:1,trade:1,era:2,finished:22,open:false,before:[0],points:'25000',of:'25000',worth_a_year:'40',givers:[],opens:['bakery'],right:{holder:{Group:3},until:312,kept:true}},
        {tech:2,trade:0,era:3,finished:-1,open:false,before:[0,1],points:'0',of:'50000',worth_a_year:'20000',givers:[],opens:['mill']}
      ],
      offers:[{nation:1,country:'Borealis',tech:2,holder:'State',until:415,free:false,cost:'47000'}],
      levels:[{trade:0,permille:26,best:57,limit:100},{trade:1,permille:0,best:12,limit:35}],
      houses:[{slot:0,level:2,aim:null},{slot:1,level:1,aim:{Quality:0},paid_weeks:16,years:2,given:'2400',unpaid:0}]
    }
        if(op==='previewBusiness'){
          window.draft=payload
          if(['FoundResearchHouse','RaiseResearchHouse','StartResearch','StopResearch','SellRight','BuyUse'].includes(payload.kind))
            return {...payload,companyFunds:true,cost:'47000',before:'40000000',balance:'39953000'}
          if(payload.kind==='ChangeMethod')return {...payload,cost:'4020',before:'5000',balance:'980',nextChangeWeek:157}
          return {...payload,cost:'0',balance:'100'}
        }
        if(op==='previewTravel'){
          const trip={to:1,arrivalWeek:3,baseWeeks:1,weeks:2,fee:3,passage:0,guards:2,insurance:1,feeCurrency:0,toll:2,tollCurrency:window.blockTrip?1:0,affordable:!window.blockTrip,refusal:window.blockTrip?{code:'no_funds',args:{},text:'Not enough coins for the trip.'}:null}
          return window.twoWays?{choices:[{...trip,way:'land'},{...trip,way:'water',passage:41}]}:trip
        }
        if(op==='previewTake') return {...requests[payload.request],qty:payload.qty,bond:'2'}
        const {good,qty} = payload
        const selling=payload.side==='sell'
        const row = selling ? {side:'sell',good,qty,name:goods[good].name,price:null,fills:[{qty:1,price:8},{qty:1,price:9}],fee:1,total:16,balance:95,holding:0,week:3} : {good,qty,name:goods[good].name,price:10,fee:1,total:21,balance:79,holding:2,week:2}
        if(op==='preview'){window.lastQuote=payload;return row}
        if(op==='buy' || op==='sell'){
          window.orders.push(payload)
          goods[good].holding=row.holding
          row.side=selling?'sell':'buy'
          row.receipt=selling?18:17
          row.from=0
          row.orderWeek=1
          row.tax=selling?'3':'0'
          row.fee=selling?'4':'1'
          view.ledger.push(row)
          return {...view,week:row.week,balance:row.balance}
        }
        throw Error(op)
      }}
    },boards)
    for(const file of ['money.js','portraits.js','preferences.js','story.js','insights.js','banking.js','counter-audit.js','counter.js','settlements.js','listing.js','places.js','neighbours.js','shop-talk.js','stalls.js']) await page.addScriptTag({path:path.join(__dirname,file)})
    await page.addScriptTag({path:path.join(__dirname,'company.js')})
    await page.addScriptTag({path:path.join(__dirname,'research.js')})
    await page.addScriptTag({path:path.join(__dirname,'community.js')})
    await page.addScriptTag({path:path.join(__dirname,'journey.js')})
    await page.addScriptTag({path:path.join(__dirname,'atlas.js')})
    await page.addScriptTag({path:path.join(__dirname,'moments.js')})
    await page.addScriptTag({path:path.join(__dirname,'world-people.js')})
    // Completion is an engine turn. Both tabs show the same earliest week as the map.
    assert.deepEqual(await page.evaluate(()=>{
      const stage=document.createElement('div'),byId=id=>stage.querySelector('#'+id)
      const territory={land:new Map([[0,{id:0,nation:0,places:[],tiles:[1]}]]),realms:new Map([[0,1]])}
      const works=[{granted_by:[0],tiles:[1],holder:{House:0},condition:1000,finished:false,finished_by:3}]
      const atlas={districts:{territory,tiles:{land:{works}}},area:()=>'수도',workName:()=>'도로'}
      const book=createCommunity({stage,byId,atlas,number:String})
      book.open({works:{sites:[]},nations:[],houses:[{node:0,investing:null,ruling:null,reliefStep:0,work:{finishedBy:3}}]},0)
      book.render()
      const status=stage.querySelector('tbody td:nth-child(3)').textContent
      byId('register-houses').click()
      return [status,stage.querySelector('tbody td').textContent,stage.querySelector('tbody td:last-child').textContent]
    }),['4주차 이후','— / —','도로 · 공사 중 · 4주차 이후'])
    // Reuse one stage and identical town names across maps, including a port without a sea route.
    assert.deepEqual(await page.evaluate(async()=>{
      const stage=document.getElementById('stage')
      stage.parentElement.id='desk'
      const atlas=createAtlas({stage,safe:String,button:()=>'',icon:()=>'',goodsIcon:()=>'',label:()=>''})
      async function visit(key,terrain,{port=false,sea=port,specialties=[],large=false,river=false,tile=1,kind=terrain===5?'city':'village'}={}){
        const nodes=[{id:0,name:'Home',kind,key,port,specialties,terrain:'forest'}]
        const routes=sea?[{from:1,to:0,terrain:3}]:[]
        const view={node:0,city:'Home',large,journey:{active:false,place:{tile}},atlas:{nodes,routes,localListings:[]}}
        const map_tiles={node:[-1,0],terrain:[terrain,terrain],river:[false,river]}
        await atlas.prepare(view,{rpc:async()=>({nodes,map_tiles})})
        stage.dataset.view='city'
        atlas.city(view)
        const image=()=>getComputedStyle(stage).backgroundImage
        const scene=image().match(/([\w-]+\.(?:png|webp))/)?.[1]
        const arrival=document.createElement('div')
        arrival.id='arrival'
        stage.parentElement.append(arrival)
        atlas.scenery(view,arrival)
        const backdrop=getComputedStyle(arrival).backgroundImage
        if(!backdrop.includes(scene) || backdrop.match(/url\(/g)?.length!==1)throw Error('Arrival must show only '+scene)
        arrival.remove()
        if(scene==='k0n0r0-v2-river-timber.webp'){
          // Company and town desks can open without entering the town screen first.
          stage.style.removeProperty('--square')
          stage.innerHTML='<div class="workFront"></div>'
          stage.dataset.view='company'
          atlas.scenery(view)
          if(!image().includes(scene))throw Error('Missing workshop surroundings')
          stage.dataset.view='services'
          stage.dataset.department='town'
          if(!image().includes(scene))throw Error('Missing survey surroundings')
        }
        stage.dataset.view='services'
        stage.dataset.department='bank'
        stage.innerHTML='<div class="workFront"></div>'
        const outside=()=>getComputedStyle(stage.firstElementChild,'::before').backgroundImage
        if(!outside().includes(scene))throw Error('Missing office landscape for '+scene)
        stage.firstElementChild.innerHTML='<img class="tradeSign" alt="">'
        if(outside()!=='none')throw Error('An office window hides the workbench')
        stage.dataset.view='market'
        stage.innerHTML='<div class="shopFront" style="--interior:url(art/shop.png)"></div>'
        const front=stage.firstElementChild
        for(const background of [image(),getComputedStyle(front).backgroundImage]){
          if(background.match(/url\(/g)?.length!==1)throw Error('Keep just the shop interior in '+scene)
        }
        if(getComputedStyle(front,'::before').content!=='none')throw Error('Unexpected sample shelf in '+scene)
        return scene
      }
      const paths=window.files
      const grove='assets/scenes/regions/k0n0r0-v2-river-timber.webp'
      window.files={[grove]:grove}
      const groveSite={large:true,river:true,specialties:['timber']}
      const results=[
        await visit('aur_n1_r1_v9',0,{specialties:['produce','luneth']}),
        await visit('aur_n1_r2_v9',1,{specialties:['livestock','varn']}),
        await visit('aur_n1_r2_c2',5),await visit('aur_n1_r2_c1',5,{port:true}),
        await visit('bor_n1_r1_c2',5,{port:true}),await visit('bor_n1_r1_c2',5,{port:true,sea:false}),
        await visit('aur_n1_r2_c1_v1',2,{specialties:['fish','argen']}),
        await visit('aur_n1_r2_c1_v2',2,{specialties:['fish']}),
        await visit('aur_n1_r2_c1_v1',2,{specialties:['argen_plate']}),
        await visit('aur_n1_r1_v9',0),await visit('aur_n1_r2_v9',1),
        await visit('aur_n1_r1_v9',2,{specialties:['luneth']}),
        await visit('aur_n1_r2_c2',5,{large:true}),await visit('k0n0r0c0v4',0),
        await visit('aur_n1_r1_c1_v2',3,{specialties:['stone','solith']}),
        await visit('bor_n1_r2_c1_v1',4,{specialties:['ore','solith']}),
        await visit('aur_n1_r1_c1_v2',4,{specialties:['solith']}),
        await visit('bor_n1_r2_c1_v1',3,{specialties:['solith']}),
        await visit('aur_n1_r1_c1_v2',3,{specialties:['solith_jewellery']}),
        await visit('bor_n1_r2_c1_v1',4,{specialties:['solith'],tile:0}),
        await visit('aur_n1_r1_c1',2,{kind:'city'}),
        await visit('bor_n1_r1_c1',2,{kind:'city'}),
        await visit('bor_n1_r2_c1',5,{port:true,sea:false}),
        await visit('bor_n1_r2_c1',5,{port:true}),
        await visit('aur_n1_r1_c1_v1',0,{specialties:['saffra']}),
        await visit('aur_n1_r1_c1_v1',0,{specialties:['saffra_spice']}),
        await visit('aur_n1_r1_c1_v1',1,{specialties:['saffra']}),
        await visit('aur_n1_r2_c2_v2',4,{specialties:['argen']}),
        await visit('bor_n1_r1_c1_v1',0,{specialties:['argen']}),
        await visit('bor_n1_r1_c2_v2',5,{kind:'village',specialties:['elowen']}),
        await visit('bor_n1_r1_c2_v2',5,{kind:'village',specialties:['elowen'],large:true}),
        await visit('k0n0r0c0v0',2,groveSite),
        await visit('k0n0r0c0v0',2,{...groveSite,large:false}),
        await visit('k0n0r0c0v0',2,{...groveSite,river:false}),
        await visit('k0n0r0c0v0',2,{...groveSite,tile:0}),
        await visit('k0n0r0c0v0',2,groveSite),
        await visit('aur_n1_r1_c1',2,{kind:'city'})
      ]
      window.files=paths
      stage.parentElement.removeAttribute('id')
      stage.replaceChildren()
      return results
    }),[
      'luneth-yard.png','varn-pasture.png','net-mending.png',
      'stone-quay.png','shaded-pier.png','town.png',
      'argen-yard.png','woodland-lane.png','forest-pixel.png',
      'meadow-pixel.png','meadow-pixel.png','forest-pixel.png',
      'coast-pixel.png','meadow-pixel.png',
      'solith-hills.png','solith-pass.png',
      'highland-pixel.png','highland-pixel.png',
      'highland-pixel.png','highland-pixel.png',
      'bread-gate.png','flatbread-oven.png',
      'tidal-lane.png','town.png',
      'saffra-beds.png','meadow-pixel.png','meadow-pixel.png',
      'argen-wedge.png','argen-slate.png',
      'elowen-cove.png','coast-pixel.png',
      'k0n0r0-v2-river-timber.webp','forest-pixel.png','forest-pixel.png',
      'forest-pixel.png','k0n0r0-v2-river-timber.webp','bread-gate.png'
    ])
    // Keep the exact suffix when today's three recommendations all bypass it.
    assert.deepEqual(await page.evaluate(async()=>{
      const a=createAtlas({})
      const v={node:0,journey:{active:false},atlas:{routes:[
        {from:0,to:1},{from:1,to:2},{from:2,to:3},{from:1,to:3}]}}
      a.select(3,[{edges:[0,1,2]}],{guards:true})
      a.pin(v)
      const port={rpc:async(op,p)=>{
        if(op!=='mapRoutes'||!p.guards||p.stops.join()!=='1,2,3')throw Error('route')
        return [{edges:[3]},{edges:[3]},{edges:[3]},{edges:[1,2],cost:'9',nextCost:'4'}]
      }}
      v.journey={active:true,destination:1}
      await a.follow(v,port,false)
      const saved=structuredClone(a.itinerary())
      a.clearTrip()
      await a.follow({...v,itinerary:saved},port,true)
      const restored=a.firstLeg(v)
      v.journey.active=false
      v.node=1
      const notice=await a.follow(v,port,false)
      const first=a.firstLeg(v)
      a.choose(0)
      const alternative=a.firstLeg(v)
      a.resume(v)
      const original=a.firstLeg(v)
      a.choose(0)
      a.pin(v)
      v.node=3
      const end=await a.follow(v,port,false)
      return [saved.stops,restored,notice,first,alternative,original,end,a.itinerary()]
    }),[[0,1,2,3],1,'경유지 도착',2,3,2,'최종 목적지에 도착했습니다.',null])
    await page.addScriptTag({path:path.join(__dirname,'desk.js')})
    await page.keyboard.press('Shift')
    assert.deepEqual(await page.locator('#startEra option').evaluateAll(options=>options.map(x=>x.value)),['1','2','3','4'])
    assert.equal(await page.inputValue('#startEra'),'1')
    await checkLayout()
    for(const [width,height] of [[1600,900],[1920,1080],[1366,768],[1280,720]]){
      await page.setViewportSize({width,height})
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))))
      await checkLayout()
    }
    await page.keyboard.press('F3')
    await page.waitForSelector('#guideNext',{timeout:2500})
    await checkLayout()
    for(let i=0;i<4;i++){
      await page.click('#guideNext')
      await checkLayout()
    }
    assert(await page.isDisabled('#guideNext'))
    await page.keyboard.press('Escape')
    await page.click('#stories')
    assert.equal(await page.locator('[data-story]').count(),3)
    assert.equal(await page.locator('#startEra').count(),0)
    assert(await page.isVisible('#storyResume'))
    assert(await page.isDisabled('#storyResume'))
    await page.evaluate(()=>{window.oldSlots=true})
    await page.click('#storyBack')
    for(const id of ['load','storyResume']){
      if(id==='storyResume') await page.click('#stories')
      await page.click('#'+id)
      await page.locator('#notice').filter({hasText:'이전 버전'}).waitFor()
      assert(await page.isVisible('#'+id+':focus'))
      await checkLayout()
    }
    await page.evaluate(()=>{window.oldSlots=false})
    await page.click('#storyBack')
    assert(await page.isDisabled('#loadLarge'))
    await page.focus('#startEra')
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('ArrowDown')
    await page.click('#startLarge')
    await page.fill('#filter-sites','국제은행')
    assert.deepEqual(await page.evaluate(()=>window.startArgs),{op:'startLarge',payload:{startEra:3}})
    assert.equal(await page.locator('#siteResults button').count(),1)
    await page.fill('#filter-products','비단')
    await page.fill('#filter-people','메이브')
    assert.equal(await page.locator('#siteResults button').count(),1)
    await page.fill('#filter-people','존재하지않는인물')
    assert.equal(await page.locator('#siteResults button').count(),0)
    await page.click('#clearFilters')
    await page.fill('#siteSearch','국제은행')
    assert.equal(await page.locator('#siteResults button').count(),1)
    await page.fill('#siteSearch','항구')
    await page.click('#siteResults [data-node="1"]')
    assert.equal(await page.locator('[data-plan]').count(),1)
    assert.match(await page.innerText('#plan0'),/최소 구간 · 최단 시간 · 최저 비용/)
    await page.click('#plan0')
    assert.equal(await page.getAttribute('#plan0','aria-pressed'),'true')
    await page.click('#pinRoute')
    await page.click('#closeRoute')
    await page.click('#resumeRoute')
    assert.match(await page.innerText('.nextStop'),/다음 구간/)
    await page.click('#reprice')
    await page.click('#depart')
    assert.match(await page.innerText('dialog'),/알더미어/)
    await page.click('#cancel')
    await page.click('#city')
    await page.click('#locals')
    assert(await page.isVisible('[data-resident="001"]'))
    await page.click('#cancel')
    await page.click('#save')
    await page.click('#home')
    await page.click('#confirmedHome')
    assert(await page.isDisabled('#load'))
    await page.selectOption('#startEra','2')
    await page.click('#loadLarge')
    await page.waitForSelector('#siteSearch')
    assert.deepEqual(await page.evaluate(()=>window.startArgs),{op:'loadLarge',payload:{}})
    await page.click('#home')
    await page.click('#confirmedHome')
    await page.selectOption('#startEra','4')
    await page.press('#start','Enter')
    await page.waitForSelector('#loading')
    assert.match(await page.locator('#loading').evaluate(el=>getComputedStyle(el).backgroundImage),/cart-pixel\.png/)
    assert.equal(await page.locator('#loading img').count(),0,'the painted harbor already has a wagon')
    assert.deepEqual(await page.evaluate(()=>window.startArgs),{op:'start',payload:{startEra:4}})
    await page.waitForSelector('#loading',{state:'detached'})
    assert(await page.evaluate(()=>!document.querySelector('#desk').inert && !document.querySelector('#desk.waiting')))
    assert.match(await page.innerText('header'),/수도/)
    await page.waitForSelector('#city')
    await page.evaluate(()=>{for(let i=2;i<=102;i++)window.mapFixture.nodes.push({id:i,name:'마을'+i,kind:'village'})})
    await page.click('#locate')
    const search=page.locator('#siteSearch')
    await search.focus()
    await search.dispatchEvent('compositionstart')
    await search.evaluate(el=>{
      el.value='항구'.normalize('NFD')
      el.dispatchEvent(new InputEvent('input',{bubbles:true,isComposing:true}))
    })
    await search.dispatchEvent('keydown',{key:'Enter',isComposing:true})
    assert.equal(await page.locator('#routeBook').count(),0)
    await search.dispatchEvent('compositionend')
    assert.equal(await page.locator('#siteResults button').count(),1)
    await page.click('#toggleIndex')
    await search.press('ArrowDown')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'result1')
    await page.click('#toggleIndex')
    await search.press('Enter')
    assert(await page.isVisible('#routeBook'),await page.evaluate(()=>[document.activeElement.id,document.querySelector('#siteResults')?.innerText,document.querySelector('#stage').innerText.slice(-150)].join(' / ')))
    await page.keyboard.press('Escape')
    assert(await search.isVisible())
    assert.equal(await page.evaluate(()=>document.activeElement.id),'result1')
    await page.evaluate(()=>{
      window.mapFixture.nodes.splice(2)
      window.testView.journey.place={tile:0}
      window.testView.journey.roadCargo=[{good:1,name:'Salt & <Tea>',quantity:2}]
    })
    await page.click('#locate')
    assert.equal(await page.textContent('#roadCargo option'),'Salt & <Tea> · 2개')
    await page.click('#discardRoad')
    assert.match(await page.textContent('dialog'),/Salt & <Tea> 1개/)
    await page.click('#cancel')
    await page.evaluate(()=>{
      delete window.testView.journey.place
      delete window.testView.journey.roadCargo
    })
    await page.click('#locate')
    if(process.env.V44_REPORT_FIXTURE){
      const sample=JSON.parse(fs.readFileSync(process.env.V44_REPORT_FIXTURE,'utf8'))
      assert(sample.week>52 && sample.insights.reports.length>5 && sample.insights.news.length>5 && sample.insights.economy.length>5)
      await page.evaluate(s=>{window.testView.insights=s.insights},sample)
    }
    await page.keyboard.press('F2')
    for(let i=0;i<10;i++){
      await page.click('#reportTab'+i)
      if(process.env.V44_REPORT_FIXTURE && [5,6,7,9].includes(i)){await page.click('#reportNext');await checkLayout();await page.click('#reportPrev')}
      await checkLayout()
    }
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'insights')
    await page.click('#services')
    await page.click('#town')
    await page.waitForSelector('#place')
    await checkLayout()
    await page.evaluate(()=>{
      window.gamePort.reasonText=code=>code==='no_funds'?'사용 가능한 자금이 부족합니다.':code
      window.testView.settlement.places.push({key:'facility:7',kind:'facility',
        actions:[{action:'buyFacility',code:'no_funds'}]})
    })
    await page.click('#company')
    await page.click('#offers')
    assert.deepEqual(await page.locator('#fac7 bdi').allTextContents(),['90,071,992,547,409 골드','93 실버'])
    await checkLayout()
    assert(await page.isDisabled('#previewBusiness'),'Respect the disclosed facility lock')
    assert.match(await page.innerText('.firmDesk'),/사용 가능한 자금이 부족합니다/)
    await page.evaluate(()=>{window.testView.settlement.places.at(-1).actions[0].code=null})
    await page.click('#services')
    await page.click('#town')
    await page.selectOption('#place','1')
    await page.focus('#placeActions [data-facility="7"]')
    await page.keyboard.press('Enter')
    assert(await page.isEnabled('#previewBusiness'))
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.dataset.facility),'7','Return to the same offer in the guide')
    assert.equal(await page.inputValue('#place'),'1')
    await page.evaluate(()=>{window.testView.settlement.places.pop()})
    await page.click('#services')
    await page.click('#doMoveGuildHallCargo')
    assert.match(await page.innerText('.counterForm'),/길드에 가입/)
    await page.click('#doConsignGoods')
    await page.click('#choiceNext')
    await page.fill('#units','2')
    await page.click('#previewCounter')
    assert.deepEqual(await page.evaluate(()=>window.draft),{op:'ConsignGoods',index:5,value:'2'})
    await checkLayout()
    await page.keyboard.press('Escape')
    await page.evaluate(()=>window.testView.actions.push({
      op:'Bid',title:'경매 입찰',note:'',available:'110',input:{key:'amount',label:'입찰액',min:1},
      options:[1,2].map(facility=>({label:'시설 #'+facility,args:{facility},minimum:'100',reserve:'100',arrears:'0'}))
    }))
    await page.selectOption('#group','4')
    const rejectBid=async()=>{
      await page.fill('#units','99 실버')
      await page.click('#previewCounter')
      await page.locator('#notice').filter({hasText:'금액을 확인하세요.'}).waitFor()
      assert.equal(await page.evaluate(()=>document.activeElement.id),'units')
      assert.equal(await page.getAttribute('#units','aria-invalid'),'true')
    }
    await rejectBid()
    await page.fill('#units','9')
    assert.match(await page.innerText('#notice'),/금액/)
    await page.fill('#units','1 골드 50 실버')
    assert.equal(await page.innerText('#notice'),'')
    assert.notEqual(await page.getAttribute('#units','aria-invalid'),'true')
    assert.match(await page.innerText('#bidTotal'),/지금은 자금이 부족/)
    await rejectBid()
    await page.selectOption('#choice','1')
    assert.equal(await page.innerText('#notice'),'')
    assert.equal(await page.inputValue('#units'),'1 골드')
    await page.evaluate(()=>window.testView.actions.pop())
    await page.click('#accounts')
    assert.match(await page.innerText('#stage'),/90,071,992,547,409 골드 93 실버/)
    await page.keyboard.press('Escape')
    await page.click('#company')
    await checkLayout()
    const preview=async expected=>{
      await page.click('#previewBusiness')
      await page.waitForSelector('#business')
      assert.deepEqual(await page.evaluate(()=>window.draft),expected)
      if(expected.kind==='BuyMiningRight'){
        assert(await page.locator('dialog h3').evaluate(heading=>{
          const line=heading.firstChild, amount=line.textContent.indexOf('0 실버')
          if(amount<0)return false
          // Put the wrap point inside the unit even with the test browser's fallback font.
          heading.style.width='max-content'
          heading.style.width=(heading.offsetWidth-2)+'px'
          const range=document.createRange()
          range.setStart(line,amount)
          range.setEnd(line,amount+'0 실버'.length)
          const intact=range.getClientRects().length===1
          heading.style.width=''
          return intact
        }), 'Keep the mining fee and its unit on one line')
      }
      await checkLayout()
      await page.keyboard.press('Escape')
    }
    await page.click('#research')
    await page.waitForSelector('#researchAction')
    assert.match(await page.innerText('#study'),/32,000.*80,000/)
    assert.match(await page.innerText('#study'),/상회 #3.*12,500/)
    await page.click('[data-tech="1"]')
    assert.match(await page.innerText('#study'),/독점/)
    await page.keyboard.press('Escape')
    assert(await page.isVisible('#research:focus'))
    await page.evaluate(()=>window.english=true)
    await page.click('#research')
    await page.waitForSelector('#researchAction')
    assert.doesNotMatch((await page.innerText('#stage')).replaceAll('알더미어',''),/[가-힣]/)
    const research=async (kind,fields={})=>{
      await page.selectOption('#researchAction',kind)
      await preview({kind,...fields})
    }
    await research('FoundResearchHouse')
    await research('RaiseResearchHouse',{slot:0})
    await page.selectOption('#researchAction','StartResearch')
    await page.selectOption('#researchYears','8')
    await preview({kind:'StartResearch',slot:0,tech:0,years:8})
    await page.selectOption('#researchAim','q0')
    await preview({kind:'StartResearch',slot:0,trade:0,years:8})
    await research('StopResearch',{slot:1})
    await research('SellRight',{nation:0,tech:1})
    await research('BuyUse',{nation:1,tech:2})
    await page.evaluate(()=>window.english=false)
    await page.keyboard.press('Escape')
    assert(await page.isVisible('#research:focus'))
    await page.click('#offers')
    assert.match(await page.innerText('.firmDesk'),/고정가 매입/)
    await preview({kind:'BuyFacility',facility:7,axis:0,price:'9007199254740993'})
    await page.click('#claims')
    assert.match(await page.innerText('.firmDesk'),/27주차.*마감/)
    assert.equal(await page.locator('#direction').count(),0)
    await preview({kind:'MoveCargo',facility:6,good:1,to_warehouse:false,quantity:'1'})
    await page.evaluate(()=>window.testView.holdings.facilities[0].crops=[
      {name:'곡물@mid',growing:'9007199254740993',released:'3',target:'17'},
      {name:'곡물@high',growing:'21',released:'0',target:'0'}
    ])
    await page.click('#owned')
    const crops=page.locator('.firmDesk table')
    assert.deepEqual(await crops.locator('th').allTextContents(),['작물','재배 중','수확 입고량 / 확정량'])
    assert.deepEqual(await crops.locator('td').allTextContents(),
      ['곡물 · 중급','9,007,199,254,740,993','3 / 17','곡물 · 상급','21','0 / 0'])
    await page.selectOption('#operation','MoveCargo')
    await checkLayout()
    await page.click('#fac1')
    assert.equal(await crops.count(),0)
    await page.evaluate(()=>delete window.testView.holdings.facilities[0].crops)
    await page.click('#claims')
    // The last valid week is stored, so a right lapses in the week after it.
    for(const [rightThrough,text] of [[0,'1주차에 만료'],[1,'1주차까지 유효']]){
      await page.evaluate(rightThrough=>Object.assign(window.testView.holdings.facilities[0],{key:'solith_mine',rightThrough}),rightThrough)
      await page.click('#owned')
      assert((await page.innerText('.firmDesk')).includes('광업권 '+text),await page.innerText('.firmDesk'))
      await page.click('#claims')
    }
    await page.click('#owned')
    for(const [kind,fields] of Object.entries({
      SetFacilityControl:{mode:0},SetFacilityRequests:{on:true},BuyMiningRight:{},ExpandFacility:{},RepurposeFacility:{def_key:'mill'},
      MoveFacilityCash:{amount:'-5030'},MoveCargo:{good:1,to_warehouse:true,quantity:'1'}
    })){
      await page.selectOption('#operation',kind)
      if(kind==='MoveFacilityCash'){
        await page.selectOption('#cashFlow','out')
        await page.fill('#amount','50 골드 30 실버')
      }
      await preview({kind,facility:0,...fields})
    }
    assert.equal(await page.locator('#operation option[value=ChangeMethod]').count(),0)
    await page.evaluate(()=>{
      window.testView.holdings.facilities[1].cash='383710'
      window.testView.holdings.facilities[1].crops=[
        {name:'곡물@mid',growing:'24',released:'3',target:'17'},
        {name:'곡물@high',growing:'21',released:'0',target:'0'}
      ]
      window.testView.holdings.facilities[1].methods=[
        {era:1,running:true,gain:'800',royaltyPermille:0,cost:null,blocked:null},
        {era:2,running:false,gain:'4050',royaltyPermille:0,cost:null,blocked:{kind:'noMachines',name:'Mill gear',units:'26',missing:'17',available:'9'}},
        {era:3,running:false,gain:'-1003',royaltyPermille:25,cost:'4020',blocked:null,machines:{name:'Rune gears',units:'26'}},
        {era:4,running:false,gain:'9150',royaltyPermille:0,cost:null,blocked:{kind:'notOpen'}}
      ]
    })
    await page.click('#fac1')
    assert.match(await page.innerText('.firmDesk'),/현재 생산 방식 1시대/)
    assert(await page.locator('#fac1 span:last-child').evaluate(cell=>{
      const text=document.createRange()
      text.selectNodeContents(cell)
      return text.getBoundingClientRect().height<1.6*parseFloat(getComputedStyle(cell).fontSize)
    }),'ordinary operating balances should fit on one line')
    await page.selectOption('#operation','ChangeMethod')
    assert.deepEqual(await page.locator('#method option').evaluateAll(all=>all.map(x=>x.value)),['2','3','4'])
    const methodTerms=page.locator('#methodQuote')
    assert.equal(await crops.locator('tbody tr').count(),2)
    await page.locator('#previewBusiness').click({trial:true})
    assert(await page.locator('#method').evaluate(select=>{
      const action=document.getElementById('operation')
      return Math.abs(action.getBoundingClientRect().top-select.getBoundingClientRect().top)<1
    }),'the two production selectors must share a row')
    assert.match(await methodTerms.innerText(),/현재 방식\s+8 골드/)
    assert.match(await methodTerms.innerText(),/선택한 방식\s+-10 골드 3 실버/)
    assert.match(await methodTerms.innerText(),/2\.5%/)
    assert.match(await methodTerms.innerText(),/40 골드 20 실버/)
    assert.match(await methodTerms.innerText(),/Rune gears · 필요 26개/)
    await checkLayout()
    assert.equal(await page.inputValue('#method'),'3')
    await page.press('#method','ArrowUp')
    assert.match(await methodTerms.innerText(),/Mill gear · 필요 26개 · 부족 17개 · 현지 구매 가능 9개/)
    assert(await page.isDisabled('#previewBusiness'))
    await checkLayout()
    await page.selectOption('#method','4')
    assert(await page.isDisabled('#previewBusiness'))
    assert.match(await methodTerms.innerText(),/연구.*완료되지 않았습니다/)
    assert(await methodTerms.evaluate(box=>{
      const desk=box.closest('.firmDesk')
      return desk.scrollHeight<=desk.clientHeight+1
    }),'the reason and preview must fit alongside both crop grades')
    await page.selectOption('#method','3')
    await page.press('#previewBusiness','Enter')
    await page.waitForSelector('#business')
    assert.deepEqual(await page.evaluate(()=>window.draft),{kind:'ChangeMethod',facility:1,method:3})
    assert.match(await page.innerText('dialog'),/3시대 · 전환 비용 40 골드 20 실버/)
    assert.match(await page.innerText('dialog'),/재변경 대기 종료\s+157주차/)
    assert.match(await page.innerText('dialog'),/재료 부족.*이전 방식/)
    await page.keyboard.press('Escape')
    assert(await page.isVisible('#previewBusiness:focus'))
    assert.equal(await page.inputValue('#method'),'3')
    // A local farm adds a staffed counter above the crop table.
    await page.evaluate(()=>{
      window.testView.settlement.nodeKey='aur_n1_r1_c1_v1'
      window.testView.settlement.places.push({key:'facility:1',kind:'facility',actions:[]})
      window.testView.holdings.facilities[1].key='grain_farm'
      window.testView.holdings.facilities[1].methods.find(m=>m.era===4).blocked={kind:'patentKept',weeksLeft:217}
    })
    await page.click('#fac0')
    await page.click('#fac1')
    assert.equal(await page.locator('.firmDesk .workFront').count(),1)
    const gradesFit=()=>crops.evaluate(table=>table.scrollHeight<=table.parentElement.clientHeight+1)
    assert(await gradesFit(),'the farm counter must leave both grades visible')
    await page.selectOption('#operation','ChangeMethod')
    await page.selectOption('#method','4')
    assert.match(await methodTerms.innerText(),/다른 상회의 독점 특허입니다\. · 217주 남음/)
    assert(await page.isDisabled('#previewBusiness'))
    assert(await gradesFit(),'both grades must remain visible when changing production methods')
    assert(await page.locator('.firmDesk').evaluate(p=>p.scrollHeight<=p.clientHeight+1),
      'the counter, crop grades, patent notice and preview must fit together')
    await page.evaluate(()=>{
      window.testView.settlement.nodeKey='capital'
      window.testView.settlement.places.pop()
      window.testView.holdings.facilities[1].key='mill'
    })
    await page.click('#fac0')
    assert.equal(await page.locator('#method').count(),0)
    await checkLayout()
    await page.fill('#listSearch','#4')
    assert.deepEqual(await page.locator('[data-facility]').evaluateAll(all=>all.map(x=>x.id)),['fac4'])
    assert.match(await page.innerText('.firmDesk h2'),/#4/)
    await page.press('#listSearch','Escape')
    await page.click('#sort0')
    await page.click('#sort0')
    assert.deepEqual(await page.locator('[data-facility]').evaluateAll(all=>all.slice(0,2).map(x=>x.id)),['fac0','fac5'],'the mine, then the mills by number')
    await page.click('#offers')
    assert.equal(await page.getAttribute('.listings [role=columnheader]','aria-sort'),'descending','another tab keeps the order')
    await page.click('#owned')
    await page.click('#sort0')
    await page.click('#facNext')
    assert.equal(await page.locator('[data-facility]').count(),1)
    await page.selectOption('#operation','MoveCargo')
    await page.selectOption('#direction','out')
    await page.fill('#quantity','2')
    await checkLayout()
    await page.click('#previewBusiness')
    await page.waitForSelector('dialog.paper')
    const slack = await page.evaluate(()=>{
      const box=document.querySelector('dialog.paper'), last=box.lastElementChild.getBoundingClientRect()
      return box.getBoundingClientRect().bottom-last.bottom
    })
    assert(slack<80,'A short dialog stretches past its content: '+slack)
    assert.deepEqual(await page.evaluate(()=>window.draft),{kind:'MoveCargo',facility:5,good:2,quantity:'2',to_warehouse:false})
    await checkLayout()
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'previewBusiness')
    await page.keyboard.press('Escape')
    await page.focus('#larger')
    await page.keyboard.press('Enter')
    await page.evaluate(()=>{
      const chart=document.querySelector('#chart')
      chart.setPointerCapture=()=>{}
      for(const [type,x] of [['pointerdown',900],['pointermove',600]])chart.dispatchEvent(new PointerEvent(type,{clientX:x,clientY:x/2,button:0}))
      chart.dispatchEvent(new Event('lostpointercapture'))
    })
    // Keyboard focus brings a site to the centre. A mouse press must leave the map still.
    const [still,pressed,focused]=await page.evaluate(()=>{
      const site=document.querySelector('#site1'), at=()=>document.querySelector('#chart').style.transform
      const seen=[at()]
      site.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true}))
      site.focus()
      seen.push(at())
      site.blur()
      return new Promise(done=>setTimeout(()=>{site.focus();done([...seen,at()])},50))
    })
    assert.equal(pressed,still)
    assert.notEqual(focused,still)
    await page.click('#smaller')
    await checkLayout()
    await page.click('[data-node="1"]')
    assert.match(await page.innerText('#routeBook'),/항구/)
    await page.click('#siteInfo')
    assert.equal(await page.locator('.site[title]').count(),0,'a system tip covers the map; the line below names the place')
    assert.match(await page.innerText('.siteDetails'),/3주 전/)
    assert.match(await page.innerText('.siteDetails'),/1 골드 49 실버/)
    await page.click('#cancel')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'siteInfo')
    await page.click('#routePrices')
    assert.match(await page.innerText('#stage'),/3주 전/)
    assert.match(await page.innerText('#stage'),/1 골드 49 실버/)
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'routePrices')
    assert.equal(await page.isEnabled('#depart'),true)
    await page.check('#guards')
    await page.click('#depart')
    await page.waitForSelector('#travel')
    assert.match(await page.innerText('dialog'),/통행증/)
    assert.match(await page.innerText('dialog'),/지불 합계\s*8 실버/)
    assert.match(await page.innerText('dialog'),/3주차 말 도착 · 4주차부터 행동/)
    assert.match(await page.innerText('dialog'),/예상 잔액 0골드 92실버/)
    assert.match(await page.innerText('dialog'),/출발지 지갑 · 1골드 0실버/)
    assert.doesNotMatch(await page.innerText('dialog'),/조우 확률|undefined|NaN/)
    await checkLayout()
    await page.keyboard.press('Escape')
    await page.evaluate(()=>{window.twoWays=true})
    await page.click('#depart')
    await page.waitForSelector('#travel-water')
    assert.equal(await page.locator('dialog').evaluate(d=>d.scrollTop),0)
    assert.equal(await page.locator('.directWays').evaluate(d=>d.scrollHeight<=d.clientHeight+1),true)
    assert.equal(await page.locator('#travel-land:enabled,#travel-water:enabled').count(),2)
    await checkLayout()
    await page.keyboard.press('Escape')
    await page.evaluate(()=>{window.twoWays=false})
    await page.evaluate(()=>{window.blockTrip=true;window.testView.journey.wallets.push(0)})
    await page.click('#depart')
    await page.waitForSelector('#travel:disabled')
    assert.match(await page.innerText('dialog'),/부족/)
    assert(await page.locator('dialog').evaluate(d=>d.scrollHeight<=d.clientHeight+1),
      'Keep the two-currency fare and refusal in one view')
    await checkLayout()
    await page.keyboard.press('Escape')
    await page.evaluate(()=>window.testView.journey.wallets.pop())
    assert.equal(await page.evaluate(()=>document.activeElement.id),'depart')
    await page.keyboard.press('Escape')
    // Accepted in week 1, a two-week leg delivers in week 4. A further one-week leg delivers in week 6.
    await page.evaluate(()=>{
      const [a,b,c]=window.testView.board.requests
      for(const q of window.testView.board.requests)Object.assign(q,{turnsAway:2,deadline:9})
      a.deadline=3;b.deadline=4
      Object.assign(c,{node:2,turnsAway:3,deadline:5})
      window.mapFixture.routes.push({from:1,to:2,turns:1,terrain:0})
    })
    await page.click('#board')
    assert.deepEqual(await page.locator('[data-request]').evaluateAll(all=>all.map(x=>x.dataset.request)),['1','3','4','5','0'])
    assert.equal(await page.locator('.goodsList .urgent').count(),1)
    await page.click('#sort3')
    assert.deepEqual(await page.locator('[data-request]').evaluateAll(all=>all.map(x=>x.dataset.request)),['0','1','2','3','4'])
    await page.click('#sort3')
    await page.click('#sort3')
    await page.fill('#listSearch','상품 2')
    assert.equal(await page.locator('[data-request]').count(),1)
    assert.match(await page.innerText('.orderDesk h3'),/의뢰 2/)
    await page.press('#listSearch','Escape')
    await page.click('#rq0')
    assert.match(await page.innerText('.orderDesk'),/빨라도 4주차에 납품/)
    await page.click('#boardNext')
    assert.equal(await page.locator('[data-request]').count(),1)
    assert.match(await page.innerText('#rq2'),/기한 부족/)
    assert.match(await page.innerText('.orderDesk'),/빨라도 6주차에 납품/)
    await page.click('#previewTake')
    assert.equal(await page.innerText('#take'),'그래도 수락')
    await page.click('#cancel')
    await page.evaluate(()=>{const {board}=window.testView;board.lot={...board.requests[0],qty:'1',bond:'2'}})
    await page.click('#services')
    assert.match(await page.innerText('#doWithdrawConsignment.noTarget'),/대상 없음/)
    await page.click('#board')
    assert(!(await page.innerText('.orderDesk')).includes('기한 부족'))
    await page.evaluate(()=>{window.testView.board.lot=null;window.mapFixture.routes.pop()})
    await page.click('#services')
    await page.click('#board')
    await page.click('#previewTake')
    await checkLayout()
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'previewTake')
    await page.keyboard.press('Escape')
    await page.click('#city')
    await checkLayout()
    assert.match(await page.innerText('.cityPanel'),/주식 상장 시설 없음/)
    await page.focus('.frontage [data-facility]:last-child')
    assert(await page.evaluate(()=>{
      const el=document.activeElement,box=el.getBoundingClientRect(),strip=el.parentElement.getBoundingClientRect()
      return box.left>=strip.left-1 && box.right<=strip.right+1
    }),'The last facility must scroll into view on focus')
    await page.click('#map')
    await page.evaluate(()=>{
      window.mapFixture.localListings=Array.from({length:6},(_,i)=>({name:'mill',facility:10+i}))
    })
    await page.click('#city')
    assert.match(await page.innerText('.cityPanel .shareNotice summary'),/주식 상장 시설 6곳/)
    assert(!await page.isVisible('.businessList'))
    await page.focus('.cityPanel .shareNotice summary')
    await page.keyboard.press('Enter')
    await page.click('#more')
    assert.match(await page.innerText('.businessList'),/제15호/)
    assert.equal(await page.evaluate(()=>document.activeElement.id),'older')
    await page.keyboard.press('Enter')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'more')
    await page.evaluate(()=>{window.mapFixture.localListings=[]})
    await page.click('#market')
    // On the way in the shopkeeper greets first; her face stays clear of the order desk.
    const greeting=()=>page.evaluate(()=>{const desk=document.querySelector('.orderDesk');return [getComputedStyle(desk).animationName,desk.offsetTop>=300]})
    assert.deepEqual(await greeting(),['raiseDesk',true])
    await page.keyboard.press('Shift')
    assert.equal(await page.evaluate(()=>document.querySelector('.orderDesk').getAnimations().length),0,'any key skips the entrance')
    await page.click('#ledger')
    await page.click('#back')
    assert.deepEqual(await greeting(),['unfoldDesk',true],'no entrance on the way back from the ledger')
    assert.deepEqual(await page.evaluate(()=>window.orders),[])
    await checkLayout()
    assert.equal(await page.locator('[data-good]').count(),5)
    // Search, sorting, stock filter and rows by window height, on a longer price list.
    const listed=()=>page.locator('[data-good]').evaluateAll(all=>all.map(x=>Number(x.dataset.good)))
    const pager=()=>page.innerText('.listings [role=status]')
    const terms=good=>page.waitForFunction(good=>window.lastBoard?.good===good&&!document.querySelector('#preview').disabled,good)
    await page.evaluate(()=>{
      window.shortList=window.testView.goods.splice(0)
      window.testView.goods.push(...Array.from({length:20},(_,good)=>({good,name:(good===7?'치즈 ':'상품 ')+good,price:100-good,stock:good%2?String(good):0,holding:good===3?4:0})))
    })
    const open=async()=>{await page.click('#city');await page.click('#market')}
    await open()
    assert(await page.isChecked('#inStock'),'sold-out goods start hidden')
    assert.deepEqual(await listed(),[1,3,5,7,9])
    assert.equal(await pager(),'10건 · 1 / 2')
    await page.uncheck('#inStock')
    assert.deepEqual(await listed(),[0,1,2,3,4])
    assert.equal(await pager(),'20건 · 1 / 4')
    assert.equal(await page.getAttribute('#item1','aria-pressed'),'true','the selected good stays selected')
    await page.check('#inStock')
    const currentRow=page.locator('[data-good][aria-pressed=true]')
    const otherRow=page.locator('[data-good][aria-pressed=false]').first()
    await otherRow.hover()
    const color=row=>row.evaluate(el=>getComputedStyle(el).backgroundColor)
    assert.notEqual(await color(currentRow),await color(otherRow),'hover must not look like the order selection')
    // Column heads: up, down, then today's order again. Every column, by value and not by text.
    const heads=()=>page.locator('.listings [role=columnheader]').evaluateAll(all=>all.map(x=>x.getAttribute('aria-sort')))
    for(const [column,up,down] of [[0,[1,3,5,9,11],[7,19,17,15,13]],[1,[19,17,15,13,11],[1,3,5,7,9]],[2,[1,3,5,7,9],[19,17,15,13,11]],[3,[1,5,7,9,11],[3,1,5,7,9]]]){
      await page.click('#sort'+column)
      assert.deepEqual([await listed(),(await heads())[column]],[up,'ascending'])
      await page.click('#sort'+column)
      assert.deepEqual([await listed(),(await heads())[column]],[down,'descending'])
      assert.equal(await page.evaluate(()=>document.activeElement.id),'sort'+column)
      await page.click('#sort'+column)
      assert.deepEqual([await listed(),await heads()],[[1,3,5,7,9],Array(4).fill('none')])
    }
    // Typing keeps the caret and the box; the order form follows only when its good drops out.
    await page.click('#item3')
    await page.fill('#qty','4')
    await page.focus('#listSearch')
    await page.keyboard.type('상품')
    assert.deepEqual(await listed(),[1,3,5,9,11])
    assert.equal(await page.inputValue('#qty'),'4')
    await page.keyboard.press('Control+A')
    await page.keyboard.type('치즈')
    assert.deepEqual(await listed(),[7])
    assert.match(await page.innerText('.orderDesk h3'),/치즈 7/)
    await terms(7)
    assert.equal(await page.evaluate(()=>document.activeElement.id),'listSearch')
    await page.keyboard.press('Enter')
    await page.locator('#qty:focus').waitFor()
    assert.equal(await page.inputValue('#listSearch'),'치즈','choosing a good keeps the search')
    await page.fill('#listSearch','없는 이름')
    assert.deepEqual(await listed(),[])
    assert.match(await page.innerText('.goodsList'),/조건에 맞는 항목이 없습니다/)
    assert.match(await page.innerText('.orderDesk'),/거래할 상품이 없습니다/)
    assert.equal(await pager(),'0건 · 1 / 1')
    await checkLayout()
    await page.press('#listSearch','Escape')
    assert.equal(await page.inputValue('#listSearch'),'')
    assert.deepEqual(await listed(),[1,3,5,7,9])
    // Rows follow the window height, and the page count follows the rows.
    await page.click('#sort1')
    await page.click('#next')
    assert.deepEqual(await listed(),[9,7,5,3,1])
    assert.equal(await page.evaluate(()=>document.activeElement.id),'item9')
    for(const [width,height,count,text] of [[1920,1080,9,'10건 · 1 / 2'],[1280,720,5,'10건 · 1 / 2']]){
      await page.setViewportSize({width,height})
      await page.waitForFunction(count=>document.querySelectorAll('[data-good]').length===count,count)
      assert.equal(await pager(),text)
      await checkLayout()
    }
    // Names of any length stay on one line, and neither panel leaves the scene.
    const names=await page.evaluate(()=>window.testView.goods.map(g=>[g.name,g.name='Varn-dyed ceremonial jewellery '+g.good][0]))
    for(const [width,height] of [[1920,1080],[1920,1017],[1280,720]]){
      await page.setViewportSize({width,height})
      await page.click('#sort1')
      const out=await page.evaluate(()=>{
        const stage=document.querySelector('#stage').getBoundingClientRect()
        const rows=[...document.querySelectorAll('[data-good]')].map(row=>row.getBoundingClientRect().height)
        return [...document.querySelectorAll('#stage>section')].filter(panel=>panel.getBoundingClientRect().bottom>stage.bottom || panel.scrollHeight>panel.clientHeight+1).map(panel=>panel.className)
          .concat(Math.max(...rows)-Math.min(...rows)>1?['uneven rows']:[])
      })
      assert.deepEqual(out,[],width+'x'+height)
      assert.match(await page.innerText('[data-good]'),/ceremonial/)
      await checkLayout()
    }
    await page.evaluate(names=>window.testView.goods.forEach((g,i)=>{g.name=names[i]}),names)
    // Another tab clears the search but keeps the order; opening the market starts afresh.
    await page.fill('#listSearch','치즈')
    await page.click('#sellMode')
    assert.equal(await page.locator('#inStock').count(),0)
    assert.equal(await page.inputValue('#listSearch'),'')
    assert.equal((await heads())[1],'ascending')
    assert.deepEqual(await listed(),[3])
    assert.equal(await page.innerText('#sort0'),'현지 취급품')
    const savedCart=await page.evaluate(()=>{
      const {goods,holdings}=window.testView
      goods[3].holding=0
      const cart=holdings.cart
      holdings.cart=[{good:50,name:'원목',qty:'1'}]
      return cart
    })
    await page.click('#sellMode')
    assert.equal(await page.innerText('.goodsList'),'이 장터는 수레에 실린 상품을 취급하지 않습니다.')
    assert.equal(await page.locator('#preview').count(),0)
    await page.evaluate(()=>{window.testView.holdings.cart=[]})
    await page.click('#sellMode')
    assert.equal(await page.innerText('.goodsList'),'수레에 보유한 상품이 없습니다.')
    await page.evaluate(cart=>{window.testView.holdings.cart=cart;window.testView.goods[3].holding=4},savedCart)
    await page.click('#buyMode')
    assert.equal(await page.innerText('#sort0'),'상품')
    await open()
    assert.deepEqual(await heads(),Array(4).fill('none'))
    await terms(1)
    await page.press('#listSearch','Escape')
    await page.waitForSelector('.cityPanel')
    await page.evaluate(()=>{window.testView.goods.splice(0,20,...window.shortList)})
    await page.click('#market')
    await page.check('#useDeposit')
    assert.equal(await page.evaluate(()=>window.lastBoard.payFromDeposit),true)
    await page.click('#preview')
    assert.equal(await page.evaluate(()=>window.lastQuote.payFromDeposit),true)
    await page.click('#cancel')
    await page.click('#next')
    assert.equal(await page.locator('[data-good]').count(),1)
    await page.evaluate(()=>{window.limited=true})
    await page.click('[data-good="5"]')
    assert.match(await page.innerText('#tradeBoard'),/매입 한도 \d+개\n수레.*가득/)
    assert.equal(await page.locator('#fillLimit').count(),0)
    await checkLayout()
    assert(await page.isDisabled('#preview'))
    await page.evaluate(()=>{window.limited=false})
    await page.click('[data-good="5"]')
    assert.match(await page.innerText('#tradeBoard'),/매입 한도 20개/)
    assert.doesNotMatch(await page.innerText('#tradeBoard'),/매도 가능/)
    // A length limit silently turned an eleven-digit paste into a valid ten-digit order.
    await page.evaluate(()=>{window.lastQuote=null})
    for(const input of ['10000000000','2147483648']){
      await page.fill('#qty',input)
      assert.equal(await page.inputValue('#qty'),input)
      await page.click('#preview')
      await page.locator('#notice').filter({hasText:'2,147,483,647'}).waitFor()
      assert.equal(await page.evaluate(()=>document.activeElement.id),'qty')
      assert.equal(await page.evaluate(()=>window.lastQuote),null)
    }
    assert.equal(await page.locator('#fillLimit').count(),1)
    await page.press('#fillLimit','Enter')
    assert.equal(await page.inputValue('#qty'),'20')
    assert(await page.isVisible('#qty:focus'))
    assert.equal(await page.locator('dialog').count(),0)
    assert.deepEqual(await page.evaluate(()=>window.orders),[])
    await page.fill('#qty','2')
    await page.press('#qty','Enter')
    await page.waitForSelector('#buy')
    await checkLayout()
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'preview')
    assert.deepEqual(await page.evaluate(()=>window.orders),[])
    await page.evaluate(()=>{window.testView.goods[5].name='Salt & <Tea>@mid'})
    await page.click('#preview')
    assert.match(await page.textContent('dialog h3'),/Salt & <Tea> · 중급/)
    await page.evaluate(()=>{const buy=document.querySelector('#buy');buy.click();buy.click()})
    assert.equal(await page.textContent('#notice'),'Salt & <Tea> · 중급 2개를 사서 -21 실버')
    await page.waitForSelector('#receiptRow17')
    assert.match(await page.innerText('.lastTrade'),/최근 주문 · 1주차 · 수도 · 통화 미상/)
    await checkLayout()
    await page.click('#ledger')
    await page.waitForFunction(()=>document.querySelector('#cash')?.textContent.includes('현금 0골드 79실버'))
    assert.match(await page.innerText('#stage'),/0골드 79실버/)
    await page.click('#receiptRow17')
    await page.waitForSelector('#cancelPurchase')
    assert.match(await page.innerText('dialog'),/-21 실버/)
    assert.equal(await page.locator('dialog .walletDelta').count(),2)
    assert.match(await page.innerText('dialog .walletDelta >> nth=1'),/\+3 실버/)
    assert.match(await page.innerText('dialog'),/취득 원가\s+알더미어 21 실버/)
    assert.match(await page.innerText('dialog'),/환불액은 21 실버/)
    await checkLayout()
    await page.click('#cancel')
    await page.evaluate(()=>{window.testView.board.onTheRoad=true})
    await page.click('#back')
    await page.click('#ledger')
    assert.equal(await page.locator('#undoBuy17').count(),0,'the ledger cannot offer a cancellation on the road')
    await page.click('#receiptRow17')
    assert.equal(await page.locator('#cancelPurchase').count(),0)
    await page.click('#cancel')
    await page.evaluate(()=>{delete window.testView.board.onTheRoad})
    await page.click('#back')
    await page.click('#ledger')
    await page.evaluate(()=>{window.missingReceipt=true})
    await page.click('#undoBuy17')
    assert.match(await page.innerText('#notice'),/확인할 수 없/)
    assert.equal(await page.locator('dialog').count(),0)
    await page.evaluate(()=>{window.missingReceipt=false;window.receiptClosed=true})
    await page.click('#undoBuy17')
    assert.match(await page.innerText('dialog'),/마감/)
    assert.equal(await page.locator('#cancelPurchase').count(),0)
    await page.click('#cancel')
    assert.deepEqual(await page.evaluate(()=>window.orders),[{good:5,qty:2}])
    await page.keyboard.press('Escape')
    await page.click('#sellMode')
    assert.equal(await page.locator('[data-good]').count(),1)
    await page.evaluate(()=>{window.limited=true;window.receiptClosed=false})
    await page.click('#sellMode')
    assert(await page.isDisabled('#preview'))
    assert.match(await page.innerText('#tradeBoard'),/이번 주 매입분/)
    assert.doesNotMatch(await page.innerText('#tradeBoard'),/수요/)
    assert.equal(await page.locator('#fillLimit').count(),0)
    assert.equal(await page.locator('#receiptRow17').count(),1,'offer the same receipt only once')
    await page.click('#tradeBoard #receiptRow17')
    await page.waitForSelector('#cancelPurchase')
    assert.match(await page.innerText('dialog'),/환불액은 21 실버/)
    await page.keyboard.press('Escape')
    assert(await page.isVisible('#receiptRow17:focus'))
    assert.deepEqual(await page.evaluate(()=>window.orders),[{good:5,qty:2}])
    await checkLayout()
    assert.doesNotMatch(await page.innerText('#notice'),/미리보기/)
    await page.evaluate(()=>{window.limited=false})
    await page.click('#sellMode')
    await page.fill('#listSearch','& <Tea>')
    assert.equal(await page.locator('[data-good="5"]').count(),1)
    await page.fill('#listSearch','')
    assert.match(await page.innerText('#tradeBoard'),/매도 가능 3개.*5 실버 × 2개.*4 실버 × 1개/s)
    assert.doesNotMatch(await page.innerText('#tradeBoard'),/매입 한도/)
    await page.click('#fillLimit')
    assert.equal(await page.inputValue('#qty'),'3')
    assert.equal(await page.locator('dialog').count(),0)
    await page.fill('#qty','2')
    await page.click('#preview')
    await checkLayout()
    assert.match(await page.innerText('dialog'),/1개 × 8 실버 · 1개 × 9 실버/)
    const prices=page.locator('dialog .fillPrice')
    assert.deepEqual(await prices.allTextContents(),['1개 × 8 실버','1개 × 9 실버'])
    await prices.evaluateAll(rows=>{
      rows[0].textContent='1개 × 24,079 골드'
      rows[1].textContent='1개 × 3,581 골드 46 실버'
    })
    assert(await prices.evaluateAll(rows=>rows.every(row=>{
      const range=document.createRange()
      range.selectNodeContents(row)
      return new Set([...range.getClientRects()].map(rect=>Math.round(rect.y))).size===1
    })), 'Keep each quantity with its own price when the pair fits')
    await checkLayout()
    await page.click('#sell')
    assert.equal(await page.locator('[data-good]').count(),0)
    assert.equal(await page.textContent('#notice'),'Salt & <Tea> · 중급 2개를 팔아 +16 실버')
    await page.click('#ledger')
    await page.click('#receiptRow18')
    assert.deepEqual(await prices.allTextContents(),['2개 × 알더미어 10 실버'])
    assert.match(await page.innerText('dialog'),/세금\s+3/)
    assert.equal(await page.locator('#cancelPurchase').count(),0)
    await page.click('#cancel')
    assert.deepEqual(await page.locator('tbody td:nth-child(3)').allTextContents(),['매도','매입'])
    assert.deepEqual(await page.locator('tbody .fillPrice').allTextContents(),['1개 × 8 실버','1개 × 9 실버'])
    await checkLayout()
    // Conversations at a mapped counter must preserve the order draft and keyboard focus.
    await page.evaluate(()=>{window.testView.settlement.nodeKey='aur_n1_r1_c1'})
    await page.click('#back')
    await page.click('#buyMode')
    await page.fill('#qty','3')
    const buttonsFit=selector=>page.locator(selector).evaluateAll(buttons=>buttons.length>0 && buttons.every(b=>
      b.scrollHeight<=b.clientHeight+1 && b.scrollWidth<=b.clientWidth+1))
    assert(await buttonsFit('#talkHere'),'The merchant portrait must not scroll the talk button')
    assert(await page.locator('.shopFront').evaluate(stall=>{
      const {left,width}=stall.getBoundingClientRect()
      const label=stall.querySelector('.talkPlate').getBoundingClientRect()
      const aside=stall.querySelector('#byStall').getBoundingClientRect()
      return label.right<=left+width*.3 && aside.left>=left+width*.7
    }),'Keep the middle of the counter clear for hands and merchandise')
    await page.click('#talkHere')
    assert.equal(await page.locator('[data-chair]').count(),10)
    assert(await buttonsFit('.shopTalk button'),'Portraits must fit their selection buttons')
    await page.click('[data-chair="local"]')
    assert(await buttonsFit('#talkHere'),'Cropping a standing sprite must not scroll the talk button')
    await page.click('#defaultChair')
    assert.equal(await page.locator('[data-neighbour]').count(),2)
    await page.click('[data-neighbour="1"]')
    await page.keyboard.press('Escape')
    assert.equal(await page.evaluate(()=>document.activeElement.id),'talkHere')
    await page.keyboard.press('F10')
    await page.selectOption('#species','elf')
    await page.keyboard.press('Escape')
    assert.match(await page.getAttribute('#talkHere .staff','src'),/seller-elf-/)
    assert.equal(await page.evaluate(()=>document.activeElement.id),'talkHere','return to the refreshed speaker')
    assert.equal(await page.inputValue('#qty'),'3')
    // The engine answers one request at a time: leaving while an order form still loads must wait for it.
    await page.evaluate(()=>{
      const {rpc}=window.gamePort
      let open=0
      window.overlaps=[]
      window.gamePort.rpc=async(op,payload)=>{
        if(open++)window.overlaps.push(op)
        try{if(op==='tradeBoard')await new Promise(done=>setTimeout(done,600));return await rpc(op,payload)}finally{open--}
      }
    })
    await page.click('#next')
    await page.click('#home')
    await page.click('#confirmedHome')
    await page.waitForSelector('#start:enabled')
    assert.deepEqual(await page.evaluate(()=>window.overlaps),[])
    // Every Korean text these screens drew has English; the names and one refusal below come from this fixture.
    const window={}
    require('node:vm').runInNewContext(fs.readFileSync(path.join(__dirname,'english.js'),'utf8'),{window,
      localStorage:{getItem:()=>'{"language":"en"}'},MutationObserver:class{observe(){}},
      document:{documentElement:{},body:{nodeType:1,getAttribute:()=>null,childNodes:[]}}})
    assert(drawn.size>100)
    assert.deepEqual([...drawn].map(x=>window.translateEnglish(x).replace(/수도|곡물|목재|치즈|알더미어|수레 보유량을 확인하세요/g,'')).filter(x=>/[가-힣]/.test(x)),[])
  } finally {await browser.close()}
}
test().then(()=>console.log('Native desk interaction PASS'))

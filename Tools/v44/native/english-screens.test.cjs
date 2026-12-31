// Draws the request, company, services, library, scenario and advice screens in English in every state and looks for Korean left over.
const assert=require('node:assert/strict'), fs=require('node:fs'), path=require('node:path')
const {chromium}=require('playwright-core')
async function test(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  try {
    for(const viewport of [{width:1280,height:720},{width:1920,height:1080}]){
      const page=await browser.newPage({viewport,reducedMotion:'reduce'})
      const errors=[]
      page.on('pageerror',error=>errors.push(error.message))
      const shell=fs.readFileSync(path.join(__dirname,'../index.html'),'utf8')
      const body=shell.slice(shell.indexOf('<main>'),shell.indexOf('</main>')+7)
      await page.route('**/*',route=>route.fulfill({contentType:'text/html; charset=utf-8',body}))
      await page.addInitScript(()=>localStorage.setItem('v44-plan4-options','{"language":"en","routePriority":"cost,time,time"}'))
      await page.goto('http://v44.test/',{waitUntil:'domcontentloaded',timeout:90000})
      for(const [,file] of shell.matchAll(/href="([\w.-]+\.css)"/g)) await page.addStyleTag({path:path.join(__dirname,'..',file)})
      for(const file of ['desk.css','atlas7.css','story.css','insights.css','preferences.css']) await page.addStyleTag({path:path.join(__dirname,file)})
      for(const file of ['money.js','english.js','listing.js','company.js','research.js','community.js','journey.js','banking.js','counter-audit.js','counter.js','settlements.js','insights.js','story.js','portraits.js','preferences.js','atlas.js','moments.js']) await page.addScriptTag({path:path.join(__dirname,file)})
      await page.evaluate(()=>document.fonts.ready.then(()=>{}))
      await page.evaluate(async()=>{
        const main=document.querySelector('main')
        main.id='desk'
        document.documentElement.style.setProperty('--s',Math.min(innerWidth/1600,innerHeight/900))
        main.querySelector('footer').innerHTML='<button id="map"></button>'
        const stage=document.getElementById('stage'), byId=id=>document.getElementById(id)
        const number=x=>(typeof x==='string'?BigInt(x):x).toLocaleString('en'), safe=x=>x
        const button=(id,text,off)=>`<button class="btn" id="${id}"${off?' disabled':''}>${text}</button>`
        const label=()=>'Precision rune tools · 최상급'
        const atlas={place:x=>x,nodes:[]}
        const out={korean:{},cut:{},states:0}
        const look=async(name,root=stage)=>{
          await new Promise(done=>setTimeout(done))
          out.states++
          const walk=document.createTreeWalker(root,NodeFilter.SHOW_ELEMENT|NodeFilter.SHOW_TEXT)
          while(walk.nextNode()){
            const n=walk.currentNode
            const texts=n.nodeType===3?[n.data]:['placeholder','aria-label','title','alt'].map(a=>n.getAttribute(a)??'')
            for(const t of texts) if(/[가-힣]/.test(t)) out.korean[t.trim()]=name
            if(n.nodeType===1 && /^(BUTTON|SELECT|SPAN|DD|DT)$/.test(n.tagName) && n.clientWidth && n.scrollWidth>n.clientWidth+1) out.cut[n.textContent.trim().slice(0,60)]=name
          }
        }
        // The same frame as confirmAction in desk.js.
        const say=async(name,title,html,action)=>{
          stage.innerHTML=`<dialog class="paper"><h2>${title}</h2>${html}<div class="pagination">${button('cancel','취소')}${button('go',action)}</div></dialog>`
          stage.firstChild.showModal()
          await look(name)
        }
        stage.dataset.view='board'
        const journey=createJourney({stage,atlas,button,icon:()=>'',label,number,byId})
        const nodes=[{id:0,name:'Melfaval'},{id:1,name:'Ashford'}]
        const v={node:0,week:27,balance:500,goods:[{good:1,holding:3}],atlas:{nodes,routes:[{from:0,to:1,turns:2}]},journey:{active:false}}
        const ask=(id,more)=>({id,good:1,city:'Ashford',node:1,open:4,reward:'139',deadline:40,turnsAway:2,minGrade:0,posterKind:1,...more})
        const requests=[ask(1),ask(2,{deadline:28,posterKind:0,minGrade:3}),ask(3,{deadline:27,posterKind:2})]
        const lot={id:9,good:1,city:'Ashford',node:1,qty:'2',reward:'139',bond:'28',deadline:40}
        const board=async(name,more)=>{
          const state={...v,board:{requests,lot:null},...more}
          journey.reset();journey.board(state,'');await look(name)
          for(const row of [...stage.querySelectorAll('[data-request]')].map(x=>Number(x.dataset.request))){journey.select(row);journey.board(state,'');await look(name+' '+row)}
        }
        await board('requests')
        await board('no requests',{board:{requests:[],lot:null}})
        await board('on the road',{journey:{active:true}})
        for(const deadline of [40,27,26]) await board('contract '+deadline,{board:{requests,lot:{...lot,deadline}}})
        for(const action of ['계약 수락','그래도 수락']) await say('take','계약 조건',journey.contract({...v,board:{requests,lot:null}},{...lot,deadline:28})+'<p><b>수락하면 한 주가 진행되며 임의 취소할 수 없습니다.</b></p>',action)
        stage.innerHTML='<p>'+journey.summary(v,{action:'take',...lot})+'</p>';await look('taken')
        for(const [action,expected] of [['walkTiles','Walk'],['leaveGoods','Discard goods']]){
          stage.innerHTML='<p>'+journey.summary(v,{action})+'</p>'
          await look(action)
          expectText(expected)
        }

        let isMine=()=>false
        stage.dataset.view='company'
        const firm=createCompany({stage,button,label,number,byId,safe,trips:{site:(_,id)=>nodes[id].name},isMine:key=>isMine(key)})
        const stock=[{good:1,qty:'3'}]
        const site=(id,more)=>({id,node:0,key:'Porridge kitchen',level:1,cash:'10',mode:0,requests:true,stock,...more})
        const holdings={company:null,companyCash:null,uses:['Mill'],cart:stock,facilities:[
          site(1,{owned:true}),site(2,{owned:true,mode:1,requests:false,node:1,stock:[]}),site(3,{claim:true}),site(4,{ask:'6841'})]}
        const tour=async(name,h)=>{
          const state={...v,holdings:h}
          for(const tab of ['overview','owned','offers','claims']){
            const rows=h.facilities.filter(f=>tab==='owned'?f.owned:tab==='claims'?f.claim:tab==='offers'&&f.ask)
            if(tab==='claims'&&!rows.length)continue
            for(const row of rows.length?rows:[null]){
              firm.reset(tab,row?.id);firm.render(state,'');await look(name+' '+tab)
              for(const kind of [...byId('operation')?.options??[]].map(o=>o.value)){
                byId('operation').value=kind;byId('operation').onchange({target:byId('operation')});await look(name+' '+kind)
                if(kind==='BuyMiningRight' && !/last year.*previous year's output.*0 silver.*local cash/i.test(stage.innerText))
                  throw Error('Missing mining fee basis: '+stage.innerText)
                if(byId('direction')){byId('direction').value='out';byId('direction').onchange({target:byId('direction')});await look(name+' out')}
              }
            }
          }
        }
        await tour('trader',holdings)
        firm.reset('owned',2)
        firm.render({...v,onTheRoad:true,holdings:{...holdings,facilities:[
          site(2,{owned:true,node:1,crops:[{name:'grain@best',growing:'1024',released:'11',target:'32'}]})
        ]}},'')
        await look('farm on the road')
        expectText('Crop','Growing','Harvest received / total','1,024','11 / 32')
        isMine=()=>true
        for(const rightThrough of [null,20,79]) await tour('mine '+rightThrough,{...holdings,company:1,companyCash:'5',headquarters:0,cart:[],uses:[],
          facilities:[site(1,{owned:true,rightThrough,stock:[]}),site(2,{claim:true,node:1})]})
        await tour('empty',{...holdings,company:1,companyCash:null,headquarters:0,facilities:[]})
        const done={before:'500',balance:'490',facility:12}
        for(const r of [{kind:'FoundCompany',focus:0,cost:'10',facility:null},{kind:'BuyFacility',axis:4,price:'6841'},{kind:'MoveFacilityCash',amount:'-50'},{kind:'MoveFacilityCash',amount:'50'},
          {kind:'SetFacilityControl',mode:1},{kind:'SetFacilityRequests',on:false},{kind:'BuyMiningRight',renewal:true,cost:'90',validThrough:79},{kind:'BuyMiningRight',cost:'90'},
          {kind:'RepurposeFacility',def_key:'Mill'},{kind:'ExpandFacility',cost:'90'},{kind:'MoveCargo',to_warehouse:true,name:'x',quantity:'3',moved:'1'},{kind:'MoveCargo',good:1,quantity:'3',closedLot:9}])
          for(const instant of [true,false]) await say(r.kind,'상회 업무 확인',firm.receipt({...done,...r},instant),instant?'즉시 이동':'확정 후 다음 주로')

        stage.dataset.view='services'
        const area=(level,i)=>level===0?'Aurelia':'Luneth Kingdom'
        window.gamePort={}
        const counter=createCounter({stage,button,byId,safe,number,label,atlas:{place:x=>x,area}})
        const ops=['ConsignGoods','WithdrawConsignment','JoinGuild','MoveGuildHallCargo','BankTransfer','Exchange','TakeLoan','RepayLoan','BuyPlot','SellPlot','BuyShip','SellShip','BuyLicense','BuyTradeLicense','Lobby','BuildRoad',
          'Bid','SetDisclosure','BuyBond','SellBond','BuyShare','SellShare','TakeUpRight','BuyVentureShare','SellVentureShare','BuyShortLicence','SellShort','CoverShort']
        const right='시설 #3 · 5주 · 주당 약 1.5000 코인 · 30주차 만료'
        const actions=(options,more)=>ops.map(op=>({op,title:'공매도 면허 구입',note:'면허와 예금 증거금이 필요합니다. 주가가 오르면 손실이 발생합니다.',input:{label:'매도 신청 수량',min:1},options,...more}))
        const bank={bank:0,lender:-1,nation:0,postal:true,main:true,local:true,branch:true,deposit:'5',debt:'7',loanRoom:'0',refused:'A credit crunch: the bank makes no new loans.',terms:[[30,'90']],transfers:[[8,'40']],
          fundValue:'300',feePermille:4,units:'1',unitsValue:'120',sharePriceE4:'20775',shares:'3',dividend:'8',rights:[[30,'1','15000'],[31,'3','15000']],
          orders:['PrivateBankTransfer','OpenTermDeposit','BuyFundUnits','RedeemFundUnits','SellBankShare','SendMoneyOrder','SetMainBank','TakeUpRight','SetBankPolicy'].map(op=>({op,title:'정기예금 마진 변경 · 현재 5‰',field:'매도 신청 수량',min:1,max:9}))}
        const s={...v,holdings,settlement:{market:true,bankBranch:0,places:[
            {kind:'bank',key:'bank:0',ownedByPlayer:true,actions:[{action:'deposit',code:null},{action:'withdraw',code:null}]},{kind:'guild',key:'guild:1',actions:[{action:'joinGuild',code:null}]},
            {kind:'land',key:'land:0',actions:[{action:'buyPlot',code:null},{action:'sellPlot',code:null}]},{kind:'facility',key:'facility:4',actions:[{action:'buyFacility',code:null}]},{kind:'facility',key:'facility:9',actions:[]}]},
          accounts:[['현금','대륙 0','5'],['대출','국가 0 · 주당 3 · 연체 1주','90',0],['대출','국가 0 · 주당 3 · 연체 2주','90',-1],['주식','시설 #3 · 주당 12','3주'],['공매도','선단 #3 · 은행 0','1주'],
            ['위탁','거점 3 · cheese@low · 담보 1개','4개'],['어음','거점 3 · 담보 1개 · 만기 30주차','4'],['면허','국가 0 · 교역 #-2','30주차 만료'],['채권','회사채 #3','100']],
          privateBanks:[bank,{...bank,bank:1,lender:-2,postal:false,main:false,branch:false,refused:null,sharePriceE4:null,orders:[],terms:[],rights:[]},{...bank,bank:2,lender:-3,local:false,branch:false}],
          actions:actions([{label:right,args:{guild:1}}])}
        const services=async(name,view)=>{
          for(let group=0;group<10;group++){
            counter.reset(group);counter.render(view);await look(name+' group '+group)
            for(const id of [...stage.querySelectorAll('[data-task]')].map(x=>x.id).filter(id=>id.startsWith('do'))){counter.click(byId(id)??{dataset:{}});counter.render(view);await look(name+' '+id)}
            if(byId('choiceNext')&&!byId('choiceNext').disabled){counter.click(byId('choiceNext'));counter.render(view);await look(name+' page 2')}
            for(const id of ['place','bankOrder']) for(const value of [...byId(id)?.options??[]].map(o=>o.value)){byId(id).value=value;byId(id).onchange();await look(name+' '+id+value)}
          }
          for(const value of ['1','2']) if(byId('privateBank')){byId('privateBank').value=value;byId('privateBank').onchange({target:byId('privateBank')});await look(name+' bank '+value)}
        }
        Object.assign(s.actions.find(a=>a.op==='Bid'),{title:'경매 입찰',available:'550',
          note:'낙찰되면 입찰액과 시설의 현금 부족분을 함께 냅니다. 부족분은 마감 전까지 바뀔 수 있습니다.',
          input:{key:'amount',label:'입찰액',min:1},options:[
            {label:'시설 #3 · 최소 501 코인 · 내 입찰 500 코인',args:{facility:3},reserve:'500',minimum:'501',arrears:'50',next:{weeks:1,reserve:'450'}},
            {label:'시설 #4 · 최소 400 코인 · 내 입찰 0 코인',args:{facility:4},reserve:'400',minimum:'400',arrears:'0',next:null}
          ]})
        await services('open',s)
        counter.reset(4);counter.render(s);await look('auction shortfall')
        if(!byId('selection').innerText.includes('at least 5 gold 1 silver · your bid 5 gold'))
          throw Error('Keep the minimum and previous bid visible outside the select')
        expectText('Reserve now 5 gold','4 gold 50 silver in 1 week','Cash shortfall today 50 silver',
          'can change before closing','Available on this continent','5 gold 50 silver','Due at closing 5 gold 51 silver','You can still bid')
        if(byId('units').value!=='5 gold 1 silver'||byId('previewCounter').disabled||counter.payload().value!=='501')
          throw Error('An unfunded bid at the minimum must be allowed')
        byId('choice').value='1';byId('choice').onchange();await look('auction at floor')
        expectText('Reserve now 4 gold','Cash shortfall today 0 silver','Due at closing 4 gold')
        if(/You can still bid|in 1 week/.test(stage.innerText)||counter.payload().value!=='400')
          throw Error('Previous auction terms survived the selection change')
        byId('units').value='6 gold';byId('units').dispatchEvent(new Event('input'));await look('higher bid')
        expectText('Due at closing 6 gold','You can still bid')
        byId('choice').value='0';byId('choice').onchange()
        byId('units').value='90,071,992,547,409 gold 93 silver'
        byId('units').dispatchEvent(new Event('input'));await look('large bid')
        const pane=byId('units').closest('.counterForm')
        if(pane.getBoundingClientRect().bottom>stage.getBoundingClientRect().bottom ||
          (pane.scrollHeight>pane.clientHeight&&getComputedStyle(pane).overflowY!=='auto'))
          throw Error('The bid preview must be reachable within the services panel')
        await services('no choices',{...s,actions:actions([])})
        await services('locked',{...s,actions:actions([],{locked:true}),holdings:{...holdings,company:1,companyCash:'5'}})
        await services('road',{...s,settlement:null,journey:{active:true}})
        const fee={feePermille:4,riskPermille:5,standard:{risk:true}}
        const m3={...s,privateBanks:[{...bank,credit:{loanRateBps:375,lendable:'5030',outstanding:'7500',lending:1,underFloorWeeks:2},
          advertised:[[6,235]],termLentPermille:350,margin:{creditShare:150,leverage:250,call:400,weeks:2,ltv:650},
          loan:{weekly:'503',overdue:2}},...s.privateBanks.slice(1)],
          money:{...fee,cash:'500',hoards:[{continent:0,issuer:0,fineness:990,amount:'5030',value:'5000',saleFee:'30'}],
          hoardCounter:{bank:0,nation:0,saleLimit:'500',sold:'200',left:'300'}},
          bankHere:{nation:0,postOffice:true,orderFeePermille:4,destinations:[1],mainBank:0,payBank:-1,
            nationalBranch:true,nationalOpen:false,custody:'6010',policyRateBps:450,policyRoom:'2030'},
          shareIncome:[{nation:0,income:'5030',tax:'30'}],
          shortBook:{terms:{licenceWeeks:52,licenceDeposit:'10000',licenceFee:'100',openPermille:500,callPermille:400,annualFeePermille:20,callWeeks:2},
            markets:[{continent:0,licensed:true,firstWeek:1,ageWeeks:52}],
            positions:[{asset:3,continent:0,bank:0,count:1,outstanding:'9',price:'5030',notional:'5030',proceeds:'500',entryPrice:'250',canBorrow:3}],
            margins:[{bank:0,margin:'500',marginRequired:'600',callLine:'550',coverTurn:12,underCallLine:true}]},
          actions:s.actions.map(a=>['BuyShare','SellShare'].includes(a.op)?{...a,options:[{label:right,args:{facility:3}}]}:a)
            .concat(['BuyHoard','SellHoard'].map(op=>({op,title:op==='BuyHoard'?'주화 비축 매수':'주화 비축 매도',
              note:'',input:{label:'비축 액면',key:'amount',min:1},options:[
                {label:op==='BuyHoard'?'표준 주화':'국가 0 · 순도 990‰ · 비축 5030 코인',args:{}}
              ]})))}
        for(const group of [1,6,7]){
          counter.reset(group);counter.render(m3);await look('M3 services '+group)
          const menu=byId('group'),available=menu.offsetWidth
          menu.style.cssText='position:absolute;width:max-content;max-width:none'
          const required=menu.offsetWidth
          menu.removeAttribute('style')
          if(available+1<required)throw Error('Service field clipped at '+innerWidth+': '+available+' of '+required+'px')
        }
        counter.reset(9);counter.render(m3)
        for(const panel of stage.querySelectorAll('.bankDetails details'))panel.open=true
        await look('M3 bank disclosures')
        expectText('Account for goods payments','3.75%','2.35%','150‰','5 gold 3 silver','60 gold 10 silver','4.5%','20 gold 30 silver')
        counter.click({dataset:{task:'BuyHoard'}});counter.render(m3);await look('M3 buy hoard')
        counter.click({dataset:{task:'SellHoard'}});counter.render(m3);await look('M3 sell hoard')
        expectText('Hoard 50 gold 30 silver')
        window.gamePort.rpc=async()=>({markets:[{continent:0,tradable:1,phase:0,premium:0,leverage:0,
          creditGrowth:0,shortInterest:0,facilities:[{id:3,key:'Mill',node:0,price:'5030',room:2,held:1}]}],exchanges:[]})
        counter.reset(5);counter.render(m3)
        const market=byId('securitiesBoard')
        market.open=true
        await market.ontoggle()
        assertRendered(byId('securityOffer').querySelector('[data-task="BuyShare"]'))
        await look('M3 securities offers')
        function assertRendered(element){if(!element)throw Error('M3 fixture did not render the order')}
        function expectText(...terms){
          for(const term of terms) if(!stage.innerText.includes(term))
            throw Error('Expected '+term+' in '+stage.innerText)
        }
        const foreign={kind:'BuyShare',title:'시설 주식 매수',target:'시설 #346 · 주당 7776 · 보유 0주 · 매물 49주',
          field:'수량(주)',value:'1',before:'100000000',priceContinent:1,paymentContinent:0,total:'8009',cashAfterOrder:'99991991'}
        await say('share purchase','업무 확인',counter.receipt(foreign,false),'확정 후 다음 주로')
        const purchase=stage.querySelector('dialog')
        if(purchase.scrollHeight>purchase.clientHeight+1)throw Error('The share purchase hides its confirmation buttons')
        if(getComputedStyle(purchase.querySelector('.payment+dd small')).display!=='block')
          throw Error('The conversion note runs into the total')
        for(const kind of ['BuyHoard','SellHoard']){
          const result={kind,title:'주화 비축',target:'표준 주화',before:'500',value:'100',field:'비축 액면',
            price:'100',fee:'10',total:kind==='BuyHoard'?'110':'90',cashAfterOrder:kind==='BuyHoard'?'390':'590'}
          await say(kind,'업무 확인',counter.receipt(result,false),'확정 후 다음 주로')
        }
        const row={title:'공매도',target:right,field:'청약 수량',value:'3',before:'500',week:28,balance:'490',closedLot:9}
        for(const kind of ['TakeUpRight','SellShort']) for(const instant of [true,false]) await say(kind,'업무 확인',counter.receipt({...row,kind},instant),instant?'즉시 처리':'확정 후 다음 주로')
        for(const projection of [['대륙 0 현금 100000000 → 99998990'],[]]){
          await say('bank order','은행 주문 확인',counter.receipt({...row,kind:'RedeemFundUnits',bank:0,projection},false),'확정 후 다음 주로')
          if(projection.length&&!stage.textContent.includes('999,989\u00a0gold 90\u00a0silver'))throw Error('split currency unit')
        }
        const done2={...row,bank:0,detail:'4좌 중 2좌 환매',position:'주간 정산 기준 펀드 좌수 4 → 2'}
        await say('bank result','은행 주문 처리 결과',counter.bankResult(done2),'닫기')
        stage.innerHTML='<p>'+counter.summary(done2)+'</p>';await look('ledger line')
        out.ledger=stage.innerText

        stage.dataset.view='insights'
        const kinds=['CropFailure','WorkedOutMine','NewRoad','Boom','StateDecision','Contract','Bankruptcy','FraudDetected','OfficeRelease','Disclosure','RedFlag','FraudRumour','ContractBroken']
        const sale={from:0,name:'x',total:'90',fills:[{price:'30'}]}
        const library={...v,atlas:{nodes:[{id:0,name:'Melfaval',continent:0},{id:1,name:'Ashford'}]},goods:[{good:1}],
          ledger:[{...sale,receipt:1,orderWeek:3,side:'buy'},{...sale,receipt:2,orderWeek:60,side:'sell'},{...sale,receipt:3,orderWeek:60,side:'sell',from:1}],
          knownQuotes:[{node:0,currency:0,weeksAgo:0,prices:[{good:1,price:'3'},{good:9,price:'4'}]},{node:1,currency:1,weeksAgo:3,prices:[{good:1,price:'5'}]}],
          insights:{economy:[1,0].map(quarter=>({group:3,region:'Ashford Vale',year:1,quarter,metric:'인구 가중 모형 고용률(만분율)',amount:'9100'})),
            reports:[true,false].map(owned=>({group:3,owned,year:1,quarter:owned?2:0,cash:'5',loans:'6',bonds:'7'})),
            news:kinds.map((kind,i)=>({week:4,continent:0,kind,paper:['Gazette','Optimist','Pessimist'][i%3],tone:['positive','negative','neutral'][i%3],subject:i%2?7:null})),
            history:[{turn:2,place:0,kind:'Boom'}],routes:[{from:0,to:1,arrival:30}]}}
        const insights=createInsights({stage,button,byId,safe,number,label,trips:{site:(_,id)=>nodes[id].name},atlas:{place:x=>x,area}})
        for(const state of [library,{...library,journey:{active:true}},{...library,ledger:[],knownQuotes:[],insights:{economy:[],reports:[],news:[],history:[],routes:[]}}])
          for(let tab=0;tab<10;tab++){
            insights.click(byId('reportTab'+tab)??{closest:()=>({id:'reportTab'+tab})});insights.render(state);await look('library '+tab)
            while(byId('reportNext')&&!byId('reportNext').disabled){insights.click(byId('reportNext'));insights.render(state);await look('library '+tab+' next')}
          }
        insights.reset();insights.click({closest:()=>({id:'reportTab5'})})
        const coinage={...library,money:{cash:'500',continent:0,
          standard:{issuer:0,fineness:990,qualityBps:9500,trustBps:9000,premiumBps:250},
          supply:{target:'10000',circulating:'8500',gap:'1500',issued:[{issuer:0,fineness:990,amount:'8500'}]},
          nations:[{nation:0,solith:'27',argen:'38',bullionTarget:'5030',minted:'500',mintGain:'503',spentOnMetal:'257',
            credit:{coinBps:8500,fiscalBps:8000,debased:true,recoining:true,paused:true}}]}}
        insights.render(coinage)
        await look('M3 coinage reports')
        expectText('990‰','85 gold','5 gold 3 silver','2 gold 57 silver')
        assertRendered(stage.querySelector('meter'))
        insights.click(byId('reportNext'));insights.render(coinage)
        await look('M3 coinage credit')
        expectText('80%')
        insights.showMacro([{kind:'world',releases:[{year:2,quarter:1,lines:[{key:'gdp',unit:'coins',value:'194634720'}]}],
          calendar:[{year:2,quarter:0,status:'Running',release_week:106},{year:1,quarter:0,status:'NoFigures'}]}])
        insights.render(library);await look('M3 macro publication')
        expectText('1,946,347 gold 20 silver')
        const period=byId('macroPeriod')
        const width=period.offsetWidth
        period.style.maxWidth='none'
        if(period.offsetWidth>width+1)out.cut['Period or publication status']='M3 macro publication'
        period.style.maxWidth=''
        insights.market(1);insights.render(library);await look('library prices of one town')

        stage.dataset.view='story'
        window.names43={goodName:x=>x,placeName:x=>x}
        window.translate43=()=>'번역하지 않아야 합니다'
        const story=createStory({stage,button,byId,safe,number})
        story.menu();await look('scenarios')
        const text='Deliver the {hand_tools} order to k0n0r0c0.'
        const deal={id:'a',deadline_week:6,text}
        const chapter=(id,ended)=>({id,ended,intro:text,events:[{text,coins:0},{text,coins:100}],objectives:[{text,done:true,done_week:3},{text,done:ended,done_week:9}],
          contracts:[deal,{...deal,accepted:true},{...deal,accepted:true,delivered:true},{...deal,expired:true}],
          statement:{weeks:3,start_coins:'500',revenue:'9',costs:{purchases:'1',travel:'2',protection:'3',losses:'4',other:'5'},end_coins:'6',holdings:'7',net_profit:'-8'}})
        for(const id of [1,2,3]) for(const ended of [false,true]){
          story.render({story:chapter(id,ended)},'')
          await look('chapter '+id+(ended?' end':''))
          if(ended){
            for(const column of stage.querySelectorAll('.storyPages>div')){
              const summary=column.querySelector('summary')
              if(!summary||summary.getBoundingClientRect().bottom>column.getBoundingClientRect().bottom+1)
                throw Error('hidden final record in chapter '+id+' at '+innerWidth+': '+summary?.textContent)
              summary.click()
              if(!summary.parentElement.open)throw Error('inaccessible final record')
            }
            const explanation=[...stage.querySelectorAll('summary')].find(el=>el.textContent.includes('How net profit'))
            if(!explanation)throw Error('missing net profit definition')
            if(!explanation.parentElement.open)explanation.click()
            if(!/local wallet.*all wallets and deposits.*starting continent.*face value/s.test(explanation.parentElement.innerText))
              throw Error('missing balances or valuation in the final accounts')
            await look('chapter '+id+' records')
          }
        }
        if(stage.querySelector('[data-opening]'))throw Error('art displaced the final accounts')
        for(const id of [1,2,3]){
          story.render({story:{...chapter(id,false),events:[]}},'')
          await look('opening '+id)
          const progress=stage.querySelector('.storyPages progress')
          if(progress?.value!==1||progress.max!==2)throw Error('incorrect goal count')
          const image=stage.querySelector('[data-opening]')
          if(!image||!getComputedStyle(image).backgroundImage.includes(['stall','finance','gate'][id-1]+'-pixel'))throw Error('chapter scene '+id)
        }
        const accounts=chapter(1,true)
        accounts.contracts=[{...deal,delivered:true}]
        accounts.objectives=['Make a profit on your first sale.',text,'Earn 1,000 gold of net profit.']
          .map(text=>({text,done:true,done_week:9}))
        story.render({story:accounts},'')
        stage.querySelector('.storyPages>div:first-child details:last-child').open=true
        await look('net profit and goals')
        for(const pane of stage.querySelectorAll('.storyPages>div')){
          if(pane.scrollHeight>pane.clientHeight+1 || pane.scrollWidth>pane.clientWidth+1)
            throw Error('Goals, net profit calculation and statement must fit at '+innerWidth)
        }
        const lost=chapter(1,true);lost.objectives[1].done=false
        story.render({story:lost},'');await look('chapter lost')

        const extras=createPreferences({stage,button,byId})
        const shut=()=>byId('dismiss').click()
        for(const screen of ['map','city','board','market']){stage.innerHTML='';extras.advice(screen,v);await look('advice '+screen);shut()}
        extras.advice('map',{...v,journey:{active:true,remaining:1}});await look('advice on the road');shut()
        extras.advice('insights',v);await look('advice library');shut()
        for(const story of [{ended:true,contracts:[]},{contracts:[{accepted:true}]},{contracts:[]}]){extras.advice('story',{...v,story});await look('advice story');shut()}
        for(let group=0;group<8;group++){stage.innerHTML='<input id="group" value="'+group+'">';extras.advice('services',v);await look('advice services '+group);shut()}
        for(const [pressed,operation] of [['true',''],['false','MoveCargo'],['false','x']]){
          stage.innerHTML=`<button id="overview" aria-pressed="${pressed}"></button><input id="operation" value="${operation}">`
          extras.advice('company',v);await look('advice company');shut()
        }
        stage.innerHTML='';extras.guide();await look('guide 1')
        for(let i=2;i<6;i++){byId('guideNext').click();await look('guide '+i)}
        shut();extras.settings();await look('settings');shut()

        // Mount the production desk against a two-town wire fixture. The route
        // comparison and settlement details are built by the production atlas.
        const towns=[{id:0,name:'Aurelia',level:0,kind:'city',continent:0,x:20,y:50,parent:-1},
          {id:1,name:'Ashford',kind:'city',continent:0,x:35,y:48,parent:-1,specialties:['Cheese@low']}]
        const doors=Array.from({length:7},(_,id)=>({id,key:'Mill',node:0,ask:'50'}))
        const routeView={...v,city:'Aurelia',balance:'50000',goods:[],holdings:{cart:[],facilities:doors},
          atlas:{nodes:towns,localListings:[],routes:[{from:0,to:1,turns:2,terrain:0}]},
          journey:{active:false,localContinent:0,wallets:['50000'],place:{tile:0}},ledger:[],board:{requests:[],lot:null},
          knownQuotes:[{node:1,currency:0,weeksAgo:1,seenWeek:26,prices:[{good:1,price:'5030'}]}]}
        window.names43.places=new Map()
        window.names43.facilityName=x=>x
        window.gamePort={
          connect:async()=>true,
          async rpc(op,payload){
            if(['readSlot','readLarge','readStory'].includes(op))return false
            if(op==='freeEras')return [1,2,3,4]
            if(op==='start')return routeView
            if(op==='storyStart')return {...routeView,story:chapter(1,true),ledger:[{action:'contract',orderWeek:27,balance:'99984976'}]}
            if(op==='geography')return {nodes:towns,baseFees:[5030],goods:[null,'Cheese@low']}
            if(op==='mapRoutes')return [{edges:[0],cost:'6020',nextCost:'5030'}]
            const quote={weeks:2,arrivalWeek:29,guards:0,insurance:0,affordable:true}
            if(op==='previewTravel')return {...quote,to:1,baseWeeks:2,fee:5030,passage:0,feeCurrency:0,toll:0,tollCurrency:0}
            if(op==='previewPlannedJourney'){
              window.planRequest=payload
              // A tie can put the recommendation on a different card from the leading criterion.
              const safety=payload.order?.[0]==='safety'
              return {recommended:safety?'time':'cost',ways:['cost','time','safety'].map(way=>({
                ...quote,way,baseFee:safety?300:200,carriage:0,currency:0,tolls:[],encounterChance:531,insurable:true}))}
            }
            throw Error('Unexpected desk RPC: '+op)
          }
        }
        window.checkEnglishDesk=name=>look(name,main)
        window.englishScreenResult=out
      })
      await page.addScriptTag({path:path.join(__dirname,'places.js')})
      await page.addScriptTag({path:path.join(__dirname,'desk.js')})
      await page.locator('#start:enabled').waitFor()
      await page.evaluate(()=>window.checkEnglishDesk('desk title'))
      assert.equal(await page.locator('#startEra option').last().textContent(),'Era 4')
      await page.click('#start')
      await page.click('#site1')
      await page.locator('#plan0').waitFor()
      assert.equal(await page.innerText('#notice'),'Pick a stop to see fares.')
      assert.deepEqual(await page.locator('#nextStop span').allInnerTexts(),['Next 50 gold 30 silver','left to pay 60 gold 20 silver'])
      await page.evaluate(()=>window.checkEnglishDesk('desk route comparison'))
      await page.click('#siteInfo')
      await page.locator('.siteDetails').waitFor()
      assert.match(await page.locator('.siteDetails').innerText(),/50 gold 30 silver/)
      await page.evaluate(()=>window.checkEnglishDesk('desk settlement details'))
      await page.click('#cancel')
      for(const [action,panel] of [['previewPlannedJourney','#ways'],['depart','dialog']]){
        await page.click('#'+action)
        await page.locator(panel).waitFor()
        await page.evaluate(()=>window.checkEnglishDesk('travel quote'))
        if(action==='previewPlannedJourney'){
          assert.match(await page.innerText('#question'),/Aurelia.*Ashford/)
          assert.match(await page.locator('.wayQuote').first().innerText(),/Total due.*Aurelia 2 gold/)
          assert.equal(await page.locator('.wayQuote canvas:visible').count(),0,'no invented route without tiles')
          assert.deepEqual(await page.evaluate(()=>window.planRequest.order),['cost','time','safety'])
          assert.equal(await page.locator('#routePriority option').count(),6)
          await page.selectOption('#routePriority','safety,time,cost')
          await page.locator('#routePriority:focus').waitFor()
          assert.deepEqual(await page.evaluate(()=>window.planRequest.order),['safety','time','cost'])
          assert.deepEqual(await page.locator('.wayQuote').evaluateAll(rows=>rows.map(r=>r.dataset.way)),['safety','time','cost'])
          assert.match(await page.innerText('[data-way="time"]'),/3 gold.*Recommended/)
          assert.doesNotMatch(await page.innerText('[data-way="safety"]'),/Recommended/)
          assert.match(await page.innerText('dialog'),/Small differences in cost or risk count as ties\./)
          await page.evaluate(()=>window.checkEnglishDesk('revised quote'))
        }
        const size=await page.locator(panel).evaluate(el=>[el.scrollHeight,el.clientHeight])
        assert(size[0]<=size[1]+1,action+' clipped at '+viewport.width+'px: '+size)
        assert(await page.locator(panel+' button').evaluateAll(buttons=>buttons.every(el=>
          el.scrollHeight<=el.clientHeight+1 && el.scrollWidth<=el.clientWidth+1)),'Travel button text overflows')
        await page.click('#cancel')
      }
      await page.keyboard.press('F10')
      assert.equal(await page.inputValue('#routePriority'),'safety,time,cost')
      await page.selectOption('#display','1280')
      const dialog=page.locator('dialog.extras')
      assert(await dialog.evaluate(el=>el.scrollHeight<=el.clientHeight+1),'Keep Close visible with settings feedback at '+viewport.width)
      assert.equal(await page.locator('#routePriority option').first().innerText(),'Cost → Time → Safety')
      await page.selectOption('#routePriority','time,safety,cost')
      await page.click('#dismiss')
      await page.click('#previewPlannedJourney')
      await page.locator('#ways').waitFor()
      assert.deepEqual(await page.evaluate(()=>window.planRequest.order),['time','safety','cost'])
      assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('v44-plan4-options')).routePriority),'time,safety,cost')
      await page.click('#cancel')
      await page.click('#city')
      await page.evaluate(()=>window.checkEnglishDesk('desk town'))
      await page.focus('#door5')
      await page.keyboard.press('Tab')
      assert(await page.locator('#door6').evaluate(el=>el===document.activeElement &&
        el.getBoundingClientRect().right<=el.parentElement.getBoundingClientRect().right+1),'Tab must reveal the next facility')
      await page.click('#market')
      await page.locator('#view').waitFor()
      await page.evaluate(()=>window.checkEnglishDesk('desk market'))
      const header=await page.locator('main > header').evaluate(el=>[el.scrollWidth,el.clientWidth])
      assert(header[0]<=header[1]+1,'The market header hides Save at '+viewport.width+'px: '+header)
      await page.click('#home')
      await page.click('#confirmedHome')
      await page.click('#stories')
      await page.click('[data-story="1"]')
      await page.locator('.storyDesk').waitFor()
      await page.keyboard.press('Escape')
      assert(await page.locator('.storyDesk').isVisible(),'Esc must not reopen an ended world')
      for(const id of ['ledger','insights']){
        await page.click('#'+id)
        assert.equal(await page.locator('#map, #city, #market, #depart').count(),0,'No return to an ended world')
        if(id==='ledger'){
          const detail=page.getByRole('cell',{name:'Scenario contract accepted'})
          assert(await detail.isVisible())
          assert(await detail.evaluate(cell=>{
            const balance=cell.nextElementSibling
            const r=document.createRange()
            r.selectNodeContents(balance)
            return ['start','left'].includes(getComputedStyle(cell).textAlign)&&r.getClientRects().length===1
          }),'Keep activity text left aligned and the adjacent balance on one line')
        }
        await page.keyboard.press('Escape')
        assert(await page.locator('.storyDesk #title').isVisible())
      }
      const seen=await page.evaluate(()=>window.englishScreenResult)
      assert.deepEqual(errors,[])
      assert(seen.states>150,'only '+seen.states+' states drawn')
      assert.match(seen.ledger,/Business #3 · 5 shares · about 1\.5 silver a share · expires in week 30/)
      assert.deepEqual([seen.korean,seen.cut],[{},{}],viewport.width+' wide')
      await page.close()
    }
  } finally {await browser.close()}
}
test().then(()=>console.log('English screens: PASS'))

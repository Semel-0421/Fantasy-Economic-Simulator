const assert=require('node:assert/strict')
const test=require('node:test')
const vm=require('node:vm')
const fs=require('node:fs')
const counterSource=['journey.js','counter.js','atlas.js'].map(name=>fs.readFileSync(__dirname+'/'+name,'utf8')).join('\n')+'\n({createCounter,createAtlas})'
function setup(company,english=false,rpc,useAtlas=false,stalls){
  const {createCounter,createAtlas}=vm.runInNewContext(counterSource,{
    window:{english,v44Money:require('./money.js'),gamePort:{rpc,reasonText:code=>'사유 '+code}}
  })
  const stage={},fields={privateBank:{focus(){}},group:{focus(){}},place:{value:'0',focus(){}},placeActions:{}}
  const counter=createCounter({stage,stalls,button:()=>'',byId:id=>fields[id],safe:String,number:String,
    atlas:useAtlas?createAtlas({stage,safe:String}):
      {scenery:v=>v.scene,place:n=>n.replace('Aurelia City','아우렐리아 도시'),area:(level,i)=>english?'Continent '+i:(level==null?'노드':['대륙','나라'][level])+'명'+i}})
  const view={journey:{active:false},balance:'1',holdings:{company,facilities:[]},
    settlement:{market:true,bankBranch:0,places:[{kind:'bank',key:'bank:0',actions:[
      {action:'deposit',code:'needs_company'},{action:'withdraw',code:null}]}]},
    actions:['BankTransfer','Exchange','TakeLoan','RepayLoan'].map(op=>({op,title:op,note:'',options:[
      {label:'입금',args:{lender:0}},{label:'출금',negative:true,args:{lender:0}}]})),
    accounts:[['대출','국가 0 · 주당 3','100',0],['대출','국가 1','998',-2]]}
  const open=id=>{counter.click({id,dataset:{}});counter.render(view);return stage.innerHTML}
  return {counter,view,fields,open,stage}
}
test('direct service forms keep the same local counter and follow the exact guild',()=>{
  const stalls={render:(v,office,id)=>'<span>'+office+(id==null?'':id)+'</span>'}
  const {counter,view,stage,fields}=setup(0,false,null,false,stalls)
  const at=task=>{
    if(!view.actions.some(a=>a.op===task))view.actions.push({op:task,title:task,note:'',options:[]})
    counter.click({dataset:{task}})
    counter.render(view)
    return stage.innerHTML
  }
  assert.match(at('BankTransfer'),/<span>national<\/span>/)
  assert.match(at('Exchange'),/<span>international<\/span>/)
  assert.match(at('BuyPlot'),/<span>land<\/span>/)
  assert.match(at('SellShip'),/<span>shipbroker<\/span>/)
  for(const task of ['BuyBond','SellBond','BuyShare','SellShare','BuyVentureShare','SellVentureShare','BuyShortLicence','SellShort','CoverShort']){
    assert.match(at(task),/<span>national<\/span>/,task)
  }
  view.atlas={}
  view.scene={node:{unifiedExchange:true}}
  assert.match(at('SellBond'),/<span>national<\/span>/)
  assert.match(at('BuyShare'),/<span>exchange<\/span>/)
  assert.doesNotMatch(at('BuyHoard'),/<span>trade<\/span>/)
  view.bankHere={trade:7}
  view.money={hoardCounter:{bank:7,nation:0,saleLimit:'0',sold:'0',left:'0'},feePermille:0,riskPermille:0}
  assert.match(at('BuyHoard'),/<span>trade<\/span>/)
  view.actions.push({op:'JoinGuild',title:'Guild',options:[3,9].map(guild=>({label:'Join',args:{guild}}))})
  fields.choice={value:'0'}
  fields.selection={}
  fields.guildDesk={}
  at('JoinGuild')
  assert.equal(fields.guildDesk.innerHTML,'<span>guild3</span>')
  fields.choice.value='1'
  fields.choice.onchange()
  assert.equal(fields.guildDesk.innerHTML,'<span>guild9</span>')
})
test('listing changes use the published venue without making a second request',()=>{
  const requests=[]
  const {counter,view,fields}=setup(0,false,method=>{requests.push(method);return Promise.resolve({markets:[]})},false,
    {render:(_v,where)=>where})
  view.atlas={}
  view.scene={node:{unifiedExchange:true}}
  fields.choice={value:'0'}
  fields.stockDesk={isConnected:true}
  fields.selection={}
  const options=[1,2,0].map((tradable,venture)=>({label:'Fleet',args:{venture},tradable}))
  view.actions.push({op:'BuyVentureShare',title:'Ships',note:'',options})
  counter.click({dataset:{task:'BuyVentureShare'}})
  counter.render(view)
  assert.deepEqual(requests,[])
  assert.equal(fields.stockDesk.innerHTML,'national')
  fields.choice.value='1'
  fields.choice.onchange()
  assert.equal(fields.stockDesk.innerHTML,'exchange')
  fields.choice.value='2'
  fields.choice.onchange()
  assert.equal(fields.stockDesk.innerHTML,'')
  assert.deepEqual(requests,[])
})
test('company rights submit only the snapshot choice and decimal count',()=>{
  const {counter,view,fields,stage}=setup(null)
  view.actions.push({op:'BuyBond',title:'채권',note:'',options:[]},
    ...['SellBond','BuyShare','SellShare'].map(op=>({op,title:op,note:'',options:[]})))
  counter.reset(5)
  counter.render(view)
  assert.doesNotMatch(stage.innerHTML,/doTakeUpRight/)
  view.actions.push({op:'TakeUpRight',title:'신주인수권 행사',note:'',input:{label:'청약 수량',min:1},
    options:[{label:'시설 #1'},{label:'선단 #2'}]})
  counter.click({dataset:{task:'TakeUpRight',index:'1'}})
  fields.choice={value:'1',focus(){}}
  fields.selection={}
  fields.units={value:'3'}
  counter.render(view)
  assert.match(stage.innerHTML,/doTakeUpRight/)
  assert.equal(fields.selection.innerHTML,'선단 #2')
  assert.deepEqual({...counter.payload()},{op:'TakeUpRight',index:1,value:'3'})
})

test('town renders refusal and targets withdrawal by original option index',()=>{
  const {fields,open}=setup(0)
  open('town')
  assert.match(fields.placeActions.innerHTML,/disabled/)
  assert.match(fields.placeActions.innerHTML,/needs_company/)
  assert.match(fields.placeActions.innerHTML,/data-task="BankTransfer" data-index="1"/)
})
test('company gate excludes exchange and accepts company zero',()=>{
  for(const company of [null,0]){
    const {counter,view,open}=setup(company)
    counter.reset(1)
    counter.render(view)
    const html=open('')
    assert.equal(html.includes('needs_company'),company===null)
    assert.doesNotMatch(html,/<button id="doExchange"[^>]*disabled/)
    assert.match(html,/국립은행 #0/)
    const accounts=open('accounts')
    assert.match(accounts,/국립은행 #0/)
    assert.match(accounts,/민간은행 #1/)
    assert.match(accounts,/9 골드 98 실버/)
    assert.match(accounts,/현지 현금<\/dt><dd>0골드 1실버/)
  }
})

test('town uses exact facility and guild IDs and clears its actions in transit',()=>{
  const {fields,view,open}=setup(0)
  view.holdings.facilities.push({id:0,key:'mill',ask:'9'})
  view.actions.push({op:'JoinGuild',options:[{args:{guild:9}},{args:{guild:3}}]})
  view.settlement.places=[
    {key:'facility:0',kind:'facility',actions:[{action:'buyFacility',code:null}]},
    {key:'guild:3',kind:'guild',actions:[{action:'joinGuild',code:null}]}]
  open('town')
  assert.match(fields.placeActions.innerHTML,/data-facility="0"/)
  fields.place.value='1'
  fields.place.onchange()
  assert.match(fields.placeActions.innerHTML,/data-task="JoinGuild" data-index="1"/)
  view.settlement=null
  assert.doesNotMatch(open('town'),/id="placeActions"/)
})

test('private bank details follow the local branch and keep lender IDs distinct',()=>{
  const {fields,view,open,stage,counter}=setup(0)
  assert.doesNotMatch(open('accounts'),/민간은행<\/option>/)
  const bank={bank:1,lender:-2,nation:1,postal:true,terms:[[6,'90']],rights:[[12,'3','15000']],sharePriceE4:'20775',
    deposit:'9007199254740993',loanRoom:'0',fundValue:'300',feePermille:4,
    units:'1',unitsValue:'120',shares:'3',dividend:'8'}
  view.privateBanks=[bank,{...bank,bank:7,lender:-8,postal:false,local:true,branch:true}]
  assert.match(open('accounts'),/우편은행 #1/)
  fields.group.onchange({target:{value:'9'}})
  assert.match(stage.innerHTML,/selected>나라명1 · 무역은행 #7/)
  assert.match(stage.innerHTML,/90,071,992,547,409 골드 93 실버/)
  assert.match(stage.innerHTML,/7주차 · 90 실버/)
  assert.match(stage.innerHTML,/13주차 · 3주 · 주당 1\.5 실버/)
  assert.match(stage.innerHTML,/2\.0775 실버/)
  bank.orders=[{op:'OpenTermDeposit',title:'정기예금 가입 · 6주 · 공시 연 2.35%',field:'예치액'}]
  fields.bankOrder={value:'0'}
  fields.bankInput={}
  fields.privateBank.onchange({target:{value:'0'}})
  assert.match(stage.innerHTML,/selected>나라명1 · 우편은행 #1/)
  assert.match(stage.innerHTML,/공시 연 2\.35%/)
  assert.match(fields.bankInput.innerHTML,/실제 이자/)
  assert.match(fields.bankInput.innerHTML,/data-money-minimum="1" placeholder="1 실버"/)
  const quote={...bank.orders[0],kind:'OpenTermDeposit',bank:1,target:'우편은행',before:'1',projection:[]}
  assert.match(counter.receipt(quote,false),/공시 연 2\.35%/)
})

test('bank orders send only the selected bank, option and exact input',()=>{
  const {fields,counter}=setup(0)
  fields.bankOrder={dataset:{bank:'0'},value:'3'}
  fields.units={value:'9007199254740993'}
  assert.deepEqual({...counter.payload()},{bank:0,index:3,value:'9007199254740993'})
  fields.units={value:'50 gold 30 silver',dataset:{moneyMinimum:'1'}}
  assert.deepEqual({...counter.payload()},{bank:0,index:3,value:'5030'})
  fields.units.value='5030'
  assert.throws(()=>counter.payload(),/금액/)
  delete fields.units
  assert.deepEqual({...counter.payload()},{bank:0,index:3})
  const row={bank:0,title:'환매',kind:'RedeemFundUnits',target:'무역은행 #0',before:'9',
    projection:['대륙 0 현금 9 → 12'],week:8,balance:'10',detail:'4좌 중 2좌 환매',position:'펀드 좌수 4 → 2'}
  assert.match(counter.receipt(row,false),/대륙명0 현금 0골드 9실버 → 0골드 12실버/)
  assert.match(counter.summary({title:'우편환 · Aurelia City 1-1 #8 · 수수료 10‰',target:'국가 0 · 교역 #-1'}),
    /우편환 · 아우렐리아 도시 1-1 #8 · 수수료 10‰ · 노드명0 · 교역$/)
  assert.match(counter.summary({title:'우편환 · A &amp; B #8',target:'국가 5 · 교역 #-2'}),/우편환 · A & B #8 · 노드명5 · 대륙 간 교역$/)
  assert.match(counter.summary({title:'도로 포장',target:'Aurelia City 1-1 방면 · 300 코인'}),/· 아우렐리아 도시 1-1 방면 · 3 골드/)
  assert.match(counter.bankResult(row),/정산 후 현금.*0골드 10실버/)
  assert.match(counter.summary(row),/4좌 중 2좌 환매.*펀드 좌수 4 → 2/)
})

function bidForm(funds,lot){
  const {counter,view,fields}=setup(0)
  view.actions.push({op:'Bid',title:'경매 입찰',note:'',...funds,
    input:{key:'amount',label:'입찰액',min:1},options:[
      {label:'시설 #2 · 최소 501 코인 · 내 입찰 500 코인',args:{facility:2},reserve:'500',minimum:'501',next:{weeks:2,reserve:'450'},...lot}
    ]})
  fields.choice={value:'0',focus(){}}
  fields.units={dataset:{}}
  fields.selection={}
  fields.bidTotal={}
  counter.reset(4)
  counter.render(view)
  return {counter,fields}
}

for(const [name,funds] of [['null',{available:null}],['missing',{}],['numeric',{available:1}],['fractional',{available:'0.5'}]]){
  test('auction still totals the bid with '+name+' funds',()=>{
    const {fields}=bidForm(funds,{arrears:'1'})
    assert.match(fields.selection.innerHTML,/인출 가능 예금 —/)
    assert.equal(fields.bidTotal.textContent,'마감 시 필요액 5 골드 2 실버')
    fields.units.value='6 골드'
    fields.units.oninput()
    assert.equal(fields.bidTotal.textContent,'마감 시 필요액 6 골드 1 실버')
  })
}

test('auction distinguishes unknown arrears from zero and totals only known amounts',()=>{
  for(const lot of [{},{arrears:null},{arrears:'0x10'}]){
    const {counter,fields}=bidForm({available:'-25'},lot)
    assert.match(fields.selection.innerHTML,/현재 현금 부족분 —/)
    assert.match(fields.bidTotal.textContent,/^마감 시 필요액 5 골드 1 실버 · 부족분 미포함 · .*자금이 부족/)
    assert.equal(counter.payload().value,'501')
  }
  const {fields}=bidForm({},{arrears:'0'})
  assert.match(fields.selection.innerHTML,/현재 현금 부족분 0 실버/)
  assert.equal(fields.bidTotal.textContent,'마감 시 필요액 5 골드 1 실버')
})

test('auction coverage updates in silver without blocking bids above available funds',()=>{
  const {counter,fields}=bidForm({available:'9007199254740992'},{arrears:'1'})
  assert.match(fields.selection.innerHTML,/현재 최저가 5 골드.*2주 후 4 골드 50 실버/)
  assert.match(fields.selection.innerHTML,/현재 현금 부족분 1 실버/)
  assert.equal(fields.units.value,'5 골드 1 실버')
  const enter=value=>{
    fields.units.value=value
    fields.units.oninput()
    return fields.bidTotal.textContent
  }
  assert.equal(enter('90,071,992,547,409 골드 91 실버'),'마감 시 필요액 90,071,992,547,409 골드 92 실버')
  assert.match(enter('90,071,992,547,409 골드 92 실버'),/93 실버.*자금이 부족.*입찰할 수 있습니다/)
  assert.equal(counter.payload().value,'9007199254740992')
  assert.doesNotMatch(enter('5 골드'),/필요액/)
  assert.throws(()=>counter.payload(),/금액/)
})

test('bond forms show and fill the snapshot minimum while keeping exact input digits',()=>{
  const {counter,view,fields,stage}=setup(0)
  view.actions.push(...['BuyBond','SellBond','BuyShare','SellShare'].map(op=>({op,title:op,note:'',
    options:[{label:'국채 · 보유 액면 5030'}],input:{key:'amount',label:'액면 금액',min:100}})))
  fields.choice={value:'0',focus(){}}
  fields.selection={}
  const english={window:{},localStorage:{getItem:()=>'{"language":"en"}'},
    MutationObserver:class{observe(){}},document:{documentElement:{},body:{nodeType:0}}}
  vm.runInNewContext(fs.readFileSync(__dirname+'/english.js','utf8'),english)
  for(const op of ['BuyBond','SellBond']){
    counter.click({dataset:{task:op}})
    counter.render(view)
    const minimumLabel=/<label>([^<]+)<input required id="units"/.exec(stage.innerHTML)[1]
    assert.equal(minimumLabel,'액면 금액 · 최소 1 골드')
    assert.equal(english.window.translateEnglish(minimumLabel),'Face value · at least 1 gold')
    assert.match(stage.innerHTML,/value="1 골드"/)
    assert.match(fields.selection.innerHTML,/보유 액면 50 골드 30 실버/)
    fields.units={value:'90071992547409 골드 93 실버',dataset:{moneyMinimum:'100'}}
    assert.deepEqual({...counter.payload()},{op,index:0,value:'9007199254740993'})
    fields.units.value='99 실버'
    assert.throws(()=>counter.payload(),/금액/)
  }
})

for(const active of [false,true]){
  test(`${active?'planned travel':'a bare road'} keeps personal holdings and publications readable`,()=>{
    const {counter,view,stage}=setup(1)
    view.onTheRoad=true
    view.journey={active}
    view.bankHere={onTheRoad:active,nation:0,nationalBranch:true}
    view.privateBanks=[{bank:3,nation:0,lender:-4,branch:true,local:true,deposit:'109',
      terms:[[6,'91']],transfers:[[12,'92']],rights:[[8,'3']],fundValue:'188',units:'4',unitsValue:'93',
      shares:'2',dividend:'94',sharePriceE4:'15000',advertised:[[6,235]],
      orders:[{op:'TakeLoan',title:'대출 신청'}]}]
    view.shortBook={terms:{},markets:[{continent:0,licensed:true}],positions:[],margins:[]}
    if(active){
      view.actions=[]
    }else{
      view.actions.push({op:'BuyBond',title:'Origin bond order',options:[{label:'Origin bond offer'}]},
        {op:'BuyVentureShare',title:'Origin fleet order',options:[{label:'Origin fleet offer'}]})
    }
    const render=group=>{
      counter.reset(group)
      counter.render(view)
      return stage.innerHTML
    }
    const bank=render(9)
    assert.match(bank,/보통예금<\/dt><dd>1 골드 9 실버/)
    assert.match(bank,/정기예금 만기<\/dt><dd>7주차 · 91 실버/)
    assert.match(bank,/수령 대기 우편환<\/dt><dd>목적지 #12 · 92 실버/)
    assert.match(bank,/보유 좌수<\/dt><dd>4좌/)
    assert.match(bank,/평가액<\/dt><dd>93 실버/)
    assert.match(bank,/보유 은행주<\/dt><dd>2주/)
    assert.match(bank,/최근 수령 배당<\/dt><dd>94 실버/)
    assert.match(bank,/신주인수권 만료<\/dt><dd>9주차 · 3주/)
    assert.match(bank,/공시 정기예금 금리<\/dt><dd>6주 · 2\.35%/)
    assert.doesNotMatch(bank,/현지 지점 있음|현지 창구|대출 신청|<form/)
    assert.doesNotMatch(render(8),/장소 선택|placeActions/)
    assert.doesNotMatch(render(1),/<form|id="doBankTransfer"/)
    assert.match(render(7),/자산·부채 및 보유 내역/)
    const bonds=render(5)
    assert.match(bonds,/증권 시장 공시/)
    assert.doesNotMatch(bonds,/Origin bond|<form/)
    const fleet=render(6)
    assert.match(fleet,/증권 시장 공시/)
    assert.match(fleet,/공매도 면허와 조건/)
    assert.match(fleet,/면허 보유/)
    assert.doesNotMatch(fleet,/Origin fleet|<form/)
  })
}

test('securities publications stay readable on the road without origin trading links',async()=>{
  const {counter,view,fields}=setup(1,false,async method=>{
    assert.equal(method,'securities')
    return {
      markets:[{continent:0,tradable:2,phase:0,facilities:[{id:6,node:8,key:'mill',price:'100',room:2,held:3}]}],
      exchanges:[{continent:0,node:8,nation:2}]
    }
  })
  view.node=8
  view.onTheRoad=true
  view.actions.push({op:'BuyShare',title:'Buy',options:[{args:{facility:6}}]})
  const body={}
  fields.securitiesBoard={open:true,isConnected:true,querySelector:()=>body}
  for(const id of ['securitiesMarket','marketPublication','marketOrderListing','securityListing','securityOffer']){
    fields[id]={}
  }
  counter.reset(5)
  counter.render(view)
  await fields.securitiesBoard.ontoggle()
  assert.match(fields.marketPublication.innerHTML,/시장 국면/)
  assert.match(fields.marketPublication.innerHTML,/현재 위치에서 거래할 수 없습니다/)
  assert.doesNotMatch(fields.marketPublication.innerHTML,/현재 통합 거래소/)
  assert.match(fields.securityOffer.innerHTML,/보유 3주/)
  assert.doesNotMatch(fields.securityOffer.innerHTML,/data-task/)
})

test('requests on a bare road stay readable but cannot be accepted',()=>{
  let listed=[]
  const listing={
    html(rows){listed=rows;return rows.map(q=>q.city).join('')},
    chosen(){return listed[0]},
    bind(){}
  }
  const createJourney=vm.runInNewContext(fs.readFileSync(__dirname+'/journey.js','utf8')+'\ncreateJourney',{
    window:{v44Money:require('./money.js')},createListing:()=>listing
  })
  const stage={querySelector(){return {}}}
  const trips=createJourney({stage,atlas:{place:String},button:(id,text)=>'<button id="'+id+'">'+text+'</button>',
    icon:()=>'',label:r=>String(r.good),number:String,byId:()=>({focus(){}})})
  const request={id:5,city:'Old Market',node:2,turnsAway:1,reward:10,deadline:9,good:1}
  const v={node:0,week:5,journey:{active:false,place:{onTheRoad:true}},
    atlas:{routes:[]},board:{requests:[request],lot:null},goods:[]}
  trips.board(v)
  assert.deepEqual([...listed],[request])
  assert.match(stage.innerHTML,/Old Market/)
  assert.match(stage.innerHTML,/이동 중에는 수락할 수 없습니다/)
  assert.doesNotMatch(stage.innerHTML,/id="previewTake"/)
  assert.equal(trips.payload(),null)
  trips.board({...v,board:{...v.board,lot:{...request,qty:1,bond:2}}})
  assert.match(stage.innerHTML,/진행 중인 계약/)
  assert.doesNotMatch(stage.innerHTML,/id="previewTake"/)
})

test('short positions show per-position proceeds and only one margin per bank',()=>{
  const {counter,view,stage,fields}=setup(0)
  const position={bank:4,continent:0,asset:10,count:2,outstanding:'30',price:'200',notional:'400',
    proceeds:'500',entryPrice:'250',canBorrow:3}
  view.shortBook={positions:[position,{...position,asset:11}],margins:[
    {bank:4,margin:'499',marginRequired:'600',callLine:'500',coverTurn:12,underCallLine:true}
  ],terms:{},markets:[]}
  view.actions.push({op:'SellShort',title:'공매도',note:'면허와 예금 증거금이 필요합니다. 주가가 오르면 손실이 발생합니다.',
    input:{key:'count',label:'수량(주)',min:1},options:[{label:'시설 #10 · 주당 200 · 보유 0주 · 무역은행 #4',max:3}]})
  fields.choice={value:'0',focus(){}}
  fields.selection={}
  fields.units={}
  counter.click({dataset:{task:'SellShort'}})
  counter.render(view)
  assert.equal((stage.innerHTML.match(/증거금 4 골드 99 실버/g)||[]).length,1)
  assert.match(stage.innerHTML,/공매도 대금 5 골드 · 진입 단가 2 골드 50 실버/)
  assert.match(stage.innerHTML,/추가 대차 한도 3주/)
  assert.match(stage.innerHTML,/13주차 진행 시 강제 상환/)
  assert.match(stage.innerHTML,/<h2>공매도<\/h2>/)
  assert.match(stage.innerHTML,/<label>수량\(주\)<input required id="units"/)
  assert.match(fields.selection.innerHTML,/^시설 #10 .*최대 3주$/)
  assert.equal(fields.units.max,3)
})

test('hoard receipt shows the quoted price, fee and exact total',()=>{
  const {counter}=setup(0)
  const row={kind:'BuyHoard',title:'주화 비축 매수',before:'9007199254741993',
    cashAfterOrder:'1000',price:'9007199254740990',fee:'3',total:'9007199254740993'}
  const receipt=counter.receipt(row,false)
  assert.match(receipt,/가격 90,071,992,547,409 골드 90 실버 · 수수료 3 실버/)
  assert.match(receipt,/지불 합계 90,071,992,547,409 골드 93 실버/)
  assert.match(counter.receipt({...row,kind:'SellHoard',price:'100',fee:'3',total:'97'},false),/수령 합계 97 실버/)
  assert.match(counter.summary({...row,target:'국가 0 · 순도 999‰ · 비축 5030 코인'}),/나라명0 · 순도 999‰ · 비축 50 골드 30 실버/)
})

test('a share receipt names both currencies and uses the projected debit, including exchange costs',()=>{
  const {counter}=setup(0)
  for(const kind of ['BuyShare','BuyVentureShare']){
    const row={kind,title:'매수',target:'주당 2638 · 보유 0주',field:'수량(주)',value:'4',before:'20000',
      priceContinent:1,paymentContinent:0,total:'10653',cashAfterOrder:'9347'}
    const html=counter.receipt(row,false)
    assert.match(html,/단가 통화.*대륙명1.*지불 합계.*대륙명0.*<bdi>106 골드<\/bdi> <bdi>53 실버<\/bdi>.*주문 직후 예상 현금.*93골드 47실버/s)
    assert.match(html,/환전 비용 포함/)
    assert.doesNotMatch(html,/105 골드 52 실버/)
    assert.doesNotMatch(counter.receipt({...row,priceContinent:0},false),/환전 비용 포함/)
    assert.doesNotMatch(counter.receipt({kind,before:'20000'},false),/지불 합계|예상 현금/)
    assert.match(counter.summary(row),/주문 전.*보유 0주/)
  }
})

test('the ledger labels prior holdings and distinguishes weekly settlement from an order fill',()=>{
  const {counter}=setup(0)
  assert.match(counter.summary({kind:'SellShare',target:'시설 #0 · 보유 3주'}),/주문 전.*시설 #0 · 보유 3주/)
  for(const kind of ['SellShort','CoverShort','SellVentureShare']){
    const row={kind,value:'1',field:'수량(주)',filled:7,target:'시설 #0 · 보유 7주',detail:'미상환 수량 7주 → 0주'}
    assert.match(counter.summary(row),/주문 전.*보유 7주.*수량\(주\) 1.*주간 정산 전후.*7주 → 0주/)
  }
})

test('the sale notice identifies the order and retained shares without repeating the listing',()=>{
  const {counter}=setup(0)
  const sale={facility:0,requested:8,filled:5,remaining:3,coins:'5030',continent:0}
  assert.equal(counter.saleNotice(sale),'#0 · 8주 중 5주 매도 · 미체결 3주 보유 유지 · 대륙명0 수령액 50 골드 30 실버')
  assert.equal(counter.saleNotice({...sale,requested:5,remaining:0}),'#0 · 5주 중 5주 매도 · 대륙명0 수령액 50 골드 30 실버')
  assert.equal(setup(0,true).counter.saleNotice(sale),'#0 · Sold 5 of 8 shares · Kept 3 shares unsold · Continent 0 proceeds 50 gold 30 silver')
})

test('share sale preview and ledger distinguish buyers and leave the unfilled shares held',()=>{
  const {counter}=setup(0)
  const row={kind:'SellShare',title:'주식 매도',target:'공방',value:'8',field:'수량',before:'1000',
    shareSale:{requested:8,filled:5,toGroup:3,toHouseholds:2,remaining:3,price:'1006',coins:'5030',continent:0}}
  for(const output of [counter.receipt(row,false),counter.summary(row)]){
    assert.match(output,/신청 8주 · 체결 5주/)
    assert.match(output,/회사 3주 · 가계 2주/)
    assert.match(output,/미체결 3주 보유 유지/)
    assert.match(output,/주당 10 골드 6 실버/)
    assert.match(output,/대륙명0 수령액 50 골드 30 실버/)
  }
  const full={...row,shareSale:{...row.shareSale,requested:5,remaining:0}}
  assert.doesNotMatch(counter.summary(full),/보유 유지/)
  const english=setup(0,true,undefined,true).counter
  for(const output of [english.receipt(row,false),english.summary(row)]){
    assert.match(output,/Requested 8 shares · Filled 5 shares · Company 3 shares · Households 2 shares/)
    assert.match(output,/Kept 3 shares unsold · Per share 10 gold 6 silver · Continent 0 proceeds 50 gold 30 silver/)
  }
})

test('company publications show owners and stopped holdings, and link only available orders',async()=>{
  const {counter,view,fields}=setup(1,true,async()=>({
    markets:[{continent:0,tradable:1,phase:0,facilities:[]}],exchanges:[],
    companies:[
      {company:6,node:8,continent:0,kind:'JointStock',state:'Open',price:'105',held:'3',bondFace:'0',venue:true,
        owners:[{holder:{Merchant:4},amount:'9007199254740993',permille:750}]},
      {company:7,node:9,continent:0,kind:'JointStock',state:'WindingUp',price:null,held:'4',bondFace:'300',venue:false,owners:[]}
    ]
  }))
  view.actions.push({op:'BuyCompanyShare',title:'상회 주식 매수',options:[{args:{company:9}},{args:{company:6}},{args:{company:7}}]})
  const body={}
  fields.securitiesBoard={open:true,isConnected:true,querySelector:()=>body}
  for(const id of ['securitiesMarket','marketPublication','marketOrderListing','companyPublication','companyListing','companyOffer'])fields[id]={}
  counter.reset(5)
  counter.render(view)
  await fields.securitiesBoard.ontoggle()
  assert.match(fields.companyPublication.innerHTML,/Companies.*Company #6.*Company #7/s)
  assert.match(fields.companyOffer.innerHTML,/Merchant #4.*9,007,199,254,740,993 shares.*75%/s)
  assert.match(fields.companyOffer.innerHTML,/data-task="BuyCompanyShare" data-index="1"/)
  fields.companyListing.value='1'
  fields.companyListing.onchange()
  assert.match(fields.companyOffer.innerHTML,/Winding up.*Trading stopped.*4 shares.*3 gold/s)
  assert.doesNotMatch(fields.companyOffer.innerHTML,/data-task/)
})

test('company orders preserve exact quantities and label post-settlement holdings',()=>{
  const {counter,view,fields,stage}=setup(1,true)
  const amount='9007199254740993'
  for(const op of ['BuyCompanyShare','SellCompanyShare']){
    const title=op.startsWith('Buy')?'상회 주식 매수':'상회 주식 매도'
    const target='상회 #6 · 주당 105 · 보유 9007199254740993주'
    view.actions.push({op,title,note:'',input:{key:'count',label:'수량(주)',min:1},options:[{label:target,args:{company:6}}]})
    fields.choice={value:'0',focus(){}}
    fields.selection={}
    fields.units={value:amount}
    counter.click({dataset:{task:op,index:'0'}})
    counter.render(view)
    assert.match(stage.innerHTML,/<label>Number of shares<input/)
    assert.deepEqual({...counter.payload()},{op,index:0,value:amount})
    const row={kind:op,title,target,args:{company:6},value:amount,before:'900',field:'수량(주)'}
    assert.match(counter.receipt(row,false),/Requested.*9,007,199,254,740,993 shares.*advance one week/s)
    const outcome={...row,companyTrade:{company:6,requested:amount,before:amount,after:'1'}}
    assert.match(counter.summary(outcome),/Holdings before and after weekly settlement.*9,007,199,254,740,993 shares → 1 share/)
    assert.doesNotMatch(counter.summary(outcome),/Filled/)
  }
})

test('company quote uses signed engine cash movements across currencies',()=>{
  const {counter}=setup(0,true)
  const row={kind:'SellCompanyShare',target:'상회 #6 · 주당 105 · 보유 9주',value:'2',before:'500',
    companyQuote:{unitPrice:'105',priceContinent:1,cashAfter:'500',cashContinent:0,includesQueued:false,
      changes:[{continent:1,coins:'9007199254740993'}]}}
  const shown=counter.receipt(row,false)
  assert.match(shown,/Per share.*Continent 1.*1 gold 5 silver/s)
  assert.match(shown,/Projected proceeds.*Continent 1.*90,071,992,547,409 gold 93 silver/s)
  assert.match(shown,/Projected cash after order.*Continent 0.*5 gold/s)
  const queued=counter.receipt({...row,companyQuote:{...row.companyQuote,unitPrice:null,includesQueued:true,changes:[]}},false)
  assert.match(queued,/Projected cash after queued orders/)
  assert.doesNotMatch(queued,/Projected proceeds|Filled/)
  const buy=counter.receipt({...row,kind:'BuyCompanyShare',companyQuote:{...row.companyQuote,changes:[{continent:0,coins:'-205'}]}},false)
  assert.match(buy,/Projected debit.*Continent 0.*2 gold 5 silver/s)
})

test('assets link outstanding share changes and rights in exercise order',()=>{
  const {counter,view,open,fields}=setup(0,true)
  view.shareHoldings=[{venture:false,asset:94,continent:0,held:'2',price:'105',outstanding:'108',change:1,
    history:[{week:18,change:1,shares:'8',before:'100',after:'108'}],
    rights:[{week:25,count:'2',priceE4:'1025000'},{week:32,count:'5',priceE4:'1000000'}]}]
  view.loanMargin=[{continent:0,shortfall:'930',saleWeek:41}]
  const html=open('accounts')
  assert.match(html,/Loan collateral shortfall.*9 gold 30 silver.*week 41/s)
  assert.match(html,/Equity holdings and rights.*Facility #94.*Outstanding.*108 shares/s)
  assert.match(html,/Paid issue.*100 shares → 108 shares.*Ownership retained without subscribing 92\.59%/s)
  assert.match(html,/Exercise first.*2 shares.*Week 25.*5 shares.*Week 32/s)
  fields.group.onchange({target:{value:'5'}})
  assert.match(open(''),/Equity holdings and rights/)
  fields.group.onchange({target:{value:'6'}})
  assert.doesNotMatch(open(''),/Facility #94/)
})


test('outdated lobbying snapshots preserve usable policy indices and suppress currency issuance',()=>{
  const {counter,view,stage,fields}=setup(0)
  view.actions.push({op:'Lobby',title:'로비',options:[
    {label:'Old currency issuance',args:{policy:3}},
    {label:'Current tax policy',args:{policy:0}},
  ]})
  fields.choice={value:'1'}
  fields.selection={}
  counter.click({dataset:{task:'Lobby',index:'1'}})
  counter.render(view)
  assert.doesNotMatch(stage.innerHTML,/Old currency issuance/)
  assert.match(stage.innerHTML,/<option value="1" selected>Current tax policy/)
  assert.equal(counter.payload().index,1)
})

const assert=require('node:assert/strict')
const fs=require('node:fs')
const vm=require('node:vm')
const window={v44Money:require('./money.js')}
const context=vm.createContext({window})
for(const file of ['journey.js','banking.js'])vm.runInContext(fs.readFileSync(__dirname+'/'+file,'utf8'),context)
const {offices,tickets,fill}=window.v44Banking
const here={nation:0,nationalBranch:false,nationalOpen:false,postal:0,trade:4,postalBranch:false,
  tradeBranch:false,postOffice:true,orderFeePermille:8,mainBank:4,policyRateBps:240,policyRoom:'60',
  custody:'9500',destinations:[15,45]}
const banks=[{bank:4,branch:false,main:true,credit:{loanRateBps:520},deposit:'1800',orders:[]},
  {bank:0,branch:false,postal:true,deposit:'9007199254740993',orders:[
    {op:'PrivateBankTransfer'},{op:'SendMoneyOrder',arg:15},{op:'SetMainBank'},{op:'SendMoneyOrder',arg:45}]}]
const view={bankHere:here,privateBanks:banks,journey:{active:false}}
assert.deepEqual(Array.from(offices(view),s=>s.key),['post'])
assert.deepEqual(Array.from(tickets(banks[1],true),x=>x.index),[1,3])
assert.deepEqual(Array.from(tickets(banks[1],false),x=>x.index),[0,1,2,3])
here.postOffice=false
assert.equal(offices(view).length,0)
here.nationalBranch=true
here.tradeBranch=true
here.postalBranch=true
banks.forEach(b=>b.branch=true)
const city=offices(view)
assert.deepEqual(Array.from(city,s=>s.key),['national','postal','trade'])
assert.equal(city[0].requiresCompany,true)
assert.equal(city[1].bank.bank,0)
assert.equal(city[2].bank.bank,4)
assert.equal(city[2].bank.main,true)
here.nationalOpen=true
assert.equal(offices(view)[0].requiresCompany,false)
assert.equal(offices({...view,board:{onTheRoad:true}}).length,0)
assert.equal(offices({...view,journey:{active:true}}).length,0)
assert.equal(offices({...view,journey:{place:{onTheRoad:true}}}).length,0)
assert.equal(offices({...view,bankHere:null}).length,0)
const chapter={story:{id:2},settlement:{bankBranch:0},holdings:{company:null},journey:{active:false}}
assert.equal(offices({...chapter,settlement:{bankBranch:null}}).length,0)
assert.equal(offices({...chapter,journey:{active:true}}).length,0)
assert.equal(offices({...chapter,story:{id:2,ended:true}}).length,0)
const branch=offices(chapter)
assert.deepEqual(Array.from(branch,item=>item.key),['national'])
assert.equal(branch[0].requiresCompany,true)
const [menu,info]=window.v44Banking.directory(chapter,branch,branch[0],{
  button:(id,title,disabled)=>disabled?'locked':title,place:()=>'',number:String})
assert.match(menu,/국립은행.*상회 필요/)
assert.match(info,/상회가 필요합니다.*locked/)
assert.doesNotMatch(menu+info,/undefined|NaN|0 실버|0%|우편은행|우체국|무역은행/)
assert.equal(offices({...chapter,holdings:{company:0}})[0].requiresCompany,false)
console.log('PASS local offices, absent branch, eligibility, bank zero and original order indices')
const partial={kind:'SellShare',shareSale:{requested:10,filled:7,remaining:3,coins:'560'}}
assert.match(fill(partial,true),/예상 체결.*7주 \/ 10주/)
assert.match(fill(partial,false),/실제 체결.*7주 \/ 10주/)
// Net holdings can also change during weekly settlement. They are not order fills.
for(const kind of ['SellVentureShare','SellShort','CoverShort']){
  for(const filled of [0,1,6])assert.equal(fill({kind,value:'6',filled},false),'')
}
assert.equal(fill({kind:'SellShare',value:'3',filled:3},false),'')
assert.match(fill({kind:'SellShare',shareSale:{requested:3,filled:3}},false),/3주 \/ 3주/)
assert.equal(fill({kind:'SellBankShare',value:'15',position:'20 → 5'},false),'')
assert.equal(fill({kind:'SellShare',value:'10',before:'0',balance:'700'},false),'')
assert.equal(fill({kind:'BuyHoard',value:'10',total:'530'},true),'')
assert.equal(fill({kind:'SellShort',value:'0',filled:0},false),'')
assert.equal(fill({kind:'SellShort',value:'5',filled:6},false),'')
console.log('PASS separate estimated and actual fills without inferred quantities')

const stage={dataset:{}},fields=new Map()
let focused
const byId=id=>{
  if(!stage.innerHTML.includes('id="'+id+'"'))return null
  if(!fields.has(id))fields.set(id,{focus(){focused=id},value:'0',dataset:{}})
  return fields.get(id)
}
const api=vm.runInContext(fs.readFileSync(__dirname+'/counter.js','utf8')+'\ncreateCounter',context)({
  stage,byId,button:(id,title,disabled)=>'<button id="'+id+'" '+(disabled?'disabled':'')+'>'+title+'</button>',
  safe:String,number:String,atlas:{place:String,area:(_,i)=>String(i)},stalls:{render:(_,key)=>key}
})
const local={...view,city:'Here',holdings:{},accounts:[],actions:[],bankHere:{...here,postOffice:true}}
const show=()=>{api.render(local);return stage.innerHTML}
function click(id,dataset={}){
  assert(api.click({id,dataset},local),id)
  return show()
}
api.reset()
assert.match(show(),/id="localBanks"/)
assert.match(click('localBanks'),/id="office-trade"/)
const office=click('office-post',{office:'post'})
assert.match(office,/8‰/)
assert.doesNotMatch(office,/우체국 #0/)
Object.assign(banks[1],{loanRoom:'0',advertised:[],terms:[],rights:[],units:0,shares:0,feePermille:1})
for(const item of banks[1].orders)Object.assign(item,{title:item.op,field:item.op==='SendMoneyOrder'?'송금액':''})
fields.set('bankOrder',{value:'1',focus(){},dataset:{bank:'0'}})
const post=click('openOffice')
assert.match(post,/value="1">SendMoneyOrder/)
assert.match(post,/value="3">SendMoneyOrder/)
assert.doesNotMatch(post,/value="0">PrivateBankTransfer|>SetMainBank|펀드 총액|대출 잔액/)
assert.match(post,/우체국.*Here/)
assert.match(fields.get('bankInput').innerHTML,/aria-describedby="amountHelp".*id="amountHelp".*실버/s)
assert.deepEqual({...api.payload()},{bank:0,index:1})
assert(api.back())
assert.match(show(),/id="office-post"[^>]+aria-pressed="true"/)
assert.equal(focused,'openOffice')
const directory=click('bankDirectory')
assert.match(directory,/value="0">PrivateBankTransfer/)
assert.match(directory,/<summary>현지 금융 정보<\/summary>/)
for(const branch of [true,false]){
  local.bankHere.postalBranch=branch
  const choose=n=>{
    const field=fields.get('bankOrder')
    field.value=String(n)
    field.onchange()
    assert.deepEqual({...api.payload()},{bank:0,index:n})
    return byId('bankDesk')?.innerHTML
  }
  show()
  assert.equal(choose(0),branch?'postal':'')
  assert.equal(choose(3),'post')
  assert.equal(choose(2),branch?'postal':'')
}
local.bankHere.postalBranch=true
Object.assign(banks[0],{loanRoom:'0',terms:[],rights:[],units:0,shares:0,feePermille:1})
fields.get('privateBank').onchange({target:{value:'0'}})
assert(api.back())
assert.match(show(),/id="office-post"[^>]+aria-pressed="true"/)
assert.equal(focused,'bankDirectory')
click('office-trade',{office:'trade'})
assert.equal(focused,'office-trade')
assert(api.back())
assert.doesNotMatch(show(),/id="office-post"/)
assert.equal(api.back(),false)
local.actions=[{op:'BuyPlot',title:'토지 매입',note:'',options:[{label:'X'},{label:'Y'}]}]
api.reset(2)
show()
fields.get('choice').value='1'
fields.get('choice').onchange()
click('localBanks')
assert.match(click('closeOffices'),/value="1" selected>Y/)
const bank=banks[0]
bank.orders=[
  {op:'PrivateBankTransfer',field:'입금액',title:'입금',arg:1},
  {op:'OpenTermDeposit',field:'예치액',title:'52주',arg:52},
  {op:'PrivateBankTransfer',field:'출금액',title:'출금',arg:-1}]
local.shortBook={margins:[{bank:0,margin:'2200',marginRequired:'1200'},
  {bank:4,margin:'9007199254740992',marginRequired:'9007199254740993'}]}
api.reset(9)
show()
const selectOrder=n=>{
  fields.get('bankOrder').value=String(n)
  fields.get('bankOrder').onchange()
  return fields.get('bankInput').innerHTML
}
selectOrder(1)
click('localBanks')
assert.match(click('closeOffices'),/value="1" selected>52주/)
assert.match(selectOrder(2),/공매도 증거금/)
assert.equal(fields.get('previewCounter').disabled,true)
assert.doesNotMatch(fields.get('bankInput').innerHTML,/id="units"/)
assert.match(selectOrder(0),/id="units"/)
assert.equal(fields.get('previewCounter').disabled,false)
local.shortBook.margins[1].margin='9007199254741000'
assert.match(selectOrder(2),/7 실버/)
assert.equal(fields.get('previewCounter').disabled,false)
delete local.shortBook
show()
assert.match(selectOrder(2),/은행 사정/)
api.reset(9)
show()
click('localBanks')
local.onTheRoad=true
const moving=show()
assert.match(moving,/보통예금/)
assert.doesNotMatch(moving,/id="bankOrder"|우편환 · 수수료율|id="openOffice"/)
assert.equal(api.back(),false)
delete local.onTheRoad
api.reset()
const noBranch={...local.bankHere,postOffice:false,nationalBranch:false,postalBranch:false,tradeBranch:false}
local.bankHere=noBranch
local.privateBanks=[]
assert.match(click('localBanks'),/id="accountList"/)
assert.match(click('accountList'),/자산·부채 및 보유 내역/)
assert(api.back())
assert.match(show(),/이곳에는 금융 창구가 없습니다/)
assert.equal(focused,'accountList')
assert(api.back())
local.bankHere.onTheRoad=true
assert.equal(offices(local).length,0)
console.log('PASS post-office navigation, order identity, return and engine road status')
delete local.bankHere.onTheRoad
fields.set('securitiesBoard',{querySelector:()=>({})})
for(const fleet of [false,true]){
  const op=fleet?'SellVentureShare':'BuyShare'
  window.english=fleet
  const options=[19,24,1,53,11,0,410].map((id,index)=>({
    args:fleet?{venture:id}:{facility:id},label:'Entry '+index
  }))
  local.actions=[{op,title:op,note:'',options,input:{label:'수량',min:1}}]
  fields.get('choice').value='0'
  const html=click('',{task:op})
  assert.match(html,fleet?/Fleet number/:/시설 번호/)
  const field=byId('shareNumber'),jump=byId('chooseShare')
  const type=value=>{field.value=value;field.oninput()}
  for(const invalid of ['12','#','4.1e2','-1']){
    type(invalid)
    assert.equal(jump.disabled,true)
    assert.equal(byId('previewCounter').disabled,true)
    assert.equal(byId('choice').disabled,true)
    assert(byId('shareHint').textContent)
  }
  type('')
  assert.equal(byId('previewCounter').disabled,false)
  type('0')
  assert.equal(jump.disabled,false)
  assert.equal(jump.dataset.index,'5')
  type('#410')
  assert.equal(jump.dataset.task,op)
  assert.equal(jump.dataset.index,'6')
  type('4')
  assert.equal(jump.disabled,true)
  assert.equal(jump.dataset.index,undefined)
  type('410')
  fields.get('choice').value='6'
  assert.match(click('chooseShare',jump.dataset),/value="6" selected>Entry 6/)
  assert.equal(api.payload().index,6)
  assert.equal(byId('selection').innerHTML,'Entry 6')
  local.onTheRoad=true
  assert.doesNotMatch(show(),/id="shareNumber"/)
  delete local.onTheRoad
}
console.log('PASS exact share number lookup, stale selection lock, on-road restrictions and original order index')

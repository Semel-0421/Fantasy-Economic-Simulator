(() => {
 const groups=['회사','시설','지역','투자','길드']
 const labels=new Map()
 const pick=(key,label,options)=>({key,label,options})
 const amount=(key,label,value=1,min=1)=>({key,label,value,min})
 const modes=['직접 관리','자동 관리']
 const axes=['교역','농업','공업','금융','길드'].map((x,i)=>[i,x])
 const companyActions=()=>{
  const {company,facilities,auctions,uses}=S.ops,here=S.purse.node
  const title=f=>names43.facilityName(f.key)+' #'+f.id
  const owned=facilities.filter(f=>f.owned)
  const local=owned.filter(f=>f.node===here)
  const sale=facilities.filter(f=>!f.owned&&f.node===here&&f.ask!=null)
  const site=(list=local)=>pick('facility','시설',list.map(f=>[f.id,title(f)+' ('+f.level+'단계) · '+(f.owned?townName(f.node):money(f.ask))]))
  const desk=local.length?'':'이곳에 보유한 시설이 없습니다.'
  const empty=owned.length?'':'먼저 시설을 매입하세요.'
  const action=(id,title,note,fields,blocked='',build=v=>({[id]:v}),group='시설')=>({id,title,note,fields,blocked,build,group})
  const current=v=>owned.find(f=>f.id===v.facility)
  const cargo=v=>{
    const goods=v.to_warehouse?S.cargo.cart:S.cargo.warehouses.filter(x=>x[0]===v.facility).map(x=>x.slice(1))
    return [site(),pick('to_warehouse','이동 방향',[[true,'마차 → 창고'],[false,'창고 → 마차']]),pick('good','보유 상품',goods.filter(x=>x[1]>0).map(([id,q])=>[id,good43(id)+' · '+q+'개'])),amount('quantity','수량')]
  }
  return [
   action('FoundCompany','회사 설립',townName(here)+'에 본사를 두고 출자금을 회사로 이전합니다. 보유 시설도 편입됩니다.',
    [pick('focus','주력 분야',axes),amount('cost','출자금 G',NaN,0)],company!=null?'본사 · '+townName(S.ops.headquarters)+'　회사 자금 '+money(S.ops.companyCash)+'　보유 시설 '+owned.length+'곳':'',v=>({FoundCompany:{headquarters:here,...v}}),'회사'),
   action('BuyFacility','시설 매입','현지 매물의 요구액으로 제안합니다. 계약 가능 여부는 검토에서 확인하세요.',
    [site(sale),pick('axis','주력 분야',axes)],sale.length?'':'현재 이곳에 매입 후보가 없습니다.',v=>({BuyFacility:{...v,price:sale.find(f=>f.id===v.facility).ask}}),'회사'),
   action('Bid','경매 입찰',v=>{
     const a=auctions.find(a=>a.facility===v.facility)
     return a?'최저 '+money(a.reserve)+' · 내 입찰 '+money(a.bid)+' · 종료 기준 '+(a.end+1)+'주':'현지 경매만 입찰할 수 있습니다.'
    },[pick('facility','경매 물건',auctions.map(a=>[a.facility,'시설 #'+a.facility+' · 최저 '+money(a.reserve)])),amount('amount','입찰액 G',NaN)],auctions.length?'':'이곳에 경매 물건이 없습니다.',undefined,'회사'),
   action('SetDisclosure','공시 조정','실제 공시 자료에 영향을 줍니다. 적발 위험이 있으며 0으로 조정을 해제합니다.',
    [pick('method','조정 항목',[['FinancingAsOperating','재무 활동을 영업 활동으로'],['InsuranceReserve','보험 준비금']]),amount('amount','금액 G',0,0)],company==null?'회사 설립 후 이용할 수 있습니다.':'',v=>({SetDisclosure:{group:company,...v}}),'회사'),
   action('MoveFacilityCash','운영 자금',v=>'시설 현금 '+money(current(v)?.cash)+' · 인출 시 납부할 세금이 제외됩니다.',
    [site(),pick('direction','방향',[[1,'시설에 입금'],[-1,'시설에서 인출']]),amount('amount','금액 G')],desk,v=>({MoveFacilityCash:{facility:v.facility,amount:v.direction*v.amount}})),
   action('SetFacilityControl','운영 방식',v=>'현재 '+(modes[current(v)?.mode]||'확인 불가'),[site(owned),pick('mode','변경할 방식',modes.map((n,i)=>[i,n]))],empty),
   action('ExpandFacility','시설 확장','시설을 한 단계 확장합니다. 검토에서 지출을 확인하세요.',[site()],desk),
   action('RepurposeFacility','업종 전환','파산 후 인수한 시설에서 입지에 맞는 업종으로 전환합니다.',[site(),pick('def_key','새 업종',uses.map(key=>[key,names43.facilityName(key)]))],desk),
   action('MoveCargo','창고 입출고','현재 위치에 있는 시설의 창고와 마차 사이에서 옮깁니다.',cargo,desk),
   action('SetFacilityRequests','납품 의뢰 설정',v=>'현재 '+(current(v)?.requests?'의뢰 허용':'의뢰 중단'),[site(owned),pick('on','의뢰 게시',[[true,'허용'],[false,'중단']])],empty)
  ]
 }
 const message={
  "The player is not at the facility.":"해당 시설이 있는 거점에서 이용하세요.",
  "Ships are traded at ports.":"항구에서만 선박을 거래할 수 있습니다.",
  "Coins are exchanged only at an international bank.":"국제은행이 있는 거점에서 환전할 수 있습니다.",
  "The amount is too small to exchange.":"환전 금액이 너무 적습니다.",
  "The international banks hold too few of those coins now.":"국제은행의 외화가 부족합니다.",
  "The local households cannot afford the ship.":"현지 매수자의 잔액이 부족합니다.",
  "No one here can pay for it.":"현지 매수자의 잔액이 부족합니다.",
  "No land is for sale here.":"매입 가능한 토지가 없습니다.",
  "The road is already paved.":"이미 포장된 도로입니다.",
  "A road is already being built there.":"공사가 진행 중입니다.",
  "Lobbying is done in the company's name: found it first.":"회사 설립 후에 정책을 요청할 수 있습니다.",
  "The licence needs a year of trading on this exchange.":"거래소의 첫 거래 이후 1년이 지나야 합니다.",
  "The licence needs a deposit at this exchange's bank.":"해당 거래소 은행의 예금이 부족합니다.",
  "The player holds this licence.":"이미 보유한 면허입니다.",
  "There is no such exchange here.":"해당 거래소가 없습니다.",
  "No bank holds the margin here.":"증거금을 맡을 은행이 없습니다.",
  "Short selling needs this exchange's licence.":"거래소 공매도 면허가 필요합니다.",
  "No one lends so many shares.":"대여 가능한 주식이 부족합니다.",
  "The deposit at the exchange's bank does not cover the margin.":"예금이 필요 증거금보다 적습니다.",
  "Not so many shares are for sale.":"매입 가능한 주식이 부족합니다.",
  "The seller asks more.":"판매자의 요구액보다 부족합니다.",
  "The state does not sell this facility.":"국가가 판매하지 않는 시설입니다.",
  'The company is already founded.':'이미 설립한 회사입니다.',

  'The facility cannot grow further.':'최대 규모입니다.',
  'The facility may not change its use.':'업종을 바꿀 수 없는 시설입니다.',
  'That use is not possible here.':'이곳에서는 해당 업종으로 전환할 수 없습니다.',
  'The facility does not hold that much, less this year’s tax.':'세금 유보 후 인출 가능한 금액이 부족합니다.',

  'Facility is not for sale.':'매입할 수 없는 시설입니다.',
  'The bid is below the reserve price.':'최저 입찰가 이상을 입력하세요.',
  'The bid must beat the current one.':'기존 입찰가보다 높게 입력하세요.',
  'The current operator must settle its bills, reserved deliveries and storage fees first.':'기존 운영자의 미정산 거래가 남아 있습니다.',
  'Disclosure adjustments are disabled.':'현재 설정에서 공시 조정은 비활성화되어 있습니다.',
  'Amount exceeds the supported disclosure adjustment.':'조정 가능한 한도를 넘었습니다.',
  'The cart holds none of this good.':'마차에 이 상품이 없습니다.'
 }
 let group='회사',index=0,values={},fields=[],action,review,notice='',context
 const button=(id,t,off=false,cls='btn',active=false)=>'<button type="button" class="'+cls+'" data-biz="'+id+'" '+(off?'disabled ':'')+'aria-pressed="'+active+'">'+esc43(t)+'</button>'
 function reset(){values={};review=null;notice=''}
 function syncFields(){
  const list=()=>typeof action.fields==='function'?action.fields(values):action.fields
  for(let i=0;i<6;i++){
   fields=list()
   const f=fields[i]
   if(!f)break
   if(f.options){
    if(!f.options.some(o=>o[0]===values[f.key]))values[f.key]=f.options[0]?.[0]
   }else if(!(f.key in values))values[f.key]=f.value??f.min??1
  }
  values=Object.fromEntries(fields.map(f=>[f.key,values[f.key]]))
 }
 function field(f){
  const v=values[f.key],attr=' data-field="'+f.key+'" required'
  if(!f.options)return '<label>'+esc43(f.label)+'<input type="number" step="1" min="'+(f.min??1)+'" max="'+(f.max??2147483647)+'" value="'+(Number.isFinite(v)?v:'')+'"'+attr+'></label>'
  const start=Math.floor(Math.max(0,f.options.findIndex(o=>o[0]===v))/5)*5
  const menu=f.options.slice(start,start+5).map(([value,label],i)=>'<option value="'+(start+i)+'" '+(v===value?'selected':'')+'>'+esc43(label)+'</option>').join('')
  const page=f.options.length>5
  return '<label><span>'+esc43(f.label)+(page?' '+(start/5+1)+'/'+Math.ceil(f.options.length/5):'')+'</span><span class="choice44">'+(page?button('prev:'+f.key,'‹',!start,'step44'):'')+'<select'+attr+' '+(!menu?'disabled':'')+'>'+(menu||'<option>선택 항목 없음</option>')+'</select>'+(page?button('next:'+f.key,'›',start+5>=f.options.length,'step44'):'')+'</span></label>'
 }
 function menu(){
  const stamp=JSON.stringify([S.turn,S.pending,S.purse.node])
  if(stamp!==context){context=stamp;reset()}
  const items=[...companyActions(),...extended44()]
  for(const item of items)labels.set(item.id,item.title)
  const list=items.filter(a=>a.group===group)
  action=list[index]
  syncFields()
  const start=Math.floor(index/5)*5
  const tabs=groups.map(g=>button('tab:'+g,g,false,'bizTab',g===group)).join('')
  const rows=list.slice(start,start+5).map((a,i)=>button('item:'+(start+i),(a.id==='FoundCompany'&&S.ops.company!=null?'회사 현황':a.title)+(a.blocked&&a.id!=='FoundCompany'?'　· 조건 미충족':''),false,'entry',start+i===index)).join('')
  const pages=button('back','이전',!start)+'<span>'+(1+start/5)+' / '+Math.ceil(list.length/5)+'</span>'+button('forward','다음',start+5>=list.length)
  const info=S.purse.travel_destination>=0?'도착 후 이용하세요.':S.results?'종료된 시나리오입니다.':action.blocked
  const note=typeof action.note==='function'?action.note(values):action.note
  const blocked=info||fields.some(f=>f.options&&!f.options.length)
  const summary=review?fields.map(f=>row43(f.label,f.options?f.options.find(o=>o[0]===values[f.key])?.[1]:values[f.key])).join(''):''
  const companyView=action.id==='FoundCompany'&&S.ops.company!=null
  const details=companyView?row43('본사',townName(S.ops.headquarters))+row43('회사 자금',money(S.ops.companyCash))+row43('현지 개인 현금',money(S.purse.coins[S.purse.local_continent]))+row43('회사 소속 시설',S.ops.facilities.filter(f=>f.owned&&f.group===S.ops.company).length+'곳')+row43('현지 보유 시설',S.ops.facilities.filter(f=>f.owned&&f.node===S.purse.node).length+'곳'):review?summary+'<p class="badge44">'+(action.id==='Exchange'?'보낸 쪽 잔액 '+money(review.coins[values.from_continent])+' · 받은 쪽 '+money(review.coins[values.to_continent]):'접수분 포함 예상 현금　'+money(review.cash))+'</p>':(info?'':fields.map(field).join(''))+'<p class="help44">'+esc43(info||note)+'</p>'
  const controls=companyView?button('ledger','장부')+button('tab:시설','시설 관리'):review?button('edit','수정')+button('confirm','주문 접수'):button('ledger','장부')+button('preview','주문 검토',!!blocked)
  return '<div class="paper book tour fol43 biz44"><section><h2>'+pic('market')+'사업 관리</h2><div class="tabs44">'+tabs+'</div><div class="items">'+rows+'</div><div class="bottom">'+pages+'</div></section><section><h2>'+pic('receipt')+esc43(action.id==='FoundCompany'&&S.ops.company!=null?'회사 현황':action.title)+(review?' · 확인':'')+'</h2><div class="badge44">'+(S.ops.company==null?'개인 상단':'회사 #'+S.ops.company)+'　·　시설 '+S.ops.facilities.filter(f=>f.owned).length+'곳　·　현금 '+money(S.purse.coins[S.purse.local_continent])+'</div><div class="form44">'+details+'</div><div class="bottom">'+controls+'</div><div class="note44" role="status">'+esc43(notice||(!blocked?'다음 주에 처리됩니다.':''))+'</div></section></div>'
 }
 function redraw(focus){
  if(S.page!=='work')return
  render43()
  if(focus)stage.querySelector(focus)?.focus()
 }
 const focus=id=>'[data-biz="'+id+'"]'
 document.addEventListener('input',e=>{
  const key=e.target.dataset.field
  if(!key||S.page!=='work')return
  const f=fields.find(x=>x.key===key)
  if(!f.options){values[key]=e.target.valueAsNumber;notice='';stage.querySelector('.note44').textContent='다음 주에 처리됩니다.'}
 })
 document.addEventListener('change',e=>{
  const key=e.target.dataset.field
  if(!key||S.page!=='work'||!e.target.matches('select'))return
  const f=fields.find(x=>x.key===key)
  values[key]=f.options[Number(e.target.value)][0]
  notice='';redraw('[data-field="'+key+'"]')
 })
 async function perform(id){
  if(busy||S.page!=='work')return
  const [op,key]=id.split(':')
  if(op==='ledger')return go43('ledger')
  if(op==='edit'){review=null;return redraw(focus('preview'))}
  if(op==='confirm'&&review){
   const order=review
   if(await queue43(order.command,order.label)){
    reset();redraw(focus('preview'))
   }
   return
  }
  if(op==='preview'){
   for(const el of stage.querySelectorAll('[data-field]'))if(!el.reportValidity())return
   const command=action.build({...values})
   const label=action.title+' · '+fields.map(f=>f.options?f.options.find(o=>o[0]===values[f.key])?.[1]:f.label+' '+values[f.key]).join(' / ')
   await run43('사업 조건과 예상 금액 확인 중',async()=>{
    const result=await preview43(command)
    notice=result.error||''
    if(!notice)review={command,label,coins:result.purse.coins,cash:result.purse.coins[S.purse.local_continent]}
   })
   return redraw(focus(review?'confirm':'preview'))
  }
  if(op==='prev'||op==='next'){
   const f=fields.find(x=>x.key===key)
   const at=f.options.findIndex(o=>o[0]===values[key])
   values[key]=f.options[Math.floor(at/5)*5+(op==='prev'?-5:5)][0]
   notice='';return redraw('[data-field="'+key+'"]')
  }
  if(op==='tab'){group=key;index=0}
  if(op==='item')index=Number(key)
  if(op==='forward'||op==='back')index=Math.floor(index/5)*5+(op==='forward'?5:-5)
  reset();redraw(focus(op==='tab'?id:'item:'+index))
 }
 document.addEventListener('click',e=>{
  const id=e.target.closest('[data-biz]')?.dataset.biz
  if(id)void perform(id)
 })
 document.addEventListener('keydown',e=>{
  if(S.page!=='work'||busy||e.isComposing)return
  if(review&&e.key==='Escape'){e.preventDefault();void perform('edit')}
  if(e.key==='Enter'&&e.target.matches('input[data-field]')){e.preventDefault();void perform('preview')}
 })
 window.business44=menu
 menu.open=g=>{group=g;index=0;reset();go43('work')}
 menu.translate=t=>message[t]||message[String(t).replace("year's","year’s")]
 menu.label=command=>command&&labels.get(typeof command==='string'?command:Object.keys(command)[0])
})()

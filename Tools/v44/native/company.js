function createCompany({stage,button,label,number,byId,safe,trips,isMine,stalls}){
  const names={FoundCompany:'상회 설립',BuyFacility:'시설 매입',MoveFacilityCash:'운영 자금',
    ChangeMethod:'생산 방식 변경',
    SetFacilityControl:'운영 방식',SetFacilityRequests:'납품 의뢰 게시',ExpandFacility:'시설 확장',
    BuyMiningRight:'광업권 구매·갱신',RepurposeFacility:'업종 전환',MoveCargo:'창고 입출고'}
  const axes=['교역','농업','공업','금융','길드']
  const facilityName=key=>safe(window.names43?.facilityName(key)??key)
  const modes=['직접 관리','자동 관리']
  const val=id=>byId(id).value
  const money=x=>x==null?'미공개':window.v44Money.format(x,false)
  const price=x=>x==null?'미공개':window.v44Money.columns(x)
  const cash=window.v44Money.cash
  const select=(id,title,choices)=>`<label>${title}<select id="${id}">${choices.map(([key,text])=>
    `<option value="${key}">${text}</option>`).join('')}</select></label>`
  const amount=(id,title,minimum)=>`<label>${title}<input id="${id}" required value="${window.v44Money.format(minimum)}"></label>`
  const moneyValue=(id,minimum)=>{
    const value=window.v44Money.parse(val(id),minimum)
    if(value==null)throw Error('금액을 확인하세요.')
    return value
  }
  const available=m=>m && !m.running && !m.blocked && m.cost!=null
  const requirement=m=>label(m)+' · 필요 '+number(m.units)+'개'
  function reason(block){
    switch(block?.kind){
      case 'noMachines': return requirement(block)+' · 부족 '+number(block.missing)+'개'+
        (block.available==null?'':' · 현지 구매 가능 '+number(block.available)+'개')
      case 'notOpen': return '이 지역의 연구가 아직 완료되지 않았습니다.'
      case 'patentKept': return '다른 상회의 독점 특허입니다.'+
        (block.weeksLeft==null?'':' · '+number(block.weeksLeft)+'주 남음')
      case 'resting': return number(block.untilWeek)+'주차부터 다시 변경할 수 있습니다.'
      case 'placeFull': return '이 지역의 생산 방식 변경 한도에 도달했습니다.'
      case 'busy': return '폐업이나 압류 절차, 미결제 대금, 납품과 보관료를 확인하세요.'
      case 'closed': return '폐업한 시설입니다.'
      case 'sameMethod': return '이미 사용 중인 방식입니다.'
      default: return '지금은 생산 방식을 변경할 수 없습니다.'
    }
  }
  function showMethod(method,current){
    byId('previewBusiness').disabled=!available(method)
    byId('methodQuote').innerHTML=method?`<strong>연간 예상 이익</strong><dl>
      <dt>현재 방식</dt><dd>${money(current?.gain)}</dd>
      <dt>선택한 방식</dt><dd>${money(method.gain)}</dd>
      <dt>로열티</dt><dd>${number(method.royaltyPermille/10)}%</dd>
      <dt>전환 비용</dt><dd>${method.cost==null?'—':money(method.cost)}</dd></dl>
      ${!available(method)?'<small class="urgent">'+reason(method.blocked)+'</small>':
        method.machines?'<small>'+requirement(method.machines)+'</small>':''}`:''
  }
  const title=x=>facilityName(x.key)+' #'+x.id
  const cropTable=rows=>!rows?.length?'':`<div tabindex="0" style="max-height:148px;overflow:auto">
    <table><thead><tr><th>작물</th><th>재배 중</th><th>수확 입고량 / 확정량</th></tr></thead>
    <tbody>${rows.map(row=>`<tr><td>${label(row)}</td><td>${number(row.growing)}</td><td>${number(row.released)} / ${number(row.target)}</td></tr>`).join('')}</tbody></table></div>`
  let tab,kind,out,shown
  const list=createListing({button,rowId:'fac',pageIds:['facPrev','facNext'],hint:'시설 · 위치 검색',most:7,
    text:x=>title(x)+' · '+trips.site(shown,x.node),
    empty:()=>tab==='owned'?'보유한 시설이 없습니다.':'이곳에는 매입 후보가 없습니다.',
    columns:[['시설',title],['위치',x=>trips.site(shown,x.node)],['단계',x=>x.level],
      [()=>tab==='owned'?'운영비':tab==='claims'?'품목 수':'요구액',x=>tab==='claims'?x.stock.length:x.owned?x.cash:x.ask]],
    row:(x,on)=>`<button class="columns" id="fac${x.id}" data-facility="${x.id}" aria-pressed="${on}">
      <span>${title(x)}</span><span>${trips.site(shown,x.node)}</span><span>${x.level}</span><span>${tab==='claims'?number(x.stock.length):price(x.owned?x.cash:x.ask)}</span></button>`})
  function reset(next='overview',id=null,whole=true){
    tab=next
    list.reset(whole)
    if(id!=null)list.choose(id,true)
    kind=null
    out=false
  }
  function click(target){
    const id=target.id
    if(['overview','owned','offers','claims'].includes(id)) reset(id,null,false)
    else if(target.hasAttribute('data-facility')) list.choose(Number(target.dataset.facility))
    else return false
    kind=null
    out=false
    return true
  }
  function after(v,row){
    if(row.kind==='BuyFacility'){
      reset('owned',row.facility)
    }
  }
  function render(v,focus){
    shown=v
    const h=v.holdings
    const owned=h.facilities.filter(f=>f.owned)
    const claims=h.facilities.filter(f=>f.claim)
    const reclaim=tab==='claims'
    const offers=h.facilities.filter(f=>!f.owned&&f.ask!=null)
    const overview=tab==='overview'
    const tabs=[['overview','상회 개요'],['owned','보유 시설 '+owned.length]]
    if(inSettlement(v))tabs.push(['offers','현지 매물 '+offers.length])
    if(claims.length) tabs.push(['claims','회수 '+claims.length])
    const info=h.company==null?`<h3>개인 상인</h3><p>현재 거점에 본사를 세우면 보유 시설이 상회에 편입됩니다.</p>`:
      `<h3>상회 #${h.company}</h3><dl><dt>본사</dt><dd>${trips.site(v,h.headquarters)}</dd>
      <dt>상회 자금</dt><dd>${money(h.companyCash)}</dd></dl>`
    const details=overview?`<div class="companySummary">${info}${v.story?'':button('research',window.english?'Research':'연구소')}<hr><dl><dt>개인 현금</dt><dd>${cash(v.balance)}</dd>
      <dt>보유 시설</dt><dd>${owned.length}곳</dd><dt>수레 화물</dt><dd>${h.cart.length}종</dd></dl>
      <p>시설을 선택하면 운영 자금과 창고 재고를 확인할 수 있습니다.</p>
      ${window.v44Places?.frontage(v,safe,4)??''}</div>`:
      list.html(tab==='owned'?owned:reclaim?claims:offers)
    stage.innerHTML=`<section class="paper listings"><div class="marketTabs">${tabs.map(([id,text])=>
      `<button id="${id}" aria-pressed="${tab===id}">${text}</button>`).join('')}</div>${details}</section>
      <section class="paper firmDesk"></section>`
    if(!overview) list.bind(stage.querySelector('.listings'),()=>{kind=null;out=false;work(v)})
    work(v)
    ;(byId(focus)??byId('fac'+(overview?'':list.chosen()?.id))??byId(tab)).focus()
  }
  function work(v){
    const h=v.holdings
    const overview=tab==='overview',reclaim=tab==='claims'
    const f=overview?null:list.chosen()
    const inTown=inSettlement(v)
    const local=inTown && f?.node===v.node
    const methods=f?.owned&&!v.story&&!reclaim?f.methods??[]:[]
    const current=methods.find(m=>m.running)
    const running=f?.method??current?.era
    const choices=methods.filter(m=>!m.running)
    if(reclaim) out=true
    const actions=!inTown?[]:reclaim?(local?['MoveCargo']:[]):overview?(h.company==null?['FoundCompany']:[]):!f?[]:!f.owned?['BuyFacility']:
      ['SetFacilityControl','SetFacilityRequests',...(local?['MoveFacilityCash','MoveCargo','ExpandFacility','RepurposeFacility']:[])]
    if(local && f?.owned && f.level>0 && isMine(f.key)) actions.push('BuyMiningRight')
    if(local && choices.length) actions.push('ChangeMethod')
    if(!actions.includes(kind)) kind=actions[0]
    let fields='',hint='',blocked=false
    if(kind==='FoundCompany'||kind==='BuyFacility'){
      fields=select('axis','주력 분야',Object.entries(axes))
      if(overview) fields+=amount('cost','출자금',0)
      const offer=!overview && local && v.settlement?.places?.find(p=>p.key==='facility:'+f.id)
      const code=offer?.actions?.find(a=>a.action==='buyFacility')?.code
      blocked=!!code
      const terms=blocked?safe(window.gamePort?.reasonText?.(code)??'현재 이용할 수 없습니다.'):'매도 조건은 확인 시 심사합니다.'
      hint=overview?'출자금은 개인 지갑에서 상회로 이전됩니다.':(window.english?'Fixed price · ':'고정가 매입 · 요구액 ')+price(f.ask)+' · '+terms
    } else if(kind==='MoveFacilityCash'){
      fields=select('cashFlow','방향',[['in','시설에 입금'],['out','시설에서 인출']])+amount('amount','금액',1)
      hint='납부할 세금을 제외한 금액만 인출할 수 있습니다.'
    } else if(kind==='SetFacilityControl') fields=select('mode','변경할 방식',Object.entries(modes))
    else if(kind==='SetFacilityRequests') fields=select('posting','게시 여부',[[1,'허용'],[0,'중단']])
    else if(kind==='BuyMiningRight') hint='마지막 1년에 갱신할 수 있습니다. 같은 광산에서 같은 금속의 광업권을 다시 받으면 전년도 채굴량으로 수수료를 정합니다. 채굴량이 없으면 0실버입니다. 현지 개인 지갑에서 냅니다.'
    else if(kind==='ExpandFacility') hint='한 단계 확장합니다. 필요한 비용을 확인하세요.'
    else if(kind==='ChangeMethod'){
      fields=select('method','새 생산 방식',choices.map(m=>[m.era,m.era+'시대']))+
        '<div id="methodQuote" aria-live="polite"></div>'
      blocked=true
    }
    else if(kind==='RepurposeFacility'){
      fields=select('use','새 업종',h.uses.map((key,i)=>[i,facilityName(key)]))
      hint='파산 후 인수한 시설에서 입지에 맞는 업종을 선택하세요.'
      blocked=!h.uses.length
    } else if(kind==='MoveCargo'){
      const stock=out?f.stock:h.cart
      fields=reclaim?'<p>회수 기간에는 출고만 가능합니다.</p>':select('direction','방향',[['in','수레 → 창고'],['out','창고 → 수레']])
      blocked=!stock.length
      if(!blocked) fields+=select('cargo','보유 상품',stock.map(x=>[x.good,label(x)+' · '+number(x.qty)+'개']))+
        '<label>요청 수량<input id="quantity" inputmode="numeric" required maxlength="19" pattern="[1-9][0-9]*" value="1"></label>'
      hint=blocked?(out?'창고가 비어 있습니다.':'수레가 비어 있습니다.'):'재고와 적재 한도에 따라 일부만 옮겨질 수 있습니다.'
    }
    const counter=local?stalls?.render(v,'facility',f.id):''
    stage.querySelector('.firmDesk').innerHTML=`${counter??''}<h2>${f?title(f):overview?'상회 운영':'시설 관리'}</h2>
      ${!inTown&&!reclaim?'<p role="status">'+(window.english?'Visit a settlement to change facility management or request posting.':'이동 중에는 운영 방식과 납품 의뢰 게시 여부를 바꿀 수 없습니다. 정착지에서 변경하세요.')+'</p>':''}
      ${reclaim&&f?.claimThrough!=null?`<p class="urgent">${window.english?
        'Collect before the end of week '+number(f.claimThrough)+'. Weeks left including this one · '+number(Math.max(0,f.claimThrough-v.week+1))+'. Any goods left will be lost.':
        number(f.claimThrough)+'주차 마감 전까지 회수하세요. 이번 주 포함 '+number(Math.max(0,f.claimThrough-v.week+1))+'주 뒤에 남은 물품은 소멸합니다.'}</p>`:''}
      ${f?.owned?`<p>${modes[f.mode]??'방식 미확인'} · 의뢰 ${f.requests?'허용':'중단'} · 창고 ${f.stock.length}종</p>
      ${cropTable(f.crops)}
      ${isMine(f.key)&&!v.story?`<p>광업권 ${f.rightThrough==null?'없음':(f.rightThrough<v.week?number(f.rightThrough+1)+'주차에 만료':number(f.rightThrough)+'주차까지 유효')}</p>`:''}
      ${local?'':'<p>입출고와 자금 이동은 현지에서 가능합니다.</p>'}`:''}
      ${running!=null?'<p class="currentMethod">현재 생산 방식 '+running+'시대</p>':''}
      ${!inTown&&f?.stock.length?'<ul>'+f.stock.map(x=>'<li>'+label(x)+' · '+number(x.qty)+'개</li>').join('')+'</ul>':''}
      ${kind?`<form>${actions.length===1?'<h3>'+names[kind]+'</h3>':select('operation','업무',actions.map(k=>[k,names[k]]))}
      ${fields}${hint?'<small>'+hint+'</small>':''}${button('previewBusiness','미리보기',blocked)}</form>`:
      !inTown?'':reclaim?'<p>창고가 있는 거점으로 이동하세요.</p>':'<p>보유 시설이나 현지 매물을 선택하세요.</p>'}`
    if(byId('operation')){
      byId('operation').value=kind
      byId('operation').onchange=e=>{kind=e.target.value;out=false;work(v);byId('operation').focus()}
    }
    if(byId('direction')){
      byId('direction').value=out?'out':'in'
      byId('direction').onchange=e=>{out=e.target.value==='out';work(v);byId('direction').focus()}
    }
    if(kind==='ChangeMethod'){
      const field=byId('method')
      field.value=String((choices.find(available)??choices[0]).era)
      field.onchange=()=>showMethod(choices.find(m=>m.era===Number(field.value)),current)
      field.onchange()
    }
  }

  function payload(v){
    if(kind==='FoundCompany') return {kind,headquarters:v.node,focus:Number(val('axis')),cost:moneyValue('cost',0)}
    const h=v.holdings
    const p={kind,facility:list.chosen()?.id}
    switch(kind){
      case 'BuyFacility': return {...p,price:h.facilities.find(f=>f.id===p.facility).ask,axis:Number(val('axis'))}
      case 'MoveFacilityCash': return {...p,amount:(val('cashFlow')==='out'?'-':'')+moneyValue('amount',1)}
      case 'SetFacilityControl': return {...p,mode:Number(val('mode'))}
      case 'SetFacilityRequests': return {...p,on:val('posting')==='1'}
      case 'ChangeMethod': return {...p,method:Number(val('method'))}
      case 'RepurposeFacility': return {...p,def_key:h.uses[Number(val('use'))]}
      case 'MoveCargo': return {...p,good:Number(val('cargo')),quantity:val('quantity'),to_warehouse:!out}
      case 'BuyMiningRight':
      case 'ExpandFacility': return p
      default: throw Error('업무를 선택하세요.')
    }
  }
  function summary(r){
    const detail=()=>{
      switch(r.kind){
        case 'FoundCompany': return axes[r.focus]+' · 출자 '+money(r.cost)
        case 'BuyFacility': return (window.english?'Fixed price · ':'고정가 매입 · ')+axes[r.axis]+' · '+money(r.price)
        case 'MoveFacilityCash': {
          const withdrawal=r.amount.startsWith('-')
          return withdrawal?'인출 '+money(r.amount.slice(1)):'입금 '+money(r.amount)
        }
        case 'SetFacilityControl': return modes[r.mode]
        case 'SetFacilityRequests': return r.on?'허용':'중단'
        case 'BuyMiningRight': return (r.renewal?'갱신':'취득')+' · 수수료 '+money(r.cost)+(r.validThrough!=null?' · '+number(r.validThrough)+'주차까지 유효':'')
        case 'RepurposeFacility': return facilityName(r.def_key)
        case 'ChangeMethod': return r.method+'시대 · 전환 비용 '+money(r.cost)
        case 'MoveCargo': return (r.to_warehouse?'입고 ':'출고 ')+(r.name?label(r):'상품 #'+r.good)+' · 요청 '+number(r.quantity)+'개'+(r.moved==null?'':' · 실제 '+number(r.moved)+'개')
        default: return money(r.cost)
      }
    }
    return names[r.kind]+(r.facility!=null?' #'+r.facility:'')+' · '+detail()+(r.closedLot!=null?' · 계약 종료 #'+r.closedLot:'')
  }
  function receipt(r,instant){
    const wait=r.kind==='ChangeMethod' && r.nextChangeWeek!=null
    return `<h3>${summary(r)}</h3><dl><dt>현재 현금</dt><dd>${cash(r.before)}</dd>
      <dt>예상 잔액</dt><dd>${cash(r.balance)}</dd>
      ${wait?'<dt>재변경 대기 종료</dt><dd>'+number(r.nextChangeWeek)+'주차</dd>':''}</dl>
      ${wait?'<p>재료 부족으로 이전 방식에 복귀할 때는 대기 기간이 면제될 수 있습니다.</p>':''}
      <p>${instant?'이번 주에 바로 처리합니다.':'확정하면 한 주가 진행됩니다. 주간 정산으로 최종 잔액과 재고가 달라질 수 있습니다.'}</p>`
  }
  return {reset,click,render,payload,summary,receipt,after}
}

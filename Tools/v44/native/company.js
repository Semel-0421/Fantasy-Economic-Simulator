function createCompany({stage,button,label,number,byId,safe,trips,isMine}){
  const names={FoundCompany:'상회 설립',BuyFacility:'시설 매입',MoveFacilityCash:'운영 자금',
    SetFacilityControl:'운영 방식',SetFacilityRequests:'납품 의뢰 게시',ExpandFacility:'시설 확장',
    BuyMiningRight:'광업권 구매·갱신',RepurposeFacility:'업종 전환',MoveCargo:'창고 입출고'}
  const axes=['교역','농업','공업','금융','길드']
  const facilityName=key=>safe(window.names43?.facilityName(key)??key)
  const modes=['직접 관리','자동 관리']
  const val=id=>byId(id).value
  const coins=x=>x==null?'미공개':number(x)+' 코인'
  const select=(id,title,choices)=>`<label>${title}<select id="${id}">${choices.map(([key,text])=>
    `<option value="${key}">${text}</option>`).join('')}</select></label>`
  const amount=(id,title,zero=false)=>`<label>${title}<input id="${id}" inputmode="numeric" required maxlength="19"
    pattern="${zero?'0|':''}[1-9][0-9]*" value="${zero?'0':'1'}"></label>`
  let tab,page,chosen,kind,out
  function reset(next='overview',id=null){
    tab=next
    page=id==null?0:null
    chosen=id
    kind=null
    out=false
  }
  function click(target){
    const id=target.id
    if(['overview','owned','offers','claims'].includes(id)) reset(id)
    else if(id==='facPrev'||id==='facNext') page+=id==='facNext'?1:-1
    else if(target.hasAttribute('data-facility')) chosen=Number(target.dataset.facility)
    else return false
    kind=null
    out=false
    return true
  }
  function after(v,row){
    if(row.kind==='BuyFacility'){
      reset('owned')
      chosen=row.facility
      page=Math.max(0,Math.floor(v.holdings.facilities.filter(f=>f.owned).findIndex(f=>f.id===chosen)/5))
    }
  }
  function render(v,focus){
    const h=v.holdings
    const owned=h.facilities.filter(f=>f.owned)
    const claims=h.facilities.filter(f=>f.claim)
    const reclaim=tab==='claims'
    const offers=h.facilities.filter(f=>!f.owned&&f.ask!=null)
    const overview=tab==='overview'
    const list=tab==='owned'?owned:reclaim?claims:offers
    const last=Math.max(0,Math.ceil(list.length/5)-1)
    if(page==null) page=Math.floor(list.findIndex(x=>x.id===chosen)/5)
    page=Math.min(last,Math.max(0,page))
    const rows=list.slice(page*5,page*5+5)
    const f=overview?null:rows.find(x=>x.id===chosen)??rows[0]
    chosen=f?.id
    const tabs=[['overview','상회 개요'],['owned','보유 시설 '+owned.length],['offers','현지 매물 '+offers.length]]
    if(claims.length) tabs.push(['claims','회수 '+claims.length])
    const info=h.company==null?`<h3>개인 상인</h3><p>현재 거점에 본사를 세우면 보유 시설이 상회에 편입됩니다.</p>`:
      `<h3>상회 #${h.company}</h3><dl><dt>본사</dt><dd>${trips.site(v,h.headquarters)}</dd>
      <dt>상회 자금</dt><dd>${coins(h.companyCash)}</dd></dl>`
    const title=x=>facilityName(x.key)+' #'+x.id
    const details=overview?`<div>${info}<hr><dl><dt>개인 현금</dt><dd>${coins(v.balance)}</dd>
      <dt>보유 시설</dt><dd>${owned.length}곳</dd><dt>수레 화물</dt><dd>${h.cart.length}종</dd></dl>
      <p>시설을 선택하면 운영 자금과 창고 재고를 확인할 수 있습니다.</p></div>`:
      `<div class="columns"><span>시설</span><span>위치</span><span>단계</span><span>${tab==='owned'?'운영비':reclaim?'품목 수':'요구액'}</span></div>
      <div class="goodsList">${rows.map(x=>`<button class="columns" id="fac${x.id}" data-facility="${x.id}" aria-pressed="${x===f}">
      <span>${title(x)}</span><span>${trips.site(v,x.node)}</span><span>${x.level}</span><span>${number(x.owned?x.cash:reclaim?x.stock.length:x.ask)}</span></button>`).join('')||
      '<p>'+ (tab==='owned'?'보유한 시설이 없습니다.':'이곳에는 매입 후보가 없습니다.')+'</p>'}</div>
      <div class="pagination">${button('facPrev','이전',!page)} ${page+1} / ${last+1} ${button('facNext','다음',page===last)}</div>`
    const local=f?.node===v.node
    if(reclaim) out=true
    const actions=reclaim?(local?['MoveCargo']:[]):overview?(h.company==null?['FoundCompany']:[]):!f?[]:!f.owned?['BuyFacility']:
      ['SetFacilityControl','SetFacilityRequests',...(local?['MoveFacilityCash','MoveCargo','ExpandFacility','RepurposeFacility']:[])]
    if(local && f?.owned && f.level>0 && isMine(f.key)) actions.push('BuyMiningRight')
    if(!actions.includes(kind)) kind=actions[0]
    let fields='',hint='',blocked=false
    if(kind==='FoundCompany'||kind==='BuyFacility'){
      fields=select('axis','주력 분야',Object.entries(axes))
      if(overview) fields+=amount('cost','출자금',true)
      hint=overview?'출자금은 개인 지갑에서 상회로 이전됩니다.':'요구액 '+coins(f.ask)+' · 매도 조건은 확인 시 심사합니다.'
    } else if(kind==='MoveFacilityCash'){
      fields=select('cashFlow','방향',[['in','시설에 입금'],['out','시설에서 인출']])+amount('amount','금액')
      hint='납부할 세금을 제외한 금액만 인출할 수 있습니다.'
    } else if(kind==='SetFacilityControl') fields=select('mode','변경할 방식',Object.entries(modes))
    else if(kind==='SetFacilityRequests') fields=select('posting','게시 여부',[[1,'허용'],[0,'중단']])
    else if(kind==='BuyMiningRight') hint='유효 기간이 1년 이하로 남으면 갱신할 수 있습니다. 수수료는 현지 개인 지갑에서 지불합니다.'
    else if(kind==='ExpandFacility') hint='한 단계 확장합니다. 필요한 비용을 확인하세요.'
    else if(kind==='RepurposeFacility'){
      fields=select('use','새 업종',h.uses.map((key,i)=>[i,facilityName(key)]))
      hint='파산 후 인수한 시설에서 입지에 맞는 업종을 선택하세요.'
      blocked=!h.uses.length
    } else if(kind==='MoveCargo'){
      const stock=out?f.stock:h.cart
      fields=reclaim?'<p>회수 기간에는 출고만 가능합니다.</p>':select('direction','방향',[['in','수레 → 창고'],['out','창고 → 수레']])
      blocked=!stock.length
      if(!blocked) fields+=select('cargo','보유 상품',stock.map(x=>[x.good,label(x)+' · '+number(x.qty)+'개']))+amount('quantity','요청 수량')
      hint=blocked?(out?'창고가 비어 있습니다.':'수레가 비어 있습니다.'):'재고와 적재 한도에 따라 일부만 옮겨질 수 있습니다.'
    }
    stage.innerHTML=`<section class="paper listings"><div class="marketTabs">${tabs.map(([id,text])=>
      `<button id="${id}" aria-pressed="${tab===id}">${text}</button>`).join('')}</div>${details}</section>
      <section class="paper firmDesk"><h2>${f?title(f):overview?'상회 운영':'시설 관리'}</h2>
      ${f?.owned?`<p>${modes[f.mode]??'방식 미확인'} · 의뢰 ${f.requests?'허용':'중단'} · 창고 ${f.stock.length}종</p>
      ${isMine(f.key)&&!v.story?`<p>광업권 ${f.rightThrough==null?'없음':(f.rightThrough<v.week?number(f.rightThrough+1)+'주차에 만료':number(f.rightThrough)+'주차까지 유효')}</p>`:''}
      ${local?'':'<p>입출고와 자금 이동은 현지에서 가능합니다.</p>'}`:''}
      ${kind?`<form>${actions.length===1?'<h3>'+names[kind]+'</h3>':select('operation','업무',actions.map(k=>[k,names[k]]))}
      ${fields}${hint?'<small>'+hint+'</small>':''}${button('previewBusiness','조건 확인',blocked)}</form>`:
      reclaim?'<p>창고가 있는 거점으로 이동하세요.</p>':'<p>보유 시설이나 현지 매물을 선택하세요.</p>'}</section>`
    if(byId('operation')){
      byId('operation').value=kind
      byId('operation').onchange=e=>{kind=e.target.value;out=false;render(v,'operation')}
    }
    if(byId('direction')){
      byId('direction').value=out?'out':'in'
      byId('direction').onchange=e=>{out=e.target.value==='out';render(v,'direction')}
    }
    ;(byId(focus)??byId('fac'+chosen)??byId(tab)).focus()
  }

  function payload(v){
    if(kind==='FoundCompany') return {kind,headquarters:v.node,focus:Number(val('axis')),cost:val('cost')}
    const h=v.holdings
    const p={kind,facility:chosen}
    switch(kind){
      case 'BuyFacility': return {...p,price:h.facilities.find(f=>f.id===chosen).ask,axis:Number(val('axis'))}
      case 'MoveFacilityCash': return {...p,amount:(val('cashFlow')==='out'?'-':'')+val('amount')}
      case 'SetFacilityControl': return {...p,mode:Number(val('mode'))}
      case 'SetFacilityRequests': return {...p,on:val('posting')==='1'}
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
        case 'FoundCompany': return axes[r.focus]+' · 출자 '+coins(r.cost)
        case 'BuyFacility': return axes[r.axis]+' · '+coins(r.price)
        case 'MoveFacilityCash': return (r.amount.startsWith('-')?'인출 ':'입금 ')+coins(r.amount.replace('-',''))
        case 'SetFacilityControl': return modes[r.mode]
        case 'SetFacilityRequests': return r.on?'허용':'중단'
        case 'BuyMiningRight': return (r.renewal?'갱신':'신규')+' · 수수료 '+coins(r.cost)+(r.validThrough!=null?' · '+number(r.validThrough)+'주차까지 유효':'')
        case 'RepurposeFacility': return facilityName(r.def_key)
        case 'MoveCargo': return (r.to_warehouse?'입고 ':'출고 ')+(r.name?label(r):'상품 #'+r.good)+' · 요청 '+number(r.quantity)+'개'+(r.moved==null?'':' · 실제 '+number(r.moved)+'개')
        default: return coins(r.cost)
      }
    }
    return names[r.kind]+(r.facility!=null?' #'+r.facility:'')+' · '+detail()+(r.closedLot!=null?' · 계약 종료 #'+r.closedLot:'')
  }
  function receipt(r,instant){
    return `<h3>${summary(r)}</h3><dl><dt>현재 현금</dt><dd>${coins(r.before)}</dd>
      <dt>예상 잔액</dt><dd>${coins(r.balance)}</dd></dl>
      <p>${instant?'이번 주에 바로 처리합니다.':'확정하면 한 주가 진행됩니다. 주간 정산으로 최종 잔액과 재고가 달라질 수 있습니다.'}</p>`
  }
  return {reset,click,render,payload,summary,receipt,after}
}

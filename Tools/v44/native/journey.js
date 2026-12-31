function inSettlement(v){
  return !(v.onTheRoad??v.board?.onTheRoad??v.bankHere?.onTheRoad??(v.journey.active||v.journey.place?.onTheRoad))
}

function tripTiming(week,next=week+1){
  return '<span>'+week+'주차 말 도착</span> · <span>'+next+'주차부터 행동</span>'
}

function createJourney({stage,atlas,button,icon,goodsIcon,label,number,byId}){
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  const cash=window.v44Money.cash
  const site=(v,id)=>atlas.place(v.atlas.nodes.find(n=>n.id===id)?.name ?? '위치 미확인')
  const line=(title,value)=>`<dt>${title}</dt><dd>${value}</dd>`
  const grade=['하급','중급','상급','최상급']
  // Accepting takes a week, and so does the stop at each town on the way: a leg costs its turns plus one.
  function earliest(v){
    const best=new Map([[v.node,v.week]]), queue=[v.node]
    const limit=v.week+2*Math.max(0,...v.board.requests.map(q=>q.turnsAway))
    for(const at of queue) for(const {from,to,turns} of v.atlas.routes){
      const week=best.get(at)+turns+1
      if(from===at && week<=limit && week<(best.get(to)??Infinity)){best.set(to,week);queue.push(to)}
    }
    return best
  }
  const late=(v,r,weeks)=>inSettlement(v) && weeks.get(r.node)>r.deadline
  function deadline(v,r){
    const weeks=earliest(v)
    if(!v.board.lot && r.deadline>=v.week && late(v,r,weeks)) return `<p class="urgent">기한 부족 · 지금 수락하면 빨라도 ${weeks.get(r.node)}주차에 납품합니다. 보증금을 잃을 수 있습니다.</p>`
    if(r.deadline<v.week) return '<p class="urgent">기한 경과 · 계약 정산 대기 중</p>'
    if(r.deadline===v.week) return '<p class="urgent">이번 주 마감 · 납품하지 못하면 보증금을 잃을 수 있습니다.</p>'
    return ''
  }
  function contract(v,r){
    return `<h3>${label(r)} · ${number(r.qty)}개</h3><dl>
      ${line('납품처',atlas.place(r.city))}${line('개당 보수',money(r.reward))}
      ${line('보증금',money(r.bond))}${line('납품 기한',r.deadline+'주차까지')}</dl>
      ${deadline(v,r)}
      <p>기한 안에 납품처에서 계약 수량을 모두 갖추면 주간 처리 때 자동 납품을 시도합니다.</p>`
  }
  let weeks,shown
  const requests=createListing({button,rowId:'rq',pageIds:['boardPrev','boardNext'],hint:'상품 · 납품처 검색',most:6,
    text:q=>label(q)+' · '+atlas.place(q.city),empty:()=>'현재 조회할 수 있는 의뢰가 없습니다.',
    columns:[['상품',q=>label(q).split(' · ')[0]],['잔여량',q=>q.open],['개당 보수',q=>q.reward],['기한',q=>q.deadline]],
    row:(q,on)=>`<button class="columns" id="rq${q.id}" data-request="${q.id}" aria-pressed="${on}">
      <span>${label(q)}<small>${atlas.place(q.city)}</small></span><span>${number(q.open)}</span><span>${window.v44Money.columns(q.reward)}</span><span>${q.deadline}주차${late(shown,q,weeks)?'<small class="urgent">기한 부족</small>':''}</span></button>`})
  function board(v,focus){
    const {lot}=v.board
    shown=v
    weeks=earliest(v)
    const moving=!inSettlement(v)
    const list=requests.html(moving?[]:[...v.board.requests].sort((a,b)=>late(v,a,weeks)-late(v,b,weeks)))
    const terms=()=>{
      const r=requests.chosen()
      return `<h2>${lot?'진행 중인 계약':'의뢰 조건'}</h2>
      ${lot?contract(v,lot)+`<p>수레 보유량 · ${v.holdings?.cart?v.holdings.cart.find(g=>g.good===lot.good)?.qty??0:v.goods.find(g=>g.good===lot.good)?.holding??'미확인'}</p>
        <p>이 계약이 끝나야 다음 의뢰를 받을 수 있습니다.</p>`:
        moving?'<p role="status">이동 중에는 수락할 수 없습니다.</p>':r?`<h3>${goodsIcon?.(r)??''}${label(r)} · 의뢰 ${r.id}</h3><dl>
        ${line('의뢰인',['시설','정착지','건설 현장'][r.posterKind]??'미확인')}${line('납품처',atlas.place(r.city))}
        ${line('거리',r.turnsAway+'주')}${line('최소 등급',grade[r.minGrade]??'미확인')}
        ${line('개당 보수',money(r.reward))}${line('기한',r.deadline+'주차')}</dl>
        ${deadline(v,r)}<p class="pledge">수락하면 한 주가 흐릅니다. 미리보기에서 보증금을 확인하세요.</p><form><label for="qty">수량</label><input id="qty" inputmode="numeric" pattern="[1-9][0-9]*" required value="1" maxlength="19">${button('previewTake','미리보기')}</form>`:'수락 가능한 의뢰가 없습니다.'}
      <hr>${r||lot?button('destination','납품처 지도'):''}`
    }
    stage.innerHTML=`<section class="paper listings"><h2>${icon('ledger')} 납품 의뢰</h2>
      ${list}</section>
      <section class="paper orderDesk">${terms()}</section>`
    requests.bind(stage.querySelector('.listings'),()=>{stage.querySelector('.orderDesk').innerHTML=terms()})
    ;(byId(focus)??byId(lot?'destination':'rq'+requests.chosen()?.id)??byId('map')).focus()
  }
  // The engine resolves arrival during the last travel week, then opens the next one.
  function fare(v,q){
    const wallet=i=>atlas.wallet(v,i)
    const cost=[q.fee,q.passage,q.guards,q.insurance].reduce((sum,x)=>sum+BigInt(x),0n)
    const payment=new Map([[q.feeCurrency,cost]])
    if(BigInt(q.toll))payment.set(q.tollCurrency,(payment.get(q.tollCurrency)??0n)+BigInt(q.toll))
    const totals=[...payment].map(([i,debit])=>{
      const left=BigInt(v.journey.wallets[i])-debit
      return line(wallet(i)+' 지불 합계',money(debit)+'<br>'+(left<0n?'부족 '+money(-left):'예상 잔액 '+cash(left)))
    }).join('')
    const reason=q.refusal?.code==='no_licence'?'화물을 반출하려면 교역 면허가 필요합니다.':
      !q.affordable?'이동 비용을 낼 잔액이 부족합니다.':q.refusal?'적재량과 출발 조건을 확인하세요.':''
    return `<h3>첫 구간 · ${site(v,v.node)} → ${site(v,q.to)} · ${q.weeks}주</h3><dl>
      ${line('기본 소요 시간',q.baseWeeks+'주')}${line('이동 일정',tripTiming(q.arrivalWeek))}
      ${line('수수료',money(q.fee))}${line('뱃삯',money(q.passage))}
      ${line('호위',money(q.guards))}${line('보험',money(q.insurance))}
      ${line('출발 비용 소계',wallet(q.feeCurrency)+' '+money(cost))}
      ${line('통행료 (통행증)',wallet(q.tollCurrency)+' '+money(q.toll))}${totals}</dl>
      <p>출발지 지갑 · ${cash(v.journey.wallets[q.feeCurrency])}${q.tollCurrency!==q.feeCurrency?' / 통행증 지갑 · '+cash(v.journey.wallets[q.tollCurrency]):''}</p>
      <p>지불 합계에 통행료가 포함됩니다. 구매한 통행증은 환불되지 않습니다.</p>
      ${reason?'<p class="urgent">'+reason+'</p>':'<p>출발하면 한 주가 진행됩니다.</p>'}`
  }
  const chance=raw=>(raw*100/65536).toLocaleString('en-US')+'%'
  function charges(v,row,separator=' / '){
    const fare=BigInt(row.carriage)+BigInt(row.baseFee)+BigInt(row.guards)+BigInt(row.insurance??0)
    const total=new Map([[row.currency,fare]])
    for(const fee of row.tolls)total.set(fee.currency,(total.get(fee.currency)??0n)+BigInt(fee.coins))
    const amount=(i,n)=>atlas.wallet(v,i)+' '+money(n)
    const paid=[...total].map(([i,n])=>amount(i,n)).join(separator)
    const tolls=row.tolls.map(t=>amount(t.currency,t.coins)).join(separator)
    return {fare,paid,tolls}
  }
  function walk(v,quote,confirm){
    const {available,guards,tile}=quote
    const selected=tile==null?0:available.findIndex(row=>row.tile===tile)
    const choices=available.map((row,i)=>'<option value="'+i+'">타일 '+row.tile+' · '+
      atlas.tileName(row.tile)+' · 이동 '+row.timePermille/10+'%</option>').join('')
    const select=choices?'<label for="walkTile">도달 가능한 타일</label><select id="walkTile">'+
      (selected<0?'<option disabled value="-1">목적지를 다시 고르세요.</option>':'')+choices+'</select>':''
    const change=button('walkGuards',guards?'호위 없이 견적':'호위 포함 견적')
    const body=choices?'<section id="walkPreview" aria-live="polite"></section><p>이동을 확정하면 한 주가 진행됩니다.</p>':
      '<p>현재 잔액으로 도달할 타일이 없습니다.</p>'
    confirm('이번 주 도보 이동','<div class="walkSelect">'+select+change+'</div>'+body,
      button('walkTiles','이동 확정',!choices || selected<0),'tilesInReach')
    if(!choices)return
    const field=byId('walkTile'),preview=byId('walkPreview')
    field.value=String(selected)
    field.onchange=()=>{
      const row=available[Number(field.value)]
      byId('walkTiles').disabled=!row
      if(!row){
        preview.innerHTML='<p class="urgent">새 견적으로는 선택한 타일에 갈 수 없습니다.</p>'
        return
      }
      quote.tile=row.tile
      const steps=[v.journey.place.tile,...row.way]
      const {fare,tolls,paid}=charges(v,row,'<br>')
      const currency=atlas.wallet(v,row.currency)+' '
      const risk=row.danger==null?'':line('조우 확률',chance(row.danger))
      preview.innerHTML='<figure><canvas width="460" height="280" id="walkMap" aria-hidden="true"></canvas>'+
        '<figcaption><b>●</b> <span>현 위치</span> → <b>◆</b> <span>'+(window.english?'Destination':'목적지')+'</span>'+
        '<div id="walkSteps">'+steps.join(' → ')+'</div></figcaption></figure><dl>'+
        line('이동 시간',row.timePermille/10+'%')+line('남은 시간',row.leftPermille/10+'%')+risk+
        line('출발 비용 소계',currency+money(fare))+
        (guards?line('포함된 호위 비용',currency+money(row.guards)):'')+
        line('통행료',tolls||'없음')+line('지불 합계',paid)+'</dl>'
      atlas.drawWalk(byId('walkMap'),steps)
    }
    field.onchange()
  }
  function walkStatus(place){
    if(place.leftPermille==null)return ''
    return `<p>남은 시간 ${place.leftPermille/10}%</p>`+(place.queuedSteps?.length
      ?`<p>대기 중인 도보 이동 · ${place.queuedSteps.map(number).join(' → ')}<br>대기 이동 후 남은 시간 ${place.queuedLeftPermille/10}%</p>`:'')
  }
  function summary(v,r,arrivalAnnounced=false){
    let text=r.action==='take'?label(r)+' '+number(r.qty)+'개 계약 · 보증금 '+money(r.bond):
      ['travel','plannedJourney'].includes(r.action)?'출발 · '+site(v,r.destination)+' · 출발 비용 '+money(r.departureCost)+' · 통행증 '+money(r.toll):
      r.action==='walkTiles'?'도보 이동':r.action==='leaveGoods'?'화물 버리기':r.action==='wait'?'이동 중 한 주 대기':r.action==='advance'?(window.english?'A week passed':'한 주 경과'):(r.side==='sell'?'매도':'매입')
    for(const event of r.events??[]){
      if(event.kind==='arrival') text=(arrivalAnnounced?'':'도착 · ')+site(v,event.destination)
      if(event.kind==='encounter') text+=' · '+({cash:'현금 손실',cargo:'화물 손실',none:'손실 없음'})[event.loss]+' '+money(event.lossValue)+' · 보상 '+money(event.refund)
    }
    return text+(r.closedLot!=null?' · 계약 종료 #'+r.closedLot:'')
  }
  return {board,contract,late:(v,r)=>late(v,r,earliest(v)),fare,summary,site,walk,walkStatus,charges,chance,
    select(id){requests.choose(id)},
    reset(){requests.reset()},
    target(v){return v.board.lot?.node??requests.chosen()?.node},
    payload(){return {request:requests.chosen()?.id,qty:byId('qty').value}}
  }
}

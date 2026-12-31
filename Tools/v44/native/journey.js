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
  const words=(ko,en)=>window.english?en:ko
  const grade=()=>window.english?['Low','Mid','High','Best']:['하급','중급','상급','최상급']
  const guild=id=>words('길드 #','Guild #')+id
  const movingNotice=()=>words('이동 중에는 수락할 수 없습니다.','Requests cannot be accepted while travelling.')
  function refusal(reason){
    const messages={
      'The members of the guild come first.':words('길드 회원이 먼저 수락할 수 있습니다.','Guild members have first right.'),
      'The request is too far away.':words('납품처가 너무 멉니다.','The delivery destination is too far away.'),
      'No way leads to the request.':words('납품처까지 갈 수 있는 경로가 없습니다.','No route leads to the delivery destination.')
    }
    return messages[reason]??words('현재 위치에서는 수락할 수 없습니다.','You cannot accept this request from here.')
  }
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
  const sourcing=()=>'<p>'+words('의뢰가 올라온 장터에서 의뢰 게시 중에 산 물품은 납품에서 제외됩니다.','Goods bought at a market while it was requesting them cannot be delivered.')+'</p>'
  function contract(v,r){
    const held=v.holdings?.cart?.find(g=>g.good===r.good)?.qty??v.goods?.find(g=>g.good===r.good)?.holding??0
    const stock=r.eligible==null?'':`<p>${words('납품 가능','Eligible')} · ${number(r.eligible)} / ${number(r.qty)}<br>
      ${words('납품 제외','Excluded')} · ${number(r.barred)}</p>`
    return `<h3>${label(r)} · ${number(r.qty)}개</h3><dl>
      ${line('납품처',atlas.place(r.city))}${line('개당 보수',money(r.reward))}
      ${line('보증금',money(r.bond))}${line('납품 기한',r.deadline+'주차까지')}</dl>
      ${deadline(v,r)}<p>${words('수레 보유량','In cart')} · ${number(held)}</p>${stock}${sourcing()}
      <p>기한 안에 납품처에서 계약 수량을 모두 갖추면 주간 처리 때 자동 납품을 시도합니다.</p>`
  }
  let weeks,shown,guildFilter=null
  const requests=createListing({button,rowId:'rq',pageIds:['boardPrev','boardNext'],hint:'상품 · 납품처 검색',most:6,
    text:q=>label(q)+' · '+atlas.place(q.city)+(Number.isSafeInteger(q.guild)&&q.guild>=0?' · '+guild(q.guild):''),empty:()=>'현재 조회할 수 있는 의뢰가 없습니다.',
    columns:[['상품',q=>label(q).split(' · ')[0]],['잔여량',q=>q.open],['개당 보수',q=>q.reward],['기한',q=>q.deadline]],
    row:(q,on)=>`<button class="columns" id="rq${q.id}" data-request="${q.id}" aria-pressed="${on}">
      <span>${label(q)}<small>${atlas.place(q.city)}</small></span><span>${number(q.open)}</span><span>${window.v44Money.columns(q.reward)}</span><span>${q.deadline}주차${!canTake(q)?`<small>${words('열람만','Read only')}</small>`:late(shown,q,weeks)?'<small class="urgent">기한 부족</small>':''}</span></button>`})
  function board(v,focus){
    const {lot}=v.board
    shown=v
    weeks=earliest(v)
    const moving=!inSettlement(v)
    const available=[...v.board.requests].sort((a,b)=>late(v,a,weeks)-late(v,b,weeks))
    const locked=(v.board.elsewhere??[]).map(row=>({...row,locked:true}))
    const list=requests.html([...available,...locked].filter(row=>guildFilter===null || row.guild===guildFilter))
    const terms=()=>{
      const r=requests.chosen()
      const details=r?`<h3>${goodsIcon?.(r)??''}${label(r)} · ${words('의뢰','Request')} ${r.id}</h3><dl>
        ${line(words('의뢰인','Posted by'),(window.english?['Facility','Settlement','Building site']:['시설','정착지','건설 현장'])[r.posterKind]??words('미확인','Unknown'))}
        ${line(words('납품처','Delivery'),atlas.place(r.city))}
        ${line(words('거리','Distance'),r.turnsAway<0?words('경로 없음','No route'):words(r.turnsAway+'주',r.turnsAway+(r.turnsAway===1?' week':' weeks')))}
        ${line(words('최소 등급','Minimum grade'),grade()[r.minGrade]??words('미확인','Unknown'))}
        ${Number.isSafeInteger(r.guild)&&r.guild>=0?line(words('접수 길드','Receiving guild'),guild(r.guild)):''}
        ${line(words('개당 보수','Reward per unit'),money(r.reward))}${line(words('기한','Deadline'),words(r.deadline+'주차','Week '+r.deadline))}</dl>`:''
      const status=moving?`<p role="status">${movingNotice()}</p>`:''
      return `<h2>${lot?'진행 중인 계약':'의뢰 조건'}</h2>
      <div class="requestTerms" tabindex="0">
        ${lot?contract(v,lot)+'<p>이 계약이 끝나야 다음 의뢰를 받을 수 있습니다.</p>':''}
        ${details}${r&&!lot?sourcing():''}${status}${r?.locked?`<p role="status">${refusal(r.refusal)}</p>`:''}
      ${!lot&&!moving&&!r?`<p>${words('조회할 의뢰를 선택하세요.','Choose a request to see its terms.')}</p>`:''}
      ${canTake(r)?`${deadline(v,r)}<p class="pledge">수락하면 한 주가 흐릅니다. 미리보기에서 보증금을 확인하세요.</p>`:''}</div>
      ${canTake(r)?`<form><label for="qty">수량</label><input id="qty" inputmode="numeric" pattern="[1-9][0-9]*" required value="1" maxlength="19">${button('previewTake','미리보기')}</form>`:''}
      <hr>${r||lot?button('destination',lot?words('계약 납품처 지도','Map contract destination'):'납품처 지도'):''}`
    }
    stage.innerHTML=`<section class="paper listings"><h2>${icon('ledger')} 납품 의뢰</h2>
      ${guildFilter!==null?`<p>${guild(guildFilter)} ${button('boardClearGuild',words('모든 의뢰 보기','Show all requests'))}</p>`:''}
      ${list}</section>
      <section class="paper orderDesk">${terms()}</section>`
    requests.bind(stage.querySelector('.listings'),()=>{stage.querySelector('.orderDesk').innerHTML=terms()})
    ;(byId(focus)??byId(lot?'destination':'rq'+requests.chosen()?.id)??byId('map')).focus()
  }
  const canTake=r=>r && !r.locked && !r.refusal && !shown.board.lot && inSettlement(shown)
  // The engine resolves arrival during the last travel week, then opens the next one.
  const passNotice='지불 합계에 통행료가 포함됩니다. 구매한 통행증은 환불되지 않습니다.'
  const departureNotice='출발하면 한 주가 진행됩니다.'
  function fare(v,q,comparing=false){
    const wallet=i=>atlas.wallet(v,i)
    const cost=[q.fee,q.passage,q.guards,q.insurance,q.makers??0].reduce((sum,x)=>sum+BigInt(x),0n)
    const payment=new Map([[q.feeCurrency,cost]])
    if(BigInt(q.toll))payment.set(q.tollCurrency,(payment.get(q.tollCurrency)??0n)+BigInt(q.toll))
    const totals=[...payment].map(([i,debit])=>{
      const left=BigInt(v.journey.wallets[i])-debit
      return line(wallet(i)+' 지불 합계',money(debit)+'<br>'+(left<0n?'부족 '+money(-left):'예상 잔액 '+cash(left)))
    }).join('')
    const reason=q.refusal?.code==='no_licence'?'화물을 반출하려면 교역 면허가 필요합니다.':
      q.refusal?.code==='week_spent'?words('도보 이동 후에는 주간 마감을 해야 장거리 여정을 떠날 수 있습니다.','End this week of walking before setting out on a full journey.'):
      q.refusal&&q.insurable===false&&q.refusal.text==='No insurance on a trail.'?words('오솔길에서는 보험을 선택할 수 없습니다.','Trails do not offer insurance.'):
      !q.affordable?'이동 비용을 낼 잔액이 부족합니다.':q.refusal?'적재량과 출발 조건을 확인하세요.':''
    return `<h3>첫 구간 · ${site(v,v.node)} → ${site(v,q.to)} · ${q.weeks}주</h3><dl>
      ${line('기본 소요 시간',q.baseWeeks+'주')}${line('이동 일정',tripTiming(q.arrivalWeek))}
      ${line('수수료',money(q.fee))}${line('뱃삯',money(q.passage))}
      ${line('호위',money(q.guards))}${line('보험',money(q.insurance)+(q.insurer!=null?' · '+guild(q.insurer):''))}
      ${BigInt(q.makers??0)?line(words('생산자 몫','Makers’ share'),money(q.makers)):''}
      ${line('출발 비용 소계',wallet(q.feeCurrency)+' '+money(cost))}
      ${line('통행료 (통행증)',wallet(q.tollCurrency)+' '+money(q.toll))}${totals}</dl>
      <p>출발지 지갑 · ${cash(v.journey.wallets[q.feeCurrency])}${q.tollCurrency!==q.feeCurrency?' / 통행증 지갑 · '+cash(v.journey.wallets[q.tollCurrency]):''}</p>
      ${comparing?'':'<p>'+passNotice+'</p>'}
      ${reason?'<p class="urgent">'+reason+'</p>':comparing?'':'<p>'+departureNotice+'</p>'}`
  }
  function compare(v,choices){
    return '<div class="directWays">'+choices.map(q=>{
      const water=q.way==='water',name=water?words('해로','By water'):words('육로','By land')
      const carrier=water?(q.ownShip?words('보유 선박','Your ship'):words('여객선 이용','Paid passage')):words('수레 이동','Cart')
      const cover=q.insurable===false?words('보험 불가','No insurance'):words('보험 가능','Insurance available')
      const action=button('travel-'+q.way,water?words('해로로 출발','Depart by water'):words('육로로 출발','Depart by land'),!!q.refusal||!q.affordable)
      return '<section><h3>'+name+' · '+carrier+' · '+cover+'</h3>'+fare(v,q,true)+action+'</section>'
    }).join('')+'</div><p class="wayTerms"><span>'+departureNotice+'</span> <span>'+passNotice+'</span></p>'
  }
  const chance=raw=>(raw*100/65536).toLocaleString('en-US')+'%'
  function makerFees(row){
    const notes=[]
    if(BigInt(row.makers??0))notes.push(words('생산자 몫','Makers’ share')+' '+money(row.makers))
    if(row.insurer!=null)notes.push(words('보험 제공','Insured by')+' '+guild(row.insurer))
    return notes.length?' · '+notes.join(' · '):''
  }
  function charges(v,row,separator=' / '){
    const fare=BigInt(row.carriage)+BigInt(row.baseFee)+BigInt(row.guards)+BigInt(row.insurance??0)+BigInt(row.makers??0)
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
    const body=choices?'<section id="walkPreview" aria-live="polite"></section><p>'+words('주간 마감 전에는 남은 행동력으로 계속 걸을 수 있습니다.','Keep walking with your remaining movement until you end the week.')+'</p>':
      '<p>'+words('남은 행동력과 잔액으로 도달할 타일이 없습니다.','No tile is within your remaining movement and budget.')+'</p>'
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
        (BigInt(row.makers??0)?line(words('생산자 몫','Makers’ share'),currency+money(row.makers)):'')+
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
      ['travel','plannedJourney'].includes(r.action)?'출발 · '+site(v,r.destination)+' · 출발 비용 '+money(r.departureCost)+' · 통행증 '+money(r.toll)+makerFees(r):
      r.action==='walkTiles'?'도보 이동':r.action==='leaveGoods'?'화물 버리기':r.action==='wait'?'이동 중 한 주 대기':r.action==='advance'?(window.english?'A week passed':'한 주 경과'):(r.side==='sell'?'매도':'매입')
    for(const event of r.events??[]){
      if(event.kind==='arrival') text=(arrivalAnnounced?'':'도착 · ')+site(v,event.destination)
      if(event.kind==='encounter') text+=' · '+({cash:'현금 손실',cargo:'화물 손실',none:'손실 없음'})[event.loss]+' '+money(event.lossValue)+' · 보상 '+money(event.refund)
    }
    return text+(r.closedLot!=null?' · 계약 종료 #'+r.closedLot:'')
  }
  return {board,contract,late:(v,r)=>late(v,r,earliest(v)),fare,compare,summary,site,walk,walkStatus,charges,chance,
    visited(v,node,before=v.ledger.length){
      return v.ledger.some((r,i)=>i<before && r.events?.some(e=>e.kind==='arrival' && e.destination===node))
    },
    select(id){requests.choose(id)},
    reset(id){guildFilter=Number.isSafeInteger(id)&&id>=0?id:null;requests.reset()},
    makerFees,
    target(v){return v.board.lot?.node??requests.chosen()?.node},
    payload(){const r=requests.chosen();return canTake(r)?{request:r.id,qty:byId('qty').value}:null}
  }
}

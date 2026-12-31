function createCommunity({stage,atlas,byId,button,number,label,goodsIcon,tradeName}){
  const t=(ko,en)=>window.english?en:ko
  const money=window.v44Money.format
  const pct=n=>(n/10).toLocaleString(window.english?'en':'ko-KR')+'%'
  const signed=n=>(n>0?'+':'')+pct(n)
  const place=id=>atlas.area(null,id)
  const week=n=>t(number(n)+'주차','Week '+number(n))
  const earliest=turn=>week(turn+1)+t(' 이후',' or later')
  const title=(text,note='')=>`<h3>${text}${note?'<small>'+note+'</small>':''}</h3>`
  const line=(k,v)=>`<dt>${k}</dt><dd>${v}</dd>`
  const table=(head,rows)=>`<table><thead><tr>${head.map(k=>'<th>'+k+'</th>').join('')}</tr></thead>
    <tbody>${rows.map(([first,...rest])=>'<tr><th scope="row">'+first+'</th><td>'+rest.join('</td><td>')+'</td></tr>').join('')}</tbody></table>`
  const blank=text=>`<p class="noEntry">${text}</p>`
  let data,area,tab
  const product=key=>key?label({name:key}):t('미공개 품목','Undisclosed good')
  const base=id=>product(data.baseKeys[id])
  const seat=id=>area && (id===area.id || area.places.includes(id))
  const here=()=>data.settlement && (!area || seat(data.settlement.node))
  const crown=part=>part.nation===part.id
  const district=part=>place(part.id)+(crown(part)?t(' 왕령 황무지',' · Crown waste'):'')
  function open(report,selected){
    data=report
    const {territory}=atlas.districts
    area=territory?.land.get(selected)??[...territory?.land.values()??[]].find(a=>a.places.includes(report.settlement?.node))
    tab=here()?'people':area && !crown(area)?'guilds':'works'
  }
  function sketch(canvas,world,selected){
    const ctx=canvas.getContext('2d')
    ctx.resetTransform()
    ctx.clearRect(0,0,canvas.width,canvas.height)
    const points=area.tiles.map(world.tilePoint),xs=points.map(p=>p.x),ys=points.map(p=>p.y)
    const left=Math.min(...xs),right=Math.max(...xs),top=Math.min(...ys),bottom=Math.max(...ys)
    const scale=Math.min(canvas.width/(right-left+206),canvas.height/(bottom-top+206))
    ctx.translate(canvas.width/2,canvas.height/2)
    ctx.scale(scale,scale)
    ctx.translate(-(left+right)/2,-(top+bottom)/2)
    ctx.drawImage(world.canvas,0,0,world.width,world.height)
    ctx.fillStyle='#221b35a1'
    ctx.fillRect(0,0,world.width,world.height)
    const shape=new Path2D(territoryPath(world,area.tiles))
    ctx.save()
    ctx.clip(shape)
    ctx.drawImage(world.canvas,0,0,world.width,world.height)
    ctx.restore()
    ctx.strokeStyle='#ffdf89'
    ctx.lineWidth=1.4/scale
    ctx.stroke(shape)
    const cells=atlas.districts.reach?.bySettlement?.[selected]
    if(cells?.length){
      const focus=new Path2D(territoryPath(world,cells))
      ctx.fillStyle='#f8b531a6'
      ctx.fill(focus)
      ctx.stroke(focus)
    }
    for(const id of area.places){
      const p=world.points.get(id)
      if(!p)continue
      const radius=(p.kind==='city'?6:4)/scale
      ctx.beginPath()
      ctx.arc(p.x,p.y,radius,0,Math.PI*2)
      ctx.fillStyle=id===data.settlement?.node?'#bd2e21':'#1e4044'
      ctx.fill()
      ctx.strokeStyle='#fff3ca'
      ctx.stroke()
    }
  }
  function map(){
    const {territory,nodes,reach,world}=atlas.districts
    if(!area)return blank(t('영토 지도를 불러오지 못했습니다.','Territory map unavailable.'))
    const cities=area.places.filter(id=>nodes[id].level===3).length
    const wild=territory.land.get(area.nation)?.tiles.length??0
    const units=n=>number(n)+t('칸',n===1?' tile':' tiles')
    const choices=[...territory.land.values()].sort((a,b)=>a.nation-b.nation || a.id-b.id)
    return `<select id="district" aria-label="${t('지역 선택','Choose a region')}">${choices.map(a=>
      `<option value="${a.id}" ${a===area?'selected':''}>${district(a)} · ${units(a.tiles.length)}</option>`).join('')}</select>
      ${world?`<canvas width="462" height="201" id="districtMap" role="img" aria-label="${district(area)}"></canvas>`:''}
      ${title(place(area.nation),t('육지 ','Land ')+units(territory.realms.get(area.nation)))}
      <p>${t('왕령 황무지','Crown waste')} ${units(wild)} · ${t('도시','Cities')} ${cities} · ${t('마을','Villages')} ${area.places.length-cities}</p>
      ${reach?`<p class="radius">${t('영향 반경','Reach')} · ${t('도시','City')} ${units(reach.city)} / ${t('마을','Village')} ${units(reach.village)}</p>`:''}
      <div class="districtPlaces">${area.places.map(id=>`<button id="settlement${id}" data-node="${id}" ${id===data.settlement?.node?'aria-current="location"':''}>
        <small>${nodes[id].level===3?t('도시','City'):t('마을','Village')}</small>${place(id)}
        ${reach?.bySettlement?.[id]?.length?`<small>${units(reach.bySettlement[id].length)}</small>`:''}</button>`).join('')}</div>`
  }
  function people(){
    if(!here())return blank(t('이 지역의 마을이나 도시에 도착하면 현지 민심과 구휼 기록을 볼 수 있습니다.','Visit a town in this region to see local sentiment and relief.'))
    const {node,discontent:d,civic:{chest,splendour:s},names}=data.settlement
    const bar=(name,value)=>`<div>${name}<b>${pct(value)}</b><progress max="1000" value="${value}" aria-label="${name}"></progress></div>`
    return title(place(node),t('지난 분기 불만도','Last quarter’s discontent')+' '+pct(d.figure))+
      `<div class="pressures">${bar(t('생필품 부족','Shortages'),d.causes.want)}${bar(t('통행 부담','Tolls'),d.causes.burden)}${bar(t('일자리·임금','Jobs and wages'),d.causes.work)}</div>
      <dl>${line(t('세금 징수율','Tax collection'),pct(d.collectedPermille))}
      ${d.pacePermille==null?'':line(t('농노 해방 속도','Emancipation rate'),pct(d.pacePermille)+t(' · 평시 대비',' of normal'))}
      ${line(t('지난 분기 위엄','Splendour last quarter'),t('천 명당 ','Per 1,000 people ')+number(s.perThousand)+' · '+t(`${s.peers}곳 중 ${s.rank}위`,`Rank ${s.rank} of ${s.peers}`))}</dl>
      ${title(t('사원 구휼금','Temple relief'),t('올해','This year'))}
      ${chest?`<dl>${line(t('잔액 / 한도','Balance / limit'),money(chest.coins)+' / '+money(chest.room))}
        ${line(t('기부 / 지급','Donations / aid'),money(chest.given)+' / '+money(chest.paid))}</dl>`:blank(t('이곳에서 이용하는 구휼 금고가 없습니다.','No relief chest serves this town.'))}
      ${title(t('원산지 보호 상품','Protected goods'),t('현지 시장','Local market'))}
      ${names.length?table([t('상품','Item'),t('원산지','Origin'),t('재고','Stock'),t('할증률','Premium')],
        names.map(r=>[base(r.good),place(r.region),number(r.stock),signed(r.premiumPermille)])):
        blank(t('보호 명칭이 붙은 재고가 없습니다.','No protected goods in stock.'))}`
  }
  function guilds(){
    const rows=data.groups.filter(r=>r.guild && r.guild.region===area?.id)
    if(!rows.length)return blank(t('이 땅을 관할하는 길드가 없습니다.','No guild covers this land.'))
    return title(t('지역 길드','Regional guilds'),t('미수락 물량 · 올해 납품량','Units still open · delivered this year'))+
      rows.map(({group,style,stepPermille,guild:g})=>{
        const merchant=g.trade<0
        const name=merchant?t('상인 길드','Merchants'):tradeName(data.trades[g.trade])
        const policy=merchant?(style?t('담합형','Cartel'):t('가격 경쟁형','Undercutter')):(style?t('폐쇄형','Closed'):t('개방형','Open'))
        const roll=merchant?t('상인','Merchants')+' '+number(g.members)+' · '+t('보험료 조정','Premium adjustment')+' '+signed(stepPermille):
          t('공방','Workshops')+' '+number(g.members)+' · '+t('상회 소유','Company owned')+' '+pct(g.companiesPermille)+' · '+t('최대 소유주','Largest owner')+' '+pct(g.largestOwnerPermille)
        return `<div class="guildRow"><div><strong>${name} #${group}</strong> · ${policy}${g.firstRightOff?' · '+t('올해 회원 우선권 중지','Priority suspended this year'):''}
          <small>${roll}${g.names.length?' · '+t('보호 품목','Protected')+' '+g.names.map(base).join(', '):''}</small></div>
          <b>${number(g.unitsOpen)} / ${number(g.unitsFilled)}</b>
          <button data-requests-for="${group}">${t('의뢰','Requests')} ${g.ordersOpen} ›</button></div>`
      }).join('')
  }
  const holder=h=>h==='Player'?t('플레이어','Player'):h==='Nobody'?t('권리자 없음','Unclaimed'):
    place(h.Nation??h.House)+ (h.Nation!=null?t(' 국유',' · State'):t(' 가문',' · House'))
  function works(){
    const sites=data.works.sites.filter(w=>seat(w.place))
    const all=atlas.districts.tiles?.land?.works??[]
    const local=all.filter(w=>w.granted_by.includes(area?.id))
    const site=w=>{
      const rests={Coins:t('자금 부족','Out of funds'),Material:t('자재 조달 지연','Awaiting supplies'),None:t('진행 중','Active')}
      const goods=w.lacks.map(g=>product(g.key)+' × '+number(g.quantity))
      if(w.unknownMaterials)goods.push(t('미공개 자재','Undisclosed supplies'))
      const destination=w.road?' → '+place(w.road.destination):''
      const costs=w.road?'<small>'+t('기준 공사비 ','Base construction cost ')+money(w.road.estimate)+
        ' · '+t('잔여 기준액(예치금 포함) ','Remaining estimate including escrow ')+money(w.road.remaining)+
        ' · '+atlas.area(0,w.road.continent)+'</small>':''
      return `<div class="workProgress"><strong>${atlas.workName(w.kind)} · ${place(w.place)}${destination}</strong> · ${holder(w.holder)}
        <progress aria-label="${t('공사 진척도','Construction progress')}" max="${w.weeks}" value="${w.steps}"></progress>
        ${w.steps} / ${w.weeks}${t('주',' weeks')} · ${rests[w.rest]}
        <small>${t('남은 자재','Still needed')} · ${goods.join(', ')||t('모두 확보','All supplied')}</small>${costs}</div>`
    }
    return title(t('건설 현장','Building sites'),t('착공한 정착지 기준','By starting settlement'))+
      (sites.map(site).join('')||blank(t('자재를 조달하는 현장이 없습니다.','No sites are awaiting construction supplies.')))+
      title(t('토지와 시설','Land and works'),t('이 지역에 걸친 사업','Includes works crossing the border'))+
      (local.length?table([t('종류','Work'),t('권리자','Holder'),t('진행','Status'),t('상태','Condition'),t('유지 의무','Upkeep'),t('권리 만기','Term')],
        local.map(w=>[atlas.workName(w.kind)+(w.level?' '+t(w.level+'호','No. '+w.level):'')+`<small>${number(w.tiles.length)}${t('칸',' tiles')}</small>`,holder(w.holder),
          w.finished?t('완공','Complete'):w.finished_by>=0?earliest(w.finished_by):t('공사 중','Under way'),pct(w.condition),
          w.duty==='Upkeep'?t('있음','Yes'):'—',w.term==null?'—':week(w.term)])):blank(t('이 땅에 등록된 사업이 없습니다.','No works registered on this land.')))
  }
  function reason(why){
    if(why==='Road')return t('도로 개선','Better roads')
    if(why.Copies!=null)return place(why.Copies)+t(' 가문 모방',' · following their example')
    if(why.Hunger!=null)return t('작년 식량 충족률 ','Last year’s food supply ')+pct(why.Hunger)
    if(why.Discontent!=null)return t('불만도 ','Discontent ')+pct(why.Discontent)
    if(why.Payback!=null)return t('회수 기간 '+number(why.Payback)+'년',number(why.Payback)+' years to repay')
    return t('위엄 경쟁 · 역전에 필요한 점수 ','Splendour needed to overtake rival ')+number(why.Rival)
  }
  function houses(){
    const nation=data.nations.find(n=>n.node===area?.nation)
    const rows=data.houses.filter(h=>seat(h.node)||h.node===area?.nation)
    const investments=t(['추세','가치','안전'],['Trend','Value','Safety'])
    const rule=t(['개발','징수','추종'],['Improver','Extractor','Matcher'])
    return (nation?title(place(nation.node),t('국고 차입금 · 이자 포함','Treasury borrowing with interest'))+
      `<dl>${line(t('왕실에 진 빚','Owed to the Crown'),money(nation.toCrown))}${line(t('귀족에게 진 빚','Owed to nobles'),money(nation.toNobles))}</dl>`:'')+
      title(t('가문과 건설 계획','Houses and plans'),t('통행료는 국가 기준과의 단계 차이','Tolls in steps above the national rate'))+
      (rows.length?table([t('소재지','Seat'),t('투자 / 통치','Investment / rule'),t('통행료 / 감세 단계','Toll / relief steps'),t('진행 중이거나 저축 중인 사업','Current work or savings goal')],
        rows.map(({node,investing,ruling,tollStep,reliefStep,work,next})=>[place(node),(investments[investing]??'—')+' / '+(rule[ruling]??'—'),(tollStep??'—')+' / '+reliefStep,
          work?atlas.workName(work.kind)+' · '+t('공사 중','Under way')+' · '+earliest(work.finishedBy):
          next?atlas.workName(next.kind)+' · '+money(next.saved)+' / '+money(next.price)+'<small>'+reason(next.why)+'</small>':'—'])):
        blank(t('공개된 가문이 없습니다.','No houses to report.')))
  }
  function firms(){
    const rows=data.groups.filter(r=>!r.guild && (seat(r.node)||r.node===area?.nation))
    const names={carrier:t('운송사','Carrier'),tradingCompany:t('상단','Trading company'),tradeBank:t('무역은행','Trade bank'),wholesaler:t('도매상','Wholesaler')}
    const banks=t(['확장형','신중형','추종형'],['Expanding','Prudent','Matching'])
    const wholesalers=t(['박리형','비축형'],['Low margin','Stockpiling'])
    return title(t('상단과 금융기관','Traders and banks'),t('현지 사업자와 국립 기관','Local firms and national institutions'))+
      (rows.length?table([t('기관','Organisation'),t('소재지','Seat'),t('공개 성향','Public policy'),t('현재 조건과 운송 기록','Rates and carriage record')],
        rows.map(({group,node,kind,style,stepPermille,record})=>[names[kind]+' #'+group,place(node),
          style==null?'—':(kind==='tradeBank'?banks:wholesalers)[style],
          record?t('종료 '+number(record.loads)+'건 중 귀책 실패 '+number(record.faults)+'건',number(record.loads)+' closed · '+number(record.faults)+' at fault'):
          kind==='tradeBank'?t('대출 금리 조정 ','Loan rate adjustment ')+signed(stepPermille):
          t('최소 마진 ','Minimum margin ')+pct(stepPermille)]))+
        `<p class="radius">${t('운송 기록은 해마다 절반씩 줄어듭니다.','Carriage counts are halved each year.')}</p>`:
        blank(t('공개된 사업자가 없습니다.','No firms to report.')))
  }
  const action=kind=>kind==='ShowGoods'?t('전시','Exhibit'):t('회수','Reclaim')
  const outcome=({kind,treasure})=>kind==='TakeBackTreasure'?t('수레에 싣습니다.','Goes back in your cart.'):
    treasure?t('보물은 이곳에서 다시 회수할 수 있습니다.','You can reclaim this treasure here.'):
    t('이 사치품은 소비되며 회수할 수 없습니다.','This luxury is consumed and cannot be reclaimed.')
  function choices(){
    const {place,choices,held}=data.works.show
    return [...choices,...held.filter(r=>r.place===place)].map((row,i)=>({...row,kind:i<choices.length?'ShowGoods':'TakeBackTreasure'}))
  }
  function display(){
    const {held,place:at}=data.works.show
    const rows=choices()
    return title(t('내 전시품','My exhibits'),t('모든 정착지','All settlements'))+
      (held.length?table([t('전시장','Exhibition'),t('보물','Treasure'),t('수량','Quantity')],held.map(r=>[place(r.place),product(r.key),number(r.quantity)])):
        blank(t('전시 중인 보물이 없습니다.','You have no treasure on display.')))+
      title(t('전시와 회수','Exhibit and reclaim'),at==null?'':place(at))+
      (at==null?blank(t('나라에 속한 정착지에서 전시할 수 있습니다.','Visit a settlement within a nation to exhibit goods.')):
        !rows.length?blank(t('수레에 전시할 사치품이나 보물이 없고, 이곳에서 회수할 보물도 없습니다. 이번 주 매입품은 다음 주부터 전시할 수 있습니다.',
          'No eligible luxury goods or treasures in the cart and no treasure to reclaim here. New purchases can be exhibited next week.')):
        `<form id="exhibitOrder"><label>${t('품목','Item')}<select id="exhibitGood">${rows.map((r,i)=>`<option value="${i}">${action(r.kind)} · ${product(r.key)} × ${number(r.quantity)}</option>`).join('')}</select></label>
          <label>${t('수량','Quantity')}<input id="exhibitUnits" type="number" required min="1" max="2147483647" step="1" value="1"></label>
          ${button('previewShow',t('처리 수량 확인','Review quantity'))}
          <p id="exhibitNote" role="status"></p></form>`)
  }
  function payload(){
    const {kind,good}=choices()[byId('exhibitGood').selectedIndex]
    return {kind,good,quantity:byId('exhibitUnits').valueAsNumber}
  }
  function summary(r){
    return `${place(r.place)} · ${action(r.kind)} · ${product(r.key)} × ${number(r.filled)}`
  }
  function receipt(r){
    return `<p>${goodsIcon({name:r.key})} ${summary(r)}</p>
      <p>${t('신청','Requested')} ${number(r.quantity)} · <b>${t('처리 예정','To process')} ${number(r.filled)}</b></p>
      <p>${outcome(r)} ${t('확정하면 한 주가 진행됩니다.','Confirming advances one week.')}</p>`
  }
  const pages={people:['민심·구휼','Welfare',people],guilds:['길드','Guilds',guilds],houses:['가문','Houses',houses],
    works:['건설','Works',works],firms:['상단·은행','Firms & banks',firms],display:['내 전시품','My exhibits',display]}
  function fill(){
    const panel=byId('districtDetail')
    panel.innerHTML=pages[tab][2]()
    panel.scrollTop=0
    for(const el of stage.querySelectorAll('[data-register]'))el.setAttribute('aria-pressed',String(el.dataset.register===tab))
    if(byId('exhibitGood')){
      const select=byId('exhibitGood')
      select.onchange=()=>{byId('exhibitNote').textContent=outcome(choices()[select.selectedIndex])}
      select.onchange()
    }
  }
  function render(focus){
    stage.innerHTML=`<section class="paper districtBook">
      <div class="districtHeading"><h2>${t('지역 현황','Region report')}</h2><button id="returnCommunity">${t('돌아가기','Back')}</button></div>
      ${map()}</section>
      <section class="paper districtRegister"><nav aria-label="${t('지역 장부','Regional records')}">
        ${Object.entries(pages).map(([key,[ko,en]])=>`<button id="register-${key}" data-register="${key}" aria-controls="districtDetail">${t(ko,en)}</button>`).join('')}
      </nav><div id="districtDetail" tabindex="0" role="region" aria-labelledby="register-${tab}"></div></section>`
    const {world,territory}=atlas.districts
    const canvas=byId('districtMap')
    if(canvas){
      sketch(canvas,world)
      const towns=stage.querySelector('.districtPlaces')
      const highlight=e=>sketch(canvas,world,Number(e.target.closest('button')?.dataset.node))
      for(const event of ['pointerover','focusin'])towns.addEventListener(event,highlight)
      for(const event of ['pointerleave','focusout'])towns.addEventListener(event,()=>sketch(canvas,world))
    }
    if(byId('district'))byId('district').onchange=()=>{
      area=territory.land.get(Number(byId('district').value))
      territory.selected=area.id
      if(!here() && tab==='people')tab=crown(area)?'works':'guilds'
      render('district')
    }
    stage.querySelector('.districtRegister nav').onclick=event=>{
      const key=event.target.closest('[data-register]')?.dataset.register
      if(!key||tab===key)return
      tab=key
      byId('districtDetail').setAttribute('aria-labelledby','register-'+tab)
      fill()
    }
    fill()
    ;(byId(focus)??byId('register-'+tab)).focus()
  }
  return {open,refresh:report=>{data=report},render,payload,summary,receipt,action}
}

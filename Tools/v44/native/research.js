function createResearch({stage,button,byId,safe,number,atlas}){
  const tr=(ko,en)=>window.english?en:ko
  const money=x=>window.v44Money.format(String(x),Boolean(window.english))
  const pct=x=>(x/10).toLocaleString(window.english?'en':'ko-KR')+'%'
  const trades={
    animal:['축산','Livestock','livestock'],crops:['농업','Crops','grain'],drink:['음료','Drink','ale'],
    fish:['어업','Fishing','fish'],food:['식품','Food','bread'],household:['생활용품','Household','pottery'],
    metal:['금속','Metals','iron'],mineral:['광물','Minerals','ore'],power:['동력','Power','charcoal'],
    specialty:['특산품','Specialties','saffra_spice'],textile:['직물','Textiles','cloth'],tools:['도구','Tools','hand_tools'],
    vehicle:['운송','Transport','cart'],wood:['목재','Wood','timber']
  }
  const actions=()=>({
    FoundResearchHouse:tr('연구소 건설','Build a research house'),
    RaiseResearchHouse:tr('연구소 증축','Expand a house'),
    StartResearch:tr('연구 착수','Start research'),StopResearch:tr('연구 중지','Stop research'),
    SellRight:tr('독점 특허 개방','Open a patent'),BuyUse:tr('기술 사용권 매입','Buy a technology licence')
  })
  let data,selected
  const tradeName=key=>trades[key]?.[window.english?1:0]??safe(key)
  const trade=id=>tradeName(data.trades[id])
  const era=n=>tr(n+'시대','Era '+n)
  const years=n=>tr(n+'년',n===1?'1 year':n+' years')
  const owner=g=>g==='State'?tr('국가','State'):tr('상회 #','Company #')+g.Group
  const title=t=>trade(t.trade)+' · '+era(t.era)
  const house=h=>tr('연구소 ','House ')+(h.slot+1)+' · '+tr(h.level+'단계','Lv. '+h.level)
  const expiry=until=>tr((until+1)+'주차 특허 만료','Patent expires in week '+(until+1))
  const select=(id,label,options)=>`<label>${label}<select required id="${id}">${options.map(([value,text])=>
    `<option value="${value}">${text}</option>`).join('')}</select></label>`
  const progress=t=>t.finished>=0?100:Number(BigInt(t.points)*10000n/BigInt(t.of))/100
  const aim=h=>h.aim?.Node!=null?title(data.techs[h.aim.Node]):trade(h.aim.Quality)+' '+tr('품질','quality')
  const patents=()=>data.techs.filter(t=>t.right?.kept && t.right.holder.Group===data.company)
  function workshops(t,buying){
    const state=w=>{
      if(w.running)return tr('사용 중','In use')
      if(w.usable)return w.local?tr('현지 기술 사용 가능','Local technology available'):tr('사용권 적용','Licensed')
      if(w.local)return tr('현지 독점','Local monopoly')
      return buying?tr('매입 시 적용','Covered by purchase'):tr('현지 미개발','Not developed locally')
    }
    return (t.workshops??[]).map(w=>atlas.place(w.place)+' #'+w.id+' · '+state(w)).join('<br>')
  }
  function offerDetails(offer,price){
    const terms=[offer.nation===data.nation?tr('본국','Home'):tr('외국','Foreign'),atlas.place(offer.country),
      title(data.techs[offer.tech]),tr('특허권자 ','Holder ')+owner(offer.holder),tr('매입비 ','Price ')+money(price)]
    if(offer.affordable===false)terms.push(tr('상회 자금 부족','Insufficient company funds'))
    terms.push(expiry(offer.until),tr('생산 시 로열티 ','Production royalty ')+pct(offer.free?0:data.royalty))
    return terms.join(' · ')+'<br>'+tr('현지에서 아직 개발하지 않은 기술에 적용됩니다.','Applies where the technology has not been developed locally.')+
      '<br>'+(workshops(data.techs[offer.tech],true)||tr('해당하는 보유 사업장이 없습니다.','No matching workshops owned.'))
  }
  function idle(h){
    if(h.idle_since==null)return tr('대기 중','Idle')
    const week=h.idle_since+1, elapsed=data.turn-h.idle_since
    return tr(week+'주차부터 대기 · '+elapsed+'주 경과','Idle since week '+week+' · '+elapsed+(elapsed===1?' week':' weeks'))
  }
  function qualityRows(nation){
    const averages=new Map((data.nations??[]).filter(x=>x.nation===nation).map(x=>[x.trade,x.permille]))
    return data.levels.map(x=>`<tr><th>${trade(x.trade)}</th><td>${data.company<0?'—':pct(x.permille)}</td>
      <td>${averages.has(x.trade)?pct(averages.get(x.trade)):'—'}</td><td>${pct(x.best)}</td><td>${pct(x.limit)}</td></tr>`).join('')
  }
  function detail(t){
    const patent=t.right, licence=t.licence, sites=workshops(t,false)
    const state=t.finished>=0?tr('완료','Complete'):t.open?tr('연구 가능','Available'):tr('선행 기술 필요','Prerequisites needed')
    return `<h3>${title(t)} <small>${state} · ${number(t.points)} / ${number(t.of)}</small></h3>
      <dl><dt>${tr('선행 기술','Requires')}</dt><dd>${t.before.map(id=>title(data.techs[id])).join(', ')||'—'}</dd>
      <dt>${tr('기여','Contributions')}</dt><dd>${t.givers.map(([g,n])=>owner(g)+' '+number(n)).join(' · ')||'—'}</dd>
      <dt>${tr('특허','Patent')}</dt><dd>${patent?[owner(patent.holder),patent.kept?tr('독점','Exclusive'):tr('개방','Open'),expiry(patent.until)].join(' · '):'—'}</dd>
      ${licence?`<dt>${tr('보유 사용권','Licence held')}</dt><dd>${atlas.place(licence.country)} · ${licence.holder?owner(licence.holder)+' · '+expiry(licence.until):tr('특허 만료','Patent expired')}</dd>`:''}
      ${sites?`<dt>${tr('우리 사업장','Our workshops')}</dt><dd>${sites}</dd>`:''}
      <dt>${tr('새 생산 방식','New methods')}</dt><dd>${t.opens.map(k=>safe(window.names43?.facilityName(k)??k)).join(', ')||'—'}</dd>
      <dt>${tr('연간 예상 이익','Est. yearly gain')}</dt><dd>${money(t.worth_a_year)}</dd></dl>`
  }
  function card(t){
    const image=trades[data.trades[t.trade]]?.[2]??'books'
    return `<button type="button" data-tech="${t.tech}" aria-pressed="${selected===t.tech}">
      <img src="assets/goods/${image}.png" alt=""><span>${trade(t.trade)}</span>
      <small>${t.finished>=0?tr('완료','Done'):t.open?progress(t)+'%':tr('잠김','Locked')}</small>
      <progress aria-label="${title(t)}" max="100" value="${progress(t)}"></progress></button>`
  }
  function render(focus){
    const d=data, t=d.techs[selected]
    const countries=new Map((d.nations??[]).map(n=>[n.nation,atlas.place(n.country)]))
    const nation=countries.has(d.nation)?d.nation:countries.keys().next().value
    const tree=[...new Set(d.techs.map(x=>x.era))].map(n=>`<section><h3>${era(n)}</h3>
      ${d.techs.filter(x=>x.era===n).map(card).join('')}</section>`).join('')
    const projects=d.houses.map(h=>`<li><b>${house(h)}</b> · ${h.aim?
      aim(h)+' · '+h.paid_weeks+'/'+h.years*d.weeks+tr('주',' w')+(h.unpaid?' · '+tr('미납 ','Unpaid ')+h.unpaid:''):idle(h)}</li>`).join('')
    stage.innerHTML=`<section class="paper researchBook">
      <h2>${tr('기술 계보','Technology tree')} <small>${d.country?atlas.place(d.country):''}</small></h2>
      <div class="techTree">${tree}</div>
      <div id="study" aria-live="polite">${t?detail(t):tr('연구할 기술이 없습니다.','No technologies available.')}</div>
    </section>
    <section class="paper researchDesk">
      <div class="labTitle"><img src="assets/ui/research-house.png" alt=""><div><h2 id="labHeading">${tr('연구소','Research houses')}</h2>
      ${d.company<0?tr('상회 설립 후 연구를 시작할 수 있습니다.','Found a company to begin.'):tr('상회 자금','Company funds')+' · '+atlas.area(0,d.currency)+'<br>'+money(d.cash)}</div></div>
      <div class="researchBody" tabindex="0" role="region" aria-labelledby="labHeading">
      ${projects?`<ul>${projects}</ul>`:''}
      ${d.company<0?'':`<form>${select('researchAction',tr('업무','Action'),Object.entries(actions()))}
        <div id="researchChoices"></div>${button('previewBusiness',tr('비용과 결과 확인','Review cost and effect'))}</form>`}
      <h3 id="qualityHeading">${tr('업종별 품질','Quality by trade')}</h3>
      ${countries.size?select('qualityNation',tr('비교 국가','Nation'),[...countries]):''}
      <div class="qualityLevels" tabindex="0" role="region" aria-labelledby="qualityHeading">
      <table><caption>${tr('국가 평균은 기본 생산량으로 가중합니다. — 자료 없음','National average weighted by base output. — No data')}</caption>
      <thead><tr>${[tr('업종','Trade'),tr('우리 상회','Company'),tr('국가 평균','National avg.'),tr('세계 최고','Best'),tr('연구 한도','Limit')].map(x=>'<th>'+x+'</th>').join('')}</tr></thead>
      <tbody id="qualityRows">${qualityRows(nation)}</tbody></table></div></div>
    </section>`
    const country=byId('qualityNation')
    if(country){
      country.value=String(nation)
      country.onchange=()=>{byId('qualityRows').innerHTML=qualityRows(Number(country.value))}
    }
    stage.querySelector('.techTree').onclick=event=>{
      const b=event.target.closest('[data-tech]')
      if(!b)return
      stage.querySelector('[aria-pressed="true"][data-tech]').setAttribute('aria-pressed','false')
      b.setAttribute('aria-pressed','true')
      selected=Number(b.dataset.tech)
      byId('study').innerHTML=detail(d.techs[selected])
      const choice=byId('researchAim')
      if(choice && d.techs[selected].open)choice.value='t'+selected
    }
    if(d.company>=0){
      byId('researchAction').onchange=choices
      choices()
    }
    const first=stage.querySelector('[data-tech][aria-pressed="true"]')
    ;(byId(focus)||first)?.focus()
  }
  function choices(){
    const d=data, kind=byId('researchAction').value
    const controls=[]
    let problem=''
    if(['RaiseResearchHouse','StartResearch','StopResearch'].includes(kind)){
      const houses=d.houses.filter(h=>kind==='RaiseResearchHouse'||(kind==='StartResearch'?!h.aim:h.aim))
      if(!houses.length)problem=tr('이 업무에 맞는 연구소가 없습니다.','No eligible house.')
      controls.push(select('researchSlot',tr('연구소','House'),houses.map(h=>[h.slot,house(h)])))
    }
    if(kind==='StartResearch'){
      const aims=d.techs.filter(t=>t.open).map(t=>['t'+t.tech,title(t)])
      for(const x of d.levels)if(x.permille<x.limit)aims.push(['q'+x.trade,trade(x.trade)+' '+tr('품질','quality')])
      if(!aims.length)problem=tr('지금 시작할 과제가 없습니다.','No projects available.')
      controls.push(select('researchAim',tr('과제','Project'),aims),
        select('researchYears',tr('기간','Term'),d.terms.map(t=>[t.years,years(t.years)+' · +'+pct(t.extra)])))
    }
    if(kind==='SellRight'||kind==='BuyUse'){
      const list=kind==='SellRight'?patents().map(t=>[t.tech,title(t)]):
        d.offers.map((r,i)=>[i,atlas.place(r.country)+' · '+title(d.techs[r.tech])])
      if(!list.length)problem=tr('해당하는 특허가 없습니다.','No eligible patents.')
      controls.push(select('researchRight',tr('기술','Technology'),list))
      if(kind==='BuyUse')controls.push('<p id="researchOffer" role="status" tabindex="0"></p>')
    }
    byId('researchChoices').innerHTML=problem?`<p role="status">${problem}</p>`:controls.join('')
    byId('previewBusiness').disabled=Boolean(problem)
    if(kind==='BuyUse'&&!problem){
      const right=byId('researchRight')
      right.onchange=()=>{
        const offer=d.offers[Number(right.value)], description=byId('researchOffer')
        description.innerHTML=offerDetails(offer,offer.cost)
        description.scrollTop=0
        byId('previewBusiness').disabled=offer.affordable===false
      }
      right.onchange()
    }
    if(byId('researchAim') && d.techs[selected]?.open)byId('researchAim').value='t'+selected
  }
  function payload(){
    const kind=byId('researchAction').value
    const cmd={kind}
    if(byId('researchSlot'))cmd.slot=Number(byId('researchSlot').value)
    if(kind==='StartResearch'){
      const aim=byId('researchAim').value
      cmd[aim[0]==='q'?'trade':'tech']=Number(aim.slice(1))
      cmd.years=Number(byId('researchYears').value)
    }
    if(kind==='SellRight'||kind==='BuyUse'){
      const id=Number(byId('researchRight').value)
      const r=kind==='SellRight'?{nation:data.nation,tech:id}:data.offers[id]
      return {kind,nation:r.nation,tech:r.tech}
    }
    return cmd
  }
  function effect(r){
    const d=data,h=d.houses.find(x=>x.slot===r.slot)
    const weekly=(x,level)=>money(BigInt(x)*BigInt(level))
    const upkeep=level=>tr('주당 유지비 ','Weekly upkeep ')+weekly(d.upkeep,level)
    switch(r.kind){
      case 'FoundResearchHouse':return tr('본사에 1단계 연구소 건설','Build a level 1 house at headquarters')+' · '+upkeep(1)
      case 'RaiseResearchHouse':return house(h)+' → '+tr((h.level+1)+'단계','Lv. '+(h.level+1))+' · '+upkeep(h.level+1)+
        (h.aim?' · '+tr('주당 연구비 ','Weekly pay ')+weekly(d.pay,h.level+1):'')
      case 'StartResearch':{
        const topic=r.trade!=null?trade(r.trade)+' '+tr('품질','quality'):title(d.techs[r.tech])
        return [house(h),topic,years(r.years),tr('주당 연구비 ','Weekly pay ')+weekly(d.pay,h.level),upkeep(h.level),
          number(BigInt(d.points)*BigInt(h.level))+tr('점/주',' pts/week'),
          tr('완주 보너스 +','Completion bonus +')+pct(d.terms.find(t=>t.years===r.years).extra)].join(' · ')
      }
      case 'StopResearch':return house(h)+' · '+aim(h)+' · '+tr('기여분은 남고 완주 보너스는 받지 못합니다.','Contributions remain. The completion bonus is lost.')+' '+upkeep(h.level)
      case 'SellRight':return title(d.techs[r.tech])+' · '+expiry(d.techs[r.tech].right.until)+' · '+
        tr('독점을 포기합니다. 면제 대상 외에는 생산 시 로열티를 냅니다.','Ends exclusivity. Non-exempt producers pay royalties.')+' '+pct(d.royalty)
      case 'BuyUse':{
        const offer=d.offers.find(o=>o.tech===r.tech && o.nation===r.nation)
        return offerDetails(offer,r.cost)+'<br>'+tr('매입비에 환전 비용 포함','Price includes exchange fees')
      }
    }
  }
  function receipt(r){
    return `<h3>${actions()[r.kind]}</h3><p>${effect(r)}</p>
      <dl><dt>${tr('상회 자금','Company funds')}</dt><dd>${money(r.before)}</dd>
      <dt>${tr('즉시 비용','Immediate charge')}</dt><dd>${money(r.cost)}</dd>
      <dt>${tr('지급 후 잔액','After payment')}</dt><dd>${money(r.balance)}</dd></dl>
      <p>${tr('확정하면 한 주가 진행됩니다. 주간 정산 후 잔액은 달라질 수 있습니다.','Confirmation advances one week. Weekly settlement can change the balance.')}</p>`
  }
  function show(read){
    data=read
    selected=data.techs.find(t=>t.open)?.tech??0
  }
  const summary=r=>actions()[r.kind]+' · '+money(r.cost)
  return {show,render,payload,receipt,summary,tradeName}
}

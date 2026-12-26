function createInsights({stage,button,byId,safe,number,label,trips,atlas}){
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  const tabs=['주간','월간','연간','현지 거래가','지역 비교','경제 지표','기업 공시','신문','연대기','상단 이동']
  const kinds={CropFailure:'흉작',WorkedOutMine:'광산 고갈',NewRoad:'도로 개통',Boom:'호황',
    StateDecision:'정부 결정',Contract:'계약',Bankruptcy:'파산',FraudDetected:'부정 적발',
    OfficeRelease:'통계 발표',Disclosure:'기업 공시',RedFlag:'위험 신호',FraudRumour:'부정 의혹',ContractBroken:'계약 파기'}
  const papers={Gazette:'관보',Optimist:'낙관지',Pessimist:'비관지'}
  const tones={positive:'긍정',negative:'부정',neutral:'중립'}
  let tab=0,page=0,focusId='',marketId=null
  function period(week){
    const year=Math.floor((week-1)/52)+1,w=(week-1)%52
    const quarter=Math.floor(w/13),inQuarter=w%13
    const month=quarter*3+1+(inQuarter>=4?1:0)+(inQuarter>=8?1:0)
    return [week+'주차',year+'년 '+month+'월',year+'년'][tab]
  }
  function contents(v){
    const data=v.insights,site=id=>trips.site(v,id)
    // The large world numbers its continents, the small one names them.
    const area=c=>typeof c==='number'?atlas.area(0,c):atlas.place(c)
    const nodes=new Map(v.atlas.nodes.map(n=>[n.id,n]))
    const cancelled=new Set(v.ledger.filter(r=>r.action==='cancelPurchase' && r.cancelledReceipt!=null).map(r=>r.cancelledReceipt))
    const trades=v.ledger.filter(r=>!r.action && ['buy','sell'].includes(r.side)
      && !(r.side==='buy' && cancelled.has(r.receipt))).reverse()
    const date=r=>r.year+'년'+(r.quarter?' '+r.quarter+'분기':' 연간')
    if(tab<3){
      const groups=new Map()
      for(const r of trades){
        const stamp=period(r.orderWeek),currency=nodes.get(r.from)?.continent
        const area=currency??('거래지 #'+r.from)
        const key=JSON.stringify([stamp,area])
        if(!groups.has(key)) groups.set(key,{stamp,area,count:0,buy:0n,sell:0n})
        const group=groups.get(key)
        group.count++
        group[r.side]+=BigInt(r.total)
      }
      return ['상품 체결 주 기준 · 월은 분기마다 4·4·5주 · 수수료 반영 · 판매 수령액은 이익과 다릅니다.',
        [...groups.values()].map(r=>[r.stamp+' · '+area(r.area),'체결 '+r.count+'건', '매입 지출 '+money(r.buy),'판매 수령 '+money(r.sell)])]
    }
    if(tab===3){
      const rows=trades.filter(r=>!v.journey.active && r.from===v.node)
        .flatMap(r=>r.fills.map(fill=>({...r,fill})))
      return ['현재 정착지에서 직접 체결한 가격 · 수수료 제외 · 여행 중에는 조회할 수 없습니다.',
        rows.map(r=>[label(r),site(r.from)+' · '+area(nodes.get(r.from)?.continent??'통화 미상'),r.orderWeek+'주차', (r.side==='buy'?'매입':'판매')+' 단가 '+money(r.fill.price)])]
    }
    if(tab===4){
      const names=new Map((v.goods??[]).map(g=>[g.good,g]))
      const markets=(v.knownQuotes??[]).filter(m=>marketId===null || m.node===marketId)
      const rows=markets.flatMap(m=>{
        const live=!v.journey.active && m.node===v.node
        const stamp=live?'실시간':m.weeksAgo+'주 전'
        const where=site(m.node)+' · '+area(nodes.get(m.node)?.continent??'통화 #'+m.currency)
        return m.prices.map(p=>({...p,stamp,area:where}))
      }).sort((a,b)=>a.good-b.good)
      const hint=marketId===null?
        (v.journey.active?'여행 중에는 마지막으로 확인한 시세만 표시됩니다.':'현재 마을은 실시간 시세, 다른 마을은 마지막으로 확인한 시세입니다.'):
        site(marketId)+' 시세 · 지역 비교를 다시 누르면 모든 마을이 표시됩니다.'
      return [hint,rows.map(r=>[names.has(r.good)?label(names.get(r.good)):'상품 #'+r.good,r.area,r.stamp,money(r.price)])]
    }
    if(tab===5) return ['보유 기업이 열람할 수 있는 지역별 발표 자료입니다.',
      data.economy.map(r=>{
        const wages=r.metric.endsWith('(주화)')
        return [date(r),atlas.place(r.region)+' · 기업 #'+r.group,safe(r.metric.replace(/\(주화\)$/, '')),wages?money(r.amount):number(r.amount)]
      })]
    if(tab===6) return ['접촉한 기업의 최신 공개 보고서와 보유 기업의 결산 자료.',
      data.reports.map(r=>[(r.owned?'보유 ':'')+'기업 #'+r.group+' · '+date(r),'현금 '+money(r.cash),'대출 '+money(r.loans),'발행 채권 '+money(r.bonds)])]
    if(tab===7) return ['현재 열람 가능한 신문입니다. 논조와 의혹은 각 신문의 보도 내용입니다.',
      data.news.map(r=>[r.week+'주차 · '+papers[r.paper],atlas.area(0,r.continent),kinds[r.kind]??safe(r.kind),(r.subject==null?'':'대상 #'+r.subject+' · ')+(tones[r.tone]??safe(r.tone))])]
    if(tab===8) return ['상단이 도착하기 전에 일어난 지역 사건입니다.',
      data.history.map(r=>['기록 턴 '+r.turn,site(r.place),kinds[r.kind]??safe(r.kind),'']) ]
    return ['지도에서 공개된 이동 경로와 도착 예정일입니다.',
      data.routes.map(r=>[site(r.from),'→',site(r.to),r.arrival+'주차 예정'])]
  }
  function render(v,focus){
    const [hint,rows]=contents(v)
    const pages=Math.max(1,Math.ceil(rows.length/5))
    page=Math.min(page,pages-1)
    stage.innerHTML=`<section class="paper insights">
      <nav aria-label="자료 선택">${tabs.map((t,i)=>button('reportTab'+i,t)).join('')}</nav>
      <h2>${tabs[tab]}${tab<3?' 거래 요약':''} <small>${number(rows.length)}건</small></h2>
      <p>${hint}</p>
      <div class="reportRows">${rows.slice(page*5,page*5+5).map(row=>'<div>'+row.map(cell=>'<span>'+cell+'</span>').join('')+'</div>').join('')||'<p>아직 열람할 수 있는 기록이 없습니다.</p>'}</div>
      <div class="reportPages">${button('reportPrev','이전',page===0)} ${page+1} / ${pages} ${button('reportNext','다음',page+1===pages)}</div>
    </section>`
    const active=byId('reportTab'+tab)
    active.setAttribute('aria-current','page')
    const next=byId(focusId||focus)
    ;(next&&!next.disabled?next:active).focus()
    focusId=''
  }
  function click(target){
    const id=target.closest('button')?.id
    if(/^reportTab\d$/.test(id)){tab=Number(id.at(-1));page=0;marketId=null}
    else if(id==='reportPrev') page=Math.max(0,page-1)
    else if(id==='reportNext') page++
    else return false
    focusId=id
    return true
  }
  return {render,click,
    market(id){tab=4;page=0;marketId=id;focusId='reportTab4'},
    reset(){tab=page=0;focusId='';marketId=null}
  }
}

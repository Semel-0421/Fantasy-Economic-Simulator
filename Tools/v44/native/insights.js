function createInsights({stage,button,byId,safe,number,label,trips,atlas,openLadder,openReports}){
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  const tabs=[['주간','Weekly'],['월간','Monthly'],['연간','Yearly'],['현지 거래가','Local prices'],
    ['지역 비교','Compare regions'],['경제 지표','Economic indicators'],['기업 공시','Company filings'],
    ['신문','Newspapers'],['연대기','Chronicle'],['상단 이동','Caravans']]
  const macroLabels={
    market_output:['시장 산출','Market output'],
    own_account_output:['자가 산출','Own-account output'],
    government_output:['정부 산출(원가)','Government output at cost'],
    construction:['건설(원가)','Construction at cost'],
    intermediate:['중간 투입(차감)','Intermediate inputs (deduction)'],
    gdp:['GDP(생산 측)','GDP (production approach)'],
    wages:['임금','Wages'],
    public_wages:['공공 임금','Public wages'],
    wages_from_excess:['공공 임금 중 초과 준비금 지출','Public wages funded by excess reserves'],
    wages_to_towns:['공공 임금 중 도시 공공 근로','Public wages for town works'],
    wages_from_bonds:['공공 임금 중 국채 발행 재원','Public wages funded by bond issues'],
    wages_for_roads:['공공 임금 중 도로 유지','Public wages for road maintenance'],
    construction_pay:['건설 보수','Construction pay'],
    own_account_income:['자가 생산 소득','Own-account income'],
    dividends:['배당','Dividends'],
    retained_and_margin:['유보 이익과 유통 마진 (잔차)','Retained earnings and trade margins (balancing item)'],
    real_gdp:['실질 GDP(2년 차 가격)','Real GDP at year-two prices'],
    goods_deflator:['재화 디플레이터','Goods deflator'],
    gdp_deflator:['GDP 디플레이터','GDP deflator'],
    product_subsidy:['참고 · 생산 보조금','Memo · Production subsidy'],
    aid_subsidy:['참고 · 보조재 보조금','Memo · Aid goods subsidy'],
    subsidy_paid:['참고 · 보조금 지급액','Memo · Subsidies paid'],
    shipper_toll:['참고 · 화물 통행세','Memo · Freight levy'],
    road_toll:['참고 · 도로 통행료','Memo · Road tolls'],
    company_tax:['참고 · 법인세(환급 차감)','Memo · Company tax net of refunds'],
    tax_households:['참고 · 가계 세금','Memo · Household taxes'],
    tax_merchants:['참고 · 상인 세금','Memo · Merchant taxes'],
    tax_other:['참고 · 기타 세금','Memo · Other taxes'],
    service_wages:['참고 · 가사 고용 임금','Memo · Domestic service wages'],
    company_dividends:['참고 · 회사 간 배당','Memo · Dividends between companies'],
    passed_on_dividends:['참고 · 가계가 넘긴 배당','Memo · Dividends passed on by households'],
    transport_bought_in:['참고 · 운송업이 산 투입','Memo · Inputs bought by transport firms'],
    unpriced_output_units:['참고 · 가격 없는 산출 수량(개)','Memo · Units of unpriced output'],
    unpriced_input_units:['참고 · 가격 없는 투입 수량(개)','Memo · Units of unpriced inputs'],
    m0:['발행 주화 M0(주간 평균)','M0 issued coins (weekly average)'],
    m1:['M1(주간 평균)','M1 (weekly average)'],
    m2:['M2(주간 평균)','M2 (weekly average)'],
    real_balances:['실질 잔고(2년 차 바구니 가격)','Real balances at year-two basket prices'],
    velocity:['유통 속도','Velocity of money'],
    cambridge_k:['마셜 k','Cambridge k'],
    inflation:['공표 물가 상승률','Published inflation rate'],
    loan_nominal:['명목 대출 금리','Nominal loan rate'],
    loan_real:['실질 대출 금리','Real loan rate'],
    bond_nominal:['명목 채권 적용 금리','Nominal bond accrual rate'],
    bond_real:['실질 채권 적용 금리','Real bond accrual rate'],
    dln_money:['M1 로그 변화','Change in log M1'],
    dln_velocity:['유통 속도 로그 변화','Change in log velocity'],
    dln_real_gdp:['실질 GDP 로그 변화','Change in log real GDP'],
    dln_deflator:['GDP 디플레이터 로그 변화','Change in log GDP deflator'],
    quantity_residual:['화폐수량식 잔차','Quantity equation residual'],
    dln_cpi:['2년 차 바구니 물가 로그 변화','Change in log year-two basket prices'],
    quantity_residual_cpi:['화폐수량식 잔차(바구니 물가)','Quantity equation residual (basket prices)']
  }
  const kinds={CropFailure:'흉작',WorkedOutMine:'광산 고갈',NewRoad:'도로 개통',Boom:'호황',
    StateDecision:'정부 결정',Contract:'계약',Bankruptcy:'파산',FraudDetected:'부정 적발',
    OfficeRelease:'통계 발표',Disclosure:'기업 공시',RedFlag:'위험 신호',FraudRumour:'부정 의혹',ContractBroken:'계약 파기',
    Debasement:'주화 순도 인하',RecoinageStarted:'주화 재주조 시작',RecoinageCompleted:'주화 재주조 완료',
    StandardCoinChanged:'표준 주화 변경',EmergencyStarted:'비상사태 선포',EmergencyEnded:'비상사태 종료'}
  const researchNews={
    NodeFinished:['새 기술 연구를 마쳤습니다.','Research completed on a new technology.'],
    PatentKept:['한 상회가 특허를 독점합니다.','Patent holder keeps exclusive use of the technology.'],
    RightSold:['특허 보유자가 사용권을 판매합니다.','Patent holder offers licenses for the technology.'],
    EraEntered:['새 시대에 접어들었습니다.','A new era begins.']
  }
  const moneyNews={
    Debasement:'Coin fineness reduced',RecoinageStarted:'Recoinage begins',RecoinageCompleted:'Recoinage complete',
    StandardCoinChanged:'Standard coin changes',EmergencyStarted:'Emergency declared',EmergencyEnded:'Emergency ends'
  }
  const publicSections={
    fiscal:['국가 재정','Public finances'],finance:['금융 통계','Financial statistics'],
    credit:['국가 신용·비상 재정','State credit and emergencies'],metals:['귀금속 수지','Precious metal balances']
  }
  const publicButtons=()=>Object.entries(publicSections).map(([key,title])=>
    button('public-'+key,language(...title))).join('')
  const papers={Gazette:'관보',Optimist:'낙관지',Pessimist:'비관지'}
  const tones={positive:'긍정',negative:'부정',neutral:'중립'}
  const rate=bps=>number(bps/100)+'%'
  function moneyRows(m){
    if(!m)return []
    const scope=atlas.area(0,m.continent),issuer=id=>atlas.area(1,id)
    const s=m.standard,c=m.supply
    const rows=[['현지 현금',scope,window.v44Money.cash(m.cash,Boolean(window.english)),'']]
    if(s)rows.push(['표준 주화',issuer(s.issuer),'순도 '+number(s.fineness)+'‰',
      '품질 '+rate(s.qualityBps)+' · 신뢰 '+rate(s.trustBps)+' · 표준 할증 '+rate(s.premiumBps)])
    if(c){
      const target=Number(c.target),circulating=Number(c.circulating)
      const bar=target>0?` <meter aria-label="화폐 공급" min="0" max="${target}" value="${Math.max(0,Math.min(circulating,target))}"></meter>`:''
      rows.push(['화폐 공급','유통 '+money(c.circulating)+bar,'목표 '+money(c.target),'차이 '+money(c.gap)])
      for(const i of c.issued)rows.push(['발행 주화',issuer(i.issuer),'순도 '+number(i.fineness)+'‰',money(i.amount)])
    }
    for(const n of m.nations){
      rows.push(['국가별 주조',issuer(n.nation),'주조액 '+money(n.minted),
        n.mintGain==null?'':'주조 차익 '+money(n.mintGain)+' · 금속 매입 '+money(n.spentOnMetal)])
      rows.push(['보유 금속',issuer(n.nation),'솔리스 '+number(n.solith)+' · 아르젠 '+number(n.argen),'목표 '+money(n.bullionTarget)])
      if(n.credit){
        const c=n.credit
        rows.push(['주화·재정 신용',issuer(n.nation),'주화 '+rate(c.coinBps)+' · 재정 '+rate(c.fiscalBps),
          [c.debased?'순도 저하':'',c.recoining?'재주조 중':'',c.paused?'재주조 중단':''].filter(Boolean).join(' · ')])
      }
    }
    return rows
  }
  let tab=0,page=0,focusId='',marketId=null
  const stats=window.v44Statistics
  let macro=null,macroScope=0,macroPeriod=0,charts=false,metric='gdp',origin=null,includeZero=false
  let eras=null,eraNation=null,eraMethod=1,ladder=null,details=null,detailIndex=0,news=null,scopeCatalog=[]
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
    const trades=v.ledger.filter(r=>!r.action && ['buy','sell'].includes(r.side) && (r.qty==null || r.qty>0)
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
      const totals=[...groups.values()]
      const bars=stats?.tradeBars(totals)
      const totalValue=n=>bars?'<bdi>'+money(n)+'</bdi>':money(n)
      return ['체결 주 기준 · 한 분기는 4·4·5주 · 수수료 포함 · 판매 수령액은 이익과 다릅니다. 막대는 통화별 최대 차액이 기준입니다.',
        totals.map((r,i)=>[r.stamp+' · '+area(r.area),'체결 '+r.count+'건', language('매입 지출 ','Spent ')+totalValue(r.buy),language('판매 수령 ','Received ')+totalValue(r.sell),
          ...(bars?[language('거래 차액 ','Trade balance ')+bars[i]]:[])])]
    }
    if(tab===3){
      const rows=trades.filter(r=>inSettlement(v) && r.from===v.node)
        .flatMap(r=>r.fills.map(fill=>({...r,fill})))
      return ['현재 정착지에서 직접 체결한 가격 · 수수료 제외 · 여행 중에는 조회할 수 없습니다.',
        rows.map(r=>[label(r),site(r.from)+' · '+area(nodes.get(r.from)?.continent??'통화 미상'),r.orderWeek+'주차', (r.side==='buy'?'매입':'판매')+' 단가 '+money(r.fill.price)])]
    }
    if(tab===4){
      const names=new Map((v.goods??[]).map(g=>[g.good,g]))
      const markets=(v.knownQuotes??[]).filter(m=>marketId===null || m.node===marketId)
      const rows=markets.flatMap(m=>{
        const live=inSettlement(v) && m.node===v.node
        const stamp=live?'실시간':m.weeksAgo+'주 전'
        const where=site(m.node)+' · '+area(nodes.get(m.node)?.continent??'통화 #'+m.currency)
        return m.prices.map(p=>({...p,stamp,area:where}))
      }).sort((a,b)=>a.good-b.good)
      const hint=marketId===null?
        (inSettlement(v)?'현재 마을은 실시간 시세, 다른 마을은 마지막으로 확인한 시세입니다.':'여행 중에는 마지막으로 확인한 시세만 표시됩니다.'):
        site(marketId)+' 시세 · 지역 비교를 다시 누르면 모든 마을이 표시됩니다.'
      return [hint,rows.map(r=>[names.has(r.good)?label(names.get(r.good)):'상품 #'+r.good,r.area,r.stamp,money(r.price)])]
    }
    if(tab===5) return [language('보유 기업이 열람할 수 있는 지역별 발표 자료입니다.', 'Regional releases available to the companies you own.'),
      [...moneyRows(v.money),...data.economy.map(r=>{
        const wages=r.metric.endsWith('(주화)')
        return [date(r),atlas.place(r.region)+' · 기업 #'+r.group,safe(r.metric.replace(/\(주화\)$/, '')),wages?money(r.amount):number(r.amount)]
      })]]
    if(tab===6) return [language('접촉한 기업의 최신 공개 보고서와 보유 기업의 결산 자료.',
      'Latest accessible public filings and statements for companies you own.'),
      [...new Map(data.reports.map(r=>[filingId(r),r])).values()].map(r=>[button(filingId(r),(r.owned?language('보유 ','Owned '):'')+
        language('기업 #','Company #')+r.group+' · '+filingDate(r)),
        language('현금 ','Cash ')+money(r.cash),language('대출 ','Loans ')+money(r.loans),
        language('발행 채권 ','Bonds issued ')+money(r.bonds)])]
    if(tab===7) return [language('현재 열람 가능한 신문입니다. 논조와 의혹은 각 신문의 보도 내용입니다.',
      'Available newspapers. Opinions and allegations are attributed to each paper.'),
      (news??data.news).map(r=>{
        const story=researchNews[r.kind]
        const local=v.bankHere?.nation
        const where=!(local>=0)?'':local===r.nation?language('국내 · ','Domestic · '):language('국외 · ','Abroad · ')
        const hasNation=r.nation!=null && r.kind!=='StandardCoinChanged'
        return [language(r.week+'주차 · '+papers[r.paper],'Week '+r.week+' · '+safe(r.paper)),
          hasNation?where+atlas.area(1,r.nation):atlas.area(0,r.continent),
          story?language(...story):language(kinds[r.kind]??safe(r.kind),moneyNews[r.kind]??kinds[r.kind]??safe(r.kind)),
          (r.subject==null?'':language('대상 #','Subject #')+r.subject+' · ')+language(tones[r.tone]??safe(r.tone),safe(r.tone))]
      })]
    if(tab===8) return ['상단이 도착하기 전에 일어난 지역 사건입니다.',
      data.history.map(r=>['기록 턴 '+r.turn,site(r.place),kinds[r.kind]??safe(r.kind),'']) ]
    return ['지도에서 공개된 이동 경로와 도착 예정일입니다.',
      data.routes.map(r=>[site(r.from),'→',site(r.to),r.arrival+'주차 예정'])]
  }
  const language=(ko,en)=>window.english?en:ko
  const macroDate=({year,quarter})=>quarter?language(year+'년 '+quarter+'분기','Year '+year+' Q'+quarter):language(year+'년 연간','Year '+year+' annual')
  const filingDate=r=>r.year===0?language('설립 명세','Opening statement'):macroDate(r)
  const filingId=r=>'filing-'+r.group+'-'+r.year+'-'+r.quarter
  const macroStatus={
    Running:['집계 기간이 진행 중입니다.','Period still in progress'],
    Compiling:['공표 자료를 집계하고 있습니다.','Figures are being compiled'],
    NoFigures:['공표할 자료가 없습니다.','No figures available']
  }
  const scopeName=({kind,name,parent})=>kind==='world'?language('세계','World'):
    ({continent:language('대륙','Continent'),nation:language('국가','Nation'),region:language('지방','Region')})[kind]+' · '+atlas.place(name)+(parent?' · '+atlas.place(parent):'')
  const indicator=key=>macroLabels[key]?language(...macroLabels[key]):safe(key)
  const options=(items,selected,label)=>items.map((item,i)=>
    `<option value="${i}"${i===selected?' selected':''}>${label(item)}</option>`).join('')
  function macroValue({value,unit}){
    if(unit==='coins')return window.v44Money.columns(value)
    if(unit==='units')return number(value)
    if(unit!=='permille' && unit!=='ratio_q16')return safe(value)+' '+safe(unit)
    const denominator=unit==='permille'?10n:65536n
    const amount=BigInt(value),absolute=amount<0n?-amount:amount
    // A Q16 fraction has an exact decimal expansion with at most 16 places.
    const fraction=(absolute%denominator*10_000_000_000_000_000n/denominator)
      .toString().padStart(16,'0').replace(/0+$/,'')
    return (amount<0n?'-':'')+number((absolute/denominator).toString())+
      (fraction?'.'+fraction:'')+(unit==='permille'?'%':'')
  }
  const periodsOf=scope=>[...scope.releases,...(scope.calendar??[]).filter(p=>p.status!=='Released')]
  function releaseDate({status,release_week}){
    if(!Number.isInteger(release_week) || status==='NoFigures')return ''
    const week=release_week+1
    return status==='Running'||status==='Compiling'?
      language(week+'주차 공표 예정','Scheduled release: week '+week):language(week+'주차 공표','Released in week '+week)
  }
  function standings(close){
    const host=h=>!h?'—':h.owner!=null?language('상회 #','Company #')+number(h.owner):
      h.player!=null?language('플레이어','Player'):h.house!=null?
      atlas.place(h.house)+language(' 가문',' house'):atlas.place(h.place)
    const names=options(ladder.nations,ladder.nation,n=>atlas.place(n))
    const controls=`<div class="macroControls">${close}
      <label>${language('국가','Nation')} <select id="ladderNation">${names}</select></label>
      <strong>${language('위엄 순위','Splendour standings')}</strong></div>`
    const setting=language('소비는 미덕이고, 회의장은 이 말을 글자 그대로 받아들입니다. 한 해에 한 번 나라마다 통행세와 면허를 검토하는 자리가 열립니다. 자리는 위엄으로 정합니다. 더 많이 보여 준 사람이 더 가까이 앉아 더 오래 말합니다. 그 돈이 어디서 났는지는 아무도 묻지 않습니다.',
      'Consumption is a virtue, and the hall takes it literally. Once a year each nation holds its review of tolls and licences. Seats are given by splendour: who has shown more sits nearer and speaks longer. Nobody asks where the money came from.')
    const headers=language(['순위','참여자','지난 분기 위엄','현재 건축물 위엄','연간 몫','경쟁 상대','추월까지'],
      ['Rank','Participant','Last quarter','Buildings now','Yearly share','Rival','Needed to pass'])
    const rows=ladder.rows.map((r,i)=>`<tr><td>${i+1}</td><th scope="row">${host(r.host)}</th>
      <td>${number(r.figure)}</td><td>${number(r.buildings)}</td><td>${(r.share/10).toFixed(1)}%</td>
      <td>${host(r.rival)}</td><td>${r.rival?number(r.missing):'—'}</td></tr>`).join('')
    return [controls,[],`<div class="releaseCalendar standings" tabindex="0" role="region" aria-label="${language('위엄 순위','Splendour standings')}">
      <p>${setting}</p><table><thead><tr>${headers.map(h=>'<th scope="col">'+h+'</th>').join('')}</tr></thead>
      <tbody>${rows}</tbody></table></div>`]
  }
  function macroContents(){
    const close=button('closeMacroReports',language('자료실로','Back to library'))
    if(ladder)return standings(close)
    if(eraNation!==null){
      const nations=options(eras.nations,eraNation,n=>atlas.place(n.name))
      const methods=Array.from({length:eras.last},(_,i)=>i+1).map(m=>
        `<option value="${m}"${m===eraMethod?' selected':''}>${language(m+'시대','Era '+m)}</option>`).join('')
      const controls=`<div class="macroControls">${close}
        <label>${language('국가','Nation')} <select id="eraNation">${nations}</select></label>
        <label>${language('생산 방식','Production method')} <select id="eraMethod">${methods}</select></label></div>`
      return [controls,[],stats.eraFigures(eras,eraNation,eraMethod,macroDate,atlas.area(0,eras.nations[eraNation].currency))]
    }
    const scope=macro[macroScope]
    if(!scope)return [close,[]]
    const periods=periodsOf(scope)
    const report=periods[macroPeriod]
    const scopeField=`<label>${language('범위','Scope')} <select id="macroScope">${options(scopeCatalog,macroScope,scopeName)}</select></label>`
    if(!report)return [`<div class="macroControls">${close}${scopeField}</div>`,[]]
    const periodField=`<label>${language('기준 기간','Period')} <select id="macroPeriod">${options(periods,macroPeriod,p=>macroDate(p)+
      (p.status==='NoFigures'?language(' · 자료 없음',' · Unavailable'):p.status?language(' · 일정',' · Schedule'):''))}</select></label>`
    const controls=close+scopeField+periodField
    const status=macroStatus[report.status]
    if(status){
      const row=[macroDate(report),scopeName(scope),language(...status),releaseDate(report)]
      const calendar=charts?stats.calendar(periods,report,macroDate,releaseDate,macroStatus):''
      return [`<div class="macroControls">${controls}</div>`,[row],calendar]
    }
    const amountNote=scope.kind==='world'?language('세계 기준 통화','World reference currency'):language('현지 통화','Local currency')
    const releaseNote=report.release_week===undefined?'':' · '+releaseDate(report)
    const header=`<div class="macroControls">${controls}<span>${amountNote}${releaseNote}</span></div>`
    if(charts)return [header,[],stats.figures({scope:scope.kind,releases:scope.releases,report,metric,includeZero,name:indicator,format:macroValue,date:macroDate,safe})]
    const notes=new Set(report.lines.slice(page*5,page*5+5).map(line=>stats?.basis(scope.kind,line.key)).filter(Boolean))
    const context=notes.size?'<div>'+header+'<small>'+[...notes].join(' ')+'</small></div>':header
    return [context,report.lines.map(line=>[macroDate(report),scopeName(scope),indicator(line.key),macroValue(line)])]
  }
  function renderDetail(focus){
    const filing=details.kind==='filing'
    const choices=details.kind==='metals'?[null,...details.continents,...details.nations]:details.nations??[]
    const place=row=>atlas.area(1,row.nation)+' · '+atlas.area(0,row.continent)
    const title=filing?language('기업 #','Company #')+details.group+' · '+filingDate(details):
      details.kind==='unavailable'?language('열람할 수 없는 자료','Report unavailable'):language(...publicSections[details.kind])
    const selector=choices.length?'<label>'+language('범위','Scope')+
      ' <select id="publicScope">'+options(choices,detailIndex,row=>row==null?language('세계','World'):
        row.nation==null?atlas.area(0,row.continent):place(row))+'</select></label>':''
    const figures=stats.publicReport(details,detailIndex,{number,area:atlas.area,safe})
    stage.innerHTML='<section class="paper statistics reportDetail"><div class="statTitle"><h2>'+title+'</h2></div>'+
      '<div class="macroControls">'+button('closeMacroReports',language('자료실로','Back to library'))+
      selector+'</div>'+figures+'</section>'
    const field=choices.length?byId('publicScope'):null
    if(field)field.onchange=()=>{detailIndex=Number(field.value);renderDetail('publicScope')}
    ;(byId(focus??'closeMacroReports')??byId('closeMacroReports')).focus()
  }
  function render(v,focus){
    if(details && stats){renderDetail(focus);return}
    const published=tab===5 && macro!==null
    const [hint,rows,figures]=published?macroContents():contents(v)
    const bureau=language('통계청','Statistics office')
    const report=language('공표 보고서','Published reports')
    const ladderToggle=charts && eraNation===null?button('splendourStatistics',ladder?
      language('경제 지표','Economic indicators'):language('위엄 순위','Splendour standings')):''
    const eraToggle=charts && !ladder && eras?.nations.length?button('eraStatistics',eraNation===null?
      language('생산 방식과 로열티','Methods and royalties'):language('경제 지표','Economic indicators')):''
    const pages=Math.max(1,Math.ceil(rows.length/5))
    page=Math.min(page,pages-1)
    const icons=['calendar','ledger','scroll','market','compass','coin','bank','mail','quill','cart']
    const chartIcon='<img src="assets/ui/icons/chart.png" alt="">'
    if(figures)stage.innerHTML=`<section class="paper statistics">
      <div class="statTitle"><h2>${chartIcon}${bureau}</h2>
      <span>${language(v.week+'주차 열람','Viewed in week '+v.week)}</span>${ladderToggle}${eraToggle}${!ladder && eraNation===null?button('macroSource',report):''}</div>
      ${hint}${figures}</section>`
    else stage.innerHTML=`<section class="paper insights${tab===6?' filings':''}">
      <nav aria-label="${language('자료 선택','Browse library')}">${tabs.map((t,i)=>
        button('reportTab'+i,'<img alt="" src="assets/ui/icons/'+icons[i]+'.png">'+language(...t))).join('')}</nav>
      <h2>${published?report:language(...tabs[tab])}${tab<3?language(' 거래 요약',' trading summary'):''} <small>${language(number(rows.length)+'건',number(rows.length)+' entries')}</small>
      ${tab===7?window.v44Places?.harvestLink(v,button,atlas.harvest)??'':''}
      ${ladderToggle}${eraToggle}${stats?button('statistics',chartIcon+bureau):''}</h2>
      ${published?hint:`<div class="reportIntro"><p>${hint}</p>${tab===5?`<div class="macroControls">${button('macroReports',report)}${stats&&openReports?publicButtons():''}</div>`:''}</div>`}
      <div class="reportRows${tab<3&&stats?' balances':''}">${rows.slice(page*5,page*5+5).map(row=>'<div>'+row.map(cell=>'<span>'+cell+'</span>').join('')+'</div>').join('')||`<p>${published?language('공표된 보고서가 없습니다.','No reports have been published.'):language('아직 열람할 수 있는 기록이 없습니다.','There are no accessible records yet.')}</p>`}</div>
      <div class="reportPages">${button('reportPrev',language('이전','Previous'),page===0)} ${page+1} / ${pages} ${button('reportNext',language('다음','Next'),page+1===pages)}</div>
    </section>`
    if(published){
      for(const id of ['macroScope','macroPeriod','statMetric','eraNation','eraMethod','ladderNation']){
        const field=byId(id)
        if(!field)continue
        if(field.selectedOptions?.length)field.title=field.selectedOptions[0].textContent
        field.onchange=()=>{
          if(id==='macroScope'){
            const previous=periodsOf(macro[macroScope])[macroPeriod]
            const index=Number(field.value)
            if(!macro[index] && openReports)return openReports({scope:scopeCatalog[index].key})
            selectScope(index,previous)
          }
          else if(id==='statMetric')metric=decodeURIComponent(field.value)
          else if(id==='ladderNation')return openLadder(Number(field.value))
          else if(id==='eraNation')eraNation=Number(field.value)
          else if(id==='eraMethod')eraMethod=Number(field.value)
          else macroPeriod=Number(field.value)
          page=0
          render(v,id)
        }
      }
    }
    const active=byId('reportTab'+tab)??byId('closeMacroReports')
    if(!figures)active.setAttribute('aria-current','page')
    const next=byId(focusId||focus)
    ;(next&&!next.disabled?next:active).focus()
    focusId=''
  }
  function selectTab(index,market=null){
    tab=index;page=0;marketId=market;macro=null;charts=false;details=null;news=null
  }
  function selectScope(index,previous){
    macroScope=index
    macroPeriod=Math.max(0,periodsOf(macro[index]).findIndex(p=>
      previous && p.year===previous.year && p.quarter===previous.quarter))
  }
  function click(target){
    const id=target.closest('button')?.id
    if(/^reportTab\d$/.test(id)){
      selectTab(Number(id.at(-1)))
      if(tab===7 && openReports){openReports({section:'news'});return true}
    }else if(id?.startsWith('public-') && openReports){
      openReports({section:id.slice(7)})
      return true
    }else if(/^filing-\d+-\d+-[0-4]$/.test(id) && openReports){
      const [,group,year,quarter]=id.split('-')
      openReports({section:'filing',group:Number(group),year:Number(year),quarter:Number(quarter)})
      return true
    }else if(id==='closeMacroReports'){
      macro=null;charts=false;details=null;tab=origin.tab;page=origin.page;focusId=origin.id
      return true
    }else if(macro && (id==='statistics'||id==='macroSource')){
      charts=id==='statistics'
      if(!charts){
        const report=macro[macroScope]?.releases[macroPeriod]
        const index=report?.lines.findIndex(line=>line.key===metric)??-1
        page=index<0?0:Math.floor(index/5)
      }
      focusId=charts?'macroSource':'statistics'
      return true
    }
    else if(charts && ladder && id==='splendourStatistics')ladder=null
    else if(charts && id==='eraStatistics')eraNation=eraNation===null?eras.local:null
    else if(charts && id==='statZero')includeZero=!includeZero
    else if(id==='reportPrev') page=Math.max(0,page-1)
    else if(id==='reportNext') page++
    else return false
    focusId=id
    return true
  }
  return {render,click,
    market(id){selectTab(4,id);focusId='reportTab4'},
    showLadder(data){ladder=data;focusId='ladderNation'},
    showMacro(response,args={}){
      if(response?.kind==='news'){
        news=response.rows;focusId='reportTab7'
        return
      }
      if(args?.scope){
        const report=response?.report
        const index=scopeCatalog.findIndex(item=>item.key===args.scope)
        if(report && index>=0){
          const previous=periodsOf(macro[macroScope])[macroPeriod]
          macro[index]=report
          selectScope(index,previous)
          page=0
        }
        focusId='macroScope'
        return
      }
      if(args?.section){
        origin={tab,page,id:args.section==='filing'?filingId(args):'public-'+args.section}
        details=response
        detailIndex=0
        focusId=''
        return
      }
      const releases=response
      const openCharts=typeof args==='boolean'?args:args?.charts
      ladder=null
      includeZero=false
      const world=releases.find(s=>s.kind==='world')
      eras=world?.eras
      scopeCatalog=world?.scopes??releases
      eraNation=null;eraMethod=1
      origin={tab,page,id:openCharts?'statistics':'macroReports'}
      tab=5;macro=[...releases];charts=openCharts && !!stats;metric='gdp';macroScope=macroPeriod=page=0;focusId='closeMacroReports'
    },
    reset(){selectTab(0);focusId=''}
  }
}

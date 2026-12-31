// Presentation only. The engine owns publication, currency conversion and rounding.
window.v44Statistics=(()=>{
  const language=(ko,en)=>window.english?en:ko
  const money=n=>window.v44Money.format(n,Boolean(window.english))
  const silver=n=>n.toLocaleString(window.english?'en-US':'ko-KR')
  const abs=n=>n<0n?-n:n
  const amount=line=>line && /^-?\d+$/.test(line.value)?BigInt(line.value):null
  const lineAt=(record,key)=>record?.lines.find(line=>line.key===key)
  const output=['market_output','own_account_output','government_output','construction']

  function composition(report){
    const parts=[]
    let total=0n
    for(const key of output){
      const line=lineAt(report,key)
      const value=amount(line)
      if(value==null || value<0n || line.unit!=='coins')return null
      parts.push({key,value})
      total+=value
    }
    parts.sort((a,b)=>a.value===b.value?0:a.value>b.value?-1:1)
    return total?{parts,total}:null
  }

  // Never join a quarter to a year, skip a gap or look beyond the selected release.
  function trend(releases,selected,key){
    const quarters=!!selected.quarter
    const stamp=r=>quarters?r.year*4+r.quarter-1:r.year
    const end=stamp(selected)
    const unit=lineAt(selected,key)?.unit
    const records=new Map(releases.filter(r=>!!r.quarter===quarters && stamp(r)<=end).map(r=>[stamp(r),r]))
    const start=Math.max(end-(quarters?3:9),Math.min(end,...records.keys()))
    const rows=[]
    for(let i=start;i<=end;i++){
      const line=lineAt(records.get(i),key)
      rows.push({year:quarters?Math.floor(i/4):i,quarter:quarters?i%4+1:0,
        published:records.has(i),value:line?.unit===unit?amount(line):null})
    }
    return rows
  }

  // Five places keep adjacent Q16 values distinct on the axis. The source table is exact.
  function ratio(n){
    const rounded=(abs(n)*100000n+32768n)/65536n
    return (n<0n?'-':'')+silver(rounded/100000n)+'.'+String(rounded%100000n).padStart(5,'0')
  }
  function percent(n,d,signed=false){
    const tenths=(abs(n)*1000n+d/2n)/d
    if(!tenths && n){
      if(!signed)return '<0.1%'
      return n>0n?language('0.1% 미만 증가','Up less than 0.1%'):language('0.1% 미만 감소','Down less than 0.1%')
    }
    const sign=signed && n?(n>0n?'+':'−'):''
    return sign+tenths/10n+'.'+tenths%10n+'%'
  }
  function change(value,previous){
    if(value==null || previous==null)return null
    const delta=value-previous
    return {delta,percent:previous>0n?percent(delta,previous,true):null}
  }
  // Only the final drawing coordinate loses precision. Tables keep the published values.
  const fraction=(n,d)=>d?Number(n*1000000n/d)/10000:0
  function centredBar(n,peak){
    return '<i aria-hidden="true" class="balanceBar"><i class="'+(n<0n?'out':'in')+
      '" style="width:'+fraction(abs(n),peak)/2+'%"></i></i>'
  }
  function tradeBars(rows){
    const peaks=new Map()
    for(const r of rows){
      const net=abs(r.sell-r.buy)
      if(net>=(peaks.get(r.area)??0n))peaks.set(r.area,net)
    }
    return rows.map(r=>{
      const net=r.sell-r.buy
      return '<bdi>'+(net>0n?'+':'')+money(net)+'</bdi>'+centredBar(net,peaks.get(r.area))
    })
  }

  function breakdown(split,name,safe){
    const title=language('산출 구성','Output mix')
    if(!split)return '<h3>'+title+'</h3><p>'+language('네 항목의 합계와 구성비를 산출할 수 없습니다.','A complete, positive output total is unavailable.')+'</p>'
    const {parts,total}=split
    let sum=0n
    const stops=[],marks=[]
    const body=parts.map(({key,value})=>{
      const i=output.indexOf(key) // Keep each colour and number when the ranking changes.
      const start=fraction(sum,total)
      sum+=value
      const end=fraction(sum,total)
      stops.push('var(--ink'+i+') '+start+'% '+end+'%')
      const n=i+1
      if(end-start>=7){
        const a=(end+start)*Math.PI/100
        marks.push('<b style="left:'+(50+38*Math.sin(a))+'%;top:'+(50-38*Math.cos(a))+'%">'+n+'</b>')
      }
      return '<tr><th scope="row"><i class="key'+i+'">'+n+'</i>'+name(key)+'</th>'+
        '<td>'+silver(value)+'</td><td>'+safe(percent(value,total))+'</td></tr>'
    }).join('')
    return '<h3>'+title+'</h3><div class="wheelRow"><div aria-hidden="true" class="wheel" style="background:conic-gradient('+stops.join(',')+')">'+
      marks.join('')+'</div><div>'+language('중간 투입 차감 전','Before intermediate inputs')+
      '<strong>'+money(total)+'</strong><small>'+language('네 항목의 합계','Sum of the four items')+'</small></div></div>'+
      '<table aria-label="'+title+'"><thead><tr><th>'+language('항목','Component')+'</th><th>'+language('산출액 (실버)','Output (silver)')+'</th><th>'+language('비중','Share')+'</th></tr></thead><tbody>'+body+'</tbody></table>'
  }

  function plot(rows,format,includeZero){
    const values=rows.map(r=>r.value).filter(v=>v!=null)
    if(values.length<2)return '<p class="single">'+language('추세를 보려면 같은 주기의 공표값이 두 개 이상 필요합니다.','A trend needs at least two published values of the same frequency.')+'</p>'
    let lo=values.reduce((a,b)=>a<b?a:b)
    let hi=values.reduce((a,b)=>a>b?a:b)
    const canZoom=lo!==hi && (lo>0n || hi<0n)
    if(canZoom && includeZero){
      if(lo>0n)lo=0n
      else hi=0n
    }
    const x=i=>100*i/(rows.length-1)
    const y=v=>hi===lo?50:100-fraction(v-lo,hi-lo)
    const lines=[],dots=[],dates=[]
    if(lo<0n && hi>0n)lines.push('<line class="zero" x1="0" x2="100" y1="'+y(0n)+'" y2="'+y(0n)+'"/>')
    rows.forEach(({value,year,quarter},i)=>{
      dates.push('<small style="left:'+x(i)+'%">'+(quarter?language(year+'년 '+quarter+'분기','Y'+year+' Q'+quarter):year)+'</small>')
      if(value==null)return
      const prev=rows[i-1]?.value
      if(prev!=null)lines.push('<line class="series" x1="'+x(i-1)+'" y1="'+y(prev)+'" x2="'+x(i)+'" y2="'+y(value)+'"/>')
      dots.push('<i style="left:'+x(i)+'%;top:'+y(value)+'%"></i>')
    })
    const axis=value=>'<small>'+format(value)+'</small>'
    const toggle=canZoom?'<button type="button" id="statZero" aria-pressed="'+includeZero+'">'+
      language('세로축 0 포함','Include zero')+'</button>':''
    return '<div class="statPlot"><div class="scale">'+axis(hi)+toggle+(hi===lo?'':axis(lo))+'</div>'+
      '<div class="trendGrid" aria-hidden="true"><svg viewBox="0 0 100 100" preserveAspectRatio="none">'+lines.join('')+'</svg>'+dots.join('')+dates.join('')+'</div></div>'
  }

  function eraPlot(rows){
    if(!rows.length)return ''
    const start=rows[0].year,end=rows.at(-1).year
    const x=year=>end===start?50:100*(year-start)/(end-start)
    const y=n=>100-n/10
    const step=Math.max(1,Math.ceil((end-start)/5))
    const lines=[],dots=[],dates=[]
    rows.forEach((r,i)=>{
      const left=x(r.year),prev=rows[i-1]
      if(r.year===start || r.year===end || ((r.year-start)%step===0 && end-r.year>=step)){
        dates.push(`<small style="left:${left}%">${language(r.year+'년','Y'+r.year)}</small>`)
      }
      for(const key of ['workshops_permille','output_permille']){
        const series=key==='workshops_permille'?'workshops':'output'
        if(prev && prev.year+1===r.year){
          lines.push(`<line class="${series}" x1="${x(prev.year)}" y1="${y(prev[key])}" x2="${left}" y2="${y(r[key])}"/>`)
        }
        dots.push(`<i class="${series}" style="left:${left}%;top:${y(r[key])}%"></i>`)
      }
    })
    return `<div class="statPlot eraPlot" aria-hidden="true">
      <div class="scale"><small>100%</small><small>50%</small><small>0%</small></div>
      <div class="trendGrid"><svg viewBox="0 0 100 100" preserveAspectRatio="none">${lines.join('')}</svg>${dots.join('')}${dates.join('')}</div></div>`
  }

  function eraFigures(eras,nation,method,date,currency){
    const curve=eras.curve.filter(r=>r.nation===nation && r.method===method).sort((a,b)=>a.year-b.year)
    const royalties=eras.royalties.filter(r=>r.nation===nation).sort((a,b)=>b.year-a.year)
    const title=language('생산 방식별 비중','Shares by production method')
    const workshops=language('작업장 비중','Workshop share'),output=language('산출 비중','Output share')
    const income=language('로열티','Royalties')
    const empty='<p role="status">'+language('첫해가 끝나면 매년 집계한 수치를 볼 수 있습니다.','Annual figures appear after the first year ends.')+'</p>'
    const table=(name,headers,rows)=>rows.length?`<div class="statHistory" tabindex="0" role="region" aria-label="${name}">
      <table><thead><tr>${[language('연도','Year'),...headers].map(h=>`<th scope="col">${h}</th>`).join('')}</tr></thead>
      <tbody>${rows.join('')}</tbody></table></div>`:empty
    const row=(r,a,b)=>`<tr><th scope="row">${date(r)}</th><td>${a}</td><td>${b}</td></tr>`
    const share=n=>(n/10).toFixed(1)+'%'
    const coins=window.v44Money.columns
    return `<div class="statSpread eraStats"><section><h3>${title}</h3>
      <div class="eraLegend"><span>${workshops}</span><span>${output}</span></div>
      ${eraPlot(curve)}${table(title,[workshops,output],curve.map(r=>row(r,share(r.workshops_permille),share(r.output_permille))).reverse())}
      </section><section><h3>${income}</h3>
      <small>${language('전 생산 방식 합계 · ','All methods · ')+currency+language(' 통화',' currency')}</small>
      ${table(income,[language('수입','Received'),language('지급','Paid')],royalties.map(r=>row(r,coins(r.royalties_got),coins(r.royalties_paid))))}
      </section></div>`
  }

  function accounts(report,split){
    const input=lineAt(report,'intermediate')
    const gdp=lineAt(report,'gdp')
    if(!split || input?.unit!=='coins' || gdp?.unit!=='coins')return ''
    const bars=[[language('총산출','Output'),split.total],[language('중간 투입','Inputs'),amount(input)],['GDP',amount(gdp)]]
    if(bars.some(([,n])=>n==null || n<0n || n>split.total))return ''
    return '<div class="outputBars">'+bars.map(([title,n])=>
      '<div>'+title+'<i aria-hidden="true"><i style="width:'+fraction(n,split.total)+'%"></i></i><bdi>'+money(n)+'</bdi></div>').join('')+'<small>'+language('총산출은 공표액의 합계입니다. 항목별 반올림으로 차이가 날 수 있습니다.','Output sums the published amounts. Items are rounded separately.')+'</small></div>'
  }

  const moneyKeys=['m0','m1','m2']
  const rates=['inflation','loan_nominal','loan_real','bond_nominal','bond_real']
  function basis(scope,key){
    if(key==='velocity')return language('명목 GDP ÷ 평균 M1','Nominal GDP ÷ mean M1')
    if(key==='cambridge_k')return language('평균 M1 ÷ 명목 GDP','Mean M1 ÷ nominal GDP')
    if(['goods_deflator','gdp_deflator'].includes(key))return scope==='world'?
      language('2년 차 가격 = 1','Year 2 prices = 1'):
      language('2년 차 세계 평균 가격 = 1 · 지역 간 가격 차이 포함','Year 2 world prices = 1 · Includes price differences between regions')
    if(!rates.includes(key))return ''
    if(scope==='region')return language('지방은 금리를 집계하지 않습니다.','Rates are not compiled for regions.')
    const period=language('기말 연율 · 실질금리 = (1 + 명목금리) ÷ (1 + 직전 연초 공표 물가 상승률) − 1',
      'Annual rates at period end. Real rate = (1 + nominal rate) ÷ (1 + inflation published at year start) − 1.')
    const area=scope==='nation'?language('대출은 국가, 물가와 최저 채권 적용 금리는 대륙 기준입니다.',
      'National loan rate, continental inflation and lowest bond accrual rate.'):
      scope==='continent'?language('명목 대출 금리는 M1 가중평균, 채권은 대륙 최저 적용 금리입니다.',
        'M1-weighted nominal loan rate and lowest continental bond accrual rate.'):
        language('국가별 명목 대출 금리, 대륙별 물가 상승률과 최저 명목 채권 적용 금리를 평균 M1으로 가중합니다.',
          'Weights for national nominal loan rates, continental inflation and minimum nominal bond accrual rates use mean M1.')
    return period+' '+area
  }
  const noIssuer=scope=>scope==='nation'||scope==='region'
  const memo=['GDP에 더하거나 빼지 않는 참고 항목입니다.','These memo items do not enter GDP.']
  const measures=[
    [['wages','public_wages','construction_pay','own_account_income','dividends','retained_and_margin'],
      ['소득 구성','Income components'],['잔차는 GDP에서 나머지 다섯 소득의 합을 뺀 값입니다.',
      'Balancing item = GDP minus the other five incomes.']],
    [['wages_from_excess','wages_to_towns','wages_from_bonds','wages_for_roads'],
      ['공공 임금 내역','Public wage breakdown'],['모두 공공 임금에 포함됩니다.','All four are included in public wages.']],
    [['product_subsidy','aid_subsidy','subsidy_paid'],['보조금','Subsidies'],memo],
    [['shipper_toll','road_toll'],['통행료','Tolls and levies'],memo],
    [['company_tax','tax_households','tax_merchants','tax_other'],['세금','Taxes'],memo],
    [['service_wages','company_dividends','passed_on_dividends','transport_bought_in'],['기타 참고 항목','Other memo items'],memo],
    [['unpriced_output_units','unpriced_input_units'],['가격이 없는 수량','Unpriced quantities'],memo,'units'],
    [['real_gdp','gdp'],['명목과 실질 GDP','Nominal and real GDP'],
      ['실질 GDP는 2년 차 가격으로 계산합니다.','Real GDP uses prices from year two.']],
    [['goods_deflator','gdp_deflator'],['가격 지수','Price indices'],
      ['기준 가격과 같으면 1입니다.','A value of 1 means prices equal the base.'],'ratio_q16'],
    [['dln_money','dln_velocity','dln_real_gdp','dln_deflator','dln_cpi'],['로그 변화','Log changes'],
      ['음수는 감소, 양수는 증가입니다.','Negative values show a decrease and positive values an increase.'],'ratio_q16'],
    [['quantity_residual','quantity_residual_cpi'],['화폐수량식 잔차','Quantity equation residuals'],
      ['두 물가 기준의 잔차를 따로 표시합니다.','Each residual uses a different price index.'],'ratio_q16'],
    [rates,['금리와 물가','Interest rates and prices'],
      ['가운데 선은 0%입니다. 왼쪽은 음수, 오른쪽은 양수입니다.','The centre line is 0%. Negative rates extend to the left.'],'permille'],
    [moneyKeys,['통화량 비교','Money supply'],
      ['같은 기간의 주간 평균입니다. 통화량 지표는 서로 겹쳐 합산하지 않습니다.',
        'Weekly averages for this period. The measures overlap. Do not add them together.']]
  ]

  function comparison(report,key,name,format,split,safe,scope){
    if(output.includes(key)||key==='intermediate'||key==='gdp')return breakdown(split,name,safe)
    const target=['real_balances','velocity','cambridge_k'].includes(key)?'m1':key
    const group=measures.find(([keys])=>keys.includes(target))
    if(!group)return ''
    const [keys,heading,help,unit='coins']=group
    const title=language(...heading)
    const rows=keys.map(id=>{
      const line=lineAt(report,id)
      const n=line?.unit===unit?amount(line):null
      return {id,n,line}
    })
    const signed=keys===rates || rows.some(r=>r.n<0n)
    const peak=rows.reduce((m,{n})=>n!=null&&abs(n)>m?abs(n):m,0n)
    const cells=rows.map(({id,n,line})=>{
      const bar=n==null?'':signed?centredBar(n,peak):
        '<i class="supplyBar" aria-hidden="true"><i style="width:'+fraction(n,peak)+'%"></i></i>'
      const shown=n!=null?(unit==='ratio_q16'?ratio(n):format(line)):id==='m0'&&noIssuer(scope)?
        language('집계 대상 아님','Outside scope'):language('자료 없음','Unavailable')
      return '<tr'+(id===key?' aria-current="true"':'')+'><th scope="row">'+name(id)+'</th><td>'+shown+bar+'</td></tr>'
    }).join('')
    return '<h3>'+title+'</h3><p>'+language(...help)+'</p><table class="comparison" aria-label="'+title+'"><tbody>'+cells+'</tbody></table>'+
      (keys===moneyKeys?'<p>'+language('M1은 비축 주화를 제외한 은행 밖 유통 주화와 요구불예금의 합입니다. M2는 정기예금자와 펀드 보유자에게 줄 금액을 더합니다.',
        'M1 counts circulating coins outside banks and demand deposits. It excludes hoards. M2 adds amounts owed to term depositors and fund holders.')+'</p>':'')
  }

  function figures({scope,releases,report,metric,name,format,date,safe,includeZero=false}){
    const split=composition(report)
    const choices=report.lines.filter(r=>['coins','units','permille','ratio_q16'].includes(r.unit) && amount(r)!=null)
    const line=choices.find(r=>r.key===metric)
    const selector='<div class="statMetric"><label>'+language('지표','Measure')+' <select id="statMetric">'+
      (line?'':'<option value="'+encodeURIComponent(metric)+'" selected disabled>'+name(metric)+'</option>')+
      choices.map(r=>'<option value="'+encodeURIComponent(r.key)+'"'+(r===line?' selected':'')+'>'+name(r.key)+'</option>').join('')+'</select></label></div>'
    const note=basis(scope,metric)
    if(!line){
      const reason=metric==='m0'&&noIssuer(scope)?language('M0는 세계와 대륙에서만 집계합니다.','M0 covers only the world and continents.'):
        scope==='region'&&rates.includes(metric)?note:language('이 기간에는 선택한 지표가 없습니다.','The selected measure is unavailable for this period.')
      const info='<section>'+selector+'<p role="status">'+reason+'</p></section>'
      if(metric!=='m0')return info
      return '<div class="statSpread">'+info+'<section tabindex="0">'+comparison(report,metric,name,format,split,safe,scope)+'</section></div>'
    }
    const {unit,key}=line
    const value=unit==='ratio_q16'?ratio:n=>format({unit,value:n.toString()})
    const cell=unit==='coins'?silver:value
    const axis=unit==='coins'?n=>silver(n)+language(' 실버',' silver'):value
    const label=unit==='coins'?language('공표값 (실버)','Value (silver)'):language('공표값','Value')
    const footnote=unit==='ratio_q16'?language('소수 다섯째 자리로 반올림 · 원래 값은 공표 보고서에서 확인','Rounded to five places · For exact values open Published reports'):
      unit==='permille'?language('증감은 퍼센트포인트(%p)로 표시','Changes in percentage points (pp)'):
      language('증감률은 직전 값이 양수일 때만 표시','Growth rates require a positive base')
    const rows=trend(releases,report,key)
    const compare=report.quarter?language('전 분기 대비','Quarterly change'):language('전년 대비','Annual change')
    const body=rows.map((r,i)=>{
      const diff=change(r.value,rows[i-1]?.value)
      let info='—'
      if(diff){
        const sign=diff.delta>0n?'+':''
        const extra=diff.percent && unit!=='ratio_q16'?' ('+safe(diff.percent)+')':''
        const delta=unit==='permille'?cell(diff.delta).replace('%',language('%p',' pp')):cell(diff.delta)+extra
        info='<bdi class="'+(diff.delta<0n?'loss':diff.delta>0n?'gain':'')+'">'+sign+delta+'</bdi>'
      }
      const gap=r.published?language('지표 없음','No value in report'):language('보고서 없음','No report')
      return '<tr><th scope="row">'+date(r)+'</th><td>'+(r.value==null?gap:cell(r.value))+'</td><td>'+info+'</td></tr>'
    }).reverse().join('')
    const panel=rows.length===1 && key==='gdp'?accounts(report,split):''
    const recent=rows.at(-1),d=change(recent.value,rows.at(-2)?.value)
    const message=!d?language('직전 비교값 없음','No preceding value'):!d.delta?language('변동 없음','Unchanged'):
      d.delta>0n?language('▲ 증가','▲ Up'):language('▼ 감소','▼ Down')
    return '<div class="statSpread"><section>'+selector+(note?'<small>'+note+'</small>':'')+
      '<div class="reading"><strong>'+value(recent.value)+'</strong> <small>'+message+'</small></div>'+
      (panel||plot(rows,axis,includeZero))+'<div class="statHistory" tabindex="0" role="region" aria-label="'+compare+'">'+
      '<table><thead><tr><th>'+language('기준 기간','Period')+'</th><th>'+label+'</th><th>'+compare+'</th></tr></thead><tbody>'+body+'</tbody></table></div>'+
      '<small>'+language('— 비교값 없음 · ','— No comparison · ')+footnote+'</small>'+
      '</section><section tabindex="0" role="region" aria-label="'+language('같은 기간 비교','Same-period comparison')+'">'+comparison(report,key,name,format,split,safe,scope)+'</section></div>'
  }

  function calendar(periods,selected,date,when,status){
    const rows=[...periods].sort((a,b)=>a.year-b.year || (a.quarter||5)-(b.quarter||5))
    const title=language('공표 달력','Release calendar')
    const head=[language('기준 기간','Period'),language('집계 상태','Status'),language('공표 시점','Release week')]
    return '<section class="releaseCalendar" tabindex="0" aria-label="'+title+'"><table><caption>'+title+'</caption>'+
      '<thead><tr>'+head.map(t=>'<th scope="col">'+t+'</th>').join('')+'</tr></thead><tbody>'+
      rows.map(r=>'<tr'+(r===selected?' aria-current="true"':'')+'><th scope="row">'+date(r)+'</th><td>'+
        language(...(status[r.status]??['공표 완료','Published']))+'</td><td>'+(when(r)||'—')+'</td></tr>').join('')+
      '</tbody></table><small>'+language('위의 ‘기준 기간’에서 공표된 분기나 연도를 고르면 수치를 볼 수 있습니다.',
        'Select a published period to view its figures.')+'</small></section>'
  }

  const postingLabels={
    Purchase:['매입·판매','Purchases and sales'],Wage:['임금','Wages'],Rent:['임대료','Rent'],Tax:['세금','Taxes'],
    Subsidy:['보조금','Subsidies'],Interest:['이자','Interest'],Dividend:['배당','Dividends'],ShareIssue:['주식 발행','Share issues'],
    BondIssue:['채권 발행','Bond issues'],BondRedeem:['채권 상환','Bond redemptions'],Loan:['대출','Loans'],Repay:['대출 상환','Loan repayments'],
    Deposit:['예치','Deposits'],Withdraw:['인출','Withdrawals'],Premium:['보험료','Insurance premiums'],Claim:['보험금','Insurance claims'],
    Fee:['수수료','Fees'],Seizure:['압류 처분','Seizure'],Transfer:['기타 이전','Transfers'],Seeding:['초기 자본','Opening capital'],
    Mint:['주조','Coin issue'],WriteOff:['상각','Write-offs'],Construction:['건설','Construction'],StorageFee:['보관료','Storage fees'],
    MarketCommission:['시장 수수료','Market commissions'],FxFee:['환전 수수료','Foreign exchange fees'],
    ShipperToll:['운송 통행세','Freight levies'],LobbyFee:['청원 비용','Petition fees'],RouteFee:['경로 이용료','Route fees'],
    EscortFee:['호위 비용','Escort fees'],Upkeep:['유지비','Upkeep'],SurplusLevy:['잉여금 부담금','Surplus levies'],
    WeeklyWage:['주간 임금','Weekly wages'],StolenCash:['현금 도난','Cash stolen'],CollateralSeizure:['담보 처분','Collateral seizure'],
    InternalFunding:['내부 자금 조달','Internal funding'],CarriageFreight:['운송료','Freight'],CarriageDamages:['운송 배상','Freight damages'],
    DelayPenalty:['지연 위약금','Delay penalties'],CompanyTax:['법인세','Company tax'],CompanyTaxRefund:['법인세 환급','Company tax refunds'],
    AgencyCommission:['대리 판매 수수료','Agency commissions'],AgencyPenalty:['대리 판매 위약금','Agency penalties'],
    StorageReimbursement:['보관료 환급','Storage reimbursements'],CompanyTaxDistribution:['법인세 배분','Company tax distribution'],
    MiningRight:['광업권','Mining rights'],MetalPurchase:['금속 매입','Metal purchases'],CrownGrant:['왕실 지원금','Crown grants'],
    RoadToll:['도로 통행료','Road tolls'],ProfitShare:['이익 배분','Profit shares'],PartnerDistribution:['동업자 분배','Partner distributions'],
    EstateRecovery:['파산재단 회수','Estate recoveries'],BondSale:['채권 매매','Bond sales'],CrownLoan:['왕실·귀족 대여금','Crown and noble loans'],
    TollPart:['통행료 배분','Toll shares'],SiteGoods:['공사 자재비','Worksite materials'],MakersPart:['생산자 몫','Makers’ share'],
    Royalty:['로열티','Royalties'],OwnerConsumption:['소유자 소비','Owner consumption']
  }

  function publicReport(data,index,{number,area,safe}){
    const t=language
    const missing=t('공시 없음','Undisclosed')
    const empty=t('공시된 항목 없음','No entries reported')
    const coin=value=>value==null?missing:window.v44Money.columns(value)
    const qty=value=>value==null?missing:number(value)
    const yesNo=value=>value==null?missing:value?t('예','Yes'):t('아니요','No')
    const week=value=>t(value+'주차','Week '+value)
    const year=value=>t(value+'년','Year '+value)
    const thousandth=value=>{
      if(value==null)return missing
      const n=BigInt(value),amount=abs(n)
      return (n<0n?'-':'')+number(String(amount/10n))+(amount%10n?'.'+amount%10n:'')+'%'
    }
    const fixed=(value,asPercent)=>{
      if(value==null)return missing
      const n=BigInt(value)
      const scaled=(abs(n)*(asPercent?1_000_000n:10_000n)+32768n)/65536n
      const decimal=String(scaled%10000n).padStart(4,'0').replace(/0+$/,'')
      return (n<0n && scaled?'-':'')+number(String(scaled/10000n))+(decimal?'.'+decimal:'')+(asPercent?'%':'')
    }
    const rate=value=>fixed(value,true)
    const measure=(title,fields,record)=>table(title,[t('항목','Item'),t('값','Value')],
      record==null?null:fields.map(([key,ko,en,format=coin])=>[t(ko,en),format(record[key])]))
    function table(title,headers,rows){
      if(!rows?.length)return '<section><h3>'+title+'</h3><p>'+ (rows?empty:missing)+'</p></section>'
      return '<table><caption>'+title+'</caption><thead><tr>'+headers.map(h=>'<th scope="col">'+h+'</th>').join('')+
        '</tr></thead><tbody>'+rows.map(([first,...rest])=>'<tr><th scope="row">'+first+'</th>'+
        rest.map(cell=>'<td>'+cell+'</td>').join('')+'</tr>').join('')+'</tbody></table>'
    }
    const currency=row=>t('통화 ','Currency ')+area(0,row.continent)
    const note=text=>'<p class="reportBasis">'+text+'</p>'
    const info=t('공개 자료가 없습니다.','No public figures are available.')
    const row=data.nations?.[index]
    let content=info
    if(data.kind==='fiscal' && row){
      const p=row.published
      const arrears=value=>value==null?missing:value?t('체납','In arrears'):t('체납 없음','No arrears')
      const cover=value=>value==null?t('상환할 채무 없음','No debt service due'):thousandth(value)
      const basis=p?year(Number(p.year)+1)+(Number(p.year)===0 && data.week<=52?
        t(' · 첫 13주 기준',' · Based on the first 13 weeks'):''):null
      content=note(currency(row))+
        measure(week(data.week)+t(' 현재',' · Current'),[
          ['fund_now','채무 상환 기금','Debt service fund'],['crown_now','왕실 자금','Crown purse'],
          ['behind_now','체납 상태','Arrears status',arrears]
        ],row)+
        measure(t('최근 공표 재정','Latest fiscal publication')+(basis?' · '+basis:''),[
          ['receipts','세입','Tax receipts'],['expected','예상 연간 세입','Expected annual receipts'],
          ['service_due','연체 포함 향후 52주 원리금','Debt service due over 52 weeks including arrears'],
          ['arrears','공표 기준 연체액','Arrears at publication'],['weeks_behind','연체 주수','Weeks behind',qty],
          ['tax_cover','세입 상환 충당률','Debt service coverage',cover],['debt_ratio','채무 비율','Debt ratio',thousandth],
          ['fund','공표 기준 상환 기금','Debt service fund at publication'],['pledge_cap','세입 담보 한도','Tax pledge cap'],
          ['room','추가 국채 인수 가능액','Remaining bond purchase capacity']
        ],p)+measure(t('상환 재원과 왕실 자금','Debt service sources and crown purse'),[
          ['paid_from_fund','상환 기금에서 지급','Paid from debt service fund'],
          ['paid_from_excess','초과 준비금에서 지급','Paid from excess reserves'],
          ['paid_under_target','목표 이하 준비금에서 지급','Paid below reserve target'],
          ['crown_received','왕실 유입','Crown receipts'],['crown_granted','왕실 지원','Crown grants'],
          ['crown_spent','왕실 지출','Crown spending']
        ],p)
    }else if(data.kind==='finance' && row){
      const c=data.continents.find(c=>c.continent===row.continent)
      const published=data.publishedYear
      const national=published==null?null:{...row,postal:row.lenders[0],trade:row.lenders[1],national:row.lenders[2]}
      content=note(currency(row)+(published==null?'':' · '+year(published)))+
        measure(t('국가 금융계정','National financial accounts'),[
          ['total','통화량','Money total'],['reserveRatio','준비율','Reserve ratio',rate],
          ['loanRate','대출 금리','Loan rate',rate],
          ['postal','우편은행 대출 잔액','Postal bank loans outstanding'],
          ['trade','무역은행 대출 잔액','Trade bank loans outstanding'],
          ['national','국립은행 대출 잔액','National bank loans outstanding'],
          ['capital','민간은행 자기자본','Private bank capital'],['deposits','정기예금 잔액','Time deposits outstanding'],
          ['fund','펀드 가치','Fund value']
        ],national)+measure(t('대륙 금융계정','Continental financial accounts'),[
          ['total','통화량','Money total'],['priceIndex','물가 지수','Price index',n=>fixed(n,false)],
          ['inflation','물가 상승률','Inflation',rate]
        ],published==null?null:c)+note(t('통화량은 공표된 분기 말의 해당 주차에 기록됩니다.',
          'Money totals are recorded at the published quarter-end weeks.'))+
        table(t('국가별 통화 이력','National money history'),[t('기록 주차','Recorded week'),t('통화량','Money total')],
          data.records.map(record=>[week(record.week),coin(record.totals[row.nation])]))
    }else if(data.kind==='credit' && row){
      const emergency=value=>({
        0:t('없음','None'),1:t('전쟁','War'),2:t('재해','Disaster')
      })[value]??missing
      const emergencyYear=value=>value==null?missing:Number(value)===0?'—':t(value+'년차','Year '+value)
      const fineness=value=>value==null?missing:qty(value)+'‰'
      const last=data.year>0?row:null
      content=note(currency(row))+
        measure(week(data.week)+t(' 현재',' · Current'),[
          ['coin','주화 신용','Coin credibility',rate],['bonus','신용 가산','Clean record bonus',rate],
          ['fiscal','재정 신용','Fiscal credibility',rate],['fiscal_score','재정 건전성 점수','Fiscal health score',rate],
          ['national','국가 신용','National credibility',rate],['custody_share','보관금 운용 가능 비중','Custody placement share',rate],
          ['spread_before_relief','감면 전 국채 가산금리','Bond spread before relief',rate],
          ['bond_spread','적용 국채 가산금리','Effective bond spread',rate],['fineness','주화 순도','Coin fineness',fineness],
          ['debased_this_year','올해 순도 인하','Debased this year',yesNo],['recoining','재주조 중','Recoinage under way',yesNo],
          ['recoinage_paused','재주조 중단','Recoinage paused',yesNo],
          ['emergency_kind','비상사태','Emergency',emergency],['emergency_year','비상사태 경과','Emergency year',emergencyYear]
        ],row)+measure(t('국립은행 보관금·채무','National bank custody and debt')+(last?' · '+year(data.year):''),[
          ['net_yield','보관금 순수익률','Net custody yield',rate],['loss_rate','보관금 손실률','Custody loss rate',rate],
          ['behind_weeks','연체 주수','Weeks in arrears',qty],['group_custody','기업 보관금 주간 평균','Weekly average company custody'],
          ['player_custody','플레이어 보관금 주간 평균','Weekly average player custody'],
          ['placeable','운용 가능 보관금 주간 평균','Weekly average placeable custody'],
          ['player_cut','플레이어 보관금 차감','Player custody reduction'],['debt_netted','상계된 채무','Debt netted']
        ],last)+measure(t('비상 지출과 재주조','Emergency expenditure and recoinage')+(last?' · '+year(data.year):''),[
          ['bill_from_excess','초과 준비금 조달','Funded by excess reserves'],['bill_from_grant','왕실 지원금 조달','Funded by crown grants'],
          ['bill_from_bonds','국채 조달','Funded by bonds'],['bill_from_wallet','국고 현금 조달','Funded by state cash'],
          ['bill_dropped','미지급 비상 지출','Unpaid emergency expenditure'],['metal_receipts','금속·귀중품 처분 수입','Metal and valuables proceeds'],
          ['remint_gain_year','재주조 손익','Recoinage gain or loss'],['recoin_metal_year','재주조에 쓴 금속 평가액','Par value of metal used in recoinage'],
          ['sold_solith','처분한 솔리스 (순금속 단위)','Solith sold (fine units)',qty],
          ['sold_argen','처분한 아르젠 (순금속 단위)','Argen sold (fine units)',qty],
          ['sold_pieces','처분한 귀중품 수','Valuables sold',qty]
        ],last)+measure(t('누적 재주조 내역','Cumulative recoinage'),[
          ['remint_gain','누적 재주조 손익','Cumulative recoinage gain or loss'],
          ['recoin_metal','재주조에 쓴 금속 누적 평가액','Cumulative par value of metal used']
        ],row)
    }else if(data.kind==='metals'){
      const labels=[t('항목','Item'),t('솔리스','Solith'),t('아르젠','Argen')]
      const scope=[null,...data.continents,...data.nations][index]
      const caption=data.year?year(data.year):week(data.week??1)+t(' 기준',' to date')
      const pair=(title,fields,items)=>table(title,labels,fields.map(([key,ko,en,format=qty])=>
        [t(ko,en),format(items?.[key]?.[0]),format(items?.[key]?.[1])]))
      const global=fields=>table(t('세계 귀금속 수지 · 순금속 천분 단위','World precious metal balances · Thousandths of fine metal'),
        labels,fields.map(([key,ko,en])=>[t(ko,en),...['0','1'].map(m=>qty(data.world.find(r=>String(r.metal)===m)?.[key]))]))
      const world=global([
        ['start','초기 순금속','Opening fine metal'],['dug','채굴 순금속','Fine metal mined'],
        ['made','생산 순금속','Fine metal produced'],['outside_coins','주화 이외 순금속','Fine metal outside coinage'],
        ['working_loss','가공 손실','Working loss'],['melt_loss','용해 손실','Melting loss'],
        ['other_out','기타 유출','Other outflows'],['struck','주화에 투입','Metal struck into coin']
      ])
      const continental=c=>pair(t('대륙 간 이동 · 순금속 천분 단위','Intercontinental flows · Thousandths of fine metal'),[
        ['brought_in','유입','Inflows'],['taken_out','유출','Outflows']
      ],c)
      if(scope==null)content=note(caption)+world
      else if(scope.nation==null)content=note(caption+' · '+currency(scope))+continental(scope)+world
      else content=note(caption+' · '+currency(scope))+
        pair(t('광업권과 원광 수량','Mining rights and ore quantities'),[
          ['rights','유효 광업권','Active rights'],['quota','채굴 할당','Mining quota'],['dug','채굴 실적','Ore mined']
        ],scope)+
        pair(t('광산에서 주화까지 · 순금속 천분 단위','Mining to coinage · Thousandths of fine metal'),[
          ['opening','기초 금속량','Opening fine metal'],['dug_fine','채굴 순금속','Fine metal mined'],
          ['preempted','국가 우선 매입','Priority purchases'],['released','시장 공급','Released to market'],
          ['bought','주조소 시장 매입','Mint purchases from market'],['melted','용해로 회수','Recovered by melting'],
          ['sold','국가 판매','State sales'],['struck','주화에 투입','Metal struck into coin'],['carry','이월 잔량','Fraction carried forward']
        ],scope)+pair(t('금속 재고 · 순금속 온전 단위','Metal stocks · Whole fine units'),[
          ['bullion','보유 금속','Bullion held'],['offered','판매 제시','Offered for sale']
        ],scope)+measure(t('주화 액면과 주조 손익','Coin face value and mint result'),[
          ['minted_coins','발행 주화 액면','Face value of coins minted'],['spent_on_metal','금속 매입 지출','Metal purchases'],
          ['mint_gain','주조 손익','Mint gain or loss'],['bullion_target','금속 보유 목표액','Bullion target value']
        ],scope)+continental(data.continents.find(r=>r.continent===scope.continent))+world
    }else if(data.kind==='filing'){
      const s=data.statement
      const ledger=(key,ko,en)=>table(t(ko,en),[t('항목','Item'),t('금액','Amount')],
        s.income?.[key]?.map(([kind,amount])=>[postingLabels[kind]?t(...postingLabels[kind]):safe(kind),coin(amount)]))
      const inventory=(title,rows,includeSales)=>{
        const detail=includeSales?[t('내부 마진','Internal margin'),t('판매 입증 수량','Evidenced units sold'),t('입증된 매출원가','Evidenced cost of sales')]:[]
        return table(title,[t('통화','Currency'),t('확인 수량','Known units'),t('미확인 수량','Unknown units'),t('그룹 원가','Group cost'),...detail],
          rows?.map(r=>[area(0,r.continent),qty(r.known_units),qty(r.unknown_units),coin(r.group_cost),
            ...(includeSales?[coin(r.internal_margin),qty(r.evidenced_sale_units),coin(r.evidenced_cost_of_sales)]:[])]))
      }
      const shareKinds=[t('은행','Bank'),t('시설','Facility'),t('벤처','Venture'),t('기업','Company')]
      const changes=['',t('유상 발행','Paid issue'),t('무상 발행','Bonus issue'),t('병합','Consolidation'),
        t('자사주 매입','Buyback'),t('상각','Write-off')]
      const shares=t('주식 수 변동','Share count changes')
      const shareRows=data.shares?.length?'<section><h3>'+shares+'</h3>'+data.shares.map(r=>
        '<details><summary>'+week(Number(r.turn)+1)+' · '+(shareKinds[r.issuer_kind]??t('발행인','Issuer'))+
        ' #'+qty(r.issuer)+' · '+(changes[r.change]||t('변동','Change'))+' · '+qty(r.shares)+'</summary>'+
        measure(t('변동 내역','Change details'),[
          ['shares','주식 수 증감','Share count change',qty],['coins','발행인 순수령액','Net proceeds to issuer'],
          ['proceeds','처분 수입','Proceeds'],['loan_repaid','상환 대출','Loans repaid'],
          ['residual','잔여 재산','Residual value'],['price_before','처분 전 주가','Price before disposal'],
          ['holders_loss','보유자 손실','Holders’ loss'],['short_shares','공매도 주식 수','Shares shorted',qty],
          ['short_gain','공매도 손익','Short gain'],['short_realised','공매도 실현손익','Realised short gain']
        ],r)+'</details>').join('')+'</section>':table(shares,[],data.shares)
      content=note(t('재무제표 금액은 결산 시점의 기업 소재지 통화입니다. 재고와 손실은 표의 통화별로 표시합니다.',
        'Statements use the company’s seat currency at the close. Inventory and losses use the currencies shown in their tables.'))+
        measure(t('재무상태','Balance sheet'),[
          ['cash','현금','Cash'],['inputs','재고','Inventory'],['receivables','채권·미수금','Receivables'],
          ['ventures','벤처 투자','Venture stakes'],['facilities','시설','Facilities'],['bond_holdings','보유 채권','Bonds held'],
          ['contract_advances','지급 계약 선급금','Contract prepayments made'],
          ['loans','대출 잔액','Loans outstanding'],['bonds','발행 채권','Bonds issued'],
          ['claims_due','미지급 청구액','Claims due'],['advances_received','수취 계약 선급금','Contract prepayments received'],
          ['equity','자기자본','Equity'],['outside_equity','외부 주주 지분','Outside equity']
        ],s.balance)+ledger('accrued_income','발생주의 수익','Accrued income')+
        ledger('accrued_expense','발생주의 비용','Accrued expense')+
        measure(t('현금흐름','Cash flow'),[
          ['operating','영업','Operating'],['investing','투자','Investing'],['financing','재무','Financing'],['unclassified','미분류','Unclassified']
        ],s.cash_flow)+ledger('cash_received','현금 수입 내역','Cash receipts')+ledger('cash_paid','현금 지급 내역','Cash payments')+
        measure(t('공시 위험 신호','Filing risk indicators'),[
          ['receivables_outrun_revenue','미수금 증가가 매출 증가를 추월','Receivables outpace revenue',yesNo],
          ['input_turnover_falling','재고 회전율 하락','Inventory turnover falling',yesNo],
          ['quarter_end_spike','분기 말 급증','Quarter-end spike',yesNo]
        ],s.flags)
      if(data.quarter!==0)content+=inventory(t('재고와 매출 근거','Inventory and sales evidence'),data.inventory,true)+
        inventory(t('재고 손실 근거','Inventory loss evidence'),data.losses,false)+
        measure(t('내부거래 대사','Intragroup reconciliation'),[
          ['unmatched','대응 기록 없음','Unmatched entries',qty],['missing_basis','조정 근거 없음','Missing basis',qty]
        ],data.reconciliation)+shareRows
    }
    return '<div class="publicReport releaseCalendar" tabindex="0" role="region" aria-label="'+
      t('보고서 본문','Report contents')+'">'+content+'</div>'
  }

  return {composition,trend,change,tradeBars,figures,basis,calendar,eraFigures,publicReport}
})()

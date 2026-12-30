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

  return {composition,trend,change,tradeBars,figures,basis,calendar,eraFigures}
})()

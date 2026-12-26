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
        value:line?.unit===unit?amount(line):null})
    }
    return rows
  }

  // Five places keep adjacent Q16 values distinct on the axis. The source table is exact.
  function ratio(n){
    const rounded=(abs(n)*100000n+32768n)/65536n
    return (n<0n?'-':'')+silver(rounded/100000n)+'.'+String(rounded%100000n).padStart(5,'0')
  }
  function percent(n,d){
    const tenths=(abs(n)*1000n+d/2n)/d
    if(!tenths && n)return '<0.1%'
    return tenths/10n+'.'+tenths%10n+'%'
  }
  function change(value,previous){
    if(value==null || previous==null)return null
    const delta=value-previous
    const sign=delta>0n?'+':delta<0n?'−':''
    return {delta,percent:previous>0n?sign+percent(delta,previous):null}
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

  function plot(rows,format){
    const values=rows.map(r=>r.value).filter(v=>v!=null)
    if(values.length<2)return '<p class="single">'+language('추세를 보려면 같은 주기의 공표값이 두 개 이상 필요합니다.','A trend needs at least two published values of the same frequency.')+'</p>'
    const lo=values.reduce((a,b)=>a<b?a:b)
    const hi=values.reduce((a,b)=>a>b?a:b)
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
    const scale=hi===lo?[hi]:[hi,lo]
    return '<div class="statPlot" aria-hidden="true"><div class="scale">'+scale.map(n=>'<small>'+format(n)+'</small>').join('')+'</div>'+
      '<div class="trendGrid"><svg viewBox="0 0 100 100" preserveAspectRatio="none">'+lines.join('')+'</svg>'+dots.join('')+dates.join('')+'</div></div>'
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
    const period=language('기말 연율 · 실질금리는 직전 연초 공표 물가 상승률을 반영합니다.',
      'Annual rates at period end. Real rates use inflation published at the last new year.')
    const area=scope==='nation'?language('대출은 국가, 물가와 최저 채권 금리는 대륙 기준입니다.',
      'National loan rate, continental inflation and lowest bond rate.'):
      scope==='continent'?language('대출은 M1 가중평균, 채권은 대륙 최저 금리입니다.',
        'M1-weighted loan rate and lowest continental bond rate.'):
        language('대출과 물가, 대륙별 최저 채권 금리를 평균 M1으로 가중합니다.',
          'Loan rates, inflation and continental bond minima are weighted by average M1.')
    return period+' '+area
  }
  const noIssuer=scope=>scope==='nation'||scope==='region'
  function comparison(report,key,name,format,split,safe,scope){
    const signed=rates.includes(key)
    if(!signed && ![...moneyKeys,'real_balances','velocity','cambridge_k'].includes(key))return breakdown(split,name,safe)
    const keys=signed?rates:moneyKeys
    const title=signed?language('금리와 물가','Interest rates and prices'):language('통화량 비교','Money supply')
    const note=signed?language('가운데 선은 0%입니다. 왼쪽은 음수, 오른쪽은 양수입니다.','The centre line is 0%. Negative rates extend to the left.'):
      language('같은 기간의 주간 평균입니다. 통화량 지표는 서로 겹쳐 합산하지 않습니다.',
        'Weekly averages for this period. The measures overlap. Do not add them together.')
    const rows=keys.map(id=>{
      const line=lineAt(report,id)
      const n=line?.unit===(signed?'permille':'coins')?amount(line):null
      return {id,n,line}
    })
    const peak=rows.reduce((m,{n})=>n!=null&&abs(n)>m?abs(n):m,0n)
    const cells=rows.map(({id,n,line})=>{
      const bar=n==null?'':signed?centredBar(n,peak):
        '<i class="supplyBar" aria-hidden="true"><i style="width:'+fraction(n,peak)+'%"></i></i>'
      const shown=n!=null?format(line):id==='m0'&&noIssuer(scope)?
        language('집계 대상 아님','Outside scope'):language('자료 없음','Unavailable')
      return '<tr'+(id===key?' aria-current="true"':'')+'><th scope="row">'+name(id)+'</th><td>'+shown+bar+'</td></tr>'
    }).join('')
    return '<h3>'+title+'</h3><p>'+note+'</p><table class="comparison" aria-label="'+title+'"><tbody>'+cells+'</tbody></table>'
  }

  function figures({scope,releases,report,metric,name,format,date,safe}){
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
      return '<tr><th scope="row">'+date(r)+'</th><td>'+(r.value==null?language('자료 없음','Unavailable'):cell(r.value))+'</td><td>'+info+'</td></tr>'
    }).reverse().join('')
    const panel=rows.length===1 && key==='gdp'?accounts(report,split):''
    const recent=rows.at(-1),d=change(recent.value,rows.at(-2)?.value)
    const message=!d?language('직전 비교값 없음','No preceding value'):!d.delta?language('변동 없음','Unchanged'):
      d.delta>0n?language('▲ 증가','▲ Up'):language('▼ 감소','▼ Down')
    return '<div class="statSpread"><section>'+selector+(note?'<small>'+note+'</small>':'')+
      '<div class="reading"><strong>'+value(recent.value)+'</strong> <small>'+message+'</small></div>'+
      (panel||plot(rows,cell))+'<div class="statHistory" tabindex="0" role="region" aria-label="'+compare+'">'+
      '<table><thead><tr><th>'+language('기준 기간','Period')+'</th><th>'+label+'</th><th>'+compare+'</th></tr></thead><tbody>'+body+'</tbody></table></div>'+
      '<small>'+language('— 비교값 없음 · ','— No comparison · ')+footnote+'</small>'+
      '</section><section tabindex="0" role="region" aria-label="'+language('같은 기간 비교','Same-period comparison')+'">'+comparison(report,key,name,format,split,safe,scope)+'</section></div>'
  }

  return {composition,trend,change,tradeBars,figures,basis}
})()

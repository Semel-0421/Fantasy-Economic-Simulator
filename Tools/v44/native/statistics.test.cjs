const assert=require('node:assert/strict')
const fs=require('node:fs')
const vm=require('node:vm')
const window={}
vm.runInNewContext(fs.readFileSync(__dirname+'/money.js','utf8'),{window})
vm.runInNewContext(fs.readFileSync(__dirname+'/statistics.js','utf8'),{window})
const {composition,trend,change,tradeBars}=window.v44Statistics
const part=(key,value,unit='coins')=>({key,value:String(value),unit})
const parts=['market_output','own_account_output','government_output','construction']
const year=(q,y=1,values=[40,10,20,30])=>({year:y,quarter:q,lines:[
  ...values.map((n,i)=>part(parts[i],n)),part('intermediate',25),part('gdp',75)
]})
const data=year(1)
assert.equal(composition(data).total,100n,'the shares are of output before deductions')
assert.equal(composition(year(1,1,['9007199254740993',1,2,3])).total,9007199254740999n)
for(const values of [[0,0,0,0],[1,2,-1,3],[1,2,3]])assert.equal(composition(year(1,1,values)),null)
const other=year(1)
other.lines[2].unit='units'
assert.equal(composition(other),null,'do not mix units')
const mixed=year(1)
mixed.lines[1].value=null
assert.equal(composition(mixed),null)
const latest=year(1,2)
const q2=year(2)
const annual=year(0)
const later=year(2,2)
const released=[later,latest,q2,data,annual]
const untouched=JSON.stringify(released)
const row=trend(released,latest,'gdp')
const changedUnits=year(4)
changedUnits.lines.at(-1).unit='units'
assert.equal(trend([latest,changedUnits],latest,'gdp').at(0).value,null)
assert.deepEqual(Array.from(row,p=>p.value),[75n,null,null,75n])
assert.equal(row.at(-1).quarter,1)
assert.equal(row[0].quarter,2)
assert.equal(trend(released,annual,'gdp').length,1)
assert.equal(JSON.stringify(released),untouched)
const missing=year(4)
missing.lines.pop()
const afterGap=trend([latest,missing,q2],latest,'gdp')
assert.equal(afterGap.at(-2).value,null)
assert.equal(afterGap.at(-2).published,true)
assert.equal(afterGap.at(-3).published,false)
assert.equal(change(afterGap.at(-1).value,afterGap.at(-2).value),null)
assert.equal(trend([year(0,8),year(0,9),year(0,10)],year(0,9),'gdp').length,2)
assert.equal(change(10n,null),null)
assert.equal(change(null,1n),null)
assert.equal(change(100n,0n).percent,null)
assert.equal(change(5n,-10n).percent,null)
assert.equal(change(-5n,-10n).delta,5n)
assert.equal(change(9007199254740995n,9007199254740993n).delta,2n)
assert.equal(change(135n,100n).percent,'+35.0%')
assert.equal(change(10005n,10000n).percent,'+0.1%')
assert.equal(change(9995n,10000n).percent,'−0.1%')
assert.equal(change(100001n,100000n).percent,'0.1% 미만 증가')
assert.equal(change(99999n,100000n).percent,'0.1% 미만 감소')
window.english=true
assert.equal(change(100001n,100000n).percent,'Up less than 0.1%')
assert.equal(change(99999n,100000n).percent,'Down less than 0.1%')
window.english=false
assert.equal(change(1n,3n).percent,'−66.7%')
assert.equal(change(100n,100n).percent,'0.0%')
const bars=tradeBars([{area:0,sell:0n,buy:200n},{area:0,sell:100n,buy:0n},
  {area:1,sell:10n,buy:0n},{area:2,sell:5n,buy:5n}])
assert.equal(bars.length,4)
assert.match(bars[0],/width:50%/)
assert.match(bars[1],/width:25%/)
assert.match(bars[2],/width:50%/)
assert.match(bars[3],/width:0%/)
console.log('PASS complete output, missing periods, frequency, signed change, precision and separate currencies')

const stage={innerHTML:''},fields=new Map()
function byId(id){
  if(!fields.has(id))fields.set(id,{focus(){},setAttribute(){}})
  return fields.get(id)
}
let requestedNation
const api=vm.runInNewContext(fs.readFileSync(__dirname+'/insights.js','utf8')+'\ncreateInsights',{window})({
  stage,byId,button:(id,title)=>'<button id="'+id+'">'+title+'</button>',safe:String,number:String,
  atlas:{place:String,area:(_,i)=>i},trips:{},openLadder:n=>{requestedNation=n}
})
const view={week:70,ledger:[],atlas:{nodes:[{id:1,continent:1}]},insights:{}}
const show=()=>{api.render(view);return stage.innerHTML}
const click=id=>api.click({closest:()=>({id})})
assert.match(show(),/id="statistics"/)
api.showMacro([{kind:'world',releases:[{...latest,release_week:67},q2,data,annual],
  calendar:[{year:2,quarter:2,status:'Compiling',release_week:80},
    {year:2,quarter:3,status:'Running',release_week:93},
    {year:1,quarter:3,status:'NoFigures',release_week:41}]}],true)
assert.match(show(),/68주차 공표/)
assert.match(show(),/산출 구성/)
assert.match(show(),/40.0%/)
assert.match(show(),/시장 산출/)
assert.match(show(),/자료 없음/)
assert.doesNotMatch(show(),/<line class="series"/,'no line across missing quarters')
const field=(id,i)=>{byId(id).value=String(i);byId(id).onchange();return stage.innerHTML}
latest.lines.push(part('m0',300),part('m1',150),part('m2',200),part('loan_nominal',70,'permille'),part('loan_real',-35,'permille'))
const m1=field('statMetric','m1')
assert.match(m1,/통화량 비교/)
assert.match(m1,/비축 주화.*제외.*은행 밖.*요구불예금.*정기예금.*펀드/s)
window.english=true
assert.match(show(),/M1.*circulating coins.*demand deposits.*excludes hoards.*M2.*term.*fund/s)
window.english=false
assert.doesNotMatch(m1,/class="wheel"|산출 구성/)
assert.match(m1,/M0.*width:100%.*M1.*width:50%/s,'issued coins may exceed M2')
latest.lines.splice(latest.lines.findIndex(r=>r.key==='m0'),1)
assert.match(show(),/M0[^<]*<\/th><td>자료 없음/)
const rates=field('statMetric','loan_real')
assert.match(rates,/금리와 물가/)
assert.match(rates,/1년 3분기<\/th><td>보고서 없음.*1년 2분기<\/th><td>지표 없음/s)
assert.match(rates,/실질금리 = \(1 \+ 명목금리\).*연초 공표.*명목.*M1/s)
window.english=true
assert.match(show(),/Nominal bond accrual rate.*Real bond accrual rate/s)
assert.match(show(),/Real rate = \(1 \+ nominal rate\).*nominal.*M1/s)
window.english=false
assert.match(rates,/명목 대출 금리.*class="in" style="width:50%".*실질 대출 금리.*class="out" style="width:25%"/s)
assert.doesNotMatch(rates,/NaN|Infinity/)
data.lines.push(part('loan_real',45,'permille'))
q2.lines.push(part('loan_real',20,'permille'))
assert.match(field('macroPeriod',1),/-2\.5%p/)
window.english=true
assert.match(show(),/-2\.5 pp/)
window.english=false
const stable=field('statMetric','gdp')
assert.match(stable,/<line class="series"/)
assert.match(stable,/<div class="scale"><small>75 실버<\/small><\/div>/)
window.english=true
assert.match(show(),/<div class="scale"><small>75 silver<\/small><\/div>/)
window.english=false
assert.match(stable,/class="key0">1<\/i>시장 산출/)
q2.lines.find(r=>r.key==='construction').value='90'
assert.match(show(),/class="key0">1<\/i>시장 산출/)
assert.match(field('macroPeriod',4),/81주차 공표 예정/)
assert.match(show(),/공표 달력/)
assert.match(show(),/<tr aria-current="true"><th scope="row">2년 2분기<\/th><td>공표 자료를 집계하고 있습니다\.<\/td><td>81주차 공표 예정/)
assert.match(show(),/1년 3분기<\/th><td>공표할 자료가 없습니다\.<\/td><td>—/)
assert.match(show(),/2년 1분기<\/th><td>공표 완료<\/td><td>68주차 공표/)
assert.doesNotMatch(show(),/NaN|undefined|class="wheel"/)
assert.doesNotMatch(show(),/산출 구성|series|GDP/)
assert.match(field('macroPeriod',5),/진행 중/)
assert.match(field('macroPeriod',6),/공표할 자료가 없습니다/)
assert.match(show(),/1년 3분기 · 자료 없음/)
assert.doesNotMatch(show(),/42주차|공표할 자료가 없습니다\. · /)
window.english=true
assert.match(show(),/Year 1 Q3 · Unavailable/)
assert.match(show(),/Release calendar/)
assert.match(show(),/<tr aria-current="true"><th scope="row">Year 1 Q3<\/th><td>No figures available<\/td><td>—/)
assert.doesNotMatch(show(),/week 42|No figures available · /)
window.english=false
field('macroPeriod',1)
click('macroSource')
assert.match(show(),/GDP\(생산 측\)<\/span><span><bdi>75 실버<\/bdi>/)
window.english=true
assert.match(show(),/GDP \(production approach\)<\/span><span><bdi>75 silver<\/bdi>/)
window.english=false
click('statistics')
assert.match(show(),/산출 구성/)
click('closeMacroReports')
assert.match(show(),/주간 거래 요약/)
view.ledger=[{side:'buy',from:1,orderWeek:27,qty:1,total:'500',receipt:0},
  {action:'cancelPurchase',cancelledReceipt:0},{side:'sell',from:1,orderWeek:27,qty:0,total:'0'},
  {side:'buy',from:1,orderWeek:27,qty:1,total:'100',receipt:1}]
assert.match(show(),/체결 1건/)
assert.match(show(),/-1 골드/)
const report=y=>({year:y,quarter:0,lines:[part('gdp',200),part('m1',150),
  part('cambridge_k',y===1?177913:177914,'ratio_q16'),part('velocity',24140,'ratio_q16')]})
const older=report(1),current=report(2)
current.lines.push(part('gdp_deflator',65536,'ratio_q16'),part('loan_real',14,'permille'))
api.showMacro([{kind:'world',releases:[current,older]},{kind:'nation',name:'N',releases:[current,older]},
  {kind:'region',name:'R',releases:[older]}],true)
show()
assert.match(field('statMetric','cambridge_k'),/평균 M1 ÷ 명목 GDP.*2\.71475.*\+0\.00002/s)
assert.doesNotMatch(show(),/2\.71475219/)
click('macroSource')
assert.match(show(),/2\.714752197265625/)
click('statistics')
assert.match(field('statMetric','velocity'),/명목 GDP ÷ 평균 M1.*0\.36835/s)
assert.match(field('statMetric','gdp_deflator'),/2년 차 가격 = 1/)
assert.match(field('macroPeriod',1),/GDP 디플레이터/)
assert.match(show(),/이 기간에는 선택한 지표가 없습니다/)
assert.doesNotMatch(show(),/class="reading"/)
assert.match(field('macroPeriod',0),/value="gdp_deflator" selected/)
assert.match(field('macroScope',1),/세계 평균 가격 = 1.*지역 간 가격 차이/)
click('macroSource')
assert.match(show(),/세계 평균 가격 = 1/)
click('statistics')
assert.match(field('statMetric','loan_real'),/연율.*연초 공표.*대륙/)
assert.match(field('macroScope',2),/지방은 금리를 집계하지 않습니다/)
assert.match(field('statMetric','m0'),/M0는 세계.*통화량 비교.*M1/s)
assert.doesNotMatch(show(),/class="reading"/)
assert.match(field('statMetric','m1'),/집계 대상 아님/)
window.english=true
assert.match(show(),/Outside scope/)
window.english=false
click('closeMacroReports')
show()
api.showMacro([{kind:'world',releases:[latest,q2,annual]},{kind:'region',name:'R',releases:[q2,annual]},
  {kind:'nation',name:'N',releases:[latest],calendar:[{year:1,quarter:0,status:'Compiling',release_week:54}]},
  {kind:'continent',name:'C',releases:[]}],true)
show()
field('macroPeriod',2)
assert.match(field('macroScope',1),/value="1" selected>1년 연간/,'keep annual selection across scopes')
assert.match(field('macroScope',2),/55주차 공표 예정/)
assert.doesNotMatch(show(),/class="reading"/)
click('macroSource')
assert.match(field('macroScope',0),/value="2" selected>1년 연간/)
assert.match(field('macroScope',3),/id="macroScope"/,'a scope with no releases must allow returning')
assert.match(field('macroScope',1),/1년 2분기/)
click('closeMacroReports')
show()
const accounts=year(2,2)
accounts.lines.push(part('wages',200),part('retained_and_margin',-125),part('public_wages',1,'units'),
  part('wages_for_roads',1),part('company_tax',-4),part('tax_households',10),part('aid_subsidy',3),
  part('shipper_toll',12),part('company_dividends',88),part('unpriced_output_units',6,'units'),
  part('unpriced_input_units',7,'units'),part('real_gdp',88),part('goods_deflator',67844,'ratio_q16'),
  part('dln_money',-15,'ratio_q16'),part('quantity_residual_cpi',1,'ratio_q16'))
api.showMacro([{kind:'world',releases:[accounts]}],true)
show()
const related=key=>field('statMetric',key).split('aria-label="같은 기간 비교">').at(-1)
const income=related('retained_and_margin')
assert.match(income,/소득 구성.*GDP.*다섯.*임금.*width:50%.*공공 임금.*자료 없음.*잔차.*class="out" style="width:31.25%"/s)
assert.doesNotMatch(income,/산출 구성|도로 유지|참고 ·/)
assert.match(related('wages_for_roads'),/공공 임금 내역.*도로 유지/s)
const taxes=related('company_tax')
assert.match(taxes,/세금.*GDP.*법인세.*width:20%.*가계 세금.*width:50%/s)
assert.doesNotMatch(taxes,/산출 구성|배당/)
for(const [k,heading] of [['aid_subsidy','보조금'],['shipper_toll','통행료'],['company_dividends','기타 참고 항목'],
  ['real_gdp','명목과 실질 GDP'],['goods_deflator','가격 지수'],['dln_money','로그 변화'],['quantity_residual_cpi','화폐수량식 잔차']]){
  assert(related(k).includes('<h3>'+heading+'</h3>'),k)
}
const units=related('unpriced_input_units')
assert.match(units,/가격 없는 산출.*>6<.*가격 없는 투입.*>7</s)
assert.doesNotMatch(units,/골드|실버|산출 구성/)
window.english=true
assert.match(field('statMetric','retained_and_margin'),/Income components.*balancing item/s)
window.english=false
click('closeMacroReports')
show()
const high=year(1),low=year(2)
const startLevel=high.lines.at(-1),endLevel=low.lines.at(-1)
startLevel.value='100';endLevel.value='90'
api.showMacro([{kind:'world',releases:[low,high]}],true)
const history=()=>show().split('class="statHistory"')[1].split('</table>')[0]
const beforeAxis=history()
assert.match(show(),/id="statZero" aria-pressed="false".*90 실버/s)
assert(click('statZero'))
assert.match(show(),/id="statZero" aria-pressed="true".*0 실버.*y1="0".*y2="10"/s)
assert.equal(history(),beforeAxis)
startLevel.value='-100';endLevel.value='-90'
assert.match(show(),/class="scale"><small>0 실버<.*-100 실버.*y1="100".*y2="90"/s)
endLevel.value='90'
assert.doesNotMatch(show(),/id="statZero"/)
assert.match(show(),/class="zero"/)
assert.doesNotMatch(show(),/id="eraStatistics"/,'the one-era campaign has no era statistics')
click('closeMacroReports')
show()
const eras={local:1,last:2,nations:[{name:'Aurelia',currency:0},{name:'Borealis',currency:3}],curve:[],royalties:[]}
api.showMacro([{kind:'world',releases:[],calendar:[],eras}],true)
assert.match(show(),/id="eraStatistics"/)
assert(click('eraStatistics'))
assert.match(show(),/Borealis<\/option>.*role="status".*첫해/s)
assert.doesNotMatch(show(),/<svg|NaN/)
eras.curve.push(
  {nation:1,year:1,method:1,workshops_permille:1000,output_permille:951},
  {nation:1,year:1,method:2,workshops_permille:0,output_permille:49},
  {nation:1,year:2,method:2,workshops_permille:750,output_permille:827},
  {nation:1,year:4,method:2,workshops_permille:900,output_permille:875},
  {nation:0,year:1,method:2,workshops_permille:123,output_permille:456})
eras.royalties.push(
  {nation:1,year:2,royalties_got:'9007199254740993',royalties_paid:'102'},
  {nation:0,year:1,royalties_got:'10',royalties_paid:'0'})
assert.match(show(),/100\.0%.*95\.1%/s)
const curve=field('eraMethod',2)
assert.match(curve,/작업장 비중.*산출 비중.*<svg.*2년 연간.*75\.0%.*82\.7%.*1년 연간.*0\.0%.*4\.9%/s)
assert.equal((curve.match(/<line /g)||[]).length,2,'both lines stop at a missing year')
assert.match(curve,/로열티.*수입.*지급.*2년 연간.*90,071,992,547,409 골드.*93 실버.*1 골드.*2 실버/s)
assert.doesNotMatch(curve,/<td>(?:12\.3|45\.6|95\.1)%<\/td>/)
window.english=true
const otherNation=field('eraNation',0)
assert.match(otherNation,/Workshop share.*Output share.*Year 1 annual.*12\.3%.*45\.6%.*Royalties.*Received.*Paid.*10 silver.*0 silver/s)
assert.doesNotMatch(otherNation,/90,071,992|75\.0%|NaN|Infinity|[가-힣]/)
window.english=false
assert(click('eraStatistics'))
assert.doesNotMatch(show(),/id="eraMethod"/)
click('closeMacroReports')
show()
api.showMacro([{kind:'world',releases:[],calendar:[]}],true)
assert.match(show(),/id="splendourStatistics"/)
const ladder={nations:['Aurelia','Borealis'],nation:1,rows:[
  {host:{house:'Borealis'},figure:'9007199254740993',buildings:'3200',share:723,rival:{owner:4},missing:'0'},
  {host:{player:1},figure:'120',buildings:'0',share:0,rival:null,missing:'0'}]}
api.showLadder(ladder)
assert.match(show(),/소비는 미덕.*Borealis.*9007199254740993.*3200.*72\.3%.*상회 #4/s)
assert.doesNotMatch(show(),/<svg|id="macroSource"|id="eraStatistics"/)
field('ladderNation',0)
assert.equal(requestedNation,0)
window.english=true
assert.match(show(),/Consumption is a virtue.*Yearly share.*Company #4.*Player/s)
assert.doesNotMatch(show(),/NaN|Infinity|undefined|\[object Object\]|[가-힣]/)
assert(click('splendourStatistics'))
assert.doesNotMatch(show(),/id="ladderNation"/)
window.english=false
click('closeMacroReports')
show()
console.log('PASS statistics UI, publication states, scope, gap, source view and cancelled receipts')
const reportData=(kind,data,index=0)=>window.v44Statistics.publicReport({kind,...data},index,{
  number:String,area:(level,id)=>(level?'Nation ':'Continent ')+id,safe:String
})
const fiscalReport=reportData('fiscal',{week:57,nations:[{nation:'0',continent:'0',fund_now:'9007199254740993',
  crown_now:'0',behind_now:true,published:{year:'0',receipts:'0',tax_cover:null,paid_from_fund:'100'}}]})
assert.match(fiscalReport,/57주차.*90,071,992,547,409 골드.*93 실버.*체납/s)
assert.match(fiscalReport,/1년.*세입.*0 실버/s)
const filingReport=reportData('filing',{statement:{balance:{cash:'0',inputs:null},income:{accrued_income:[['Purchase','17']]},
  cash_flow:{operating:'-99'},flags:{}},inventory:null,losses:[],shares:[],reconciliation:null})
assert.match(filingReport,/현금.*0 실버.*재고.*공시 없음/s)
assert.match(filingReport,/매입·판매.*17 실버.*-99 실버/s)
assert.match(filingReport,/공시된 항목 없음/)
const financeReport=reportData('finance',{publishedYear:2,nations:[{nation:0,continent:0,total:'92',reserveRatio:'32768',
  loanRate:'8192',lenders:['11','12','13'],deposits:'0',fund:'23',capital:'24'}],
  continents:[{continent:0,total:'100',priceIndex:'65536',inflation:'-8192'}],records:[{week:52,totals:['90']}]})
assert.match(financeReport,/50%.*12\.5%.*11 실버.*12 실버.*13 실버/s)
assert.match(financeReport,/52주차.*90 실버/s)
const creditReport=reportData('credit',{week:60,year:1,nations:[{nation:'0',continent:'0',emergency_kind:'1',
  emergency_year:'2',bill_dropped:'73',behind_weeks:'3',remint_gain_year:'-9'}]})
assert.match(creditReport,/전쟁.*2년차.*3.*73 실버.*-9 실버/s)
const metalReport=reportData('metals',{year:1,nations:[{nation:'0',continent:'0',dug_fine:['1000','2000'],
  minted_coins:'91'}],continents:[{continent:'0',brought_in:['123','456'],taken_out:['789','99']}],
  world:[{metal:'0',working_loss:'32',melt_loss:'41'},{metal:'1',working_loss:'0',melt_loss:'20'}]},2)
assert.match(metalReport,/순금속 천분 단위.*채굴 순금속.*1000.*2000.*91 실버.*123.*456.*32.*41/s)
window.english=true
assert.match(reportData('fiscal',{week:1,nations:[{nation:'0',continent:'0',fund_now:'0',behind_now:false}]}),/Week 1.*Debt service fund.*0 silver.*No arrears/s)
window.english=false

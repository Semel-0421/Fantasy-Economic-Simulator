// The English layer: templates, joints, singulars, and Korean left alone by default.
const assert=require('node:assert/strict'), fs=require('node:fs'), vm=require('node:vm')
function load(language){
  const window={}, node={nodeType:1,getAttribute:()=>null,childNodes:[]}
  vm.runInNewContext(fs.readFileSync(__dirname+'/english.js','utf8'),{window,
    localStorage:{getItem:()=>JSON.stringify({language})},
    document:{documentElement:{},body:node},MutationObserver:class{observe(){}}})
  return window
}
assert.equal(load('ko').translateEnglish,undefined)
assert.equal(load(undefined).english,false)
const t=load('en').translateEnglish
assert.equal(t('현지 취급품'),'Traded here')
assert.equal(t('이 장터는 수레에 실린 상품을 취급하지 않습니다.'),'This market does not trade the goods in your cart.')
for(const [korean,english] of [
  ['빨라도 4주차 완공','Completion in week 4 at the earliest'],
  ['자유 모드 시작 시대','Starting era for free play'],
  ['3시대','Era 3'],
  ['생산 방식 변경','Change method'],
  ['이 지역의 연구가 아직 완료되지 않았습니다.','Required local research is incomplete.'],
  ['다른 상회의 독점 특허입니다.','Blocked by another company’s patent.'],
  ['연구 완료','Research completed'],
  ['특허 독점','Exclusive patent'],
  ['특허권 매각','Patent sold'],
  ['새 시대 진입','New era begins'],
  ['재변경 대기 종료','Wait ends'],
  ['최대 수량','Use max'],
  ['기업 공시','Disclosures'],
  ['수량은 1부터 2,147,483,647 사이의 정수로 입력하세요.','Enter a whole number from 1 to 2,147,483,647.'],
  ['이번 주 매입분은 되팔 수 없습니다.','Purchases made this week cannot be resold yet.'],
  ['취소 조건 보기','Review refund'],
  ['재료 부족으로 이전 방식에 복귀할 때는 대기 기간이 면제될 수 있습니다.','Switching back because of a material shortage may waive the wait.'],
  ['새 생산 방식','New method'],
  ['현재 방식','Current method'],
  ['선택한 방식','Selected method'],
  ['생산 방식 변경 #12 · 2시대 · 전환 비용 40 골드 20 실버','Change production method #12 · Era 2 · Conversion cost 40 gold 20 silver'],
  ['연간 예상 이익 -10 골드 3 실버','Estimated annual profit -10 gold 3 silver'],
  ['Mill gear · 필요 26개 · 부족 17개','Mill gear · 26 units required · 17 units short'],
  ['157주차부터 다시 변경할 수 있습니다.','You can change the method again from week 157.'],
  ['27주차','Week 27'],
  ['시나리오 진행 상태가 저장 당시와 달라 불러올 수 없습니다. 파일은 그대로입니다.','This chapter no longer matches the saved state. Your save is unchanged.'],
  ['우편환 확인','Confirm money order'],
  ['우편환 처리 결과','Money order result'],
  ['우편환 처리 결과를 장부에 기록했습니다.','The money order result is in the ledger.'],
  ['은행 주문 처리 결과','Bank order result'],
  ['목적지를 고르면 운임이 보입니다.','Pick a stop to see fares.'],
  ['현금 1,511 코인','Cash 1,511'],
  ['현금 15 골드 11 실버','Cash 15 gold 11 silver'],
  ['현금 500골드 0실버','Cash 500 gold 0 silver'],
  ['이 대륙의 소지금과 인출 가능 예금 —','Available on this continent (cash and free deposits) —'],
  ['현재 현금 부족분 —','Cash shortfall today —'],
  ['마감 시 필요액 5 골드 1 실버 · 부족분 미포함','Due at closing 5 gold 1 silver · Shortfall not included'],
  ['예상 잔액 0골드 30실버','Leaves 0 gold 30 silver'],
  ['현지 매입 수요 · 1 gold 76 silver × 1개','Local buyers · 1 unit at 1 gold 76 silver'],
  ['순이익 -50 골드 30 실버','Net profit -50 gold 30 silver'],
  ['Cheese 1개를 사서 0 silver','Bought Cheese ×1: 0 silver'],
  ['Cheese 2개를 사서 -1 gold 5 silver','Bought Cheese ×2: -1 gold 5 silver'],
  ['현지 매입 수요 · 176코인 × 7개','Local buyers · 7 units at 176 coins'],
  ['현지 매입 수요 · 176코인 × 1개','Local buyers · 1 unit at 176 coins'],
  ['Cheese · 하급','Cheese · Low'],
  ['첫 구간 · Ashford → Thornhold · 2주','First leg · Ashford → Thornhold · 2 weeks'],
  ['28주차 말 도착 · 29주차부터 행동','Arrive as week 28 ends · Act in week 29'],
  ['아우렐리아 지불 합계','Total in Aurelia'],
  ['아우렐리아 지방 1 · 기업 #154','Aurelia Region 1 · Company #154'],
  ['보레알리스 지방 2','Borealis Region 2'],
  ['Aurelia 1,001 코인','Aurelia 1,001 coins'],
  ['#12 Cheese · 하급 3개 매입 취소','Cancel #12 Cheese · Low ×3'],
  ['\n  다음 8 · 남은 전체 8 코인 ','\n  Next 8 · left to pay 8 coins '],
  ['28주차','Week 28'],
  ['마감','Closed'],
  ['기한 부족 · 지금 수락하면 빨라도 31주차에 납품합니다. 보증금을 잃을 수 있습니다.','Too late · if you accept now, you deliver in week 31 at the earliest. You may lose your security deposit.'],
  ['Cheese · 하급 1개 계약 · 보증금 14','Cheese · Low ×1 contracted · security deposit 14'],
  ['보유 시설 3','Owned 3'],
  ['직접 관리 · 의뢰 허용 · 창고 1종','Run by you · Requests on · Warehouse: 1 kind'],
  ['시설 매입 #12 · 교역 · 6,841 코인','Buy business #12 · Trade · 6,841 coins'],
  ['창고 입출고 #12 · 입고 Cheese · 하급 · 요청 3개 · 실제 1개','Move cargo #12 · Stored Cheese · Low · 3 units requested · 1 unit moved'],
  ['운영 자금 #12 · 인출 50 코인','Business cash #12 · took out 50 coins'],
  ['광업권 구매·갱신 #4 · 취득 · 수수료 0 실버 · 79주차까지 유효','Buy or renew mining right #4 · purchase · fee 0 silver · valid up to week 79'],
  ['광업권 구매·갱신 #4 · 신규 · 수수료 90 코인 · 79주차까지 유효','Buy or renew mining right #4 · new · Fee 90 coins · valid up to week 79'],
  ['입금 · 현금 500','Deposit · Cash 500'],
  ['시설 #3 · 주당 12 · 보유 3주','Business #3 · 12 a share · 3 shares held'],
  ['국립은행 #0 · Aurelia · 주당 12 · 연체 2주','National bank #0 · Aurelia · 12 a week · 2 weeks late'],
  ['현금 5 · 예금 6 · 대출 잔액 90 · 주당 3 · 납부 예정액 3 · 연체 0주 · 이자가 포함된 금액을 52주 동안 갚습니다. 담보와 은행 사정에 따라 제한됩니다.',
    "Cash 5 · On deposit 6 · Loan left 90 · 3 a week · 3 due next · 0 weeks late · You repay it with interest over 52 weeks. Collateral and the bank's cash set the limit."],
  ['정기예금 가입 · 6주 · 공시 연 2.35%','Open term deposit · 6 weeks · advertised 2.35% a year'],
  ['Guild 2 · 찾기 · Cheese · 하급 7개','Guild 2 · take out · Cheese · Low ×7'],
  ['현지 매입 수요 · 176코인 × 7개 / 150코인 × 3개','Local buyers · 7 units at 176 coins / 3 units at 150 coins'],
  ['금액은 코인','금액은 코인'],
  ['1년 12월','Year 1, month 12'],
  ['체결 1건','1 trade'],
  ['Melfaval 시세 · 지역 비교를 다시 누르면 모든 마을이 표시됩니다.','Prices in Melfaval · press Compare towns again to show every town.'],
  ['Delivery complete. You received 90 coins. +90코인','Delivery complete. You received 90 coins. +90 coins'],
  ['제2장 · 22주','Chapter 2 · 22 weeks'],
  ['인구 가중 모형 고용률(만분율)','Employment, weighted by population (per 10,000)'],
  ['목적지 #8 · 40 코인','Destination #8 · 40 coins'],
  ['2.0775 코인','2.0775 coins'],
  ['Aurelia 현금 9 → 12','Aurelia cash 9 → 12'],
  ['면허 대상 Cheese 추가','Goods needing a licence: add Cheese'],
  ['주간 정산 기준 펀드 좌수 4 → 2','Fund units after settlement 4 → 2'],
  ['Guild 2 · 갱신','Guild 2 · renewal'],
  ['광업권 21주차에 만료','Mining right expired in week 21'],
  ['수레 → 창고','Cart → Warehouse'],
  [' · ',' · '],
  ['모르는 문장','모르는 문장']
]) assert.equal(t(korean),english)
const untranslatedM3=[
  ['지불 합계 10 골드','Total paid 10 gold'],
  ['수령 합계 10 골드','Total received 10 gold'],
  ['우체국','Post office'],
  ['Aurelia 주당 50 골드 30 실버','Aurelia · 50 gold 30 silver a share'],
  ['매수','Buy'],
  ['추천','Recommended'],
  ['잔액 부족','Insufficient cash'],
  ['통행료 Aurelia 50 실버 / Borealia 2 골드','Tolls Aurelia 50 silver / Borealia 2 gold'],
  ['이번 주에는 이동하지 않습니다.','You stay put this week.'],
  ['도보 이동','Walk'],
  ['농지 · 광산','Farmland · Mine'],
  ['솔리스 27 · 아르젠 38','Solith 27 · Argen 38'],
  ['Aurelia 환산','In Aurelia currency'],
  ['공매도 대금 5 골드 · 진입 단가 2 골드 50 실버','Short sale proceeds 5 gold · Entry price 2 gold 50 silver'],
  ['추가 대차 한도 3 shares · 최대 3 shares','Additional borrowing limit 3 shares · Up to 3 shares'],
  ['증거금 5 골드 · 필요 증거금 6 골드 · 추가 납입 기준 4 골드','Margin 5 gold · Required margin 6 gold · Margin call level 4 gold'],
  ['증거금 추가 납입 필요 · 13주차 진행 시 강제 상환 기준 확인','Margin top-up required · Forced cover check when week 13 advances'],
  ['주문 전 · 시설 #0 · 보유 3주 · 주간 정산 전후','Before the order · Business #0 · 3 shares held · Weekly settlement'],
  ['단가 통화 · 지불 합계 · 주문 직후 예상 현금 · 환전 비용 포함','Quote currency · Total due · Projected cash after the order · Includes conversion costs'],
  ['이번 주 판매 한도 5 골드 · 판매 완료 2 골드 · 매수 가능 3 골드','Weekly sale limit 5 gold · Sold 2 gold · Available to buy 3 gold'],
  ['가격 5 골드 · 전량 매도 수수료 30 실버','Price 5 gold · Full sale fee 30 silver']
].flatMap(([source,expected])=>t(source)===expected?[]:[{source,expected,actual:t(source)}])
assert.deepEqual(untranslatedM3,[])
// Use the advertised amount as the player would, including the translated instruction.
const region=fs.readFileSync(__dirname+'/src/region.rs','utf8')
const disclosure=region.match(/"op":"SetDisclosure","title":"[^"]+","note":"([^"]+)"/)[1]
const hint=disclosure.match(/([\d ]+[가-힣]*)(?:을|를) 입력하면 해제합니다\.$/)[1].trim()
const reset=t(disclosure).match(/Enter (.+) to stop\.$/)[1]
const {parse,marked}=require('./money.js')
assert.equal(parse(hint,0),'0','the advertised Korean reset amount is accepted')
assert.equal(parse(reset,0),'0','the advertised English reset amount is accepted')
const hoardAmount='비축 5030 코인'
assert.doesNotMatch(t(hoardAmount),/^Hoard .+ coins?$/i,'hoard labels use the currency formatter')
assert.equal(t(marked(hoardAmount,false)),'Hoard 50 gold 30 silver')
const inputLabels=fs.readdirSync(__dirname+'/src').filter(file=>file.endsWith('.rs')).flatMap(file=>{
  const code=fs.readFileSync(__dirname+'/src/'+file,'utf8')
  return [...code.matchAll(/\{"key"\s*:\s*"\w+"\s*,\s*"label"\s*:\s*"([^"]+)"\s*,\s*"min"\s*:/g)]
    .map(([,label])=>[file,label])
})
assert(inputLabels.length>0,'the native action sources expose literal input labels')
const bank=fs.readFileSync(__dirname+'/src/bank.rs','utf8')
const bankFields=[
  ...bank.matchAll(/\badd\(\s*"[^"]+"\s*,\s*(?:"[^"]+"|&format!\("[^"]+"\))\s*,\s*"([^"]+)"/g),
  ...bank.matchAll(/"field"\s*:\s*"([^"]+)"/g)
]
assert(bankFields.length>0,'the bank order source exposes literal fields')
inputLabels.push(...bankFields.map(([,label])=>['src/bank.rs',label]))
for(const file of ['company.js','desk.js','journey.js']){
  const source=fs.readFileSync(__dirname+'/'+file,'utf8')
  const labels=[
    ...source.matchAll(/<label(?:\s+[^<>]*)?>(?:<input[^<>]*>)?\s*([가-힣][^<>{}\r\n]*)(?=<)/g),
    ...source.matchAll(/\b(?:select|amount)\('[^']+',\s*'([^']+)'\s*,/g)
  ]
  assert(labels.length>0,file+' exposes literal form labels')
  inputLabels.push(...labels.map(([,label])=>[file,label.trim()]))
}
for(const [file,label] of inputLabels){
  const translated=t(label)
  assert.doesNotMatch(label,/코인/,file)
  assert.doesNotMatch(translated,/\bcoins?\b/i,file)
  assert.doesNotMatch(translated,/[가-힣]/,file)
}
// Every Korean text the engine side and the refusals can send has English.
const left=[]
for(const file of ['src/services.rs','src/bank.rs','src/counter.rs','src/invest.rs','src/equities.rs','src/community.rs','src/civic.rs','src/region.rs','src/orders.rs','src/business.rs','src/immediate.rs','src/session.rs','src/slot.rs','src/journey.rs','src/atlas.rs','src/insights.rs','src/story.rs','src/money.rs','adapter.js']){
  const code=fs.readFileSync(__dirname+'/'+file,'utf8').replace(/^\s*\/\/.*$/gm,'')
  for(const [,double,single] of code.matchAll(file.endsWith('.rs')?/"((?:[^"\\]|\\.)*)"/g:/"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'/g)){
    // counter.js puts the names of nations and continents in before the text is drawn.
    const text=(double??single).replace(/\{[^}]*\}/g,'7').replace(/(대륙|국가) 7/g,'Aurelia').trim()
    // The counter formats the old coin marker on money labels before translation.
    const translated=t(file==='src/money.rs'?marked(text,false):text)
    if(/[가-힣]/.test(text) && /[가-힣]/.test(translated)) left.push(file+': '+translated)
  }
}
assert.deepEqual(left,[])
// Scan complete HTML text nodes, translated attributes, and literal UI labels.
// Concatenations and templates with branching values require rendered cases.
const translationSources=new Set(['english.js','locals.js','world-people.js','people-en.js'])
const ui=fs.readdirSync(__dirname).filter(file=>file.endsWith('.js')&&file!=='adapter.js'&&!translationSources.has(file))
const literalLabels=[
  />([^<>`\r\n]+)</g,
  /(?:placeholder|aria-label|title|alt)="([^"]+)"/g,
  /(?:button\('[^']+',\s*|(?:notice|confirmAction|Error)\()'([^']+)'(?=\s*[,)]|\s*\?)/g,
  /'<\w+(?: [^>']*)?>([^<>'\r\n]+)'(?!\s*\+)/g
]
for(const file of ui){
  const code=fs.readFileSync(__dirname+'/'+file,'utf8').replace(/^\s*\/\/.*$/gm,'')
  const rendered=literalLabels.flatMap(pattern=>Array.from(code.matchAll(pattern),([,text])=>text))
  for(const raw of new Set(rendered)){
    const text=raw.replace(/\$\{icon\('[^']*'\)\}/g,'')
      .replace(/\$\{(?:money|number|cash)\([^{}]*\)\}/g,'7')
      .replace(/\$\{rate\([^{}]*\)\}/g,'7%')
      .replace(/\s+/g,' ').trim()
    if(/[가-힣]/.test(text)&&!/[\$'"`<>]/.test(text)&&/[가-힣]/.test(t(text)))left.push(file+': '+text)
  }
}
assert.deepEqual(left,[])
// Everyone has an English name, job and lines, and what a record shows is English too.
const people=load('en'), native=load('ko')
for(const window of [people,native]) for(const file of ['world-people.js','locals.js','people-en.js'])
  vm.runInNewContext(fs.readFileSync(__dirname+'/'+file,'utf8'),{window})
const all=[...people.worldPeople,...people.localPeople]
const source=[...native.worldPeople,...native.localPeople]
assert.equal(all.length,331)
for(const [i,p] of all.entries()){
  for(const key of ['name','job','first','second','scene','reunion']) assert(!!p[key]===!!source[i][key]&&!/[가-힣]/.test(p[key]??''),p.id+' '+key)
  // Only a record shows its hint and condition; this skips the people encounterType in desk.js never treats as one.
  if(p.role!=='채용'&&p.role!=='지역 대표'&&!p.second&&!['089','101','103','106','108'].includes(p.id)) for(const key of ['hint','condition']) if(p[key]) assert(!/[가-힣]/.test(t(p[key])),p.id+': '+t(p[key]))
}
assert.equal(native.worldPeople[0].name,'오틸라')
console.log('English layer: PASS')

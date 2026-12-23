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
for(const [korean,english] of [
  ['27주차','Week 27'],
  ['현금 1,511 코인','Cash 1,511 coins'],
  ['현지 매입 수요 · 176코인 × 7개','Local buyers · 7 units at 176 coins'],
  ['현지 매입 수요 · 176코인 × 1개','Local buyers · 1 unit at 176 coins'],
  ['Cheese · 하급','Cheese · Low'],
  ['첫 구간 · Ashford → Thornhold · 2주','First leg · Ashford → Thornhold · 2 weeks'],
  ['아우렐리아 지불 합계','Total in Aurelia'],
  ['Aurelia 1,001 코인','Aurelia 1,001 coins'],
  ['#12 Cheese · 하급 3개 매입 취소','Cancel #12 Cheese · Low ×3'],
  ['\n  다음 8 · 남은 전체 8 코인 ','\n  Next 8 · total 8 coins '],
  ['28주차','Week 28'],
  ['마감','Closed'],
  ['기한 부족 · 지금 수락하면 빨라도 31주차에 납품합니다. 보증금을 잃을 수 있습니다.','Too late · if you accept now, you deliver in week 31 at the earliest. You may lose your bond.'],
  ['Cheese · 하급 1개 계약 · 보증금 14','Cheese · Low ×1 contracted · bond 14'],
  ['보유 시설 3','Owned 3'],
  ['직접 관리 · 의뢰 허용 · 창고 1종','Run by you · Requests on · Warehouse: 1 kind'],
  ['시설 매입 #12 · 교역 · 6,841 코인','Buy business #12 · Trade · 6,841 coins'],
  ['창고 입출고 #12 · 입고 Cheese · 하급 · 요청 3개 · 실제 1개','Move cargo #12 · Stored Cheese · Low · 3 units asked · 1 unit moved'],
  ['운영 자금 #12 · 인출 50 코인','Business cash #12 · took out 50 coins'],
  ['광업권 구매·갱신 #4 · 신규 · 수수료 90 코인 · 79주차까지 유효','Buy or renew mining right #4 · new · Fee 90 coins · valid through week 79'],
  ['입금 · 현금 500','Deposit · Cash 500'],
  ['시설 #3 · 주당 12 · 보유 3주','Business #3 · 12 a share · 3 shares held'],
  ['국립은행 #0 · Aurelia · 주당 12 · 연체 2주','National bank #0 · Aurelia · 12 a week · 2 weeks late'],
  ['현금 5 · 예금 6 · 대출 잔액 90 · 주당 3 · 납부 예정액 3 · 연체 0주 · 이자가 포함된 금액을 52주 동안 갚습니다. 담보와 은행 사정에 따라 제한됩니다.',
    "Cash 5 · On deposit 6 · Loan left 90 · 3 a week · 3 due next · 0 weeks late · You repay it with interest over 52 weeks. Collateral and the bank's cash set the limit."],
  ['정기예금 가입 · 6주 · 공시 연 2.35%','Open term deposit · 6 weeks · advertised 2.35% a year'],
  ['Guild 2 · 찾기 · Cheese · 하급 7개','Guild 2 · take out · Cheese · Low ×7'],
  ['현지 매입 수요 · 176코인 × 7개 / 150코인 × 3개','Local buyers · 7 units at 176 coins / 3 units at 150 coins'],
  ['품목 면허와 교역 면허는 용도가 달라요. 확인하세요.','품목 면허와 교역 면허는 용도가 달라요. 확인하세요.'],
  ['금액은 코인','금액은 코인'],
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
// Every Korean text the engine side and the refusals can send has English.
const left=[]
for(const file of ['src/services.rs','src/bank.rs','src/counter.rs','src/invest.rs','src/region.rs','src/orders.rs','src/business.rs','src/immediate.rs','adapter.js']){
  const code=fs.readFileSync(__dirname+'/'+file,'utf8').replace(/^\s*\/\/.*$/gm,'')
  for(const [,double,single] of code.matchAll(file.endsWith('.rs')?/"((?:[^"\\]|\\.)*)"/g:/"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'/g)){
    // counter.js puts the names of nations and continents in before the text is drawn.
    const text=(double??single).replace(/\{[^}]*\}/g,'7').replace(/(대륙|국가) 7/g,'Aurelia').trim()
    if(/[가-힣]/.test(text) && /[가-힣]/.test(t(text))) left.push(file+': '+t(text))
  }
}
assert.deepEqual(left,[])
console.log('English layer: PASS')

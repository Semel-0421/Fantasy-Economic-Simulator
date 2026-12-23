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
  ['입금 · 현금 500','입금 · 현금 500'],
  ['Guild 2 · 갱신','Guild 2 · renewal'],
  ['광업권 21주차에 만료','Mining right expired in week 21'],
  ['수레 → 창고','Cart → Warehouse'],
  [' · ',' · '],
  ['모르는 문장','모르는 문장']
]) assert.equal(t(korean),english)
console.log('English layer: PASS')

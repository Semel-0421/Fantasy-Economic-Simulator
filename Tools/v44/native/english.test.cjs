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
  [' · ',' · '],
  ['모르는 문장','모르는 문장']
]) assert.equal(t(korean),english)
console.log('English layer: PASS')

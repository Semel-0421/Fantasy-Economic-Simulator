const {test}=require('node:test')
const assert=require('node:assert/strict')
const fs=require('node:fs'), vm=require('node:vm')
const {buildSync}=require('esbuild')
const window={}
const script=buildSync({stdin:{contents:`
  import {scenarioKo} from './scenario/ko'
  import {createScenarioTranslator} from './scenario-translator'
  import {normalizeScenarioMoneyText} from './scenario-money-text'
  window.translate43=createScenarioTranslator(scenarioKo)
  window.normalizeScenarioMoneyText=normalizeScenarioMoneyText
`,resolveDir:__dirname+'/locale/i18n',loader:'ts'},
  bundle:true,write:false,platform:'browser'}).outputFiles[0].text
vm.runInNewContext(script,{window})
const {translate43:translate,normalizeScenarioMoneyText}=window

test('delivery objectives follow the scenario destination',()=>{
  for(const city of ['k0n0r0c0','k0n0r1c4']){
    assert.equal(translate('Deliver the {hand_tools} order to '+city+'.'),city+'에 {hand_tools} 주문을 납품하세요.')
  }
})

test('translates legacy and current contract amounts',()=>{
  for(const [reward,paid] of [['5030 coins','0 coins'],['50 gold 30 silver','0 silver']]){
    const text=translate('Delivery complete. Promised '+reward+'; you received '+paid+'.')
    assert.match(text,/50 \uace8\ub4dc 30 \uc2e4\ubc84/)
    assert.match(text,/0 \uc2e4\ubc84/)
  }
  const offer=translate('Deliver 6 crates of {hand_tools} to k0n0r1c4 by week 16. Promised reward: 1,600 gold. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.')
  assert.match(offer,/1,600 \uace8\ub4dc/)
  assert.match(offer,/\{hand_tools\}/)
})

test('recognizes both generations of authored gold amounts',()=>{
  for(const [oldText,newText] of [
    ['Earn 1,000 coins of net profit.','Earn 1,000 gold of net profit.'],
    ['The workshop pays 10 coins for each share you hold.','The workshop pays 10 gold for each share you hold.'],
    ['Earn your first coin of net profit.','Earn your first gold of net profit.']
  ]){
    assert.equal(translate(oldText),translate(newText))
    assert.match(translate(newText),/\uace8\ub4dc/)
  }
})

test('translates the exact joined Chapter 2 introduction and rumour',()=>{
  assert.match(translate('The workshop pays 10 gold for each share you hold.'),/보유한 공방 주식 1주당 10 골드/)
  const intro="Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group can buy back only a few shares. Local households may buy more, as far as their savings go. Your final wealth includes coins, deposits, shares at market price and bonds at face value."
  const rumour='The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell what you can this week at the current price: the group and local households may not have the coins for every share. What you keep is at risk.'
  const presentedIntro=normalize(intro)
  const presentedRumour=normalize(rumour)
  assert.equal(presentedIntro,intro.replace('includes coins','includes cash'))
  assert.equal(presentedRumour,rumour.replace('have the coins','have the cash'))
  assert.match(translate(presentedIntro),/10,000 골드.*공방을 소유한 회사.*현지 가계.*저축/)
  assert.match(translate(presentedRumour),/공방과 현지 가계.*남은 주식.*위험/)
})

const {format}=require('./money.js')
const normalize=text=>normalizeScenarioMoneyText(text,silver=>format(silver,true))

test('every authored chapter message has Korean text and keeps its place references',()=>{
  const folder=__dirname+'/../../../data/scenarios'
  const unlocalized=[]
  const chapters=fs.readdirSync(folder).filter(file=>/^s[123]_.*\.ron$/.test(file))
  assert.equal(chapters.length,3)
  for(const name of chapters){
    const script=fs.readFileSync(folder+'/'+name,'utf8').replace(/^\s*\/\/.*$/gm,'')
    const messages=[...script.matchAll(/\b(?:(?:intro|text):\s*|Dialog\(\s*)("(?:\\.|[^"\\])*")/g)]
    assert(messages.length>=5,name+' has no chapter copy')
    for(const [,quoted] of messages){
      const text=normalize(JSON.parse(quoted))
      const ko=translate(text)
      assert.doesNotMatch(ko,/소규모 모임|\{solith_jewellery\} 상품은|주식을 한 주에 약/)
      if(!/[가-힣]/.test(ko)||/[a-z]{2}/i.test(ko.replace(/\{\w+\}/g,'')))unlocalized.push(text)
      const places=value=>[...new Set(value.match(/k\d+(?:n\d+)?(?:r\d+)?(?:c\d+)?(?:v\d+)?/g))]
      assert.deepEqual(places(ko).sort(),places(text).sort(),text)
      for(const id of places(ko))assert.doesNotMatch(ko,new RegExp(id+'(?:[과와을를은는이가]|으?로)'),text)
    }
  }
  assert.deepEqual(unlocalized,[])
})

test('updates legacy English display without touching raw snapshot fields',()=>{
  const raw={
    intro:'Earn 1,000 coins of net profit.',
    contracts:[{text:'Deliver 6 crates of {hand_tools} to k0n0r1c4 by week 16. Promised reward: 160000 coins. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.'}],
    events:[{text:'Delivery complete. Promised 5030 coins; you received 0 coins.'}]
  }
  const before=JSON.stringify(raw)
  assert.equal(normalize(raw.intro),'Earn 1,000 gold of net profit.')
  assert.equal(normalize(raw.contracts[0].text),raw.contracts[0].text.replace('160000 coins','1,600 gold'))
  assert.equal(normalize(raw.events[0].text),'Delivery complete. Promised 50 gold 30 silver; you received 0 silver.')
  assert.equal(JSON.stringify(raw),before)
})

test('preserves current English and unrelated notifications verbatim',()=>{
  for(const text of [
    'Earn 1,000 gold of net profit.',
    'Delivery complete. Promised 50 gold 30 silver; you received 0 silver.',
    'Delivery complete. Promised 5030 coins; you received 0 coins. Extra text.',
    'Not enough coins.',
    'Someone found 500 coins.'
  ]) assert.equal(normalize(text),text)
})

test('final accounts keep the contract result in view and the full record available',()=>{
  const options={translate43:translate,normalizeScenarioMoneyText,v44Money:{format},
    names43:{placeName:id=>id,goodName:id=>id}}
  const create=vm.runInNewContext(fs.readFileSync(require.resolve('./story.js'),'utf8')+'\ncreateStory',{window:options})
  const stage={}
  const report={id:1,ended:true,intro:'Earn 1,000 gold of net profit.',objectives:[],
    contracts:[{deadline_week:16,delivered:true,text:'Make a profit on your first sale.'}],
    events:[{text:'Delivery complete. Promised 100 gold; you received 99 gold.'}],
    statement:{weeks:20,net_profit:10,costs:{}}}
  create({stage,button:()=>'',byId:()=>({focus(){}}),safe:String}).render({story:report})
  assert.match(stage.innerHTML,/<details><summary>납품 계약 · 16주 마감 · 납품 완료<\/summary>/)
  assert.match(stage.innerHTML,/<\/dl>\s*<details><summary>상단 소식 · 여정의 시작<\/summary>/)
  assert.match(stage.innerHTML,/실제 수령액은 99 골드/)
  assert.match(stage.innerHTML,/<summary>순이익 계산법<\/summary>.*현금과 예금 \+ 주식과 채권 − 시작 자금.*현지 지갑.*모든 지갑과 예금.*시작 대륙.*거래소 시세.*액면가.*음수이면/s)
  assert.doesNotMatch(stage.innerHTML,/data-contract|[Rr]eward/)
})

test('renders normalized English in the Chapter desk without modifying the story',()=>{
  const window={english:true,normalizeScenarioMoneyText,v44Money:{format},
    names43:{placeName:id=>id,goodName:id=>id}}
  const createStory=vm.runInNewContext(fs.readFileSync(require.resolve('./story.js'),'utf8')+'\ncreateStory',{window})
  const stage={}
  const story={id:1,intro:'Earn 1,000 coins of net profit.',objectives:[],contracts:[],
    events:[{text:'Delivery complete. Promised 160000 coins; you received 160000 coins.',coins:'160000'}],
    statement:{weeks:1,net_profit:0}}
  const before=JSON.stringify(story)
  createStory({stage,button:()=>'',byId:()=>({focus(){}}),safe:text=>text}).render({story})
  assert.match(stage.innerHTML,/Earn 1,000 gold of net profit\./)
  assert.doesNotMatch(stage.innerHTML,/순이익 계산법/)
  assert.match(stage.innerHTML,/Promised 1,600 gold; you received 1,600 gold\. \+1,600 gold/)
  assert.equal(JSON.stringify(story),before)
})

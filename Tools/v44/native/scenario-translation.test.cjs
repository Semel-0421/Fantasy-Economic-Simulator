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
  const intro="Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group can buy back only a few shares. Local households may buy more, as far as their savings go. Your final wealth includes coins, deposits, shares at market price and bonds at face value."
  const rumour='The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell what you can this week at the current price: the group and local households may not have the coins for every share. What you keep is at risk.'
  const presentedIntro=normalize(intro)
  const presentedRumour=normalize(rumour)
  assert.equal(presentedIntro,intro.replace('includes coins','includes cash'))
  assert.equal(presentedRumour,rumour.replace('have the coins','have the cash'))
  assert.match(translate(presentedIntro),/10,000 골드.*현지 가계.*저축/)
  assert.match(translate(presentedRumour),/공방과 현지 가계.*남은 주식.*위험/)
})

const {format}=require('./money.js')
const normalize=text=>normalizeScenarioMoneyText(text,silver=>format(silver,true))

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
  assert.match(stage.innerHTML,/Promised 1,600 gold; you received 1,600 gold\. \+1,600 gold/)
  assert.equal(JSON.stringify(story),before)
})

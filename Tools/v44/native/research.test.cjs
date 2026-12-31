const assert=require('node:assert/strict')
const path=require('node:path')
const {chromium}=require('playwright-core')

async function test(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  try{
    const page=await browser.newPage({offline:true})
    page.on('pageerror',error=>{throw error})
    await page.setContent('<div id="desk"><div id="stage" data-view="research" style="height:600px;box-sizing:border-box"></div></div>')
    await page.addStyleTag({path:path.join(__dirname,'desk.css')})
    await page.addStyleTag({path:path.join(__dirname,'research.css')})
    await page.addScriptTag({path:path.join(__dirname,'research.js')})
    await page.evaluate(()=>{
      window.v44Money={format:String}
      window.lab=createResearch({
        stage:document.getElementById('stage'),button:(id,text)=>`<button id="${id}">${text}</button>`,
        byId:id=>document.getElementById(id),safe:String,number:String,atlas:{area:()=>'',place:String}
      })
      const right={holder:{Group:7},kept:false,until:105}
      window.read={
        nation:0,country:'A',company:3,cash:'100',currency:0,turn:52,weeks:52,royalty:25,trades:['tools','wood'],
        techs:[{tech:0,era:2,trade:0,finished:10,points:'50',of:'50',worth_a_year:'100',before:[],givers:[],opens:[],right,
          workshops:[{id:1,place:'Oak',usable:true,local:true},{id:2,place:'Elm',usable:false,local:false},{id:3,place:'Ash',usable:false,local:true}]}],
        offers:[{...right,nation:0,country:'A',tech:0,cost:'80',free:false,affordable:true},
          {...right,nation:1,country:'B',tech:0,cost:'150',free:false,affordable:false}],
        houses:[{slot:0,level:1,aim:null,idle_since:51},{slot:1,level:1,aim:{Quality:0},years:1,paid_weeks:2,idle_since:0}],
        levels:[0,1].map(trade=>({trade,permille:25,best:100,limit:200})),
        nations:[{nation:0,country:'A',trade:0,permille:0},{nation:1,country:'B',trade:0,permille:31}]
      }
      lab.show(read)
      lab.render()
    })
    await page.selectOption('#researchAction','BuyUse')
    assert.match(await page.innerText('#researchChoices'),/본국.*상회 #7.*80/s)
    assert.match(await page.innerText('#researchOffer'),/Oak.*사용 가능.*Elm.*매입 시 적용.*Ash.*현지 독점/s)
    assert(await page.evaluate(()=>{
      const box=id=>document.getElementById(id).getBoundingClientRect()
      return box('researchAction').bottom<=box('researchRight').top &&
        box('researchRight').bottom<=box('researchOffer').top &&
        box('researchOffer').bottom<=box('previewBusiness').top
    }),'the licence terms must fit between the selectors and confirmation')
    assert.deepEqual(await page.evaluate(()=>lab.payload()),{kind:'BuyUse',nation:0,tech:0})
    const receipt=await page.evaluate(()=>lab.receipt({...lab.payload(),cost:'81',before:'100',balance:'19'}))
    assert.match(receipt,/본국.*매입비 81.*106주차 특허 만료.*2\.5%.*Elm.*매입 시 적용/s)
    await page.selectOption('#researchRight','1')
    assert.equal(await page.isDisabled('#previewBusiness'),true)
    assert.match(await page.innerText('#researchOffer'),/외국.*150.*자금 부족/s)
    await page.selectOption('#researchRight','0')
    assert.equal(await page.isDisabled('#previewBusiness'),false)
    assert.match(await page.innerText('.researchDesk li:first-child'),/52주차부터 대기.*1주 경과/)
    assert.doesNotMatch(await page.innerText('.researchDesk li:last-child'),/대기/)
    const rows=page.locator('.qualityLevels tbody tr')
    assert.match(await rows.first().innerText(),/2\.5%\s+0%/)
    await page.selectOption('#qualityNation','1')
    assert.match(await rows.first().innerText(),/2\.5%\s+3\.1%/)
    assert.match(await rows.last().innerText(),/2\.5%\s+—/)
    await page.evaluate(()=>{
      window.english=true
      read.houses[0].idle_since=52
      read.techs[0].licence=read.offers[0]
      read.techs[0].workshops[1].usable=true
      read.offers=[]
      lab.render()
    })
    await page.selectOption('#researchAction','BuyUse')
    assert.equal(await page.isDisabled('#previewBusiness'),true)
    assert.match(await page.innerText('#study'),/Licence.*Company #7.*Elm.*Licensed/s)
    assert.match(await page.innerText('.researchDesk li:first-child'),/Idle since week 53.*0 weeks/)
    assert.doesNotMatch(await page.innerText('#stage'),/[가-힣]|undefined|NaN/)
    await page.evaluate(()=>{
      read.techs[0].licence={country:'A',holder:null,until:null}
      read.nations=[]
      lab.render()
    })
    assert.match(await page.innerText('#study'),/Licence.*Patent expired/s)
    assert.equal(await page.locator('#qualityNation').count(),0)
    assert.match(await rows.first().innerText(),/2\.5%\s+—/)
  }finally{await browser.close()}
}
test().then(()=>console.log('Research PASS'))

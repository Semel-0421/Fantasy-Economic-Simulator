const assert = require('node:assert/strict')
const path = require('node:path')
const {chromium} = require('playwright-core')

async function check(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  try {
    const page=await browser.newPage({viewport:{width:1280,height:720},offline:true})
    await page.setContent('<div id="desk"><div class="routeChoices"><button aria-pressed="true"><strong>Route</strong></button></div>'+
      '<div class="goodsList"><button aria-pressed="true">Grain</button><button aria-pressed="false">Fruit</button></div></div>')
    for(const file of ['../base.css','desk.css','atlas7.css','story.css','preferences.css'])
      await page.addStyleTag({path:path.join(__dirname,file)})
    const buttons=page.locator('button')
    const colors=()=>buttons.evaluateAll(list=>list.map(el=>{
      const {backgroundColor:paper,color:ink,filter}=getComputedStyle(el)
      return {paper,ink,filter}
    }))
    const [route,goods]=await colors()
    await buttons.first().hover()
    const [hovered]=await colors()
    await buttons.last().hover()
    const [,selected,other]=await colors()
    assert.deepEqual(hovered,route,'Selected route must stay dark with readable text on hover')
    assert.deepEqual(selected,goods)
    assert.notEqual(selected.paper,other.paper,'Hover must not mark a second item as ordered')
    await page.keyboard.press('Tab')
    await page.keyboard.press('Tab')
    assert(await buttons.nth(1).evaluate(el=>el.matches(':focus-visible') && getComputedStyle(el).outlineStyle!=='none'))
    console.log('Selection, pointer and keyboard focus are distinct')
    const rooms=await page.evaluate(()=>{
      const stage=document.createElement('main')
      stage.id='stage'
      stage.dataset.view='services'
      document.getElementById('desk').append(stage)
      return ['guild','bank','land','auction','stocks','accounts','town','private'].map(department=>{
        stage.dataset.department=department
        if(department==='private')stage.innerHTML='<h2 class="postOffice"></h2>'
        return getComputedStyle(stage).backgroundImage
      })
    })
    for(const [i,name] of ['guild','finance','cart','auction','exchange','ledger','gate','post'].entries())
      assert(rooms[i].includes('scenes/'+name+'-pixel.png'),name+' missing behind the counter')
    console.log('Counters keep their own rooms with the full style cascade')
    // The sprite fills the centre, so backgroundColor alone cannot establish contrast.
    await page.evaluate(()=>{
      const stage=document.querySelector('#stage')
      stage.style.visibility='visible'
      stage.innerHTML='<div class="storyCards"><article><button class="btn">Start chapter 1</button></article></div>'
      stage.querySelector('button').focus()
    })
    const chapter=await page.locator('.storyCards .btn').evaluate(el=>{
      const style=getComputedStyle(el)
      return [style.borderImageSource,style.backgroundColor,style.color]
    })
    assert.deepEqual(chapter,['none','rgb(23, 89, 83)','rgb(255, 243, 204)'])
    console.log('Chapter focus keeps the parchment sprite off the dark button')
    const widths=await page.evaluate(()=>{
      const stage=document.querySelector('#stage')
      stage.dataset.view='map'
      stage.innerHTML='<div id="land" class="generated"><div id="chart"><button class="site"><span>Long river town in the mountains</span></button></div></div>'
      const button=stage.querySelector('button'),name=button.querySelector('span')
      const clipped=()=>name.scrollWidth>name.clientWidth+1
      const initial=clipped()
      button.setAttribute('aria-pressed','true')
      const selected=clipped()
      button.setAttribute('aria-pressed','false')
      button.focus()
      return [initial,selected,clipped()]
    })
    assert.deepEqual(widths,[true,false,false])
    assert.equal(await page.locator('#land').evaluate(el=>getComputedStyle(el).bottom),'0px',
      'The terrain should continue below the collapsed index beside the legend')
    console.log('Long map labels expand on selection and focus')
  } finally {await browser.close()}
}
check().catch(error=>{console.error(error);process.exitCode=1})

const assert = require('node:assert/strict')
const path = require('node:path')
const {chromium} = require('playwright-core')

async function check(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  try {
    const page=await browser.newPage({viewport:{width:1280,height:720},offline:true})
    await page.setContent('<div id="desk"><div class="routeChoices"><button aria-pressed="true"><strong>Route</strong></button></div>'+
      '<div class="goodsList"><button aria-pressed="true">Grain</button><button aria-pressed="false">Fruit</button></div></div>')
    for(const file of ['../base.css','desk.css','atlas7.css','preferences.css'])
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
      return ['guild','bank','land','stocks','accounts','town','private'].map(department=>{
        stage.dataset.department=department
        if(department==='private')stage.innerHTML='<h2 class="postOffice"></h2>'
        return getComputedStyle(stage).backgroundImage
      })
    })
    for(const [i,name] of ['guild','finance','cart','exchange','ledger','gate','post'].entries())
      assert(rooms[i].includes('scenes/'+name+'-pixel.png'),name+' missing behind the counter')
    console.log('Counters keep their own rooms with the full style cascade')
  } finally {await browser.close()}
}
check().catch(error=>{console.error(error);process.exitCode=1})

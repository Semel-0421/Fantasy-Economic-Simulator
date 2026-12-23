// Draws the request and company screens in English in every state and looks for Korean left over.
const assert=require('node:assert/strict'), fs=require('node:fs'), path=require('node:path')
const {chromium}=require('playwright-core')
async function test(){
  const browser=await chromium.launch(process.env.V44_CHROMIUM?{executablePath:process.env.V44_CHROMIUM}:{channel:'msedge'})
  try {
    for(const viewport of [{width:1280,height:720},{width:1920,height:1080}]){
      const page=await browser.newPage({viewport})
      const errors=[]
      page.on('pageerror',error=>errors.push(error.message))
      const shell=fs.readFileSync(path.join(__dirname,'../index.html'),'utf8')
      const body=shell.slice(shell.indexOf('<main>'),shell.indexOf('</main>')+7)
      await page.route('**/*',route=>route.fulfill({contentType:'text/html; charset=utf-8',body}))
      await page.addInitScript(()=>localStorage.setItem('v44-plan4-options','{"language":"en"}'))
      await page.goto('http://v44.test/')
      for(const [,file] of shell.matchAll(/href="([\w.-]+\.css)"/g)) await page.addStyleTag({path:path.join(__dirname,'..',file)})
      for(const file of ['desk.css','atlas7.css','story.css','insights.css','preferences.css']) await page.addStyleTag({path:path.join(__dirname,file)})
      for(const file of ['english.js','listing.js','company.js','journey.js']) await page.addScriptTag({path:path.join(__dirname,file)})
      await page.evaluate(()=>document.fonts.ready.then(()=>{}))
      const seen=await page.evaluate(async()=>{
        const main=document.querySelector('main')
        main.id='desk'
        document.documentElement.style.setProperty('--s',Math.min(innerWidth/1600,innerHeight/900))
        main.querySelector('footer').innerHTML='<button id="map"></button>'
        const stage=document.getElementById('stage'), byId=id=>document.getElementById(id)
        const number=x=>BigInt(x).toLocaleString('en'), safe=x=>x
        const button=(id,text,off)=>`<button class="btn" id="${id}"${off?' disabled':''}>${text}</button>`
        const label=()=>'Precision rune tools · 최상급'
        const atlas={place:x=>x,nodes:[]}
        const out={korean:{},cut:{},states:0}
        const look=async name=>{
          await new Promise(done=>setTimeout(done))
          out.states++
          const walk=document.createTreeWalker(stage,NodeFilter.SHOW_ELEMENT|NodeFilter.SHOW_TEXT)
          while(walk.nextNode()){
            const n=walk.currentNode
            const texts=n.nodeType===3?[n.data]:['placeholder','aria-label','title'].map(a=>n.getAttribute(a)??'')
            for(const t of texts) if(/[가-힣]/.test(t)) out.korean[t.trim()]=name
            if(n.nodeType===1 && /^(BUTTON|SELECT|SPAN|DD|DT)$/.test(n.tagName) && n.clientWidth && n.scrollWidth>n.clientWidth+1) out.cut[n.textContent.trim().slice(0,60)]=name
          }
        }
        // The same frame as confirmAction in desk.js.
        const say=async(name,title,html,action)=>{
          stage.innerHTML=`<dialog class="paper"><h2>${title}</h2>${html}<div class="pagination">${button('cancel','취소')}${button('go',action)}</div></dialog>`
          stage.firstChild.showModal()
          await look(name)
        }
        stage.dataset.view='board'
        const journey=createJourney({stage,atlas,button,icon:()=>'',label,number,byId})
        const nodes=[{id:0,name:'Melfaval'},{id:1,name:'Ashford'}]
        const v={node:0,week:27,balance:500,goods:[{good:1,holding:3}],atlas:{nodes,routes:[{from:0,to:1,turns:2}]},journey:{active:false}}
        const ask=(id,more)=>({id,good:1,city:'Ashford',node:1,open:4,reward:'139',deadline:40,turnsAway:2,minGrade:0,posterKind:1,...more})
        const requests=[ask(1),ask(2,{deadline:28,posterKind:0,minGrade:3}),ask(3,{deadline:27})]
        const lot={id:9,good:1,city:'Ashford',node:1,qty:'2',reward:'139',bond:'28',deadline:40}
        const board=async(name,more)=>{
          const state={...v,board:{requests,lot:null},...more}
          journey.reset();journey.board(state,'');await look(name)
          for(const row of [...stage.querySelectorAll('[data-request]')].map(x=>Number(x.dataset.request))){journey.select(row);journey.board(state,'');await look(name+' '+row)}
        }
        await board('requests')
        await board('no requests',{board:{requests:[],lot:null}})
        await board('on the road',{journey:{active:true}})
        for(const deadline of [40,27,26]) await board('contract '+deadline,{board:{requests,lot:{...lot,deadline}}})
        for(const action of ['계약 수락','그래도 수락']) await say('take','계약 조건',journey.contract({...v,board:{requests,lot:null}},{...lot,deadline:28})+'<p><b>수락하면 한 주가 진행되며 임의 취소할 수 없습니다.</b></p>',action)
        stage.innerHTML='<p>'+journey.summary(v,{action:'take',...lot})+'</p>';await look('taken')

        let isMine=()=>false
        stage.dataset.view='company'
        const firm=createCompany({stage,button,label,number,byId,safe,trips:{site:(_,id)=>nodes[id].name},isMine:key=>isMine(key)})
        const stock=[{good:1,qty:'3'}]
        const site=(id,more)=>({id,node:0,key:'Porridge kitchen',level:1,cash:'10',mode:0,requests:true,stock,...more})
        const holdings={company:null,companyCash:null,uses:['Mill'],cart:stock,facilities:[
          site(1,{owned:true}),site(2,{owned:true,mode:1,requests:false,node:1,stock:[]}),site(3,{claim:true}),site(4,{ask:'6841'})]}
        const tour=async(name,h)=>{
          const state={...v,holdings:h}
          for(const tab of ['overview','owned','offers','claims']){
            const rows=h.facilities.filter(f=>tab==='owned'?f.owned:tab==='claims'?f.claim:tab==='offers'&&f.ask)
            if(tab==='claims'&&!rows.length)continue
            for(const row of rows.length?rows:[null]){
              firm.reset(tab,row?.id);firm.render(state,'');await look(name+' '+tab)
              for(const kind of [...byId('operation')?.options??[]].map(o=>o.value)){
                byId('operation').value=kind;byId('operation').onchange({target:byId('operation')});await look(name+' '+kind)
                if(byId('direction')){byId('direction').value='out';byId('direction').onchange({target:byId('direction')});await look(name+' out')}
              }
            }
          }
        }
        await tour('trader',holdings)
        isMine=()=>true
        for(const rightThrough of [null,20,79]) await tour('mine '+rightThrough,{...holdings,company:1,companyCash:'5',headquarters:0,cart:[],uses:[],
          facilities:[site(1,{owned:true,rightThrough,stock:[]}),site(2,{claim:true,node:1})]})
        await tour('empty',{...holdings,company:1,companyCash:null,headquarters:0,facilities:[]})
        const done={before:'500',balance:'490',facility:12}
        for(const r of [{kind:'FoundCompany',focus:0,cost:'10',facility:null},{kind:'BuyFacility',axis:4,price:'6841'},{kind:'MoveFacilityCash',amount:'-50'},{kind:'MoveFacilityCash',amount:'50'},
          {kind:'SetFacilityControl',mode:1},{kind:'SetFacilityRequests',on:false},{kind:'BuyMiningRight',renewal:true,cost:'90',validThrough:79},{kind:'BuyMiningRight',cost:'90'},
          {kind:'RepurposeFacility',def_key:'Mill'},{kind:'ExpandFacility',cost:'90'},{kind:'MoveCargo',to_warehouse:true,name:'x',quantity:'3',moved:'1'},{kind:'MoveCargo',good:1,quantity:'3',closedLot:9}])
          for(const instant of [true,false]) await say(r.kind,'상회 업무 확인',firm.receipt({...done,...r},instant),instant?'즉시 이동':'확정 후 다음 주로')
        return out
      })
      assert.deepEqual(errors,[])
      assert(seen.states>60,'only '+seen.states+' states drawn')
      assert.deepEqual([seen.korean,seen.cut],[{},{}],viewport.width+' wide')
      await page.close()
    }
  } finally {await browser.close()}
}
test().then(()=>console.log('English screens: PASS'))

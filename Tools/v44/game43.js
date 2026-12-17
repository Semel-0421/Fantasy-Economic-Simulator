const stage=document.querySelector('#stage'),main=document.querySelector('main'),head=main.querySelector('header'),foot=main.querySelector('footer')
const S=window.S={pending:[],history:[],records:[],page:'start'}
const esc43=t=>String(t??'').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const pic=(name,cls='')=>'<img alt="" class="'+cls+'" src="'+(files['assets/'+(name.includes('/')?name:'ui/icons/'+name)+'.png']||files['assets/ui/icons/scroll.png'])+'">'
const good43=i=>{
 const [base,grade]=S.goods[i].key.split('@')
 return names43.goodName(base)+({low:' (하급)',mid:' (중급)',high:' (상급)',best:' (최상급)'}[grade]||'')
}
Object.assign(window,{stage,esc43,pic,good43})
const townName=i=>S.map.nodes[i]?.name||'위치 미확인'
const send=new Worker('engine43.js',{type:'module'})
const jobs=new Map()
let serial=0,busy=false,timer,popup='',previous=[],leaf=0,selected=0,saveData=null
const rpc=(op,arg)=>new Promise((resolve,reject)=>{const id=++serial;jobs.set(id,{resolve,reject});send.postMessage({id,op,arg})})
send.onmessage=({data:{id,value,error}})=>{const j=jobs.get(id);jobs.delete(id);error?j.reject(Error(error)):j.resolve(value)}
send.onerror=e=>{for(const j of jobs.values())j.reject(Error(e.message));jobs.clear();toast43('엔진 연결 오류 · '+e.message)}
const money=n=>n==null?'미공개':n.toLocaleString('ko-KR')+' G'
const explanation=t=>business44.translate(t)||({'Not enough collateral.':'담보가 부족합니다.','No one is buying this week.':'이번 주에는 매수자가 없습니다.','You do not hold that much.':'보유 액면액이 부족합니다.','Not enough cash.':'현금이 부족합니다.','The account does not hold that much.':'예금 잔액이 부족합니다.','No funded buyer is bidding for this good here.':'지금 이 상품을 살 매수자가 없습니다.','Cannot trade while travelling.':'도착 후 거래할 수 있습니다.','There is no bank branch here.':'현지에 은행이 없습니다.',"Selling this good here needs this nation's license.":'현지 판매 면허가 필요합니다.'}[t]||t)
function toast43(t){const box=document.querySelector('#toast');box.textContent=explanation(t);clearTimeout(timer);timer=setTimeout(()=>box.textContent='',4300)}
async function run43(msg,fn){
 if(busy)return false
 busy=true
 const wait=document.querySelector('#wait43')
 wait.textContent=msg;wait.hidden=false;stage.inert=head.inert=foot.inert=true
 try{return await fn()}catch(e){toast43(e.message);console.error(e.message);return false}
 finally{busy=false;stage.inert=head.inert=foot.inert=false;wait.hidden=true}
}
async function preview43(cmd){const v=await rpc('preview',cmd);if(v.error)v.error=explanation(v.error);return v}
async function queue43(command,label){
 return run43('주문 확인 중',async()=>{
  if(S.results)throw Error('종료된 시나리오입니다.')
  await rpc('queue',command)
  S.pending.push({command,label})
  bar43();toast43('접수 · '+label+' · 다음 주 처리')
  return true
 })
}
const store43=async(value)=>{
 const db=await new Promise((resolve,reject)=>{const r=indexedDB.open('fes-live44',1);r.onupgradeneeded=()=>r.result.createObjectStore('saves');r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error)})
 return new Promise((resolve,reject)=>{
  const tx=db.transaction('saves',value?'readwrite':'readonly'),os=tx.objectStore('saves')
  const req=value?os.put(value,'manual'):os.get('manual')
  tx.oncomplete=()=>{db.close();resolve(req.result)}
  tx.onabort=()=>{db.close();reject(tx.error)}
 })
}
async function save43(){
 if(S.scenario||S.pending.length)return toast43('자유 모드에서 주문 정산 후 저장하세요.')
 if(saveData&&!confirm('기존 V44 저장 기록을 교체할까요?'))return
 await run43('장부 저장 중',async()=>{
 const bytes=await rpc('save'),value={bytes,turn:S.turn,history:S.history,records:S.records,seed:S.seed}
 await store43(value);saveData=value;toast43('저장 완료 · '+date43());bar43()
 })
}
const storyText=t=>translate43(t).replace(/\{(\w+)\}/g,(_,id)=>names43.goodName(id)).replace(/k\d+(?:n\d+)?(?:r\d+)?(?:c\d+)?(?:v\d+)?/g,id=>names43.placeName(id))
function date43(){return S.scenario?(Math.min(S.scenario.weeks,S.turn-S.week0+1))+'주 / '+S.scenario.weeks+'주':(1+Math.floor(S.turn/52))+'년차 '+(S.turn%52+1)+'주'}
function sync43(data){
 Object.assign(S,data)
 const h=S.history
 if(h.at(-1)?.turn!==S.turn)h.push({turn:S.turn,exchange:S.exchange})
 if(h.length>53)h.shift()
 if(S.records[0]?.turn!==S.turn)S.records.unshift({turn:S.turn,date:date43(),node:S.purse.node,coins:S.purse.coins,local:S.purse.local_continent,load:S.cargo.cart.reduce((a,b)=>a+b[1],0),events:data.events||[],orders:S.pending.map(x=>x.label)})
 S.pending=[]
}
async function begin43(id,load=false){
 if(!load&&S.purse&&!confirm('진행 중인 게임을 떠나 새로 시작할까요?'))return
 await run43('교역의 계절 · 세계 경제와 시장을 준비하는 중입니다',async()=>{
  const seed=load?saveData.seed:crypto.getRandomValues(new Uint32Array(1))[0]
  const data=await rpc('start',{seed,id,bytes:load?saveData.bytes:null})
  for(const node of data.map.nodes){
   node.name=/^k\d+/.test(node.key)?names43.placeName(node.key):node.name.replace('Aurelia','아우렐리아').replace('Borealis','보레알리스').replace(' City ',' 도시 ').replace(' Village ',' 마을 ').replace(' Hamlet ',' 촌락 ').replace(' Kingdom',' 왕국')
  }
  S.seed=seed;S.pending=[];S.records=load?saveData.records.slice():[];S.history=load?saveData.history.slice():[]
  sync43(data);S.page=id?'goals':'town';previous=[];popup='';leaf=selected=0;render43()
 })
}
async function next43(){
 if(!S.purse||S.results||busy)return
 await run43('다음 주 · 주문과 시장 정산 중',async()=>{
  const old=S.purse,orders=S.pending.length
  const before=S.records[0]
  const data=await rpc('next')
  if(old.travel_destination<0&&data.purse.travel_destination>=0)before.departure=true
  sync43(data)
  const rejected=data.events.filter(e=>e.CommandRejected)
  const arrived=old.travel_destination>=0&&S.purse.travel_destination<0
  let arrival=''
  if(arrived){
   const origin=S.records.slice(1).find(r=>r.departure)
   arrival=townName(S.purse.node)+' 도착'
   if(origin){
    const delta=S.records[0].coins[origin.local]-origin.coins[origin.local]
    arrival+=' · 출발지 현금 '+(delta>0?'+':'')+money(delta)+' · 화물 '+origin.load+' → '+S.records[0].load+'개'
   }
  }
  const fills=data.events.flatMap(e=>e.GoodsTraded?[e.GoodsTraded]:[])
  for(const d of data.dialogs)alert(storyText(d.text)+(d.coins>0?' +'+money(d.coins):''))
  if(S.results){previous=[];S.page='goals'}
  else if(arrived){previous=[];S.page='town'}
  else if(S.purse.travel_destination>=0)S.page='gate'
  if(S.page==='ledger'||S.page==='guild')leaf=selected=0
  if(['news','reports','stats'].includes(S.page))await query43()
  popup='';render43()
  toast43(rejected.length?'거절 · '+explanation(rejected[0].CommandRejected.reason):arrived?arrival:fills.length?'체결 · '+fills.map(x=>good43(x.good)+' '+x.filled+'개').join(' · '):orders?'주문 처리 결과 · 장부에서 확인':date43())
 })
}
function btn43(text,action,icon='',off=false){return '<button class="btn" onclick="'+action+'" '+(off?'disabled':'')+'>'+(icon?pic(icon):'')+esc43(text)+'</button>'}
function link43(page,label,icon,off=false){return btn43(label,"go43('"+page+"')",icon,off)}
const titles={work:'회사와 사업',start:'교역의 계절',map:'월드맵',town:'도시와 마을',gate:'여행 계획',shop:'잡화 상점',bank:'금융과 면허',cargo:'마차 화물',guild:'상인 길드',ledger:'거래 장부',news:'신문',stats:'정부 지표',reports:'기업 공시',goals:'상행 목표',menu:'상단 관리',orders:'접수한 주문'}
const groups={여행:[['map','compass'],['town','home'],['gate','flag']],교역:[['shop','market'],['cargo','cart'],['guild','scroll']],경영:[['bank','bank'],['orders','receipt'],['ledger','ledger'],['work','market'],['crew','lock','인재 고용']], '소식·목표':[['news','mail'],['stats','chart'],['reports','ledger'],['goals','flag'],['rank','lock','세계 순위']]}
function bar43(){
 if(S.page==='start'){head.innerHTML='<b>'+pic('ui/decor/merchant-seal')+' 나루 상단</b><span>교역의 계절</span>';foot.innerHTML='<span>V44　·　실제 엔진 연결판</span>';return}
 const p=S.purse
 head.innerHTML=btn43('이전','back43()','back')+'<b>'+titles[S.page]+'</b><span class="place43">'+pic('pin')+esc43(townName(p.node))+'</span><span style="margin-left:auto">'+pic('calendar')+date43()+'</span><strong class="gold">'+pic('coin')+money(p.coins[p.local_continent])+'</strong><span>'+pic('cart')+S.records[0].load+'개</span>'+btn43('다음 주','next43()','next',!!S.results)+link43('menu','메뉴','menu')
 foot.innerHTML=link43('ledger','장부','ledger')+Object.keys(groups).map((g,i)=>'<button class="category '+(groups[g].some(([pg])=>pg===S.page)?'on':'')+'" aria-expanded="'+(popup===g)+'" onclick="group43('+i+')">'+pic(['compass','market','bank','mail'][i])+g+' <i></i></button>').join('')+link43('orders','접수 '+S.pending.length+'건','receipt')
 if(popup)foot.insertAdjacentHTML('beforeend','<div class="group43 paper" style="left:'+(180+Object.keys(groups).indexOf(popup)*290)+'px">'+groups[popup].map(([id,icon,t])=>link43(id,t||titles[id],icon,!!t||(id==='goals'&&!S.scenario))).join('')+'</div>')
}
function group43(i){const k=Object.keys(groups)[i];popup=popup===k?'':k;bar43();foot.querySelector('.group43 button:enabled')?.focus()}
function back43(){
 if(busy)return
 if(popup){const i=Object.keys(groups).indexOf(popup);popup='';bar43();foot.querySelectorAll('.category')[i]?.focus();return}
 if(!S.purse)return
 if(S.results&&!previous.length)return go43('goals')
 const last=previous.pop()
 S.page=last?.page||'town';leaf=last?.leaf||0;selected=last?.selected||0
 if(['news','reports','stats'].includes(S.page))return run43('공개 자료 확인 중',async()=>{await query43();render43()})
 render43()
 if(last?.focus!=null)stage.querySelectorAll('button')[last.focus]?.focus()
}
function go43(page){
 if(!titles[page]||busy||S.results&&!['goals','ledger','menu'].includes(page))return
 if(page!==S.page)previous.push({page:S.page,leaf,selected,focus:[...stage.querySelectorAll('button')].indexOf(document.activeElement)})
 S.page=page;selected=leaf=0;popup=''
 if(['news','reports','stats'].includes(page))return run43('공개 자료 확인 중',async()=>{await query43();render43()})
 render43()
}
async function query43(){
 const key={news:'newspapers',reports:'companyFilings',stats:'statement'}[S.page]
 try{S.extra=await rpc('view',key)}catch(e){S.extra=null;toast43('현재 엔진에서 제공되지 않는 자료입니다.')}
}
function sheet43(a,b,c='',d=''){return '<div class="paper book tour fol43"><section>'+a+'<div class="bottom">'+c+'</div></section><section>'+b+'<div class="bottom">'+d+'</div></section></div>'}
function row43(a,b){return '<div class="detail"><span>'+esc43(a)+'</span><b>'+esc43(b??'미공개')+'</b></div>'}
function open43(i){selected=leaf=i;render43();document.querySelector('.fol43 .entry[aria-pressed=true]')?.focus()}
function list43(items,detail,actions='',icon='scroll'){
 const length=items.length
 selected=Math.min(selected,Math.max(length-1,0))
 const from=Math.floor(selected/5)*5
 const list=items.slice(from,from+5).map(([name,note,value],i)=>'<button class="entry" aria-pressed="'+(from+i===selected)+'" onclick="open43('+(from+i)+')">'+pic(icon)+'<span class="grow">'+esc43(name)+'<small>'+esc43(note)+'</small></span><b>'+esc43(value)+'</b></button>').join('')
 const pages=length>5?btn43('이전','open43('+Math.max(0,from-5)+')','back',!from)+'<b>'+(from/5+1)+' / '+Math.ceil(length/5)+'</b>'+btn43('다음','open43('+(from+5)+')','next',from+5>=length):''
 return sheet43('<h2>'+pic(icon)+titles[S.page]+'</h2><div class="items">'+(list||'<p>표시할 내역이 없습니다.</p>')+'</div>', '<div class="folioDetail">'+detail(selected)+'</div>',pages,typeof actions==='function'?actions(selected):actions)
}
function ledger43(){
 const events=r=>r.events.map(e=>{
  const k=Object.keys(e)[0],v=e[k]
  if(k==='GoodsTraded')return row43(good43(v.good)+' '+(v.bought?'매입':'판매')+' '+v.filled+'개 × '+money(v.price),money(v.price*v.filled))
  if(k==='CommandRejected')return row43('거절',explanation(v.reason))
  if(k==='PlayerArrived')return row43('도착',townName(v.node))
  if(k==='PlayerConsignmentSettled')return row43('위탁 판매 '+good43(v.good),money(v.proceeds))
  if(k==='BondTraded')return row43('국채 액면',money(v.face))
  if(k==='CommandApplied')return row43('주문 처리',business44.label(v.command)||({BankTransfer:'입출금',TakeLoan:'대출',RepayLoan:'상환',BuyBond:'국채 매수',SellBond:'국채 매도',BuyShare:'주식 매수',SellShare:'주식 매도',Travel:'출발',BuyGoods:'매입',SellGoods:'판매',ConsignGoods:'위탁',WithdrawConsignment:'회수',TakeRequest:'납품 의뢰'})[Object.keys(v.command||{})[0]]||'완료')
  if(k==='ConsignmentChanged')return row43('위탁 변동 '+good43(v.good),v.change+'개')
  if(k==='LoanTaken')return row43('대출 실행',money(v.amount))
  if(k==='LoanRepaid')return row43('대출 상환','완료')
  if(k==='LicenseBought')return row43('면허 발급',money(v.price))
  if(k==='LicenseExpired')return row43('면허','만료')
  return row43(k,JSON.stringify(v))
 }).join('')
 const records=S.records
 return list43(records.map(r=>[r.date,townName(r.node),money(r.coins[r.local])]),i=>{
  const r=records[i],prev=records[i+1],delta=prev?r.coins[r.local]-prev.coins[r.local]:null
  return '<h2>'+pic('ledger')+r.date+'</h2>'+row43('정산 후 현금',money(r.coins[r.local]))+row43('해당 통화 증감',delta==null?'첫 기록':(delta>0?'+':'')+money(delta))+row43('적재',r.load+'개')+'<p>'+esc43(r.orders.join(' · '))+'</p>'+events(r)
 },btn43('최신','open43(0)')+btn43('첫 기록','open43('+(records.length-1)+')')+link43('shop','상점'),'ledger')
}
async function request43(i){
 const r=S.requests.requests[i],n=document.querySelector('#rq43').valueAsNumber
 if(!Number.isInteger(n)||n<1||n>r.open)return toast43('신청 수량을 확인하세요.')
 if(await queue43({TakeRequest:{request:r.id,quantity:n}},good43(r.good)+' 납품 의뢰 '+n+'개'))render43()
}
async function accept43(i){await run43('계약 확인 중',async()=>{Object.assign(S,await rpc('accept',S.contracts[i].id));render43()})}
function panels43(){
 const p=S.purse
 switch(S.page){
 case 'ledger':return ledger43()
 case 'orders':return list43(S.pending.map((r,i)=>[r.label,'다음 턴 재심사','#'+(i+1)]),i=>'<h2>주문 접수</h2><p>'+esc43(S.pending[i]?.label||'대기 중인 주문이 없습니다.')+'</p><p>현재 현금과 적재량은 정산 전 기준입니다. 거래 결과는 다음 주 장부에서 확인하세요.</p>',btn43('다음 주','next43()','next')+link43('ledger','장부'))
 case 'cargo':{
  const all=[...S.cargo.cart.map(([g,q])=>[good43(g),'마차',q+'개']),...S.cargo.warehouses.map(([id,g,q])=>[good43(g),'창고 #'+id,q+'개']),...S.consignments.map(t=>[good43(t.good),townName(t.market)+' 위탁',t.quantity+'개'])]
  return list43(all,i=>'<h2>적재 현황</h2>'+row43('마차 화물',S.records[0].load+'개')+row43('선박',S.cargo.ship_owned?'보유':'미보유')+(all[i]?row43(all[i][0],all[i][2]):''),link43('shop','현지 거래','market')+link43('gate','여행','flag'),'cart')
 }
 case 'guild':{
  const board=S.requests,l=board.lot
  return list43(board.requests.map(r=>[good43(r.good),townName(r.node)+' · '+r.turns_away+'주 거리',r.open+'개']),i=>{
   const r=board.requests[i]
   if(l)return '<h2>진행 중인 납품</h2>'+row43(good43(l.good),l.quantity+'개')+row43('납품처',townName(l.node))+row43('보증금',money(l.bond))+row43('마감',l.deadline_week+'주')
   return r?'<h2>납품 조건</h2>'+row43(good43(r.good),townName(r.node))+row43('개당 보상',money(r.reward))+row43('마감',r.deadline+'주')+'<label>신청 수량 <input id="rq43" type="number" min="1" max="'+r.open+'" value="1"></label>':'공개 의뢰가 없습니다.'
  },i=>(board.requests[i]&&!l?btn43('의뢰 신청','request43('+i+')','scroll'):'')+btn43('길드 업무',"business44.open('길드')",'scroll')+link43('gate','출발','flag'))
 }
 case 'goals':{
  const r=S.results
  return sheet43('<h2>상행 목표</h2>'+S.objectives.map(o=>row43(storyText(o.text),o.done?'달성':'진행 중')).join(''),r?'<h2>시나리오 결산</h2>'+row43('매출',money(r.revenue))+row43('순이익',money(r.net_profit)):'<h2>'+esc43(storyText(S.scenario.title))+'</h2><p>'+esc43(storyText(S.scenario.intro))+'</p>'+S.contracts.map((c,i)=>row43(good43(c.good)+' '+c.quantity+'개',townName(c.node))+btn43(c.delivered?'납품 완료':c.accepted?'수락함':'계약 수락','accept43('+i+')','scroll',c.accepted||c.expired)).join(''),link43('town','마을로'),link43('shop','상점','market',!!r))
 }
 case 'stats':{
  const d=S.extra
  if(!d||d.published_year<0)return sheet43('<h2>정부 지표</h2>','현재 미공개')
  return list43(d.nation_total.map((n,i)=>['국가 '+(i+1),d.published_year+'년 발표',money(n)]),i=>'<h2>공개 통계</h2>'+row43('국가 합계',money(d.nation_total[i]))+row43('지급준비율 · 원자료',d.reserve_ratio[i])+row43('대출 금리 · 원자료',d.loan_rate[i]),link43('news','신문'))
 }
 case 'news':{
  const a=(S.extra||[]).flatMap(n=>n.articles.map(x=>({...x,paper:n.paper,turn:n.turn})))
  const kinds={StateDecision:'정부 결정',Contract:'계약',Bankruptcy:'파산',FraudDetected:'부정 적발',OfficeRelease:'통계 발표',Disclosure:'공시',RedFlag:'위험 신호',FraudRumour:'의혹 보도',ContractBroken:'계약 파기'}
  return list43(a.map(x=>[kinds[x.kind]||x.kind,x.paper,x.turn+'주']),i=>a[i]?'<h2>'+esc43(kinds[a[i].kind]||a[i].kind)+'</h2>'+row43('논조',a[i].tone)+row43('대상 번호',a[i].subject):'발행된 기사가 없습니다.',link43('reports','기업 공시'))
 }
 case 'reports':{
  const a=(S.extra||[]).flatMap(x=>[x.quarterly,x.annual].flatMap((r,j)=>r?[{...r,id:x.group,label:j?'연간':r.quarter+'분기'}]:[]))
  return list43(a.map(x=>['기업 #'+x.id,x.year+'년',x.label]),i=>a[i]?'<h2>재무 상태와 현금 흐름</h2>'+Object.entries({현금:a[i].balance.cash,자본:a[i].balance.equity,대출:a[i].balance.loans,영업:a[i].cash_flow.operating,투자:a[i].cash_flow.investing,재무:a[i].cash_flow.financing}).map(([k,v])=>row43(k,money(v))).join(''):'공개된 재무제표가 없습니다.',link43('stats','정부 지표'))
 }
 case 'menu':return sheet43('<h2>상단 관리</h2>'+row43('현재 위치',townName(p.node))+row43('진행',date43())+row43('대기 주문',S.pending.length+'건')+'<p>F 사업　 F2 장부　 M 지도　 T 상점　 B 금융　 N 다음 주　 Esc 이전</p>','<h2>저장 기록</h2><p>'+esc43(saveData?'자유 모드 · '+saveData.turn+'주 정산 완료':'저장한 기록이 없습니다.')+'</p><p>자유 모드에서 접수한 주문을 정산한 뒤 저장할 수 있습니다.</p>',btn43('시작 화면','title43()','home'),btn43('저장','save43()','save',!!S.scenario||!!S.pending.length)+btn43('불러오기','begin43(0,true)','ledger',!saveData))
 }
}
function title43(){if(confirm('시작 화면으로 돌아갈까요? 저장하지 않은 진행은 사라집니다.'))location.reload()}
function scene43(page){
 const old=stage.dataset.view
 if(!old||old===page||matchMedia('(prefers-reduced-motion: reduce)').matches)return
 const iris=page==='town'&&['map','gate'].includes(old)
 if(!iris&&!['map','gate','bank','shop','guild','cargo'].includes(page))return
 const box=stage.getBoundingClientRect(),pin=stage.querySelector('.m43here')?.getBoundingClientRect()
 const x=pin?100*(pin.x+pin.width/2-box.x)/box.width:50
 const y=pin?100*(pin.y+pin.height/2-box.y)/box.height:50
 const clip=n=>iris?'circle('+n+'% at '+x+'% '+y+'%)':'inset(0 '+(50-n/3)+'%)'
 stage.querySelectorAll('.shade43').forEach(e=>e.remove())
 const shade=document.createElement('div')
 shade.inert=true;shade.className='shade43'
 Object.assign(shade.style,{position:'absolute',inset:0,background:'#100f19',pointerEvents:'none',zIndex:45})
 const copy=stage.cloneNode(true)
 copy.querySelectorAll('button,input').forEach(e=>{e.disabled=true;e.style.opacity=1})
 copy.classList.add('stageCopy')

 Object.assign(copy.style,{position:'absolute',inset:0,width:'100%',height:'100%',background:getComputedStyle(stage).background})
 const shadow=shade.attachShadow({mode:'closed'})
 shadow.append(...[...document.querySelectorAll('link[rel=stylesheet]')].map(e=>e.cloneNode()),copy)
 return ()=>{
  stage.append(shade)
  const timing={duration:155,easing:'ease-in',fill:'forwards'}
  copy.animate([{clipPath:clip(150)},{clipPath:clip(0)}],timing)
  shade.animate([{opacity:1},{opacity:0}],{delay:155,duration:155,fill:'forwards'}).onfinish=()=>shade.remove()
  stage.animate([{clipPath:clip(0)},{clipPath:clip(150)}],{delay:155,duration:155,easing:'ease-out'})
 }
}
function render43(){
 const page=S.page
 if(stage.dataset.view!==page)toast43('')
 const animate=scene43(page)
 stage.dataset.view=page;stage.dataset.mode=['town','map','shop'].includes(page)?page:'side'
 stage.classList.toggle('consign34',page==='shop'&&stage.classList.contains('consign34'))
 bar43()
 if(page==='start'){
 stage.innerHTML='<div class="welcome"><div class="title43">나루 상단<small>교역의 계절</small></div><section class="paper">'+[['자유 모드','새 게임','compass',0],['첫 상행','시나리오 1','cart',1],['주식과 채권','시나리오 2','chart',2],['해외 면허','시나리오 3','scroll',3],['이어하기','저장 기록','save',-1]].map(([a,b,c,i])=>'<button id="start'+i+'" onclick="begin43('+Math.max(0,i)+','+(i<0)+')" '+(i<0&&!saveData?'disabled':'')+'>'+pic(c)+a+'<small>'+b+'</small></button>').join('')+'<small>주문은 다음 턴에 정산합니다.</small></section></div>';return
 }
 if(page==='town')stage.innerHTML='<div class="townName">'+pic('pin')+esc43(townName(S.purse.node))+'</div>'+[['shop','상점','market',14,43],['guild','상인 길드','scroll',80,36],['bank','은행','bank',28,32],['work','회사와 사업','market',39,49],['cargo','마차 보관소','cart',70,58],['gate','성문','flag',57,28]].map(([k,t,i,x,y])=>'<button class="sign" style="left:'+x+'%;top:'+y+'%" onclick="go43(\''+k+'\')" '+'>'+pic(i)+t+'</button>').join('')
 else stage.innerHTML=({work:business44, map:world43,gate:gate43,bank:finance43,shop:trade43}[page]||panels43)()
 animate?.()
}
function resize43(){document.documentElement.style.setProperty('--s',Math.min(innerWidth/1600,innerHeight/900))}
window.addEventListener('resize',resize43);resize43()
document.addEventListener('keydown',e=>{
 if(e.defaultPrevented||busy||e.isComposing||e.keyCode===229||e.altKey||e.ctrlKey||e.metaKey)return
 if(e.target.matches('input,select,textarea')){if(e.key==='Escape'){e.preventDefault();e.target.blur()}return}
 if(e.key==='Escape')return back43()
 if(e.key.startsWith('Arrow')){
  const group=popup?foot.querySelector('.group43'):e.target.closest('header,footer')||stage
  const all=[...group.querySelectorAll('button:enabled')].filter(el=>el.offsetWidth)
  const d=['ArrowDown','ArrowRight'].includes(e.key)?1:-1
  e.preventDefault();all[(all.indexOf(e.target)+all.length+d)%all.length]?.focus()
 }
 if(!S.purse||e.repeat)return
 const page={KeyF:'work',KeyM:'map',KeyT:'shop',KeyB:'bank',KeyG:'gate',KeyL:'ledger',F2:'ledger',KeyH:'town',KeyC:'cargo'}[e.code]
 if(page){e.preventDefault();go43(page)}
 if(e.code==='KeyN'){e.preventDefault();next43()}
})
render43();store43().then(v=>{saveData=v;if(S.page==='start')render43()}).catch(()=>toast43('저장소를 열 수 없습니다.'))

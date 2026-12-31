;(async function desk(){
  const port = window.gamePort
  const offline = document.currentScript.dataset.offline
  if (!await port.connect().catch(()=>false)) {
    for (const src of offline.split(' ')) {
      const script = document.createElement('script')
      script.async = false
      script.src = src
      document.body.append(script)
    }
    return
  }

  const root = document.querySelector('main')
  root.id = 'desk'
  const stage = root.querySelector('#stage')
  const head = root.querySelector('header')
  const foot = root.querySelector('footer')
  const byId = id=>document.getElementById(id)
  const fit = ()=>document.documentElement.style.setProperty('--s',Math.min(innerWidth/1600,innerHeight/900))
  fit()
  window.addEventListener('resize',fit)
  const icon = id=>'<img alt="" src="assets/ui/icons/'+id+'.png">'
  const number = value=>typeof value==='string' && /^-?\d+$/.test(value)?BigInt(value).toLocaleString('ko-KR'):value.toLocaleString('ko-KR')
  const {format:money,cash} = window.v44Money
  const safe = value=>String(value).replaceAll('&','&amp;').replaceAll('<','&lt;')
  function labelText(item){
    const [key,grade] = item.name.split('@')
    const suffix = {low:'하급',mid:'중급',high:'상급',best:'최상급'}[grade]
    return (window.names43?.goodName(key) ?? key)+(suffix?' · '+suffix:'')
  }
  const label = item=>safe(labelText(item))
  function goodsIcon(item){
    const key='assets/goods/'+item.name.split('@')[0]+'.png'
    return window.files?.[key]?'<img alt="" class="goodsMark" src="'+key+'">':''
  }
  const button = (id,title,disabled=false)=>'<button class="btn" id="'+id+'" '+(disabled?'disabled':'')+'>'+title+'</button>'
  const notice = text=>{
    byId('notice').textContent = text
    const detail=byId('loadingDetail')
    if(detail)detail.textContent=text
  }
  const loadOps=['start','load','startLarge','loadLarge','storyStart','storyResume']
  const weekOps=['advance','travel','wait','take','business','counter','show','contract']
  // Short waits never flash the screen; once shown it stays long enough to read.
  function loadingScreen(op){
    const load=loadOps.includes(op)
    if(!load && op!=='save' && !weekOps.includes(op))return {settle:async()=>{},clear(){}}
    const resume=load && ['load','loadLarge','storyResume'].includes(op)
    // Use the existing grace period to fetch the painting before the first visible frame.
    if(load)new Image().src=resume?'assets/scenes/ledger-pixel.png':'assets/scenes/cart-pixel.png'
    let box,shown
    const timer=setTimeout(()=>{
      box=document.createElement('div')
      box.id='loading'
      box.setAttribute('role','status')
      box.innerHTML='<b>'+(load?'불러오는 중…':op==='save'?'저장하는 중…':'한 주가 지나갑니다…')+'</b>'
      if(load){
        box.className=resume?'returning':'harbor'
        const detail=document.createElement('small')
        detail.id='loadingDetail'
        detail.textContent=byId('notice').textContent
        box.append(detail)
      }
      if(!moments.still())box.classList.add('moving')
      root.append(box)
      root.classList.add('waiting')
      shown=performance.now()
    },400)
    return {
      async settle(){
        clearTimeout(timer)
        if(box)await new Promise(resolve=>setTimeout(resolve,Math.max(0,600-(performance.now()-shown))))
      },
      clear(){
        clearTimeout(timer)
        box?.remove()
        root.classList.remove('waiting')
      }
    }
  }
  // Weeks on the road play as a journey instead of the loading screen, unless motion is off.
  function travelScene(op){
    const {active,remaining}=view?.journey??{}
    if(moments.still() || !(op==='travel' || active && ['advance','wait'].includes(op)))return null
    const to=op==='travel'?quote.destination:view.journey.destination
    const road=atlas.travelLeg(view,op==='travel'?quote.way:null)
    // Setting out takes one step more than the road has weeks.
    const total=Math.max((road?.turns??1)+1,remaining??0)
    const left=op==='travel'?total:remaining
    return moments.trip({name:trips.site(view,to),terrain:road?.terrain,boat:atlas.vessel(view,road?.terrain),
      week:view.week,first:op==='travel' && !trips.visited(view,to),from:1-left/total,to:1-(left-(op==='wait'?0:1))/total})
  }
  let entered=false
  // Plays once per launch. Any key or press jumps to the finished title.
  function enterTitle(){
    if(entered)return
    entered=true
    if(document.body.classList.contains('still')||matchMedia('(prefers-reduced-motion: reduce)').matches)return
    root.classList.add('entering')
    const swallow=event=>{event.preventDefault();event.stopImmediatePropagation()}
    const finish=event=>{
      // The key or press that skips must not also use a menu row that was still hidden. A row already shown acts.
      const hidden=event && (event.target===document.body || parts.some(part=>
        part.playState!=='finished' && !part.effect.pseudoElement && part.effect.target.contains(event.target)))
      if(hidden && event.type==='keydown')swallow(event)
      if(hidden && event.type==='pointerdown'){
        window.addEventListener('click',swallow,{capture:true,once:true})
        // The next press or key is a new action, even if this one never became a click.
        for(const next of ['pointerdown','keydown'])window.addEventListener(next,()=>window.removeEventListener('click',swallow,true),{capture:true,once:true})
      }
      root.classList.remove('entering')
      window.removeEventListener('keydown',finish,true)
      window.removeEventListener('pointerdown',finish,true)
    }
    const parts=root.getAnimations({subtree:true})
    window.addEventListener('keydown',finish,true)
    window.addEventListener('pointerdown',finish,true)
    // Hold the first, dark frame until the scene can be drawn, or the clock runs on unseen.
    for(const part of parts)part.pause()
    const scene=new Image()
    scene.src='art/town.png'
    scene.decode().catch(()=>{}).then(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>{
      if(root.classList.contains('entering'))for(const part of parts)part.play()
    })))
    Promise.allSettled(parts.map(part=>part.finished)).then(()=>finish())
  }
  const extras=createPreferences({stage,button,byId})
  const stalls=window.v44Stalls?createStallView({stage,cast:extras.cast,locals,encounterType,confirmAction,meet,byId,safe}):null
  const atlas=createAtlas({stage,button,icon,safe,label,goodsIcon,number,locals,encounterType,
    portrait:id=>extras.portrait('button',id)})
  const settlements=createSettlements({money,number,label,site:(_,id)=>atlas.area(null,id),wallet:atlas.wallet})
  const trips=createJourney({stage,atlas,button,icon,goodsIcon,label,number,byId})
  const research=createResearch({stage,button,byId,safe,number,atlas})
  const community=createCommunity({stage,atlas,byId,button,number,label,goodsIcon,tradeName:research.tradeName})
  let communityOrigin
  const firm=createCompany({stage,button,label,number,byId,safe,trips,isMine:atlas.isMine,stalls})
  const counter=createCounter({stage,button,byId,safe,number,label,atlas,stalls})
  const bankOrder=row=>row.kind==='SendMoneyOrder'?'우편환':'은행 주문'
  const soldOut=r=>side==='buy' && Number(r.stock)===0
  const market=createListing({button,key:'good',rowId:'item',pageIds:['prev','next'],hint:'상품 이름 검색',text:labelText,
    inStock:r=>!soldOut(r),empty:()=>{
      if(side==='buy')return '거래할 상품이 없습니다.'
      return view.holdings?.cart?.length?'이 장터는 수레에 실린 상품을 취급하지 않습니다.':'수레에 보유한 상품이 없습니다.'
    },
    columns:[[()=>side==='sell'?'현지 취급품':'상품',r=>labelText(r).split(' · ')[0]],['시장가',r=>r.price],['재고',r=>r.stock],['보유량',r=>r.holding]],
    row:(r,on)=>`<button data-good="${r.good}" id="item${r.good}" aria-pressed="${on}" class="columns${soldOut(r)?' noTarget':''}">
      <span>${goodsIcon(r)}<bdi>${label(r)}</bdi></span><span>${window.v44Money.columns(r.price)}</span><span>${soldOut(r)?'품절':number(r.stock)}</span><span>${number(r.holding)}</span></button>`})
  const reports=createInsights({stage,button,byId,safe,number,label,trips,atlas,
    openReports:args=>request('macroReports',args),
    openLadder:nation=>request('splendour',{nation})})
  const story=createStory({stage,button,byId,safe,number,label,trips})
  const moments=createMoments({root,byId,number,safe,chime:extras.chime})
  let hasLarge=false,hasStory=false,reportOrigin='map',reportFocus='insights'
  let restoreFocus='save'
  let screen='map', side='buy', returnTo='market', doorOrigin, serviceOrigin, localOnly=false
  const firstMarket=()=>screen==='market' && (!view.story || view.story.id===1)
  const guide=()=>extras.guide(firstMarket()?view:null)
  const direction=row=>row.side==='sell'?'매도':'매입'
  const moneyIn=(currency,value)=> (Number.isInteger(currency)?atlas.wallet(view,currency)+' ':'')+money(value)
  const fillPrices=fills=>fills.map(f=>'<bdi class="fillPrice">'+safe(number(f.qty??f.units))+'개 × '+moneyIn(f.currency,f.price??f.unitPrice)+'</bdi>').join(' · ')
  const unit=row=>row.price==null?fillPrices(row.fills):money(row.price)
  let view, selected, quote, quiet=Promise.resolve(), busy=false, hasSlot=false
  async function title(focus){
  extras.cast.open('title')
  screen='start'
  view=null
  foot.innerHTML=''
  head.innerHTML=''
  document.body.dataset.scene = stage.dataset.view = 'start'
  stage.innerHTML = `<div class="welcome">${byId('titleLogo').innerHTML}
    <section class="paper"><button id="start" disabled>${icon('compass')}자유 모드<small>새 게임</small></button>
    <button id="load" disabled>${icon('save')}이어하기<small>수동 저장</small></button>
    <button id="startLarge" disabled>${icon('compass')}대형 자유 모드<small>5대륙 · 새 게임</small></button>
    <button id="loadLarge" disabled>${icon('save')}대형 이어하기<small>별도 수동 저장</small></button>
    <label class="eraChoice">자유 모드 시작 시대<select id="startEra" disabled><option value="1">1시대</option></select></label>
    <button id="stories" disabled>시나리오<small>세 가지 여정</small></button>
    <button id="settings">환경 설정<small>화면 · 소리 · 조작</small></button>
    ${extras.cast.field('newSpecies')}
    <small id="notice" role="status">저장 기록 확인 중…</small></section><button class="btn" id="guide">F3 · 상단 길잡이</button></div>`
  extras.cast.bind(stage,'newSpecies')
  if(window.v44Opening)await window.v44Opening(root,stage)
  else enterTitle()
  await quiet
  try {
    hasSlot = await port.rpc('readSlot')
    byId('load').disabled = !hasSlot
  } catch { hasSlot=null }
  try {
    hasLarge = await port.rpc('readLarge')
    byId('loadLarge').disabled = !hasLarge
  } catch { hasLarge=null }
  try {hasStory=await port.rpc('readStory')}catch{hasStory=null}
  const era=byId('startEra')
  try {
    const choices=await port.rpc('freeEras')
    if(Array.isArray(choices) && choices.length && choices.every((n,i)=>n===i+1)){
      era.replaceChildren(...choices.map(n=>new Option(n+'시대',String(n))))
      era.disabled=false
    }
  } catch { /* A failed read leaves the default era available. */ }
  notice(era.disabled?'시작 시대를 읽지 못해 1시대로 시작합니다.':
    [hasSlot,hasLarge,hasStory].includes(null)?'일부 저장 칸을 확인할 수 없습니다.':
    hasSlot||hasLarge||hasStory?'저장 기록이 있습니다.':'저장 기록이 없습니다.')
  byId('stories').disabled=false
  byId('start').disabled = false
  byId('startLarge').disabled=false
  byId(focus??(hasSlot?'load':hasLarge?'loadLarge':'start')).focus()

  }
  await title()
  function receipt(row,preview=false){
    const short=window.v44Places?.partial(row,number)
    return `<h3>${direction(row)} · ${label(row)}</h3>
      <dl><dt>주문 수량</dt><dd>${number(row.requested ?? row.qty)}</dd>
      <dt>${preview?'예상 ':''}체결 수량</dt><dd>${short?'<strong class="urgent">'+short+'</strong>':number(row.qty)}</dd>
      <dt>단가</dt><dd>${unit(row)}</dd>
      <dt>수수료·세금</dt><dd>${money(row.fee)}</dd>
      <dt class="payment">${row.side==='sell'?'받을 금액':'지불액'}</dt><dd>${money(row.total)}</dd>
      <dt>거래 ${preview?'전':'후'} 잔액</dt><dd>${cash(row.balance)}</dd>
      <dt>거래 ${preview?'전':'후'} 보유량</dt><dd>${number(row.holding)}</dd></dl>`
  }

  async function showReceipt(id,origin){
    const row=view.ledger.find(r=>!r.action && r.receipt===id)
    if(!row || view.story || busy)return
    busy=true
    root.inert=true
    try {
      await quiet
      const r=await port.rpc('receipt',{receipt:id})
      if(!r || r.id!==id || r.good!==row.good || r.side!==row.side || r.week!==row.week){
        notice('이 영수증을 확인할 수 없습니다. 거래 장부의 기록은 유지됩니다.')
        return
      }
      const open=r.side==='buy' && r.status==='open' && r.week===view.week && inSettlement(view) && (row.at==null || row.at===view.node)
      const refunds=open?(await port.rpc('tradeBoard',{good:r.good})).cancellable:[]
      const undo=refunds.find(x=>x.receipt===id && x.units===r.filled && x.refund!=null)
      const status={open:'이번 주 거래',closed:'마감',cancelled:'취소 완료'}[r.status]??'확인 필요'
      const costs=BigInt(r.buyerCosts)+BigInt(r.sellerCharges)
      const lines=[['주문 / 체결',number(r.requested)+'개 / '+number(r.filled)+'개'],['체결 내역',r.fills],
        ['거래 금액',money(r.gross)],['수수료',money(costs)],['세금',money(r.tax)],
        ['순액',money(r.net)],['예금 변동',money(r.deposit)]]
      const wallets=(r.wallet??[]).map(w=>'<dt>'+(window.english?'Wallet change':'지갑 변동')+'</dt><dd class="walletDelta">'+
        atlas.wallet(view,w.currency)+' '+(BigInt(w.amount)>0n?'+':'')+money(w.amount)+'</dd>').join('')
      const basis=r.basis?'<dt>취득 원가</dt><dd>'+moneyIn(r.basis.currency,r.basis.amount)+'</dd>':''
      const detail='<h3>'+direction(r)+' · '+label(row)+' · '+status+'</h3><dl>'+
        lines.map(([key,value])=>'<dt>'+key+'</dt><dd>'+(Array.isArray(value)?fillPrices(value):safe(value))+'</dd>').join('')+wallets+basis+'</dl>'
      quote=undo?{receipt:id}:null
      root.inert=false
      notice('')
      confirmAction('영수증 #'+id+' · '+number(r.week)+'주차',
        detail+(undo?'<p>이번 주에 매입한 '+number(r.filled)+'개 전체 취소 시 환불액은 '+money(undo.refund)+'입니다.</p>':''),
        undo?button('cancelPurchase','전체 매입 취소'):'',origin,'돌아가기')
    } catch {
      notice('영수증 조회에 실패했습니다. 다시 시도해 주세요.')
    } finally {
      busy=false
      root.inert=false
      if(!stage.querySelector('dialog'))byId(origin)?.focus()
    }
  }

  async function fillBoard(good){
    const panel=byId('tradeBoard'),preview=byId('preview')
    try {
      preview.disabled=true
      const board=await port.rpc('tradeBoard',byId('useDeposit')?.checked?{good,payFromDeposit:true}:{good})
      const reasons={
        cart_full:'수레가 가득 찼습니다.',no_funds:'보유금이 부족합니다.',no_licence:'거래 면허가 필요합니다.',
        no_stock:side==='buy'?'시장 재고가 없습니다.':'수레에 이 상품이 없습니다.',
        cancel_instead:'이번 주 매입품은 거래 장부에서 매입을 취소하세요.',
        no_demand:'현재 현지 매입 수요가 없습니다.',no_bidder:'현재 현지 매입 수요가 없습니다.'
      }
      const limit=side==='buy'?board.buyMax:board.saleable
      const code=side==='buy'?board.buyLimit:board.sellLimit?.code
      const bids=board.bids.map(b=>money(b.price)+' × '+number(b.units)+'개')
      const receipt=code==='cancel_instead' && board.cancellable?.length===1 ? board.cancellable[0].receipt : null
      const review=side==='sell' && board.good===good && Number.isSafeInteger(receipt) &&
        view.ledger.some(r=>!r.action && r.receipt===receipt && r.good===good && r.week===view.week && r.side==='buy')
      if(!limit && review){
        // The latest order may already offer this exact receipt.
        panel.parentElement?.querySelector('#receiptRow'+receipt)?.remove()
        panel.innerHTML=`<div><b>이번 주 매입분은 되팔 수 없습니다.</b><button type="button" id="receiptRow${receipt}">취소 조건 보기</button></div>`
      }else{
        const cap=(side==='buy'?'매입 한도 ':'매도 가능 ')+number(limit)+'개'
        panel.innerHTML=`<div><b>${cap}</b>${limit?'<button type="button" id="fillLimit">최대 수량</button>':''}</div>`
        if(side==='sell' && bids.length) panel.insertAdjacentHTML('beforeend','<div>현지 매입 수요 · '+bids.join(' / ')+'</div>')
        if(!limit) panel.append(reasons[code]||'현재 거래할 수 없습니다.')
        else panel.querySelector('#fillLimit').onclick=()=>{
          byId('qty').value=String(limit)
          byId('qty').focus()
          byId('qty').select()
        }
      }
      preview.disabled=!limit
      return limit
    } catch(error){
      panel.textContent=error.message||'시세를 확인하지 못했습니다.'
    }
  }
  async function showBoard(good,focus){
    busy=true
    root.inert=true
    try {
      await quiet
      const limit=await fillBoard(good)
      if(side==='sell' && limit && focus.id==='sellMode') notice('실제 매도 단가는 미리보기에서 확인하세요.')
    } finally {
      busy=false
      root.inert=false
      focus.focus()
      if(focus.id==='qty') focus.select()
    }
  }

  function render(message='',focus){
    // Coming in from the town, the shopkeeper is seen before the order desk comes up. Any key or press brings it at once.
    const greet=screen==='market' && stage.dataset.view==='city'
    stage.classList.toggle('greet',greet)
    if(greet) for(const type of ['pointerdown','keydown'])
      document.addEventListener(type,()=>document.getAnimations().find(a=>a.animationName==='raiseDesk')?.finish(),{once:true,capture:true})
    document.body.dataset.scene = stage.dataset.view = screen
    const trading=screen==='market'
    const moving=!inSettlement(view)
    const trades=view.ledger.filter(r=>!r.action)
    const history=view.ledger.filter(r=>r.action || r.closedLot!=null)
    head.innerHTML = `${view.story?button('objectives','목표'):''}${icon('pin')}<bdi class="currentSite">${moving?'출발지 · ':''}${atlas.place(view.city)}</bdi>
      <span>${icon('calendar')}${view.story?'세계 ':''}${number(view.week)}주차${view.holdings?.cart?'<small id="cargoSummary">수레 화물 '+number(view.holdings.cart.length)+'종</small>':''}</span>
      <span id="cash">${icon('coin')}<bdi>현금 ${cash(view.balance)}</bdi></span>
      ${trading?button('view','새로고침'):''}
      ${button('services','업무·금융')}${button('company','상회')}${button('board',view.board.lot?'진행 계약':'납품 의뢰')}${button('nextWeek','한 주 진행')}${button('save',icon('save')+'저장')}`
    const fromCity=trading || screen==='company' && doorOrigin?.screen==='city' || screen==='services' && serviceOrigin
    const nav=screen==='story'||view.story?.ended?'':screen==='map'
      ? button('city',moving?'이동 중':'현재지 들어가기',moving)+button('smaller','축소')+button('larger','확대')+button('locate',view.journey.active?(window.english?'Origin':'출발지'):'현 위치')
      : button('map',icon('compass')+'월드맵')+(fromCity?button('city','마을·도시'):'')
    foot.innerHTML = `${nav}${screen==='ledger'?button('back','돌아가기'):button('ledger',icon('ledger')+'거래 장부')}
      ${button('insights','자료실')}${button('ask','상담')}${button('settings','설정')}<span id="notice" role="status"></span>${screen==='story'?'':button('home','처음으로')}`
    notice(message || (screen==='map'?view.large?'업무·금융에서 국제은행 환전 · 항구 선박 매매':'목적지를 고르면 운임이 보입니다.':''))
    if(view.story?.ended)for(const id of ['nextWeek','company','services','board','city','depart']){if(byId(id))byId(id).disabled=true}
    if(screen==='story') return story.render(view,focus)
    if(screen==='insights') return reports.render(view,focus)
    if(!moving&&screen==='company')atlas.scenery(view)
    if(screen==='services') return counter.render(view,focus)
    if(screen==='company') return firm.render(view,focus)
    if(screen==='research') return research.render(focus)
    if(screen==='community') return community.render(focus)
    if(screen==='board') return trips.board(view,focus)
    if(screen==='map'){
      const drawn=atlas.map(view,focus)
      const place=view.journey.place
      if(!place || place.tile<0 || view.journey.active)return drawn
      const book=byId('routeBook')
      const panel=book?.querySelector('.routeBody')??byId('atlasIndex')
      const options=atlas.repriceOptions()
      const continent=id=>view.atlas.nodes.find(node=>node.id===id)?.continent
      if(book && !moving && Number.isInteger(options.destination) &&
        options.destination!==view.node && continent(options.destination)===continent(view.node))
        book.querySelector('.tripControls')?.insertAdjacentHTML('beforeend',button('previewPlannedJourney','육로 전체 견적'))
      const cargo=view.journey.roadCargo??[]
      panel?.insertAdjacentHTML('beforeend', [
        moving?'<p>이동 중 · 타일 '+place.tile+'</p>':'',
        trips.walkStatus(place),
        button('tilesInReach','이번 주 도보 이동',(place.queuedLeftPermille??place.leftPermille)===0),
        moving?button('waitRoad','한 주 대기',view.journey.waitLimit!==null):'',
        view.journey.waitLimit==='carrying_goods'
          ?'<p>화물이 있으면 대기할 수 없습니다.</p>':'',
        cargo.length?`<label for="roadCargo">버릴 화물</label>
          <select id="roadCargo">${cargo.map(row=>`<option value="${row.good}">${label(row)} · ${row.quantity}개</option>`).join('')}</select>
          <label for="roadQty">수량</label><input id="roadQty" type="number" min="1" step="1" value="1">
          ${button('discardRoad','화물 버리기')}`:''
      ].join(''))
      if(focus==='areaReport')byId(focus)?.focus()
      if(focus && ['previewPlannedJourney','tilesInReach','waitRoad','discardRoad'].includes(focus))byId(focus)?.focus()
      return drawn
    }
    if(screen==='city') return atlas.city(view,focus)
    if(screen==='ledger') {
      const cancelled=new Set(history.filter(r=>r.action==='cancelPurchase').map(r=>r.cancelledReceipt))
      const open=moving?[]:trades.filter(r=>r.side==='buy' && r.week===view.week && (r.at==null || r.at===view.node) && Number.isSafeInteger(r.receipt) && !cancelled.has(r.receipt))
      stage.innerHTML = `<section class="paper bookDesk" tabindex="0" aria-labelledby="bookTitle"><h2 id="bookTitle">거래 장부</h2>
        ${settlements.book(view)}
        ${open.map(r=>button('undoBuy'+r.receipt,'#'+r.receipt+' '+label(r)+' '+number(r.qty)+'개 매입 취소')).join('')}
        <table><thead><tr>${['주문 주','결과 주','구분','상품','주문량','체결량','단가','수수료','세금','거래액','잔액','보유량','영수증'].map(h=>'<th>'+h+'</th>').join('')}</tr></thead>
        <tbody>${[...trades].reverse().map(r=>'<tr><td>'+[r.orderWeek ?? r.week,r.week,direction(r),label(r),r.requested ?? r.qty,r.qty,unit(r),
          r.tax==null?money(r.fee)+' (세금 포함)':money(BigInt(r.fee)-BigInt(r.tax)),
          r.tax==null?'—':money(r.tax),money(r.total),cash(r.balance),number(r.holding),
          Number.isSafeInteger(r.receipt)?button('receiptRow'+r.receipt,cancelled.has(r.receipt)?'취소됨':'#'+r.receipt):'—'].join('</td><td>')+'</td></tr>').join('')}</tbody></table>
        ${trades.length?'':'<p>거래 내역이 없습니다.</p>'}
        ${history.length?`<hr><h2>이동 · 계약 · 상회 · 금융</h2><table class="activityBook"><thead><tr><th>처리 주</th><th>내역</th><th>처리 후 현지 현금</th></tr></thead>
        <tbody>${[...history].reverse().map(r=>`<tr><td>${r.orderWeek}</td><td>${r.action==='cancelPurchase'?'매입 취소 #'+r.cancelledReceipt+' · 환불 '+money(r.refund):r.action==='contract'?'시나리오 계약 수락':r.action==='counter'?(window.v44Banking?.fill(r,false)??'')+counter.summary(r):r.action==='business'?(r.companyFunds?research:firm).summary(r):r.action==='show'?community.summary(r):trips.summary(view,r)}</td><td>${cash(r.balance)}</td></tr>`).join('')}</tbody></table>`:''}</section>`
      byId('back').focus()
      return
    }
    const scenery=moving?null:atlas.scenery(view)
    const latest = trades.at(-1)
    const orderDesk=()=>`<h2>${icon('cart')} ${side==='sell'?'매도':'매입'} 주문</h2>
      ${selected?`<h3>${label(selected)}</h3>
      ${!view.story && side==='buy'?'<label><input id="useDeposit" type="checkbox"> 현금 부족분은 예금으로 결제</label>':''}
      ${view.story?'':'<div id="tradeBoard" role="status">거래 조건 확인 중…</div>'}<form><label for="qty">수량</label>
      <input id="qty" inputmode="numeric" pattern="[1-9][0-9]*" required value="1">
      ${button('preview','미리보기',!view.story)}</form>`:'거래할 상품이 없습니다.'}
      ${window.v44Places?.recent(view,latest,label,number,atlas)??''}`
    const local=side==='buy'?window.v44Places?.specialties(view.goods,atlas.products(view.node))??[]:[]
    const rows=side==='sell'?view.goods.filter(g=>g.holding>0):localOnly && local.length?local:view.goods
    const goods=market.html(rows,side==='buy')
    selected=market.chosen()
    stage.innerHTML = `<section class="paper listings"><div class="marketTabs"><h2>${icon('market')} ${window.v44Places?.marketName(stage.dataset.setting)??'시장 시세'}</h2>
      <button id="buyMode" aria-pressed="${side==='buy'}">매입</button>
      <button id="sellMode" aria-pressed="${side==='sell'}">매도 · 보유품</button>
      ${firstMarket()?'<button id="guide">첫 거래 안내</button>':''}</div>
      ${goods}</section>
      ${local.length?'<button id="marketSpecials" aria-pressed="'+localOnly+'">'+goodsIcon(local[0])+'특산품만</button>':''}
      ${stalls?.render(view,'market',null,scenery)??''}
      <section class="paper orderDesk">${orderDesk()}</section>`
    const bindDesk=()=>{
      if(byId('useDeposit'))byId('useDeposit').onchange=event=>showBoard(selected.good,event.target)
    }
    bindDesk()
    // The list picked another good while the player types or sorts: load its terms without taking the focus.
    market.bind(stage.querySelector('.listings'),()=>{
      selected=market.chosen()
      stage.querySelector('.orderDesk').innerHTML=orderDesk()
      bindDesk()
      const panel=byId('tradeBoard')
      if(!panel)return
      const {good}=selected
      byId('preview').disabled=true
      quiet=quiet.then(()=>panel.isConnected?fillBoard(good):null)
    })
    const target=byId(focus) ?? byId('item'+selected?.good) ?? byId('ledger')
    if(selected && !view.story) return showBoard(selected.good,target)
    target.focus()
  }

  function cancel(){
    const dialog = stage.querySelector('dialog')
    if (!dialog || busy) return
    dialog.close()
    dialog.remove()
    byId(restoreFocus)?.focus()
    quote = null
  }

  function confirmAction(title,content,action,origin='save',back='취소'){
    restoreFocus=origin
    const dialog = document.createElement('dialog')
    dialog.className = 'paper'
    dialog.setAttribute('aria-labelledby','question')
    dialog.innerHTML = `<h2 id="question">${title}</h2>${content}
      <div class="pagination">${button('cancel',back)}${action}</div>`
    dialog.oncancel = event=>{event.preventDefault();cancel()}
    stage.append(dialog)
    dialog.showModal()
    byId('cancel').focus()
  }

  function locals(here=view.settlement?.nodeKey){
    if(!here)return []
    const roster=view.story||view.large?window.worldPeople:window.localPeople
    return (roster??[]).filter(p=>p.scope
      ? here===p.scope || here.startsWith(p.scope+'r') || here.startsWith(p.scope+'c')
      : p.weeks[(view.week-1)%p.weeks.length]===here)
  }

  function encounterType(p){
    if(!view.story && !view.large)return p.weeks.length===1?'resident':'candidate'
    if(p.role==='채용')return 'candidate'
    // A matching address alone cannot grant an audience, contract or service.
    if(p.role==='지역 대표'||p.second||['089','101','103','106','108'].includes(p.id))return 'resident'
    return 'record'
  }

  function introductions(){
    const labels={resident:'주민에게 인사하기',candidate:'구직자 면담',record:'지역 기록 보기'}
    const cards=locals().sort((a,b)=>Number(encounterType(a)==='record')-Number(encounterType(b)==='record')).map(p=>`<button class="localCard" data-${encounterType(p)}="${p.id}">
      <img alt="" width="80" height="100" src="${extras.portrait('button',p.id)}">
      <span>${safe(p.name)} · ${safe(p.job)}<br><small>${labels[encounterType(p)]}</small></span></button>`).join('')
    confirmAction(view.week+'주차 · 현지 인물','<div class="localList">'+(cards||'이번 주에 만날 사람이 없습니다.')+'</div>','','locals','닫기')
  }

  function meet(person){
    if(person.second)request('greet',person)
    else conversation(person)
  }

  function conversation(person){
    const again=person.second && view.greetings?.[view.settlement.nodeKey]==='return'
    const record=encounterType(person)==='record'
    const scene=record?'지역 기록 · '+person.hint:again?person.reunion:person.scene
    byId('question').textContent=person.name+' · '+person.job
    stage.querySelector('.localList').innerHTML=`<div class="conversation">
      <img width="224" height="280" alt="" src="${extras.portrait('popup',person.id)}">
      <div>${scene?'<small>'+safe(scene)+'</small>':''}
      <p id="speech" tabindex="-1">${safe(record?person.condition:again?person.second:person.first)}</p></div></div>`
    byId('speech').focus()
  }

  function traded(r){
    if(!(r.qty>0))return labelText(r)+' 미체결 · 이번 주에 거래된 수량이 없습니다.'
    const short=window.v44Places?.partial(r,number)
    const amount=r.side==='sell'?'+'+money(r.total):money(-BigInt(r.total))
    if(short)return labelText(r)+' · '+short+' · '+amount
    return labelText(r)+' '+number(r.qty)+'개를 '+(r.side==='sell'?'팔아 ':'사서 ')+amount
  }

  async function request(op,args){
    if (busy || ['preview','previewBusiness','previewCounter'].includes(op) && byId(op)?.disabled) return
    busy = true
    root.inert = true
    const loadingView=travelScene(op)??loadingScreen(op)
    notice(op==='startLarge'?'5대륙을 준비하고 있습니다. 잠시 기다려 주세요…':op==='storyStart'?'시나리오 세계를 준비하고 있습니다. 몇 분이 걸릴 수 있습니다…':op==='storyResume'||op==='loadLarge'?'저장한 진행 내역을 복원하고 있습니다…':loadOps.includes(op)?'':'처리 중…')
    try {
      await quiet
      if(op==='community'){
        community.open(await port.rpc(op),args.region)
        communityOrigin=screen
        screen='community'
        root.inert=false
        render()
      } else if(op==='previewShow'){
        const payload=community.payload()
        const row=await port.rpc(op,payload)
        quote=payload
        notice('')
        root.inert=false
        confirmAction(community.action(row.kind),community.receipt(row),button('show',window.english?'Confirm and advance':'확정 후 다음 주로'),'previewShow')
      } else if(op==='research'){
        research.show(await port.rpc(op))
        screen='research'
        root.inert=false
        render()
      } else if(op==='splendour'){
        reports.showLadder(await port.rpc(op,args))
        root.inert=false
        render()
      } else if(op==='macroReports'){
        reports.showMacro(await port.rpc(op,args),args)
        root.inert=false
        render()
      } else if(op==='mapRoutes'){
        const {focus,...options}=args
        const choices=inSettlement(view)?await port.rpc(op,options):[]
        atlas.updatePlans(view,choices,options)
        root.inert=false
        render('',focus)
      } else if(op==='previewPlannedJourney'){
        const {destination}=atlas.repriceOptions()
        const payload={destination,order:extras.routeOrder(),guards:byId('guards').checked,insurance:byId('insurance').checked}
        const plan=await port.rpc(op,payload)
        quote=payload
        const names={cost:'최저 비용',time:'최단 시간',safety:'가장 안전'}
        notice('')
        root.inert=false
        const rows=payload.order.map(key=>plan.ways.find(row=>row.way===key))
        const ways=rows.map(row=>{
          const enabled=row.affordable && (!payload.insurance || row.insurable)
          const {paid,tolls}=trips.charges(view,row)
          const fees=[['기본 요금',row.baseFee],['운송',row.carriage],
            ['호위',row.guards,payload.guards],['보험',row.insurance,payload.insurance]]
            .filter(([,coins,selected=true])=>selected || BigInt(coins))
            .map(([name,coins])=>'<span>'+name+' '+money(coins)+'</span>').join(' · ')
          return '<section class="wayQuote" data-way="'+row.way+'">'+
            '<canvas hidden width="340" height="190" aria-hidden="true"></canvas>'+
            '<p><b>'+names[row.way]+'</b> · <strong><span>지불 합계</span> '+paid+'</strong>'+
            (row.way===plan.recommended?' · <strong>추천</strong>':'')+'<br>'+row.weeks+'주 · '+tripTiming(row.arrivalWeek)+
            (row.encounterChance==null?'':' · <span>조우 확률 '+trips.chance(row.encounterChance)+'</span>')+
            '<br>'+atlas.wallet(view,row.currency)+' · '+fees+trips.makerFees(row)+(tolls?'<br>통행료 '+tolls:'')+
            (!row.affordable?'<br>잔액 부족':'')+
            (payload.insurance&&!row.insurable?'<br>이 경로는 보험에 가입할 수 없습니다.':'')+
            '</p>'+button('journey-'+row.way,'이 경로로 출발',!enabled)+'</section>'
        }).join('')
        const route='<span>육로 전체 견적</span> <small><b>●</b> '+trips.site(view,view.node)+' → <b>◆</b> '+trips.site(view,destination)+'</small>'
        const note=plan.recommended===payload.order[0]?'':' <small>비용이나 위험의 차이가 작으면 동점으로 봅니다.</small>'
        confirmAction(route,extras.priorityField()+note+'<div id="ways">'+ways+'</div>','','previewPlannedJourney')
        const list=byId('ways')
        for(const [i,row] of rows.entries()){
          if(row.tiles?.length)atlas.drawWalk(list.children[i].querySelector('canvas'),row.tiles)
        }
        byId('routePriority').onchange=e=>{
          extras.setPriority(e.target.value)
          cancel()
          request(op,{reprice:true})
        }
        if(args?.reprice)byId('routePriority').focus()
      } else if(op==='tilesInReach'){
        const rows=await port.rpc(op,{guards:args?.guards??false})
        const guards=args?.guards??false
        quote={guards,available:rows.filter(row=>row.affordable),tile:args?.tile}
        notice('')
        root.inert=false
        stage.querySelector('dialog')?.remove()
        trips.walk(view,quote,confirmAction)
      } else if(op==='siteInfo'){
        const info=atlas.details(view,args)
        notice('')
        root.inert=false
        confirmAction(info.title,info.body,'','siteInfo','닫기')
      } else if(op==='greet'){
        view=await port.rpc(op,{nodeKey:view.settlement.nodeKey})
        notice('')
        root.inert=false
        conversation(args)
      } else if(op==='previewCounter'){
        const payload=counter.payload()
        const result=await port.rpc(op,payload)
        quote=payload
        notice('')
        root.inert=false
        const instant=!view.story && ['ConsignGoods','WithdrawConsignment'].includes(payload.op)
        confirmAction(payload.bank!=null?bankOrder(result)+' 확인':'업무 확인',counter.receipt(result,instant),button('counter',instant?'즉시 처리':'확정 후 다음 주로'),'previewCounter')
      } else if(op==='previewBusiness'){
        const payload=screen==='research'?research.payload():firm.payload(view)
        const result=await port.rpc(op,payload)
        quote=payload
        notice('')
        root.inert=false
        const instant=!view.story && payload.kind==='MoveCargo'
        confirmAction('상회 업무 확인',screen==='research'?research.receipt(result):firm.receipt(result,instant),button('business',instant?'즉시 이동':'확정 후 다음 주로'),'previewBusiness')
      } else if(op==='previewTravel'||op==='previewTake'){
        const travel=op==='previewTravel'
        const payload=travel?{destination:atlas.firstLeg(view),guards:byId('guards').checked,insurance:byId('insurance').checked}:trips.payload()
        if(!payload){notice('');return}
        const result=await port.rpc(op,payload)
        quote=payload
        notice('')
        root.inert=false
        if(travel && result.choices)confirmAction(window.english?'Choose a route':'육로·해로 비교',trips.compare(view,result.choices),'','depart')
        else if(travel) confirmAction('이동 견적',trips.fare(view,result),button('travel','출발 확정',!!result.refusal || !result.affordable),'depart')
        else confirmAction('계약 조건',trips.contract(view,result)+'<p><b>수락하면 한 주가 진행되며 임의 취소할 수 없습니다.</b></p>',button('take',trips.late(view,result)?'그래도 수락':'계약 수락'),'previewTake')
      } else if (op==='preview') {
        const qty=Number(byId('qty').value)
        if(!Number.isInteger(qty)||qty<1||qty>2_147_483_647)throw Error('수량은 1부터 2,147,483,647 사이의 정수로 입력하세요.')
        const order = {good:selected.good,qty}
        if(side==='sell') order.side='sell'
        else if(byId('useDeposit')?.checked) order.payFromDeposit=true
        const row = await port.rpc(op,order)
        quote = order
        notice('')
        confirmAction(direction(row)+' 미리보기',receipt(row,true)+(order.payFromDeposit?'<p>현금 부족분은 예금에서 지불합니다.</p>':'')+(view.story?'<p>주문하면 다음 주로 넘어갑니다.</p>':'<p>이번 주에 바로 거래합니다.</p>'),button(side,view.story?'주문 후 다음 주로':'주문 확정'),'preview')
      } else {
        const previousEvents=view?.story?.events.length??0
        const payload=op==='save'?{itinerary:atlas.itinerary()}:['buy','sell','travel','take','business','counter','show'].includes(op)?quote:args
        const before={cash:view?.balance,rows:view?.ledger.length}
        const reply = await port.rpc(op,payload)
        // Commit a different course only after the engine accepts departure.
        if(op==='travel')atlas.pin(view)
        if(op==='plannedJourney'||op==='walkTiles')atlas.clearTrip()
        view = reply.outcome ? reply.view : reply
        const loading=loadOps.includes(op)
        if(loading){
          notice('지형과 교역로를 배치하고 있습니다…')
          if(!view.story && !view.journey.active && view.atlas.routes.some(r=>r.from===view.node && r.terrain===3)){
            new Image().src=atlas.vessel(view,3)
          }
          await atlas.prepare(view,port)
          extras.cast.open(op,byId('newSpecies')?.value)
        }
        if(loading||['travel','plannedJourney','walkTiles','leaveGoods','wait','advance'].includes(op)){
          screen='map'
          atlas.reset()
          side='buy'
          market.reset()
        }
        let arrival=''
        if(op!=='save'){
          atlas.select(null)
          await atlas.refresh(view,port)
          arrival=await atlas.follow(view,port,loading)
        }
        const last=view.ledger.at(-1)
        if(op==='business' && last.companyFunds){
          screen='company'
          firm.reset()
        } else if(op==='business')firm.after(view,last)
        let status=op==='show'?community.summary(last):op==='counter'&&last.companyTrade?counter.companyNotice(last.companyTrade):op==='walkTiles'?'이동을 장부에 기록했습니다.':op==='leaveGoods'?'버린 화물을 장부에 기록했습니다.':op==='counter'&&last.shareSale?counter.saleNotice(last.shareSale):op==='counter'&&last.bank!=null?bankOrder(last)+' 처리 결과를 장부에 기록했습니다.':op==='counter'?last.title+' 처리 완료 · 장부에서 결과를 확인하세요.':op==='business'?(last.companyFunds?research:firm).summary(last):last && (['take','travel','plannedJourney','wait','advance'].includes(op) || (['buy','sell'].includes(op) && last.closedLot!=null))?trips.summary(view,last,Boolean(arrival)):''
        if(!loading && view.ledger.length>before.rows && last.settlements?.length)status=settlements.notice(view,last)
        if(op==='show'){
          try{community.refresh(await port.rpc('community'))}
          catch{
            screen='city'
            status+=window.english?' · Reopen the report for new figures.':' · 지역 현황을 다시 열어 최신 수치를 확인하세요.'
          }
        }
        if(op==='save'){
          if(view.story)hasStory=true
          else if(view.large)hasLarge=true
          else hasSlot=true
        }
        if(view.story && (view.story.ended || op==='storyStart'||op==='storyResume'||op==='contract'||view.story.events.length>previousEvents))screen='story'
        quote = null
        const trade=['buy','sell'].includes(op)
        const landed=!loading && view.ledger.length>before.rows && last.events?.find(e=>e.kind==='arrival')
        await loadingView.settle([number(view.week)+'주차',view.journey.active?view.journey.remaining+'주 남음':'',
          ['travel','plannedJourney'].includes(op)?'출발 비용 '+money(last.departureCost)+' · 통행증 '+money(last.toll):''].filter(Boolean).join(' · '))
        if(landed && !loadingView.skipped)await moments.arrive({
          name:trips.site(view,landed.destination),week:landed.week,next:view.week,
          first:!trips.visited(view,landed.destination,before.rows),
          backdrop:landed.destination===view.node && inSettlement(view)?box=>atlas.scenery(view,box):null
        })
        loadingView.clear()
        const origin=trade && stage.querySelector('.orderDesk')?.getBoundingClientRect()
        root.inert = false
        const lookStored=op!=='save'||extras.cast.save()
        const drawn=render([arrival,trade?traded(last):'',trade && last.closedLot==null?'':status].filter(Boolean).join(' · ') || ({cancelPurchase:'매입을 취소했습니다.',save:lookStored?'저장했습니다.':'게임은 저장했지만 이 기기에 인물 외형을 남기지 못했습니다.',load:'저장 기록을 불러왔습니다.',loadLarge:'대형 저장 기록을 불러왔습니다.'})[op])
        if(trade && last.qty>0)moments.trade({side:last.side,total:last.total,from:before.cash,to:view.balance,origin,
          held:stage.querySelector('#item'+last.good+'>:last-child')??stage.querySelector('.lastTrade')})
        else {
          moments.stop()
          if(trade)moments.refuse()
        }
        await drawn
        if(op==='counter' && last.bank!=null){
          confirmAction(bankOrder(last)+' 처리 결과',counter.bankResult(last),'',byId('privateBank')?'privateBank':byId('bankOrder')?'bankOrder':'group','닫기')
        }
      }
    } catch(error){
      await loadingView.settle()
      loadingView.clear()
      busy = false
      root.inert = false
      if(op==='mapRoutes'){
        atlas.updatePlans(view,[],args)
        render('',args.focus)
      }
      if(['preview','buy','sell'].includes(op))moments.refuse()
      cancel()
      notice(error?.message || '요청을 처리하지 못했습니다.')
      const invalid=op==='previewCounter' && stage.querySelector('#units[aria-invalid="true"]')
      if(invalid){
        invalid.setAttribute('aria-errormessage','notice')
        invalid.focus()
      }else byId(({previewShow:'exhibitUnits',show:'previewShow',previewTake:'qty',previewTravel:'depart',wait:'waitRoad',previewCounter:'previewCounter',counter:'previewCounter',preview:'qty',buy:'preview',sell:'preview'})[op] ?? op)?.focus()
    } finally {
      loadingView.clear()
      busy = false
      root.inert = false
    }
  }
  root.onsubmit = event=>{event.preventDefault();request(screen==='community'?'previewShow':screen==='services'?'previewCounter':['company','research'].includes(screen)?'previewBusiness':screen==='board'?'previewTake':'preview')}
  document.onkeydown = event=>{
    if(event.defaultPrevented||event.isComposing||event.keyCode===229||busy||stage.querySelector('dialog[open]'))return
    if(event.repeat && ['Enter','Escape','F1','F2','F10'].includes(event.key)){event.preventDefault();return}
    if(event.key==='F3'){event.preventDefault();if(!event.repeat)guide();return}
    const shortcut={F1:'ask',F2:'insights',F10:'settings'}[event.key]
    if(shortcut){event.preventDefault();byId(shortcut)?.click();return}
    if(event.key!=='Escape')return
    if(screen==='stories'){title('stories');return}
    if(!view || (screen==='story' && view.story?.ended))return
    if(screen==='insights' && byId('closeMacroReports')) byId('closeMacroReports').click()
    else if(screen==='insights') {screen=reportOrigin;render('',reportFocus)}
    else if(screen==='services' && counter.back?.(!!serviceOrigin))render('','localBanks')
    else if(screen==='services' && serviceOrigin){screen='city';render('',serviceOrigin)}
    else if(screen==='ledger') {screen=returnTo;render('','ledger')}
    else if(screen==='community')byId('returnCommunity').click()
    else if(screen==='research') {screen='company';render('','research')}
    else if(screen==='company' && doorOrigin) {screen=doorOrigin.screen;render('',doorOrigin.id)}
    else if(screen==='map' && atlas.destination()!=null && !view.journey.active){atlas.select(null);render('','siteSearch')}
    else if(screen==='map') {atlas.reset();render()}
    else {screen=screen==='market'?'city':'map';render()}
  }
  root.addEventListener('focusin',({target})=>{
    if(target.matches('.frontage [data-facility]'))target.scrollIntoView({block:'nearest',inline:'nearest'})
  })
  root.addEventListener('input',({target})=>{
    if(screen!=='services')return
    const units=byId('units')
    if(units?.ariaInvalid!=='true')return
    if(target===units){
      if(window.v44Money.parse(units.value,units.dataset.moneyMinimum)==null)return
    }else if(!['choice','bankOrder','group','privateBank'].includes(target.id))return
    units.removeAttribute('aria-invalid')
    units.removeAttribute('aria-errormessage')
    notice('')
  })
  root.addEventListener('change',event=>{
    if(event.target.id==='species')stalls?.refresh()
    if(screen==='map' && ['guards','insurance'].includes(event.target.id)){
      request('mapRoutes',{...atlas.repriceOptions(),guards:byId('guards').checked,
        insurance:byId('insurance').checked,focus:event.target.id})
    }
  })
  root.onclick = event=>{
    const target = event.target.closest('button')
    if (busy || !target || target.disabled) return
    const id = target.id
    if(id==='start'||id==='startLarge'){request(id,{startEra:Number(byId('startEra').value)});return}
    if(id==='previewPlannedJourney'||id==='tilesInReach'){request(id);return}
    if(id.startsWith('journey-')){request('plannedJourney',{...quote,way:id.slice(8)});return}
    if(id==='travel-land'||id==='travel-water'){quote={...quote,way:id.slice(7)};request('travel');return}
    if(id==='walkGuards'){request('tilesInReach',{guards:!quote.guards,tile:quote.tile});return}
    if(id==='walkTiles'){
      const row=quote.available[Number(byId('walkTile').value)]
      if(row && row.tile===quote.tile)request(id,{tiles:row.way,guards:quote.guards})
      return
    }
    if(id==='discardRoad'){
      const good=Number(byId('roadCargo').value)
      const quantity=Number(byId('roadQty').value)
      const row=view.journey.roadCargo.find(row=>row.good===good)
      if(!row || !Number.isSafeInteger(quantity) || quantity<1 || quantity>row.quantity){
        notice('보유 화물 안에서 버릴 수량을 입력해 주세요.')
        return
      }
      quote={good,quantity}
      confirmAction('화물을 버릴까요?','<p>'+label(row)+' '+quantity+
        '개를 되찾을 수 없습니다. 확정하면 한 주가 진행됩니다.</p>',button('leaveGoods','버리기 확정'),id)
      return
    }
    if(id==='leaveGoods'){request(id,quote);return}
    if(id==='pinRoute'){atlas.pin(view);render('경로를 유지합니다.','depart');return}
    if(id==='resumeRoute'){atlas.resume(view);render('','depart');return}
    if(id==='reprice'){request('mapRoutes',{...atlas.repriceOptions(),focus:id});return}
    if(id==='endRoute'){atlas.clearTrip();atlas.select(null);render('경로 안내를 종료했습니다.','siteSearch');return}
    if(target.hasAttribute('data-plan')){
      atlas.choose(Number(target.dataset.plan))
      render('',id)
      return
    }
    if(id==='siteInfo'){request('siteInfo',Number(target.dataset.site));return}
    if(id==='harvest'){
      const book=window.v44Places.harvest(view,label,goodsIcon,atlas.harvest)
      if(book)confirmAction(atlas.place(view.city)+' · '+window.v44Places.harvestTitle(),book,'',id,'닫기')
      return
    }
    if(id==='locals'){introductions();return}
    if(stalls?.click(target))return
    const localId=target.dataset.resident||target.dataset.candidate||target.dataset.record
    if(localId && screen==='city'){
      const person=locals().find(p=>p.id===localId)
      if(person)meet(person)
      return
    }
    if(id.startsWith('undoBuy') || id.startsWith('receiptRow')){
      showReceipt(Number(id.replace(/^(undoBuy|receiptRow)/,'')),id)
      return
    }
    if(id==='cancelPurchase'){request(id,quote);return}
    if(id==='guide'){guide();return}
    if(id==='settings'){extras.settings();return}
    if(id==='ask'){extras.advice(screen,view);return}
    if(id==='stories'){
      screen='stories'
      stage.dataset.view='stories'
      story.menu()
      byId('storyResume').disabled=!hasStory
      if(!hasStory)notice(hasStory==null?'시나리오 저장 칸을 확인할 수 없습니다.':'이어 할 시나리오가 없습니다.')
      return
    }
    if(id==='storyBack'||id==='confirmedHome'){title(id==='storyBack'?'stories':undefined);return}
    if(id==='home'||id==='title'){
      confirmAction('처음으로 돌아갈까요?','<p>저장하지 않은 진행 내역은 사라집니다.</p>',button('confirmedHome','처음으로'),id)
      return
    }
    if(target.dataset.story){request('storyStart',{id:Number(target.dataset.story)});return}
    if(id==='storyResume'){request('storyResume');return}
    if(target.dataset.contract){
      quote={contract:target.dataset.contract}
      confirmAction('납품 계약 수락','<p>이 시나리오의 납품 계약을 수락할까요?</p>',button('acceptStory','수락'),'objectives')
      return
    }
    if(id==='acceptStory'){request('contract',quote);return}
    if(id==='objectives'){screen='story';render();return}
    if(id==='routePrices'){
      reportOrigin=screen
      reportFocus=id
      screen='insights'
      reports.market(Number(target.dataset.market))
      render()
      return
    }
    if((id==='community'||id==='areaReport')&&!view.story){request('community',{region:Number(target.dataset.region)});return}
    if(id==='returnCommunity'){screen=communityOrigin;render('',screen==='city'?'community':'areaReport');return}
    if(id==='research' && screen==='company' && !view.story){request('research');return}
    if(id==='insights'){if(screen!=='insights'){reportOrigin=screen;reportFocus=id}screen='insights';reports.reset();render();return}
    if(screen==='insights'&&reports.click(target)){render();return}
    if(screen==='insights' && id==='splendourStatistics'){request('splendour');return}
    if(screen==='insights'&&(id==='macroReports'||id==='statistics')){request('macroReports',{charts:id==='statistics'});return}
    if(id==='services'||screen==='city' && target.closest('.localStops')){
      serviceOrigin=id==='services'?null:id
      counter.reset()
      if(serviceOrigin)counter.click(target,view)
      screen='services'
      render()
    } else if((screen==='city'||screen==='company') && target.hasAttribute('data-step')){
      const strip=stage.querySelector('.frontage>div')
      strip.scrollBy({left:Number(target.dataset.step)*strip.clientWidth})
    } else if((screen==='city'||screen==='services'||screen==='company'&&target.closest('.frontage')) && target.hasAttribute('data-facility')){
      const facility=Number(target.dataset.facility)
      const f=view.holdings?.facilities.find(row=>row.id===facility && row.node===view.node)
      if(screen!=='services' && !(f?.owned || f?.claim || f?.ask!=null))return
      if(screen!=='company')doorOrigin={screen,id}
      firm.reset(f?.owned?'owned':f?.claim?'claims':'offers',facility)
      screen='company'
      render()
    } else if(screen==='services' && counter.click(target,view)) render('',target.dataset.task?'choice':id==='openOffice'?'bankOrder':id==='closeOffices'?'localBanks':'group')
    else if(id==='company'){
      doorOrigin=null
      firm.reset()
      screen='company'
      render()
    } else if(screen==='company' && firm.click(target)) render()
    else if(id==='waitRoad'){
      const arrival=view.journey.active?' 도착 예정일이 '+(view.journey.arrivalWeek+1)+'주차로 늦춰집니다.':''
      confirmAction('한 주 대기','<p>이번 주에는 이동하지 않습니다.'+arrival+'</p>',button('wait','대기 확정'),id)
    } else if(id==='nextWeek'||id==='continueTrip'){
      confirmAction('한 주 진행',`<p>${view.week}주차를 마칩니다. 이동과 납품, 계약 기한이 처리됩니다.</p>`,button('advance','진행 확정'),id)
    } else if(id==='depart') request('previewTravel')
    else if(id==='board'||id==='boardClearGuild'||target.hasAttribute('data-requests-for')){
      screen='board'
      trips.reset(Number(target.dataset.requestsFor))
      render('',id==='boardClearGuild'?'listSearch':undefined)
    } else if(target.hasAttribute('data-request')){
      trips.select(Number(target.dataset.request))
      render('','qty')
      byId('qty')?.select()
    } else if(id==='destination'){
      const id=trips.target(view)
      screen='map'
      atlas.reset()
      if(id!==view.node) return request('mapRoutes',{destination:id})
      render()
    } else if(target.hasAttribute('data-node')){
      if(screen==='map')atlas.remember(target.id)
      const site=Number(target.dataset.node)
      screen='map'
      if(site===view.node && inSettlement(view)){
        if(target.hasAttribute('data-ship-dock'))atlas.reset()
        else screen='city'
      }
      else return request('mapRoutes',{destination:site})
      render()
    } else if(['map','city','market','ledger','back'].includes(id)){
      if(id==='ledger') returnTo=screen
      if(id!=='back') atlas.reset()
      if(id==='market'){localOnly=false;market.reset()}
      if(id==='map')atlas.resume(view)
      screen=id==='back'?returnTo:id
      render('',id==='back'?'ledger':undefined)
    } else if(['closeRoute','locate','smaller','larger'].includes(id)){
      if(id==='locate') atlas.reset()
      else if(id==='closeRoute') atlas.select(null)
      else atlas.scale(id==='larger'?0.5:-0.5)
      render('',id==='closeRoute'?'siteSearch':id)
    } else if(id==='older'||id==='more'){
      atlas.page(id==='older'?-1:1)
      render('',id)
    } else if(id==='buyMode'||id==='sellMode'||id==='marketSpecials'){
      localOnly=id==='marketSpecials' && !localOnly
      side=id==='sellMode'?'sell':'buy'
      market.reset(false)
      render('',id)
    } else if (target.hasAttribute('data-good')) {
      market.choose(Number(target.dataset.good))
      render('','qty')
      byId('qty').select()
    } else if (id==='cancel') cancel()
    else if (id==='save' && (view.story?hasStory:view.large?hasLarge:hasSlot)===null) notice('저장 칸을 확인할 수 없어 저장하지 않았습니다.')
    else if (id==='save' && (view.story?hasStory:view.large?hasLarge:hasSlot)) confirmAction('저장 기록을 덮어쓸까요?','<p>통합판 '+(view.story?'시나리오':view.large?'대형 자유':'일반 자유')+' 기록이 교체됩니다.</p>',button('replace','덮어쓰기'))
    else if (['load','loadLarge','buy','sell','travel','take','wait','advance','business','counter','show','save','replace','view'].includes(id)) request(id==='replace'?'save':id)
  }
})()

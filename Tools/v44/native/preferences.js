function createPreferences({stage,button,byId}){
  const people={
    beatrice:['베아트리스','상회 대표','상회의 출자금과 개인 지갑은 따로 관리해요. 설립 전에 본사 위치와 출자금을 확인하세요.'],
    jena:['제나','면허 담당자','품목 면허와 국외 운송용 교역 면허는 용도가 달라요. 출발 전에 목적지의 조건부터 확인하세요.'],
    rina:['리나','회계사','매도액 전체가 이익은 아니에요. 매입 원가와 수수료, 여비까지 함께 확인하세요.'],
    monica:['모니카','경매인','입찰만으로 소유권이 넘어오지는 않아요. 현지 경매의 최소 금액과 내 입찰액부터 비교하세요.'],
    betty:['베티','은행원','예금에 공매도 증거금이 포함될 수 있어요. 인출 전에 예금과 대출 상환액을 확인하세요.'],
    bonnie:['보니','창고지기','수레와 창고 사이에서 옮길 때는 빈 공간이 중요해요. 실제로 옮긴 수량은 장부에서 확인하세요.'],
    greta:['그레타','공방 주인','시설을 고르면 운영 방식과 의뢰 게시 여부를 바꿀 수 있어요. 운영비 입금과 확장은 현지에서 가능해요.'],
    noah:['노아','길잡이','목적지까지 몇 주가 걸리는지 확인하세요. 지도에서 견적을 내면 첫 구간에 필요한 비용을 볼 수 있어요.'],
    karin:['카린','증권 중개인','거래소에 나온 수량과 보유 수량을 구분하세요. 표시된 단가는 체결을 보장하지 않아요.'],
    chloe:['클로에','길드 접수원','의뢰를 수락하면 한 주가 흘러요. 마감 주와 이동 시간을 확인하고 보증금을 준비하세요.']
  }
  const advisorIds={beatrice:'090',jena:'093',rina:'026',monica:'084',betty:'080',bonnie:'052',greta:'105',noah:'056',karin:'081',chloe:'075'}
  const cast=createPortraits()
  const priorities=['cost,time,safety','cost,safety,time','time,cost,safety',
    'time,safety,cost','safety,cost,time','safety,time,cost']
  const state={music:0,effects:20,language:'ko',routePriority:priorities[0],motion:!matchMedia('(prefers-reduced-motion: reduce)').matches}
  try{
    const saved=JSON.parse(localStorage.getItem('v44-plan4-options')||'{}')
    for(const key of ['effects','music']){
      if(Number.isFinite(saved[key]))state[key]=Math.max(0,Math.min(100,saved[key]))
    }
    if(saved.language==='en')state.language='en'
    if(priorities.includes(saved.routePriority))state.routePriority=saved.routePriority
    if(typeof saved.motion==='boolean')state.motion=saved.motion
    cast.migrate(saved.species)
  }catch{}
  function persist(){
    document.body.classList.toggle('still',!state.motion)
    try{localStorage.setItem('v44-plan4-options',JSON.stringify(state))}catch{}
  }
  persist()
  window.__TAURI__?.core.invoke('title_window',{english:!!window.english}).catch(()=>{})
  let audio,timer,tick=0
  function tone(hz,length,level,wait=0){
    if(!level||!window.AudioContext)return
    audio??=new AudioContext()
    if(audio.state==='suspended') audio.resume().catch(()=>{})
    const osc=audio.createOscillator(),gain=audio.createGain(),t=audio.currentTime+wait
    osc.frequency.value=hz
    gain.gain.setValueAtTime(0,t)
    gain.gain.linearRampToValueAtTime(level/1200,t+.015)
    gain.gain.exponentialRampToValueAtTime(.00001,t+length)
    osc.connect(gain).connect(audio.destination)
    osc.start(t)
    osc.stop(t+length)
  }
  const melody=[50,57,62,65,64,57,60,57,46,53,58,62,65,62,60,53,48,55,60,64,67,62,64,55,45,52,57,60,64,60,57,52]
  function music(){
    if(timer||!state.music)return
    const play=()=>{
      if(!state.music){clearInterval(timer);timer=null;return}
      if(document.hidden)return
      const hz=440*2**((melody[tick%melody.length]-69)/12)
      tone(hz,1.2,state.music)
      if(tick%8===0)tone(hz/2,2.7,state.music*.7)
      tick++
    }
    play()
    timer=setInterval(play,390)
  }
  document.addEventListener('click',e=>{
    if(!e.target.closest('button'))return
    music()
    tone(e.target.closest('button').id==='cancel'?294:523,.12,state.effects)
  },true)
  function popup(content){
    const d=document.createElement('dialog')
    d.className='paper extras'
    d.innerHTML=content+'<div class="pagination">'+button('dismiss','닫기')+'</div>'
    d.setAttribute('aria-labelledby','extraTitle')
    const origin=document.activeElement
    function dismiss(){
      d.close()
      d.remove()
      if(origin?.isConnected)origin.focus()
      else if(origin?.id)byId(origin.id)?.focus()
    }
    d.oncancel=event=>{event.preventDefault();dismiss()}
    stage.append(d)
    d.querySelector('#dismiss').onclick=dismiss
    d.showModal()
    return d
  }
  const portrait=cast.portrait
  function advice(screen,v){
    const section=stage.dataset.department==='bank'||stage.dataset.department==='private'?'1':byId('group')?.value
    const who=screen==='company'?(byId('overview')?.getAttribute('aria-pressed')==='true'?'beatrice':byId('operation')?.value==='MoveCargo'?'bonnie':'greta'):
      screen==='services'?['chloe','betty','greta','jena','monica','karin','karin','rina','noah','betty'][Number(section)]:
      screen==='board'?'chloe':screen==='map'||screen==='city'?'noah':'rina'
    const [name,role,hint]=people[who]??people.rina
    const extra=screen==='story'?(
      v.story.ended?'마지막 결산에서 비용과 수익을 대조해 보세요.':
      v.story.contracts.some(c=>c.accepted&&!c.delivered&&!c.expired)?'수락한 계약의 목적지와 마감 주를 먼저 확인하세요.':'목표에 표시된 기간은 세계 주차와 별도로 계산해요.'
    ):screen==='map'&&v.journey.active?'이동이 끝날 때까지 '+v.journey.remaining+'회 남았어요.':
      screen==='insights'&&byId('statMetric')?'표에서 기준 기간을 확인하세요. 공표 주차는 그 수치를 처음 읽을 수 있는 때예요.':
      screen==='services'&&(stage.querySelector('.postOffice')||byId('office-post')?.getAttribute('aria-pressed')==='true')?'우편환은 수수료까지 확인하세요. 다음 주부터 목적지 우체국에서 받을 수 있어요.':
      screen==='insights'?'거래 요약에서 매입 지출과 판매 수령액을 따로 볼 수 있어요.':hint
    popup(`<div class="advice"><img alt="${name}" src="${portrait('popup',advisorIds[who]??advisorIds.rina)}"><div>
      <small>${role}</small><h2 id="extraTitle">${name}</h2><p>${extra}</p>
      <small>${v.week}주차 · 현지 현금 ${window.v44Money.cash(v.balance)}</small></div></div>`)
  }
  function guide(market){
    const pages=[
      ['noah','첫 거래를 준비하려면','월드맵에서 현재지 들어가기를 누르고 시장을 여세요. 상품을 골라 한 개부터 가격과 수수료를 확인해 보세요.','견적만 확인하고 취소하면 자금은 그대로예요.'],
      ['rina','이익을 확인하려면','매입한 상품은 매입 수요가 있는 시장에서 팔 수 있어요. 가격표에 적힌 시세와 실제 주문 견적을 비교해 보세요.','거래 장부에서 매입비와 운송비를 함께 확인하세요. 판매 수령액 전체가 이익은 아니에요.'],
      ['chloe','의뢰를 마치려면','납품 의뢰에서 목적지와 기한을 먼저 살펴보세요. 수락할 때 보증금이 필요해요.','필요한 등급과 수량을 수레에 싣고 마감 전에 도착하세요. 경로가 여러 구간이면 매번 다음 길을 선택하세요.'],
      ['betty','상회와 자금을 관리하려면','개인 지갑, 은행 예금, 상회 자금은 따로 관리해요. 업무·금융의 자산·부채에서 내역을 확인하세요.','대상 목록이 비었다면 해당 업무의 이용 조건을 확인하세요. 공매도에는 거래 이력과 증거금이 필요해요.'],
      ['karin','기록을 남기려면','일반 자유·대형 자유·시나리오에 한 칸씩 있어요. 모든 장이 한 칸을 공유해요.','F1 상담 · F2 자료실 · F3 길잡이 · F10 설정 · Esc 복귀']
    ]
    if(market){
      const cancelled=new Set(market.ledger.filter(r=>r.action==='cancelPurchase').map(r=>r.cancelledReceipt))
      const bought=market.ledger.some(r=>!r.action && r.side!=='sell' && r.qty>0 && !cancelled.has(r.receipt))
      pages[0]=['noah',bought?'매입한 상품을 팔려면':'첫 거래를 준비하려면',
        bought?'수요가 있는 곳에서 매도 · 보유품을 누르세요. 수량을 적고 미리보기에서 받을 금액을 확인하세요.':'재고가 있는 상품을 고르고 수량을 적으세요. 미리보기에서 체결 수량과 수수료, 지불액을 확인하세요.',
        market.story?'주문을 확정하면 한 주가 지나갑니다. 미리보기만 닫으면 시간이 흐르지 않아요.':'확정 즉시 거래됩니다. 이번 주에 산 상품은 영수증에서 전체 취소가 가능한지 확인하세요.']
    }
    let index=0
    const d=popup('<div class="advice" id="guideBody" aria-live="polite"></div><div class="pagination">'+button('guidePrev','이전')+'<span id="guideCount"></span>'+button('guideNext','다음')+'</div>')
    function draw(){
      const [who,title,intro,hint]=pages[index]
      byId('guideBody').innerHTML='<img src="'+portrait('popup',advisorIds[who])+'" alt="'+people[who][0]+'"><div><small>상단 길잡이 · '+people[who][0]+'</small><h2 id="extraTitle">'+title+'</h2><p>'+intro+'</p><p>'+hint+'</p></div>'
      byId('guideCount').textContent=(index+1)+' / '+pages.length
      byId('guidePrev').disabled=index===0
      byId('guideNext').disabled=index===pages.length-1
      if(!d.contains(document.activeElement))byId('dismiss').focus()
    }
    byId('guidePrev').onclick=()=>{if(index>0)index--;draw()}
    byId('guideNext').onclick=()=>{if(index<pages.length-1)index++;draw()}
    draw()
    byId('guideNext').focus()
  }
  function priorityField(){
    const names={cost:'비용',time:'시간',safety:'안전'}
    return '<label>육로 추천 순서 <select id="routePriority">'+priorities.map(order=>
      '<option value="'+order+'"'+(order===state.routePriority?' selected':'')+'>'+
      order.split(',').map(key=>names[key]).join(' → ')+'</option>').join('')+'</select></label>'
  }
  function setPriority(value){
    if(!priorities.includes(value))return
    state.routePriority=value
    persist()
  }
  function settings(){
    const slider=(key,title)=>`<label>${title}<input type="range" min="0" max="100" value="${Number(state[key])}" id="${key}"><output>${Number(state[key])}%</output></label>`
    const d=popup(`<h2 id="extraTitle">환경 설정</h2>${slider('music','배경 음악')}${slider('effects','효과음')}
      <label>화면 전환 효과<input id="animation" type="checkbox" ${state.motion?'checked':''}></label>
      ${cast.field('species')}${priorityField()}
      <label>언어<select id="language"><option value="ko">한국어</option><option value="en">English</option></select></label>
      <label>화면 크기<select id="display"><option value="">선택하세요</option><option value="1280">1280 × 720</option>
      <option value="1600">1600 × 900</option><option value="1920">1920 × 1080</option><option value="0">전체 화면</option></select></label>
      <p>Tab 이동 · Enter 선택 · Esc 복귀<br>F1 상담 · F2 자료실 · F3 길잡이 · F10 설정</p><small role="status"></small>`)
    for(const key of ['music','effects']) byId(key).oninput=e=>{
      state[key]=Number(e.target.value)
      e.target.nextElementSibling.value=state[key]+'%'
      persist()
      if(key==='music')music()
      else tone(440,.14,state.effects)
    }
    cast.bind(stage,'species')
    byId('routePriority').onchange=e=>setPriority(e.target.value)
    byId('language').value=state.language
    byId('language').onchange=e=>{
      state.language=e.target.value
      persist()
      // Reloading in play would drop unsaved progress.
      if(stage.dataset.view==='start')location.reload()
      else d.querySelector('small').textContent='다음에 게임을 켤 때 적용됩니다.'
    }
    byId('animation').onchange=e=>{state.motion=e.target.checked;persist()}
    byId('display').onchange=async e=>{
      if(!e.target.value)return
      try{
        await window.__TAURI__.core.invoke('resize_window',{width:Number(e.target.value)})
        d.querySelector('small').textContent='화면 크기를 적용했습니다.'
      }catch{d.querySelector('small').textContent='화면 크기를 적용하지 못했습니다.'}
    }
  }
  return {settings,advice,guide,portrait,cast,priorityField,setPriority,routeOrder:()=>state.routePriority.split(','),
    // [pitch, length, wait] in Hz and seconds; follows the sound effects setting.
    chime(notes){for(const [hz,length,wait] of notes)tone(hz,length,state.effects,wait)}}
}

(() => {
  let origin, target, lastGate, query = '', page = 0, guards = false, insurance = false, busy = false
  const terrain = ['도로', '산길', '강', '바다']
  const name = id => S.map.nodes[id].name.replace('Aurelia','아우렐리아').replace('Borealis','보레알리스').replace(' City ',' 도시 ').replace(' Village ',' 마을 ')
  const label = id => esc43(name(id))
  const direct = () => S.map.routes.filter(r => r.from === S.purse.node)
  const route = id => direct().find(r => r.to === id)
  const moving = () => S.purse.travel_destination >= 0
  const button = (text, action, disabled = false) =>
    `<button class="btn" onclick="${action}" ${disabled ? 'disabled' : ''}>${text}</button>`
  const filtered = gate => {
    const key = s => s.normalize().replace(/\s/g,'').toLowerCase()
    return S.map.nodes.filter(n => n.level >= 3 && (!gate || route(n.id)) &&
      key(name(n.id)+' '+n.name+' '+n.key).includes(key(query)))
      .sort((a,b) => Number(!!route(b.id))-Number(!!route(a.id)))
  }
  function results(gate) {
    const nodes = filtered(gate)
    const last = Math.max(0,Math.ceil(nodes.length/5)-1)
    page = Math.min(last,Math.max(0,page))
    const rows = nodes.slice(page*5,page*5+5).map(({id,level}) => {
      const r = route(id)
      return `<button class="m43row" aria-pressed="${target===id}" data-stop="${id}" onclick="mapUI43.pick(${id},this)">
        <img alt="" src="assets/map/towns/${level===3?'city':'village'}.png">
        <span>${label(id)}</span><b>${id===origin?'현 위치':r?terrain[r.terrain]+' · '+r.turns+'주':'직행 없음'}</b></button>`
    }).join('')
    return `<div class="m43rows">${rows || '일치하는 목적지가 없습니다.'}</div>
      <div class="m43bar">${button('이전','mapUI43.flip(-1)',!page)} ${page+1} / ${last+1} ${button('다음','mapUI43.flip(1)',page===last)}</div>`
  }
  function atlas() {
    // The engine supplies a hierarchy, without coordinates. Group villages around their city.
    const {nodes,routes} = S.map
    const positions = new Map()
    const parent = id => nodes[id].level===3 ? id : nodes[id].parent
    const cityIds = new Set([parent(origin),parent(target)])
    for(const r of direct()) cityIds.add(parent(r.to))
    const all = nodes.filter(n=>n.level===3)
    if(all.length>8) for(const r of routes) if(parent(r.from)===parent(target)) cityIds.add(parent(r.to))
    const cities = all.length<=8 ? all : [...cityIds].slice(0,8).map(i=>nodes[i])
    const cols=Math.ceil(cities.length/2)
    cities.forEach((city,i)=>{
      const x = (Math.floor(i/2)+.5)*992/cols, y = 149 + i%2*300
      positions.set(city.id,[x,y])
      const villages = nodes.filter(n=>n.parent===city.id && n.level===4)
      villages.forEach((v,j)=>{
        const angle = 2*Math.PI*j/villages.length + Math.PI/4
        positions.set(v.id,[x+97*Math.cos(angle),y+95*Math.sin(angle)])
      })
    })
    const tiles=[]
    for(let j=0;j<7;j++)for(let i=0;i<9;i++){
      const idx=(i*7+j*19+i*j)%9
      if(idx>4)continue
      const sprite=['flowers','copse','orchard','flowers','wheatland'][idx]
      tiles.push('<img alt="" style="left:'+(i*116+15)+'px;top:'+(j*97+9)+'px;opacity:.76" width="'+(sprite==='flowers'?26:58)+'" src="'+files['assets/map/details/'+sprite+'.png']+'">')
    }
    const seen=new Set(), lines=[]
    for(const r of routes){
      if(!positions.has(r.from)||!positions.has(r.to))continue
      const key=[r.from,r.to].sort().join('-')
      if(seen.has(key))continue
      seen.add(key)
      const [x,y]=positions.get(r.from), [xx,yy]=positions.get(r.to)
      const active=route(target)&&[r.from,r.to].includes(origin)&&[r.from,r.to].includes(target)
      const a='x1="'+x+'" y1="'+y+'" x2="'+xx+'" y2="'+yy+'"'
      const line='<line '+a+' stroke="'+(active?'#743746':'#fff4c5')+'" stroke-width="'+(active?14:8)+'"/><line '+a+' stroke="'+(active?'#ffdc48':r.terrain>1?'#297593':'#945940')+'" stroke-width="'+(active?7:4)+'" stroke-dasharray="8 6"/>'
      if(active)lines.push(line)
      else lines.unshift(line)
    }
    const pins = [...positions].map(([id,[x,y]])=>{
      const city = nodes[id].level===3
      return `<button title="${label(id)}" aria-label="${label(id)}" class="m43pin ${x<120?"nearLeft":x>872?"nearRight":""} ${y<100?"high":""} ${id===origin?'m43here':''}" aria-pressed="${target===id}" data-stop="${id}" style="left:${x}px;top:${y}px" onclick="mapUI43.pick(${id},this)">
        <img alt="" width="${city?80:56}" src="${files['assets/map/towns/'+(city?'city':'village')+'.png']}">
        <span>${id===origin?'현재 · ':''}${label(id)}</span></button>`
    })
    return `<div class="m43atlas">${tiles.join('')}<svg viewBox="0 0 992 610" stroke-width="5" >${lines.join('')}</svg>${pins.join('')}<small>${all.length>8?'주변 거점도':'교역로 약도'} · 실제 거리와 다름</small></div>`
  }
  function view(gate){
    if(origin!==S.purse.node){
      origin=S.purse.node
      target=direct()[0]?.to ?? origin
      query=''; page=0; guards=insurance=false
    }
    if(moving()) target=S.purse.travel_destination
    if(gate&&!route(target)&&!moving()) target=direct()[0]?.to ?? origin
    if(lastGate!==gate){
      lastGate=gate;query=''
      page=Math.max(0,Math.floor(filtered(gate).findIndex(n=>n.id===target)/5))
    }
    const r=route(target)
    const info=moving()?label(S.purse.travel_destination)+' 이동 중 · 도착까지 '+Math.max(1,S.purse.arrival_turn-S.turn+1)+'주':
      label(target)+(r?' · '+terrain[r.terrain]+' '+r.turns+'주':target===origin?' · 현 위치':' · 직행 없음')
    const list=`<div class="paper m43list"><div class="m43title">${gate?'직행 목적지':'세계 지도 · 거점 찾기'}</div>
      <input type="search" aria-label="지명 검색" placeholder="지명 검색" value="${esc43(query)}" oninput="mapUI43.search(this.value)">
      <div id="m43results">${results(gate)}</div></div>`
    const options=`<div class="paper m43plan"><div class="m43title">여행 계획</div>
      <p>출발　${label(origin)}</p><p>목적지　${label(target)}</p>
      ${moving()?`<p>${info}</p><p>다음 주로 넘어가면 이동이 진행됩니다.</p>`:
      `<p>${r?terrain[r.terrain]+' · '+r.turns+'주':'직행 경로 없음'}</p>
      <label><input type="checkbox" onchange="mapUI43.guard(this.checked)" ${guards?'checked':''}> 호위 고용</label>
      <label><input type="checkbox" onchange="mapUI43.insure(this.checked)" ${insurance?'checked':''}> 화물 보험</label>
      <p>다음 주 출발 · 이후 ${r?r.turns+'주 이동':'직행 불가'}</p>
      ${button('예상 지출','mapUI43.cost()',!r)} <span id="expense43" role="status"></span>`}</div>`
    return `<section class="m43 ${gate?'m43gate':''}">${gate?list+options:atlas()+list}
      <div class="m43foot">${button('마을',"go43('town')")}${button(gate?'세계 지도':'성문',gate?"go43('map')":"go43('gate')")}
      <span>${gate?'현재 위치 · '+label(origin):info}</span>
      ${moving()?button('다음 주','next43()'):gate?button('출발 예약','mapUI43.depart(this)',!r||busy):button('여행 계획',"mapUI43.plan()",!r)}</div></section>`
  }
  function refresh(){
    const gate=!!document.querySelector('.m43gate')
    document.querySelector('#m43results').innerHTML=results(gate)
    if(gate&&!moving()) document.querySelector('.m43gate .m43foot button:last-child').disabled=busy||!document.querySelector('.m43row[aria-pressed=true]')
  }
  window.mapUI43={
    guard(value){guards=value;document.querySelector('#expense43').textContent=''},
    insure(value){insurance=value;document.querySelector('#expense43').textContent=''},
    async cost(){
      const out=document.querySelector('#expense43')
      const params={destination:target,guards,insurance}
      out.textContent='조회 중'
      try{
        const p=await preview43({Travel:params})
        if(params.guards!==guards||params.insurance!==insurance||!out.isConnected)return
        if(p.error){out.textContent=p.error;return}
        const c=S.purse.local_continent
        out.textContent=(S.pending.length?'대기 주문 포함 현금 증감 ':'현금 증감 ')+money(p.purse.coins[c]-S.purse.coins[c])
      }catch(e){out.textContent=explanation(e.message)}
    },
    search(value){query=value;page=0;refresh()},
    flip(delta){page+=delta;refresh();document.querySelector('.m43row')?.focus()},
    plan(){go43('gate')},
    pick(id,el){
      if(moving()) return toast43('이동 중에는 목적지를 바꿀 수 없습니다.')
      const pin=el.classList.contains('m43pin')
      target=id
      if(pin){query='';page=Math.floor(filtered(false).findIndex(n=>n.id===id)/5)}
      render43()
      document.querySelector(`.${pin?'m43pin':'m43row'}[data-stop="${id}"]`)?.focus()
    },
    async depart(el){
      if(!route(target)||moving()||busy)return
      busy=true;el.disabled=true
      try{await queue43({Travel:{destination:target,guards,insurance}},name(target)+' 출발')}
      finally{busy=false;const current=document.querySelector('.m43gate .m43foot button:last-child');if(current&&!moving())current.disabled=!route(target)}
    }
  }
  window.world43=()=>view(false)
  window.gate43=()=>view(true)
})()

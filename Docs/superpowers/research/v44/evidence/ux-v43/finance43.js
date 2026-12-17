(() => {
  const tabs = ['주식','국채','면허 신청','보유 면허','예금·대출']
  const money = n => n.toLocaleString('ko-KR') + ' 코인'
  const button = (id, label, off=false, cls='btn', attrs='') =>
    `<button class="${cls}" data-fin43="${id}" ${off?'disabled':''} ${attrs}>${label}</button>`
  const detail = (a,b) => `<div class="detail"><span>${a}</span><b>${b}</b></div>`
  let tab=0, index=0, units=1, rows=[], busy=false, cash, issuer, facility, price

  function chart(id) {
    const quotes = new Map()
    for (const h of S.history) {
      const entry = h.exchange.find(r=>r.facility===id)
      if (entry) quotes.set(h.turn,entry.price)
    }
    const week=t=>t-(S.scenario?S.week0:0)+1
    const end = S.history.at(-1)?.turn
    const values = [...quotes].filter(([t])=>t>=end-51 && t<=end).sort((a,b)=>a[0]-b[0])
    if (!values.length) return '<p>관측된 시세가 없습니다.</p>'
    const prices = values.map(v=>v[1])
    const low=Math.min(...prices), high=Math.max(...prices), start=values[0][0]
    const x=t=>26+500*(t-start)/Math.max(1,end-start)
    const y=p=>high===low?65:110-90*(p-low)/(high-low)
    const line=values.map(([t,p],i)=>`${values[i-1]?.[0]===t-1?'L':'M'}${x(t)},${y(p)}`).join(' ')
    const dots=values.map(([t,p])=>`<circle cx="${x(t)}" cy="${y(p)}" r="4"><title>${week(t)}주 · ${money(p)}</title></circle>`).join('')
    const diff=quotes.has(end-1)&&quotes.has(end)?price-quotes.get(end-1):null
    return `<small>관측 ${values.length}회　최저 ${money(low)}　최고 ${money(high)}　전주 대비 ${diff==null?'미관측':(diff>0?'+':'')+money(diff)}</small>
      <svg class="chart43" viewBox="0 0 560 156" role="img" aria-label="최근 52주 중 관측된 주가">
      <path d="M26 20H526 M26 65H526 M26 110H526" stroke="#b89768" stroke-dasharray="5 5"/>
      <path d="${line}" fill="none" stroke="#16655a" stroke-width="4"/>${dots}
      <text x="10" y="145">${week(start)}주</text>${start!==end?`<text x="540" y="145" text-anchor="end">${week(end)}주</text>`:''}</svg>`
  }

  window.finance43 = () => {
    const p=S.purse, nodes=S.map.nodes
    const nationStart=nodes.find(n=>n.level===1)?.id
    const name=i=>esc43(nodes[i]?.name ?? '#'+i)
    let nation=nodes[p.node]
    while(nation?.level>1) nation=nodes[nation.parent]
    issuer=nation?.level===1?~(nation.id-nationStart):undefined
    cash=p.coins[p.local_continent]??0
    const away=p.travel_destination>=0||!S.branch
    const location=issuer===undefined?'발행국 미확인':name(nation.id)
    const goods=new Map()
    for(const g of S.goods) {
      const base=Math.floor(g.id/4)
      if(!goods.has(base)||g.key.endsWith('@mid')) goods.set(base,g.id)
    }
    // V42 s3_licences_abroad.ron, followed by the licensed tags in goods.csv.
    const licensed=['solith_jewellery','spirits','vigor_tonic','elowen_elixir']
    const rank=b=>{
      const key=S.goods.find(g=>g.id===goods.get(b))?.key.split('@')[0]
      const i=licensed.indexOf(key)
      return i<0?licensed.length:i
    }
    const licence=b=>b===-1?'국제 무역':b===-2?'대륙 간 무역':goods.has(b)?esc43(good43(goods.get(b)))+' 판매':'품목 #'+b
    const face=i=>p.bonds.reduce((sum,[id,n])=>id===i?sum+n:sum,0)
    if(tab===0) rows=S.exchange.map(r=>({...r,title:esc43(names43.facilityName(r.name)),note:name(r.node)+' · #'+r.facility,value:money(r.price)}))
    if(tab===1) rows=[...new Set([issuer,...p.bonds.map(b=>b[0])])].map(id=>({
      id,title:id===undefined?location:id<0?name(nationStart+~id):'발행처 #'+id,
      note:id===issuer?'현지 국채':'보유 채권',value:money(face(id))
    }))
    if(tab===2) rows=[-1,-2,...[...goods.keys()].sort((a,b)=>rank(a)-rank(b))].map(base=>({base,title:licence(base),note:base<0?'무역 면허':rank(base)<licensed.length?'면허 지정 품목':'일반 품목',value:'1년',good:goods.get(base)}))
    if(tab===3) rows=S.licences.map(l=>({title:licence(l.base_good),note:l.nation<0?'무역 면허':name(l.nation),value:(l.expires_turn+1)+'주 만료'}))
    if(tab===4) rows=[
      ...p.deposits.map((n,i)=>({local:i===~issuer,title:name(nationStart+i),note:i===~issuer?'현지 예금':'예금',value:money(n)})).sort((a,b)=>Number(b.local)-Number(a.local)),
      ...p.loans.map(l=>({title:name(nationStart+l.nation),note:'대출 잔액',value:money(l.balance),loan:l}))
    ]
    if(index>=rows.length || tab===0 && facility!==undefined && rows[index]?.facility!==facility) {
      index=Math.max(0,rows.findIndex(r=>r.facility===facility))
      units=1
    }
    const r=rows[index]
    facility=r?.facility
    price=r?.price
    const start=Math.floor(index/5)*5
    const list=rows.slice(start,start+5).map((item,i)=>button('row'+(start+i),
      `<span><b>${item.title}</b><small>${item.note}</small></span><strong>${item.value}</strong>`,false,'entry',`aria-pressed="${start+i===index}"`)).join('')
    const nav=tabs.map((t,i)=>button('tab'+i,t,false,tab===i?'on':'',`aria-pressed="${tab===i}"`)).join('')
    const pages=button('prev','‹ 이전',start===0)+`<b>${1+start/5} / ${Math.max(1,Math.ceil(rows.length/5))}</b>`+button('next','다음 ›',start+5>=rows.length)
    let body='',actions=''
    const amount=limit=>`<div class="qty43">${button('less','−',units<=1,'step')}<input aria-label="${tab?'국채 수량':'주식 수량'}" type="number" min="1" max="2147483647" value="${units}" id="qty43">${button('more','+',units>=2147483647,'step')}${button('max','매수 최대',limit<1)}<b id="sum43">${money(units*(tab?100:price))}</b></div>`
    if(!r) body='<p>현재 표시할 항목이 없습니다.</p>'
    else if(tab===0) {
      const pending=key=>S.pending.reduce((sum,q)=>sum+(q.command[key]?.facility===facility?q.command[key].count:0),0)
      body=chart(facility)+detail('보유 수량 / 매수 가능 물량',r.held+'주 / '+r.room+'주')+
        detail('대기 중인 매수 / 매도',pending('BuyShare')+'주 / '+pending('SellShare')+'주')+
        amount(Math.min(r.room,Math.floor(cash/price)))+'<small>현재가 기준 예상액입니다. 다음 턴 처리 시 체결가가 달라질 수 있습니다.</small>'
      actions=button('buy','매수 예약',p.travel_destination>=0||!r.room)+button('sell','매도 예약',p.travel_destination>=0||!r.held)
    } else if(tab===1) {
      body=detail('보유 액면액',r.value)+detail('현지 발행국',location)
      if(r.id===issuer && issuer!==undefined) body+=detail('1매 액면액','100 코인')+amount(Math.floor(cash/100))
      actions=button('bond','국채 매수 예약',away||issuer===undefined||r.id!==issuer)+button('resell','매도 예약',away||r.id!==issuer||face(issuer)<100)
    } else if(tab===2) {
      body=detail('신청지',location)+detail('유효 기간','1년')+'<p>모든 품목을 표시합니다. 신청 가능 여부는 주문 시 확인합니다.</p>'
      actions=button('licence','면허 신청',p.travel_destination>=0)
    } else {
      body=detail(r.note,r.value)
      if(r.loan) body+=detail('주당 상환금',money(r.loan.weekly_payment))+detail('납부할 금액',money(r.loan.due))+detail('연체 기간',r.loan.overdue_weeks+'주')
      if(tab===4 && r.local){
        const owes=p.loans.some(l=>l.nation===~issuer&&l.balance>0)
        body+='<label>거래 금액 <input aria-label="거래 금액" id="bankAmount" type="number" min="1" step="1" required value="1"> G</label><p>선택한 거래는 다음 주 정산됩니다.</p>'
        actions=button('deposit','입금',away)+button('withdraw','출금',away||!p.deposits[~issuer])+button('borrow','대출',away||owes)+button('repay','상환',away||!owes)
      }
    }
    return `<div class="paper book tour finance43"><section><h2>${pic('ledger')}투자 장부</h2>
      <div class="tabs">${nav}</div><div class="items">${list||'<p>조회할 내역이 없습니다.</p>'}</div>
      <div class="bottom">${pages}</div></section><section>
      <h2>${pic('chart')}${r?.title??tabs[tab]}</h2>
      <div class="gain detail"><span>현지 현금 ${!S.branch?"· 지점 없음":""}</span><b>${money(cash)}</b></div>
      ${body}<div class="bottom">${actions}${button('ledger','장부')}${button('town','마을')}</div></section></div>`
  }

  function redraw(id) {
    render43()
    const el=document.querySelector('[data-fin43="'+id+'"]')
    ;(el&&!el.disabled?el:document.querySelector('.finance43 .entry[aria-pressed=true]'))?.focus()
  }
  document.addEventListener('input',e=>{
    if(e.target.id!=='qty43'||!e.target.closest('.finance43')) return
    document.querySelector('[data-fin43=less]').disabled=Number(e.target.value)<=1
    document.querySelector('[data-fin43=more]').disabled=Number(e.target.value)>=2147483647
    units=e.target.valueAsNumber
    document.getElementById('sum43').textContent=e.target.validity.valid && Number.isInteger(units)?money(units*(tab?100:price)):'수량 확인'
  })
  document.addEventListener('click',async e=>{
    const id=e.target.closest('[data-fin43]')?.dataset.fin43
    if(!id||busy) return
    if(id==='town'||id==='ledger') return go43(id)
    if(id.startsWith('tab')||id.startsWith('row')||id==='prev'||id==='next') {
      if(id.startsWith('tab')) {tab=Number(id.slice(3)); index=0}
      else if(id.startsWith('row')) index=Number(id.slice(3))
      else index=Math.floor(index/5)*5+(id==='prev'?-5:5)
      units=1
      facility=undefined
      return redraw(id.startsWith('tab')?id:'row'+index)
    }
    const r=rows[index]
    if(['less','more','max'].includes(id)) {
      if(id==='max') units=tab?Math.floor(cash/100):Math.min(r.room,Math.floor(cash/price))
      else units=(Math.trunc(units)||0)+(id==='more'?1:-1)
      units=Math.min(2147483647,Math.max(1,units))
      return redraw(id)
    }
    if(['deposit','withdraw','borrow','repay'].includes(id)){
      const field=document.querySelector('#bankAmount')
      if(!field.reportValidity()||!Number.isSafeInteger(field.valueAsNumber))return toast43('정수 금액을 확인하세요.')
      const n=field.valueAsNumber,kind={deposit:'BankTransfer',withdraw:'BankTransfer',borrow:'TakeLoan',repay:'RepayLoan'}[id]
      busy=true
      try{await queue43({[kind]:{amount:id==='withdraw'?-n:n}},e.target.closest('button').textContent+' '+money(n))}finally{busy=false}
      return
    }
    if(!Number.isInteger(units)||units<1||units>2147483647) return toast43('수량은 1 이상의 정수로 입력하세요.')
    let command,label
    if(id==='buy'||id==='sell') {
      command={[id==='buy'?'BuyShare':'SellShare']:{facility,count:units}}
      label=names43.facilityName(S.exchange[index].name)+' #'+facility+' '+(id==='buy'?'매수':'매도')+' '+units+'주'
     } else if(id==='resell'){
      command={SellBond:{issuer,amount:100*units}}
      label='국채 매도 '+money(units*100)
    } else if(id==='bond') {
      command={BuyBond:{issuer,amount:100*units}}
      label='국채 매수 '+money(units*100)
    } else if(id==='licence') {
      command=r.base<0?{BuyTradeLicense:{kind:r.base}}:{BuyLicense:{good:r.good}}
      label=(r.base<0?r.title:good43(r.good)+' 판매')+' 면허 신청'
    } else return
    busy=true
    try {
      if(await queue43(command,label)) units=1
      if(document.querySelector('.finance43')) redraw(id)
    } finally {busy=false}
  })
})()

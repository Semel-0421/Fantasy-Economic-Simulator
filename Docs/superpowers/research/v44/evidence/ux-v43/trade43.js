(() => {
  'use strict'
  const modes = ['구매', '판매', '위탁', '회수']
  const kinds = ['BuyGoods', 'SellGoods', 'ConsignGoods', 'WithdrawConsignment']
  const fmt = n => n.toLocaleString('ko-KR')
  const cash = n => fmt(n) + ' 코인'
  const row = (label, value, cls = '') => '<div class="detail '+cls+'">'+label+'<b>'+value+'</b></div>'
  const button = (id, label, disabled = false, cls = 'btn') =>
    '<button class="'+cls+'" data-shop="'+id+'" '+(disabled?'disabled':'')+'>'+label+'</button>'
  const name = id => esc43(good43(id))
  const icon = id => {
    const key = S.goods.find(g => g.id === id)?.key.split('@')[0]
    return pic(files['assets/goods/'+key+'.png'] ? 'goods/'+key : 'cart')
  }
  const held = id => S.cargo.cart.find(([g]) => g === id)?.[1] ?? 0
  const lot = id => S.consignments.find(l => l.good === id && l.market === S.purse.node)
  const price = q => Math.floor(q.price / 65536)
  const quotes = () => S.market.quotes
  const stamp = () => JSON.stringify([S.turn, S.purse.node, S.pending])
  const remembered = new Map()
  let locationKey
  const selectionKey=()=>S.purse.node+':'+mode
  function restore(){
    locationKey=selectionKey()
    const last=remembered.get(locationKey)
    const upToDate=quotes().findIndex(q=>q.good===last)
    if(upToDate>=0)index=upToDate
    else if(!quotes()[index])index=0
    const available=q=>mode===3?lot(q.good)?.quantity:held(q.good)
    if(mode&&quotes().length&&!available(quotes()[index])){
      const first=quotes().findIndex(available)
      if(first>=0)index=first
    }
  }
  let index = 0, mode = 0, quantity = 1, deposit = false
  let review, error = '', context, busy = false

  function left() {
    const start = Math.floor(index / 5) * 5
    const town = S.map.nodes.find(n => n.id === S.purse.node)
    const tabs = modes.map((m,i) => button('tab'+i,m,false,mode === i?'on':'')).join('')
    const pages = button('prev','이전',!start,'')+'<small>'+(1+start/5)+' / '+Math.ceil(quotes().length/5)+'</small>'+button('next','다음',start+5>=quotes().length,'')
    const list = quotes().slice(start,start+5).map((q,i) => {
      const id = q.good
      const hint = mode === 3 ? '위탁 중 '+(lot(id)?.quantity??0)+'개' :
        (mode === 0 ? '상점 재고 '+q.stock+'개 · ':'')+'마차 '+held(id)+'개'
      const amount = [cash(price(q)),'참고 '+cash(q.offer),held(id)+'개 보유',(lot(id)?.available??0)+'개 가능'][mode]
      return '<button class="entry" data-shop="item'+(i+start)+'" aria-pressed="'+(index===i+start)+'">'+icon(id)+'<span class="grow"><b>'+name(id)+'</b><small>'+hint+'</small></span><b class="sea">'+amount+'</b></button>'
    }).join('')
    return '<h2>'+pic('market')+esc43(town.name)+' 시장</h2><div class="flex tabs">'+tabs+pages+'</div><div class="items">'+list+'</div>'
  }

  function projection(result) {
    if (mode >= 2) {
      const change = result.consignment_changes[0]
      if (!change?.change) throw Error('위탁 수량이 변경되지 않습니다.')
      return row('예상 '+modes[mode], Math.abs(change.change)+' / '+quantity+'개')+row('처리 후 위탁량',change.pending+'개','gain')
    }
    const trades = result.trades.filter(t => t.filled > 0)
    if (!trades.length) throw Error('체결 예상 수량이 없습니다. 재고와 잔액, 마차를 확인하세요.')
    const totals = new Map()
    let count = 0
    const parts = trades.map(t => {
      const land = t.price_continent ?? S.purse.local_continent
      const total = t.filled * t.price
      totals.set(land,(totals.get(land)??0)+total)
      count += t.filled
      return row(fmt(t.filled)+'개 × '+cash(t.price),cash(total))
    })
    const total = [...totals].map(([land,n]) => (S.map.nodes.find(v => v.id===land)?.name ?? land)+' '+cash(n)).join(' · ')
    return row('예상 체결',fmt(count)+' / '+fmt(quantity)+'개')+'<div class="parts43" tabindex="0">'+parts.join('')+'</div>'+row(mode?'예상 수령':'예상 지출',esc43(total),'gain')
  }

  function right(q) {
    const id = q.good, land = S.purse.local_continent
    const current = lot(id)
    const info = ['개당 '+cash(price(q)), '참고 '+cash(q.offer)+' · 매수자 여부는 검토 시 확인', '마차 보유 '+held(id)+'개', '담보 '+(current?.pledged??0)+'개'][mode]
    const ticket = '<div class="ticket">'+icon(id)+'<div><b>'+name(id)+' · '+modes[mode]+'</b><small>'+info+'</small></div><span class="right status">'+(review?quantity+'개':'위탁 '+(current?.quantity??0)+'개')+'</span></div>'
    const steps = '<div class="detail">수량<div class="flex">'+button('minus','−',quantity<=1)+'<input aria-label="주문 수량" id="qty43" type="number" min="1" max="2147483647" step="1" value="'+quantity+'">'+button('plus','+')+button('ten','+10')+button('max','최대')+'</div></div>'
    const payment = mode ? '' : row('전체 예금 '+cash(S.purse.deposits.reduce((a,b)=>a+b,0)),review ? (deposit?'현금 우선 · 예금 허용':'현금만 사용') : button('deposit',deposit?'예금 사용 허용 중':'현금만 사용'))
    const detail = review ? review.html : steps+(mode === 0 ? row('현금',cash(S.purse.coins[land]??0)) : mode!==3 ? row('마차 보유량',held(id)+'개') : row('현재 회수 가능',(current?.available??0)+'개'))
    const status = error ? '<small class="error43" role="alert">'+esc43(error)+'</small>' : '<small role="status">다음 주 처리 · 전체 주문 '+S.pending.length+'건 대기 중 · 결과는 장부에서 확인</small>'
    const actions = review ? button('confirm',pic('check')+'주문 접수')+button('edit','수정') : button('review',pic('scroll')+modes[mode]+' 검토')+button('ledger','장부')+(S.pending.length?button('advance','다음 주로'):'')
    return '<h2>'+pic('receipt')+(review?'주문 확인':modes[mode]+' 견적')+'</h2>'+ticket+payment+detail+status+'<div class="bottom">'+actions+'</div>'
  }

  window.trade43 = () => {
    if (context !== stamp()) {
      context = stamp()
      review = null
      error = ''
      quantity = 1
      deposit = false
    }
    if(locationKey!==selectionKey())restore()
    if (!quotes()[index]) index = 0
    if(quotes()[index]) remembered.set(selectionKey(),quotes()[index].good)
    const body = quotes().length ? '<section>'+left()+'</section><section>'+right(quotes()[index])+'</section>' : '<section>거래 가능한 품목이 없습니다.</section>'
    return '<div class="paper book tour marketBook" id="trade43">'+body+'</div>'
  }

  function repaint(focus) {
    if (!document.querySelector('#trade43')) return
    render43()
    const target = document.querySelector('#trade43 [data-shop="'+focus+'"]:enabled') || document.querySelector('#qty43')
    target?.focus({preventScroll:true})
  }

  async function act(action) {
    if (busy) return
    const q = quotes()[index]
    const good = q.good
    const input = document.querySelector('#qty43')
    if (input && ['review','plus','minus','ten'].includes(action)) {
      input.required = true
      if (!input.reportValidity()) return
      quantity = input.valueAsNumber
    }
    error = ''
    if (action === 'ledger') return go43('ledger')
    if (action === 'advance') return next43()
    if (action === 'confirm' || action === 'review' || action === 'max') {
      busy = true
      try {
        if (context !== stamp()) throw Error('주문 조건이 변경되었습니다. 다시 검토하세요.')
        if (action === 'confirm') {
          if (!review) return
          if (!await queue43(review.command,good43(good)+' '+quantity+'개 '+modes[mode])) throw Error(document.querySelector('#toast').textContent||'주문을 접수하지 못했습니다.')
          review = null
          return repaint('item'+index)
        }
        const requested = action === 'max' ? 2147483647 : quantity
        const command = {[kinds[mode]]:{good,quantity:requested,...(mode===0?{pay_from_deposit:deposit}:{})}}
        const form = document.querySelector('#trade43')
        const result = await preview43(command)
        if (!form.isConnected || (action !== "max" && input.valueAsNumber !== quantity) || context !== stamp()) return
        if (result.error) throw Error(result.error)
        if (action === 'max') {
          const limit = mode < 2 ? result.trades.reduce((n,t)=>n+t.filled,0) : Math.abs(result.consignment_changes[0]?.change??0)
          if (!limit) throw Error('처리 가능한 수량이 없습니다.')
          quantity = limit
          return repaint('qty')
        }
        review = {command,html:projection(result)}
        return repaint('confirm')
      } catch (e) {
        review = null
        error = e.message || String(e)
        if (error === 'Nothing can be bought: no stock, room or cash.') error = '구매할 수 없습니다. 재고와 적재 공간, 결제 가능 금액을 확인하세요.'
        return repaint('review')
      } finally { busy = false }
    }
    review = null
    if (action.startsWith('tab')) {
      mode = Number(action.slice(3)); quantity = 1
      restore()
    }
    if (action.startsWith('item')) { index = Number(action.slice(4)); quantity = 1 }
    if (action === 'prev' || action === 'next') {
      index = Math.floor(index/5)*5 + (action==='next'?5:-5)
      quantity = 1
      action = 'item'+index
    }
    if (action === 'deposit') deposit = !deposit
    const delta = {plus:1,ten:10,minus:-1}[action]??0
    quantity = Math.min(2147483647,Math.max(1,quantity+delta))
    repaint(delta?'qty':action==='edit'?'review':action)
  }

  document.addEventListener('click',e => {
    const b = e.target.closest('#trade43 [data-shop]')
    if (b) void act(b.dataset.shop)
  })
  window.addEventListener('keydown',e => {
    if (!e.target.closest?.('#trade43') || e.altKey || e.ctrlKey || e.isComposing) return
    const key = e.key
    let action
    if (key==='Escape' && review) action = 'edit'
    if (key==='Enter' && e.target.id==='qty43') action = 'review'
    if (key==='PageUp' && index>=5) action = 'prev'
    if (key==='PageDown' && (Math.floor(index/5)+1)*5<quotes().length) action = 'next'
    if (e.target.matches('.entry') && ['ArrowDown','ArrowUp'].includes(key)) {
      const pos = Number(e.target.dataset.shop.slice(4))
      action = 'item'+Math.min(quotes().length-1,Math.max(0,pos+(key==='ArrowDown'?1:-1)))
    }
    if (!action && !(key==='Enter' && e.repeat)) return
    e.preventDefault()
    e.stopImmediatePropagation()
    if (action) void act(action)
  },true)
})()

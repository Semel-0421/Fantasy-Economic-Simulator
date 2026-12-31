// Only a successful protocol handshake unlocks the desktop controls.
function desktopAdapter(invoke, timeout = 600000) {
  const reason = '엔진 연결 대기 중'
  let session, version = 0, id = 0, pending = false, uncertain
  const writes = new Set(['greet','buy','sell','cancelPurchase','travel','plannedJourney','walkTiles','leaveGoods','wait','advance','take','storyStart','storyResume','contract','business','counter','show','start','load','startLarge','loadLarge','save'])

  async function send(op, payload) {
    const req = {session, version, id:++id, op, payload}
    let timer, reply
    try {
      reply = await Promise.race([
        invoke('desktop', {req}),
        new Promise((_,reject)=>{
          timer=setTimeout(()=>reject(Error('응답 대기 시간이 지났습니다.')),timeout)
        })
      ])
    } finally { clearTimeout(timer) }
    if (!reply || reply.id !== req.id || !reply.session ||
        (session && reply.session !== session) || !Number.isSafeInteger(reply.version) ||
        reply.version < version || typeof reply.ok !== 'boolean' ||
        (reply.ok && reply.value == null && !(op==='receipt' && reply.value===null))) throw Error('응답을 확인할 수 없습니다.')
    return reply
  }

  async function connect() {
    if (session) return true
    if (!invoke || pending) return false
    pending = true
    try {
      const reply = await send('hello', {})
      if (!reply.ok || reply.value !== 3) return false
      session = reply.session
      version = reply.version
      return true
    } catch { return false }
    finally { pending = false }
  }

  const notices = {
    not_arrived: '아직 도착하지 않았습니다.',
    invalid_quantity: '수량을 1개 이상 입력하세요.',
    not_traded_here: '이 시장에서는 해당 상품을 거래하지 않습니다.',
    travelling: '이동 중에는 이용할 수 없습니다.',
    no_licence: '이 나라에서 해당 상품을 판매하려면 허가가 필요합니다.',
    cart_full: '수레에 적재 공간이 부족합니다.',
    no_funds: '사용 가능한 자금이 부족합니다.',
    no_stock: '이용 가능한 재고가 없습니다.',
    no_bidder: '이 상품을 매입하려는 사람이 없습니다.',
    no_demand: '현지 매입 한도에 도달했습니다.',
    cancel_instead: '이번 주 매입품은 거래 장부에서 매입을 취소하세요.',
    scenario_unsupported: '이 시나리오에서는 이용할 수 없습니다.',
    week_not_open: '지금은 이번 주 명령을 입력할 수 없습니다.',
    queue_not_empty: '대기 중인 명령이 있어 즉시 거래할 수 없습니다.',
    not_immediate: '주간 정산 때 실행되는 명령입니다.',
    request_conflict: '다른 명령에 이미 사용된 요청 번호입니다.',
    receipt_not_found: '매입 영수증을 찾을 수 없습니다.',
    receipt_expired: '취소 기간이 지났거나 이미 취소된 매입입니다.',
    receipt_not_in_cart: '매입한 수량이 모두 수레에 있어야 취소할 수 있습니다.',
    remote_node: '해당 마을에서만 이용할 수 있습니다.',
    not_travelling: '이동 중에만 기다릴 수 있습니다.',
    carrying_goods: '수레에 상품이 있으면 이동 중에 기다릴 수 없습니다.',
    week_spent: '이번 주에는 이미 이동하거나 기다렸습니다.',
    needs_company: '국립은행을 이용하려면 회사를 설립하세요.',
    not_offered: '은행에서 제공하지 않는 서비스입니다.',
    trade_on_continent: '이 주식은 상장된 대륙의 은행 지점에서 거래하세요.',
    unified_exchange_only: '다른 대륙의 주식은 통합 거래소에서 거래하세요.',
    old_save: '이전 버전의 저장 기록은 열 수 없습니다. 파일은 그대로 보관됩니다.'
  }

  function reasonText(error, op, payload) {
    const {code, args, text} = typeof error === 'string' ? {code:error} : error ?? {}
    const travel = ['previewTravel','travel','previewPlannedJourney','plannedJourney','walkTiles'].includes(op)
    if (travel && code === 'scenario_unsupported' && typeof text === 'string') {
      const stop = /^Stop at (\w+) first and ask about the road ahead\.$/.exec(text)
      if (stop) {
        const place = window.names43?.placeName(stop[1]) || stop[1]
        return `${place}에 먼저 들러 앞으로 갈 길을 확인하세요.`
      }
    }
  if (travel && code === 'week_spent' && text === 'A full week is needed to depart after walking.')
    return '도보 이동 후에는 주간 마감을 해야 장거리 여정을 떠날 수 있습니다.'
    if (travel && code === 'travelling' && text === 'A journey is planned in a settlement.')
      return '정착지에서 여정을 계획하세요.'
    if (op === 'show' || op === 'previewShow') {
      if (code === 'no_stock') return '수레와 현지 전시품의 수량을 확인하세요.'
      if (code === 'other') return '전시할 품목과 수량, 남은 전시 공간을 확인하세요.'
    }
    if (payload?.op === 'SellCompanyShare' && code === 'no_funds' && text === 'You do not hold that many shares.')
      return '보유한 상회 주식 수량을 초과했습니다.'
    let notice = '요청이 거절되었습니다.'
    if (code !== 'other') {
      if (!Object.hasOwn(notices, code)) return notice
      // The engine reports missing units and shares as missing funds.
      if (code === 'no_funds' && text === 'The company has not enough cash.') return '상회 자금이 부족합니다.'
      if (code === 'no_funds' && text === 'The bank cannot pay that.') return '은행이 매도 대금을 지급할 수 없습니다.'
      if (code === 'no_funds' && text === 'You do not hold that many shares.') return '보유한 은행주 수량을 초과했습니다.'
      if (code === 'no_funds' && text === 'You do not hold that many units.') return '보유한 펀드 좌수를 초과했습니다.'
      if (code === 'no_bidder' && payload?.op === 'SellShare' && ['counter','previewCounter'].includes(op))
        return '이번 주에는 이 주식을 살 자금이 있는 매수자가 없습니다.'
      if (code === 'cart_full' && payload?.to_warehouse) return '창고에 적재 공간이 부족합니다.'
      if (code === 'no_licence' && travel)
        return '이 화물을 운송하려면 경로에 필요한 무역 면허를 갖춰야 합니다.'
      if (code === 'no_demand' && (args?.room === 0 || args?.room === '0'))
        return notices[code] + ' 남은 매입 가능 수량은 0개입니다.'
      return notices[code]
    }
    if (typeof text === 'string' && /[가-힣]/.test(text) && !/[a-z]/i.test(text)) notice = text
    else if (travel) {
      const travelNotices = new Map([
        ['The destination is on another continent.', '목적지가 다른 대륙에 있습니다.'],
        ['No way over land to the destination.', '목적지까지 갈 수 있는 육로가 없습니다.'],
        ['Only a way by road from end to end is insured.', '전 구간이 도로인 여정에만 보험을 들 수 있습니다.'],
        ['No insurance on a trail.', '오솔길에서는 보험에 가입할 수 없습니다.']
      ])
      notice = travelNotices.get(text) || '출발할 수 없습니다. 직행 경로, 적재량, 허가와 통화별 잔액을 확인하세요.'
    }
    else if (op === 'previewTake' || op === 'take') {
      switch (text) {
        case 'Cannot take a request while travelling.': notice = '이동 중에는 의뢰를 받을 수 없습니다.'; break
        case 'You already hold a lot.': notice = '이미 진행 중인 계약이 있습니다.'; break
        case 'The request does not have that many units open.': notice = '남은 의뢰 수량을 초과했습니다.'; break
        default: notice = '의뢰를 수락할 수 없습니다. 보증금과 현금을 확인하세요.'
      }
    } else if (op === 'preview' || op === 'buy' || op === 'sell') {
      notice = op === 'sell' || payload?.side === 'sell'
        ? '보유량과 판매 허가, 현지 매입 수요를 확인하세요.'
        : '재고와 보유금, 적재량을 확인하세요.'
    } else if (['business','previewBusiness','counter','previewCounter'].includes(op)) {
      const business = op === 'business' || op === 'previewBusiness'
      if(text==='Bonds trade from one gold up.')return `채권은 ${window.v44Money.format(100,false)}부터 거래할 수 있습니다.`
      const bondRoom=/^The issuer may owe only (.+) more\.$/.exec(text)?.[1]
      if(bondRoom){
        const silver=/^\d+$/.test(bondRoom)?bondRoom:window.v44Money.parse(bondRoom)
        if(silver!=null)return `발행인은 ${window.v44Money.format(silver,false)}까지만 더 빚질 수 있습니다.`
      }
      const messages = new Map([
        ['This company is not traded.', '거래할 수 없는 상회 주식입니다.'],
        ['The households and funds do not hold that many shares.', '가계와 펀드가 보유한 주식 수량을 초과했습니다.'],
        ['The order is too large.', '주문 수량을 줄이세요.'],
        ['The company has no such research house.', '해당 연구소를 소유하고 있지 않습니다.'],
        ['The player has no company.', '먼저 상회를 설립하세요.'],
        ['There is no research in this world.', '연구가 없는 세계입니다.'],
        ['The company is at home in no nation.', '상회 본사가 속한 나라가 없습니다.'],
        ['The company has all the research houses it may have.', '상회가 보유할 수 있는 연구소 수에 도달했습니다.'],
        ['There is no free plot where the company is at home.', '본사 소재지에 빈 부지가 없습니다.'],
        ['The research house has its last level.', '이미 최고 단계인 연구소입니다.'],
        ['The research house is at work.', '이미 과제를 진행 중인 연구소입니다.'],
        ['A project runs for 1, 2, 4 or 8 years.', '연구 기간은 1년, 2년, 4년, 8년 중에서 선택하세요.'],
        ['The nation cannot work on this now.', '현재 이 나라에서는 해당 과제를 연구할 수 없습니다.'],
        ['The research house has no project.', '진행 중인 연구가 없습니다.'],
        ['The company keeps no such right.', '상회가 독점한 특허가 아닙니다.'],
        ['The company has the use of this already.', '상회가 이미 사용권을 보유하고 있습니다.'],
        ['There is no such use to buy.', '매입할 수 있는 사용권이 없습니다.'],
        ['The holder does not sell, or the exchange cannot change the fee this week.', '특허가 개방되지 않았거나 이번 주에 환전할 수 없습니다.'],
        ['Not enough cash.', '보유 현금이 부족합니다.'],
        ['Not enough coins.', '보유 현금이 부족합니다.'],
        ['The amount must be positive.', '금액은 0보다 커야 합니다.'],
        ['Only a trade bank changes money.', '무역은행에서 거래하세요.'],
        ['Not that many of the coin are in circulation.', '해당 주화의 유통량을 초과했습니다.'],
        ['The bank sells no more of it this week.', '이번 주 무역은행의 매도 한도에 도달했습니다.'],
        ['The hoard does not hold that many of the coin.', '비축한 해당 주화의 액면을 초과했습니다.'],
        ['That does not buy a whole unit.', '펀드 1좌를 매수하기에 부족한 금액입니다.'],
        ['Those units are worth no coin.', '신청한 좌수로는 환매 대금이 발생하지 않습니다.'],
        ['The households do not hold that many shares.', '현지 가계가 보유한 은행주 수량을 초과했습니다.'],
        ['No one may hold more than half of the postal bank.', '우편은행 주식은 절반까지만 보유할 수 있습니다.'],
        ['No one here buys the shares this week.', payload?.op==='SellCompanyShare'
          ? '이번 주에는 이곳에 매수자가 없습니다.':'이번 주에는 이곳에서 은행주를 매도할 수 없습니다.'],
        ['The bank has no coins left to lend.', '은행의 대출 여력이 부족합니다.'],
        ['Not enough collateral.', '담보가 부족합니다.'],
        ['The account does not hold that much.', '예금 잔액이 부족합니다.'],
        ['The deposit holds the margin on short sales.', '공매도 증거금은 인출할 수 없습니다.'],
        ['Unknown continent.', '대륙을 확인할 수 없습니다.'],
        ['That bank is not of this continent.', '해당 대륙에 속한 은행을 선택하세요.'],
        ["That bank is not of the share's nation.", '주식이 속한 국가의 은행을 선택하세요.'],
        ['The player holds this licence.', '이 대륙의 공매도 면허를 이미 보유하고 있습니다.'],
        ['The licence needs a year of trading on this exchange.', '첫 거래로부터 1년이 지나야 공매도 면허를 살 수 있습니다.'],
        ['The licence needs a deposit at this bank.', '공매도 면허를 사려면 이 은행에 예금이 필요합니다.'],
        ['This short is held at another bank.', '이 공매도 포지션은 다른 은행이 맡고 있습니다.'],
        ["Short selling needs this exchange's licence.", '이 대륙의 공매도 면허가 필요합니다.'],
        ['No one lends so many shares.', '빌릴 수 있는 주식 수량을 초과했습니다.'],
        ['The deposit at this bank does not cover the margin.', '이 은행의 예금이 공매도 증거금에 부족합니다.'],
        ['The deposit at this bank cannot pay for them.', '이 은행의 예금으로 상환할 주식을 살 수 없습니다.'],
        ['The international banks hold too few of those coins now.', '국제은행의 해당 통화 보유액이 부족합니다.'],
        ['The facility may not change its use before its harvest is in.', '수확이 끝난 뒤에 시설의 업종을 전환할 수 있습니다.'],
        ['Nothing to move, or no room.', business ? '옮길 화물이 없거나 적재 공간이 부족합니다.' : '재고와 적재 공간을 확인하세요.'],
        ['The amount is too small to exchange.', '환전 금액이 너무 작습니다.'],
        ['Disclosure adjustments are disabled.', '현재 공시 조정이 비활성화되어 있습니다.'],
        ['Only a solith or argen mine needs a mining right.', '가동 중인 솔리스·아르젠 광산에서만 광업권이 필요합니다.'],
        ['No nation grants mining rights here.', '이 지역에는 광업권을 발급할 국가가 없습니다.'],
        ['The right has more than a year left.', '광업권 만료까지 1년 넘게 남았습니다. 마지막 1년 동안 갱신할 수 있습니다.'],
        ['The facility cannot grow further.', '더 이상 확장할 수 없는 시설입니다.'],
        ['The facility may not change its use.', '업종을 전환할 수 없는 시설입니다.'],
        ['That use is not possible here.', '이곳에는 해당 업종을 설치할 수 없습니다.'],
        ['The seller has no eligible local settlement account.', '판매자가 현지에서 대금을 받을 수 없습니다.'],
        ['The current operator must settle its bills, reserved deliveries and storage fees first.', '기존 운영자의 미정산 내역으로 매입할 수 없습니다.'],
        ['The company is already founded.', '이미 회사를 설립했습니다.'],
        ['Facility is not owned by the player.', '소유한 시설이 아닙니다.'],
        ['The seller asks more.', '매입 제안액이 판매 희망가보다 낮습니다.'],
        ["The facility does not hold that much, less this year's tax.", '세금을 제외한 시설의 인출 가능액을 초과했습니다.']
      ])
      notice = messages.get(text) ?? (business
        ? '사업 명령을 실행할 수 없습니다. 현재 위치와 시설 상태, 입력값을 확인하세요.'
        : '금액과 이용 조건을 확인하세요.')
    }
    return notice
  }

  async function rpc(op, payload = {}) {
    if (!session) throw Error(reason)
    if (pending) throw Error('이전 요청을 처리하고 있습니다.')
    pending = true
    try {
      let reply
      if (!uncertain) {
        if (writes.has(op)) uncertain = {target:id+1, op}
        try { reply = await send(op, payload) }
        catch (error) {
          if (!uncertain) throw Error(reasonText({code:'other',text:error?.message}))
        }
      }
      if (!reply) {
        try { reply = await send('lastReply', uncertain) }
        catch { throw Error('결과 확인 중입니다. 다시 누르면 영수증만 조회합니다.') }
        if (reply.missing) throw Error('영수증을 확인할 수 없어 변경을 중단했습니다.')
        if (uncertain.op !== op) {
          uncertain = undefined
          version = reply.version
          throw Error('이전 요청을 확인했습니다. 상태를 다시 조회하세요.')
        }
      }
      uncertain = undefined
      version = reply.version
      if (!reply.ok) {
        const {code, args, text} = reply.error ?? {}
        throw Object.assign(Error(reasonText(reply.error, op, payload)), {code, args, text})
      }
      return reply.value
    } finally { pending = false }
  }
  return Object.freeze({
    get available(){ return Boolean(session) },
    reason, reasonText, connect, rpc,
    read: async () => session ? rpc('readSlot') : null,
    save: () => rpc('save'),
    start: (id, seed, record) => id ? rpc(record?'storyResume':'storyStart',{id}) : rpc(record?'load':'start')
  })
}
window.gamePort = desktopAdapter(window.__TAURI__?.core?.invoke)

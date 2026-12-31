window.extended44 = () => {
  const {ops, purse, cargo, map, shares} = S
  const {guilds, plots, ship, ventures, shortLicence} = ops
  const {node, coins, local_continent: local} = purse
  const pick = (key, label, options) => ({key, label, options})
  const number = (key, label, max) => ({key, label, min:1, max:Math.max(1, max), value:1})
  const count = max => number('count', '수량(주)', max)
  const amount = max => number('amount', '금액(G)', max)
  const action = (group, id, title, note, fields, blocked = '', params) => ({
    group, id, title, note, fields,
    blocked:purse.travel_destination >= 0 ? '도착 후 이용할 수 있습니다.' : blocked,
    build:v => {
      if (params) return {[id]:params(v)}
      const inputs = typeof fields === 'function' ? fields(v) : fields
      return inputs.length ? {[id]:Object.fromEntries(inputs.map(({key}) => [key, v[key]]))} : id
    }
  })
  const continents = map.nodes.filter(n => n.level === 0)
  const currencies = coins.map((balance, i) => [i, continents.find(n => n.continent === i)?.name || '대륙 ' + (i + 1)])
  const sources = currencies.filter(([i]) => coins[i] > 0)
  const exchangeFields = (v = {}) => {
    const from = v.from_continent ?? sources[0]?.[0] ?? local
    return [
      pick('from_continent', '보낼 통화', sources.map(([i, name]) => [i, name + ' · ' + money(coins[i])])),
      pick('to_continent', '받을 통화', currencies.filter(([i]) => i !== from && (from === local || i === local))),
      amount(coins[from])
    ]
  }
  const roads = map.routes.filter(r => r.from === node && r.terrain < 2)
    .map(r => [r.to, townName(r.to) + ' · ' + (r.terrain ? '산길' : '도로') + ' ' + r.turns + '주'])
  const policies = [[0,'통행료'], [1,'면허 가격'], [2,'면허 대상 품목'], [3,'화폐 발행량']]
  const lobbyFields = (v = {}) => {
    const licensed = v.policy === 2
    const fields = [pick('policy', '정책', policies)]
    if (licensed) {
      const goods = S.goods.filter(g => g.key.endsWith('@low')).map(g => [g.id / 4, names43.goodName(g.key.split('@')[0])])
      fields.push(pick('base_good', '대상 품목', goods))
    }
    fields.push(pick('direction', '요청 방향', licensed ? [[1,'추가'], [-1,'해제']] : [[1,'확대'], [-1,'축소']]), amount(coins[local]))
    return fields
  }
  const plotNote = '한 필지 ' + money(plots.price) + ' · 보유 ' + plots.held + '필지'
  const cart = cargo.cart.map(([good, quantity]) => ({good, quantity}))
  const members = guilds.filter(g => g.member && (cart.length || g.cargo.length))
  const hallFields = (v = {}) => {
    const guild = members.find(g => g.id === v.guild) || members[0]
    const directions = []
    if (cart.length) directions.push([true,'마차 → 길드 창고'])
    if (guild?.cargo.length) directions.push([false,'길드 창고 → 마차'])
    const toHall = directions.find(([value]) => value === v.to_hall)?.[0] ?? directions[0]?.[0]
    const items = toHall ? cart : guild?.cargo || []
    const item = items.find(i => i.good === v.good) || items[0]
    return [
      pick('guild', '길드', members.map(g => [g.id, '길드 #' + g.id])),
      pick('to_hall', '이동 방향', directions),
      pick('good', '상품', items.map(i => [i.good, good43(i.good) + ' · ' + i.quantity + '개'])),
      number('quantity', '수량(개)', item?.quantity || 1)
    ]
  }
  const ventureLabel = r => townName(r.node) + ' 선단 #' + r.id + ' · ' + money(r.price)
  const held = ventures.filter(r => r.held > 0)
  const ventureFields = selling => (v = {}) => {
    const rows = selling ? held : ventures
    const row = rows.find(r => r.id === v.venture) || rows[0]
    return [
      pick('venture', '투자 선단', rows.map(r => [r.id, ventureLabel(r) + ' · 보유 ' + r.held + '주'])),
      count(selling ? row?.held || 1 : ops.venture_shares)
    ]
  }
  const stocks = S.exchange.map(r => ({venture:false, asset:r.facility, label:names43.facilityName(r.name) + ' #' + r.facility + ' · ' + money(r.price)}))
  const listings = stocks.concat(ventures.map(r => ({venture:true, asset:r.id, label:ventureLabel(r)})))
  const positions = shares.shorts.flatMap(([h]) => {
    const row = listings.find(r => r.venture === h.venture && r.asset === h.asset)
    return row && h.count > 0 ? [{...row, count:h.count}] : []
  })
  const markets = [[false,'시설 주식'], [true,'선단 주식']]
  const shortFields = covering => (v = {}) => {
    const pool = covering ? positions : listings
    const kinds = markets.filter(([kind]) => pool.some(r => r.venture === kind))
    const kind = kinds.find(([k]) => k === v.venture)?.[0] ?? kinds[0]?.[0]
    const rows = pool.filter(r => r.venture === kind)
    const row = rows.find(r => r.asset === v.asset) || rows[0]
    return [
      pick('venture', '시장', kinds),
      pick('asset', '종목', rows.map(r => [r.asset, r.label + (covering ? ' · ' + r.count + '주' : '')])),
      count(covering ? row?.count || 1 : ops.short_max_lent_shares)
    ]
  }
  return [
    action('지역', 'Exchange', '환전', '국제은행에서 현지 통화와 외화를 교환합니다. 수수료가 차감됩니다.', exchangeFields,
      currencies.length < 2 ? '교환할 외화가 없습니다.' : !sources.length ? '보유 현금이 없습니다.' : ''),
    action('지역', 'BuyPlot', '토지 매입', plotNote, [], plots.free <= 0 ? '매입할 토지가 없습니다.' : ''),
    action('지역', 'SellPlot', '토지 매각', plotNote, [], !plots.held ? '현지에 보유한 토지가 없습니다.' : ''),
    action('지역', 'BuyShip', '선박 구입', '항구 정가 ' + money(ship.price) + ' · 압류선은 가격이 다를 수 있습니다.', [], cargo.ship_owned ? '이미 선박을 보유하고 있습니다.' : ''),
    action('지역', 'SellShip', '선박 매각', '정박한 항구에서 매각 · ' + money(ship.resale), [],
      !cargo.ship_owned ? '보유 선박이 없습니다.' : cargo.ship_docked_at !== node ? '이곳에 정박한 선박이 없습니다.' : ''),
    action('지역', 'BuildRoad', '도로 포장', '이웃 지역으로 가는 육로의 공사를 의뢰합니다.', [pick('destination', '목적지', roads)], roads.length ? '' : '연결된 육로가 없습니다.'),
    action('지역', 'Lobby', '정책 로비', townName(ops.nation) + ' · 회사 설립 후 현금으로 정책 변경을 요청합니다.', lobbyFields,
      ops.company == null ? '회사 설립 후 이용할 수 있습니다.' : ops.nation < 0 ? '국가 안에서만 요청할 수 있습니다.' : '',
      v => ({nation:ops.nation, policy:v.policy, direction:v.direction, amount:v.amount, base_good:v.policy === 2 ? v.base_good : -1})),
    action('길드', 'JoinGuild', '길드 가입·갱신', '가입 또는 갱신 시 회원 기간이 1년 늘어납니다.',
      [pick('guild', '현지 길드', guilds.map(g => [g.id, '길드 #' + g.id + (g.member ? ' 갱신' : ' 가입') + ' · ' + money(g.fee)]))],
      guilds.length ? '' : '이곳에는 길드가 없습니다.'),
    action('길드', 'MoveGuildHallCargo', '길드 창고 이용', '적재 가능한 수량만 이동합니다.', hallFields,
      !guilds.some(g => g.member) ? '현지 길드 회원만 이용할 수 있습니다.' : !members.length ? '이동할 상품이 없습니다.' : ''),
    action('투자', 'BuyVentureShare', '선단 주식 매수', '대륙 거래소에서 주문합니다. 표시 가격은 현재 시세입니다.', ventureFields(false),
      ventures.length ? '' : '이곳에서 거래할 수 있는 선단이 없습니다.'),
    action('투자', 'SellVentureShare', '선단 주식 매도', '대륙 거래소에서 보유한 선단 주식을 매도합니다.', ventureFields(true),
      held.length ? '' : '이곳에서 매도할 선단 주식이 없습니다.'),
    action('투자', 'BuyShortLicence', '공매도 면허 구입',
      '첫 거래 후 ' + shortLicence.weeks + '주 · 예금 ' + money(shortLicence.deposit) + ' 이상 · 비용 ' + money(shortLicence.fee),
      [pick('kind', '면허 시장', [[0,'시설 주식'], [2,'선단 주식']])]),
    action('투자', 'SellShort', '공매도', '거래소 면허와 예금 증거금이 필요합니다.', shortFields(false), listings.length ? '' : '현지 거래 종목이 없습니다.'),
    action('투자', 'CoverShort', '공매도 상환', '주식을 다시 사서 빌린 주식을 갚습니다.', shortFields(true), positions.length ? '' : '이곳에서 상환할 공매도 내역이 없습니다.')
  ]
}

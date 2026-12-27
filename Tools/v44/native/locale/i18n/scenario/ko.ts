// Plan 7D Task 2 (Claude): Korean for every RON string and scenario title/pitch.
// Keys are the exact English source strings. Node/good keys and {placeholders} are kept; after a key only
// particles that do not depend on the final consonant are used (에, 에서, 의, 까지, 도), so substituted
// names read correctly.
export const scenarioKo: Record<string, string> = {
  // Scenario list (web/src/data/scenarios.ts)
  'First Venture': '첫 장사',
  'Learn to trade: buy cheap, sell dear, deliver a contract.': '장사의 기본: 싸게 사서 비싸게 팔고, 계약을 납품하세요.',
  'Shares and Bonds': '주식과 채권',
  'Grow coins through company shares and bonds.': '회사 주식과 채권으로 돈을 불리세요.',
  'Licences and Trade Abroad': '면허와 해외 무역',
  'Licences and trade between nations.': '면허를 사고 나라 사이에서 무역하세요.',

  // s1_first_venture.ron
  'Start in k0n0r0c1v2 with 500 coins and an empty cart. Buy cheap {produce} here, then take it to k0n0r0c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    '500 골드와 빈 수레로 k0n0r0c1v2에서 시작해요. 여기서 {produce} 상품을 싸게 사서 한 주 거리인 k0n0r0c1까지 가져가세요. 곧 마을의 구매자가 이 마을에서 파는 {hand_tools} 6개를 찾을 거예요. 첫 판매는 산 값의 1.5배 이상을 받아요. 그 뒤로는 평소 시세가 적용돼요.',
  'Make a profit on your first sale.': '첫 판매에서 이익 내기',
  'Deliver the {good} order to {dest}.': '{dest}에 {good} 주문을 납품하세요.',
  'Earn 1,000 coins of net profit.': '순이익 1,000 골드 벌기',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward} coins. The goods are sold in the town k0n0r0c1; then travel through k0n0r0 to reach the destination.':
    '{deadline}주까지 {good} {qty}상자를 {dest}에 납품하세요. 약속된 보상: {reward}. 상품은 k0n0r0c1 마을에서 팔아요. 그런 다음 k0n0r0 지역을 거쳐 목적지로 가세요.',
  'Robbers are waiting on the road from {origin} to {dest}. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value. Choose your protection before you leave.':
    '{origin}에서 {dest}까지 가는 길에 도적이 기다리고 있어요. 호위를 쓰면 습격 확률이 70% 줄어요. 보험은 잃은 화물 값의 80%를 돌려줘요. 떠나기 전에 대비책을 고르세요.',
  'Delivery complete. Promised {reward} coins; you received {paid} coins.':
    '납품을 완료했어요. 약속된 보상은 {reward}, 실제 수령액은 {paid}입니다.',

  // s2_shares_and_bonds.ron
  'Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group buys back only a few shares a week. Your final wealth includes cash, deposits, shares at market price and bonds at face value.':
    '10,000 골드를 들고 k0n0r0c0의 은행에서 시작해요. 회사 주식이나 국채를 사세요. 건물 가치와 현금, 2년 치 수익을 더해 100주로 나누면 주가가 돼요. 회사마다 49주까지 보유할 수 있어요. 공방을 소유한 회사는 매주 몇 주만 되살 수 있어요. 최종 재산은 현금과 예금, 주식의 시가와 채권의 액면가를 더해 계산해요.',
  'Earn 500 coins of net profit.': '순이익 500 골드 벌기',
  'The tool workshop in k0n0r1c3 offers shares for about 130 coins each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c3의 도구 공방이 주식을 1주당 130 골드 정도에 내놓았어요. 큰 주문이 들어올지도 몰라요. 지금 주식을 살지, 현금을 지킬지 정하세요.',
  'The k0n0r1c3 workshop has won 6,000 coins of orders. Its cash and share price rise.':
    'k0n0r1c3 공방이 6,000 골드어치 주문을 따냈어요. 공방의 현금과 주가가 올라요.',
  'The workshop pays 10 coins for each share you hold.': '보유한 공방 주식 1주당 10 골드를 배당받아요.',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell your shares this week at the current price, or risk holding them.':
    '공방이 도구를 실은 배를 잃었을지도 몰라요. 사실이라면 현금 대부분을 잃을 수 있어요. 이번 주에 지금 가격으로 팔지, 위험을 안고 계속 가질지 정하세요.',
  'The workshop has lost 95% of its cash. Its shares now mainly reflect the value of its buildings.':
    '공방이 현금의 95%를 잃었어요. 이제 주가는 주로 건물 가치로 정해져요.',
  'Buy k0n0 bonds at the bank: 4% annual interest paid weekly into your deposit, plus a special 8% coupon in week 17. Your final wealth counts bonds at face value.':
    '은행에서 k0n0 국채를 사세요. 연 4% 이자가 매주 예금으로 들어오고, 17주에는 8% 특별 이자가 붙어요. 최종 재산에서 채권은 액면가로 계산해요.',
  'Review your bonds before the week 17 coupon. Keep them for the payment, or sell some if you need cash. Only bonds you still hold earn the coupon.':
    '17주 특별 이자 전에 채권을 점검하세요. 이자를 받으려면 그대로 두고, 현금이 필요하면 일부를 파세요. 그때 가진 채권에만 이자가 붙어요.',
  'Two weeks until the special 8% coupon. Buy more bonds, keep your cash, or sell. Check how much you can invest before placing an order.':
    '8% 특별 이자까지 2주 남았어요. 채권을 더 사거나, 현금을 지키거나, 파세요. 주문하기 전에 투자할 수 있는 금액을 확인하세요.',
  'k0n0 pays the special 8% coupon on the bonds you still hold.': 'k0n0에서 지금 가진 채권에 8% 특별 이자를 지급해요.',
  'Two weeks remain. Keep your investments or sell for cash. Your final wealth counts shares at market price and bonds at face value.':
    '2주 남았어요. 투자를 유지하거나 팔아서 현금으로 바꾸세요. 최종 재산에서 주식은 시가, 채권은 액면가로 계산해요.',

  // s3_licences_abroad.ron
  'Start in k0n0r0c0 with 30,000 coins. Buy {solith_jewellery} here and sell it in k0n1r0c0, where it is scarce. First buy the international trade licence here for 300 coins. Travel through k0n0r0, k0n0, k0, k0n1 and k0n1r0 to k0n1r0c0, then buy that nation\'s licence for {solith_jewellery} before you sell.':
    '30,000 골드로 k0n0r0c0에서 시작해요. 여기서 {solith_jewellery} 상품을 사서, 그 상품이 귀한 k0n1r0c0에서 파세요. 먼저 여기서 국제 무역 면허를 300 골드에 사세요. k0n0r0, k0n0, k0, k0n1, k0n1r0 순서로 거쳐 k0n1r0c0까지 간 다음, 팔기 전에 그 나라의 {solith_jewellery} 판매 면허를 사세요.',
  'Earn your first coin of net profit.': '순이익 1 골드 벌기',
  'Earn 3,000 coins of net profit after licence costs.': '면허 비용을 빼고 순이익 3,000 골드 벌기',
  'k0n1 is short of this jewellery and will pay much more for it over the next weeks. Traders have limited cash: expect to sell only about a dozen units in a week.':
    'k0n1에 이 장신구가 모자라서 앞으로 몇 주 동안 훨씬 비싸게 사 줘요. 상인들의 돈이 한정돼 있어서, 한 주에 12개 정도밖에 못 팔아요.',
  'k0n1 is short of this jewellery and will pay much more for it over the next weeks.':
    'k0n1에서는 이 장신구가 부족해 앞으로 몇 주 동안 훨씬 비싼 값에 사 줄 거예요.',
  'Robbers are watching the road from {origin} to {dest}. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value.':
    '{origin}에서 {dest}까지 가는 길을 도적이 노리고 있어요. 호위를 쓰면 습격 확률이 70% 줄어요. 보험은 잃은 화물 값의 80%를 돌려줘요.',
  'Buy the k0n1 licence for this jewellery before selling. Traders cannot buy this good from you without it.':
    '팔기 전에 k0n1의 이 장신구 판매 면허를 사세요. 면허가 없으면 상인들이 이 상품을 사 줄 수 없어요.',

  // Exact keys from the money-text revision and compatible replay aliases.
  'Start in k0n0r1c1v0 with 500 coins and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    '500 골드와 빈 수레로 k0n0r1c1v0에서 시작해요. 이곳은 {produce} 값이 싸요. 수레에 실어 한 주 거리인 k0n0r1c1까지 가져가세요. 도착하면 그곳에서 파는 {hand_tools} 6개를 구해 달라는 의뢰가 곧 들어올 거예요. 첫 판매 때는 매입가의 1.5배 이상을 받아요. 그 뒤로는 평소 시세가 적용돼요.',
  'Start in k0n0r1c1v0 with 500 gold and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    '500 골드와 빈 수레로 k0n0r1c1v0에서 시작해요. 이곳은 {produce} 값이 싸요. 수레에 실어 한 주 거리인 k0n0r1c1까지 가져가세요. 도착하면 그곳에서 파는 {hand_tools} 6개를 구해 달라는 의뢰가 곧 들어올 거예요. 첫 판매 때는 매입가의 1.5배 이상을 받아요. 그 뒤로는 평소 시세가 적용돼요.',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward} coins. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.':
    '{deadline}주까지 {good} {qty}상자를 {dest}에 납품하세요. 약속된 보상은 {reward}입니다. 상품은 k0n0r1c1 마을에서 팔아요. 목적지에 가기 전에 k0n0r1c0에 들르세요.',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward}. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.':
    '{deadline}주까지 {good} {qty}상자를 {dest}에 납품하세요. 약속된 보상은 {reward}입니다. 상품은 k0n0r1c1 마을에서 팔아요. 목적지에 가기 전에 k0n0r1c0에 들르세요.',
  'Delivery complete. Promised {reward}; you received {paid}.':
    '납품을 완료했어요. 약속된 보상은 {reward}, 실제 수령액은 {paid}입니다.',
  'Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group buys back only a few shares a week. Your final wealth includes cash, deposits, shares at market price and bonds at face value.':
    '10,000 골드를 들고 k0n0r0c0의 은행에서 시작해요. 회사 주식이나 국채를 사세요. 건물 가치와 현금, 2년 치 수익을 더해 100주로 나누면 주가가 돼요. 회사마다 49주까지 보유할 수 있어요. 공방을 소유한 회사는 매주 몇 주만 되살 수 있어요. 최종 재산은 현금과 예금, 주식의 시가와 채권의 액면가를 더해 계산해요.',
  'Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group can buy back only a few shares. Local households may buy more, as far as their savings go. Your final wealth includes cash, deposits, shares at market price and bonds at face value.':
    '10,000 골드를 들고 k0n0r0c0의 은행에서 시작해요. 회사 주식이나 국채를 사세요. 건물 가치와 현금, 2년 치 수익을 더해 100주로 나누면 주가가 돼요. 회사마다 49주까지 보유할 수 있어요. 공방을 소유한 회사가 되살 수 있는 주식은 몇 주뿐이에요. 현지 가계도 저축한 돈으로 일부를 살 수 있어요. 최종 재산은 현금과 예금, 주식의 시가와 채권의 액면가를 더해 계산해요.',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell what you can this week at the current price: the group and local households may not have the cash for every share. What you keep is at risk.':
    '공방이 도구를 실은 배를 잃었을지도 몰라요. 사실이라면 현금 대부분을 잃을 수 있어요. 이번 주에 현재 가격으로 팔 수 있는 만큼 파세요. 공방과 현지 가계가 모든 주식을 살 만큼 현금이 없을 수 있어요. 남은 주식은 여전히 위험을 안고 있어요.',
  'Earn 500 gold of net profit.':
    '순이익 500 골드 벌기',
  'Earn 1,000 gold of net profit.':
    '순이익 1,000 골드 벌기',
  'The tool workshop in k0n0r1c3 offers shares for about 140 coins each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c3의 도구 공방이 주식을 1주당 약 140 골드에 내놓았어요. 큰 주문이 들어올지도 몰라요. 지금 주식을 살지, 현금을 지킬지 정하세요.',
  'The tool workshop in k0n0r1c3 offers shares for about 140 gold each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c3의 도구 공방이 주식을 1주당 약 140 골드에 내놓았어요. 큰 주문이 들어올지도 몰라요. 지금 주식을 살지, 현금을 지킬지 정하세요.',
  'The k0n0r1c3 workshop has won 6,000 gold of orders. Its cash and share price rise.':
    'k0n0r1c3 공방이 6,000 골드어치 주문을 따냈어요. 공방의 현금과 주가가 올라요.',
  'The workshop pays 10 gold for each share you hold.':
    '보유한 공방 주식 1주당 10 골드를 배당받아요.',
  'Start in k0n0r0c0 with 30,000 coins. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 coins. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation\'s licence for {solith_jewellery} before you sell.':
    '30,000 골드를 들고 k0n0r0c0에서 시작해요. 먼저 300 골드를 내고 국제 무역 면허를 사세요. 여기서 {solith_jewellery}를 사서 물량이 부족한 k0n1r0c1에 가져가세요. 도중에 k0n1r1c1, k0n1r1c0, k0n1r0c4 순서로 들르세요. 도착하면 그 나라의 {solith_jewellery} 판매 면허를 구입한 뒤에 파세요.',
  'Start in k0n0r0c0 with 30,000 gold. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 gold. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation\'s licence for {solith_jewellery} before you sell.':
    '30,000 골드를 들고 k0n0r0c0에서 시작해요. 먼저 300 골드를 내고 국제 무역 면허를 사세요. 여기서 {solith_jewellery}를 사서 물량이 부족한 k0n1r0c1에 가져가세요. 도중에 k0n1r1c1, k0n1r1c0, k0n1r0c4 순서로 들르세요. 도착하면 그 나라의 {solith_jewellery} 판매 면허를 구입한 뒤에 파세요.',
  'Earn your first gold of net profit.':
    '순이익 1 골드 벌기',
  'Earn 3,000 gold of net profit after licence costs.':
    '면허 비용을 빼고 순이익 3,000 골드 벌기',
};

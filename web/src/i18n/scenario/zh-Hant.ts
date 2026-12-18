// Plan 7D Task 3: zh-Hant translation of every RON string and scenario title/pitch.
// Keys are the exact English source strings. Node/good keys and {placeholders} are kept; substituted names
// stand in an uninflected form.
export const scenarioZhHant: Record<string, string> = {
  'First Venture': '初次經商',
  'Learn to trade: buy cheap, sell dear, deliver a contract.': '學習交易：低價買入，高價賣出，完成一份合約。',
  'Shares and Bonds': '股票與債券',
  'Grow coins through company shares and bonds.': '透過公司股票和債券讓金幣增值。',
  'Licences and Trade Abroad': '許可證與海外貿易',
  'Licences and trade between nations.': '購買許可證，在各國之間做貿易。',
  'Start in k0n0r0c1v2 with 500 coins and an empty cart. Buy cheap {produce} here, then take it to k0n0r0c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    '帶著 500 金幣和一輛空貨車，從 k0n0r0c1v2 出發。在這裡低價買入 {produce}，運到一週路程外的 k0n0r0c1。不久，鎮上的買家會來求購 6 份 {hand_tools}，鎮上就有出售。第一次出售至少能賣到買價的 1.5 倍。之後按正常市場價格交易。',
  'Make a profit on your first sale.': '第一次出售就賺到利潤。',
  'Deliver the {hand_tools} order to k0n0r0c0.': '把 {hand_tools} 的訂單送到 k0n0r0c0。',
  'Earn 1,000 coins of net profit.': '賺取 1,000 金幣淨利潤。',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward} coins. The goods are sold in the town k0n0r0c1; then travel through k0n0r0 to reach the destination.':
    '請在第 {deadline} 週前，把 {qty} 箱 {good} 送到 {dest}。承諾報酬：{reward} 金幣。貨物在 k0n0r0c1 鎮出售；然後穿過 k0n0r0 前往目的地。',
  'Robbers are waiting on the road from k0n0r0 to k0n0r0c0. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value. Choose your protection before you leave.':
    '強盜正埋伏在從 k0n0r0 到 k0n0r0c0 的路上。護衛可使遭襲機率降低 70%。保險會賠償所損失貨物價值的 80%。出發前請先選好防護。',
  'Delivery complete. Promised {reward} coins; you received {paid} coins.': '交付完成。承諾報酬 {reward} 金幣，實際收到 {paid} 金幣。',
  'Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.':
    '帶著 10,000 金幣，從 k0n0r0c0 的銀行出發。購買公司股票或國家債券。股價依據建築、現金和兩年的收益，除以 100 股得出。每家公司你最多持有 49 股，但作坊的小團體每週只回購幾股。最終財富包括金幣、存款、按市價計算的股票和按面值計算的債券。',
  'Earn 500 coins of net profit.': '賺取 500 金幣淨利潤。',
  'The tool workshop in k0n0r1c3 offers shares for about 130 coins each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c3 的工具作坊以每股約 130 金幣出售股票。也許會有一筆大訂單。現在買入股票，還是留著現金？',
  'The k0n0r1c3 workshop has won 6,000 coins of orders. Its cash and share price rise.':
    'k0n0r1c3 的作坊拿下了價值 6,000 金幣的訂單。它的現金和股價上漲。',
  'The workshop pays 10 coins for each share you hold.': '作坊為你持有的每一股派發 10 金幣。',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell your shares this week at the current price, or risk holding them.': '作坊可能丟了一艘裝載工具的船。若屬實，它可能損失大部分現金。本週按當前價格賣出股票，還是冒險繼續持有？',
  'The workshop has lost 95% of its cash. Its shares now mainly reflect the value of its buildings.': '作坊損失了 95% 的現金。它的股價現在主要反映建築的價值。',
  'Buy k0n0 bonds at the bank: 4% annual interest paid weekly into your deposit, plus a special 8% coupon in week 17. Your final wealth counts bonds at face value.': '在銀行購買 k0n0 債券：年利率 4%，每週存入你的存款，第 17 週另有 8% 的特別票息。最終財富按面值計算債券。',
  'Review your bonds before the week 17 coupon. Keep them for the payment, or sell some if you need cash. Only bonds you still hold earn the coupon.': '第 17 週的票息發放前，請檢查你的債券。想領取票息就繼續持有，需要現金就賣出一部分。只有你仍持有的債券才有票息。',
  'Two weeks until the special 8% coupon. Buy more bonds, keep your cash, or sell. Check how much you can invest before placing an order.': '距離 8% 特別票息還有兩週。可以再買債券、保留現金或賣出。下單前請先確認可投資的金額。',
  'k0n0 pays the special 8% coupon on the bonds you still hold.': 'k0n0 對你仍持有的債券支付 8% 的特別票息。',
  'Two weeks remain. Keep your investments or sell for cash. Your final wealth counts shares at market price and bonds at face value.': '還剩兩週。繼續持有投資，或者賣出換成現金。最終財富按市價計算股票，按面值計算債券。',
  'Start in k0n0r0c0 with 30,000 coins. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 coins. Travel through k0n0r0, k0n0, k0, k0n1 and k0n1r0 to k0n1r0c1, then buy that nation\'s licence for {solith_jewellery} before you sell.':
    '帶著 30,000 金幣，從 k0n0r0c0 出發。在這裡買入 {solith_jewellery}，到貨物緊缺的 k0n1r0c1 出售。先在這裡花 300 金幣買國際貿易許可證。經 k0n0r0、k0n0、k0、k0n1 和 k0n1r0 前往 k0n1r0c1，出售前先購買該國的 {solith_jewellery} 銷售許可證。',
  'Earn your first coin of net profit.': '賺到第一枚金幣的淨利潤。',
  'Earn 3,000 coins of net profit after licence costs.': '扣除許可證費用後，賺取 3,000 金幣淨利潤。',
  'k0n1 is short of this jewellery and will pay much more for it over the next weeks.':
    'k0n1 缺少這種珠寶，接下來幾週願出高得多的價錢收購。',
  'Robbers are watching the road from k0 to k0n1. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value.': '強盜正盯著從 k0 到 k0n1 的路。護衛可使遭襲機率降低 70%。保險會賠償所損失貨物價值的 80%。',
  'Buy the k0n1 licence for this jewellery before selling. Traders cannot buy this good from you without it.':
    '出售前，請先購買 k0n1 的這種珠寶的銷售許可證。沒有它，商人不能向你購買這種商品。',
};

// Plan 7D Task 3: ja translation of every RON string and scenario title/pitch.
// Keys are the exact English source strings. Node/good keys and {placeholders} are kept; substituted names
// stand in an uninflected form.
export const scenarioJa: Record<string, string> = {
  'First Venture': 'はじめての商い',
  'Learn to trade: buy cheap, sell dear, deliver a contract.': '取引の基本: 安く買って高く売り、契約を納品しましょう。',
  'Shares and Bonds': '株式と債券',
  'Grow coins through company shares and bonds.': '会社の株式と債券でコインを増やしましょう。',
  'Licences and Trade Abroad': 'ライセンスと海外貿易',
  'Licences and trade between nations.': 'ライセンスを買って、国と国の間で貿易しましょう。',
  'Start in k0n0r1c1v0 with 500 gold and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    '500ゴールドと空の荷車で、k0n0r1c1v0から始めます。ここで安い{produce}を買い、1週間先のk0n0r1c1へ運びましょう。まもなく町の買い手が、町で売っている{hand_tools}を6個求めてきます。最初の販売では、買値の1.5倍以上で売れます。その後は通常の市場価格になります。',
  'Make a profit on your first sale.': '最初の販売で利益を出す。',
  'Deliver the {hand_tools} order to k0n0r1c4.': '{hand_tools}の注文をk0n0r1c4に納品してください。',
  'Earn 1,000 gold of net profit.': '純利益1,000ゴールドを稼ぐ。',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward}. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.':
    '第{deadline}週までに、{good}を{qty}箱、{dest}に納品してください。約束の報酬: {reward}。商品はk0n0r1c1の町で売っています。そのあと、途中でk0n0r1c0に立ち寄ってから目的地へ向かいましょう。',
  'Robbers are waiting on the road from k0n0r1c0 to k0n0r1c4. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value. Choose your protection before you leave.':
    'k0n0r1c0からk0n0r1c4へ向かう道で、盗賊が待ち伏せしています。護衛を付けると襲われる確率が70%下がります。保険に入ると、失った積荷の価値の80%が戻ります。出発前に備えを選びましょう。',
  'Delivery complete. Promised {reward}; you received {paid}.': '納品完了。約束の報酬は{reward}、受け取った額は{paid}です。',
  'Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group can buy back only a few shares. Local households may buy more, as far as their savings go. Your final wealth includes coins, deposits, shares at market price and bonds at face value.':
    '10,000ゴールドを持って、k0n0r0c0の銀行から始めます。会社の株式や国債を買いましょう。株価は、建物、現金、2年分の収益を100株で割った額に基づきます。1社につき最大49株まで持てますが、工房の小さな仲間が買い戻せるのは数株だけです。地元の家計も、貯えの許す範囲でさらに買うことがあります。最終的な資産には、コイン、預金、時価の株式、額面の債券が含まれます。',
  'Earn 500 gold of net profit.': '純利益500ゴールドを稼ぐ。',
  'The tool workshop in k0n0r1c3 offers shares for about 140 gold each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c3の道具工房が、株式を1株あたり約140ゴールドで売り出しています。大きな注文が入るかもしれません。今、株式を買うか、現金を手元に残すか決めましょう。',
  'The k0n0r1c3 workshop has won 6,000 gold of orders. Its cash and share price rise.':
    'k0n0r1c3の工房が、6,000ゴールド分の注文を獲得しました。現金と株価が上がります。',
  'The workshop pays 10 gold for each share you hold.': '工房が、持っている株式1株につき10ゴールドを配当します。',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell what you can this week at the current price: the group and local households may not have the coins for every share. What you keep is at risk.': '工房が、道具を積んだ船を失ったかもしれません。本当なら、現金の大半を失うおそれがあります。今週のうちに、現在の価格で売れるだけ売りましょう。仲間や地元の家計には、全部の株式を買うだけのコインがないかもしれません。手元に残した株式は危険にさらされます。',
  'The workshop has lost 95% of its cash. Its shares now mainly reflect the value of its buildings.': '工房は現金の95%を失いました。株価は、おもに建物の価値を映すようになります。',
  'Buy k0n0 bonds at the bank: 4% annual interest paid weekly into your deposit, plus a special 8% coupon in week 17. Your final wealth counts bonds at face value.': '銀行でk0n0の債券を買いましょう。年4%の利息が毎週預金に入り、第17週には特別な8%のクーポンも付きます。最終的な資産では、債券を額面で数えます。',
  'Review your bonds before the week 17 coupon. Keep them for the payment, or sell some if you need cash. Only bonds you still hold earn the coupon.': '第17週のクーポンの前に、債券を見直しましょう。支払いを受けるなら持ち続け、現金が必要なら一部を売ります。クーポンが付くのは、その時点で持っている債券だけです。',
  'Two weeks until the special 8% coupon. Buy more bonds, keep your cash, or sell. Check how much you can invest before placing an order.': '特別な8%のクーポンまであと2週間です。債券を買い足すか、現金を残すか、売るか選びましょう。注文する前に、投資できる額を確認してください。',
  'k0n0 pays the special 8% coupon on the bonds you still hold.': 'k0n0が、まだ持っている債券に特別な8%のクーポンを支払います。',
  'Two weeks remain. Keep your investments or sell for cash. Your final wealth counts shares at market price and bonds at face value.': '残り2週間です。投資を続けるか、売って現金にしましょう。最終的な資産では、株式を時価、債券を額面で数えます。',
  'Start in k0n0r0c0 with 30,000 gold. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 gold. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation\'s licence for {solith_jewellery} before you sell.':
    '30,000ゴールドを持って、k0n0r0c0から始めます。ここで{solith_jewellery}を買い、品薄のk0n1r0c1で売りましょう。まずここで国際貿易ライセンスを300ゴールドで買います。途中でk0n1r1c1に立ち寄り、k0n1r1c0とk0n1r0c4を通ってk0n1r0c1へ行きます。そこで、売る前にその国の{solith_jewellery}の販売ライセンスを買ってください。',
  'Earn your first gold of net profit.': '初めての純利益を出す。',
  'Earn 3,000 gold of net profit after licence costs.': 'ライセンス費用を引いて、純利益3,000ゴールドを稼ぐ。',
  'k0n1 is short of this jewellery and will pay much more for it over the next weeks.':
    'k0n1ではこの宝飾品が不足していて、今後数週間は、ずっと高く買い取ってくれます。',
  'Robbers are watching the road from k0n1r1c1 to k0n1r1c0. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value.': '盗賊がk0n1r1c1からk0n1r1c0への道を見張っています。護衛を付けると襲われる確率が70%下がります。保険に入ると、失った積荷の価値の80%が戻ります。',
  'Buy the k0n1 licence for this jewellery before selling. Traders cannot buy this good from you without it.':
    '売る前に、k0n1のこの宝飾品の販売ライセンスを買いましょう。ライセンスがないと、商人はこの商品を買ってくれません。',
};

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
  'Start in k0n0r0c1v2 with 500 coins and an empty cart. Buy cheap {grain} here, then take it to k0n0r0c1, one week away. A buyer in the town will soon ask for 30 {fibre}, also sold here. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    '500コインと空の荷車で、k0n0r0c1v2から始めます。ここで安い{grain}を買い、1週間先のk0n0r0c1へ運びましょう。まもなく町の買い手が、ここでも売っている{fibre}を30個求めてきます。最初の販売では、買値の1.5倍以上で売れます。その後は通常の市場価格になります。',
  'Make a profit on your first sale.': '最初の販売で利益を出す。',
  'Deliver the {fibre} order to k0n0r0c0.': '{fibre}の注文をk0n0r0c0に納品してください。',
  'Earn 1,000 coins of net profit.': '純利益1,000コインを稼ぐ。',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward} coins. The goods are sold in the village k0n0r0c1v2, one week back if you have none with you; then travel through k0n0r0 to reach the destination.':
    '第{deadline}週までに、{good}を{qty}箱、{dest}に納品してください。約束の報酬: {reward}コイン。商品はk0n0r0c1v2の村で売っています。手元にないときは1週間戻りましょう。そのあと、k0n0r0を通って目的地へ向かいましょう。',
  'Robbers are waiting on the road from k0n0r0 to k0n0r0c0. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value. Choose your protection before you leave.':
    'k0n0r0からk0n0r0c0へ向かう道で、盗賊が待ち伏せしています。護衛を付けると襲われる確率が70%下がります。保険に入ると、失った積荷の価値の80%が戻ります。出発前に備えを選びましょう。',
  'Delivery complete. Promised {reward} coins; you received {paid} coins.': '納品完了。約束の報酬は{reward}コイン、受け取った額は{paid}コインです。',
  'Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.':
    '10,000コインを持って、k0n0r0c0の銀行から始めます。会社の株式や国債を買いましょう。株価は、建物、現金、2年分の収益を100株で割った額に基づきます。1社につき最大49株まで持てますが、工房の小さな仲間が買い戻すのは1週間に数株だけです。最終的な資産には、コイン、預金、時価の株式、額面の債券が含まれます。',
  'Earn 500 coins of net profit.': '純利益500コインを稼ぐ。',
  'The tool workshop in k0n0r1c0 offers shares for about 105 coins each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c0の道具工房が、株式を1株あたり約105コインで売り出しています。大きな注文が入るかもしれません。今、株式を買うか、現金を手元に残すか決めましょう。',
  'The k0n0r1c0 workshop has won 6,000 coins of orders. Its cash and share price rise.':
    'k0n0r1c0の工房が、6,000コイン分の注文を獲得しました。現金と株価が上がります。',
  'The workshop pays 10 coins for each share you hold.': '工房が、持っている株式1株につき10コインを配当します。',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell your shares this week at the current price, or risk holding them.': '工房が、道具を積んだ船を失ったかもしれません。本当なら、現金の大半を失うおそれがあります。今週のうちに現在の価格で株式を売るか、危険を承知で持ち続けるか決めましょう。',
  'The workshop has lost 95% of its cash. Its shares now mainly reflect the value of its buildings.': '工房は現金の95%を失いました。株価は、おもに建物の価値を映すようになります。',
  'Buy k0n0 bonds at the bank: 4% annual interest paid weekly into your deposit, plus a special 8% coupon in week 17. Your final wealth counts bonds at face value.': '銀行でk0n0の債券を買いましょう。年4%の利息が毎週預金に入り、第17週には特別な8%のクーポンも付きます。最終的な資産では、債券を額面で数えます。',
  'Review your bonds before the week 17 coupon. Keep them for the payment, or sell some if you need cash. Only bonds you still hold earn the coupon.': '第17週のクーポンの前に、債券を見直しましょう。支払いを受けるなら持ち続け、現金が必要なら一部を売ります。クーポンが付くのは、その時点で持っている債券だけです。',
  'Two weeks until the special 8% coupon. Buy more bonds, keep your cash, or sell. Check how much you can invest before placing an order.': '特別な8%のクーポンまであと2週間です。債券を買い足すか、現金を残すか、売るか選びましょう。注文する前に、投資できる額を確認してください。',
  'k0n0 pays the special 8% coupon on the bonds you still hold.': 'k0n0が、まだ持っている債券に特別な8%のクーポンを支払います。',
  'Two weeks remain. Keep your investments or sell for cash. Your final wealth counts shares at market price and bonds at face value.': '残り2週間です。投資を続けるか、売って現金にしましょう。最終的な資産では、株式を時価、債券を額面で数えます。',
  'Start in k0n0r0c1v3 with 30,000 coins. Buy {salt} here and sell it in k0n1r0c0, where it is scarce. First buy the international trade licence here for 300 coins. Travel through k0n0r0c1, k0n0r0, k0n0, k0, k0n1 and k0n1r0 to k0n1r0c0, then buy that nation\'s licence for {salt} before you sell.':
    '30,000コインを持って、k0n0r0c1v3から始めます。ここで{salt}を買い、品薄のk0n1r0c0で売りましょう。まずここで国際貿易ライセンスを300コインで買います。k0n0r0c1、k0n0r0、k0n0、k0、k0n1、k0n1r0を通ってk0n1r0c0へ行き、売る前にその国の{salt}の販売ライセンスを買ってください。',
  'Earn your first coin of net profit.': '初めての純利益を出す。',
  'Earn 3,000 coins of net profit after licence costs.': 'ライセンス費用を引いて、純利益3,000コインを稼ぐ。',
  'k0n1 is short of this salt and will pay much more for it over the next weeks. Traders have limited cash: expect to sell only about a dozen units in a week.':
    'k0n1ではこの塩が不足していて、今後数週間は、ずっと高く買い取ってくれます。商人の持つ現金には限りがあるので、1週間に12個ほどしか売れないでしょう。',
  'Robbers are watching the road from k0 to k0n1. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value.': '盗賊がk0からk0n1への道を見張っています。護衛を付けると襲われる確率が70%下がります。保険に入ると、失った積荷の価値の80%が戻ります。',
  'Buy the k0n1 licence for this salt before selling. Traders cannot buy this good from you without it.':
    '売る前に、k0n1のこの塩の販売ライセンスを買いましょう。ライセンスがないと、商人はこの商品を買ってくれません。',
};

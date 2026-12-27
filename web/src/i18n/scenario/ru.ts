// Plan 7D Task 3: ru translation of every RON string and scenario title/pitch.
// Keys are the exact English source strings. Node/good keys and {placeholders} are kept; substituted names
// stand in an uninflected form.
export const scenarioRu: Record<string, string> = {
  'First Venture': 'Первая сделка',
  'Learn to trade: buy cheap, sell dear, deliver a contract.': 'Основы торговли: покупайте дёшево, продавайте дорого, выполните контракт.',
  'Shares and Bonds': 'Акции и облигации',
  'Grow coins through company shares and bonds.': 'Приумножайте монеты с помощью акций компаний и облигаций.',
  'Licences and Trade Abroad': 'Лицензии и заморская торговля',
  'Licences and trade between nations.': 'Лицензии и торговля между странами.',
  'Start in k0n0r1c1v0 with 500 gold and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    'Начало: k0n0r1c1v0, 500 золотых монет и пустая телега. Купите здесь дёшево товар {produce} и отвезите его в k0n0r1c1 (в неделе пути). Скоро покупатель в городе попросит 6 единиц товара {hand_tools}, его продают в городе. Первая продажа принесёт не меньше 1,5 цены покупки. После неё действуют обычные рыночные цены.',
  'Make a profit on your first sale.': 'Получите прибыль с первой продажи.',
  'Deliver the {hand_tools} order to k0n0r1c4.': 'Доставьте заказ на товар {hand_tools} в k0n0r1c4.',
  'Earn 1,000 gold of net profit.': 'Заработайте 1 000 золотых монет чистой прибыли.',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward}. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.':
    'Доставьте ящиков: {qty}. Товар: {good}. Пункт назначения: {dest}. Срок: неделя {deadline}. Обещанная награда: {reward}. Товар продаётся в городе k0n0r1c1. По пути к цели остановитесь в городе k0n0r1c0.',
  'Robbers are waiting on the road from k0n0r1c0 to k0n0r1c4. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value. Choose your protection before you leave.':
    'На дороге между k0n0r1c0 и k0n0r1c4 вас ждут разбойники. Охрана снижает шанс нападения на 70%. Страховка возвращает 80% стоимости потерянного груза. Выберите защиту до отъезда.',
  'Delivery complete. Promised {reward}; you received {paid}.': 'Доставка завершена. Обещано: {reward}; получено: {paid}.',
  'Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group can buy back only a few shares. Local households may buy more, as far as their savings go. Your final wealth includes coins, deposits, shares at market price and bonds at face value.':
    'Начало: банк, пункт k0n0r0c0, 10 000 золотых монет. Покупайте акции компаний или государственные облигации. Цена акций учитывает здания, деньги и доход за два года, разделённые на 100 акций. Вы можете держать не более 49 акций одной компании, но небольшая группа мастерской может выкупить лишь несколько акций. Местные жители могут купить ещё, насколько хватит их сбережений. Итоговое богатство складывается из монет, вкладов, акций по рыночной цене и облигаций по номиналу.',
  'Earn 500 gold of net profit.': 'Заработайте 500 золотых монет чистой прибыли.',
  'The tool workshop in k0n0r1c3 offers shares for about 140 gold each. A large order may be coming. Buy shares now, or keep your cash.':
    'Инструментальная мастерская, пункт k0n0r1c3, предлагает акции примерно по 140 золотых монет. Возможно, будет большой заказ. Купите акции сейчас или сохраните деньги.',
  'The k0n0r1c3 workshop has won 6,000 gold of orders. Its cash and share price rise.':
    'Мастерская, пункт k0n0r1c3, получила заказов на 6 000 золотых монет. Её деньги и цена акций растут.',
  'The workshop pays 10 gold for each share you hold.': 'Мастерская платит 10 золотых монет за каждую вашу акцию.',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell what you can this week at the current price: the group and local households may not have the coins for every share. What you keep is at risk.': 'Возможно, мастерская потеряла корабль с инструментами. Если это так, она может лишиться почти всех денег. Продайте на этой неделе по текущей цене сколько сможете: у группы и местных жителей может не хватить монет на все акции. Оставшиеся акции под угрозой.',
  'The workshop has lost 95% of its cash. Its shares now mainly reflect the value of its buildings.': 'Мастерская потеряла 95% своих денег. Теперь цена её акций в основном отражает стоимость зданий.',
  'Buy k0n0 bonds at the bank: 4% annual interest paid weekly into your deposit, plus a special 8% coupon in week 17. Your final wealth counts bonds at face value.': 'Покупайте облигации в банке, страна k0n0: 4% годовых выплачиваются каждую неделю на ваш вклад, плюс особый купон 8% на неделе 17. Итоговое богатство учитывает облигации по номиналу.',
  'Review your bonds before the week 17 coupon. Keep them for the payment, or sell some if you need cash. Only bonds you still hold earn the coupon.': 'Проверьте свои облигации до купона на неделе 17. Сохраните их ради выплаты или продайте часть, если нужны деньги. Купон получат только те облигации, которые у вас останутся.',
  'Two weeks until the special 8% coupon. Buy more bonds, keep your cash, or sell. Check how much you can invest before placing an order.': 'До особого купона 8% две недели. Купите ещё облигаций, сохраните деньги или продайте. Перед заказом проверьте, сколько вы можете вложить.',
  'k0n0 pays the special 8% coupon on the bonds you still hold.': 'Страна k0n0 выплачивает особый купон 8% по облигациям, которые остались у вас.',
  'Two weeks remain. Keep your investments or sell for cash. Your final wealth counts shares at market price and bonds at face value.': 'Осталось две недели. Сохраните вложения или продайте их за деньги. Итоговое богатство учитывает акции по рыночной цене и облигации по номиналу.',
  'Start in k0n0r0c0 with 30,000 gold. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 gold. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation\'s licence for {solith_jewellery} before you sell.':
    'Начало: пункт k0n0r0c0, 30 000 золотых монет. Купите здесь товар {solith_jewellery} и продайте там, где его не хватает: k0n1r0c1. Сначала купите здесь лицензию на международную торговлю за 300 золотых монет. По пути остановитесь в k0n1r1c1, затем следуйте через k0n1r1c0 и k0n1r0c4 в k0n1r0c1. Перед продажей купите там лицензию этой страны на товар {solith_jewellery}.',
  'Earn your first gold of net profit.': 'Заработайте первую золотую монету чистой прибыли.',
  'Earn 3,000 gold of net profit after licence costs.':
    'Заработайте 3 000 золотых монет чистой прибыли после расходов на лицензии.',
  'k0n1 is short of this jewellery and will pay much more for it over the next weeks.':
    'В стране k0n1 не хватает этих украшений, и в ближайшие недели за них заплатят куда больше.',
  'Robbers are watching the road from k0n1r1c1 to k0n1r1c0. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value.': 'Разбойники следят за дорогой из k0n1r1c1 в k0n1r1c0. Охрана снижает шанс нападения на 70%. Страховка возвращает 80% стоимости потерянного груза.',
  'Buy the k0n1 licence for this jewellery before selling. Traders cannot buy this good from you without it.':
    'Купите лицензию страны k0n1 на эти украшения до продажи. Без неё торговцы не смогут купить у вас этот товар.',
};

// Exact authored amounts are already in gold. Only legacy contract amounts carry raw silver.
const legacyText = new Map([
  ["Start in k0n0r1c1v0 with 500 coins and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.", "Start in k0n0r1c1v0 with 500 gold and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply."],
  ["Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.", "Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value."],
  ["Earn 500 coins of net profit.", "Earn 500 gold of net profit."],
  ["Earn 1,000 coins of net profit.", "Earn 1,000 gold of net profit."],
  ["The tool workshop in k0n0r1c3 offers shares for about 140 coins each. A large order may be coming. Buy shares now, or keep your cash.", "The tool workshop in k0n0r1c3 offers shares for about 140 gold each. A large order may be coming. Buy shares now, or keep your cash."],
  ["The k0n0r1c3 workshop has won 6,000 coins of orders. Its cash and share price rise.", "The k0n0r1c3 workshop has won 6,000 gold of orders. Its cash and share price rise."],
  ["The workshop pays 10 coins for each share you hold.", "The workshop pays 10 gold for each share you hold."],
  ["Start in k0n0r0c0 with 30,000 coins. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 coins. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation's licence for {solith_jewellery} before you sell.", "Start in k0n0r0c0 with 30,000 gold. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 gold. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation's licence for {solith_jewellery} before you sell."],
  ["Earn your first coin of net profit.", "Earn your first gold of net profit."],
  ["Earn 3,000 coins of net profit after licence costs.", "Earn 3,000 gold of net profit after licence costs."],
]);

const legacyOffer = /^(Deliver \d+ crates of \{\w+\} to \w+ by week \d+\. Promised reward: )(-?\d+) coins(\. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination\.)$/;
const legacyDelivery = /^Delivery complete\. Promised (-?\d+) coins; you received (-?\d+) coins\.$/;

export function normalizeScenarioMoneyText(text: string, formatSilver: (amount: string) => string): string {
  const known = legacyText.get(text);
  return (known ?? text)
    .replace('Your final wealth includes coins, deposits, shares at market price and bonds at face value.',
      'Your final wealth includes cash, deposits, shares at market price and bonds at face value.')
    .replace('the group and local households may not have the coins for every share.',
      'the group and local households may not have the cash for every share.')
    .replace(legacyOffer, (_, prefix, reward, suffix) => prefix + formatSilver(reward) + suffix)
    .replace(legacyDelivery, (_, reward, paid) =>
      `Delivery complete. Promised ${formatSilver(reward)}; you received ${formatSilver(paid)}.`);
}

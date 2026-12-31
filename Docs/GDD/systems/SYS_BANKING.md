---
doc: SYS-BANKING
title: Banks, exchange and loans
status: draft
updated: 2026-12-20
related: [SYS-TRAVEL-COSTS, SYS-INVENTORY, SYS-PRODUCTION, SYS-MERCHANTS, SYS-PLAYER-START, DEC-030, DEC-031, DEC-032, DEC-033, DEC-036, DEC-037, DEC-038, DEC-039, DEC-041, DEC-144, DEC-145]
---

# Banks, exchange and loans

## Purpose
Money has a place: national banks hold it, international banks change it, and loans let the business grow
faster than its cash at the risk of losing what it owns.

## Rules
- [Confirmed] A merchant group below zero sells the bills it holds to its nation's households, below face, at a price that follows whether the traders can pay (DEC-122). Traders may owe on bills no more than the coins they hold (DEC-123).
- [Confirmed] Each nation runs a bank with branches only at its core towns (DEC-104, which replaces every city of DEC-032).
- [Confirmed] National banks belong to their nation and international banks to their continent (DEC-041).
- [Confirmed] Money is aggregated as each nation's total and each continent's total (DEC-041).
- [Confirmed] A nation's branches are linked: money deposited at one branch is available at the others in
  that nation (DEC-032).
- [Confirmed] Each continent has one international bank, in a city designated in the map data (DEC-032,
  DEC-036).
- [Confirmed] At the international bank's node, coins are exchanged at the exchange rate, minus a fee whose
  rate is a config value (DEC-032, DEC-036).
- [Confirmed] The national bank keeps deposits apart from the state's own coins, never spends or lends them,
  and pays no interest on them; it serves the player only through the player's company (Plan 4a, replaces the
  interest of DEC-036).
- [Confirmed] Full reserve: no bank creates money by lending. In every account that holds customers' coins, the
  coins equal the claims on them every turn (DEC-144, DEC-145).
- [Confirmed] Each nation has two private banks, a postal bank and a trade bank, with a branch in every city of the
  nation. They are interest groups; households may use them. They take demand deposits (no interest, never lent)
  and time deposits, lend, invest their own capital, run a public fund each and sell price cover (DEC-145).
- [Confirmed] A time deposit has a fixed term and funds a loan only when the loan ends before it matures. Its
  depositors bear a loss in proportion; the interest is what the loans paid, less the bank's margin; there is no
  early withdrawal (DEC-145).
- [Confirmed] Households' margin credit, bill discounting and price cover are the private banks' business, not the
  national bank's. Margin debt is funded from a bank's own capital only (DEC-145).
- [Confirmed] Each lender has its own loan rate; a borrower takes the cheapest lender that has the money and a
  branch it can reach. The player names the lender; one loan per borrower and lender (DEC-145).
- [Confirmed] The postal bank holds the monopoly of the nation's post: a post office at every populated node,
  weekly postage, and money orders within the nation whose coins are held in full until paid out (DEC-145).
- [Confirmed] The trade bank guarantees bills for a commission and sets aside the full face of each from its
  capital; a large bill is issued only with a guarantee. The player's bills stay closed (DEC-102, DEC-145).
- [Confirmed] The player gains control of a bank only by buying its shares at one of its branches, and then sets
  its policy within bounds; the postal bank cannot be controlled (DEC-145).
- [Confirmed] A share count changes by a paid issue, a bonus issue, a consolidation or a cancellation, each its own
  event, for banks, facilities and ventures. In a paid issue the player has the first refusal (DEC-145).
- [Confirmed] A bank under its capital floor stops new loans, investing and price cover, and is recapitalised
  after some weeks; customers' accounts are never touched (DEC-145).
- [Draft] The values of the rules above (terms, margin, fees, floors, the start capital, share counts) are the
  Planner's and are listed in `02_Data_Formats.md`. Measured over 30 years on three seeds, no value was tuned:
  the private banks lend little, no bank needed recapitalising, and the funds often cannot pay a redemption in
  full (DEC-145, Limits).
- [Confirmed] At nodes with a branch, purchases can be paid from deposits (DEC-036): from national custody at the
  national bank's branch, or from a demand deposit at a branch of the private bank that holds it (DEC-145).
- [Confirmed] Cash is carried in continents' coins; foreign coins are obtained only by exchanging at an
  international bank (DEC-031).
- [Confirmed] Exchange rates follow each continent's price index, divided by the trust in its money, so an inflating
  or a debased coin weakens (DEC-030, DEC-148).
- [Confirmed] Groups may keep custody at the national bank of their home nation. What they entrust is the nation's
  national credibility, which lowers the spread on its bonds (DEC-148).
- [Confirmed] A trade bank is also the money changer: it sells the continent's standard coin into the player's
  hoard and buys hoarded coins back, at the year's premium and a fee. It carries the risk that a debasement raises
  the premium; its guarantee reserve is never used (DEC-148).
- [Confirmed] Households put idle money by before they place it with a bank while their continent's money is under
  full quality, so hoarding takes money away from lending (DEC-148).
- [Confirmed] Banks lend to the player, NPC facilities and NPC merchant groups (DEC-033, DEC-037). A nation has
  three lenders: its national bank, with policy loans from the treasury's surplus to collective actors only, and
  its two private banks (DEC-145).
- [Confirmed] The loan limit is based on the value of collateral (DEC-037). Besides facilities, bank
  deposits, owned ships, cargo stored in warehouses and cargo on the cart count (DEC-038), and shares and
  land at their price (DEC-130).
- [Confirmed] A credit crunch lifts loan rates as a rate spike does (DEC-134).
- [Confirmed] Financial events follow the asset markets (DEC-131): a burst brings a credit crunch on the nations its
  market reaches. The shipped data draws none at random.
- [Confirmed] A margin call: when the debt rises above a share of the collateral, the player has some weeks
  to bring it back, then the bank sells shares and land until it is within the loan-to-value (DEC-130).
- [Confirmed] Villages have no bank, so a new player cannot borrow at first (DEC-040).
- [Confirmed] Loans are repaid in weekly instalments; interest rate and term are config values (DEC-037).
- [Confirmed] After a grace period, an unpaid loan leads to seizure of the collateral (DEC-037, DEC-038).
- [Confirmed] A seized facility is auctioned; the player may bid. With no winning bid it is sold to a new
  NPC operator (DEC-039). A player's facility that goes bankrupt is auctioned the same way (DEC-145).
- [Confirmed] So is a bankrupt NPC facility without a loan when its group cannot fill its cash, or it has no
  group (user, 2026-12-27): the bank of its nation auctions it with no loan to repay, and the proceeds are the
  residual below; without a group its part stays with the bank. The old group may buy it back. A consolidation of its shares that is due
  comes first and takes its remainders from the group; what the group holds after it decides.
- [Confirmed] Each week from the closing turn on, the facility goes to the first that can pay (user,
  2026-12-27): the player's bid at the reserve or above; the family of its node; the richest family seated in
  its nation; the richest seated on its continent. A family is a private enterprise that is not the player's;
  guilds, companies and nobles do not buy here. It needs the coins for the reserve and its new manager's
  starting cash, and an asking price above that sum. Equal cash: the lowest group id.
- [Confirmed] While nobody buys, the reserve falls in steps down to a floor (user, 2026-12-27). A family pays
  the lowered reserve, the player the bid. No family is founded for an auction, no facility is removed, and
  the bank ends no auction by itself.
- [Confirmed] A winning bid also brings a facility cash below zero to zero (user, 2026-12-27). The arrears are
  read at the close. If the player cannot pay both, the bid does not win that week and stays in the auction.
- [Confirmed] Proceeds left after repaying the debt are the residual: they are paid to the facility's holders by
  share, and its shares are cancelled (DEC-145; before it they went to the bank, DEC-039).
- [Draft] Interest rates, fee rate, loan-to-value ratio, term and grace period start as placeholder
  config values.
- [Draft] Collateral valuation (facility value, cargo at local market price) and the auction length and
  reserve price start as placeholder config values.
- [Confirmed] A nation's total counts held cash (in transit included), deposits and bank reserves; cash
  counts toward the nation where it is now (DEC-042).
- [Confirmed] Each national mint credits its own wallet. The continent's ledger by issuer and fineness sums to its coin supply. A continent without nations records issuer −1 and never advances its path (DEC-146).
- Each year the mint divides the gap below the path by available bullion value. A nation cannot strike offered bullion, fractional carry or more than its share. Rounding leaves room unused. The international bank draws any refill in proportion to spendable national balances.
- [Draft] Below target, the crown buys mine and works output first, then bids at the capital. At target it retains a standing bid at the pre-emption price. Purchases respect a floor of 50% of the wallet target (DEC-147).
- A purchase charges the wallet immediately. Mint gain is the face value struck less the average cost of metal used, recorded when struck. For each nation and metal, measure the balance in fine thousandths. Opening stock + purchases by pre-emption + raw market purchases + metal recovered by melting − sales − metal struck = closing bullion + outstanding offers + fractional carry.
- [Confirmed] Totals drive loan interest, the price index (continent total) and financial events (DEC-042).
  Until households spend (P13b) the index follows the coin supply; then the published continent total
  (DEC-062; built in P13d: the index is the published total over the total at world start, which equals
  the starting coin supply, so a year's minting reaches prices with the next year's statistics).
- [Confirmed] Money is created only by minting (DEC-061). Tolls and license prices go to the nation's
  reserve; the state spends reserves above a target as public wages; auction buyers and new operators
  pay from their group's cash (DEC-061).
- [Draft] Claude's proposals, built in P13a (money conservation) and P13b (households and floats):
  - Traders hold one float per nation; a continent's own float covers nodes above nation level. Markets
    pay sellers out of the float where the seller stands, never more than it holds, and buyers pay into
    it. Households hold cash per node; wages and fees go to them (SYS-MARKETS).
  - At the start, each international bank gets 2% of its continent's coin supply
    (`bank.international_reserve_permille`); of the rest of the supply nobody holds, the nations' floats
    get 90% (previous: 10%, DEC-094; `markets.trader_float_permille`, split by the nations' population) and
    the households the rest (by each node's population), so that each continent's money equals its coin supply.
  - Households lend to their nation's float while traders keep up their payments (DEC-092, DEC-094): 1% a week
    of their cash beyond 26 weeks of spending, at 5% a year, paid back over 52 weeks within 25% of the float
    (`traders.*`). The bank can lend the same way; it does not in the sample data.
  - Traders pay sellers the price less their margin. A float above eight weeks of households' wishes pays 2% a week of
    the excess to the nation's households (DEC-098).
  - Credit among NPCs (DEC-097; the player has no commands for it yet):
    - Traders who cannot pay a merchant give a bill, due in 8 weeks, up to 8 weeks of households' wishes less what
      they owe. The bank pays the seller the face less 2% as far as it has coins above half its reserve target;
      otherwise the seller holds it. Due bills are paid from at most 25% of the float a week, and a bill 26 weeks
      overdue is protested at the holder's loss. Those lost claims are no coins, so a continent's money stands.
    - A nation whose towns fall short of necessities sells bonds for the shortfall, up to 30% of its share of the
      coin supply, and pays the towns with the coins: 4% a year over 20 years, from its spendable reserve. It sells none
      while behind on them or in a credit crunch.
    - A group feeds a facility short of 4 weeks of working cash, if its output is worth more than its inputs, from its
      own money above its starting cash, then from bonds up to 50% of its facilities' value: 7% a year over 10 years.
      26 weeks behind, it defaults and its holders lose what is left.
    - The lower bond limit for a founded company is 25% of its facilities' value. The 50% limit applies if members
      with unlimited liability hold at least 25% of the founding stake by base value. Estates do not count toward
      that share. Above its limit, the company keeps repaying on schedule and issues no new bonds (DEC-097, NC27).
    - The player trades bonds only, at the issuer's bank, never bills; what they pay goes to the player's account (DEC-102).
    - Banks sell merchants price cover (DEC-099, SYS-MERCHANTS).
    - Bonds are bought by households, 0.5% a week of their cash beyond 26 weeks of spending, and by groups, 0.5% a week of
      their cash beyond twice their starting cash. `BillTable`, `BondTable` and `BillRoom` are saved.
  - Nations keep their international bank between 2% and 4% of the coin supply, out of and into their reserves, so a
    one-sided surplus on trade does not stop the trade (DEC-096).
  - Exchange takes the coins handed in into their continent's international bank and pays the coins
    handed out from theirs, and is refused when that bank lacks them. A payment that settles a debt in
    another continent's coin (seized deposits, cargo sold for a foreign lender, an auction abroad) moves
    the value through both international banks.
  - A new operator's arrival settles the old operator's cash with the nation's households by population
    (arrears are wages and bills they never get); the starting cash comes from the owning group
    only. (P13d: charged to the node's households alone, the cities where firms are based
    went into debt and stopped buying; outside any nation, the node's households.) A seized ship is bought by the lending nation's traders. Robbed coins go to the households
    where the trip began. Insurance premiums go to the lowest-numbered guild of the origin city (else its
    households); refunds come from that guild's cash, then the households. Facility sale proceeds go to
    the seller's group; the company's founding money becomes its cash. A ship is bought from and sold back
    to the port's households.
  - Seized cargo and a defaulted merchant's cargo are sold only as far as the traders there can pay; the
    rest stays where it was. What a bankrupt merchant could not sell goes to its estate, which sells it
    later for the creditors; a surplus is the merchant's.
  - Measured in the sample world over eight years (continent 0): each continent's money equals its coin
    supply every turn. Households start with 3.1M and spend down to about 1.2M by year 4; the floats run
    dry in the third year and then cap payouts, so facility cash (1.4M) and reserves (4.5M by year 8)
    hold what they collect. Prices sit at about 2 to 2.9 times their base price. Dividends and state
    spending (P13c) are what return that money to households.
- [Draft] Claude's proposals, built in P13c (state spending):
  - A nation's reserve target is twice its share of the initial reserve share of the current coin supply
    (`bank.state_reserve_target_permille`, 2000; 10% of the supply split evenly over the continent's
    nations). Each week the state spends 2% of its reserve above the target
    (`bank.state_spending_permille`) as public wages to the nation's households, by population.
  - Measured in the sample world over ten years (continent 0) with dividends and state spending: money
    circulates. Households fall from 3.1M to 2.2M in year 2 and recover to 4.0M by year 9; floats hold
    0.33 to 0.6M; facility cash stays near 0.2M; groups grow from 0.15M to 0.55M; reserves settle near
    2.2M against a target of about 1.7M. To retune in P13d: prices climb from 1.1 to 3.9 times their base
    price (the coin supply index reaches 1.66); population falls about 2.7% a year (necessities priced
    out in 7 of 18 populated nodes, whose budgets bind); derived income per head falls to about a tenth of
    the starting parameter; NPC loan defaults run at 100 to 160 a year.
- [Draft] Claude's retuning, P13d (sample world, ten years, both continents unless noted):
  - Diagnosis: the 3.9x average price came from goods nobody sells, which sit at their choke price;
    stocked goods traded at 0.5 to 0.8 of their anchor. Population fell because its need counted goods no
    market offered (half the people live at continent and nation nodes, where nothing is ever stocked)
    and because cities' households carried every failed firm's start-up cash. Most defaults came from
    four smithies per city glutting tools (977 in stock at one city, at a tenth of the anchor) and from
    bakeries in villages without wheat.
  - Changes: the index from published totals; population needs count usually traded goods (DEC-067);
    operator funding spread over the nation; routes up to nation and continent markets (DEC-068);
    input-aware spawning and more demand for tools (DEC-069); income per head defaults near measured
    income (SYS-MARKETS).
  - Result (continent 0): the index runs 1.00 to 1.67 with the minting; stocked goods trade at 0.7 to 1.1
    of their anchor; population falls about 1.0% a year (was 2.7%); households hold 2.5 to 2.7M, facilities
    0.27M, reserves settle near 2.1M. NPC defaults run at about 25 in year 1 and 80 to 130 a year later
    (both continents); merchant bankruptcies fall from about 28 to about 5 a year.
  - Left for later:
    - Floats grow to 1.6M and groups to 1.2M: floats have no outflow but sales (a rule is undecided), and
      P16 invests groups' cash.
    - City and region budgets bind at 3 to 22%: they earn about 1,000 coins a week and wish for about 4,500,
      while villages hold 24 to 225k. This is why smithies still default 330 times in ten years, and why
      population falls.
    - Continent nodes still get no goods: the nation's households buy what arrives first, so their 1.2M
      stays idle in the sample world.
- [Confirmed] Financial state is recorded quarterly; statistics are published yearly, and NPC agents use the
  same published statistics at the same time (DEC-043).
- [Confirmed] Banks lend only from their reserves; a nation can run out of credit (DEC-046). A private bank lends
  its own capital and the time deposits that outlast the loan (DEC-145).
- [Confirmed] Financial events trigger with a low random probability (DEC-044).
- [Confirmed] Effects: credit crunch stops new loans, loan rates spike (DEC-044). There is no bank run: every
  deposit is kept in full (Plan 4a).
- [Confirmed] An event lasts until conditions recover, at least one quarter (DEC-044).
- [Confirmed] Published statistics include the price index and inflation (DEC-044).
- [Confirmed] An event ends when the reserve ratio returns above a config threshold, after at least one
  quarter (DEC-047).

- [Draft] Placeholders: starting reserves 10% of each continent's coin supply split over its nations;
  exchange fee 3%; loan interest 10% a year, 52-week term, loan-to-value 50%;
  grace 4 weeks; auction 2 weeks with a first reserve of 80% of the facility's value, which then falls every
  4 weeks by 10% of the reserve before, down to 30% of the first and never below 1 coin; facility values
  3,000 / 8,000 / 5,000 per tier and level (`bank.*`, `facility.<tier>.value`).
- [Draft] Claude's proposals, built in P9:
  - Deposits sit in the bank's custody, beside the state's reserve, so a withdrawal needs the balance alone
    (Plan 4a).
  - Before DEC-146, minted coins were split evenly over the continent's nations; the remainder stays with the
    international bank, which also keeps exchange fees.
  - An international bank changes its own continent's coin into another's and back.
  - Loan interest for the whole term is added up front, repaid in equal weekly instalments; one loan per
    bank at a time; early repayment is allowed at a branch.
  - Instalments are taken automatically, from the deposit with the lender first, then from the coins of
    that continent the player carries, wherever they are.
  - Seizure takes deposits (any bank), then warehouse cargo, then the cart (at one of the lender's
    branches), then the ship, then shares and land (DEC-130), then facilities, until the debt is covered. Cargo is sold at the nearest market; what
    exceeds the debt goes to the bank. Debt left after all assets stays owed. Only auctions for the
    player's own loan count as covering it.
  - A winning bid is paid when the auction closes, and the arrears with it, from the coins and then the
    deposits of the facility's continent, never from the margin of a short sale; without a winning bid a
    family buys at the reserve of that week.
- [Draft] Claude's proposals, built in P9b:
  - A nation's money total is the positive cash held at its nodes (player, merchant groups, facilities,
    interest groups) plus its bank's reserve and the deposits it keeps. Coins
    held outside any nation (carried abroad, or at continent-level nodes) count only toward their
    continent's total, as does the international bank's reserve. A merchant group's coins are its home
    continent's, wherever it is (DEC-107).
  - Reserve ratio = reserve / (reserve + loan balances owed to the bank, the player's and NPCs'). It is
    1.0 for a bank that has lent nothing.
  - Loan rate = base rate (10%) times target ratio / reserve ratio when the ratio is below the target
    (50%), capped at 3 times the base; taken at each quarter's end and used for all new loans
    (`bank.target_reserve_permille`, `bank.max_rate_multiplier_permille`).
  - NPC facilities and merchant groups whose cash ended a week below zero borrow the shortfall plus 8
    weeks of upkeep from their nation's bank, up to 50% of their collateral: the facility's value, or the
    cargo a merchant group carries at nearest-market prices (an idle, empty group gets nothing). One loan
    per borrower, at most 10% of the bank's reserve each, repaid over 26 weeks
    (`bank.npc_buffer_weeks`, `bank.npc_max_reserve_share_permille`, `bank.npc_loan_term_weeks`).
    A merchant that is bankrupt or dormant, or lost a loan or a bill in the last 52 weeks
    (`merchants.loan_wait_weeks`), gets none.
  - NPC instalments come out of the borrower's cash. After the grace period a facility is seized and
    auctioned (the player may bid; the proceeds go to the bank); a merchant group's cargo is sold at the
    nearest market, also abroad, and the rest stays owed until its bankruptcy, at the latest 26 weeks
    overdue (`merchants.loan_default_weeks`). An NPC facility going bankrupt with a loan is seized the
    same way; a merchant going bankrupt pays its loan from the pledged cargo and then by the
    order of its debts; the rest is written off, and what its estate earns later is a recovery. Buying an NPC facility costs at
    least its value and the cash it holds (DEC-107) and repays its loan from the price; the bank writes
    off what the price does not cover.
  - Quarters are 13 weeks; a record is taken in the last week of each quarter (turns 12, 25, 38, 51 of a
    year), and the last 20 records are kept (`finance.history_quarters`). Each new year publishes, from the
    last record, every nation's total, reserve ratio and loan rate and every continent's total, price
    index and inflation (change of the price index since the previous publication).
  - Financial events: 2% chance per nation and quarter (`finance.event_chance_permille`), credit
    crunch or rate spike with equal chance. A credit crunch stops new loans to the player and NPCs; a rate
    spike doubles the loan rate. An event ends at a
    quarter's end at least 13 weeks after it began once the reserve ratio is 50% or more
    (`finance.rate_spike_permille`, `finance.event_end_reserve_permille`).
  - The price index follows the published continent total (DEC-062).

## Flow (loan)
```mermaid
stateDiagram-v2
    [*] --> Active: loan taken
    Active --> Repaid: paid in full
    Active --> Overdue: payment missed
    Overdue --> Active: arrears paid
    Overdue --> Seizure: grace period over
    Repaid --> [*]
    Seizure --> [*]
```

## Edge cases
- Player where there is no branch: no deposit or withdrawal there until reaching a core town (DEC-104).
- Player on another continent without that continent's coins: must reach the international bank first, or
  sell goods for local coins.
- A founded company behind on a debt (DEC-160) takes its coins out of national custody and keeps no reserve
  until it has paid; it buys no bonds and makes no deposits.
- While winding up, a founded company services existing debt and takes on no new loan or bond. When only
  coins remain and its hires have ended, it assesses the final taxes. If it can pay in full, it pays rank 1
  debts, redeems every bond early at face plus accrued interest, then pays capital debts and closes.
- A shortfall at closing puts the company into bankruptcy that week. In bankruptcy, payments by the company
  and interest on bonds and late debts pause until the final settlement. Its workshops keep servicing their
  own loans. Their lenders cannot seize them for those loans or set the loans off against custody.
  Creditors receive the proceeds of sales and any contributions from members with unlimited liability.
  Holders share the bond payment in proportion to face plus unpaid interest. Unpaid claims end at settlement.
- A joint-stock company's statements are public from the day it is founded (NC22).
- At its scheduled investment turn, an open joint-stock company may issue shares for the remaining cost of a viable project after using available cash and debt room (NC22). The funds of its nation buy at the current quote, with the number of shares rounded up to cover the gap. The issue and the project settle in the same week or neither proceeds. There is no issue for working cash, while behind on debt, once stopped, at nonpositive net worth or when the market premium is below one. The proceeds are capital, and the player has no right of first refusal on this issue.
- Time deposits of a stopped company come back at their date.

## Engine notes (Plan 4a)
The rules of DEC-145 live in `engine/fes-sim/src/agents/private_banks/`: `deposits` (custody and demand vaults),
`term` (buckets and their funding), `lender` (the three lenders, rates, write-offs), `invest`, `fund`, `shares`
and `resolution` (ownership, policy, recapitalisation), `postal`, `guarantee`; `agents/share_capital.rs` holds
the share counts of facilities and ventures. `PrivateBankSystem` runs in the Finance phase. The player's
commands are in `commands/private_bank.rs`; the screens read `views/private_banks.rs`. Saved sections, events,
commands and views are listed in `02_Data_Formats.md`. `tests/private_banks_long.rs` checks full reserve, the
coins of each continent and the share counts every turn for thirty years on three seeds.

DEC-152 (one stock market per continent): `agents/trade_place.rs` says where the player may trade a continent's
shares (any branch of it, or a nation's unified exchange at its capital, the price brought across through the
international reserves). The player's short margin, proceeds and licence deposit sit in a private bank's demand
vault; a forced buy-back or a dividend owed on a short is lent from that bank's capital (`shorts::lend_to_player`).
`private_banks/fund_shorts.rs` has the funds sell short while their market is heated, with no loan.
`agents/share_income.rs` keeps the player's share income for the year's tax. `tests/common/banks.rs`
`assert_asset_credit_is_private` (K1) is part of the long gate: no loan from a customer account, and a bank's
asset credit within its capital and time deposits.

DEC-148 (Plan 4c): `economy/credibility.rs` holds the figures and `credibility_math.rs` their formulas;
`national_credibility.rs` moves and counts custody; `emergency.rs`, `debasement.rs`, `recoinage.rs` and
`standard_coin.rs` are the yearly steps, in the order of `coinage_system.rs`; `hoards.rs` keeps the hoards, and
`commands/hoard.rs` is the counter. `year_figures.rs` splits the running totals by year for `views/credibility.rs`.
`tests/credibility_long.rs` and `tests/money_long.rs` are the long gate.

## National accounts (statistics office)

The office closes GDP, money and interest figures for every quarter and year, for the world, each continent, each
nation and each region (`stats/macro_accounts/`). They are readable `statistics.publish_lag_weeks` after the close, by
those who may read the scope's other tables. No rule of the game reads them.

- `Table::Gdp`: GDP by production and by income, real GDP and the deflators, then the memo lines. Below the world the
  figures are in local coins, and the deflator also holds the scope's relative price level.
- `Table::MoneyVelocity`: mean M0, M1 and M2, velocity, Cambridge k, real balances, the loan and state bond rates with their real
  values, and the quantity check (the changes of M, V, Y and P in logarithms, and what they leave over). Velocity and
  k have no figure when nominal GDP is below zero, and the rates have none when a real rate does not fit.
- The view `macro_release` shows the same lines as both tables.
- Real figures begin at the close of year 2, whose mean prices are the reference.

What counts as GDP, by production record (at the market price when posted):

| Record | Production | Income |
|---|---|---|
| Facility output, transport output | + market output | in the lines below |
| Output of households at home | + own-account output | + own-account income, the same number |
| Inputs and aids used, haul of a facility's delivery | − intermediate input | - |
| Services a carrier buys under a contract | not subtracted (the sellers have no output record); memo | - |
| Product and aid subsidies | memo | memo |
| Consigned output, list-price and cash-only lanes | not counted (the same units again) | - |

By payment (the payer's account decides; a payment across a currency border counts once, on the payer's side):

| Payment | Production | Income |
|---|---|---|
| Wages paid by the national wallet, whatever paid for them (excess reserves, towns, a bond issue, roads) | + government output at cost | + public wages, with a memo line for each source |
| Wages paid by a company, a state enterprise included | in market output | + wages |
| Wages paid by nobles and the player | none | memo |
| Construction | + construction at cost | + construction pay |
| Dividends to households, nobles, the player and the state | - | + dividends |
| Dividends to a company; dividends households pass on | - | memo |
| Taxes, tolls and paid subsidies | memo | memo |
| Rent, interest, fees, freight and claims | none | in the closing line |
| Loans, deposits, shares, bonds, minting and seizures | none | none |

`GDP by income` closes on `GDP by production` through one line, retained profit and distribution margin. That line is a
remainder and can be negative. Trade, commission, storage and insurance have no output record, so GDP is too low by the
trade margin and too high by the freight that merchants pay. State building and plot costs paid as a purchase are not
construction output: the goods bought are already the output of their producers, and land is no output. GDP by
expenditure is not built.

## Unity implementation notes
P9 built the player's banking; P9b added NPC loans, money totals, records, statistics and financial events.
- `NodeBanks` (world component): branches are the core towns (DEC-104); the international
  bank is the `international_bank` flag in `map_nodes.csv` (Claude-chosen name, [Draft]), at most one per
  continent, on a branch.
- Persistent `BankState` (reserves, player deposits and the coins kept for them per nation, international reserves, coin supply
  already distributed), `LoanTable` and `AuctionTable`. `BankSystem` runs Late in the Finance phase:
  minted-coin distribution (removed by DEC-146), instalments, seizure, auction close.
- Commands: `BankTransferCommand` (deposit / withdraw), `ExchangeCommand`, `TakeLoanCommand`,
  `RepayLoanCommand`, `BidCommand`; `BuyGoodsCommand` can pay from the deposit at a branch.
  `PlayerBalanceSheet` values collateral and debt for limits, seizure and margin calls; persistent
  `MarginState` (`agents.margin`) holds the turn of a margin call, and `MarginCalled` announces it (DEC-130).
  `AssetMarkets` (`agents.asset_markets`) holds each exchange's and property market's premium, margin debt and
  indicators; `AssetMarketSystem` runs just before the finance records (DEC-131). `VentureTable` (`agents.ventures`)
  and `VentureSystem`, just before it, hold and run the trading ventures (DEC-132). `ShortTable` (`agents.shorts`),
  `ShortLicences` (`agents.short_licences`) and `ShortSystem`, after the records, hold and run the player's short
  sales, whose margin locks part of the deposit (DEC-133). A seized facility belongs to
  `OwnerIds.Bank` until its auction closes; it keeps producing like an NPC facility. It cannot go bankrupt while held (DEC-109).
  Its shelf lots, reserved and agency lots too, do not hold the close: they stay in its name and pass with it, as
  its cash does; of a facility seized for the player's loan the free ones at home go back into its warehouse
  unless the player wins it (DEC-052). A secured bill or a request in flight holds it. A new group takes the lots at their book cost
  (0 where it is unknown), as it does the crops; the old group that buys back keeps its own cost lines. What the
  facility owes for the storage of its lots is a charge on them: the close neither settles it nor asks it of the
  buyer. A won bid starts the facility's tax year and its count of weeks in debt afresh. The sale settles any
  arrears (DEC-109), for the player too: they are paid in as the owner's contribution, before the tax year
  starts. `AuctionTable` stores the first reserve; `reserve_at` gives that of a turn to the close, the bid check
  and the sum a player's loan expects. A family that buys away from its seat runs the facility as any group with
  a seat elsewhere does. The week's company-tax postings belong to whoever held the facility when each was made.
- `NpcLoanTable` (persistent, with a borrower lookup) holds NPC loans; `BankSystem` services them and lends
  to NPCs below zero each week (a managed scan, about 0.3 ms per full-scale turn). `NpcLending` holds the
  shared lending and seizure steps; `AuctionTable` (version 2) marks whether a sale repays the player's
  loan.
- `CurrencyState` version 3 (P13d) holds each continent's published money total and its baseline;
  `FinanceSystem` sets the total when it publishes, and the currency model prices on it the turn after.
  A version 2 save starts both at its coin supply figures.
- `PurseState` (persistent, version 2 since P13b) holds the traders' floats and each node's float, with
  `Payable` and `Sellable` for capped payouts; `MoneyLedger` routes the payments above, seeds floats and
  households and audits a continent's money (`ContinentMoney`), which `MoneyTests` checks every turn
  against the coin supply. `MoneyTotals` counts floats and household cash as cash held in the nation.
  [Draft] A P13a save keeps its purses as floats and gets the freshly seeded household cash of a new
  game, so its money grows once.
- `MoneyTotals` (not saved) computes the totals at each quarter's end, and on demand for the view.
  `FinanceState` (persistent) holds each nation's loan rate and event, the quarterly `FinanceRecord`s and
  the published statistics; `FinanceSystem` runs after `BankSystem` (about 0.7 ms per full-scale turn on
  average). The view exposes totals, rates, events, records and published statistics.
- Seizing cart cargo happens when the borrower is next at a node with a branch of the lending nation
  ([Draft], Claude's proposal; a moving cart has no fixed place).
- Loan servicing runs in the Finance phase next to `CurrencySystem`; seizure changes facility ownership
  through the same path as `BuyFacilityCommand`, so LOD and guidance react.


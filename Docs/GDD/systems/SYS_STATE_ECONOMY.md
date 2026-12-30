---
doc: SYS-STATE-ECONOMY
title: The state's economy: labor, tax, defense, projects and subsidies
status: draft
updated: 2026-11-01
related: [SYS-BANKING, SYS-MARKETS, SYS-MERCHANTS, SYS-PRODUCTION, SYS-INFRASTRUCTURE, SYS-ROUTE-HAZARDS, DEC-061, DEC-070, DEC-071, DEC-072, DEC-074, DEC-075]
---

# The state's economy

How money reaches the state and returns to the market. Every number here is a `config.csv` key (02_Data_Formats).
The decisions hold the reasons; this page holds the rules as they stand.

## Money flow
```mermaid
flowchart LR
    H[Households] -->|income tax| R[Bank reserve]
    C[Facilities and merchant groups] -->|income tax| R
    T[Tolls and licenses] --> R
    M[Minting] --> R
    C -->|wages from surplus| H
    R -->|public wages above target| H
    R -->|defense purchases| F[Traders' float]
    R -->|project wages| H
    R -->|subsidies by output| C
    H -->|spending| F
    F -->|sales| C
```

## Labor market
- [Confirmed] Merchant groups pay wages from surplus cash into the labor market, reaching the nation's households. The
  employment rate rises and falls with an economic indicator (DEC-070).
- [Draft] One rate per float, starting at 90%, within 50 to 100%. The indicator is real household spending per head
  against its own long-run level, read each quarter. Wages are 10% a week of cash above starting cash, times the rate,
  split by population. Facility upkeep is not scaled by the rate. A member of a trading company or carrier
  pays on its own capital above the buffer, never on its company's coins; direct hires pay nothing.

## Income tax
- [Confirmed] Every node's households and every facility and merchant group pay 10% of the year's income, once a year, to
  the bank reserve of their nation (DEC-071). Outside a nation it goes to the international bank.
- [Draft] Households' income is the measured income the income-per-head rule uses, so that rule sees income after tax. A
  company's profit is its change in cash plus dividends paid. Losses carry no relief. Except for founded companies, tax
  is capped at the payer's cash. A new operator starts new books. Bank-held facilities, interest groups and the player's
  own purse pay nothing.
- [Draft] A founded company owes its facilities' yearly tax. Work out each recipient's share once, with local collection,
  relief and any state allotment applied. Pay from the facility, then from the company, in the same order each time.
  The state comes after the houses unless state allotment gives it priority. Tax on rights draws directly on the
  company's cash. Each unpaid share becomes a tax debt to its recipient. A bankrupt company owes every share in full
  and pays nothing at assessment.
  Arrears are collected weekly with the usual interest, and payments made directly to a house count as its income
  (DEC-160, NC24).
- [Draft] Loans and their repayment, interest included, and what an owner or association puts in or takes out are no profit
  or loss. The player cannot withdraw the tax on a facility's profit so far. Savings migrants carry are no household income
  (DEC-107).

## Defense
- [Confirmed] A nation spends a fixed 5% of its budget on a standing army and mercenaries, with maintenance on top,
  directly in its own markets (DEC-072). Safety grows in proportion to the spending; a war system comes later (DEC-074, P19).
- [Draft] The budget is the reserve at the year's start less the player's deposits; maintenance is 20% on top. Purchases
  run every 4 weeks across all stock by value. The goods leave the stock once (DEC-109). Safety is yearly defense per route over 15,000, cutting at most 60% of danger.

## Land development
- [Confirmed] Nations build ports, coast-to-inland highways, paved roads between towns, mines and farmland, choosing from
  what holds production back and what they spend on imports. Projects give a bonus to land outside the nodes, and state
  facilities pay the state part of their profit (DEC-072). Each year's plan is reserved and built in order (DEC-074).
- [Draft] Half the reserve above target funds up to 3 projects a year, one of each kind, 16 weeks each; those not started
  by the next plan are dropped. Scores: necessity shortfall for farmland, dear mined goods for mines, import bill for
  harbors and highways, a flat score for paving.
- [Draft] The map has no tiles, so the land around a node stands in for them (moves to tiles in P18, DEC-075): +10% primary
  output per level, at most 5; harbors -10% per level on water routes from there; highways -20% on the route's charge. **[amended 2026-12-25, approved by the user]** From the tile map on the projects take tiles: a settlement's level is the number of finished farmland and mine tiles in its land, at most 5, and roads and highways cost by tile (tile design, 7.7).
  Farmland and mines also open a facility of the state enterprise; the state collects 50% of its dividends.

## Subsidies
- [Confirmed] A nation can enact a subsidy on a good, paid in proportion to output, so existing producers take it up and
  new companies and guilds appear (DEC-074).
- [Draft] With money above target a nation enacts on its dearest good, at most 2 at a time for 3 years, paying 20% of the
  output's value out of 30% of the excess a year. Each year of a policy one producer opens at the node shortest of
  necessities, under a group already making the good or a newly founded company; a guild is founded where the site's city
  has none of that trade. Player facilities get no subsidy (open, see 04_Roadmap).
- [Confirmed] The state hands no workshop to a founded company, open or stopped: it has owners, and the gift would be
  theirs. Where no other group makes the good, a company without owners is staked. A strategic grant (DEC-087) goes by
  workshops, so an open founded company gets it like every owner, a stopped one does not (DEC-160).

## Nobles and royal houses
- [Confirmed] Noble and royal houses manage villages and cities; the royal blood collects tax first; lord and vassal owe each
  other under a two-way contract (DEC-076).
- [Draft] Shares, aid, protection, the domain and spending are in DEC-076; protection has no effect on route danger yet.

## Free people and migration
- [Confirmed] Town jobs pay better, free people may move, and villagers leave for towns over about fifteen years (DEC-079).
- [Draft] Rules and real cases are in DEC-079. `MigrationState` and `MigrationSystem` hold them; off unless `migration.max_share_permille` is set.

## Investment
- [Confirmed] Factories expand for money, and NPCs found facilities on every node and keep their income (DEC-080). Primary producers buy tools and seed (DEC-081).
- [Confirmed] Families expand their facilities in the town or change their use, seated there or elsewhere (DEC-080, amended 2026-12-27).
- [Draft] After the town's investor and before the families, open founded companies seated there invest in group ID order
  within the same town project limit as its investor. Families keep their own limits (DEC-080, DEC-160).
- [Draft] Rules and numbers are in DEC-080 and DEC-081. `InvestmentSystem` and `FacilityExpansion` hold them; off unless `investment.payback_years` is set.

## Implementation
`NobleState`, `NobleSystem` and `Nobles.CollectTax` hold the houses; `MoneyLedger.PayNationWages` applies the wage weights.
`LaborMarketSystem`, `IncomeTaxSystem`, `DefenseSystem` (with `DefensePurchaseJob`), `StateProjectSystem`, `SubsidySystem`,
all in the Finance phase; state in `LaborState`, `IncomeTaxState`, `DevelopmentState`. Tests: `StateProjectTests`, `MoneyTests`.
- [Confirmed] A subsidised producer opens where necessities are shortest among the nodes it may stand at, with a plot
  and room under the state's cap a node; a fine workshop at the core town shortest of them. Land projects keep to the
  same cap, and hold their places until they open (DEC-135).

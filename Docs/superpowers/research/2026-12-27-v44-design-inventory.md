# V44 screen and system inventory

[Plan](../plans/2026-12-27-v44-frontend-design.md) · [한국어](2026-12-27-v44-design-inventory.ko.md)

Client base `d7a2425e`. Rendering paths are relative to `Tools/v44/native/`. Count each command once at its primary surface, including the 52 in `command-links.ko.tsv` and five more for journeys, walking, cargo and hoards. Arrival, contracts, saves and read-only queries have separate flows. This is a traceability list. The verification report records which operations actually ran.

| Screen | Renderer | What the player checks | Commands |
|---|---|---|---|
| Title and saves | `desk.js` | Standard and large free play, chapters, distinct slots, restore, overwrite, loading and failure | — |
| Chapters | `story.js` | Three chapters, objectives, contract offer and acceptance, events, ending and return | — |
| Status and clock | `desk.js` | Location or origin, week, dual-unit cash, cargo, next week, save and travel restrictions | — |
| Atlas | `world-map.js` | Engine hexes, terrain, rivers, coast, borders, roads, works, pan and zoom | — |
| Destination search | `atlas.js` | Location, facility, specialty and contact filters, player and selected locations, quote age | — |
| Route book | `atlas.js` | Leg and journey quotes, cost/time/safety, guards, insurance, tolls, pinned route and repricing | `Travel`, `PlannedJourney` |
| On the road | `desk.js` | Weekly travel or waiting, walking range, load limits, discard and arrival | `WaitOnRoad`, `WalkTiles`, `LeaveGoods` |
| Settlement | `atlas.js` | Local facilities, people, works, market access, listings and district details | — |
| Market | `desk.js` | Search and sort, stock, holdings, buy/sell, deposit funding, limits, quotes and preview | `BuyGoods`, `SellGoods` |
| Receipts and ledger | `desk.js` | Ordered and filled, fees, tax, net, balance, holdings, same-week full cancellation and non-goods history | `CancelPurchase` |
| Requests | `journey.js` | Search, remaining quantity, reward, due date, distance, acceptance, destination and active contract | `TakeRequest` |
| Company and facilities | `company.js` | Founding, offers, ownership, recovery, operating cash, control, orders, storage, expansion, conversion and mining | `FoundCompany`, `BuyFacility`, `MoveFacilityCash`, `SetFacilityControl`, `SetFacilityRequests`, `MoveCargo`, `ExpandFacility`, `RepurposeFacility`, `BuyMiningRight` |
| Consignment and guild | `counter.js` | Consign or withdraw goods, join and transfer guild cargo | `ConsignGoods`, `WithdrawConsignment`, `JoinGuild`, `MoveGuildHallCargo` |
| National bank and exchange | `counter.js` | Company eligibility, custody deposits, exchange, loans, repayments and coin hoards | `BankTransfer`, `Exchange`, `TakeLoan`, `RepayLoan`, `BuyHoard`, `SellHoard` |
| Post office and private banks | `counter.js` | Branches, main bank, postal orders, deposits, funds, shares, policy, loans and repayments | `PrivateBankTransfer`, `SetMainBank`, `SendMoneyOrder`, `OpenTermDeposit`, `BuyFundUnits`, `RedeemFundUnits`, `BuyBankShare`, `SellBankShare`, `SetBankPolicy` |
| Land and vessels | `counter.js` | Plot and ship trading, port and funding restrictions | `BuyPlot`, `SellPlot`, `BuyShip`, `SellShip` |
| Licences and policy | `counter.js` | Licences, trade permits, lobbying and road building | `BuyLicense`, `BuyTradeLicense`, `Lobby`, `BuildRoad` |
| Auction and disclosure | `counter.js` | Target, bid and disclosure level | `Bid`, `SetDisclosure` |
| Bonds and equity | `counter.js` | Eligibility, bond and facility equity orders, subscription rights and execution results | `BuyBond`, `SellBond`, `BuyShare`, `SellShare`, `TakeUpRight` |
| Fleet and shorts | `counter.js` | Fleet shares, short licence, short and cover, restrictions | `BuyVentureShare`, `SellVentureShare`, `BuyShortLicence`, `SellShort`, `CoverShort` |
| Assets, liabilities and places | `counter.js` | Wallets by currency, deposits and debts, firm, open shorts and local actions | — |
| Statistics and trades | `insights.js` | Weekly, monthly and annual fills, local prices, region comparisons, currency and observation age | — |
| Published statistics | `insights.js` | Economy, money and credit, release scope, periods, units, quarterly and annual data, missing values | — |
| Information and news | `insights.js` | Company filings, newspapers, chronicle and disclosed caravan travel | — |
| Advice and guide | `preferences.js` | Contextual advice, first-trade steps and reopening help | — |
| Preferences | `preferences.js` | Appearance, sound, transition, language, resolution, shortcuts and focus return | — |

# State Bonds as Tax Receipts Drawn Forward — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Bind a nation's borrowing to its expected tax receipts, set part of every week's tax aside in a debt service fund, pay bond service before anything else the state pays, carry what cannot be paid as arrears with first claim on every coin, and show the figures; and keep crown income in an account of its own.

**Architecture:** A new component `Fiscal` holds per nation the expected receipts `E`, the year's receipts, the debt service fund, the crown purse and the published figures. Receipts are read from the week's journal at the close of the turn (one pass), where the pledge is moved into the fund and `E` is fixed. State bond service leaves the credit system and becomes the first system of `SimPhase::Environment`, before every system that pays from a wallet; company bonds stay where they are. The limit, the room, the debt ratio and the tax cover are pure functions in one file, tested without a world.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), whole permille in `i64`, the journal in `stats/journal.rs`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-22-state-bond-tax-anticipation-design.md` (rules A1 to A10; section 8, first bullet, and sections 8a and 8b). It amends `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` sections 5.1, 5.1a. Korean copies beside both. Section "Spec corrections needed" below lists where the amendment cannot be built as written; **The lead accepted SC1 to SC7 and SC9 on 2026-12-22 and corrects the amendment from them; the user answered SC8 on 2026-12-23 (section 8a, the privy purse), and Tasks 7a and 7b are written from it and from section 8b, the user's decision on the mining and minting rights. SC10 is accepted; SC11 (lead's call) belongs to package C2 and is read with the user's rule that the seller decides (8b).**

**Code read for this plan:** `origin/claude/plan4c-c1` at `a2f8606e`, the C1 branch with the seed founding joined. Every `file:line` below is of that tree, under `engine/fes-sim/src/` unless a path says otherwise. The plan was first written against `d1cba20e`; after review 2 its lines were moved to `a2f8606e`. Task 0 checks them again on the joined tree.

## Global Constraints

- **[User 12-22]** A state bond is part of expected tax receipts drawn forward. The state cannot break the fiscal credit rule. Bond service is paid first of all. Default and a declared moratorium do not exist. The state's own businesses and the mint are crown assets: their income is not tax and widens no limit. Crown money and tax money sit in separate accounts.
- **[User 12-23]** The crown has a purse of its own beside the wallet. Into it go the mint's profit and what the state's own businesses earn; it pays the court's costs and otherwise accumulates. The mining right belongs to the state and the minting right to the crown (8b): the wallet buys, holds and sells the metal.
- **[User 12-13d]** Coins a nation receives for metal **and pieces** it sold are plain wallet money. There is no tag on them and no bill source called metal: they are in the wallet's excess, and ordinary spending and debt service may use them. What was received is shown as a statistic (4m `sale_proceeds`). It was decided when the state was the only seller and stands for the state's sales.
- **[User 12-23]** The seller decides where the coins go (8b). Coins from a sale go to the account of whoever sells: the state's metal and pieces to the wallet, the crown's pieces, bought from the purse, to the purse. No coin carries a tag. So the stock of pieces is kept per holder, crown and state apart. This package keeps the two stocks apart (Task 7b) and builds no sale; the first sale by the crown is in C2.
- Base: the C1 branch (Plan 4c Tasks 0 to 2) after it has joined `origin/claude/plan4a-impl`. C1 was in its fourth rework (the claim columns) when this plan was written, so every `file:line` here is checked again on the joined tree in Task 0. This package is built before C2. `2026-12-14-plan4-execution.md` governs gates and packages; this plan is one package, **C1b**.
- Section 8 of the amendment from its second bullet on (loans of royals and nobles, voice, priorities, asking) is not built here. Of 8a the royal house's character is not built: the weekly grant stands in for it (lead's proposal).
- No coin is created or destroyed. Every move into or out of the fund and the crown purse is a journal transfer. Only the mint creates coins (DEC-061).
- Arithmetic: `E`, receipts, service, room and balances are whole coins (`i64`); shares and ratios are whole permille; a formula multiplies in `i128` and divides once, rounding down, unless it says otherwise.
- Config values marked [Draft] are balancing values. They are config keys and change only with the user's approval.
- Tests check technical errors mechanically: coin conservation, identities, save and load, two-run equality. No test pins a number recorded from a run. Tests stay short; a 30-year assertion goes into `tests/money_long.rs`, not into a test of its own.
- A scripted test asserts the state its rule reads (`E`, the room, the fund, the arrears) before it asserts the outcome. What a fixture puts in or takes out goes through journal transfers with the test's own account.
- A test of C1 or earlier that this package breaks is repaired as the table "Tests and fixtures this package breaks" says, in the task named there, and is listed in that task's report. No repair removes an assertion without putting a stronger or equal one in its place.
- Code reached from a tax or toll path uses `try_get::<Fiscal>()`: many inline tests build a world without `BondTable`, `Credibility` or `PurseState`.
- Fixtures are re-recorded only at milestone M3. Golden-hash equality is no gate. Saves from before this package do not load.
- Gates: the package gate of the execution file, section 1, before the package's commit. The filter gains `fiscal\w*`. Long integration tests wait for the join. **No bench for this package** (lead, 2026-12-22): benches run only at the M3 join.
- Work this package adds to every turn: one more pass over the turn's own journal records at the close (through `Journal::week_start`, and it looks only at records whose payer or payee is a wallet or a crown purse); per state bond row one 52-step schedule at the close; per nation that sells in a week, one binary search of at most 64 steps, each with the schedules of the rows the sale would touch (the other rows are summed once); per nation one comparison of the wallet with its target at the close. Nothing is added per node or per group. The service of the rows moves from the credit system and is not new work.
- One commit per task, by path, with the co-author trailer. No push without Antigravity's review and the user's yes.
- Reports: `.superpowers/sdd/plan4c/task-C1b-N-report.md`. A question for the user goes to the Planner first.
- The repository is public: no personal data in code, tests, reports or commit messages.

## Review Focus

1. **Tax falls to nothing while debt stands.** `E` > 0 at the sale, then no receipts for a year: the wallet goes to 0, arrears grow with interest, no coin is spent on anything else, nothing panics, and the arrears are paid off when tax returns. Test in Task 5b (`arrears_end_by_themselves_when_tax_returns`).
2. **A nation with no tax at all (`E` = 0).** Room 0, no division by zero, debt ratio 0 without debt and 1000 with debt, no tax cover shown. Tests in Task 1 (`zero_cases_of_the_ratio`) and Task 4 (`no_bond_before_week_14`).
3. **A company tax refund larger than the week's tax.** Net receipts of the week are negative: the year's receipts fall, the fund gets nothing, the negative part is carried against later tax, and no coin moves out of the fund. Test in Task 6 (`a_refund_week_pledges_nothing`).
4. **A bond is repaid or resold in full.** Service due falls to 0: the fund's balance returns to the wallet at the week's close and nothing more is set aside. Test in Task 6 (`a_nation_without_debt_sets_nothing_aside`).
5. **A save taken between the close of a week and the next service.** The fund, the arrears, the carried pledge and the spending hold are the same after a load. Tests in Task 5b (`a_behind_nation_is_saved_and_loaded`) and Task 5c (`the_hold_is_set_again_after_a_load`).

---

## What the engine does today (C1 tree)

| Subject | Where | What it does |
|---|---|---|
| Limit and room | `agents/credit_system.rs:49` `state_debt_limit`, `:65` `state_debt`, `:75` `state_room` | Limit = `credit.state_debt_permille` × the nation's even share of the continent's path target (`agents/money_ledger.rs:38` `path_target`). Room = limit − face. |
| Sale for wages | `agents/credit_system.rs:494` `sell_state_bonds` | Skips when `state_debt_share` ≤ 0, when behind, in a credit crunch. Sells `min(shortfall, room)` at par through `bond_desk::raise`, pays it out as town wages. |
| Sale by command | `commands/bonds.rs:100` `BuyBond::validate`, `:130` `apply` | The player buys a new state bond inside `state_room`. |
| Bond rows | `agents/credit.rs:37` `BondTable` (`agents.bonds`, version 1) | One row per issuer and holder: `face`, `interest`, `behind_weeks`. No date of redemption. |
| Service | `agents/credit_system.rs:229` `service_bonds`, `:256` `service_bond` | In `CreditSystem`, `SimPhase::Finance`, order `LATE + 28`, after ordinary spending (`agents/state_spending.rs:12`, `LATE + 5`). Each week a row accrues `weekly_accrual` (`:101`: rate, and for a state the spread of `:86` `state_spread`) and owes that interest plus `max(face / state_bond_weeks, 1)`. A state pays from `BankState::spendable` (`agents/banks.rs:283`: the whole wallet). Unpaid interest stays in `interest`; unpaid principal is not recorded: next week owes one part again. |
| Behind | `agents/credit_system.rs:118` `state_behind`, written to `Credibility::behind_now` at `:238` | True for a week in which some row was paid less than it was owed. Copied at the year's end (`economy/fiscal_year.rs:41`). |
| Wallet | `Account::BankReserve(n)` = `BankState.reserve[n]` (`agents/banks.rs:18`) | One pot: tax, mint coins, sale proceeds, state enterprise dividends, the national bank's lending capital. Target and excess: `agents/money_ledger.rs:19` `state_excess` (T1). |
| Debt ratio | `economy/fiscal_year.rs:12` `debt_ratio`, snapshot `:21` | Face ÷ limit, at most 1000, 0 when the limit is 0; taken in `finish_turn` of week 51 (`pipeline.rs:339`). Read by `credibility.rs:363` (`fiscal_score`). |
| Emergency bill (X3) | not built | Only state fields exist (`economy/credibility.rs:28-31`) and a stub (`economy/metal_purchases.rs:63` `purchases_suspended`, always false). It is Plan 4c Task 2A, package C2, **after** this package. |
| Views | none | No view shows a nation's debt, room, ratio or fiscal credit. The year-published pattern is `views/coinage.rs` with `views/publications.rs:200`. 4c's views are Task 6 (package C4). |
| Crown | none | No account or field separates crown money. `Coinage.sale_proceeds` (`economy/coinage.rs:76`) is a flow counter. |

Coins reach the wallet by these journal kinds (payee `Account::BankReserve`):

| Kind | Sites | What |
|---|---|---|
| `Tax` | `agents/nobles.rs:211`, `:233`; `agents/purses_systems.rs:93-103`; `economy/pricing/foreign.rs:442`; `agents/share_income.rs:167-176`; `agents/income_tax.rs:273`, `:312`; `agents/merchants/job_trip.rs:188-192`; `agents/merchants/flow_requests.rs:439-457`; `agents/intermediation/arrears.rs:124-127`; `commands/travel.rs:411` | Income tax, luxury tax, share income tax, severance tax, tolls and customs paid under this kind |
| `ShipperToll` | `agents/merchants/flow_job.rs:718-747` (also the import tariff, `flow_job/imports.rs:232`); `agents/merchants/job_freight/payments.rs:226`, `:255`, `:296`; `agents/intermediation/arrears.rs:122-127` | Tolls and tariffs on cargo. There is no tariff kind. |
| `CompanyTax` | `agents/intermediation/tax/weekly.rs:185-194`; `agents/intermediation/custody/payment.rs:218-225` | Advances and balances; then moved to `Account::CompanyTaxHold` by `Transfer` (`tax/allotment.rs:256`) |
| `CompanyTaxDistribution` | `agents/intermediation/tax/allotment.rs:298` | The state's share of final company tax, from the hold |
| `Transfer` | `tax/allotment.rs:270` (hold released); `agents/bank_system.rs:218` (international bank's surplus); `agents/private_banks/shares.rs:379` (share remainder) | |
| `Fee` | `commands/licenses.rs:150`, `:228`, `:502` | The player's licences and the player's lobbying |
| `LobbyFee` | `agents/policy_system.rs:318` | NPC lobbying |
| `MiningRight` | `economy/mining_rights.rs:432` | The fee of a mining right |
| `Mint` | `economy/coinage_system.rs:41` | All new coins |
| `Purchase`, `MetalPurchase` | `economy/settlement/charges.rs:128-140`, `stats/journal.rs:965`; `agents/purses_systems.rs:224`; `agents/merchants/flow_requests.rs:344`, `flow_job.rs:349`; `agents/production/job/purchase.rs:203`; `economy/settlement.rs:624` | Proceeds of the nation's own metal and treasure lots |
| `Dividend` | `agents/production/upkeep.rs:347`; `agents/private_banks/shares.rs:379` | State enterprise levy on dividends; the treasury's postal bank dividend |
| `Interest`, `Repay` | `agents/private_banks/lender.rs:373-374` | Loans of the national bank |
| `Seizure`, `CollateralSeizure` | `agents/bank_seizure.rs:260-270`, `:556-572`; `agents/bank_system.rs:436-449`, `:625-628`; `agents/bank_npc.rs:245`, `:310`; `commands/licenses.rs:269-287` | Recovery of national bank loans |
| `BondIssue` | `agents/bond_desk.rs:162`; `commands/bonds.rs:138` | Bond proceeds, paid out at once as wages |
| `Seeding` | `agents/seeding.rs:138`, `:164` | Opening |

`SurplusLevy` (`agents/labor_market.rs:133`, `:215`) and `RouteFee` (`agents/merchants/job_trip.rs:191` and others) are paid to households and never reach the wallet. `CompanyTaxRefund` leaves the wallet (`tax/weekly.rs:669`, `:695`).

The wallet is credited by six posting functions, not one (`stats/journal.rs`: `transfer` `:886`, `transfer_buffered` `:432`, `transfer_from_buffer` `:649`, `transfer_to_buffer` `:666`, `distribute_proceeds_as` `:965`, `ExchangeLedger::post` `:860`), and the whole `reserve` column is taken out of the world while jobs run (`agents/production/mod.rs:302`, `agents/merchants/state.rs:114`, `agents/merchants/aggregate.rs:303`). Every one of them writes a `Record` (`stats/journal.rs:109`) with payer, payee, amount and kind.

## Spec corrections needed

**Lead, 2026-12-22:** SC1 to SC7 and SC9 are accepted as proposed, and the lead corrects the amendment from them. SC8 was answered by the user on 2026-12-23. SC10 was accepted by the lead on 2026-12-23. SC11 was answered yes the same day, as a lead's call for package C2; it is not built here. SC12 is new and only a matter of wording. The proposed wording is what the tasks build.

- **SC1 (A2, the list of kinds).** As written the list names `SurplusLevy` and `RouteFee`, which never reach the state, names a tariff kind that does not exist, misses `Fee` (the player's licences and lobbying, `commands/licenses.rs`), misses `MiningRight`, and names `CompanyTax` less `CompanyTaxRefund` although company tax reaches the wallet in four moves through a hold. *Proposed:* "Tax is every coin that enters the wallet under `Tax`, `ShipperToll` (tolls and tariffs), `Fee` and `LobbyFee` (licences and lobbying), `MiningRight`, `CompanyTax`, `CompanyTaxDistribution`, and `Transfer` from a company tax hold; less every coin that leaves it under `CompanyTaxRefund` or as `Transfer` into a company tax hold. Not tax: `Mint`, `Purchase` and `MetalPurchase` (metal and treasure sold), `Dividend` (state enterprises, the postal bank), `Interest` (loans of the national bank), all of which are crown income; `BondIssue`; and money that only comes back (`Repay`, `Seizure`, `CollateralSeizure`, other `Transfer`)." *After 8b (2026-12-23):* "crown income" in this list means `Dividend`, `Interest` and the mint's profit only. Metal and pieces the state sells are wallet money (**[User 12-13d]**), pieces the crown sells are the purse's (8b); neither is tax, so no limit changes.
- **SC2 (A4, "taken at the source").** A split at the instant of receipt needs a hook in six posting functions and in the wallet slots of the parallel jobs. *Proposed:* "Of the tax received in a week, net of refunds, `fiscal.pledge_permille` goes into the debt service fund at the close of that week, before any payment of the next week." The pledge so leaves the wallet after the week's spending. Where the wallet has already spent the coins, the part it cannot pay stays pledged and is taken from it at a later close (Task 6, step 3), so no pledge is lost, though it can come more than a week later. A week's net tax that is negative is carried against later tax.
- **SC3 (A3, A7, "every coming year", "the peak year").** A state bond has no dates: each week it owes its interest and one part in `credit.state_bond_weeks` (1040) of its face. On that schedule the coming 52 weeks are always the year with the largest service. *Proposed addition to A3:* "With today's bonds the year taken is the coming 52 weeks; the rule is written for any schedule." A test proves that a later year is never larger (Task 1).
- **SC4 (A6, the unpaid amount).** Today unpaid principal is not recorded: a week later the row owes one part again and counts as paid up. A6 needs the amount. *Proposed addition:* "Principal that fell due and was not paid is kept per holding (`overdue`) and is owed in full every week until paid. Interest that was not paid bears interest at the bond's rate like the face. A nation is behind exactly while unpaid interest or overdue principal stands after the week's service." And for "every tax coin goes to it first, whole": "While a nation is behind it spends nothing (its wallet reads as empty to every rule of spending and lending), and the week's service, the first act of the next week, takes everything it holds. Money of other parties that only passes through the wallet (the company tax hold, a tax refund, the surplus of a seizure) is not spending."
- **SC5 (A5 against the 4c plan's order).** The 4c plan (Global Constraints, "Order within a week") serves bonds in the credit system at `LATE + 28`, after the emergency step and ordinary spending, and Task 1A reads "last week's `behind_now`". A5 puts service first. *Proposed for the 4c plan:* "State bond service is the first system of the Environment phase (`agents.debt_service`), before every system that pays from a wallet. `behind_now` is the flag of that service, so every later step of the week, the custody moves of E4 and the bond sale of X3 included, reads this week's flag." The 4c plan's order line, Task 1A's note and Task 2A are edited to that (list in Task 9).
- **SC6 (A3 against 4c 5.7, V2, D1 and the 4c plan).** 4c says the share that sets the limit is unchanged and that `credit.state_debt_permille` (300) is not changed; V2 gives a ratio of 0 "when the limit is 0"; D1 speaks of "a configuration with a debt limit of 0". *Proposed:* "`credit.state_debt_permille` no longer sets a limit. It stays as the switch of state bonds: 0 means no state bond is sold (the code default, and what many tests set), any other value means on. Where 4c says 'a debt limit of 0' it means that switch at 0." The shipped value 300 stays in the data files.
- **SC7 (A1, the first year).** *Proposed additions:* "`E` is 0 until the close of week 13, so the room is 0 for every sale, the player's purchase of a new bond included. The debt ratio of a year's end uses the `E` fixed at that year's end."
- **SC8 (section 8, first bullet).** As first written it gave no rule by which crown money is spent. **[User 12-23]** answered it with the privy purse, section 8a of the amendment. Tasks 7a and 7b build 8a. The check 8a asks for ("whether new coins reach the economy through the metal's seller") is answered at the head of Task 7a: new coins enter the wallet whole, and only the mint's gain moves to the purse.
- **SC9 (A4, a fund above its need).** *Proposed addition:* "What the fund holds above the service due in the next 52 weeks returns to the wallet at the week's close; so does all of it when the debt is gone."
- **SC10 (4m Y2 and W2a against 8a; accepted 2026-12-23).** 4m Y2 (and 4b C5) says "New coins go into the nation's wallet"; W2a says a nation at its bullion target spends `treasure.crown_permille` "of its wallet's weekly excess" on pieces. *Proposed for Y2:* "New coins go into the nation's wallet, less the mint's gain, which goes into the crown purse. A loss at the mint is the wallet's." *Proposed for W2a:* "A nation at its bullion target whose wallet is not under its target spends `treasure.crown_permille` of its crown purse each week on pieces." With the wallet's excess kept as the base, the court's spending would follow tax and not the crown's own income. The value 50 is not changed.
- **SC11 (4c X3a against 8b; accepted 2026-12-23 as a lead's call, for package C2, not built here).** X3a offers the crown's pieces when the capped bullion does not cover the next emergency bill, so that the nation sells before it borrows. Under 8b the coins from the crown's pieces go to the purse, and the purse gives only what the wallet is short of its target plus arrears: a wallet at its target would get nothing for the bill and would borrow although pieces were sold for it. *Proposed for X3a:* "In an emergency the purse gives the week's bill what the wallet's excess does not cover, as a `CrownGrant`, before bonds are sold." Coins from the state's own metal and pieces go to the wallet as X3a says and need no grant. No code of this package depends on it: today no rule offers the crown's treasure (`treasure::offer` is called for households and nobles only, `treasure.rs:271`).
- **SC12 (8a against 8b, wording).** 8a still says "Coins from metal and treasure sold stay plain wallet money", while 8b sends the coins from the crown's own pieces to the purse. *Proposed for 8a:* "Coins from metal and pieces **the state** sells stay plain wallet money; for what the crown sells see 8b." The plan is written from 8b.

Not built because nothing is to build: A10's price ("coupons and face discounted at its rate") — bonds are bought and sold at face in the engine, and no price series is in scope (amendment section 5).

## Decisions of this plan

| Rule | Decision |
|---|---|
| A1 | `Fiscal::expected[n]`. 0 until the close of turn 12, then `receipts_year × 4`. At the close of every week 51: `expected_receipts(E, R, keep)`, `R` = the year's net tax, then the year's counter is cleared. Published by the fiscal view. |
| A2 | `receipt_class(kind, payer)` with a `match` on `TransferKind` that has no wildcard arm: a new kind does not compile until it is given a class. A run test fails when a kind classed `Unexpected` reaches a wallet. |
| A3 | `state_service_due(world, config, nation, extra)`: arrears plus, for each of the nation's rows, 52 simulated weeks on what is not overdue of its face, as the engine charges that row, with its own `weekly_accrual`; `extra` is the face a sale would add, by holder. `state_room` = the largest extra face whose service, split over its buyers as the desk splits it, stays within `pledge_cap(E, pledge)`; 0 while behind, in a credit crunch for sales as today, and with the switch at 0. |
| A4 | Fund = `Account::DebtFund(n)`, balance `Fiscal::fund[n]`. At the week's close the pledge share of the week's net tax moves wallet → fund, up to the fund's target (`state_service_due(.., &[])`). The close runs before the journal of a quarter is archived (`finish:stats`). |
| A5 | `DebtServiceSystem`, `SimPhase::Commands` before `core.commands` (final review 1, finding 4; first planned in `Environment`), order `i32::MIN`: before production, markets, the emergency step and all spending. Sources in order: fund; wallet above target; wallet down to 0. The crown purse is no source: its coins serve debt after they were given to the wallet (8a). When all of them together are short, the holders share what there is in proportion to what each is owed that week (lead, 2026-12-22: a contract is equal among holders). |
| A6 | `BondTable` gains `overdue`. Arrears of a nation = Σ `interest + overdue` of its rows after service. While arrears stand: `behind_now` = 1 and `BankState::debt_hold[n]` makes `spendable` 0 and `state_excess` ≤ 0; every rule that spends from the wallet reads one of the two. Overdue principal moves with the face when a bond is resold. |
| A7 | `debt_ratio(service_due, expected, pledge)` replaces face ÷ limit in the year-end snapshot. |
| A8 | X3 is not built yet. This plan gives Task 2A its inputs: `state_room`, `raw_state_excess`, and the order of SC5. |
| A9 | `sell_state_bonds` unchanged but for the room. |
| A10 | `FiscalView` per nation, fixed at each year's close. |
| Section 8a | `Account::CrownPurse(n)`, balance `Fiscal::crown[n]`. In: the mint's gain, the state enterprises' and the postal bank's dividends, the interest of the national bank's loans. Out: the court's pieces (W2a) and the weekly grant, `TransferKind::CrownGrant`, `min(wallet's shortfall to its target plus arrears, purse)`, at the week's close. |
| Section 8b | Two stocks of pieces per nation: `Treasure::crown` for what the court buys from the purse (`Holder::Crown`, account `CrownPurse(n)`) and the new `Treasure::state` (`Holder::State`, account `BankReserve(n)`). No rule of this package sells from either. |

Config keys (all [Draft]), in a new `FiscalConfig` (`SimulationConfig::fiscal`):

| Key | Default | Rule |
|---|---|---|
| `fiscal.expect_keep_permille` | 500 | A1, λ |
| `fiscal.pledge_permille` | 250 | A3, A4 |

Both are refused outside 0..=1000. They are not written into `data/free/config.csv` or `data/fullscale/config.csv` (as the `credibility.*` keys are not), so the data hash does not move. Constants, not keys: `FIRST_ESTIMATE_WEEKS = 13`, `YEAR_WEEKS = 52`.

Save: new section `economy.fiscal` version 1; `agents.bonds` version 2 (`overdue`); `economy.treasure` version 2 (`state`); account tags 23 (`DebtFund`) and 24 (`CrownPurse`), transfer kind tag 47 (`CrownGrant`) — 21 and 22 are kept for 4c's hoards (`2026-12-14-plan4-execution.md:134`). `economy.credibility` stays at version 1 (same columns; `year_end_debt_ratio` keeps its range 0..=1000). `agents.banks` does not change: `debt_hold` is not saved. `FORMAT_VERSION` (`fes-save/src/lib.rs:9`) and `STATS_VERSION` (24, `stats/save.rs:35`) are not changed. The account and kind tags are written in the statistics section (`wire_enum!`, `stats/save.rs:900-921`), but new tags are additive: no old tag changes its meaning or its bytes, and a save from before this package is refused by `agents.bonds` version 2.

## File map

| File | Responsibility |
|---|---|
| `engine/fes-data/src/config/fiscal.rs` (new), `config/fields.rs`, `config/defaults.rs`, `config/mod.rs` | `FiscalConfig`, defaults, parser and range check |
| `engine/fes-sim/src/economy/fiscal_math.rs` (new) | Pure formulas of Task 1 |
| `engine/fes-sim/src/economy/fiscal.rs` (new) | `Fiscal` component and save section; `receipt_class`; `close_week` |
| `engine/fes-sim/src/agents/debt_service.rs` (new) | `DebtServiceSystem`: state bond service, arrears, the hold |
| `agents/credit_system.rs` | State rows leave `service_bonds`; `state_service_due`, `state_room`; `state_debt_limit` removed |
| `agents/credit.rs`, `agents/bond_desk.rs`, `commands/bonds.rs`, `agents/private_banks/invest.rs`, `simulation.rs` | `BondTable::overdue`, version 2; the split of a sale (`allotment`); the resale that moves face and overdue together (`move_holding`); the check at load |
| `agents/state_projects.rs`, `economy/metal_purchases.rs` | Two spenders that read the raw wallet today go through the hold |
| `agents/banks.rs`, `agents/money_ledger.rs` | `debt_hold`, `spendable`; `state_excess`, `raw_state_excess` |
| `stats/account.rs`, `stats/journal.rs`, `stats/save.rs`, `stats/save/validation.rs`, `agents/intermediation/state.rs`, `agents/seeding.rs`, `agents/ledger.rs`, `agents/finance_system.rs`, `stats/write_guard_tests.rs` | The two account kinds |
| `economy/fiscal_year.rs`, `pipeline.rs` | The close of the week before `finish:stats`; the new ratio in the year-end snapshot |
| `economy/coinage_system.rs`, `agents/production/upkeep.rs`, `agents/private_banks/shares.rs`, `agents/private_banks/lender.rs`, `economy/treasure_demand.rs`, `stats/cash_tables.rs` | Crown income paid into the crown purse and the grant's kind (Task 7a); the court's pieces paid out of it (Task 7b) |
| `economy/treasure.rs`, `economy/metal_flows.rs`, `views/metals.rs`, `stats/office/metal_year.rs`, `examples/metals_report.rs` | The state's stock of pieces beside the crown's (Task 7b) |
| `views/fiscal.rs` (new), `views.rs`, `views/publications.rs` | `FiscalView` (engine only; the web type and sample are made in package C4 with the other 4c views) |
| `engine/fes-sim/tests/fiscal_math.rs`, `fiscal_state.rs`, `fiscal_service.rs`, `fiscal_views.rs`, `tests/common/fiscal.rs` (new), `tests/main.rs`, `tests/money_long.rs` | Tests named per task |
| `engine/fes-sim/examples/coinage_report.rs` | Reads the new ratio in place of `state_debt_limit` |

---

### Task 0: Fix the base and check the seams

**Goal:** Start from the right tree and confirm the four facts the design rests on.

- [ ] **Step 1:** Branch from the joined tree: `origin/claude/plan4a-impl` once C1 has joined it. Record the commit in the report. The lines of this plan are of `a2f8606e`: read this Task again against the joined tree before any code is written. The amendment is not on the C1 tree: if the joined tree has no `Docs/superpowers/specs/2026-12-22-state-bond-tax-anticipation-design.md`, read it on `origin/claude/stats-formulas-design` at the last commit that touches it (`git log -1 origin/claude/stats-formulas-design -- <file>`; `b799dd46` when this was written), and record that commit too.
- [ ] **Step 2:** Confirm, with file and line in the report: (a) the journal still holds every `Record` of the turn after `finish:operating_arrears` and before `finish:stats` (`pipeline.rs:327`), where `close_week` goes: at a quarter's end (`turn % 13 == 12`) `finish:stats` archives the journal and clears it (`stats/aggregate.rs:1093-1112`, `stats/save/journal_archive.rs:326`); and nothing from `finish:stats` on (`finish:dispatch`, `finish:news`, `finish:utilisation_quarter`, the snapshot, `sync_group_claims`, `turn_opening::reset`) moves a coin of a wallet; (b) before the first system of `SimPhase::Environment` the wallet pays only these: bond proceeds passed on as wages (`BuyBond::apply`, `commands/bonds.rs:153-162`), the surplus of a repossessed ship (`commands/licenses.rs:331`), a policy loan the player takes from the national bank (`commands/bank.rs:275`, gated by `state_excess`), a scripted coupon (`scenario/script.rs:561`, gated by `spendable`), and the market charges on the nation's own lots that the player bought (`MarketCommission`, `StorageFee`: `turn_opening::start_systems` settles the open purchases, `agents/receipts/window.rs:97`, `economy/settlement/charges.rs:104-125`), taken from the proceeds of that same sale; the systems that run before `Environment` are those of `SimPhase::Commands` (`commands/mod.rs:157`, `agents/travel.rs:25`) and `SimPhase::Lod` (`agents/lod_system.rs:89`), and besides the commands listed here none of them pays from a wallet; `begin_turn` runs before every system; (c) every posting function listed above writes a `Record` for a credit of the wallet; (d) every `file:line` of this plan against the joined tree: list each that moved or whose code changed, with the new place; a change in `agents/banks.rs`, `agents/credit_system.rs`, `economy/credibility.rs`, `economy/fiscal_year.rs` or `tests/common/credibility.rs` that touches what a task here builds on goes to the Planner before that task starts.
- **Changed by final review 1, finding 4 (2026-12-23):** `agents.debt_service` runs in `SimPhase::Commands`, order `i32::MIN`, before `core.commands`, so service also comes before the player's commands listed in (b). Where this plan says `SimPhase::Environment` for it, read `Commands`.
- [ ] **Step 3:** If (a) or (c) does not hold, or (b) shows a payment that is not on its list, stop and report to the Planner: Tasks 3, 5b, 5c, 6, 7a and 7b depend on them.

### Task 1: Config keys and the pure formulas

**Goal:** Every figure of A1, A3, A4, A7 and A10 as a function without a world.

Spec: A1, A3, A4, A7, A10.

**Files:**
- Create: `engine/fes-data/src/config/fiscal.rs`, `engine/fes-sim/src/economy/fiscal_math.rs`
- Modify: `fes-data/src/config/fields.rs` (beside `CredibilityConfig`, `:40-64`, member at `:427`), `config/defaults.rs` (pattern `:562`), `config/mod.rs` (`apply` call, pattern `:162`), `fes-sim/src/economy/mod.rs`
- Test: `engine/fes-sim/tests/fiscal_math.rs` (with its `mod` line in `tests/main.rs`), `engine/fes-data/tests/config.rs`

**Interfaces:**
- Produces:

```rust
// fes-data
pub struct FiscalConfig { pub expect_keep_permille: i64, pub pledge_permille: i64 }   // 500, 250

// economy/fiscal_math.rs
pub const FIRST_ESTIMATE_WEEKS: i32 = 13;
pub const YEAR_WEEKS: i64 = 52;
pub fn first_estimate(received_13_weeks: i64) -> i64;                     // max(received, 0) × 4
pub fn expected_receipts(prev: i64, received: i64, keep: i64) -> i64;     // (prev × keep + max(received, 0) × (1000 − keep)) / 1000
pub fn pledge_cap(expected: i64, pledge: i64) -> i64;                     // expected × pledge / 1000
/// One year of a declining holding: each week `accrual(face)` interest and `max(face / weeks, 1)` principal
/// (0 at face 0). Returns (service of the 52 weeks, face left).
pub fn service_year(face: i64, weeks: i64, accrual: impl Fn(i64) -> i64) -> (i64, i64);
/// The largest extra face with `service(extra) <= cap`; `service` must not fall as its argument grows. 0 when service(0) > cap.
pub fn largest_face(cap: i64, upper: i64, service: impl Fn(i64) -> i64) -> i64;   // binary search in 0..=upper
pub fn debt_ratio(service_due: i64, expected: i64, pledge: i64) -> i64;   // 0 when service_due <= 0; 1000 when the cap is 0; else min(1000, service_due × 1000 / cap)
pub fn tax_cover(service_due: i64, expected: i64, pledge: i64) -> Option<i64>;   // None when service_due <= 0; else cap × 1000 / service_due, permille
/// The week's pledge: `pending` is the unpledged net tax carried so far (it may be negative), `net` the week's.
/// Returns (coins for the fund, pending carried on, permille remainder carried on).
pub fn pledge_part(pending: i64, net: i64, pledge: i64, remainder: i64, fund_need: i64) -> (i64, i64, i64);
/// What each holding gets when `available` coins meet `owed`: everything when there is enough; else
/// `available × owed[i] / Σ owed` rounded down, and the coins left over go one each to the holdings with the
/// largest remainder of that division, ties to the lower index. The parts sum to min(available, Σ owed);
/// all are 0 when Σ owed is 0.
pub fn share_shortfall(owed: &[i64], available: i64) -> Vec<i64>;
```

- `pledge_part`: `pool = pending + net`. If `pool <= 0` → `(0, pool, remainder)`. Else `raw = pool × pledge + remainder`; `want = raw / 1000`; coins = `min(want, max(fund_need, 0))`; the new remainder is `raw % 1000` when the full `want` was taken and 0 otherwise; pending carried on is 0.
- `share_shortfall` multiplies in `i128`: `available × owed[i]` can pass `i64`.

- [ ] **Step 1: Write the failing pure tests** (`tests/fiscal_math.rs`)

```rust
#[test] fn first_estimate_is_four_quarters()       { assert_eq!(first_estimate(250), 1000); assert_eq!(first_estimate(-5), 0); }
#[test] fn expectation_is_adaptive()               { assert_eq!(expected_receipts(1000, 2000, 500), 1500); assert_eq!(expected_receipts(1000, 2000, 1000), 1000); assert_eq!(expected_receipts(1000, 2000, 0), 2000); assert_eq!(expected_receipts(1000, -300, 500), 500); }
#[test] fn pledge_cap_is_a_quarter_of_e()          { assert_eq!(pledge_cap(4000, 250), 1000); assert_eq!(pledge_cap(0, 250), 0); }
#[test] fn service_year_sums_interest_and_parts()  { let (s, left) = service_year(1040, 1040, |_| 0); assert_eq!((s, left), (52, 988)); assert_eq!(service_year(0, 1040, |f| f).0, 0); }
#[test] fn a_later_year_is_never_larger() {        // SC3, for faces 1, 37, 1040, 5200, 1_000_000 and rates 0, 40, 140 permille
    // accrual = |f| f * rate / 1000 / 52; (y1, left) = service_year(face, 1040, accrual); (y2, _) = service_year(left, 1040, accrual); assert!(y2 <= y1);
}
#[test] fn service_grows_with_the_face()           // for the same grid: service_year(f + 1, ..).0 >= service_year(f, ..).0
#[test] fn largest_face_fits_and_one_more_does_not() {   // service = |x| service_year(500 + x, 1040, accrual).0, cap from 0 to 2000 in steps of 97
    // let f = largest_face(cap, cap * 1040, service); assert!(service(f) <= cap || f == 0); assert!(service(f + 1) > cap);
}
#[test] fn largest_face_is_zero_when_already_over() { assert_eq!(largest_face(10, 10_400, |x| 11 + x), 0); }
#[test] fn zero_cases_of_the_ratio()               { assert_eq!(debt_ratio(0, 0, 250), 0); assert_eq!(debt_ratio(0, 4000, 250), 0); assert_eq!(debt_ratio(1, 0, 250), 1000); assert_eq!(debt_ratio(500, 4000, 250), 500); assert_eq!(debt_ratio(5000, 4000, 250), 1000); assert_eq!(debt_ratio(1, 4000, 0), 1000); }
#[test] fn tax_cover_is_shown_only_with_debt()     { assert_eq!(tax_cover(0, 4000, 250), None); assert_eq!(tax_cover(500, 4000, 250), Some(2000)); assert_eq!(tax_cover(500, 0, 250), Some(0)); }
#[test] fn pledge_takes_its_share_and_carries_the_rest() {
    assert_eq!(pledge_part(0, 10, 250, 0, 1_000), (2, 0, 500));   // 2.5 coins: 2 now, half a coin carried
    assert_eq!(pledge_part(0, 10, 250, 500, 1_000), (3, 0, 0));
    assert_eq!(pledge_part(0, 1000, 250, 0, 100), (100, 0, 0));   // the fund needs only 100
    assert_eq!(pledge_part(0, 1000, 250, 0, 0), (0, 0, 0));       // no debt: nothing set aside
    assert_eq!(pledge_part(0, -40, 250, 7, 1_000), (0, -40, 7));  // a refund week
    assert_eq!(pledge_part(-40, 100, 250, 0, 1_000), (15, 0, 0)); // the refund is netted first
}
#[test] fn a_shortfall_is_shared_in_proportion() {
    assert_eq!(share_shortfall(&[30, 20, 10], 30), vec![15, 10, 5]);
    assert_eq!(share_shortfall(&[5, 3], 100), vec![5, 3]);          // enough: each is paid in full
    assert_eq!(share_shortfall(&[1, 1, 1], 2), vec![1, 1, 0]);      // equal remainders: the lower rows first
    assert_eq!(share_shortfall(&[10, 10, 1], 2), vec![1, 1, 0]);    // 20/21 and 20/21 beat 2/21
    assert_eq!(share_shortfall(&[0, 7], 3), vec![0, 3]);
    assert_eq!(share_shortfall(&[4, 4], 0), vec![0, 0]);
    assert_eq!(share_shortfall(&[0, 0], 5), vec![0, 0]);            // nothing owed: no division by zero
    assert!(share_shortfall(&[], 5).is_empty());
}
#[test] fn shares_never_exceed_what_is_owed_and_use_every_coin()   // a grid of 3 to 6 holdings and available 0..=Σ owed + 3: part[i] <= owed[i]; Σ part == min(available, Σ owed)
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(/^fiscal_math::/)'`. Expected: does not compile (`fiscal_math` missing).
- [ ] **Step 3:** Implement `fiscal_math.rs` to the signatures above. Run again. Expected: all pass.
- [ ] **Step 4:** Add to `fes-data/tests/config.rs`, after the pattern of `credibility_config_out_of_range_is_refused` (`fes-sim/tests/credibility_state.rs:468`): `fiscal_config_out_of_range_is_refused` (each key at −1 and 1001 is an error; 0 and 1000 load) and `fiscal_keys_default_when_absent` (500, 250). Implement `FiscalConfig`, its defaults and `config/fiscal.rs`. Run `cargo nextest run -p fes-data --all-features -E 'test(/fiscal/)'`. Expected: pass.
- [ ] **Step 5:** Commit (`fes-data/src/config/{fiscal,fields,defaults,mod}.rs`, `fes-data/tests/config.rs`, `fes-sim/src/economy/{fiscal_math,mod}.rs`, `fes-sim/tests/{fiscal_math,main}.rs`).

### Task 2: The `Fiscal` component and the two accounts

**Goal:** The fund and the crown purse exist as accounts that hold coins, are counted in every sum of coins, and are saved. Nothing pays into them yet.

Spec: A4 (the fund as an account of its own), section 8 first bullet.

**Files:**
- Create: `economy/fiscal.rs`, `tests/fiscal_state.rs`, `tests/common/fiscal.rs`
- Modify: `stats/account.rs` (`:14` enum; `sector` `:81-106` → S13; `node` `:110-157` as `BankReserve` at `:125`; `spendable` `:175` → `None`, these coins are never spent through `Account::spendable`; `balances` `:240-313`), `stats/journal.rs` (`balance_mut` `:801-848`), `stats/save.rs` (`wire_enum!(Account)` `:900-907`: 23, 24), `stats/save/validation.rs` (`:36-66`, range as `BankReserve` at `:44`), `agents/intermediation/state.rs` (`:82` write, `:112` read), `agents/seeding.rs` (`other_money` `:57-108`), `agents/ledger.rs` (`:60-80`), `agents/finance_system.rs` (`:94`: same arm as `BankReserve`; and where `nation_reserve` is summed, `:117-128`, the fund and the crown purse are added, so a move wallet → fund changes no published total), `stats/write_guard_tests.rs` (`CASH_FIELDS` `:4-15`: `fund`, `crown`), `agents/mod.rs` (`:185`: `Fiscal` added beside `BondTable`), `lib.rs` (`TURN0_KEYS` `:56`: `"economy.fiscal"`)

**Interfaces:**
- Produces:

```rust
// stats/account.rs
Account::DebtFund(i32),     // tag 23: coins a nation has set aside for bond service
Account::CrownPurse(i32),   // tag 24: income of the crown's assets

// economy/fiscal.rs — key "economy.fiscal", version 1; every column per nation
pub struct Fiscal {
    pub fund: Vec<i64>,              // balance of DebtFund
    pub crown: Vec<i64>,             // balance of CrownPurse
    pub expected: Vec<i64>,          // E (A1)
    pub receipts_year: Vec<i64>,     // net tax of the running year; may be negative within a year
    pub last_receipts: Vec<i64>,     // R of the year just ended
    pub pending: Vec<i64>,           // unpledged net tax carried (pledge_part)
    pub remainder: Vec<i64>,         // permille remainder carried, 0..=999
    pub arrears: Vec<i64>,           // Σ interest + overdue of the nation's rows after the last service
    pub paid_from_fund: Vec<i64>,    // this year, for the view; so the next five
    pub paid_from_excess: Vec<i64>,
    pub paid_under_target: Vec<i64>,
    pub crown_received: Vec<i64>,    // credits of CrownPurse
    pub crown_granted: Vec<i64>,     // CrownGrant to the wallet
    pub crown_spent: Vec<i64>,       // the court's costs
    pub published: Vec<FiscalYear>,  // one per nation, fixed at the year's close (Task 8)
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FiscalYear {
    pub year: i32,                 // the year the figures were fixed for; −1 before the first publication
    pub expected: i64,             // E
    pub receipts: i64,             // tax received in the year just ended (the first 13 weeks at the first publication)
    pub service_due: i64,          // state_service_due(.., &[]): arrears and the coming 52 weeks
    pub pledge_cap: i64,
    pub fund: i64,
    pub tax_cover: Option<i64>,    // permille; None without debt
    pub room: i64,
    pub debt_ratio: i64,           // permille
    pub arrears: i64,
    pub weeks_behind: i32,         // Credibility::last_behind_weeks
    pub paid_from_fund: i64, pub paid_from_excess: i64, pub paid_under_target: i64,
    pub crown_received: i64, pub crown_granted: i64, pub crown_spent: i64,
}
impl Fiscal { pub fn new(nations: usize) -> Self; pub fn nation_count(&self) -> usize; }
// new: every column 0 and published[n] = FiscalYear { year: -1, ..Default::default() }.
// wire: every column flat, one value per nation; `published` as one flat column per field of FiscalYear, in the order of the
// struct, `tax_cover` as an i64 with -1 for None.
// read refuses: any version but 1; a negative fund, crown, expected, arrears, paid_* or crown_*; a remainder outside 0..=999;
// in published: a year or a tax_cover under -1, a debt_ratio outside 0..=1000, any other field but `receipts` negative

// tests/common/fiscal.rs
pub fn give_expected(sim: &mut Simulation, nation: usize, expected: i64);              // sets Fiscal::expected
pub fn fund_of(sim: &Simulation, nation: usize) -> i64;
pub fn wallet_of(sim: &Simulation, nation: usize) -> i64;
pub fn drain_wallet(sim: &mut Simulation, nation: usize) -> i64;                       // journal transfer wallet → the test's own group, returns the coins
pub fn pay_tax(sim: &mut Simulation, nation: usize, coins: i64);                       // journal transfer from a funded test group → wallet, TransferKind::Tax
pub fn add_state_bond(sim: &mut Simulation, nation: usize, holder: i32, face: i64);    // BondTable::add(!nation, holder, face)
pub fn state_rows(sim: &Simulation, nation: usize) -> Vec<(i64, i64, i64)>;            // (face, interest, overdue)
```

- [ ] **Step 1: Write the failing tests** (`tests/fiscal_state.rs`)

```rust
#[test] fn the_fund_and_the_purse_start_empty()            // every nation: fund 0, crown 0, expected 0, arrears 0
#[test] fn coins_in_the_fund_and_the_purse_are_counted() { // transfer(wallet → DebtFund(0), 70, InternalFunding) and (wallet → CrownPurse(0), 30, InternalFunding):
    // each returns the amount; assert_conserved holds; Account::balances yields both with 70 and 30; the nation's published money total is unchanged
}
#[test] fn the_fund_is_not_spendable()                     // Account::DebtFund(0).spendable(world) == None; state_excess of nation 0 fell by exactly 70 + 30
#[test] fn fiscal_is_saved_and_loaded()                    // every column set to a distinct value in range: assert_saved_and_loaded; whole-struct equality after the load
#[test] fn a_save_with_a_bad_fiscal_section_is_refused()   // fund −1, remainder 1000, arrears −1: each refused; the unspoiled save loads
#[test] fn the_new_accounts_round_trip_in_the_journal()    // a record with each account as payee is saved and loaded with tags 23 and 24
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(/^fiscal_state::/)'`. Expected: does not compile.
- [ ] **Step 3:** Implement the accounts and the component. The compiler names the forced sites (`sector`, `node`, `balance_mut`, `wire_enum!`, validation, `intermediation/state.rs:82`); the sites **not** forced are `intermediation/state.rs:112`, `Account::spendable`, `Account::balances`, `seeding.rs`, `ledger.rs`, `finance_system.rs` and `CASH_FIELDS`: do each by the list above.
- [ ] **Step 4:** Run the tests of Step 1, then `-E 'test(/^(coin_conservation|credibility_properties|start_money|world_state|serde_roundtrip)::/) | test(/write_guard_tests/) | test(/identity_tests/)'`. Expected: pass (`start_money.rs:60-117` sums by hand: both accounts open at 0, so it holds).
- [ ] **Step 5:** Commit.

### Task 3: What counts as tax, the year's receipts and `E`

**Goal:** Every coin that enters a wallet has a decided class; the year's net tax is counted; `E` is fixed by the first-year rule and at each new year.

Spec: A1, A2 (as SC1, SC7).

**Files:**
- Modify: `economy/fiscal.rs`, `pipeline.rs` (`fiscal::close_week` as a step of its own, `finish:fiscal_week`, after the block that ends with `finish:operating_arrears` and outside its `if let Some(nodes)`, before `finish:stats` `:327`; `snapshot_year_end` stays where it is)
- Test: `tests/fiscal_state.rs`

**Interfaces:**
- Consumes: `Fiscal`, `first_estimate`, `expected_receipts`, `FIRST_ESTIMATE_WEEKS` (Tasks 1, 2).
- Produces:

```rust
// economy/fiscal.rs
pub enum ReceiptClass { Tax, Crown, Sale, Debt, Return, Opening, Unexpected }
/// The class of a coin entering a nation's wallet. `match kind` has NO wildcard arm.
pub fn receipt_class(kind: TransferKind, payer: Account) -> ReceiptClass;
/// A coin leaving the wallet that is tax going back or being held.
pub fn is_tax_outflow(kind: TransferKind, payee: Account) -> bool;   // CompanyTaxRefund; Transfer to a CompanyTaxHold
/// Per nation, from the records of this turn only: net tax = Σ Tax-class credits of the wallet − Σ tax outflows,
/// and the credits of the crown purse (0 until Task 7a).
pub struct WeekReceipts { pub net_tax: Vec<i64>, pub crown: Vec<i64> }
pub fn week_receipts(world: &mut WorldState) -> WeekReceipts;
pub fn week_net_tax(world: &mut WorldState) -> Vec<i64>;   // week_receipts(world).net_tax
/// The close of the week, called in finish_turn before the statistics archive the journal. Returns at once without `Fiscal`.
pub(crate) fn close_week(ctx: &mut SimContext);
```

`receipt_class`, by kind (SC1): `Tax`, `ShipperToll`, `Fee`, `LobbyFee`, `MiningRight`, `CompanyTax`, `CompanyTaxDistribution` → `Tax`. `Transfer` → `Tax` when the payer is a `CompanyTaxHold`, else `Return`. `Dividend`, `Interest` → `Crown`. `Purchase`, `MetalPurchase` → `Sale` (metal and pieces sold: wallet money, **[User 12-13d]**, not tax). `Mint` → `Return`: what reaches the wallet is the metal's cost (Task 7a). `BondIssue` → `Debt`. `Repay`, `Seizure`, `CollateralSeizure`, `InternalFunding` → `Return`. `Seeding` → `Opening`. Every other kind → `Unexpected`, each named in the `match`.

`close_week` in this task: `net = week_receipts(world).net_tax`; `receipts_year[n] += net[n]`. At the close of turn `FIRST_ESTIMATE_WEEKS − 1` (turn 12): `expected[n] = first_estimate(receipts_year[n])`. At the close of every week 51: `last_receipts[n] = receipts_year[n]`; `expected[n] = expected_receipts(expected[n], last_receipts[n], keep)`; `receipts_year[n] = 0`. Tasks 6, 7a and 8 add to it. It returns at once unless `Fiscal`, `BankState`, `NodeTable` and `NodeBanks` are all present: it stands outside the `if let Some(nodes)` block (`pipeline.rs:305`), and from Task 6 on it needs all four. It posts nothing after `finish:stats`, so no record lands in the next quarter's journal with this turn's number.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_kind_has_a_decided_class() {
    // For every TransferKind the save table knows (decode tags 0.. until it fails, stats/save.rs:910-921):
    // the set classed Tax with a Group payer is exactly {Tax, ShipperToll, Fee, LobbyFee, MiningRight, CompanyTax, CompanyTaxDistribution};
    // the set classed Crown is exactly {Dividend, Interest}; the set classed Sale exactly {Purchase, MetalPurchase}.
    // receipt_class(Transfer, CompanyTaxHold(0)) == Tax; receipt_class(Transfer, Group(0)) == Return.
}
#[test] fn no_undecided_kind_reaches_a_wallet() {
    // free data, seed 1, 104 turns: after every turn, for every record of turn_records(sim) whose payee is a BankReserve:
    // assert!(receipt_class(kind, payer) != ReceiptClass::Unexpected, "{kind:?} from {payer:?}");
    // and turn_records was not empty in turns 12, 25, 38, 51, 64, 77, 90 and 103.
}
#[test] fn receipts_are_tax_net_of_refunds() {
    // pay_tax(0, 100); a Mint-kind credit cannot be scripted, so: transfer(group → wallet, 40, Dividend);
    // transfer(wallet → group, 30, CompanyTaxRefund); run close_week through one quiet step.
    // receipts_year[0] rose by exactly 70 over the same step without the three transfers (two worlds, same seed).
}
#[test] fn two_weeks_of_one_quarter_are_each_counted_once() {
    // pay_tax(0, 100) in one week and pay_tax(0, 60) in the next, same quarter, against a twin world without them:
    // receipts_year[0] is higher by 100 after the first and by 160 after the second.
}
#[test] fn the_week_that_closes_a_quarter_is_counted() {
    // pay_tax(0, 100) in turn 12, against a twin world: expected[0] is higher by exactly 400 (both receipts_year > 0, asserted);
    // the same in turn 51: last_receipts[0] is higher by exactly 100. After each, no record with that turn is in the live journal.
}
#[test] fn the_first_estimate_is_thirteen_weeks_times_four() {
    // run 12 turns: expected == 0 for every nation. Run the 13th: expected[n] == max(receipts_year[n], 0) * 4.
}
#[test] fn e_is_fixed_at_each_new_year() {
    // run to the close of turn 51 with E0 = expected before it and R = receipts_year before it:
    // expected == expected_receipts(E0, R, 500); last_receipts == R; receipts_year == 0.
}
#[test] fn e_does_not_move_inside_a_year()   // turns 14..50: expected unchanged every turn
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement. The journal holds the whole quarter, so `week_receipts` reads this turn only: `let start = world.journal.week_start(turn)` (`stats/journal/week.rs:98`, as `agents/intermediation/tax_books/postings.rs:94-96` does), then `start.records.rows(world.journal.records())`, and it still skips a record with `r.turn != turn`. One pass gives both figures. In `tests/common/fiscal.rs` add `turn_records(&Simulation) -> Vec<Record>`: the records of the turn just run, from the live journal, or at a quarter's end from `journal_archive.read_period(turn)` (as `tests/coinage_policy.rs:102`), and it panics if a quarter's end has no archived period. Every test of this package that reads the journal after a whole step uses it.
- [ ] **Step 4:** Run the tests of Step 1. Expected: pass. If `no_undecided_kind_reaches_a_wallet` names a kind, **do not** move it out of `Unexpected` by judgement: report the kind and its site to the Planner (it is a decision of A2).
- [ ] **Step 5:** Commit.

### Task 4: The limit on service, the room and the debt ratio

**Goal:** A bond is sold only for a face whose service fits the pledged part of `E`; the debt ratio of the year's end is service over pledge.

Spec: A3, A7, A9, A10 (room), SC3, SC6, SC7.

**Files:**
- Modify: `agents/credit_system.rs` (`:49-83`, `:494-541`), `agents/bond_desk.rs` (`raise_as`, `:445-530`), `commands/bonds.rs` (`:100-128`), `economy/fiscal_year.rs`, `examples/coinage_report.rs` (`:11`, `:93-113`)
- Test: `tests/fiscal_state.rs`

**Interfaces:**
- Consumes: `service_year`, `largest_face`, `pledge_cap`, `debt_ratio` (Task 1); `Fiscal::expected`, `Fiscal::arrears` (Task 2); `close_week` (Task 3).
- Produces:

```rust
// agents/credit_system.rs
/// Whether state bonds are sold at all: credit.state_debt_permille > 0 (SC6).
pub fn state_bonds_on(config: &SimulationConfig) -> bool;
/// A3: the nation's arrears plus Σ over its rows of the service of the coming 52 weeks, by service_year with the
/// engine's weekly_accrual for the issuer !nation (rate and today's spread). `extra` = (holder, face) a sale would add:
/// onto the holder's last row, or as a new row, as `add_issued` does.
pub fn state_service_due(world: &WorldState, config: &SimulationConfig, nation: i32, extra: &[(i32, i64)]) -> i64;
/// A3: the largest face x for which the service with `split(x)` still fits; 0 with state bonds off, while the nation has
/// arrears, and without Fiscal. No holder's part in `split(x)` may fall as x grows.
pub fn state_room(world: &WorldState, config: &SimulationConfig, nation: i32, split: impl Fn(i64) -> Vec<(i32, i64)>) -> i64;
// removed: state_debt_limit. state_debt stays.

// agents/bond_desk.rs
/// Who would take how much of an issue of `amount`, as (holder, coins): the split `raise_as` pays by, taken out of it.
/// `resale` and `payee` choose the buyers as in `raise_as` today: `bond_buyers(.., resale)` without the payee, and the postal bank
/// first only for a new issue of a state. The caller has built the week's offers (`offers_of`).
pub fn allotment(world: &WorldState, offers: &BondOffers, config: &SimulationConfig, (issuer, nation): (i32, i32), (payee, amount): (Account, i64), resale: bool) -> Vec<(i32, i64)>;

// economy/fiscal_year.rs — the snapshot stores
// year_end_debt_ratio[n] = fiscal_math::debt_ratio(state_service_due(.., n, &[]), expected[n], pledge)
// the free function fiscal_year::debt_ratio(debt, limit) is removed.
```

- The figure is summed row by row, because each row is charged by itself: `max(face / weeks, 1)`, and interest rounded down per row. Arrears are read from `Fiscal::arrears` (0 until Task 5b writes them; Task 5a takes `overdue` off the face that is scheduled).
- What a sale adds is exact as well: `allotment` gives the rows it would make. The split of `raise_as` (the postal bank first, up to `Buyer::available`, then the shares of the offers) moves into it, and `raise_as` pays by it for new issues and resales alike, so there is one rule and a resale never allots a bond to its seller. A buyer can only pay less than its part. A row's service does not fall as its face grows (Task 1), so the service after the sale is at most what the room was computed for. A resale later may split a row and raise the figure by at most one coin of principal and one of interest a week per row; A3 binds the sale, and A5 pays the rest from the wallet.
- `state_room` calls `largest_face(pledge_cap(E, pledge), cap.saturating_mul(state_bond_weeks), |x| state_service_due(.., &split(x)))`. `sell_state_bonds` passes `allotment` as the split, with payee `BankReserve(n)` and `resale` false; `BuyBond` and the view pass one holder, `|x| vec![(BOND_PLAYER_HOLDER, x)]`. After a sale `debug_assert!(state_service_due(.., &[]) <= pledge_cap(E, pledge))` holds, and the test profile keeps it on. It stands only where that nation sold: in `sell_state_bonds` inside the loop, after the `raised <= 0` check, and in `BuyBond::apply` when the issuer is a state and `paid > 0`. A nation that sold nothing may legally stand above the cap, after `E` fell at a new year. `state_room` no longer takes the node table and the bank table: every caller is changed (`credit_system.rs:506`, `commands/bonds.rs:113`, `tests/credibility_state.rs:40`).
- `sell_state_bonds`: `config.state_debt_share.raw() <= 0` becomes `!state_bonds_on(config)`; the rest is unchanged (A9). `BuyBond::validate` keeps its message with the new room.
- `snapshot_year_end` runs after `close_week` of week 51, so it reads the `E` fixed at that year's end (SC7).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn no_bond_before_week_14() {
    // shipped sample with credit.state_debt_permille 300, a town made short of wage money in set-up.
    // Turns 0..=12: state_room == 0 for every nation, state_debt == 0, and BuyBond { issuer: !0, amount: 1 } fails validation.
    // After turn 12 closes: with expected[0] > 0, state_room(0) > 0.
}
#[test] fn the_room_follows_expected_tax() {
    // give_expected(0, 40_000): r1 = state_room(0); give_expected(0, 80_000): r2 = state_room(0); assert!(r2 > r1 && r1 > 0);
    // give_expected(0, 0): state_room(0) == 0.
}
#[test] fn service_never_exceeds_the_pledge_when_a_bond_is_sold() {
    // give_expected(0, 40_000); town shortfall far above the room; buyers funded through the journal.
    // At least 20 buyers, some with offers so small that they take fewer than 1,040 coins each. In each of 30 turns run CreditSystem
    // alone; right after every pass in which state_debt(0) rose: Σ over the rows, by hand, of service_year(face, 1040, weekly_accrual).0
    // <= pledge_cap(expected[0], 250). Assert that a sale happened and that a row under 1,040 exists.
}
#[test] fn one_more_coin_would_not_fit() {
    // give_expected(0, 40_000), add_state_bond(0, holder, 7_000): let r = state_room(0) for one new holder h;
    // state_service_due(.., 0, &[(h, r)]) <= cap && state_service_due(.., 0, &[(h, r + 1)]) > cap.
}
#[test] fn one_more_coin_would_not_fit_with_the_desks_split() {
    // the same with split = allotment over several buyers, the postal bank among them, whose offers together are far above the room:
    // r = state_room(0) > 0; the parts of split(r + 1) sum to more than 0; service with split(r) <= cap and with split(r + 1) > cap.
}
#[test] fn a_nation_over_the_cap_sells_nothing_and_does_not_panic() {
    // nation 0 with a bond and E lowered so that its service is above the cap, nation 1 with room and a short town; CreditSystem alone:
    // state_debt(0) unchanged, state_debt(1) rose, no assertion fires.
}
#[test] fn the_schedule_matches_what_the_engine_charges() {
    // state rows of 104_000, 700, 30 and 1 pushed for the player (duplicate holdings are legal, and the player sells nothing), wallet funded
    // far above need, spread 0 and then fiscal credit 500: d = state_service_due(.., 0, &[]) before turn 0; run 52 turns;
    // the Interest + BondRedeem of turn_records paid to the player == d.
}
#[test] fn many_small_rows_cost_more_than_one_large_one() {
    // 100 rows of 10 against one row of 1_000: state_service_due is 1_000 + the interest of each row by itself, and above the one row's;
    // state_room is smaller for the nation with the 100 rows.
}
#[test] fn the_switch_at_zero_sells_nothing()     // credit.state_debt_permille 0, give_expected(0, 1_000_000): state_room(0) == 0
#[test] fn the_year_end_ratio_is_service_over_pledge() {
    // set-up at week 51: give_expected so that E after the close is known (keep 1000 in this test's config), a bond of known face:
    // year_end_debt_ratio[0] == debt_ratio(state_service_due(.., 0, &[]), expected[0], 250), and it is in 1..=1000.
    // No debt: 0. Debt and expected 0: 1000.
}
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement. Update `examples/coinage_report.rs` to print service due, pledge cap and the ratio of `fiscal_math::debt_ratio`; its own test `debt_ratio_is_zero_without_a_limit` (`:113`) becomes `debt_ratio_is_zero_without_debt` on the new function.
- [ ] **Step 4:** Repair the tests the table below gives to Task 4. Run the tests of Step 1 and `-E 'test(/^(systems_credit|credibility_state|credibility_math|player_commands_b|private_banks_invest|private_banks_founding)::/)'`. Expected: pass.
- [ ] **Step 5:** Commit.

### Task 5a: Overdue principal in the bond table

**Goal:** A bond row can hold overdue principal, a resale takes it along with the face, and a save with a wrong figure is refused. Nothing writes the column yet; Task 5b does.

Spec: A5 (as SC4).

**Files:**
- Modify: `agents/credit.rs` (`:37-47`: `overdue: i64`, version 2), `agents/bond_desk.rs` (`:321` `push_holding`: `overdue` 0; `move_holding`; `raise`, `resell`, `raise_as`, `:432-530`), `commands/bonds.rs` (`:238-251`) and `agents/private_banks/invest.rs` (`:56-72`) (they pass the seller's row; no `face -= sold` of their own), `agents/credit_system.rs` (`state_arrears`; `state_service_due` on `face − overdue`), `economy/fiscal.rs` (`validate`), `simulation.rs` (`:287`: the check at load)
- Test: `tests/fiscal_state.rs`

**Interfaces:**
- Consumes: `Fiscal::arrears` (Task 2), `state_service_due`, `allotment` (Task 4).
- Produces:

```rust
// agents/bond_desk.rs
impl BondTable {
    /// Moves `face` of row `from` to `buyer` (its last row of the issuer, or a new one) with its part of the overdue principal:
    /// overdue × face / face of the row, in i128, rounded up. `face` is capped at the row's face. Unpaid interest stays with the seller, as today.
    pub(crate) fn move_holding(&mut self, from: usize, buyer: i32, face: i64, rows: &mut BTreeMap<i32, usize>);
}

pub fn resell(world: &mut WorldState, offers: &mut BondOffers, config: &SimulationConfig, (turn, issuer, nation): (i32, i32, i32), payment: (Account, i64), from: usize) -> i64;
fn raise_as(world, offers, config, (turn, issuer, nation), (payee, amount): (Account, i64), from: Option<usize>) -> i64;   // None: a new issue

// agents/credit_system.rs
/// Σ interest + overdue over the nation's state rows.
pub fn state_arrears(world: &WorldState, nation: i32) -> i64;

// economy/fiscal.rs
/// At load: every state row has 0 <= overdue <= face, every company row overdue 0. Task 5b adds Fiscal::arrears[n] == state_arrears(n).
pub(crate) fn validate(world: &WorldState) -> Result<(), SimError>;
```

**A resale moves overdue principal with the face.** Today the buyer's row grows in `raise_as` and the two callers lower the seller's `face` afterwards. Now the seller's row goes in with the call:

- `raise` keeps its signature and is for new issues only. It no longer guesses a resale from a `Player` payee (`bond_desk.rs:441`); its other callers never have one (`credit_system.rs:449`, `:518`, `investment.rs:323`).
- `resell` takes the row as its last argument. `SellBond` calls `resell` in place of `raise` with the player's first row (`bond_row`), `sell_holdings` with the row it is at: it collects `(row, issuer, face)` in place of `(issuer, face)` (`invest.rs:56-59`) and drops its `rposition`, which took the face of an earlier row of the same issuer from the last one. Without a row nothing is sold.
- `raise_as` takes `from: Option<usize>` in place of `resale: bool`; `resale` is `from.is_some()`. With a row it calls `move_holding` once per buyer with what that buyer paid, in place of `add_issued`. Rows are only appended meanwhile, so `from` stays right. The payee is still left out of the buyers.

After each call `0 <= overdue <= face` holds on both rows, a full sale moves all of it, and Σ `overdue` and Σ `interest` of the nation do not change, so `Fiscal::arrears` stays right between two services.

**Schedule.** `state_service_due` now runs each row's schedule on `face − overdue` and adds `Fiscal::arrears` once: overdue principal is in the arrears, not in both. A week's interest on the arrears themselves is not in the figure; the room is 0 then anyway. The service step takes its weekly part on the whole face and not on `face − overdue`; the two differ only while the nation is behind, and the figure is then too low by at most `overdue / weeks` a week. Fund target and ratio follow it; nothing corrects for it.

**Save.** `agents.bonds` is version 2 and `reads_version` accepts 2 only (it accepts every version by default, `world/mod.rs:53`; pattern `securities.rs:63`). The macro's `since` form is not used: it would fill `overdue` with 0 for an old save. `native_table!` checks only the lengths of columns, so `fiscal::validate` runs in the load beside `validate_secured_bills` (`simulation.rs:287`), before `notify_loaded`.

- [ ] **Step 1: Write the failing tests** (`tests/fiscal_state.rs`; `overdue` and `Fiscal::arrears` are set by hand)

```rust
#[test] fn overdue_moves_with_the_face_sold() {
    // a player row of 1_000 with overdue 7 and interest 3. Through SellBond, partial to three buyers and then the rest: Σ overdue == 7 and Σ interest == 3
    // after each, 0 <= overdue <= face on every row, Fiscal::arrears == state_arrears; after the full sale the seller's face and overdue are 0.
    // The same through sell_holdings for a bank short of cash, with two rows of one issuer (1_000 and 50, only the first with overdue 7): each row loses
    // only its own face, none goes below 0.
}
#[test] fn overdue_principal_is_counted_once() {
    // one row of 104_000 with overdue 300 and interest 40, arrears set to match: state_service_due(.., 0, &[]) == 340 + service_year(103_700, 1040, accrual).0
}
#[test] fn a_save_with_bad_overdue_is_refused()   // overdue −1, overdue == face + 1, overdue 1 on a company row: each refused; the unspoiled save loads
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Repair the tests the table below gives to Task 5a. Run the tests of Step 1 and `-E 'test(/^(systems_credit|credibility_state|player_commands_b|private_banks\w*|save_load_run|old_save)::/)'`, and the inline tests of `bond_desk.rs`. Expected: pass.
- [ ] **Step 5:** Commit.

### Task 5b: Debt service first, and arrears

**Goal:** State bond service comes before every other payment by a system, paid without a decision from the fund, then the wallet; what cannot be paid stays owed with interest. The hold on other spending is Task 5c.

Spec: A5, A6 (as SC4, SC5).

**Files:**
- Create: `agents/debt_service.rs`, `tests/fiscal_service.rs`
- Modify: `economy/fiscal.rs` (`validate`), `agents/credit_system.rs` (`service_bonds` skips state rows; `state_behind` scratch and its live value at `:195` are read from `Credibility::behind_now`; `pay_bond_holder` `:339` takes the payer account and moves to a place both systems can call), `agents/money_ledger.rs` (`:19`: `raw_state_excess`), `agents/mod.rs` (registration), `tests/build.rs` (`:138`: the list of state-changing systems)

**Interfaces:**
- Consumes: `Fiscal` (Task 2), `BondTable::overdue`, `state_arrears`, `fiscal::validate` (Task 5a), `weekly_accrual` (`credit_system.rs:101`).
- Produces:

```rust
// agents/debt_service.rs — id "agents.debt_service", SimPhase::Environment, order i32::MIN
pub struct DebtServiceSystem;

// agents/money_ledger.rs
pub fn raw_state_excess(world, nodes, banks, config, nation) -> i64;   // today's state_excess under a new name; state_excess calls it until Task 5c
```

The step, per nation, in nation order (this is the algorithm; the signature does not fix it):

1. For each state row of the nation, in row order: `interest += weekly_accrual(world, config, issuer, face + interest)`; `part = min(max(face / state_bond_weeks, 1), face − overdue).max(0)`; `overdue += part`. The row is owed `interest + overdue`.
2. `available` = the fund + the wallet (not below 0). Each row's part = `share_shortfall(owed of the rows in row order, available)`: every row in full when there is enough, else in proportion to what each is owed this week, the left-over coins by the largest remainder, ties to the lower row. Pay each row its part, interest before principal, from these payers in order, each until it is empty: `Account::DebtFund(n)`; `Account::BankReserve(n)` down to its target (`raw_state_excess`, not below 0); `Account::BankReserve(n)` down to 0. Kinds as today: `Interest` and `BondRedeem`. What is paid on principal lowers `face` and `overdue` together. Add the amounts to `paid_from_fund`, `paid_from_excess`, `paid_under_target`. Call `bond_evidence::record(.., Change::Redemption, to_face)` as `service_bond` does (`credit_system.rs:302`), and raise `CreditStats::bonds_paid` as it does (`:291`).
3. `behind_weeks` of a row is 0 when it was paid in full, else + 1. A row with `face`, `interest` and `overdue` all 0 is removed.
4. `Fiscal::arrears[n] = state_arrears(n)`; `Credibility::behind_now[n] = (arrears > 0)`.

**Save.** `fiscal::validate` (Task 5a) now also requires `Fiscal::arrears[n] == state_arrears(n)`; it comes here because the service step is the first to write the figure.

- [ ] **Step 1: Write the failing tests** (`tests/fiscal_service.rs`)

```rust
#[test] fn service_is_the_first_payment_of_the_week() {
    // the first payment by a system after the Commands phase. A nation with a bond and a wallet above target, no command queued:
    // in turn_records the first record whose payer is BankReserve(0) or DebtFund(0) has kind Interest or BondRedeem.
}
#[test] fn service_draws_the_fund_before_the_wallet() {
    // fund set to 10 by a journal transfer from the wallet, a row owed 25 this week: the holder gets 25;
    // 10 with payer DebtFund(0), 15 with payer BankReserve(0); paid_from_fund == 10.
}
#[test] fn the_wallet_goes_under_its_target_for_service() {
    // wallet set to target − 5 (raw_state_excess == −5) and above what is owed, fund 0: the row is paid in full,
    // paid_under_target == what was paid, arrears == 0, behind_now == 0.
}
#[test] fn a_shortfall_is_carried_with_interest() {
    // one row of 104_000; drain_wallet; fund 0; crown 0. After one turn: nothing was paid; state_rows == [(104_000, i, 100)] with i > 0;
    // Fiscal::arrears == i + 100; behind_now == 1. After a second turn with the wallet still empty:
    // overdue == 200 and interest == i + weekly_accrual(world, config, !0, 104_000 + i): the unpaid interest bore interest.
}
#[test] fn no_payment_is_skipped_while_the_state_holds_a_coin() {
    // free data seed 1 with one nation given a bond whose weekly service is about twice its weekly tax; 60 turns.
    // After every DebtServiceSystem step: if Fiscal::arrears[n] > 0 then fund_of(n) == 0 && wallet_of(n) == 0.
}
#[test] fn holders_share_a_shortfall_in_proportion() {
    // three holders with rows of 60_000, 30_000 and 10_000; the wallet holds half of what the three are owed this week, fund 0, crown 0:
    // what each holder received == share_shortfall(&[owed0, owed1, owed2], wallet) in row order; wallet_of(0) == 0 after;
    // interest + overdue left on each row == owed − received.
}
#[test] fn arrears_end_by_themselves_when_tax_returns() {
    // a_shortfall_is_carried_with_interest, then pay_tax(0, twice the arrears) in a later turn: at the next service
    // overdue == 0 and interest == 0 on every row, arrears == 0, behind_now == 0, and the holder received exactly
    // the arrears plus that week's interest and part.
}
#[test] fn a_behind_nation_sells_no_bond()        // arrears > 0, give_expected huge, towns short: state_debt does not rise; state_room == 0
#[test] fn coins_are_conserved_through_arrears() { // the world of no_payment_is_skipped…: assert_conserved every turn
}
#[test] fn the_arrears_figure_matches_the_bond_table()   // every turn: Fiscal::arrears[n] == state_arrears(world, n)
#[test] fn company_bonds_are_served_as_before()   // a company row: served in CreditSystem at LATE + 28, overdue stays 0, default after company_default_weeks
#[test] fn a_behind_nation_is_saved_and_loaded() {
    // save in a turn with arrears > 0 and a row with overdue > 0: assert_saved_and_loaded;
    // the next 5 turns give the same world hash as the unsaved run.
}
#[test] fn a_save_with_wrong_arrears_is_refused()   // Fiscal::arrears off by 1 in either direction: refused; the unspoiled save loads
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Repair the tests the table below gives to Task 5b. Run the tests of Step 1 and `-E 'test(/^(systems_credit|credibility\w*|private_banks\w*|build|save_load_run|old_save)::/)'`. Expected: pass.
- [ ] **Step 5:** Commit.

### Task 5c: The hold and its spenders

**Goal:** While arrears stand the state spends nothing, and the hold ends in the week in which they are paid.

Spec: A6 (as SC4).

**Files:**
- Modify: `agents/debt_service.rs` (sets the hold), `agents/banks.rs` (`debt_hold: Vec<bool>`, not saved; `spendable` `:283`), `agents/money_ledger.rs` (`:19`: `state_excess`), `economy/fiscal_year.rs` (`:33`: reads `raw_state_excess`), `agents/state_projects.rs` (`:142-159` `start_next`, `:187-193` `plan`, `:474` `finish`), `economy/metal_purchases.rs` (`:118` `need`)
- Test: `tests/fiscal_service.rs`

**Interfaces:**
- Consumes: `DebtServiceSystem`, `raw_state_excess` (Task 5b), `Fiscal::arrears` (Task 2).
- Produces:

```rust
// agents/banks.rs
pub debt_hold: Vec<bool>,                 // per nation, not saved; set by the service step, filled by DebtServiceSystem::initialize and ::on_loaded from Fiscal::arrears > 0
pub fn held(&self, nation: usize) -> bool;       // debt_hold.get(nation).copied().unwrap_or(false)
pub fn spendable(&self, nation: usize) -> i64;   // 0 while held(nation); else reserve.max(0)

// agents/money_ledger.rs
pub fn state_excess(world, nodes, banks, config, nation) -> i64;       // raw.min(0) while held(nation); else raw
```

**Setting the hold.** The service step clears `debt_hold[n]` at its start and sets it to `arrears > 0` at its end. `BankState` is a `Component` and has no hooks of its own (`world/mod.rs:44-61`), so `DebtServiceSystem::initialize` and `::on_loaded` (hooks of `System`, `pipeline.rs:43`, `:47`; called for a load at `simulation.rs:291`) fill the column to the nation count from `Fiscal::arrears`. The snapshot of the year's end reads `raw_state_excess` (V0 measures the wallet as it is). Not held, because they are other parties' money passing through: `tax/allotment.rs:256` (into the hold), `tax/weekly.rs:669`, `:695` (refunds), the seizure surpluses (`bank_seizure.rs:227-300`, `:584`, `commands/licenses.rs:331`). These sites do not read `spendable` or `state_excess` today and are not changed.

**The hold reaches every spender.** Two sites read the raw wallet today and are changed:

- **State projects** (`agents/state_projects.rs`). `start_next` tests `bank.spendable(n) < cost` in place of `bank.reserve[n]`. `finish` leaves a farmland or mine project whose `done_turn` has come in the list while its nation is held: opening it costs a family's stake and the facility's starting cash (`open_facility`). It opens in the first Finance phase after the hold ends. The test of the hold stands before `opening_seed` (`:516-532`), which reads the raw wallet. **Across a new year (lead's call):** `plan` drops at each new year the nation's projects with `done_turn < turn` (`:190-193`); while `held(nation)` it keeps the finished ones (`done_turn >= 0`) and drops only those not begun. `finish` runs before `plan`, so a hold that ends in the new year's first week opens the project before the drop. For a nation that is not held the drop stays, and `a_waiting_farm_gives_up_at_the_new_year` stays valid: a farm that still finds no seed after the hold gives up at the next new year. Roads and harbours cost nothing at the end and finish as today.
- **Metal** (`economy/metal_purchases.rs:118` `need`). While `held(nation)` it returns 0 for `gap_value`, `spendable`, `excess` and `floor`. That stops the pre-emption, the crown's shares of the mines, the bids on the market and the court's purchases, which all read `need`. Otherwise it is unchanged.

Already gated by `state_excess`: subsidies and aid, `state_spending`, the planning of projects, policy loans, the treasury's share purchases. Already gated by `spendable`: roads, defence, the refill of the international bank, the scripted coupon. `Account::spendable(BankReserve)` (`stats/account.rs:189`) keeps reading the raw balance: it answers what the account can pay, not what the state may spend.

**Save.** `debt_hold` stays in the derived `PartialEq` of `BankState`: `initialize` and `on_loaded` both fill it to the nation count, so a loaded world equals the saved one. The world hash is taken from the written bytes (`world/mod.rs:655-665`), so no hash test sees `debt_hold`; only the explicit assertion of `the_hold_is_set_again_after_a_load` guards it, and that assertion is mandatory.

- [ ] **Step 1: Write the failing tests** (`tests/fiscal_service.rs`)

```rust
#[test] fn a_behind_state_spends_nothing() {
    // the world of no_payment_is_skipped… (Task 5b). Over every turn that began with arrears[n] > 0: every record of turn_records whose payer is BankReserve(n),
    // from the service step on, is one of these and no other:
    //   Interest, BondRedeem: to a holder;
    //   CompanyTaxRefund; Transfer to a CompanyTaxHold;
    //   Transfer to the former owner of a seized good (Player, the vault or custody that keeps the player's deposit, or a Group), or to the
    //     shareholders of a seized facility (pay_share_holder, share_capital/companies.rs:134-152: the same, Households or a BankFund);
    //   MarketCommission, StorageFee: the charges on the nation's own sale, taken from its proceeds;
    //   InternalFunding to DebtFund(n) (the pledge, Task 6).
    // Only turns whose service left arrears count. Assert that they are not none and that one of them closes a quarter.
}
#[test] fn a_behind_state_starts_no_project() {
    // a reserved project, arrears > 0 after the service step, then pay_tax(0, twice the project's cost) in the same week: StateProjectSystem alone
    // posts no record from the wallet and done_turn stays −1. The same world without arrears starts it.
}
#[test] fn a_finished_project_waits_while_the_state_is_behind() {
    // a mine project whose done_turn has come, wallet refilled, held: no facility and no family is added, no Subsidy record, the project stays;
    // the hold lifted: the next pass opens it with its full starting cash.
}
#[test] fn a_finished_project_is_kept_across_a_new_year_while_held() {
    // nation 0 held with a finished farm whose seed is off every shelf (done_turn 50) and one project not begun; nation 1 not held with the same two.
    // StateProjectSystem alone at the new year (turn 52): nation 0 keeps the farm, with its done_turn, land and room; nation 1 loses it; both lose the
    // project not begun. The seed is put on sale, the wallet filled and the hold lifted: the next Finance phase opens nation 0's farm.
}
#[test] fn a_behind_state_buys_no_metal() {
    // bullion under its target, metal on the shelf under the bid price and a mine with output, wallet refilled after the service, held:
    // no MetalPurchase record through the production job and none through the market bid, crown_shares is all 0. Without arrears: both happen.
}
#[test] fn the_hold_ends_in_the_week_the_arrears_are_paid() {
    // arrears > 0 and spendable(n) == 0 first; then pay_tax far above the arrears and the wallet's target. In the same week, right after
    // DebtServiceSystem: arrears == 0, spendable(n) == wallet_of(n) > 0, state_excess == raw_state_excess > 0.
}
#[test] fn the_hold_is_set_again_after_a_load() {
    // save with arrears > 0 and, by a tax paid after the service, coins in the wallet: right after the load, before any turn,
    // held(n), spendable(n) == 0 and wallet_of(n) > 0; for a nation without arrears spendable(m) == wallet_of(m).
}
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement. Search the sites that pay from the wallet for an assertion that the amount paid equals an amount computed before (`assert_eq!(paid,` near a `BankReserve` payer). Search as well every read of `reserve[` and `bank_reserve[` that decides on a payment: each must take its amount from `spendable` or `state_excess`, or be on the list of moves that are not held. List what was found in the report; a spender that is on neither list goes to the Planner.
- [ ] **Step 4:** Run the tests of Step 1, those of Task 5b again, and `-E 'test(/^(systems_credit|credibility\w*|private_banks\w*|metals\w*|coinage\w*|save_load_run)::/) | test(/state_projects/)'`, which takes in the inline tests of `state_projects_seed_tests.rs`. Expected: pass.
- [ ] **Step 5:** Commit.

### Task 6: The pledge into the fund

**Goal:** At each week's close the pledged share of the week's net tax moves into the fund until it holds the service of the coming 52 weeks; a nation without debt sets nothing aside.

Spec: A4 (as SC2, SC9).

**Files:**
- Modify: `economy/fiscal.rs` (`close_week`)
- Test: `tests/fiscal_state.rs`, `tests/money_long.rs`

**Interfaces:**
- Consumes: `pledge_part` (Task 1); `week_net_tax`, `close_week` (Task 3); `state_service_due` (Task 4).
- Produces: `close_week`, after the receipts and before `E` is fixed, per nation:

1. `target = state_service_due(world, config, n, &[])` when the nation has a state row, else 0.
2. `(coins, pending, remainder) = pledge_part(pending[n], net[n], pledge, remainder[n], target − fund[n])`.
3. `transfer(BankReserve(n) → DebtFund(n), coins, InternalFunding)`. What the wallet could not pay stays in `pending` (add the unpaid part back: `pending += unpaid × 1000 / pledge`, multiplied in `i128`, 0 when the pledge is 0), so no pledged coin is lost.
4. If `fund[n] > target`: `transfer(DebtFund(n) → BankReserve(n), fund[n] − target, InternalFunding)`.

The transfer in step 3 is made through the journal function directly, not through `spendable`: the hold does not stop the pledge.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_nation_without_debt_sets_nothing_aside() {
    // free data, seed 1, state bonds off, 60 turns: every turn fund_of(n) == 0 for every nation and no journal record has a DebtFund payee.
    // Then: a nation with a fund of 500 and one row; the row is removed (redeemed in full by a funded wallet):
    // at the next close fund_of(n) == 0 and the wallet rose by 500.
}
#[test] fn a_quarter_of_the_weeks_tax_goes_to_the_fund() {
    // one row whose service due is far above the tax paid; pay_tax(0, 1000) in a quiet week (no other tax: assert week_net_tax == 1000):
    // the fund rose by 250 at the close and the wallet by 750.
}
#[test] fn the_fund_stops_at_a_years_service() {
    // pay_tax far above the need for several weeks: every close fund_of(0) <= state_service_due(.., 0, &[]);
    // at the last, equality.
}
#[test] fn a_refund_week_pledges_nothing() {
    // a week with pay_tax(0, 100) and a CompanyTaxRefund of 140 from the wallet: fund unchanged, pending == −40;
    // next week pay_tax(0, 100): the fund rises by 15.
}
#[test] fn a_pledge_the_wallet_cannot_pay_is_not_lost() {
    // the row above, fund 0, crown 0; a week with week_net_tax == 1000 in which drain_wallet leaves the wallet at 0 before the close: fund 0, pending == 1000.
    // Next week no tax (week_net_tax == 0 asserted) and the wallet refilled by a transfer that is not tax, above what is owed plus 250:
    // at the close the fund holds 250 and pending == 0.
}
#[test] fn coins_are_conserved_through_the_fund() {
    // free data seed 1 with state bonds on and give_expected for every nation, 104 turns: assert_conserved every turn,
    // and Σ over the run of (credits of DebtFund − debits of DebtFund) in turn_records, quarter-end turns included, == fund_of(n) for every nation.
}
#[test] fn two_runs_are_equal()                    // the same world built twice, 104 turns: equal world hash every turn
#[test] fn a_run_is_the_same_after_a_load()        // save at turn 30 and at turn 60 (one with a fund > 0): the loaded run matches the unsaved run to turn 104
```

- [ ] **Step 2:** Run; expected: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Add to `tests/money_long.rs`, every turn, for every nation: `fund >= 0`; `arrears == state_arrears`; `arrears > 0 ⇒ debt_hold`; `0 <= overdue <= face` on every state row. The bound on a sale is the `debug_assert!` of Task 4. Do not run the long file (it runs at the join). Show once that the new assertion on arrears fails when step 4 of the service in Task 5b is commented out, and say so in the report.
- [ ] **Step 5:** Run the tests of Step 1 and the package gate. Commit.

`two_runs_are_equal`, `a_run_is_the_same_after_a_load` and the three conservation runs (Tasks 5b, 6 and 7a) are guards: they also pass when a rule is not built, so no report names them as proof of one.

### Task 7a: Crown income and the grant

**Goal:** The mint's profit and what the crown's assets earn go into the crown's own purse; the purse fills a wallet that is under its target by a recorded grant and keeps the rest. Task 7b adds what the court buys.

Spec: section 8 first bullet, sections 8a and 8b **[User 12-23]**; SC8. **Lead's calls, to be corrected by the user if wrong:** the rule of the grant (in force until the rules of character exist), the arrears in it and, in Task 7b, the court's budget. Nothing in the two tasks waits; no piece is sold in either.

**How it is today (for Tasks 7a and 7b):**

- **New coins enter the wallet whole, once a year.** `coinage_system::mint` (`economy/coinage_system.rs:30-52`) posts `Mint`, `Genesis` → `BankReserve(n)`, for all coins struck. The metal's seller gets no new coin: he was paid earlier, in coins that already existed, from the wallet (`MetalPurchase`, `agents/production/job/output.rs:205`, `economy/metal_purchases.rs:530`).
- **"The mint's profit" is `Coinage::mint_gain[n]`** (`economy/coinage.rs:343`, 4m Y2): the coins struck less what their metal cost at its average. One mint a year; the figure is cleared as the new year's first week opens (`metal_purchases.rs:211`), before the mint. It can be negative.
- **The metal's cost is recorded, so there is no question to stop at.** `Coinage::cost[metal][n]` (`economy/coinage.rs:70`) holds the coins paid for all metal the nation holds or offers, per metal. It grows by what was really paid: the pre-emption price at the mine, the price on the market, the coins paid for pieces melted (`add_fine`, `:140-157`). It is read as a running average, not per lot: `take_cost` (`:184`) gives `cost × units / units held`, rounded down, and all of it when no metal is left. Only start bullion has no price paid; it is entered at par (`:284-285`). `strike` takes this cost out and books `coins − cost`. So "the metal's cost" of 8b is `coins − mint_gain`, and nothing new is recorded.
- **So the purse gets the gain, not the coin.** In numbers, per 1,000,000 coins of a continent's path: the year's new coins are 30,000 (`currency.k_permille` 30). Metal taken at a mine, or offered to a nation at its target, costs 800‰ of par (`mint.preempt_permille`), so its gain is about 200‰: 6,000 to the purse and 24,000 to the wallet. Metal the mint bids for while short costs the market's price, at most 950‰ of par (`mint.market_bid_permille`): the gain is at least 50‰, and passes 200‰ only where the market is cheaper than the pre-emption price. Start bullion, one and a half years of coinage, is carried at par and gives no gain. The whole new coin never lands in the purse, so this is no stop under 8a's check.
- **What the purse can hold back is small and leaves again.** While a wallet is under its target the purse gives all it has. The wallets of a continent together have a target of 200,000 per 1,000,000 (`bank.state_reserve_target_permille`, default 2 × `bank_initial_reserve_share` 100‰), far above a year's gain. Above the target the court spends 50‰ of the purse a week, so with pieces on offer (and none sold back) the purse comes to rest near 20 weeks of its income. With none on offer it accumulates, as 8a says. Coins in the purse stay in the coin supply, so the path and the room do not change.
- **The court's costs.** One is paid from the wallet: the crown's jewellery and plate, W2a (`economy/treasure_demand.rs:22` `crown_purchases`, payer by `treasure.rs:164`). Nothing else the state buys is for the court (arms, roads, projects, subsidies, metal, wages are the state's). The royal house's household costs are paid from `Account::Noble` of the nation's node, its own share of income and company tax (`agents/nobles.rs:61`, `:182`); that is tax money, so it stays apart from the purse and is not touched. No new cost is added.

**Files:**
- Modify: `economy/coinage_system.rs` (`:30-52`), `agents/production/upkeep.rs` (`:340-352`), `agents/private_banks/shares.rs` (`:379`, for `Dividend` only; other kinds to the treasury stay wallet money), `agents/private_banks/lender.rs` (`:373`, the `Interest` leg), `economy/fiscal.rs` (`close_week`, `receipt_class`), `stats/journal.rs` (`TransferKind::CrownGrant`), `stats/save.rs` (`wire_enum!(TransferKind)`: 47), `stats/cash_tables.rs` (`LINES`: `(CrownGrant, "왕실 교부금", Adjustment)`)
- Test: `tests/fiscal_service.rs`, `tests/fiscal_state.rs`

**Interfaces:**
- Consumes: `Account::CrownPurse`, `Fiscal::crown`, `crown_received`, `crown_granted` (Task 2); `week_receipts`, `close_week` (Tasks 3, 6); `raw_state_excess` (Task 5b).
- Produces:

```rust
// stats/journal.rs
TransferKind::CrownGrant,   // tag 47: what the crown's purse gives the wallet, free

// agents/private_banks/lender.rs
impl LenderId { pub fn interest_account(self) -> Account; }   // a private bank: Group(g), as capital_account; the national bank: CrownPurse(nation)

// economy/fiscal.rs
/// 8a, 8b, lead's calls: gives the wallet what it is short of its target plus the arrears, as far as the purse reaches. Returns the coins.
pub(crate) fn grant_from_purse(ctx: &mut SimContext, nation: i32) -> i64;
```

The rules:

1. **Mint.** `mint` reads `mint_gain[n]` before and after `strike`; `gain = (after − before).max(0)`. Two `Mint` transfers from `Genesis`: `coins − gain` to `BankReserve(n)`, `gain` to `CrownPurse(n)`; a part of 0 makes no record. A loss is the wallet's, which paid for the metal. The extra pieces of a remint (4c D3, not built yet) are no part of this: they answer an emergency and stay wallet money as the 4c plan has them.
2. **Dividends.** `pass_on_dividends` pays a state enterprise's part to `CrownPurse(n)` where `state_account` gives `BankReserve(n)`; outside a nation it stays `InternationalReserve`. The postal bank's dividend to the treasury goes to `CrownPurse`.
3. **Interest.** `take_repayment` pays interest to `lender.interest_account()`; principal goes back to `capital_account()`. Losses stay the wallet's.
4. **The grant.** In `close_week`, per nation, after the pledge (Task 6) and before `E` and the year-end snapshot: `short = (arrears[n] − raw_state_excess).max(0)`, which is the shortfall to the target when nothing is in arrears; `transfer(CrownPurse(n) → BankReserve(n), min(short, crown[n]), CrownGrant)`; nothing is posted for 0. Added to `crown_granted[n]`. The snapshot of week 51 so sees the wallet with the grant in it.
5. **Class.** `receipt_class(CrownGrant)` = `Crown`: not tax, so not in `E`, the pledge or the room. The set classed `Crown` in `every_kind_has_a_decided_class` gains it.
6. **Figures.** `close_week` adds `week_receipts(world).crown`, the credits of `CrownPurse(n)` of this turn, to `crown_received[n]`.

A grant is wallet money once given: the next week's service takes it in A5's order, and a nation behind spends none of it (the hold).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn the_mints_gain_goes_to_the_purse_and_the_rest_to_the_wallet() {
    // bullion of nation 0 set to 100 units with cost 800 permille of par, room on the path; at the mint: Mint records to
    // BankReserve(0) + to CrownPurse(0) == the coins of NationMinted; the part to CrownPurse(0) == mint_gain[0] > 0; the part to BankReserve(0) > 0
}
#[test] fn a_loss_at_the_mint_leaves_the_purse_alone()   // cost above par: mint_gain < 0, all coins to the wallet, no Mint record to CrownPurse
#[test] fn the_crowns_assets_pay_the_purse() {
    // one dividend of a state enterprise and one repayment to the national bank: Dividend and Interest have payee CrownPurse(n), Repay has BankReserve(n);
    // then free data, 104 turns: in turn_records no Dividend or Interest has a BankReserve payee, and no Tax-class record a CrownPurse payee
}
#[test] fn the_purse_gives_what_the_wallet_is_short() {
    // wallet at target − 500 at the close. Purse 800: one CrownGrant of 500, purse 300, raw_state_excess == 0.
    // Purse 200: one CrownGrant of 200, purse 0. The set-up asserts the shortfall just before the close.
}
#[test] fn a_nation_behind_is_given_its_arrears_too() {
    // arrears 300 after the service, wallet at target − 500 at the close. Purse 2_000: one CrownGrant of 800; the next service pays all that is owed
    // and arrears == 0. Purse 600: one CrownGrant of 600, purse 0. So after every close: arrears > 0 and crown > 0 imply raw_state_excess >= arrears.
}
#[test] fn the_year_end_sees_the_grant() {
    // week 51, arrears 0, wallet at target − 500 just before the close, purse 800: after the turn one CrownGrant of 500 is in turn_records,
    // year_end_excess[0] == 0 and year_end_target[0] == wallet_of(0). The twin world with an empty purse has year_end_excess[0] == −500.
}
#[test] fn a_full_wallet_receives_nothing()              // arrears 0, raw_state_excess >= 0, purse 800: no CrownGrant record, purse still 800
#[test] fn the_grant_never_counts_in_e() {
    // two worlds, same seed; in one the purse holds coins and the wallet is under target, so CrownGrant > 0 (asserted):
    // week_net_tax of that week, receipts_year and pending are equal in both; expected == expected_receipts(E0, R, 500) at the year's end with R from tax records only
}
#[test] fn a_grant_serves_the_debt_next_week()           // a behind nation with a purse: grant at the close, next week paid_from_excess + paid_under_target rises by it, and no other payment leaves the wallet first
#[test] fn coins_are_conserved_across_purse_wallet_and_fund() {
    // free data, seed 1, state bonds on, 104 turns: assert_conserved every turn, and for every nation Σ credits − debits in turn_records, quarter-end turns included,
    // of CrownPurse == crown[n], of DebtFund == fund[n]
}
#[test] fn the_purse_is_saved_and_loaded()               // save in a week with crown > 0 and a CrownGrant in the journal: assert_saved_and_loaded; the next 5 turns equal the unsaved run
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement. Tests of Tasks 5b, 5c and 6 that assert an exact wallet balance across a close first assert `Fiscal::crown == 0`. Repair the tests the table below gives to Task 7a.
- [ ] **Step 4:** Run the tests of Step 1 and `-E 'test(/^(coinage\w*|private_banks\w*|bank_commands|consignment_bills|coin_conservation)::/) | test(/identity_tests/)'`. Expected: pass.
- [ ] **Step 5:** Report, as information and with no assertion on it, the purse and the wallet of each nation over the path at the end of years 1 and 2 of the 104-turn run. Commit.

### Task 7b: What the court buys, and whose it is

**Goal:** The court's pieces are paid from the purse. They go into the crown's stock, apart from the state's, so that C2 can sell each to its own account (**[User 12-23]**, 8b) without a migration. No sale is built here.

Spec: sections 8a and 8b; SC10. How it is today: the head of Task 7a.

**Files:**
- Modify: `economy/treasure_demand.rs` (`crown_purchases`, `buy`), `economy/treasure.rs` (`Holder` `:23-27`, `Treasure` `:30-51`, `new` `:82`, `row`, `change`, `keep`, `location`, `offer`, `cells`, the section `:275-318`), `economy/metal_flows.rs` (`:68`), `views/metals.rs` (`:64`, `:176-210`), `stats/office/metal_year.rs` (`:99`), `examples/metals_report.rs` (`:612`), `tests/common/metals.rs` (`:18-25`)
- Test: `tests/fiscal_service.rs`, `tests/metals_treasure.rs`

**Interfaces:**
- Consumes: `Fiscal::crown`, `crown_spent` (Task 2); `raw_state_excess` (Task 5b); `BankState::held` (Task 5c).
- Produces:

```rust
// economy/treasure.rs
pub enum Holder { Households(i32), Noble(i32), Crown(i32), State(i32) }   // Crown: bought from the purse; State: the nation's own
pub struct Treasure { /* as today */ pub state: Vec<i64> }                // nation × item, beside `crown`; section version 2
```

**Two stocks.** Today `Holder::Crown` is the only holder of a nation, and it stands for the wallet: its stock is `Treasure::crown`, and `location` gives `BankReserve(n)` (`treasure.rs:164`).

- `Holder::State` takes over all that `Holder::Crown` does today with the account `BankReserve(n)`: `offer`, `take_back`, `wealth`, pieces only, raw metal on the shelf is bullion. Its stock is the new column.
- `Holder::Crown` keeps the column `crown`, and `location` gives it `CrownPurse(n)` at the same market. `offer` returns 0 for it until C2: `is_sovereign` (`markets/lots/sovereign.rs:16`) and the owner codes of a lot (`markets/lots.rs:210-240`) do not know a `CrownPurse` lot yet. It holds pieces only, as `State`.
- `state` starts at 0, as `crown` does. No rule of this package fills it: from this task on every piece a nation buys is paid from the purse. A piece bought from the wallet before this rule could stand only in an old save, and those are refused.
- **Save.** `economy.treasure` is version 2, `state` written after `crown`; version 1 is refused. Both columns refuse a negative figure and raw metal.
- Every sum over the stocks takes in `state`: `metal_flows.rs:68`, `views/metals.rs:176` (`holder_kind` 3 = state, 2 stays the crown; the state's unsold pieces on the shelf count under 3), the bound `holder_kind < 3` of the yearly metal figures (`metal_year.rs:99`) becomes `< 4`.

**The purchase.** `crown_purchases` keeps its two conditions (not suspended, bullion target met) and gains two: `!held(n)` and `raw_state_excess >= 0`, the state comes first. A wallet refilled during the week can be above its target while arrears stand; the purse then keeps its coins for the grant. Budget = `permille_of(crown[n], treasure.crown_permille)` (SC10). In `buy` the lots are quoted for the **wallet** account (`location` of `Holder::State(n)`), which owns the nation's own lots, so the crown never buys what its nation offers; the payer in the `GoodsRecord` is `CrownPurse(n)`. The pieces go into `Treasure::crown` through `keep(Holder::Crown(n))`. `crown_spent[n]` grows by what was paid.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn the_court_is_paid_from_the_purse() {
    // at the bullion target, purse 2_000, a piece of a noble at 100: Purchase with payer CrownPurse(n), wallet unchanged, crown_spent == 100;
    // the nation's own piece on the same shelf is not bought; with the wallet one coin under target nothing is bought
}
#[test] fn a_court_purchase_lands_in_the_crowns_stock() {
    // State(n) holds 3 plates set by keep, Crown(n) none; the court buys one plate of a noble from the purse: Treasure::crown rises by 1 for that item
    // and nation, Treasure::state stays 3, every other row unchanged; fine_outside_coins is the same before and after.
}
#[test] fn the_two_stocks_are_saved_apart() {   // tests/metals_treasure.rs
    // 3 plates in State(0), 5 in Crown(0): after save and load both figures and the metals view (kind 3: 3 units, kind 2: 5 units) are the same.
    // Refused: a section of version 1, a negative unit in `state`, raw argen in `state`.
}
#[test] fn the_court_buys_nothing_while_the_nation_is_behind() {
    // arrears > 0 after the service, then pay_tax lifts the wallet above its target in the same week (raw_state_excess >= 0 asserted), bullion target met,
    // purse 2_000, a piece on offer: no Purchase with payer CrownPurse(n), crown_spent == 0. The same world without arrears buys it.
}
```

- [ ] **Step 2:** Run; expected: do not compile, then fail.
- [ ] **Step 3:** Implement. Search every reader of `GoodsRecord::buyer` that matches `BankReserve` and give `CrownPurse` its arm where the record can now carry it; list them in the report. Repair the tests the table below gives to Task 7b.
- [ ] **Step 4:** Run the tests of Step 1, those of Task 7a again, and `-E 'test(/^(coinage\w*|metals\w*|coin_conservation)::/) | test(/sovereign/) | test(/identity_tests/)'`. Expected: pass.
- [ ] **Step 5:** Commit.

### Task 8: The published figures and the view

**Goal:** Each nation's fiscal figures are fixed at the year's close and can be read by the client.

Spec: A10, A4 ("shown as a figure of its own"), section 8 ("each is shown").

**Files:**
- Create: `views/fiscal.rs`, `tests/fiscal_views.rs`
- Modify: `economy/fiscal.rs` (`close_week`, week 51 and turn 12), `views.rs`, `views/publications.rs` (beside `coinage`, `:200`), `tests/serde_roundtrip.rs` (`:231`)
- Not here (lead, 2026-12-22): `web/src/sim/types.ts` and the sample in `tests/web_fixtures.rs`. Package C4 adds them with the other 4c views as one web change.

**Interfaces:**
- Consumes: `FiscalYear`, `Fiscal::published` (Task 2).
- Produces:

```rust
// views/fiscal.rs
pub struct FiscalView { pub nations: Vec<NationFiscal> }
pub struct NationFiscal { pub nation: i32, pub published: FiscalYear, pub fund_now: i64, pub crown_now: i64, pub behind_now: bool }
// views/publications.rs
pub fn fiscal(ctx: &SimContext) -> FiscalView;
```

`close_week` fixes `published[n]` at the close of turn 12 and of every week 51, after `E`. The six yearly counters are cleared at the close of week 51 only, not at turn 12, so the first year-end figures cover the whole of year 0. `tax_cover` and `debt_ratio` come from `fiscal_math` with the same `service_due`, `expected` and pledge, so `debt_ratio × tax_cover ≤ 1_000_000` whenever both are shown.

- [ ] **Step 1: Write the failing tests** (`tests/fiscal_views.rs`)

```rust
#[test] fn a_nation_without_debt_shows_no_tax_cover()  // published.tax_cover == None, service_due == 0, debt_ratio == 0
#[test] fn the_view_shows_what_the_state_uses() {      // after a year's close, with a bond: published.expected == Fiscal::expected;
    // published.room == state_room(..) for one new holder, what BuyBond admits; published.service_due == state_service_due(.., &[]);
    // published.tax_cover == tax_cover(service_due, expected, 250); published.fund == fund_of(n)
}
#[test] fn the_figures_do_not_move_inside_a_year()     // turns of weeks 1..50: `published` unchanged; fund_now follows the account
#[test] fn the_sources_of_service_sum_to_what_was_paid() { // year 0 and year 1, both with service: paid_from_fund + paid_from_excess + paid_under_target
    // == Σ Interest + BondRedeem of turn_records over that year paid to holders of the nation's bonds
}
#[test] fn closed_figures_survive_a_save()             // as coinage_views.rs:46
#[test] fn the_fiscal_view_round_trips()               // serde, in views_of_a_running_world_round_trip
```

- [ ] **Step 2:** Run; expected: fail.
- [ ] **Step 3:** Implement the view with its serde derives (`#[cfg_attr(feature = "serde", ..)]`, as `CoinageView`). No file under `web/` changes.
- [ ] **Step 4:** Run the tests of Step 1. Expected: pass.
- [ ] **Step 5:** Commit.

### Task 9: The package gate, the report and the 4c plan

- [ ] **Step 1:** Run the package gate (execution file, section 1) with `fiscal\w*` added to the filter. Every failure is either in the table below and repaired, or on the known list of `Docs/superpowers/testing.md`, or a blocker.
- [ ] **Step 2:** Write `.superpowers/sdd/plan4c/task-C1b-report.md`: commits, gate output, every repaired test with its old and new assertion, the answers of Task 0, what Step 3 of Task 5c found, and the fixtures that will differ at M3 (`fixtures/build/systems.json` gains `agents.debt_service`; `fixtures/runs/*`; `fixtures/data/config_*.json` gain the two keys; turn-0 keys gain `economy.fiscal`). No fixture is re-recorded here.
- [ ] **Step 3 (Planner, not the builder):** Edit `2026-12-13-finance-4c-credibility.md` and its Korean copy: the order line of the Global Constraints (SC5); the line "State bond rules change only by spec T1 and X3" (now also this amendment); Task 1A's "read last week's `behind_now`"; Task 2A (A8's test, which this package cannot run: the emergency bill sells no bond beyond `state_room`; the bill is paid after debt service, its bond sale uses `state_room` of this plan and `raw_state_excess`, account tags); Task 3's D1 wording (SC6); Task 6's figures (the engine's `FiscalView` exists; its web type and sample are added there, in C4). Add package C1b to section 4 of the execution file.

---

## Tests and fixtures this package breaks

Found by reading; a full run of the default suite at the join may find more, and the same rule holds for them.

| Test (file:line at `a2f8606e`) | Why it breaks | Repair (never weaker) | Task |
|---|---|---|---|
| `tests/systems_credit.rs:92` `state_bonds_move_idle_money_to_short_towns` | Sells 1,000 at turn 0; the room is 0 before week 14 | Set-up calls `give_expected` so that the room is above 1,000; the test first asserts `state_room >= 1000`, then its old assertions unchanged | 4 |
| `tests/player_commands_b.rs:841` `the_player_buys_a_state_bond_and_earns_in_the_account` | Same | Same set-up and the same first assertion; old assertions unchanged | 4 |
| `tests/credibility_state.rs:40` helper `room`; `:333` `targets_follow_the_path_not_the_supply` | `state_room` has a new signature and no longer reads the path | The helper takes the new signature. The test keeps its assertion on `state_excess` and replaces the room half with: the room is unchanged when the supply grows 10% **and** rises when `E` is doubled | 4 |
| `examples/coinage_report.rs:93-113` | Uses `state_debt_limit` | Task 4 Step 3 | 4 |
| `tests/credibility_state.rs:430` and others that set `year_end_debt_ratio` by hand | None: the column and its range stay | No change | – |
| `tests/systems_credit.rs:117` `state_bonds_pay_interest_and_a_part_and_stop_while_the_state_is_behind` | With the wallet at 0 the row now also gains `overdue` | Old assertions kept (face stays 9,000, interest > 0, no new bond; the fund is 0 so the wallet still pays in the first half). Added: `overdue` > 0 and `Fiscal::arrears == interest + overdue` | 5b |
| `tests/credibility_custody.rs:276` `arrears_drain_custody_at_the_flight_pace`, `:288` `arrears_lower_the_years_figure` | They set `behind_now` by hand; the service step now writes it at the week's start | The nation is put behind for real: `add_state_bond` with a large face and `drain_wallet` each week; the test first asserts `behind_now == 1` after the service step, then its old assertions | 5b |
| `tests/credibility_state.rs:356`, `:369` (missed payment, copy at the year's end) | `:369` relies on a bond of 1e12 making the nation behind: still true. `:356` sets `behind_at_year_end` by hand after the snapshot: still read | Run them; change only if they fail, by the rule of the row above | 5b |
| `tests/common/credibility.rs:115` `served_interest`, `:139` `state_interest_to_player` | They count `Interest` whose payer is `BankReserve(!issuer)` | For a state issuer run `DebtServiceSystem` in place of `CreditSystem`, and count payers `BankReserve` and `DebtFund` of that nation. This repairs `credibility_state.rs:307`, `:446`, `credibility_custody.rs:500`, `:617` at once; their expected numbers do not change | 5b |
| Bond rows pushed column by column: `tests/common/credibility.rs:101` `add_player_bond`, `tests/credibility_state.rs:90` `add_bond`, `agents/bond_desk.rs:750` (inline) | The table has one column more | They also push `overdue` 0; nothing else changes | 5a |
| Direct callers of `resell`: `tests/private_banks_fund.rs:191` (`no bond bought back by the seller`), `agents/bond_desk.rs:721` (inline, resells for `Group(0)`) | `resell` takes the seller's row and lowers it itself | The first passes the postal bank's last row; its last assertion becomes `own_rows == 5000 - sold`, which still shows that the seller bought nothing back. The second adds the row it sells to its set-up, `add(0, group_holder(0), 100)`, and passes it; its old assertions unchanged | 5a |
| Direct callers of `raise`: `tests/private_banks_invest.rs:201`, `agents/bond_desk.rs:639` (inline) | None: both are new issues and `raise` keeps its signature | No change; run them | 5a |
| Tests that save a world with a state row that carries interest before a service step has run | The load check wants `Fiscal::arrears` equal to Σ(interest + overdue) | None was found by reading, a few may show. The set-up runs the service step or sets `Fiscal::arrears` to `state_arrears`; the check is never relaxed | 5b |
| `tests/build.rs:138` `step_without_state_changing_systems_only_advances_the_clock` | A new state-changing system | `agents.debt_service` added to its list | 5b |
| `lib.rs:56` `TURN0_KEYS`, `tests/build.rs:106`, `:129` | A new section | Key added in Task 2; the two hash tests are outside the default profile until fixtures are re-recorded at M3 | 2 |
| `tests/old_save.rs:19-148` | `agents.bonds` is version 2 | A save with `agents.bonds` version 1 is refused; add that case beside the existing ones. Existing cases unchanged | 5a |
| `tests/credibility_state.rs:230` `week_51_arrears_that_refill_the_wallet_make_a_sound_year` | If its nation holds a state bond, a quarter of the toll goes to the fund at the close of week 51 and the wallet rises by less | The test asserts `state_debt == 0` for its nation in set-up (removing the bond if the sample gives one) and keeps its exact assertion. A twin test with a bond asserts wallet rise + fund rise == the toll | 6 |
| Inline tests that assert an exact wallet balance after a tax, toll or fee (`agents/intermediation/tax/weekly/tests.rs:67-516`, `arrears.rs:328`, `merchants/system/payment_tests.rs:371-483`, `hiring/succession_tests.rs:210`, `stats/account.rs:378`, `tests/systems_finance_b.rs:272`, `tests/policy_commands.rs:98`) | None expected: the split is at the week's close, makes no second record of a tax kind, and these worlds have no state debt or no `Fiscal` | Run them; a failure means `close_week` ran without debt or without `try_get` and is a bug of this package, not of the test | 6 |
| `tests/systems_securities.rs:529` `money_totals_count_cash_where_it_is_and_deposits_only_once` | The nation's total must take in the fund and the purse | Its identity gains the two balances; Task 2's test proves a move changes no total | 2 |
| `tests/private_banks_wallet.rs:65` `state_spending_cannot_touch_custody` | Its list of payers of wages | The fund and the crown purse join custody on the forbidden side: no `Wage` record has either as payer | 5b |
| `tests/coinage_mint.rs:120` `new_coins_land_in_the_minting_nations_wallet` | The mint's gain now has payee `CrownPurse` | Per nation: `Mint` records to `BankReserve` + to `CrownPurse` == `m.coins`, and the part to `CrownPurse` == `max(mint_gain, 0)`; no other payee | 7a |
| `tests/private_banks_ownership.rs:373` `treasury_dividend_goes_to_the_wallet`; `tests/bank_commands.rs:334`, `tests/consignment_bills.rs:215`, `:298` where the lender is the national bank | Payee is now `CrownPurse` | The dividend test reads the purse in place of the wallet, same exact amount, and asserts that the wallet did not move. In the others only the payee of the `Interest` leg changes, and only for the national bank | 7a |
| `tests/metals_pieces.rs:124` `noble_and_crown_buy_each_others_pieces_only_once`, `:157` `crown_buys_pieces_only_at_its_bullion_target` | The crown's payer is the purse, the budget a part of the purse | The set-up moves 2,000 coins into the purse by a journal transfer (budget 100, as before). The same exact amounts, read from the purse where the crown pays. The lots the test offers for `BankReserve(n)` are the state's, so their coins still reach the wallet, and the test reads it, as before. The pieces bought are still read in `Treasure::crown` | 7b |
| `tests/metals_treasure.rs:75` `crown_treasure_excludes_bullion` | The account `BankReserve(n)` now belongs to `Holder::State` | It uses `Holder::State`; every figure stays. One line more: `offer(Holder::Crown(n), ..) == 0` and nothing of the crown's stock moves | 7b |
| `tests/metals_treasure.rs:350`, `tests/metals_flows.rs:73`, `:106` (30 plates kept for `Holder::Crown(0)`) | None: the column `crown` stays | No change; `tests/common/metals.rs:18` also reads `state` | 7b |
| `tests/coinage_mint.rs:303-307`, `tests/coinage_policy.rs:106` | None: the refill reads wallets, and metal is still paid from the wallet | No change | – |
| `tests/private_banks_founding.rs` two-year run (`issued_to_funds > 0`, `:182`) | State issues start at week 14 | Run it; if it fails, the set-up gives `E` as in the first row. The assertion is not changed | 4 |
| `tests/coin_conservation.rs`, `tests/credibility_properties.rs:61`, `tests/money_long.rs`, `tests/private_banks_long.rs` | The two accounts must be in every sum | Task 2 puts them in `Account::balances`, `seeding.rs` and `ledger.rs`; no test changes | 2 |
| `tests/replay.rs`, `fes-golden check`, `fes-data/tests/config.rs:36-61`, `database.rs` hash tests | Recorded bytes | Outside the default profile; re-recorded at M3 with the reasons of Task 9 Step 2 | M3 |

## Answers of the lead, 2026-12-22

Written into the tasks above.

- **Spec corrections.** SC1 to SC7 and SC9 accepted as proposed. SC5: state bond service comes before every system that pays from a wallet, and `behind_now` is this week's flag.
- **Classes (SC1).** `MiningRight` is tax. The player's `Fee` and `LobbyFee` are tax. Interest on the national bank's loans is crown income, not tax.
- **Interest on unpaid interest (SC4).** Unpaid interest bears interest at the bond's rate: the holder is made whole; default does not exist, and a delay has its price.
- **`credit.state_debt_permille` (SC6).** Kept as the on and off switch with its shipped value. No test is edited for it.
- **Order among holders.** A shortfall is shared in proportion to what each holder is owed that week, in integers, the left-over coins by the largest remainder and ties by row order (`share_shortfall`, Tasks 1 and 5b). "Last row first" was an accident of the code.
- **Bench.** None for this package; benches run only at the M3 join. The work added per turn is stated in the Global Constraints.
- **Web type.** Not here. The views' web types move to C4 as one change (Task 8).

## Answers of the user and the lead, 2026-12-23

- **SC8 (user).** The privy purse, section 8a. The purse receives the mint's profit and not the whole new coin; it is no source of debt service in Task 5b; it pays the court's pieces and fills a wallet that is short.
- **Mining and minting (user).** Section 8b: the mining right is the state's (`MiningRight` stays tax; the wallet pre-empts, holds and sells the metal; 4m P1 and 4c X3a stay), the minting right is the crown's (the mint's profit only).
- **Treasure sold (user).** The seller decides: coins from the crown's pieces go to the purse, coins from the state's metal and pieces to the wallet, and no coin carries a tag (8b). This replaces the lead's earlier call. This package keeps the two stocks apart (Task 7b); the sales are C2's.
- **A nation behind (lead's call).** The grant covers the shortfall to the target plus the arrears. Rule 4 of Task 7a.
- **The court's budget (lead's call).** A share of the purse; the court buys nothing while the wallet is under its target. Task 7b, SC10.

- **Treasure sold for an emergency (lead's call, SC11).** The purse gives the week's emergency bill what the wallet's excess does not cover, before bonds are sold. Package C2 builds it, not this one.

## Review 1: answers

`.superpowers/sdd/state-bond/plan-review-1.md` (verdict REVISE), checked against the C1 branch at `fecc7ff2`. Every item holds; none is refused, and no rule of the amendment changes.

| Item | What the plan now says |
|---|---|
| B1 | `close_week` runs before `finish:stats`. Nothing of this package posts later. Tasks 0, 3 |
| B2 | `week_receipts` reads this turn only; test over two weeks of one quarter. Task 3 |
| B3 | `start_next` and `need` go through the hold, with a test each. One more site was found: a finished project pays a stake and starting cash in `open_facility`; it now waits. Task 5c |
| B4 | `move_holding` is the one way face changes hands; overdue goes along, rounded up; a bad `overdue` is refused at load. Task 5a |
| B5 | The payments allowed before the service are listed; two more were found, both already gated (a policy loan taken by the player, the scripted coupon). Task 0 |
| S1 | Exceptions named by kind and payee. They are in the test from Task 5c on, so Task 6 repairs nothing. Task 5c |
| S2 | Service is summed per row. For new rows no bound is needed: the split of the sale is known before it, so the figure is exact. Task 4 |
| S3 | Schedule on `face − overdue`, arrears added once. Task 5a, which adds the column |
| S4 | The court also needs `!held(n)`. Task 7b |
| S5 | `turn_records` reads the archived period at a quarter's end. Tasks 3 to 8 |
| S6 | The yearly counters are not cleared at turn 12. Task 8 |
| S7 | `held` defaults to false; `debt_hold` stays in `PartialEq` and is filled at start and at load. Task 5c |
| S8 | `agents.bonds` version 1 is refused; `since` is not used. Task 5a |
| S9 | Task 7 is split into 7a and 7b |
| Notes | `i128` in `share_shortfall` and in the add-back; `bonds_paid` still counts state bonds; A8's test goes to C2 |

## Review 2: answers

`.superpowers/sdd/state-bond/plan-review-2.md`, checked against `a2f8606e`. Every item is taken.

| Item | What the plan now says |
|---|---|
| N1 | The market charges on the nation's own lots that the player bought are on list (b). Task 0 |
| N2 | Lead's call (ii): a finished project of a held nation is kept across a new year and opens after the hold; the drop stays for nations not held. The hold is tested before `opening_seed`. Task 5c |
| F1 | `allotment` takes the payee and `resale`. Task 4 |
| F2 | `resell` takes the seller's row; `raise` is for new issues only and keeps its signature. The direct callers are in the table. Task 5a |
| F3 | The shareholders of a seized facility are on the allowed list. Task 5c |
| F4 | Task 5 is split into 5a and 5b (review 3 split off 5c). The load check of `Fiscal::arrears` comes with 5b, which first writes the figure |
| Notes | Set-ups that save interest before a service: a row in the table |

## Review 3: answers

`.superpowers/sdd/state-bond/plan-review-3-fresh.md`, checked against `a2f8606e`. Every item is taken; N5 needed no change.

| Item | What the plan now says |
|---|---|
| B1 | The tag and the return are out; no seller or caller changes. The user then decided that the seller's account is paid (8b), so Task 7b keeps the crown's and the state's pieces apart. Global Constraints, Task 7b, SC11 |
| S1 | `FiscalYear` and its wire form are in Task 2 |
| S2 | `STATS_VERSION` stays 24, with the reason. Section "Decisions of this plan" |
| S3 | The assertion stands only where that nation sold, with a test of a nation over the cap. Task 4 |
| S4 | `sell_holdings` passes the row it is at; `move_holding` is capped at the row's face; the test has two rows of one issuer. Task 5a |
| S5 | The hooks are those of `DebtServiceSystem`; the assertion on `spendable` after a load is a test of its own. Task 5c |
| S6 | `close_week` returns unless all four components and services are present. Task 3 |
| S7 | Task 5b is split into 5b (service, arrears) and 5c (the hold and its spenders) |
| S8 | Added: the pledge a wallet cannot pay (Task 6), nothing owed (Task 1), the tight room with the desk's split (Task 4), the end of the hold (Task 5c), the grant before the snapshot (Task 7a). The equality and conservation runs are named as guards (Task 6) |
| N1 | The systems of `Commands` and `Lod` are on list (b); "first system of the week" is now said exactly. Task 0 |
| N2 | No rule changes. Section "Known effects" |
| N3 | Stated with its size. Task 5a |
| N4 | `saturating_mul`. Task 4 |
| N5 | Already refused: `fes-data/src/config/credit.rs:32` rejects `state_bond_weeks < 1` |
| N6 | Task 0 names the branch and the commit that carry the amendment |
| N7 | SC2 reworded: the pledge can come more than a week later, and none is lost |

## Known effects

For the balancing pass; no rule is changed for them here.

- **Behind for one week although the purse could pay.** Arrears arise at the service of week w, the purse gives its grant at the close of w, and the arrears are paid at the service of w + 1. The purse is no source of service (8a), so a nation with a full purse can still be behind for a week. When w is week 51, `behind_at_year_end` is 1 (`economy/fiscal_year.rs:41`) and the nation's fiscal score for that year is 0.

## Other lanes

- **The merchant's road toll (statistics plan).** That plan may split the merchant's road toll, booked today as `Tax` (`agents/merchants/flow_requests.rs:453`, `agents/merchants/job_trip.rs:179`), into a kind of its own. A2's list must then include the new kind: `receipt_class` puts it in `Tax`, and the set in `every_kind_has_a_decided_class` gains it. Otherwise tax income, and with it the pledge and the room, falls by the toll. `receipt_class` names every kind in its `match`, without a `_` arm, so a new kind does not compile until it is classed. Both plans add a tag: the one that lands second takes the next free tag after 46 and does not reuse the other's 47.

- **Sales of pieces and metal (package C2).** The crown sells from its own stock (`Holder::Crown`) and the buyer pays `CrownPurse(n)`; the state sells its metal and its own pieces (`Holder::State`) and the buyer pays the wallet. C2 adds the `CrownPurse` lot: `is_sovereign`, a new owner code in `markets/lots.rs:210-240` (additive, no change to what this package saves), the `CrownPurse` arm wherever a sale pays a sovereign seller, and `offer` for `Holder::Crown`; coins of such a sale are no tax and count in `crown_received`. X3a and SC11 are read with this rule: what the state sells for an emergency bill is in the wallet's excess, and what the crown sells reaches the bill only as the purse's `CrownGrant`. As the state's stock starts empty and nothing here fills it, the pieces an emergency can offer are the crown's.

## Open questions for the lead

None. The question on treasure was answered by the user on 2026-12-23: the seller decides (8b).

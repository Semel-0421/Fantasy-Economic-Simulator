# Merchant exits: build report

Branch `claude/merchant-exits-build`, cut from `claude/plan4a-impl` at `2a1840d1` with `claude/merchant-exits-plan` (`cdd16e21`) merged (`97f71a0`). Base merged again after Task 5: `37908400` (C2 joined, `332af1c7`), merge commit `38211cb`; one conflict in `engine/fes-data/src/config/fields.rs`, both sides kept. Merged a last time after Task 18: `4c60cc4f` (seasons stage 1, hex trails, facility closing). Paths are under `engine/fes-sim/src/agents/` unless they say otherwise.

## Open questions for the lead

Each with the call used meanwhile.

1. **A payment to a former partner is left out of a group's own statement.** The plan classes `PartnerDistribution` as internal, like `InternalFunding`. A capital debt is paid with this kind to a row that may by then belong to another group, and F15 repays a company with `InternalFunding` from outside. In both cases coins cross a group boundary and the statement of that group does not show them. *Answered 12-24: the plan's text stays; listed as a known gap for the client.* *Used:* the plan's text. Sector and national figures are not affected, because only the group view skips internal kinds.
2. **How long does an escrow that cannot be paid out hold a bankrupt row?** The table of design 6.2 does not name this wait. *Answered 12-24: accepted.* *Used:* `exit_wait_weeks` from the week the carriage closed; the escrow is still paid out later, each week as the exchange allows.
3. **The price of a self-buyout stayed in the stake.** *Answered 12-24: the design rules; done.* `form_company` takes off what the row's coins fell by in the buyout, the exchange fee included. Test `coins_paid_to_the_former_owner_are_no_stake` failed with a stake of 50 where 20 is right.
4. **A restart paid across currencies without an exchange, if the row's group is abroad.** *Answered 12-24: repair; done* (`merchants/bankrupt.rs::settle_start`, about 55 source lines net). The start is now paid through the week's exchange budget in full or not at all; the group bears the fee. If the exchange or the group cannot pay it, the row rests and is asked again next week. Coins above the start go back the same way; a rest worth less than one coin of the group's stays with the row and counts as its capital. In one currency nothing changes. Three new tests in `exits/dormancy/tests.rs` failed before: coins of the two currencies were 109,500 and 100,000 where 100,000 and 109,500 are right.
5. **A price bound of the seasons package fails on the merged tree.** `kept_grain_lasts_the_year` asks that grain never costs 1.5 times its base price in a year of one world (seed 42). Here it reaches 1.7. Traced to one shelf (node 18, good 1): about 194 units leave it in one week, in week 15 here and in week 27 on the base. The shelf runs empty in week 29 in both. After the early purchase less is offered each week for longer, and the price climbs. The base breaks the same bound with seed 3 (1.5, and the test asks for less), and this tree breaks it with seed 2 (2.4) but not with 1 and 3. The other half of the test, that the rule beats a year without it, holds in all four seeds on both. *Answered 12-24: trace the buyer, split the test.* The buyer in week 15 is merchant 10 of carrier company 142 on an ordinary trip: 180 units for 540 coins from its own coins, with route fee, toll and escort paid. It is no estate sale, dealer, top-up or restart. On the base the same merchant buys the same 180 units for 540 coins in week 27: only its route timing differs. No fault of this package was found. The comparison stays in `kept_grain_lasts_the_year` and passes. The bound is now `kept_grain_stays_below_one_and_a_half_times_its_base_price`, with seed and limit unchanged; it fails with 1,700 permille here (833 on the base). It stays red and is not ignored: the one known failure until M3 (user's decision of 12-24, passed on by the lead).

6. **`stock_burst_stops_credit_in_every_nation_of_the_continent` runs over the limit of 300 s.** Alone: base 270 s, merged tree 390 s, after the repair of the levy 332 s. What the samples show beyond the base is mostly checks that only the `testing` build has (`lots_owned_by`, `EmployerRows::of` and `units` compare with a full scan at each call, and bankruptcies and calls ask them more often). *Answered 12-24: its own limit; done* (`81ad9392`): 60 s × 10 for this one test in `.config/nextest.toml`; alone it takes 333 s and passes. A cut that was not made: the comparing scans of the `testing` build in `lots_owned_by` and `EmployerRows`.

## Task 0: the base

**Result: no task is unbuildable as written.** The plan's tree (`d864b8a`) is an ancestor of the base, so every anchor was mapped through the diff `d864b8a..HEAD` by script. 234 distinct places: 222 are on the same line with the same text, 10 moved, and 2 are of the builds that were then in flight and are found (below).

| Anchor in the plan | Now | Changed inside |
|---|---|---|
| `credit_system.rs:152-187` | `:300-335` | no |
| `intermediation/arrears.rs:104-128` | same lines | a group's toll arrears are paid as `RoadToll`, not `Tax` |
| `intermediation/state.rs:241-300`, `:257-300`, `:851-880` | `:245-304`, `:261-304`, `:855-884` | no (account tags 23 and 24 added above) |
| `../pipeline.rs:282-346`, `:326` | `:282-348`, `:329` | `finish:fiscal_week` (`fiscal::close_week`) stands at `:328`, before `finish:stats` |
| `../stats/aggregate.rs:478` | `:510` | no |
| `../stats/save.rs:910-921` | `:952-964` | kinds 47 and 48 |
| `../world/mod.rs:307` | `:308` | no |
| `economy/fiscal.rs:340` `receipt_class` | `../economy/fiscal.rs:340` | no wildcard, as the plan says |
| `../stats/macro_accounts/lines.rs:77` `boundary_line` | same | no wildcard, as the plan says |

**Callers of the draw** (`InternalFunding`, `fund_group_cash`, `pay_from_unit`, `pay_from_unit_with`, `fund_carriage_row`, `pay_funded_outlay`): the list of Task 8 is complete. New since the plan are only `../economy/fiscal.rs:465`, `:474`, `:484` (wallet and debt fund of a nation); they are no movement between a company and a member.

**Tags and versions.** Transfer kinds 49 to 51 are free (48 `RoadToll` is the last). Debt kinds 11 and 12 and group kind 11 are free. `agents.contracts` is at 13 and goes to 14. The statistics section stays at its version: no saved table is indexed by kind (cash tables are maps by kind code, and a new code is additive).

**Where the joined statistics must see this package**

| Place | What it needs |
|---|---|
| `../stats/journal.rs` `TransferKind`, `../stats/save.rs:952` | Kinds 49, 50, 51 with their codes |
| `../stats/cash_tables.rs` `LINES` | One line for each kind; `every_transfer_kind_has_one_cash_line` checks it |
| `../stats/aggregate.rs:510` group statement | `ProfitShare` and `PartnerDistribution` are internal like `InternalFunding`; `EstateRecovery` is not |
| `../stats/macro_accounts/lines.rs:77` | All three `None` (no production, no income) |
| `../economy/fiscal.rs:340` | `EstateRecovery` to a wallet is `Return`, so it is no tax of the week; the other two are `Unexpected` |
| `../stats/aggregate/reconciliation.rs:66` | A payment across currencies needs both legs with the same kind and a link. Conversion goes through `ExchangeBudget::convert_and_pay`, which writes both |
| `../stats/disclosure.rs:523` `add_native_cash` | `EstateRecovery` falls in operating cash, as other receipts do |
| `../stats/save/validation.rs` accrual rule | A write-off is an accrual with an amount above 0 and valid accounts; no write-off of 0 may be booked |
| `../stats/production_accounts/carriage.rs:41` | Reads `RouteFee`, `Upkeep`, `EscortFee`, `StorageFee`, `Premium`, `FxFee` of carriage by link; funding posted for a carriage keeps its links |
| `../stats/inventory.rs` `group_inventory` | Goods in an estate's record count as stock of the estate's group |
| `income` by wage kinds (`../stats/office.rs:76`) | `SurplusLevy` keeps its kind, and moves to the end of the week but before `finish:stats` |
| An own toll debt | Paid as `RoadToll`, as at the gate |

**Base tests:** `cargo nextest run -p fes-sim --all-features -E 'test(merchant) | test(intermediation) | test(contracts)'`: 314 run, 314 passed.

## Tasks

### Task 1: config keys and transfer kinds

Built: 14 keys (`fes-data/src/config/merchant_exits.rs`), kinds 49 to 51 with their classes.

- Before: compile failure only (the kinds and the struct did not exist). After: `test(config)` in fes-data 3 passed; `test(kind) | test(cash_tables)` in fes-sim 14 passed.
- Departure: `config/parity.rs` is not touched. It mirrors the C# config, and keys newer than C# (credibility, fiscal, private banks) are not in it either.
- A key at its default is left out of the effective values, as `aid.*` and `news.*` do. Otherwise the new defaults would move the data hash, which the plan excludes.

### Task 2: saved books and figures

Built: `intermediation/partnership/{records,split,figures,assets,rig}.rs`, `merchants/exits.rs`, section `agents.contracts` 14, `Dismissal.cause`, `CustodyClaim.passed`, `pending_assessment`, both books in `SettlementUndo`. Nothing uses the figures yet.

- Before: compile failure only (modules missing). After: 370 of 370 for `partnership | contracts | tax | merchant | intermediation | old_save`.
- Debt kinds 11 and 12 are added here already, because the test of own debts needs one; Task 3 writes them.
- `Firm` holds the whole `Simulation`, not only its context, so that later tests can run steps. It uses rows of the start world, because other tables are indexed by row.
- `deposits` is `prepaid` alone. `refund_once` sets `prepaid` to 0 before it records the `AdvanceRefund` debt, so subtracting that debt would count it twice.
- Damages of a contract that is still open and not recorded anywhere are not counted; its delay penalty is (`terms.penalty` less what is paid), and claims of closed contracts are.
- `CompanyTaxLedger::read_extension` takes a flag instead of a version; branches for sections 2 to 13 are gone. Tests that read old layouts now round-trip the same state in section 14 with the same assertions.

Load rules added, and why the engine cannot break them:

| Rule | Writers |
|---|---|
| A stake, account, form or debt names an existing row or group | Rows and groups are never removed; a retired group keeps its row |
| Amounts of the records are not negative, `outstanding` above 0, share 0 to 1000 | To be confirmed by the writers of tasks 8 to 14 (each task below says so) |
| `since`, `made`, `taken_over` and the weeks of an exit record lie in 0..=turn | All are written with the current turn; `restart_from` may lie ahead and is only not negative |
| `passed` lies in 0..=what is unpaid of the claim | Written only by the takeover of Task 13, from `remaining()` |

### Task 3: own debts are debts

Built: `merchants/exits/own_debts.rs` (`debt_ages`, `collect_own_debts`, `write_off_own_debts`), `PayRank`, `rank_of`, `on_own_account`, `list_bankrupts` in `merchants/exits.rs`, `pay_own_operating_cost` in `job_coins.rs`, `JobState.debt_age`. The test rig of one row on its own account is `merchants/exits/rig.rs` (`Solo`).

- Before: compile failure only (module missing). After: 431 of 431 for `own_debts | merchant | arrears | payment_tests | severance | carriage | custody | intermediation | partnership | contract | old_save` and the integration modules `merchant_sales`, `requests_merchants`, `systems_merchants`; the last small change was checked with 312 of 312 of the same list without `intermediation`.
- `negative_cash_weeks` of merchants stays a saved column, is written 0 and read by nobody (no layout change). `scratch.bankrupt` is gone.
- Departure: the two other places where a row on its own account left a route fee as a note only, `job_facility.rs` `facility_route_fee` and the trade route fee in `job_trip.rs`, are debts now too. Spec 6.1 says "upkeep and route fees" without exception. The journal accrual is the same as before.
- Departure: debts an employed row still owes itself (severance tax) stay with `collect_arrears`, and its age is 0: an employed row is never bankrupt by its own debts. The kinds only an own-account row can have are served by the new pass whoever employs the row, because no other pass knows them.
- `the_age_decides_whether_a_row_lasts_a_trip` stands in `system/payment_tests.rs`, next to the job rig it needs.
- Repaired tests keep their assertions. `collect_toll_arrears` of the tests runs both passes. `merchant_below_zero_cash_is_replaced_at_home` runs one more week: the first unpaid upkeep has the age `weeks` only that many turns later. The two tests that set a count of weeks set a debt of that age. `group_that_would_not_last_the_trip...` checks that the debt is paid where it checked that the count is 0.
- No load rule added.

### Task 4: the estate

Built: `merchants/exits/estate.rs` (records, `open_batch`, `take_shelf_lots`, `store_goods`, `note_receipt`, `pay_estates`, load rules), `estate/payout.rs` (how receipts are paid), group kind 11 `KIND_MERCHANT_ESTATE`, `MarketStore::transfer_to_estate` and `move_storage_account`, `CargoLot::without`. `pay_estates` runs each week after the rows have paid their own debts and before the bankrupts are listed.

- Before: compile failure only (module missing). After: 14 of 14 of `exits::estate`; 642 of 642 for `estate | lien | storage | inventory | merchant | contract | old_save | private_banks | metal | hiring | cargo` with the integration target. After that run only the tests changed, and one loop of `payout.rs` was flattened for clippy; `exits::` and `term` ran again (22 and 180 passed).
- A sale inside a job is tested in whole weeks, not by one call for each job: half the markets hold pledged goods of the estate, and every coin that reaches it must have a receipt. The buyers seen include households, merchants and facilities; `lod.mode = 2` covers the flows.
- Departure: `book_recovery` of the plan is not built. `book_loss` now returns who bore the loss and how much, and the claim keeps these shares (`EstateClaim.bearers`). A recovery is split by them and paid as coins: to the capital account of the bank and to the holders of the time deposits. Their deposits may have ended by then, so the principal of a deposit is not raised again.
- Departure: a `Receipt` keeps units, price and what was left after charges, not only the amount. Without the units the estate cannot tell which sales took pledged units.
- Departure: two more places see an estate. `metal_flows.rs` counts goods it keeps off the shelf (else the metal balance breaks), and a household purchase from abroad (`pricing/foreign.rs`) notes its receipt too.
- A claim in another currency is paid through the exchange. When the exchange is out of coins, the rest of the receipt waits; no junior claim gets it. What is too little to buy one coin stays with the ended estate's group (at most a few coins) and is paid out by its next batch.
- An ended estate keeps its record, without batches, so that the row's next bankruptcy uses the same group.
- Coins that come from outside a sale go to the newest batch. Task 5 decides this for the bills and capital debts an estate collects.
- `intermediation/tax/scope.rs`, `economy/national_credibility.rs` and `world/mod.rs` needed no change: an estate is in no list of taxed kinds, and `group_buys` asks `blocks_new_business`.

Load rules added, and why the engine cannot write a state that breaks them:

| Rule | Writers |
|---|---|
| The row exists; its group exists, has kind 11, and no other row has it | `open_batch` is the only writer: it adds the group and the entry together. No code changes the kind of a group of kind 11, and rows are never removed |
| Batch weeks rise and are not after this week | `open_batch` adds a batch only when the last one is older than this week |
| The owner of a batch is -1 or a group | It is copied from `AgentTable.group`; groups are never removed |
| Every claim is open, its currency exists, bearers have shares, liens have units | `settle_book` drops the rest at the end of each payout. The writers of claims come in Tasks 5 and 6; to be confirmed there |
| A listed lot that is still on a shelf belongs to the estate | `take_shelf_lots` and `shelve_lot` list only its own lots, and sequences are not used twice. No transfer of titles starts from an estate |
| Stored goods name a batch that exists; an ended estate holds nothing | `end_if_empty` removes the batches, all together, only when no goods, lots or receipts are left |
| A receipt has no negative part, and its price covers what was left | Charges are taken out of the price; a part that waits is written with both equal |

### Task 5: bankruptcy completes

Built: `merchants/exits/liquidation.rs` (`settle_bankruptcy`: sale of cargo, free shelf lots and vehicle, payment by rank, write-off, the rest to the estate), `estate::fill_batch`, `own_debts::{pay_rank, open_claims}`, `custody::settle_rank`, `bank_npc::take_from_merchant`, `credit::{end_bills_of, pay_ended_bill, write_off_bill}`, `contract_system::close_supply_of`. `go_bankrupt_all` takes `(row, cause)`. Only a journey and goods of others on the row can hold a bankruptcy up now (Task 6 ends both).

- Before: compile failure only (the code was written first here). After: 146 of 146 for `bankrupt | insolvency | custody | exits:: | carriage`; clippy 0. Wide run with the integration target (`+ merchant | credit | consignment | contract | bank_ | seizure | hiring | tax`): 530 run, 526 passed; two of the failures were tests still to repair (both repaired since and in the 146), one is the known `foreign_foreclosure…`, and `stock_market::stock_burst…` stopped at the 300 s limit while the machine ran four full-scale worlds at once. Run again with little beside it: passes in 233 s, and in 197 s on the base alone. Integration files `consignment_bills`, `systems_merchants`, `merchant_sales`, `requests_merchants` and that test: 47 of 47.
- Seventeen tests in `exits/liquidation/tests.rs`: the ten of the plan, and unsold cargo pledged to the loan, an advance paid before taxes, a capital claim of the row, rank before age, offer of free shelf lots.
- **Departure, V44 ranks.** A row on its own account does not pay wages or operating debts its former company still owes for it: `RowPayer` asks for the employer, and there is none. So rank ② and ⑥ of "a group owes for this row" is empty at a bankruptcy; those debts stay the company's (V52). Unchanged code.
- **Departure, V44 test.** `bankruptcy_payments_follow_v44…` now runs `custody::close`, which a forced release runs (the second of the plan's two ways), with the same assertions. The other tests let the row leave the carrier.
- **Departure, vehicle tax.** A bankrupt has no company taxpayer, so no disposal can be booked at a bankruptcy. The assertion "50 disposed once" is kept on a member's vehicle; a second test follows the bankrupt's cart to the estate.
- **Departure, title index.** The plan rebuilds `BankruptTitles` after each settlement. It is not needed: the titles that move are of the row just settled, and no later row in the pass asks for them. The check against the full walk (feature `testing`) stays.
- Cargo abroad is sold only as far as the exchange can settle; the rest goes to the estate. Own shelf lots abroad go to the estate unsold.
- Cargo no dealer takes keeps the loan's lien (`StoredGoods.pledged_to`), so its later price pays the loan first.
- A supply contract closes at once. What the row holds of an advance becomes its `AdvanceRefund` debt (rank ③). Goods under way keep their title and are settled on arrival. A debt others owe the row stays with the row.
- Capital others owe the row passes to its estate, is collected as `PartnerDistribution`, and pays the newest batch. The rest of the bills it holds: production code never writes a held bill (`BillTable`), so there is none to pass on.
- The tolls of a row's carriage are liquidated with its company (`LIQUIDATED` includes `Toll`).

Load rules: none new. The rule of Task 4 on claims is confirmed: `EstateClaim::new` is called only with an open amount above 0 (`settle_claims` lists `remaining > 0`, `open_claims` reads open debts, `end_loan` and `pay_lenders` ask for more than 0), in a currency of the debt; bearers come from `book_loss`, which lists positive parts; liens come from pledge fills with units above 0.

### Task 6: every wait ends; dormant rows

Built: `exits/dormancy.rs` (`is_dormant`, `rests`, `note_bankruptcy`, `try_restart`, `enter_dormancy`, `end_dormancy`, `revive_dormant`) and `exits/waits.rs` (`wait_is_over`, `end_held_arrivals`, `custody_wait_ends`, `end_wait`, `hold_client_goods`). `recapitalize` is split: the bankruptcy (event, statistics, trait score) comes at the settlement, the start (coins, new trait, memory) when the group pays. A dormant row does no trip, upkeep, credit, bankruptcy, flow, supply contract, vehicle order, association fee or merchant wage.

- Before: compile failure only (the code was written first). After: 531 of 531 (`bankrupt`, `dorman`, `insolvency`, `custody`, `exits::`, `carriage`, `hiring`, `agency`, `membership`, `vehicle`, `systems_merchants`, `requests_merchants`, `merchant_sales`, `consignment_bills`, and the joined `credibility*` and `fiscal_state`), then 10 of 10 `dorman | generation` after the trait score change; clippy clean for all targets.
- **Departure, custody of client goods.** The plan lets `CustodyLedger::valid` and `valid_carriage_title` count an estate's units as still held by the contract. Built: when the wait ends, the units leave the contract's custody as returned (`CarriageReturn.*_returned`, `agency_shelf.returned`) and are the owner's goods in the estate. The two validators stay as they were and hold; nothing reads the goods in two places. The contract's claims (damages, delay) were already made when it closed.
- **Departure, transfer.** No code moves an own-account row from one group to another except a hire, a formation and a release. The week's `revive_dormant` reads the row's present group, so a transfer would end dormancy the same week; a test changes the group to show it. The restart wait holds there too.
- A hire and the formation of a company end dormancy at once.
- **Escrow.** A closed carriage whose escrow cannot pay out (exchange short) held a row without an end. It now holds it for `exit_wait_weeks` from the closing week, and `retry_escrows` goes on paying afterwards. The design's table does not name this wait; see open questions.
- **Held arrivals.** The wait ends for every row, not only a bankrupt one, as the plan's text says. A healthy row then gets an estate that only keeps the load. The load waits for room at the market it had reached (shelf, then a warehouse there); goods of a contract go to the nearest reachable room, as custody returned them before.
- A row that is dormant keeps its old association until it is hired.
- A row whose settlement still waits signs no supply contract as a party and orders no vehicle any more (`rests` covers both states).

Load rules: none new. Not added: "a dormant row stands at home" and "a dormant row has no employer". Both hold in the code read (`enter_dormancy`, `mark_hire`, `form_company`), but a facility or a group can change around the row without this package's code, so the proof would not be complete.

The yearly trait score leaves dormant rows out: they would count as survivors of a trait without coins.

### Task 7: loans and bills end

Built: `exits/credit.rs` (`overdue_rows`, `Refusals`, `may_take_credit`, `note_credit_loss`), `exits/dealer_sale.rs` (the sale to the dealer where a row stands, moved out of `liquidation.rs`), `step_down_vehicle(s)`, `BankruptcyCause::{Loan, Bill}`, and the seizure abroad (`Bank::seize_abroad`).

- Before: compile failure only. After: 343 of 343 (`exits::`, `bank`, `secured`, `credit`, `consignment`, `systems_banks`, `insolvency`, `systems_merchants`, `loan`, `vehicle`, without `stock_burst`), 100 of 100 again after a last clean-up of `bank_npc.rs`; clippy clean for all targets.
- `credit_overdue(row)` of the plan is the map `overdue_rows`, because its callers ask for all rows of a week.
- **Seizure abroad** sells to the dealer, converts into the row's currency through the exchange (the row bears its fee, as in the bankruptcy) and gives the bank no more than the loan. What one unit brings above the loan stays with the row. If the exchange cannot take the price of one unit, nothing is sold. The domestic seizure is unchanged.
- **A wagon that steps down** is sold for the wagon's bid and the row then has a cart: one step, as the yearly wear does it. The step happens in the week the age is exactly `bankrupt_weeks - 2`.
- The wait after a loss also starts when a bill without recourse is written off ("a row whose loan or bill was written off", design 7.3).
- An employed row with a bad loan or bill is not listed; Task 13 marks it for dismissal.
- The listed tests of the plan's table (`bank_npc` tests, `consignment_bills`) pass unchanged; none leaves a recourse bill open for more than 13 weeks.

Load rules: none new. `credit_lost_week` has one writer, `note_credit_loss`, which sets the current week; the rule of Task 2 (a week from 0 to the current one) holds.

### Task 8: one function moves coins

`partnership/purse.rs` holds `Purpose`, `MemberPurse` (the world and the detailed job), `move_coins`, `book_move`, `credit_freight` and `tagged_debt_ended`; `JobState` carries the partnership book. Failing first: a compile failure (the module did not exist). After: 425 of 425 (lib purse, hiring, custody, payment, carriage, relocation, arrears, tax, payroll and the integration tests with those names); no old assertion was changed.

Departures, each inside what 5.4 says:

- **Two postings only within one currency.** A row that pays a debt of its company in a currency the company does not hold still pays the creditor itself (`pay_from_wage_currency_rows`, `pay_from_estate`), and the payment is *booked* as a movement to the company, as 5.4 says for such helpers. A posting row → company → creditor would put coins of one currency into an account of another.
- **A linked wage is neutral for the worker.** The company's coins (or other rows') reach the carrying row as `Capital` and leave it for the households as `CapitalReturn`. The plan's table names the first two steps only; without the last the wage would lower the profit of rows on a carriage and of no others.
- `credit_freight` takes the company and the units carried, and splits itself. Today a contract, detailed or aggregate, has one carrying row (`detailed_carriage[&id].row`; the loader refuses another in `Shipment.carrying_row`).
- `own_called` books the row's side and the stake's side apart, for Task 9's calls across currencies.
- Agency claims (`Consignor`) name a row as damages do and are booked alike: `claims_on` already counted them in D.
- `CargoProtection` has no caller: the premium and guard orders keep their preview and exchange (`fund_protection`) and book nothing, which is what the purpose says.

Non-negativity (Task 2's open rule): every subtraction in `book_move` and `own_called` stops at 0, additions take coins that moved, so no writer here makes a negative amount.

Search of Task 0 again: `InternalFunding` between a company and its member is posted in `move_coins`, and by an exchange or with a carriage link in `hiring.rs` (linked wage), `custody/payment.rs` (`fund_wage_from_row`) and `job_freight/payments.rs`, each followed by `book_move`. The others are Z only (`dispatch.rs`, `market_load.rs`), the opening sweep, the closing sweep (Task 15), protection, own debts and the state fund.

Readers of Step 4, none changed:

| Reader | What it adds up | Why a member's own coins may stay in it |
|---|---|---|
| `opportunities.rs` `for_row`, `group_trade`, `group_freight` | The coins of the row that would trade, plus the company's | The row spends its own coins on its own trade; the company's part is an outlay to the row, never a call. `cash -= working spent − row's own` takes only company coins |
| `opportunities.rs` `group_working_cash` | Company coins less its debts | No row's coins |
| `relocation/forecast.rs` | The same functions with projected rows | As above |
| `relocation.rs:225-233` | Coins that move along, for the length of the move and the reserve | Each owner's coins are carried under its own account; ownership does not change |
| `contract_system/signing.rs:83` | Ranks a company by company coins, a row on its own by its own | Never adds the two |
| `succession.rs:198`, `:246` | The founder's coins for its own buy-out | They are the founder's |

### Task 9: The call

- **Built:** `partnership/call.rs`: `call_members`, `callable`, `pay_from_holders` / `call_holders` (rows of a currency the company does not hold) and `Funding`, which says where a group's missing coins come from: `Own` (spin-off service) or `Rows` with the pass's row index and the debts the pass holds outside the table. All payment passes (payroll, toll and operating arrears, company tax, relocation upkeep, custody estate) pass their detached debts. `payable_without_reserve_limit` uses `callable` for a company with accounts. `cash_after_senior` and the spin-off payment use company coins only; the scan `positive_row_cash` had no other user and is removed with its test column.
- **Tests:** failing first was a compile failure (`call.rs` did not exist). `test(call) | test(hiring) | test(custody) | test(tax) | test(partnership) | test(succession) | test(arrears) | test(relocation)`: 208/208; with payroll, carriage, estate, own debts, labor, facilities and the integration binary: 425/425. clippy 0.
- **Repaired tests:** none needed. The two succession tests the plan names already hold their coins in the company. Existing tests without accounts keep today's draw and are unchanged.
- **Departures:**
  - `taken` is a field of `Funding`, not one more parameter (clippy's limit of 7), and `(company, currency)` is a pair.
  - An estate of a company with accounts calls all its members, not first the row that is settled. A company without accounts keeps today's row-first path.
  - The wage of a row on a carriage passes through its hands. Only the coins of the call are booked, so the row's account ends as after a plain payment (`a_wage_on_a_carriage_is_a_plain_call`).
  - More tests than planned: `what_can_be_called_is_what_a_call_brings`, `an_estate_calls_all_members`, the carriage wage.
  - The test rig took the player's own row as first member; it now takes free NPC rows.
- **Non-negativity (Task 2's table):** the call writes only through `book_move` / `own_called`, whose subtractions stop at 0; every draw is capped by the row's coins, A or K*, all at least 0.
- **Cost:** the figures are read once per unpaid debt of a company with own coins in its rows; to be measured in Task 18.

### Task 10: Stakes at entry

- **Built:** `partnership/entry.rs`: `found_partner`, `enter_hire`, `may_enter`, `leave_book`, plus `brought`, `brings_something` (the test of `may_enter` for a company that does not exist yet) and `is_partnership`. The opening, a company formed later, a completed hire and a release into a trading company or carrier write the accounts. `finish_exit` ends them.
- **Tests:** failing first was a compile failure. entry, succession, opening, contracts, partnership, lifecycle, rollback, estate, hiring, custody, payroll, carriage, purse, relocation, intermediation, freight, tax and the integration binary: 487/487. clippy 0. No old assertion changed.
- **More than planned:** `an_opening_world_starts_even` builds the real world: every member row has an account and every company starts with G = 0.
- **Departures:**
  - A release can hand a row to a trading company or a carrier (its former group, or a buyer). The plan names no account for that; such a row enters as a paid hire. A receiver of that kind that would get a row of negative worth is passed over, as for any hire (`may_enter`).
  - A row of negative worth is refused as a role twice: when roles are planned and, because the annual tax is paid in between, when the annual windows close.
  - The refusal applies only to trading companies and carriers. A direct hire has no stake and is hired as today.
- **Non-negativity (Task 2's table):** S, S0 and A are written with `max(0)`; K, F, X, `stalled`, `idle` start at 0; `share` comes from a key checked for 0..=1000; `since` is the turn.

### Task 11: Settlement and payout

- **Built:** `partnership/quarter.rs` (`settle_members`, `pay_out`), `partnership/desk.rs` (`Desk`: the world with the week's exchange budget, coins between a company and its rows in both directions), `partnership/week.rs` (`company_coins`, `weekly_wages`). `apply_opening` settles before everything else (F11) and pays out between the settled companies and the completed hires; the snapshot of the opening also covers a company with members.
- **Tests:** failing first was a compile failure (the module did not exist). After: the 18 tests of `quarter_tests.rs`, `a_repeated_opening_settles_once` in `rollback_tests.rs`, and with every neighbour (hiring, partnership, exits, estate, tax, payroll, custody, relocation, intermediation, freight, opening, stats, the integration binary) 757/757. clippy 0.
- **Departures:**
  - `settle_row` takes the desk and the row's assets, not the context.
  - Fees of an exchange, which 5.6 and 5.7 leave open: the row pays on what it settles or returns, the company on what it owes the row (F), the partner on a payout. A fee is a cost of the row's trade, so across currencies `coins + F = A + K + D` is off by it until the next settlement.
  - What the exchange cannot move of the company's part stays in the row as A.
  - An expected tax refund (`tax_due` below 0) is not payable.
  - Spare capital above W returns at every opening, turn 0 included.
- **Repaired tests, each assertion kept or made stronger:**
  - `lifecycle_tests.rs`, `facility_regime_tests.rs`: the fixtures clear the start world's partnership book (`without_members`), since they move rows by hand and would leave stale accounts. They test wages and taxes, not stakes.
  - `succession_tests.rs` `a_spin_off_claim_is_not_a_stake`: compares the account apart from returned capital, and the stakes.
  - `wholesale_consumption_tests.rs`: settles the members before it clears the journal it reads.
  - `opening_wholesaler.rs`: the members' returns come before the retail payments; the test receives them by name.
  - `write_guard_tests.rs` skips `/tests.rs` and `/rig.rs`, which compile only under `cfg(test)`. The guard had failed on this package's test files since an earlier task and was not in the filters run then. It reads all of the package's production code.
- **Non-negativity (Task 2's table):** K rises by a profit less what left; A and F fall by a minimum of themselves; A rises by a part of at least 0; X is `max(0, ...)`; a capital debt falls by at most what is outstanding and is removed at 0.

### Task 12: Top-up, vehicle, relocation

- **Built:** in `partnership/week.rs` `close_merchant_week` (called in `finish_turn` after the operating arrears), `plan_top_ups`, `top_up`, `vehicle_delivered`, `vehicle_sold`, `convert_accounts`; `merchants/steps.rs` with the trait `RowSteps`: `is_stepped` is one rule, read by the detailed job (from its detached columns) and at the end of the week (`WorldSteps`, from the world). `reach` and `cost_with_fee` moved to `economy/settlement/exchange.rs`, since the plan, the desk and the own debts use them.
- **Tests:** failing first was a compile failure. The plan's eight tests, plus `rows_are_filled_in_order_until_the_coins_end`. After, with the neighbours and the integration binary: 992 of 998; the other 6 are the repaired tests below, 6/6 after the repair. clippy 0.
- **Departures:**
  - `plan_top_ups` follows the company's free coins itself, row by row, so `top_up` posts the plan and does not read the free coins again. Marks and top-up see the same sums.
  - A top-up across currencies: the row gets the sum of the plan, the company pays the fee on top. The free coins fall by both.
  - A row that moves home or waits as a courier (`row_is_committed`) gets no top-up: its coins would be left in the old currency.
  - `convert_accounts` takes `(rate, currency)`. The fee of a row is its wallet at the rate less what it received, so the rounding of the pro-rata share is the company's too.
- **A fault of the base repaired on the way:** the ordinary coins of a moving row that were not in the wallet (received after it was packed) changed their currency at 1:1 when its home moved. `pack_late_coins` puts them in the wallet before the exchange, only when the currency changes. Covered by `a_relocating_company_keeps_its_figures`.
- **Example 12** between order and delivery: `profit()` of the row is -100 (the reserve is Z, not coins), as the figures of 5.3 define it; K* stays 100, so nothing is lost at an opening in between.
- **Repaired tests.** The week now also ends with top-ups. No assertion is weaker.
  - `wholesale_consumption_tests.rs` clears the start world's partnership book instead of settling it first.
  - Three in `stats/aggregate_tests.rs`, one in `aggregate_tests/escrow_tests.rs`: they compare the whole journal of a week they post by hand, so the start world has no members (`without_members`).
  - `regional_tests.rs` `claims_are_the_figures_of_each_bank` needs a listed share after 30 weeks. With members the start world has listed none by then; the test is about banks, so it runs without members.
  - `opening_wholesaler.rs` also receives the top-ups after the retail, and now checks that there are as many payments as sales.
- **Non-negativity (Task 2's table):** A = `max(0, A - x)` and the rest is added to F; a sale adds coins that moved; every converted sum is a sum of at least 0 times a positive rate.
- **Load rules:** none new.

### Task 13: Marks

- **Built:** `partnership/marks.rs`: `mark_members` (counts, then causes), `count_weeks`, `mark`. `close_merchant_week` marks before it tops up. `update_dismissals` keeps a mark through a week without a payroll pass and only starts the count of missed wages again.
- **Tests:** failing first was a compile failure. The plan's nine tests, plus `a_week_that_ends_full_is_no_stall` and `a_mark_over_a_missed_wage_keeps_the_count_and_the_first_cause`. All of `partnership::` and `hiring::` with the repaired tests of Task 12: 137/137. clippy 0.
- **Departures:**
  - The code is in its own file, not in `week.rs`.
  - The loss mark also needs L > 0. Without upkeep W is 0, and `L >= limit × W` would dismiss every member at a loss of 0.
  - A week on the road, with a request, with a load, or on a company's move sets both counts to 0. A wait (6.2) and a week that is not stepped leave them as they are.
- **Changed test:** `the_ceiling_stops_capital` (Task 12) gives the row goods for its capital; without them its loss would now mark it before the top-up.
- **Non-negativity (Task 2's table):** `stalled` and `idle` are set to 0 or raised by 1.
- **Load rules:** none new. A mark sets `trigger` and `last_week` to the same week, which the rule `trigger <= last_week` allows; `weeks` may be 0 with a trigger, as after a paid week today.

### Task 14: A member leaves

- **Built:** `partnership/leaving.rs`: `settle_leaving` (return of A, the company's debts, C + K* against h), `take_over_debts`, `owe_capital`, `owe_shortfall`; `Leaving` prices the part the receiver pays for. `MarketStore::move_titled` and `free_lots` in `lots/succession.rs`; the owner index keeps a seller's cells where it still has a lot. `pass_company_tax_allotment` in `tax/allotment.rs`. `release` settles a member with an account before it asks the receiver to pay, always under the checkpoint when it is not forced.
- **Tests:** failing first was a compile failure. The plan's 21 tests, plus `a_debt_of_the_company_to_the_leaver_is_set_off`, `a_capital_debt_taken_over_is_due_from_now` and `a_passed_part_of_a_tax_debt_leaves_the_attribution`. With the neighbours (partnership, hiring, exits, tax, custody, lots, rollback, stats) and the integration binary: 746 of 747; the one failure was the new severance test's fixture (no tax period), repaired and run again with `partnership::`: 128/128. clippy 0.
- **Departures:**
  - The last member of a company does not settle this way yet; Task 15 builds that path.
  - Goods aboard stay with the leaver. Only free shelf lots are handed over, since `move_titled` names shelf cells. What cargo would have paid is taken over as debt or sold with the row.
  - The delay penalty of a contract still open stays with the company: it is a term of the contract, not a debt that can change its debtor.
  - Of a tax debt taken over, the part leaves the company's allotment record. What the row pays of it goes to the treasury alone, without the nobles' share.
  - A row whose holding is below 0 has no price: nobody pays for it.
  - `row_transfer_values` also deducts the capital debts a row owes, except to the company it leaves.
  - The company's weekly payment passes have called the members before the opening; step 2 pays from the company's own coins only.
- **Example 8 and the taking order:** by rank, then age, then creditor.
- **Non-negativity (Task 2's table):** each part taken is at most what is open and is subtracted from it, a debt at 0 is removed; `passed` grows by at most `remaining()`; a new capital debt is written only above 0; A returns at most A.
- **Load rules:** none new. The states of examples 8 and 17 are saved and loaded in their tests. The rule that a tax debt equals its recorded arrears holds because both fall by the same coins.

### Task 15: Last partner, successor, retained company

- **Built:** `partnership/closing.rs`: `name_successor`, `property_above_debts`, `uncovered`, `pay_retained`, `retained_company_of`, `pass_company`, `Heir`. `leaving.rs`: `hand_over` (the last member of a company that cannot close pays in coins and lots), `may_receive`, and one `Reach` for "how much is taken over" in place of the two copies. `close_with_member` and `retry_estate` ask no receiver to pay when the company has accounts; the unpaid debts pass, only the spin-off claim is written off. `estate.rs`: `inherit_claims`, `inherit_goods`, `pass_estate_claims`. `CargoTable::take_company_stock`. `finish:retained_companies` in the pipeline.
- **Tests:** failing first was a compile failure. The plan's 13 tests, plus: stored goods join the estate, a toll passes with its dispatch, a spin-off claim does not pass, a lost claim passes in the former partner's estate, a successor that leaves others owes no older capital debt, late capital is the receiver's own. Neighbours 441/441; integration (supply, save/load, conservation, systems, merchants, requests, banks, full_run) green after the two repairs below. clippy 0.
- **Found by the integration tests:**
  - The typed undo of a closing did not hold the records of contracts with a toll; a passed toll changes its debtor there. `SettlementUndo` keeps them now.
  - `systems_finance_c::every_group_joins_the_richest_open_guild_or_company_when_all_join` failed since Task 6 (it fails on Task 14's commit too): a dormant row does not join. The test now asserts that. It had not been run for Tasks 6 to 14, so other integration files outside the lists named here may hold the like; the full suite decides.
- **Departures:**
  - Table of broken tests: "v50 with an account: the row gets 30 as before" contradicts F16. Built is F16: the company's coins pay the spin-off claim after ranks 1 to 4, the row gets nothing, the rest is written off. Rows without an account keep today's tests and path, unchanged.
  - `collect_arrears` still pays a retained company's tolls: the payment by rank has no rank for them.
  - The commit moves titles; for a bankrupt heir also what lies in warehouses in the company's name, which waits as stored goods.
  - Several older capital debts share the limit by what is owed.
  - A capital debt of the company to its own heir ends without a payment.
  - "Bankrupt after the week it left": a bankruptcy in the same week counts as after, since members leave at the opening.
  - An heir that is bankrupt again in the week of the closure shares that week's batch, because batches have ascending weeks.
  - A last member with an account whose company is retained goes to a private enterprise, never to another partnership, because the rest may still pass to it.
  - A forced leaver joins another partnership only if C + K* is not below 0.
  - `row_available` refuses a row of a retained company, so it founds no company either.
- **Capital debt paid late:** if its creditor works for another company by then, the coins are its own capital there; before, they would have counted as profit to share.
- **Non-negativity:** each passed part is at most what is open; a share of the limit is at most the debt; S and S0 of a successor are 0; a claim enters an estate only above 0.
- **Load rules:** none new. States of examples 8, 15 (row and estate), 16, the taken-over debt, the F15 claim and the spin-off write-off are saved and loaded; a retained company closes the same after a load.

### Task 16: The levy

- **Built:** `labor_market::levy_surplus` in place of `LaborMarketSystem::pay_wages`: it lists what each row owes, pays it as before (nations pooled), and lowers K of a member by what left it (`Purpose::Levy`). `finish_turn` calls it between the operating arrears and `close_merchant_week`, also without contracts.
- **Tests:** failing first was a compile failure. The plan's 5, plus `the_companys_capital_is_not_levied`. Neighbours 197/197; integration (levy, labor, conservation, fiscal, replay, save/load, pipeline) 163/163 after the levy's place no longer tied `close_merchant_week` to a world with no nodes. clippy 0.
- **Repaired:** `systems_finance_a::rich_merchant_pays_wages_scaled_by_employment` calls the levy itself instead of the labor system; its figures are unchanged. For that the function is `pub`, not `pub(crate)`.
- **Departure:** `book_move` and not `move_coins`: the pooled payment posts the coins, so only the book follows.
- **Non-negativity:** the levy is at most min(K*, coins) and K* is at most K.
- **Load rules:** none new.

### Task 17: Counters and properties

- **Resumed:** the session stopped on the usage limit with the counters uncommitted in the working tree. They were finished, not discarded.
- **Built:** `stats/merchant_exits.rs`: `MerchantExitStats` (section `stats.merchant_exits`, version 1), `Bearer`, `ExitSnapshot`, `exit_snapshot`, `members_without_account`. The engine counts where the thing happens: `merchants/bankrupt.rs`, `exits/{dormancy,liquidation}.rs`, `exits/estate/payout.rs`, `hiring/{lifecycle,succession}.rs`, `custody/payment.rs`, `partnership/{call,quarter}.rs`.
- **What the counters mean:** coins are summed in the currency they were owed or paid in, without an exchange. A bankruptcy counts when it is settled, a dismissal when the row leaves. `calls` are the partners' own coins only (step 4). `distributions` are profit only; capital debts are not in it. A claim that ended at a bankruptcy counts as written off in full, and what the estate pays on it later counts as recovered.
- **Property test** (`partnership/property_tests.rs`): 64 seeds of 40 steps on `Firm`, about 13 s with the broken rules. A step is one of: earn, lose, owe (wage, tax, tagged cost), call, vehicle ordered, delivered or sold, end of the week, client pays, advance taken or earned, mark, opening (settlement, exits, payout, hire), and the week of former members (own debts, shelf sales, estates, bankruptcy). The test fails also when one of these never comes up: call, payout, leaver, deficit, bankruptcy, write-off, closure, successor.
- **Two more numbers:** 17, a payout raises a row's K* by exactly what it was paid; 18, after an opening nothing is held for a row while the company has payable coins or has paid a profit.
- **Broken rules**, each caught by the property meant for it: `SkipX` 17, `CallsByS` 6, `TaggedDebtUnbooked` 8, `PayoutBeforeF` 18.
- **Not in the random steps** (their own tests cover them): the levy, tax not yet assessed, client and custody claims, loans, a retained company, two currencies.
- **Integration** (`tests/merchant_exits.rs`, `data/free`, seed 1): the plan's four tests over 27 weeks.
- **Failing first** was a compile failure, except the property test: its first runs failed on the test's own accounting (13 and 16 did not know the severance for goods the receiver cannot pay; 1, see below), not on a rule of the engine.
- **Found, not changed:** see open question 4.
- **Test lines:** the package's lib tests and neighbours (merchant, partnership, exits, old_save, rollback, pipeline, build, stats) 566/566; integration (merchant, old_save, build, pipeline, save) 164/164; clippy 0.
- **Load rules:** none new. The section has no check of its own; a negative counter would need a negative amount, but no rule was added for it.

| Check of the model script | Number |
|---|---|
| coins are conserved | 1 |
| no balance and no saved figure below zero | 2 |
| a company always has a partner | 3 |
| the parts C add up to E | 4 |
| K* lies between 0 and K | 5 |
| who paid a call bears no larger part of a deficit | 6 |
| every debt is paid, open or written off, once | 7 |
| a call changes neither P nor E − ΣS | 8 |
| a delivered vehicle is no loss of the row | 8 (checked at the order and the delivery) |
| a debt stays open only when no coin is left | 9 |
| coins + F = A + K + D after a positive profit | 10 |
| a payout changes the form of what a partner owns, not the sum | 11 |
| no payment out of deposits, tax due or wages | 12 (deposits) |
| a leaver gets C + K* and nothing twice | 13 |
| a leaver takes nothing from those who stay; a successor loses nothing to an older debt | 14 |
| a bankrupt pays with its last coin before a debt ends | 15 |
| a leaver cannot shed a deficit by leaving | 16 |
| own money paid to a member stays its own | 17 |
| no open F beside payable coins after an opening | 18 |
| a settlement gives a row its working share and nothing else; a capital debt paid leaves E as it was | `quarter_tests` |
| a member below W is topped up while there are coins and room | `week_tests`, and the report example of Task 18 |
| no distributable coins above ΣS, and no open capital debt beside them, after an opening | `quarter_tests`, and the report example of Task 18 |
| the levy takes own capital only | Task 16's tests |
| a closed company leaves nothing behind; a retained company pays first; a deficit written off is a loss once | `closing_tests`, `leaving_tests` |
| a row leaves every state of section 9 in time | `waits/tests`, `dormancy/tests` |

### Task 18: Measurement, documents, gate

- **Built:** `examples/merchant_exits_report.rs`; `testing/merchant_exits.rs` (behind the `testing` feature: what the example must see of crate-private figures) and `partnership/quarter.rs::unpaid_after_opening` for it; `measurement.md`.
- **Not done: the run of 86 weeks.** The brief forbids a multi-year run, and with 26 weeks of prehistory it is one. Run instead: 27 weeks, seeds 1 and 2, before and after. No violation of the "must hold" list. Needs the lead's order; the command is in `measurement.md`.
- **Documents:** A1 to A29. The older plans and specs keep their text: each changed rule is marked `[Amended 12-23: A…]`, and a last section quotes the old text and the new rule from the design; Korean copies the same. `SYS_BANKING`, `SYS_MERCHANTS`, `SYS_STATE_ECONOMY` and `02_Data_Formats` state the new rule; DEC-011, DEC-070 and DEC-093 have an amendment line. The GDD has no Korean copies, so none were made. `02_Data_Formats` also has the 14 keys, both save sections and the new kinds.
- **Gate:** fmt clean; clippy for the workspace with all targets 0; the plan's filter 853/853.
- **Load rules:** none new.

## Final merge with the base

`origin/claude/plan4a-impl` at `4c60cc4f`. Six files had text conflicts:

| File | Solved as |
|---|---|
| `engine/fes-data/src/config/defaults.rs` | Both defaults kept |
| `engine/fes-data/src/config/mod.rs` | `merchant_exits` kept, `market_decay` gone as in the base |
| `contracts.rs` | Imports only |
| `../economy/markets/storage.rs` | Both sides had written one function: move the storage fees of an owner's own lots to who takes the lots. One is left, under the base's name `move_storage_debts`, visible in the crate; the estate and the closing facility both call it. It has the check of one operator a market |
| `../testing.rs` | Both helpers kept |
| `../../tests/systems_merchants.rs` | Imports only |

**One conflict of meaning, repaired.** `ContractTable::has_open_claim` (`contracts.rs:65`), which `facilities/closing.rs::can_close` asks, did not know the estates. A facility can be a creditor of a bankrupt merchant (damages of a carriage, a refund) or the owner of goods its estate still has to return. It could close, and the coins or goods would then have come to a closed row. The function now asks each estate too (`MerchantEstate::may_pay`). Test `whoever_an_estate_may_still_pay_has_an_open_claim`: failed on the merged tree before the repair, passes after. A consequence for the lead: such a facility waits with its closing until the estate has paid or ended.

**Scenes fitted: one.** `private_banks_guarantee::reserve_is_never_below_guaranteed_face` needs a world in which a bank guarantees a bill within two years. It took seed 3; on the merged tree that world draws none. It now takes seed 7. Bills are guaranteed in 7 of 8 seeds (1 to 8) on the base and in 6 of 8 here, so the way still works. No map needed climate or hemisphere from this package. No assertion was changed anywhere.

**One test left red, for the lead: `seasons_offer::kept_grain_lasts_the_year`** (question 5 at the top).

**One test over its time: `stock_market::stock_burst_stops_credit_in_every_nation_of_the_continent`** (question 6). It passes without the limit.

**Speed, one repair.** Samples of that test showed `labor_market.rs::list_levies` reading every shelf lot of the world again for each member that owes the levy. It now reads them once for all (`AssetReader` over all members). The report example prints the same before and after, byte for byte.

**Checks on the merged tree:** fmt clean; clippy for the workspace, all targets and features, 0; 1399 of 1401 for the plan's filter plus closing, seasons, trails, statistics, pipeline, rollback, build, storage, succession and config, without `long` tests; one failure and one stop at the time limit, questions 5 and 6. The full default suite was not run.

**The report example on the merged tree** (27 weeks): no violation of the "must hold" list. The economy is another one with seasons, so the figures do not compare with `measurement.md`: rows at 0 coins 55 and 65 of 128; bankruptcies for own debts 30 and 43 since the start; longest wait 1 week; dormant rows at the end 13 and 20; estates 17 and 22; dismissals 1 (loss) and 7 (2 wage, 5 loss); calls 0; distributions 316447 and 353447.

## Review part 1

Findings of Tasks 0 to 7. Paths under `engine/fes-sim/src/agents/`.

1. **An estate ended with coins and unpaid claims. True, repaired** (`39cf3c26`). `Payout::run` now says whether coins from outside a sale still wait for the exchange, and `pay_estates` ends no estate that has such coins. Only a rest too small to buy one coin abroad stays: with the group, for the row's next batch. *Limit of the wait:* none was built. Design 6.3 gives an estate no time limit; the wait ends when the exchange has coins of that currency. If the lead wants a limit, what happens to the coins at it is a rule for the design. Test `an_estate_stays_while_its_coins_wait_for_the_exchange` (failed first).
2. **A lien in another currency lost its price to lower ranks. True, repaired** (`e079cfe5`). *Can it happen?* Yes, by one path only: a row moves while its first estate is open and goes bankrupt again. `relocation.rs::can_change_currency` stops a row with a loan, a bill, reserved coins or titled lots, but the lots of the open estate belong to the estate's group. The units of a blocked payment stay pledged and the unpaid part of the price waits as a receipt; later sales of the same lot queue behind it. Tests `a_foreign_lien_keeps_its_price_while_the_exchange_is_empty`, `a_foreign_lien_is_paid_in_parts` (failed first).
3. **Restart across currencies:** question 4 (`77f12304`).
4. **A pledge sold for a loan from time deposits. No fault, pinned** (`4e4a0757`). `take_repayment` pays the whole amount into the bank's capital account and `lender.rs::reduce_loan` moves the depositors' part at once (`term::settle_loan`), as the base's own collateral path does. Test `a_pledge_sold_for_a_loan_from_time_deposits_pays_the_depositors`; it passed at once.

## Review part 2

1. **Late coins of a move that waits. No fault, pinned** (`28971d71`). `relocation/schedule.rs::advance` saves the changed list when `complete` fails. Test `late_coins_of_a_move_that_waits_stay_on_its_list`.
2. **Coins paid across a currency without an exchange. True, and in more places than named; repaired** (`f44a6d79`). `intermediation/creditor_payment.rs` (`CreditorPayment`) pays a debt in the coins its creditor uses now, at the rate of the week and through the exchange budget; what the exchange cannot do stays owed. A debt worth less than one coin of the creditor ends with one coin. The list below has every such transfer.
   Tests: `a_former_partner_abroad_is_paid_in_its_own_coins`, `a_debt_to_a_former_partner_abroad_waits_for_the_exchange`, `a_row_pays_a_former_partner_abroad_in_its_own_coins` failed first. `a_creditor_abroad_is_paid_in_its_own_coins` (estate) and `a_spin_off_claim_is_paid_in_the_coins_of_a_creditor_that_moved` were written after the code and shown to fail by undoing the change for one run. The fixture of `a_taken_over_capital_debt_is_written_off_to_the_former_partner` had a partner abroad by accident; both rows now live in one place, the assertions are unchanged.
3. **The last member's leave stops half-way. The scene cannot happen, pinned** (in `e7577f65`, together with finding 4). `hiring/lifecycle.rs::release_row` tries `close_with_member` under its own checkpoint, and an unforced final row that cannot leave goes back in `defer_final_row_exit` before `hand_over`; a forced leave never takes the `!paid && !forced` return. Test `a_last_member_that_cannot_leave_yet_keeps_everything`.
4. **An older debt to the heir took part of the coins for other former partners. True, repaired** (`e7577f65`). `partnership/closing.rs::detach_capital` drops debts to the heir before it adds up and splits. Test `an_older_debt_to_the_heir_takes_no_part_from_the_others` (25 where 50 is right, before).

Confirmed by the lead: question 1 as the plan, question 3 as the design.

### Transfers between a company and a member or former member that can cross a currency

Found by reading. "Same currency only" means the code asks for it before it pays.

| Transfer | Where | Verdict |
|---|---|---|
| Capital debt, paid by the company | `partnership/quarter.rs::pay_capital_debts` | wrong, repaired (2.2) |
| Capital debt, paid by a row that took it over | `merchants/exits/own_debts.rs::pay_capital` | wrong, repaired (2.2) |
| Other own debts of a row to a creditor that moved | `own_debts.rs::pay_own_debt` | wrong, repaired (2.2) |
| Estate claims, and those who bore the loss | `merchants/exits/estate/payout.rs::pay_claim` | wrong, repaired (2.2) |
| Claims of a spin-off or buyout, creditor company moved since | `hiring/succession.rs::service_spin_off` | wrong, repaired (2.2) |
| Start and surplus of a restart | `merchants/bankrupt.rs::settle_start` | wrong, repaired (question 4) |
| Surplus of an estate to the row's company | `payout.rs::pay_owner` | right: exchange |
| Profit share, return of capital, distribution, closing hand-out | `partnership/desk.rs` `collect`, `hand_out`, `distribute` | right: exchange |
| Call on members; cash for payroll and tax | `partnership/call.rs::call_members`, `hiring.rs::fund_group_cash_from` | right: same currency only |
| Call on holders of a cost | `call.rs::pay_from_holders` | right: the row pays the creditor in the debt's currency |
| Custody damages and penalties | `custody/payment.rs` `pay`, `pay_from_row`, `pay_from_estate`, `pay_by_call` | right: same currency only |
| Wage through a row | `pay_linked_wage` | right: the coins pass in one moment, none stays |
| Coins of a closed company | `sweep_company` | right: exchange, all or nothing |
| Price of a buyout; founding of a company | `buyout_payment`, `form_company` | right: exchange |
| Relocation: wallet, late coins, shares of the rows | `relocation/cash.rs` | right: paid out after the conversion |
| Trip funding and return; escort order | `job_freight/payments.rs`, `job_trip.rs::protection_order` | right: exchange |
| Sale to a dealer | `dealer_sale.rs::take_price` | right: exchange abroad |
| Weekly top-up | `partnership/week.rs` | right: exchange price |
| Seeding | group founded at the row's home | cannot cross |
| Surplus levy | `list_levies` | right: the row's own coins |

*A closing company* is repaired too, see "Closing company" below.

## Review part 3

1. **A closing facility waited for an estate. True, repaired** (`b905729c`). `has_open_claim` no longer looks at estates; `close_facility` hands the facility's claims, borne losses and client goods in estates to its heir. *A facility without a group:* it can close too, against the reading in the order. `heir_of` then names the households of its node (existing test `the_households_of_its_node_are_the_heirs_of_a_facility_of_nobody`), and its claim goes to them like its other property. Test `what_an_estate_owes_a_closing_facility_goes_to_its_heir`, both cases (failed first). `MerchantEstate::may_pay` and its test had no caller left and are gone.
2. **`move_storage_debts`. No fault; pinned, with the reasons in comments** (`3ff8edec`).
   (a) Every key is made by `StorageKey::for_lot`, also when a save is read, and it sets `payer = owner` whenever there is no agency. So the condition with the payer selects the same balances as the base's. Test `the_fees_of_own_lots_move_and_those_of_an_agency_stay`.
   (b) The assert cannot be reached. The operator is the first wholesaler of the market's node (`settlement/charges.rs::market_operator`); groups are only appended; no production code changes a wholesaler's kind or node (relocation moves carriers and trading companies only), and only the start world adds wholesalers, one a node; `assess_storage_week` refuses another operator before this function could meet one. *Not covered:* a save made by hand, because the loader asks only for some wholesaler at the market.
3. **Bankruptcy by the oldest own debt:** in the balancing list, with the trace.
4. **The statistics section was read unchecked. True, repaired** (`ed530cd4`). Negative counters and a `written_off` entry not above 0 are refused. *Can the engine write one?* No: `bankrupt`, `dismissed` and `rested` count up by whole rows; `lost` and `called` write only for `coins > 0`; `recovered` and `distributed` add what a payment moved; `shared` adds the profit less its share, and `config.csv` allows 0 to 1000 permille only. Test `a_section_no_engine_writes_is_refused`, nine malformed sections (failed first).
5. **Random companies in two currencies. Done** (`fd931a9c`). `merchant_exits_keep_the_coins_of_two_currencies`: 64 seeds of 40 steps. Some rows live abroad, the exchange has 0, up to 40 or 4,000 coins of each currency and changes at each step, the company moves abroad and back with an empty exchange and late coins, debtors pay into estates, and a lender abroad holds pledges. Checked: property 1 (coins of each currency), 2 (nothing below 0), and two new ones: 19, an ended estate keeps at most 4 coins; 20, a pledge does not end unpaid. The other properties add up coins of one currency and are checked in the old test only.
   *Shown to fail without the repairs*, in a second checkout:

   | Without | Fails with |
   |---|---|
   | 1.1 (its check undone) | property 19, seed 18, step 33: 174 coins in an ended estate |
   | 1.2 (its check undone) | property 20, seed 1, step 29 |
   | 2.2 (tree before `f44a6d79`) | property 1, seed 13, step 5: 70 coins moved between currencies |

   The run without 2.2 used an earlier form of the test, before estates were made frequent. 2.1 was no fault, so nothing fails for it. *Limits of the scene:* pledges abroad and debtors' payments are written in by the test, and the exchange is filled from households.

## Join with C3 and C4

Merged `claude/plan4a-impl` at `f85ab574` (`0c7a322a` and a decision log) as `210a78b4`, without a text conflict. `stats.history` is 27, with its pins in the tests; 26 is refused like the older ones. Account tags, sections and wire numbers of the join are unchanged.

**Do our paths read idle money through a function C3 changed? No.** `hoards::idle_money` is called by the bond desk and by the hoards, `purse_at_branch` by the commands of the private bank and of the hoard. Estate, levy and own capital read `AgentTable.cash` and `GroupTable.cash`. An estate holds no hoard: a hoard belongs to households or to the player.

**Full default suite on `210a78b4`:** 3,022 run, 3,020 passed, 2 failed, 121 skipped.
- `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`: known, question 5.
- `purchase_cancel::window_property_mixed_trades_settle_as_recorded`: caused by this package and not seen before, because the earlier filtered runs did not include this file. The test works out every account from the player's trades alone. The top-up at the end of the week (Task 12) now moves coins from companies to their members (9 and 10 coins in the first window), which the test did not count; the total of coins was right. The test now adds the `InternalFunding` records of the closing, and requires each to go from a company to its own member. No limit or seed changed.

## Closing company

`111d28a0`. A company that closes hands on everything estates may still pay or return to it: its claims, its place among those who bore a loss, and its client goods. The heir is the one of its other property. `pass_estate_rights` does it for the facility and the company alike; `pass_estate_claims` is gone.
- *The heir's own estate:* what it owes the company ends, as before for claims. For a borne loss only the company's part ends, and the other bearers keep theirs (`EstateClaim::release`).
- *The heir is an estate:* the goods enter the batch that this closing opens, with cost and freight record, unpledged, and are sold for its creditors (`inherit_client_goods`).
- Tests `what_estates_owe_and_keep_passes_with_the_company` and `what_estates_owe_and_keep_passes_to_an_estate` (later recovery, goods, reload; the second also the end of a debt in the heir's own estate and the sale for its creditors). The first was seen to fail with the handing-on of bearers and goods taken out (40 coins and 0 units instead of 60 and 3). The second fails without `inherit_client_goods` (0 units instead of 3); that was checked after the code was written.
- About 60 source lines more. The scene is not in the two-currency property test: closing a company there needs a new kind of step.
- 305 tests of the neighbouring files pass; fmt and clippy of the workspace are clean.

**Full default suite on `111d28a0`** (the final tree; only this report changes after it): 3,024 run, 3,023 passed, 1 failed, 121 skipped, 718 s.
- The one known failure: `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`, 1,700 permille here, 833 on the base; the same carrier buys in week 15, not 27; no fault of the package found (question 5). It stays red and is not ignored until M3 (user's decision of 12-24, passed on by the lead).

## Re-review

The 14 findings of the re-review of `4e956175`. "Failed first" means the test was run on the code before the repair and failed.

| # | Commit | What | Test |
|---|---|---|---|
| 1 | `cf9fc311` | A part payment ends at least one coin of the debt | `a_payment_below_one_coin_of_the_debt_is_not_made`, `a_debt_paid_in_parts_is_paid_once` (200 random debts), `a_closing_pays_nothing_that_ends_no_coin_of_the_claim`, `a_dear_coin_pays_the_last_coins_of_a_claim`: all failed first |
| 2, 8 | `3b71755b` | A claim keeps what each bearer is owed; an heir among the bearers has one place | `a_bearer_abroad_keeps_what_it_is_owed`, `a_bearer_abroad_keeps_its_part_of_a_lien`, `an_heir_among_the_bearers_keeps_one_place`: all failed first |
| 3 | `6d1e770f` | An estate stays while another may still pay it | `an_estate_waits_for_what_another_may_pay_it`, `two_estates_that_owe_each_other_both_end`: both failed first |
| 4 | `5438d13a` | Receipts, liens and bearers are checked on load | `a_damaged_estate_is_refused` (seven damages; it stopped at the first one before the repair), `a_claim_keeps_no_lien_on_a_lot_that_is_gone`: both failed first |
| 5 | `224af336` | Storage is owed to the market's operator only | `storage_is_owed_to_the_markets_operator`: failed first |
| 9 | `db6ba249` | A lien that waits holds back only what its claim needs | `a_lien_that_waits_holds_back_no_more_than_its_claim`: failed first |
| 6, 7 | `4c1caeac` | Properties 19 and 20 sharper, new property 21 | see below |
| 12 | `74feb5da` | `brought` is not below 0 | `a_buyout_above_the_book_leaves_no_negative_stake`: a pin, passes without the change too |
| 13 | `ee1f3e6f` | The top-up in `add_top_ups` is bounded | the test itself |
| 14 | `55570606` | `stats.history` 27 in comment and document | none |

**1. Part payments.** `CreditorPayment::price(part)` is the worth of the whole debt less the worth of what stays open. So the parts always add up to the worth of the debt, whatever they are, and a part that would give the creditor nothing or end nothing is not paid. The payee gets exactly that price (`ExchangeBudget::pay_exactly`), and what the last source coin buys above it stays in the reserve.
- *A second fault this repairs, not in the review:* with a payer's coin worth more than one of the creditor's (for example 3), the exchange could not deliver the last one or two coins of a debt. The rest was never payable, the estate counted as waiting for ever, and its lower ranks got nothing. `a_dear_coin_pays_the_last_coins_of_a_claim` gave 99 of 100 before.
- `due`, `within` and `discharged` are gone; the callers pass a limit in coins of the payer.

**2. Bearers.** `EstateClaim.bearers` holds amounts that sum to `open`. The bytes of the section have the same layout, only the meaning changed, so `agents.contracts` stays 14: no save of version 14 exists outside this branch. If the lead prefers 15, it is one constant and its pins. A save of this branch made before `3b71755b` with a shared claim is mostly refused, because its weights do not sum to `open`.

**3. End of estates.** The end is now decided once, after all estates have been paid. An estate goes on while it holds goods, receipts, coins that wait for the exchange or came in after its own payout, or while a capital debt is owed to it. It also goes on while an estate that goes on owes it a claim or keeps goods for it, through any number of steps. All others end together, so a circle of estates that only owe each other ends.
- *Does this hold anything up?* No. The three readers of `exists()` or `estate_groups()` outside the estate are the settlement of liens (which accounts to tell of a sale), the statistics (a count) and `open_batch` (which batch to use). A dormant row, a facility and a company wait for no estate.

**4. Load rules, and why the engine cannot break them.**
- *A receipt's lot is in a batch.* An estate gets lots in three ways, and each writes the lot into the batch: `take_shelf_lots` (whole lots of the row), `inherit_goods` (`can_transfer_company_stock` refuses a company with a reserved, pledged or agency lot, so `move_lot` never splits one there) and `shelve`. A lot leaves the list only in `settle_book`, when nothing of it is on the shelf or waiting. An estate ends only without receipts. An estate is never the owner of client goods: those of a closed company come through `inherit_client_goods` and `shelve`.
- *A lien's lot is in its own batch.* *(Corrected in "Re-review 2", 1: the sale itself was the fault.)* **The engine could break this:** the liens of a bill are read before the dealer buys from the shelf, so a pledged lot could be sold whole and its lien stay on the claim, without effect, for good. `fill_batch` now drops such liens. After it, `pledge` writes the lien with its lot, and `settle_book` cuts liens to what is left before it drops a lot. Being in the batch also bounds the cell.
- *Bearers:* no account twice, none owed 0 or less, sum equal to `open`. Writers: `borne_by` (merges), `discharge` (lowers both by the same parts and drops who has nothing), `pass` (merges).

**5. Operator.** `GroupTable::market_operator` is the first wholesaler of the node, now read by the charges, the secured bills and the check. Writers: `assess_storage_week` gets the operator from it, `move_storage_debts` copies it. A group keeps its index, a wholesaler its kind and node, and later groups come behind it. The assert in `move_storage_debts` is therefore out of reach of an accepted save. The fixture of `reprice/market_tests.rs` had made a second wholesaler the operator, which the engine cannot; it now uses the first.

**9. Liens that wait: one change of behaviour beyond the text.** Later sales of the same lot used to queue as a whole behind the units whose price waits. The same excess was held back there, and a lender at home waited for the exchange of a lender abroad. Each sale is now paid out at once, and only what its claim still needs waits. `a_foreign_lien_keeps_its_price_while_the_exchange_is_empty` had pinned the queue; its expected figures changed (the bank at home gets its 60 in the second week, not the third). The final amounts are the same.

**10. Where the 2 coins are.** In the reserve of the exchange: 34 coins buy 102, the group gets its 100, the reserve pays out 100. This is the rule of every exact payment: `settle_start`, `contract_system/payment.rs`, `trade_place.rs::bring_across` (the player), and now `CreditorPayment`. The other payments that size their source with `source_to_cover` go through `convert_and_pay`, which cuts the source until no more than the limit arrives: there 33 coins buy 99 and one coin stays unpaid. So there are two rules, not one. `bank_seizure.rs` sells whole units and gives the owner the surplus. A comment is at `settle_start`.
- *Seen on the way (repaired since, "Re-review 2", 4):* `lifecycle.rs` (about line 820) sizes with `source_to_cover` and then asks that exactly the amount arrives through `convert_and_pay`. With a payer's coin worth more than one of the payee's this can be refused although the coins are there. It is older code; read, not run.

**11. Debts below one coin of the creditor.** Upkeep, wages, taxes and tolls are signed in the coins of their creditor, so the rule does not touch them. Debts whose creditor may use another currency:
- the refund of an advance (`supply_week.rs`, `contract_system.rs`): one a contract;
- capital debts, signed in the company's currency with a former member abroad (`leaving.rs`): one a leaver, and one more each time a debt is split between heir and company;
- estate claims: one a debt, but one *a bearer* where the depositors of a private bank bore the loss. This is the only path that can make many at once;
- any debt whose creditor moved, or passed to an heir abroad.

  No path makes one every week. Each costs the debtor at most one coin of the creditor too much. It is in the balancing list.

**6, 7. The property test in two currencies.** Each debt now has a creditor of its own, so what arrives can be compared debt by debt. A coin at home buys 4 abroad.
- *New scenes:* rows run into debts signed in either currency with a creditor at home or abroad, and pay in parts through a short exchange; loans borne by a lender abroad and depositors at home.
- *Property 19:* an ended estate has less than `cost_with_fee(1, rate, fee_rate)` of the dearer way.
- *Property 20:* per pledge, what its bearers cost the estate plus what waits is at least the price of the pledge or the open claim, whichever is less; and no more waits than the claim costs. The slack is one coin of the debt for each sale and bearer, with its fee and rounding.
- *Property 21:* each creditor gets exactly the worth of what ends of its debt, and never more than the whole.
- *Not empty:* the test asks that parts were paid, and that one bearer was paid while the other waited.
- *Shown to fail without the repairs*, the new test on older code:

  | Code | Fails with |
  |---|---|
  | `4e956175`, none of them | property 21, seed 0, step 11: 98 coins paid for 100 of the debt |
  | `cf9fc311`, with 1 but not 2 | property 21, seed 2, step 5: a bearer with a part worth 9 gets 15 |
  | `224af336`, with 1 to 5 but not 9 | property 20, seed 2, step 5: 45 coins wait for a claim of 22 |

  The three are in one commit, because they share the new book of creditors.

**12.** `found_partner` already limited the stake at 0, so a negative value never reached a book. It needs no fee: a price above the book is enough. The clamp is now also in `form_company`.

**13.** The bound is the member's working cash less its coins (`testing::merchant_exits::member_working_cash`).

**Full default suite on `55570606`** (the final tree; only this report changes after it): 3,038 run, 3,037 passed, 1 failed, 121 skipped, 905 s. The failure is the known one, `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`, 1,700 permille as before. fmt and clippy of the workspace are clean.


## Re-review 2

The four findings on `e6358e57`.

| # | Commit | What | Test |
|---|---|---|---|
| 1 | `80fa454f`, `414c579f` | A pledged lot is not sold as free stock | `a_pledged_lot_is_not_sold_as_a_free_one` (part and whole): failed first; property 20 extended |
| 2 | `2af58a06` | `end_idle` in one pass | none new; the tests of estates that wait, of the circle and of the properties pass unchanged |
| 3 | this report | Known limit of what is held back | none |
| 4 | `f9c29939` | A consideration paid with a dear coin | `a_consideration_is_paid_exactly_with_a_dear_coin`: failed first (99 was paid, 100 refused) |

**1. Pledged lots.** True. The storage fee taken from the sale of the first pledged units goes to the dealer, who can then buy again; the pledge was already released, so the next units were sold as free stock and their price went to the higher ranks.
- *Chosen:* `sell_shelf_lots` runs while the pledge still stands. `end_bills_of` takes the bill off the books but leaves the units pledged; `free_collateral` releases them after the shelf sale. The free sale skips pledged units by itself, so one lot can be sold in its free part only. The order stays: the dealer's coins go to the collateral first, then to free goods. Selling free goods before the collateral would have used up the dealer's coins at the lender's cost.
- *"What no dealer takes moves to the estate" stays true.* The collateral has been offered once, in `end_bills_of`; what is left goes to the estate with its lien, and its price pays the lender there. A dealer that gets coins back from the fee is not asked a second time in that week. If the lender is paid in full from the row's coins afterwards, the rest of the lot goes to the estate free, without a second offer.
- *`drop_lost_liens` is gone.* Liens are read after the sale of the collateral, and nothing sells pledged units between that and the estate, so there is nothing to drop. `fill_batch` now asserts that the batch has all units the new claims have a lien on (`EstateBatch::covers_liens`). Its old test showed a state the engine should not reach; `a_claim_comes_with_all_units_pledged_to_it` takes its place: a lot that is gone or a part that is gone stops the run.
- *This corrects the section "Re-review", 4:* what was described there as a real state to clean up was this fault.
- *Why property 20 did not catch it:* the loans of the test were written into estates that already existed, and no bill ever existed when a row fell. So nothing checked the sale before the estate.
- *Gap closed:* about half of the rows that fall at home now have a bill on a shelf lot, a debt that ranks before it, storage due, and a dealer with coins for a few units. Checked after the fall: what was sold of the lot, less the fees, has reached the lender up to its bill, and the lien covers exactly what is left. The claim is then followed through the estate like the other loans. The test asks that a dealer with coins for one more unit came up (`refilled`).
- *Shown to fail without the repair:* with the four source files of `e6358e57`, property 20, seed 8, step 36: both units of a lot gone, 10 coins of price, the lender with 0 of 137.
- *Two changes of the scene, found on the way.* The company moved twice in one week, which a save refuses (the dates of its places must rise); it now moves in two weeks. The other is a finding, below.

**Seen on the way, not changed: a company can be held up in its move by one coin.** `relocation/cash.rs::quote_fill` gives nothing for coins that buy less than one coin of the other currency, and `preflight` then stops the whole move, not only that rest. A company with 1 coin at a rate of 1 to 4 waits until more coins come in. Seen in the property test, with the exchange full. It is older code outside this package; the test gives the company 10 more coins in that case. The lead decides whether it is repaired.

**2. `end_idle`.** Estates that may end are kept by their account. Each estate that lives on is visited once and takes its payees out of them. The estates that end are then sorted by row, so the order of the closing accounts is as before.

**3. Known limit: the rate moves while a lien waits.** What is held back for a claim abroad is worked out at the rate of the week, anew at every payout, and the rest goes to the lower ranks. If the rate moves against the estate before the exchange can pay, what was held no longer buys the whole claim, and what the lower ranks got does not come back. The lender then gets what the held coins buy, plus later sales of its lot and its share as an unsecured claim. Built so on purpose (finding 9 of the last round); also in the balancing list.

**4. Considerations.** `pay_consideration` (hire, exit and takeover of a row or a company) now uses `ExchangeBudget::pay_exactly`, and `quote_exactly` for the question before it. The two are one calculation, so the error "did not match the opening quote" cannot arise any more and is gone. One currency has no fee is now a rule of `quote_exactly` itself; `settle_start` no longer needs its own. The test calls `pay_consideration` directly, with 99, 100 and 101 coins at a rate of 3, asked and paid, and with an exchange one coin short; it does not run a whole hire.

**Full default suite on `2af58a06`** (the final tree; only this report changes after it): 3,040 run, 3,039 passed, 1 failed, 121 skipped, 777 s. The failure is the known grain bound, 1,700 permille as before. fmt and clippy of the workspace are clean.
## Existing functions this package changes or calls

State of the first final merge (`507da48a`); the changes of the reviews are named in their sections.

For the review: line numbers are of the merged tree; paths are under `engine/fes-sim/src/`, or `engine/` for `fes-data`. Made by script from the difference to `4c60cc4f`; test code left out. The third list is matched by name, so an entry may be a method of the same name on another type; names without an underscore or with more than one definition are left out.

### Existing functions whose text changed

- `fes-data/src/config/defaults.rs`: `SimulationConfig::code_defaults` 512
- `fes-data/src/config/mod.rs`: `SimulationConfig::apply` 143
- `agents/balance_sheet.rs`: `merchant_loan` 54
- `agents/bank_npc.rs`: `close_npc_loan` 141, `Bank::seize_merchant_cargo` 303, `Bank::lend_to_npcs` 494
- `agents/cargo.rs`: `CargoLot::new` 150, `read_lots` 426
- `agents/contract_system/carriage_plan.rs`: `blocked_row` 100
- `agents/contract_system/signing.rs`: `Signer::rank_parties` 57
- `agents/contract_system/supply_week.rs`: `refund_once` 646
- `agents/contracts.rs`: `ContractTable::has_open_claim` 65, `ContractTable::read_supply` 109, `ContractTable::read_finance` 125, `ContractTable::write_with_titles` 135, `ContractTable::read_titles` 166, `ContractTable::version` 350, `ContractTable::read` 367
- `agents/contracts/settlement_undo.rs`: `ClaimedContracts::of` 55, `SettlementUndo::begin` 104, `SettlementUndo::apply` 118
- `agents/credit/liens.rs`: `Liens::take` 55, `Liens::restore` 67, `settle_liens` 168
- `agents/credit/secured.rs`: `draw_bill` 316, `service_bills` 720, `cash_short_consignors` 760, `finance_consignments` 870
- `agents/groups.rs`: `habit_on_add` 92, `GroupTable::blocks_new_business` 131
- `agents/intermediation/agency.rs`: `is_signing_row` 162
- `agents/intermediation/agency/offer.rs`: `Negotiation::new` 249
- `agents/intermediation/arrears.rs`: `collect_arrears` 45, `pay_claim` 127, `collect_operating_arrears` 163, `take_tolls` 237, `restore_linked_tolls` 249
- `agents/intermediation/carriage/dispatch.rs`: `carrier_source_with_inputs` 525
- `agents/intermediation/carriage/facility_direct.rs`: `vehicle_available` 110
- `agents/intermediation/carriage/market_load.rs`: `self_source` 137
- `agents/intermediation/custody.rs`: `CustodyClaim::remaining` 47, `CustodyLedger::valid` 91, `CustodyLedger::add_claim` 137
- `agents/intermediation/custody/close.rs`: `prepare_estate` 49, `company_estate_blocked` 106, `DueRanks::assert_skipped` 255
- `agents/intermediation/custody/freight.rs`: `return_legs` 146, `settle_leg` 254
- `agents/intermediation/custody/payment.rs`: `settle_debts` 182, `settle_operating_costs` 244, `fund_wage_from_row` 358, `pay_from_estate` 407, `settle_claims` 459, `write_off_memberless_claims` 520
- `agents/intermediation/custody/returns.rs`: `Leg::return_stock` 62, `Leg::release` 76
- `agents/intermediation/hiring.rs`: `fund_group_cash` 79, `fund_group_cash_from` 91, `pay_from_unit` 149, `pay_from_unit_with` 160, `pay` 238, `pay_current_carriage_wage` 263, `pay_linked_wage` 323, `run_payroll` 382, `payable_without_reserve_limit` 510, `update_dismissals` 570
- `agents/intermediation/hiring/lifecycle.rs`: `open_quarter` 209, `apply_opening` 322, `complete_hires` 591, `mark_hire` 623, `row_available` 650, `eligible_hire` 671, `release` 858, `clear_employment` 1012
- `agents/intermediation/hiring/succession.rs`: `specialist` 104, `plan_roles` 126, `close_entrant_annual_windows` 201, `form_company` 239, `pay_exit_consideration` 368, `service_spin_off` 487, `cash_after_senior` 573, `close_with_member` 662, `retry_estate` 718, `settle_final_estate` 754, `sweep_company` 915, `write_off` 955, `finish_exit` 973
- `agents/intermediation/hiring/valuation.rs`: `company_stock_transfer_value` 58, `transfer_values` 137, `home_market_value` 212, `row_debts` 246, `revalue` 263, `round_half_away` 273
- `agents/intermediation/relocation/cash.rs`: `complete` 155, `distribute_rows` 261
- `agents/intermediation/relocation/saved.rs`: `Relocations::read` 174
- `agents/intermediation/relocation/schedule.rs`: `advance` 18, `bill_upkeep` 395
- `agents/intermediation/state.rs`: `Wire::read` 40, `Dismissal::read_all` 285
- `agents/intermediation/tax/save.rs`: `CompanyTaxLedger::read_extension` 34
- `agents/intermediation/tax/weekly.rs`: `pay_company_tax` 186, `prepay` 379, `assess_pending` 517, `settle_treasury` 605
- `agents/labor_market.rs`: `LaborMarketSystem::execute` 46, `LaborMarketSystem::live_values` 72
- `agents/merchant_generation.rs`: `MerchantGenerationSystem::execute` 43, `MerchantGenerationSystem::score` 108
- `agents/merchant_membership.rs`: `MerchantMembershipSystem::execute` 44
- `agents/merchant_vehicles.rs`: `MerchantVehicleSystem::execute` 57
- `agents/merchants/aggregate.rs`: `Pool::pool_idle_groups` 49
- `agents/merchants/bankrupt.rs`: `go_bankrupt_all` 36, `go_bankrupt_in` 46
- `agents/merchants/flow_job.rs`: `OwnedFlow::settle_liens` 314
- `agents/merchants/job.rs`: `DetailedJob::step` 386, `DetailedJob::unload_own_group_cargo` 551, `DetailedJob::pay_upkeep` 735
- `agents/merchants/job_coins.rs`: `DetailedJob::pay_funded_outlay` 355, `DetailedJob::accrue_employer_operating_cost` 448, `DetailedJob::accrue_job_debt` 470
- `agents/merchants/job_facility.rs`: `DetailedJob::facility_route_fee` 163
- `agents/merchants/job_freight/payments.rs`: `DetailedJob::fund_carriage_row` 116, `DetailedJob::pay_linked_carriage_cost` 180, `DetailedJob::pay_carriage_upkeep` 219
- `agents/merchants/job_freight/settle.rs`: `DetailedJob::pay_carriage_liability` 201, `DetailedJob::post_escrow_share` 485
- `agents/merchants/job_sales.rs`: `DetailedJob::lasts_the_trip` 198
- `agents/merchants/job_trip.rs`: `DetailedJob::depart_with_owner` 170
- `agents/merchants/state.rs`: `JobState::take_from` 63, `JobState::restore` 144, `JobState::settle_liens` 241
- `agents/merchants/system.rs`: `MerchantSystem::live_markets` 324, `MerchantSystem::prepare_job_rows` 399, `MerchantSystem::run_job` 418, `MerchantSystem::prepare_scratch` 700
- `agents/module.rs`: `AgentsModule::register` 35
- `agents/order_system.rs`: `collect` 400
- `agents/orders.rs`: `OrderTable::fund` 78
- `agents/policy_system.rs`: `Review::gather_groups` 285
- `agents/private_banks/lender.rs`: `book_loss` 397
- `agents/private_banks/term.rs`: `lose` 439, `book_term_loss` 822
- `agents/production/job/purchase.rs`: `ProductionJob::settle_liens` 209
- `agents/seeding/opening.rs`: `fund_opening_roles` 99
- `economy/fiscal.rs`: `receipt_class` 340
- `economy/markets/lots/succession/shelf_owners.rs`: `OwnerCells::retitle` 148, `MarketStore::retitle_shelf_owners` 340
- `economy/markets/storage.rs`: `MarketStore::move_storage_debts` 236
- `economy/metal_flows.rs`: `fine_outside_coins` 37
- `economy/pricing/foreign.rs`: `MarketReservations::settle` 420
- `pipeline.rs`: `finish_turn` 283
- `stats/aggregate.rs`: `Fold::add_cash` 460
- `stats/inventory.rs`: `market_inventory` 124
- `stats/macro_accounts/lines.rs`: `boundary_line` 77
- `world/mod.rs`: `WorldState::validate_succession_accounts` 284

### Removed or renamed

- `agents/bank_npc.rs`: `Bank::committed_cargo` 
- `agents/contracts.rs`: `ContractTable::legacy_fixture`, `ContractTable::read_progress` 
- `agents/intermediation/hiring.rs`: `gather_carriage_wage_shortfall`, `pay_from_wage_currency_rows` 
- `agents/intermediation/hiring/scans.rs`: `positive_row_cash`, `positive_row_cash_by` 
- `agents/labor_market.rs`: `LaborMarketSystem::pay_wages` 
- `agents/merchants/bankrupt.rs`: `estate_bid`, `has_unsettled_business`, `list_cargo`, `list_remaining_assets`, `recapitalize` 
- `agents/merchants/job.rs`: `DetailedJob::is_stepped`, `DetailedJob::observe_upkeep` 

### Unchanged functions the new code calls

- `agents/asset_markets.rs`: `AssetMarkets::kind_of` 149
- `agents/bank_npc.rs`: `borrower_account` 29, `merchant_borrower` 43, `IncomeTaxState::move_merchant_capital` 56, `Bank::record_merchant_foreclosure` 468
- `agents/bank_seizure.rs`: `dealer_bid` 36
- `agents/cargo.rs`: `holder_owns` 112, `CargoLot::freight_source` 184, `CargoBasis::take_where` 282, `read_origin` 406, `merchant_holder` 513, `CargoTable::collect_owned` 749, `CargoTable::basis_lots` 880, `CargoTable::change_quantity` 904
- `agents/cargo/carriage.rs`: `CargoLot::with_delivery_title` 33, `CargoLot::contract_id` 55, `CargoTable::take_carriage_leg` 100
- `agents/cargo/tax.rs`: `CargoTable::drop_exit_stock` 70, `CargoTable::lots_where` 202
- `agents/columns.rs`: `read_col` 73
- `agents/contract_system.rs`: `of_merchant` 59, `mark_supply_closed` 224
- `agents/contract_system/carriage_plan.rs`: `company_return_pending` 715, `company_job_bookings` 738
- `agents/contract_system/supply_week.rs`: `in_transit` 105
- `agents/contracts.rs`: `ContractTable::valid_assignments` 180, `ContractTable::read_agency_shelf` 400
- `agents/credit.rs`: `BillRoom::note_default` 108
- `agents/credit/secured.rs`: `principal_due` 381, `move_capital` 404, `close_bill` 617, `settle_collateral` 694
- `agents/credit_system.rs`: `Credit::top_up` 606
- `agents/finance.rs`: `IncomeTaxState::restart_merchant` 303
- `agents/genetics.rs`: `MerchantGenetics::record_bankruptcy` 30
- `agents/groups.rs`: `is_bank` 33, `GroupTable::unfunded_private_at` 146
- `agents/income_tax.rs`: `pay_severance_tax_arrears` 310
- `agents/intermediation/arrears.rs`: `operating_cost_kind` 153
- `agents/intermediation/carriage.rs`: `vehicle_upkeep` 38
- `agents/intermediation/carriage/dispatch.rs`: `holder_node` 853
- `agents/intermediation/custody.rs`: `ClaimCause::transfer_kind` 26
- `agents/intermediation/custody/close.rs`: `prepare_company_estate` 42, `settle_memberless_estate` 102
- `agents/intermediation/custody/freight.rs`: `agency_for_carriage` 18, `settle_escrow` 194
- `agents/intermediation/custody/returns.rs`: `release_to_shelf` 156, `nearest_target` 187
- `agents/intermediation/hiring.rs`: `payroll_employer` 45, `observe_missed` 552
- `agents/intermediation/hiring/employer_rows.rs`: `payroll_rows` 12
- `agents/intermediation/hiring/lifecycle.rs`: `group_exists` 645, `defer_final_row_exit` 976
- `agents/intermediation/hiring/succession.rs`: `last_specialist_row` 108, `return_receiver` 351, `retain_estate` 709
- `agents/intermediation/hiring/valuation.rs`: `row_transfer_values` 31, `transfer_company_title` 110
- `agents/intermediation/relocation/schedule.rs`: `ready_to_complete` 107
- `agents/intermediation/state.rs`: `Shipment::direct_facility` 661, `IntermediationState::read_succession` 876, `IntermediationState::has_contract` 932
- `agents/intermediation/tax/allotment.rs`: `CompanyTaxLedger::has_allotment_state` 137, `SettlementKey::from_debt` 224, `ledger_mut` 249
- `agents/intermediation/tax/scope.rs`: `quarterly_taxpayer` 18
- `agents/intermediation/tax/severance.rs`: `settle_severance` 12
- `agents/intermediation/tax_books/stock.rs`: `lot_basis` 54, `transfer_row_tax_bases` 66
- `agents/intermediation/tax_books/vehicles.rs`: `dispose_vehicle` 70
- `agents/labor_market.rs`: `pay_pooled_wages` 227
- `agents/merchant_vehicles.rs`: `vehicle_good` 29
- `agents/merchants/cell_bids.rs`: `CellBids::contains_key` 87
- `agents/merchants/job.rs`: `DetailedJob::is_detailed` 380
- `agents/merchants/job_coins.rs`: `DetailedJob::convert_pay` 297, `DetailedJob::cost_in_local_coins` 438
- `agents/merchants/job_freight.rs`: `DetailedJob::has_executable_carriage` 72
- `agents/merchants/job_freight/payments.rs`: `DetailedJob::carriage_currency` 24, `DetailedJob::carriage_payment` 39, `DetailedJob::carriage_payment_at` 59
- `agents/merchants/mod.rs`: `capital_start` 215
- `agents/merchants/state.rs`: `booked_rows` 36
- `agents/merchants/system.rs`: `MerchantSystem::record_trip_stats` 807
- `agents/money_ledger.rs`: `nation_wage_weights` 71, `merchant_settles_at` 222
- `agents/order_system.rs`: `reserved_balances` 123
- `agents/private_banks/guarantee.rs`: `set_aside` 24
- `agents/private_banks/lender.rs`: `LenderId::capital_account` 47, `take_repayment` 377
- `agents/production/lines.rs`: `find_nearest_market` 187
- `agents/receipts.rs`: `read_tag` 47
- `agents/receipts/codec.rs`: `read_lot` 64
- `agents/requests/lots.rs`: `RequestBoard::lot_of` 59
- `economy/markets.rs`: `MarketStore::market_count` 731, `MarketStore::market_for_cell` 735, `MarketStore::cell_count` 742, `MarketStore::try_find_cell` 747
- `economy/markets/lots.rs`: `lot_owner_currency` 14
- `economy/markets/lots/basis.rs`: `InventoryBasis::read_currency` 60
- `economy/markets/lots/reservations.rs`: `LotBook::free_units` 55
- `economy/markets/lots/succession.rs`: `MarketStore::lots_owned_by` 306, `MarketStore::transfer_lot_title` 458, `retitle_lot` 510
- `economy/markets/lots/succession/shelf_owners.rs`: `MarketStore::index_shelf_owners` 240, `MarketStore::shelf_cells` 266, `MarketStore::refresh_retitled_sale_currencies` 296
- `economy/markets/storage.rs`: `StorageKey::for_lot` 29, `MarketStore::close_market_fee_account` 253
- `economy/settlement.rs`: `acquisition_basis` 718, `record_shelf_sale` 784
- `economy/settlement/charges.rs`: `cash_market_sale` 72
- `economy/settlement/exchange.rs`: `ExchangeBudget::source_limit` 150, `ExchangeBudget::quote_payment` 167, `ExchangeBudget::convert_and_pay` 231, `source_to_cover` 401
- `stats/bond_evidence.rs`: `record_npc_loan` 113
- `stats/fraud_history.rs`: `force_discovery` 4
- `stats/inventory.rs`: `owner_group` 105
- `stats/journal.rs`: `Journal::link_carriage` 300, `Journal::record_goods_in_currency` 571
- `stats/journal/relocation.rs`: `relocation_transfer` 57
- `world/mod.rs`: `node_currency` 43, `WorldState::get2_mut` 487
- `world/nodes.rs`: `NodeTable::level_start` 65
- `world/road_distance.rs`: `RoadDistances::return_reach` 37

## Balancing list

Where not said otherwise, from two openings over 27 weeks on `data/free` (`measurement.md`), so a first look only.

- **Bankruptcy counts the oldest unpaid own debt** (reviewer's reading; the design's rule, stays; values are M3). It was 5 weeks below 0 coins; it is an own debt unpaid for 5 weeks (`bankrupt_weeks`). Under seasons one missed upkeep at 0 coins is enough. Then follow 52 weeks (`loan_wait_weeks`) without credit, or dormancy; so fewer bills, and fewer carriers of grain.
  *Did this chain move the week-15 purchase of question 5?* It did not start it. Merchant 10 was never bankrupt and no loan was paid to it in weeks 0 to 14. Its path leaves the base's in week 0, by a top-up of 12 coins for its upkeep, and in week 4 it takes another trade; the first payment of any estate comes in week 11. That later bankruptcies of others changed what it was offered after that cannot be ruled out: it was not isolated.
- On the merged tree bankruptcies are more frequent (30 and 43 in the first year) and more rows rest (13 and 20). In the scene of the guarantee test (seeds 1 to 8, two years) merchants have a bill in 20 to 78 row-weeks, against 132 to 436 on the base. `loan_wait_weeks` (52) is the first value to look at.
- **Grain bound, red:** `kept_grain_stays_below_one_and_a_half_times_its_base_price` gives 1,700 permille here, 833 on the base; the same carrier buys in week 15, not 27 (question 5). No fault of the package found. It stays red until M3 as the one known failure of the full default suite (user's decision of 12-24, passed on by the lead).
- About four in ten rows are still at 0 coins at the end (48 and 51 of 128; 69 before the package).
- 17 and 19 bankruptcies in the first year, all for own debts, and 7 or 8 rows dormant at a time.
- No loan or bill ended a merchant, and `loss_limit` dismissed two in one opening. The other limits (`idle_weeks`, `stall_weeks`, `loan_default_weeks`, `bill_default_weeks`) were not reached in this time.
- No trading company exists in these openings, so `profit_share_trading_permille` and `trade_weeks_trading` were not seen at work outside tests.
- Carriers paid out about 310,000 to 330,000 coins to partners. Calls were few (6 and 14).
- **A lien that waits is held at the rate of the week.** If the rate moves against the estate before the exchange can pay, the lender gets less than its claim although lower ranks were paid ("Re-review 2", 3). Look at how long liens wait and how far rates move in that time.
- **A debt below one coin of its creditor costs that coin.** One a contract, a leaver or a claim, but one a depositor where a private bank's loss is shared by many. Look at the number of such depositors with the M3 values ("Re-review", 11).

## For the client, after M3

- Names for three transfer kinds: `ProfitShare` (49), `PartnerDistribution` (50), `EstateRecovery` (51), and two debt kinds: `OwnUpkeep` (11), `OwnRouteFee` (12).
- Known gap in the group statement: a payment to a former partner whose row belongs to another group now is internal (`PartnerDistribution`), so that group's own statement does not show it.
- Group kind 11, the estate of a merchant: it is in the group table and should not be listed as a company.
- Save sections: `agents.contracts` 14 and the new `stats.merchant_exits` 1. Older saves are refused with the version error (F12).
- A dormant row is not shown as such by any view yet.

## Fixtures to record at M3

- The golden runs and the web fixtures: movements and saved sections change.
- `kept_grain_stays_below_one_and_a_half_times_its_base_price`: red until then; check the bound with the M3 values (1,700 permille here, limit 1,500).

## Not checked

- The long gate and the bench (not ordered).
- The measurement of 86 weeks (a multi-year run with its prehistory; needs the lead's order).
- Speed in a release build. Only the test of question 6 was timed; the weekly plan builds `WorldSteps` twice.
- The opening check of the example looks after the whole opening, hires included. Coins that come in after the payout could show as a violation; none did.
- That the running engine reaches open question 4: read from the code, not shown by a run.
- `stats.merchant_exits` and the dormant state in the client.

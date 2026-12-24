# Merchant exits: build report

Branch `claude/merchant-exits-build`, cut from `claude/plan4a-impl` at `2a1840d1` with `claude/merchant-exits-plan` (`cdd16e21`) merged (`97f71a0`). Base merged again after Task 5: `37908400` (C2 joined, `332af1c7`), merge commit `38211cb`; one conflict in `engine/fes-data/src/config/fields.rs`, both sides kept. Paths are under `engine/fes-sim/src/agents/` unless they say otherwise.

## Open questions for the lead

Each with the call used meanwhile.

1. **A payment to a former partner is left out of a group's own statement.** The plan classes `PartnerDistribution` as internal, like `InternalFunding`. A capital debt is paid with this kind to a row that may by then belong to another group, and F15 repays a company with `InternalFunding` from outside. In both cases coins cross a group boundary and the statement of that group does not show them. *Used:* the plan's text. Sector and national figures are not affected, because only the group view skips internal kinds.
2. **How long does an escrow that cannot be paid out hold a bankrupt row?** The table of design 6.2 does not name this wait. *Used:* `exit_wait_weeks` from the week the carriage closed; the escrow is still paid out later, each week as the exchange allows.
3. **The price of a self-buyout stays in the stake.** Plan Task 10 takes the book value "before the sweep or buyout"; design 5.3 counts "coins swept and those left". Coins paid to the former owner are neither. Built as the plan says, so a company founded by a self-buyout starts with G = −(price paid) and pays no profit until that is earned back. With one partner only the time of the payout differs. If the design's words are meant, `form_company` subtracts what was paid: one line.
4. **A restart pays across currencies without an exchange, if the row's group is abroad.** `merchants/bankrupt.rs::restart` moves the group's coins to the row with a plain `transfer`. If a company moves abroad with its rows and one of them later returns to its former group, group and row hold different currencies, and the coins change currency on the way. `recapitalize` of the base does the same, so this is older than the package. The property test met it only because its rig moves rows to one city; that the running engine reaches it was read from the code (`relocation/cash.rs::update_nodes`, `hiring/lifecycle.rs::release_row`), not shown by a run. *Used:* unchanged. A repair would refuse the start (the row stays dormant) or exchange the coins.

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

## Balancing list

None yet.

## For the client, after M3

- Names for three transfer kinds: `ProfitShare`, `PartnerDistribution`, `EstateRecovery`.

## Fixtures to record at M3

- The golden runs.

## Not checked

- The full default suite, the long gate and the bench (not ordered).

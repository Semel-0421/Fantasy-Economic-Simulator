# Merchant Exits — Implementation Plan

Status: approved by the user 2026-12-23; build starts after the statistics build joins `claude/plan4a-impl`.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Every merchant row leaves the state "0 coins" by a rule: a member works on its company's capital and shares the profit, or is dismissed; a row on its own account pays, or goes bankrupt, and its debts end.

**Architecture:** Two saved books are added to `agents.contracts`: `PartnershipBook` (stakes, working accounts, capital debts) and `ExitBook` (waits per row, estates). All figures of the design's 5.3 are pure functions in one file. Every movement of coins between a company and a member goes through one function, `move_coins`, which works on the world and inside the detached merchant job by a common trait. Part B and C (own debts, bankruptcy, estates, loans) are built first, because Part E hands a leaving partner's debts to them.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), whole coins in `i64`, products in `i128`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` (approved by the user 2026-12-23). Section and example numbers below are the design's. Where the design's text is unclear, the reading used here is in "Faults found in the design".

**Code read for this plan:** `d0dc50e` on `claude/merchant-exits-plan`, that is `origin/claude/plan4a-impl` at `d864b8a` with the design. Every `file:line` is of that tree, under `engine/fes-sim/src/agents/` unless a path says otherwise. Task 0 checks them again after the two builds in flight have joined.

## Faults found in the design (for the lead)

The model script and the text were compared rule by rule (appendix). **Reading used** is what the tasks build. The lead confirmed the readings on 2026-12-23. F15 is decided by the user; the design carries it as an amendment (its section 16).

| # | Place | Fault | Reading used |
|---|---|---|---|
| F1 | 6.4 rank ③ and ⑥ | ⑥ names "the client for damages" as bearer, but ③ holds all shipper and consignor claims "taken over included". Damages and penalties of a carriage are shipper claims (V34, `custody/freight.rs:75`). One debt has two ranks. | ③. Nothing in ⑥ is owed to a client. |
| F2 | 6.3, 5.8 | "Only when all claims of a batch are paid does a surplus go to the owning group" against "a surplus goes to the older batches" (retained company). The script pays the batches in list order, whatever batch the goods came from. | A receipt pays the batch its lot belongs to, then older batches with open claims, oldest first, then newer ones, and only then the owner. |
| F3 | 5.8 successor | The script takes the first row; the text says longest service, then lowest row. | The text. |
| F4 | 5.8 old capital debt | "At most at what the company's property then brings above its other debts": at the closure of a retained company the script takes the value of the lots only. If the successor went bankrupt while the company was retained, the text does not say whether the limit still holds; the script then passes the debt on in full. | The limit of the text holds in both cases, measured at the closure, as E + old capital debts + Σ(dealer's bid − book) of the vehicles (`brings` of the script). |
| F5 | 5.8 retained company | "Pays its debts first … from every coin it receives" reads as weekly; today `retry_estate` runs only at quarter openings (`hiring/lifecycle.rs:480`). | Weekly, by the ranked payment that exists for it (`settle_memberless_estate`, `custody/close.rs:83`), before the operating arrears. The other weekly passes skip a retained company, because they would pay tax before clients. The closure stays at the opening. |
| F6 | 6.6 | "A first bankruptcy may restart at once" is not in the script: it applies the wait to every bankruptcy. | The text. |
| F7 | 5.8 takeover | The text keeps the age of a debt that passes to a partner; the script starts it at 0. Example 8 needs the text. | The text. |
| F8 | 5.8 "with unpledged lots" | Silent on splitting a lot. The script gives whole lots. | By units, rounded down, so the row never gives more than it owes. What is still owed goes on to the set-off and the takeover. |
| F9 | 6.3 | Silent on coins set aside (Z) of a bankrupt: order reserves, bonds, deposits. | Orders and requests are cancelled first, as today (`merchants/bankrupt.rs:46-114`), so Z returns to the row and is paid out by 6.4. |
| F10 | 5.4 "Callers today" | The list misses four paths that move or count row coins of a company: `payable_without_reserve_limit` (`hiring.rs:511-563`), `pay_from_estate` (`custody/payment.rs:309-346`), the member coins inside a relocation (`relocation/cash.rs:12`, `:245-261`), and the sale of a vehicle (`merchant_vehicles.rs`, `order_system.rs:399-455`). | All four are in Tasks 8 and 9. Readers that only rank or forecast are listed in Task 8 as unchanged. |
| F11 | 8 step 1 of the opening | "Before exits are priced": `prepare_hires` (`hiring/lifecycle.rs:315`) also prices hires before the exits. | Settlement is the first call of `apply_opening`, before `prepare_hires`. |
| F12 | 10, old saves | After the two builds in flight join, statistics sections 22 to 24 and `agents.bonds` 1 are refused, so no save written before this package loads as a whole. | No migration (lead, 2026-12-23), which departs from the end of section 10. An older contracts section is refused with the version error. |
| F13 | 6.1 | In the script the pass of 6.1 also pays loans, and a loan's age counts for `bankrupt_weeks`. | The text: loans and bills keep their own service and limits. |
| F14 | 6.6 | The script does not let a company hire a dormant row; the text does. | The text. |
| F15 | 5.8 step 3 | "What then remains is priced and paid by the receiving group, or becomes severance" does not close when the leaver owes more than it still holds. Example (script): two partners with S 100 each, company 0 coins, an unearned deposit of 80 spent: E −80, C −40, the leaver holds nothing, and a deposit is no debt it could take over. Tax not yet assessed has the same shape. | **[User 12-23]** Priced and severance-bearing is at most what the row holds after the hand-over, `min(excess, h)`, nothing when h ≤ 0. The rest is the leaver's own debt to the company (design, section 16). The partners who stay bear nothing at the exit. |
| F16 | 5.8 closure, V50 | V50 sets the transfer price of a returning row off against the spin-off claim. A last partner has no excess, so no price, so nothing is set off. The design says only that the claim's rest is written off (V11). | The company pays the claim from its coins after ranks ① to ④; the rest is written off. No set-off. |

F3, F6, F7, F13 and F14 are places where only the script departs; the text is clear and is followed. F1, F2, F4, F5, F8 and F16 choose between readings that give different people money; the lead confirmed them. The user decided F15. None changes an approved value.

## Global Constraints

- **[User 12-23]** The company tops up working cash and takes a contract share of the profit; capital returns before anything is shared; a loss is carried. Trading companies and carriers are general partnerships; profit is paid by stake; the draw on members is unlimited liability for the company's debts only. Bankruptcy ends the debts. The levy reaches a member's own capital.
- No rule creates or destroys coins. Every movement is a journal transfer; a write-off is an accrual and moves none. No account goes below 0. No saved figure is ever negative.
- **NPC only:** Part E has only NPC parties (D5). Parts B and C also apply to rows the player owns. A direct hire of a facility has no stake and no working account; its behaviour does not change.
- Formulas of 5.3 are used exactly. Amounts multiply in `i128`, divide once and round down; splits use the one split function.
- A, K, F, X, P, L, W are in the currency of the row's home; S, S0, E, G, C in that of the company's home.
- Config values are placeholders behind the keys below and are not written into `data/free/config.csv` or `data/fullscale/config.csv`, so the data hash does not move.
- **Save version:** `agents.contracts` goes from 13 to **14**. **No migration:** a section below 14 is refused with the version error, as the other packages do. No whole save from before this package loads after the joins, and fixtures are re-recorded at the M3 join.
- Tests check mechanisms and technical errors. No test pins a number recorded from a run. The design's worked examples are derived by hand and are pinned. A scripted test asserts the state its rule reads before the outcome.
- No repair of an old test removes an assertion without an equal or stronger one.
- Golden fixtures are re-recorded at a later join; hash equality is no gate. No long run and no bench belong to this package.
- One commit per task, by explicit path, with the co-author trailer. Never `git add -A`, never skip hooks. The repository is public: nothing personal in code, tests, reports or commits.
- Reports: `.superpowers/sdd/merchant-exits/task-N-report.md` (`git add -f`). A question for the user goes to the Planner first.

### Config keys

New file `engine/fes-data/src/config/merchant_exits.rs`, struct `MerchantExits`, field `config.merchant_exits`.

| Key | Field | Default | Refused |
|---|---|---|---|
| `merchants.profit_share_trading_permille` | `profit_share_trading: i64` | 500 | outside 0..=1000 |
| `merchants.profit_share_carrier_permille` | `profit_share_carrier: i64` | 500 | outside 0..=1000 |
| `merchants.trade_weeks_trading` | `trade_weeks_trading: i32` | 8 | below 1 |
| `merchants.trade_weeks_carrier` | `trade_weeks_carrier: i32` | 8 | below 1 |
| `merchants.capital_ceiling` | `capital_ceiling: i64` (× W) | 5 | below 1 |
| `merchants.loss_limit` | `loss_limit: i64` (× W) | 3 | below 1 |
| `merchants.partner_reserve_weeks` | `partner_reserve_weeks: i32` | 13 | below 0 |
| `merchants.stall_weeks` | `stall_weeks: i32` | 13 | below 1 |
| `merchants.idle_weeks` | `idle_weeks: i32` | 26 | below 1 |
| `merchants.loan_default_weeks` | `loan_default_weeks: i32` | 26 | not above `bank.grace_weeks` |
| `merchants.bill_default_weeks` | `bill_default_weeks: i32` | 13 | below 1 |
| `merchants.exit_wait_weeks` | `exit_wait_weeks: i32` | 13 | below 1 |
| `merchants.restart_wait_weeks` | `restart_wait_weeks: i32` | 52 | below 0 |
| `merchants.loan_wait_weeks` | `loan_wait_weeks: i32` | 52 | below 0 |

`merchants.bankrupt_weeks` (5) keeps its name; it now counts the age of the oldest unpaid debt (A24).

### Tags

Transfer kinds **49 `ProfitShare`, 50 `PartnerDistribution`, 51 `EstateRecovery`** (47 `CrownGrant` and 48 `RoadToll` belong to the builds in flight). `DebtKind` **11 `OwnUpkeep`, 12 `OwnRouteFee`**. Group kind **11 `KIND_MERCHANT_ESTATE`**. No new account tag: an estate is a group.

## Review Focus

1. **A member whose home currency differs from the company's.** The model knows one currency. A call, a settlement and a leaving across two currencies must conserve coins per currency, record the row's side in the account and leave the fee with the company. Tests in Task 9 (`a_call_across_currencies_books_the_rows_side`), Task 11 and Task 14 (`..._across_currencies_...`).
2. **A company that relocates while its members carry K, F and coins in the relocation wallet.** Those coins count as Z; the figures before and after differ only by rate and fee. Test in Task 12 (`a_relocating_company_keeps_its_figures`).
3. **Goods of an estate that spoil.** A pledged lot decays to 0 units: its lien becomes an open claim without a lot, nothing panics, and the estate can still end. Test in Task 4 (`a_lien_on_a_spoiled_lot_becomes_an_open_claim`).
4. **A creditor that no longer exists.** The bank, facility or former partner that a claim names has failed, closed or restarted when the estate pays. The coins reach `Account::canonical`, or the estate of the former partner, never a dead account. Test in Task 5 (`a_recovery_for_a_gone_creditor_reaches_its_successor`).
5. **Large figures.** A stake times a profit above `i64::MAX`. The split stays exact and does not overflow. Test in Task 2 (`the_split_is_exact_for_the_largest_amounts`).

---

## What the engine does today

| Subject | Where | What it does |
|---|---|---|
| Employer of a row | `intermediation/hiring.rs:29-41` `payroll_employer` | Company of a member, or facility group of a direct hire |
| Draw on members | `intermediation/hiring.rs:74-124` `fund_group_cash_from` | Group coins, then all coins of the rows, in row order, `InternalFunding` |
| Opening sweep | `seeding/opening.rs:98-124` | Coins above working cash go to the group; nothing records whose they were |
| Company formed later | `intermediation/hiring/succession.rs:228-283` `form_company` | Buyout or spin-off with an interest-free claim |
| Quarter opening | `intermediation/hiring/lifecycle.rs:309-394` `apply_opening` | Hires priced, exits planned and applied, companies settled, hires completed, roles applied; replayed from `OpeningCheckpoint` after a decline |
| Leaving | `lifecycle.rs:838-921` `release`; `succession.rs:650-688` `close_with_member`, `:690-697` `retain_estate`, `:721-748` `settle_final_estate` | Price at market, severance, closure; unpaid debts written off at `:828-865` |
| Forced dismissal | `intermediation/hiring.rs:583-622` `update_dismissals`; `hiring/mandatory.rs` | Missed wages only |
| Own-account upkeep | `merchants/job.rs:751-778` | Shortfall is a journal note; `negative_weeks` counts, one paid week resets it |
| Bankruptcy | `merchants/bankrupt.rs:39-114`, `:120-199`, `:201-257` | Blocked by a loan, a bill, a contract, another continent or a poor group |
| Seizure | `bank_npc.rs:265-346` | Returns on another continent (`:270-272`) |
| Retry of bills | `credit/secured.rs:641-687` `service_bills` | Recourse without an end |
| Levy | `labor_market.rs:82-150` `pay_wages` | Skips employed rows; runs after payroll |
| Week end | `../pipeline.rs:282-346` `finish_turn` | Company tax, operating arrears, statistics |
| Sale proceeds | `../economy/settlement/charges.rs:75-108` `cash_sale_as` → `credit/liens.rs` `settle_liens` | One place where a sold lot, by cell and sequence, is paid to its owner |

## Decisions of this plan

These answer section 15 of the design and what the code left open.

| Question | Decision |
|---|---|
| A member without a working account | `move_coins` and `fund_group_cash_from` treat it as today. Only unit tests have such rows; Task 17 asserts that no simulated member lacks an account. This keeps the tests of direct hires and old rigs unchanged. |
| Where capital debts live | In a list of their own, `PartnershipBook.capital_debts`, not in `debts`: they are junior to everything, every reader of `debts` would have to exclude them, and they need three extra fields. |
| What a leaver owes beyond what it holds (F15) | **[User 12-23]** A `CapitalDebt` with debtor `Account::Merchant(row)` and creditor `Account::Group(company)`, `made` and `taken_over` = the turn of the exit, in the company's currency. No new kind: the record holds any debtor and creditor, `PartnershipBook::valid` is new code and accepts this pair (a taken-over capital debt has a merchant debtor already), and rank ⑧, the age from `taken_over`, collection, D and write-off then apply unchanged. Paid to the company as `InternalFunding` (capital in, no income), from an estate as `EstateRecovery`. `holds_receivables` (`succession.rs:750`) does not read the book, so the claim never blocks a closure. |
| Own debts of a row | In `debts` with debtor `Account::Merchant(row)`, and the tolls of a carriage it ships, which stay in `carriage_progress[id].toll_arrears` with their dispatch (`merchants/job_freight/payments.rs:262-284`). One iterator, `own_debts`, reads both stores; age, collection, D and write-off use it. `run_payroll`, `collect_arrears` and `collect_operating_arrears` skip such a debt when the row is on its own account; the pass of 6.1 serves it. A severance debt of an employed row stays in `collect_arrears`. |
| One debt between two debtors | Two records with the same creditor, currency, kind, week and row; the sum does not change. A split record is inserted directly after the original. |
| Client claims taken over | The remaining sum leaves `custody.claims` (new field `passed` of `CustodyClaim`) and enters `debts` as `Shipper` or `Consignor` with the row as debtor. `CustodyLedger::valid` accepts it. |
| K* inside a payment pass | Computed only when K > 0; otherwise it is 0. Goods are valued only then. The passes take the debts out of the table while they pay (`hiring.rs:446`, `arrears.rs:151`, `:208`, `custody/payment.rs:181`, `:255`, `:358`, `:404`), so every figure takes the detached debts as an argument (`taken`); read from the table alone, D would be 0 and K* too high. `home_market_value` (`hiring/valuation.rs:202-210`) takes `(world, nodes, …)` instead of the context, so the payers can call it. |
| F when several rows carry one contract | By units delivered in that settlement, with the split function. A detailed contract names its carrying row (`carriage_assignments[&id].row`); an aggregate one the rows in `Shipment.carrying_row`. A settlement with no carrying row is not credited to anyone: it is company income. |
| 5.4 inside the merchant job | `JobState::take_from` takes the `PartnershipBook` out of the contracts table, `restore` puts it back. `MemberPurse` is implemented by a world purse and by `DetailedJob`. |
| Tax not yet assessed | `pending_assessment(world, group)` is cut out of `assess_pending` (`intermediation/tax/weekly.rs:479-565`) as a pure function; `assess_pending` uses it. |
| Lots of an estate | Titled to `Account::Group(estate)` on the shelf. The estate's record names them by (cell, arrival sequence), as `PaidLot` does, so `cash_sale_as` can tell which claim a sale pays. |
| Goods without a shelf | `StoredGoods` in the estate's record, with node, good, units, basis and freight source. `stats/inventory.rs:123` `market_inventory` and the goods conservation of the test helpers count them. |
| Client goods held by an estate | `ClientGoods` with contract and owner. The estate group is the holder of record: `CustodyLedger::valid` (`custody.rs:86-122`) and `valid_carriage_title` (`contracts.rs:288`) count its units as held, and `retry_returns` and `closing_transports` (`custody/close.rs:269-330`) read them there besides the carrying row. When the goods are back on a shelf in the owner's name, the entry ends. |
| Held arrival | No field: while held, `destination == node` and `arrival_turn` is the first held week (`merchants/job.rs:556-560`). `ExitRecord.waiting_since` serves custody and client goods. |
| Working or idle | At week end a row works when it travels, has a request lot, an open carriage assignment or a booking. A stepped member that does none of these gets one idle week. An unstepped member and one in a wait of 6.2 (held arrival, client goods) keep their counts: a wait neither counts nor resets. A week that works sets both counts to 0. |
| Mark | `Dismissal.trigger = Some(turn)`, `last_week = turn`, `weeks = 0`, plus the cause. `update_dismissals` never restarts a record whose `trigger` is set. |
| `negative_cash_weeks` of merchants | Its two readers move to the age of the oldest debt. The column stays in the save layout, is written 0 and is read by nobody; it goes at the next change of that section. |
| Tax on recoveries and ended debts | None: neither is income of the row. A surplus paid to the owner is the owner's disposal proceeds (A15). |
| Severance tax in the pass of 6.1 | Paid through `pay_severance_tax_arrears` (`income_tax.rs:302-325`), which moves the opening-cash reference. |
| Player-owned rows | Restart from `Account::Group(group)` as for others; if the group is the player's, `Account::canonical` names the purse. The test builds such a row by setting `owner`. |
| Safety span of time deposits | `term::safety_weeks` (`private_banks/term.rs:292-298`) stays. It covers the weeks until cargo is seized; what remains after that is unsecured and may now be lost later, not earlier. |
| `split` in `private_banks/term.rs:267-290` | Not reused: it gives the rest to the largest weight and nothing for a zero total. |

**Save.** Section `agents.contracts` 14 adds, after the relocations, `PartnershipBook` and `ExitBook`; `Dismissal` gains `cause` and `CustodyClaim` gains `passed`. `version()` (`contracts.rs:352`) then always answers 14 and the layout is always that of 13 (tax flag and relocations, also when empty) plus the books. `reads_version` accepts 14 only, as `agents.private_banks` does (`private_banks/mod.rs:92`), so the branches of `read` for older layouts and `legacy_fixture` go. Both new fields are plain fields of their `saved_record!`. `SupplyTerms.pending_legacy_close` and its closing pass stay: they are not part of this package. The books are part of `SettlementUndo` (`contracts/settlement_undo.rs:87-110`).

## File map

| File | Responsibility |
|---|---|
| Create `engine/fes-data/src/config/merchant_exits.rs` | The 14 keys, defaults and refusals |
| Create `intermediation/partnership.rs` | Module root; `PartnershipBook` and its queries |
| Create `intermediation/partnership/records.rs` | Saved records and their validity |
| Create `intermediation/partnership/split.rs` | The split function |
| Create `intermediation/partnership/figures.rs` | Every derived figure of 5.3; pure |
| Create `intermediation/partnership/assets.rs` | Reads coins, goods, Z, debts of a row and a company from the world |
| Create `intermediation/partnership/purse.rs` | `Purpose`, `MemberPurse`, `move_coins` |
| Create `intermediation/partnership/entry.rs` | Stake and account at entry |
| Create `intermediation/partnership/call.rs` | The call on partners |
| Modify `../economy/markets/lots/succession.rs` | Move chosen lots, or part of one, between any two titles |
| Create `intermediation/partnership/quarter.rs` | Settlement (5.6) and payout (5.7) |
| Create `intermediation/partnership/week.rs` | Free and payable coins, marks, top-up |
| Create `intermediation/partnership/leaving.rs` | 5.8: set-off, takeover, successor, capital debts |
| Create `intermediation/partnership/rig.rs` (`cfg(test)`) | `Firm`, the one fixture of all Part E tests |
| Create `merchants/exits.rs` | `ExitBook`, `ExitRecord`, `PayRank`, list of bankrupts |
| Create `merchants/exits/own_debts.rs` | Age, rank and collection of own debts |
| Create `merchants/exits/estate.rs` | `MerchantEstate`: goods, claims, receipts, end |
| Create `merchants/exits/dormancy.rs` | Dormant rows and restart |
| Modify `merchants/bankrupt.rs` | The settlement of 6.4 and 6.5 |
| Modify `merchants/{state,job,job_sales,job_coins,job_trip,system}.rs`, `merchants/job_freight/{payments,settle}.rs` | Debts instead of notes; the book in the job; outlays through `move_coins` |
| Modify `intermediation/hiring.rs`, `hiring/{lifecycle,mandatory,succession,valuation}.rs`, `intermediation/{arrears,state,custody}.rs`, `custody/{payment,freight,close}.rs`, `tax/weekly.rs`, `relocation/{cash,schedule}.rs`, `carriage/{dispatch,market_load}.rs` | Seams of 5.4, 5.8 and 8 |
| Modify `bank_npc.rs`, `credit/{secured,liens}.rs`, `merchants/flow_job.rs`, `production/job/purchase.rs`, `private_banks/lender.rs`, `merchant_vehicles.rs`, `order_system.rs` | Part C, liens of an estate, vehicle |
| Modify `labor_market.rs`, `../pipeline.rs` | Levy and step 7 |
| Modify `groups.rs`, `contracts.rs`, `contracts/settlement_undo.rs`, `../stats/{journal,save,cash_tables,inventory}.rs` | Kinds, section 14, undo |
| Create `../stats/merchant_exits.rs` | Counters of section 10 |
| Create `engine/fes-sim/tests/merchant_exits.rs` | Save and load, property run |
| Create `engine/fes-sim/examples/merchant_exits_report.rs` | The measurement of section 11 |

## Order

0 base · 1 keys and kinds · 2 records and figures · **B/C:** 3 own debts · 4 estate · 5 bankruptcy completes · 6 waits, dormancy, restart · 7 loans and bills · **E:** 8 one mover · 9 the call · 10 stakes at entry · 11 settlement and payout · 12 top-up, vehicle, relocation · 13 marks · 14 leaving · 15 last partner, successor, retained company · 16 levy · 17 counters and property test · 18 measurement and gate.

It differs from the lead's suggested cut in two points. Parts B and C come first: a leaver's debts (14) need an owner who can go bankrupt, and today employed rows never reach bankruptcy through upkeep (`merchants/job.rs:770`), so B alone leaves members as they are. The call comes before any real account exists: a draw that knows only A would push A below 0 or leave a wage unpaid. Tasks 8 and 9 are therefore tested on accounts that `Firm` builds; real companies get them in Task 10.

---

### Task 0: Fix the base and check the seams

**Files:** Create `.superpowers/sdd/merchant-exits/task-0-report.md`

- [ ] **Step 1:** Cut the build branch from `origin/claude/plan4a-impl` after `claude/state-bond-c1b` and `claude/stats-history-build` have joined. Record the commit.
- [ ] **Step 2:** For each `file:line` of this plan, write the line of the new base into the report where it moved. Stop and ask the Planner if a function named here no longer exists.
- [ ] **Step 3:** Search for callers that appeared since: `rg -n "InternalFunding|fund_group_cash|pay_from_unit|pay_from_unit_with|fund_carriage_row|pay_funded_outlay" engine/fes-sim/src`. Compare with Task 8's list; add what is new.
- [ ] **Step 4:** Settle the collisions of "What collides with the two builds in flight" and write the free tags, the version of `agents.contracts` and of the statistics sections into the report.
- [ ] **Step 5:** Run `cargo nextest run -p fes-sim --all-features -E 'test(merchant) | test(intermediation) | test(contracts)'`. Expected: PASS. Failures of the base are reported, not repaired.
- [ ] **Step 6:** Commit the report.

---

### Task 1: Config keys and transfer kinds

**Goal:** The keys exist and are validated; the three kinds are written, read and classed. Spec 10, 12.

**Files:** Create `engine/fes-data/src/config/merchant_exits.rs`. Modify `engine/fes-data/src/config/{mod,fields,defaults,parity}.rs`, `../stats/{journal,save,cash_tables}.rs`, every exhaustive match on `TransferKind` the compiler names. Test: `engine/fes-data/tests/config.rs`, `../stats/cash_tables.rs`.

**Interfaces — Produces**

```rust
pub struct MerchantExits { /* the 14 fields of the table "Config keys" */ }
impl MerchantExits {
    pub fn trade_weeks(&self, carrier: bool) -> i32;
    pub fn profit_share(&self, carrier: bool) -> i64;   // permille
}
// TransferKind: ProfitShare = 49, PartnerDistribution = 50, EstateRecovery = 51
```

- [ ] **Step 1: Failing tests.** In `FAILURES` (`tests/config.rs:264`) one row per refusal of the key table, for example `("merchants.trade_weeks_trading,0", "merchants.trade_weeks_trading must be >= 1.")` and `("merchants.loan_default_weeks,4", "merchants.loan_default_weeks must be above bank.grace_weeks.")`. And:

```rust
#[test] fn merchant_exit_defaults() { let c = load_rows("").unwrap().merchant_exits; assert_eq!((c.profit_share_trading, c.trade_weeks_trading, c.capital_ceiling, c.loss_limit, c.loan_default_weeks), (500, 8, 5, 3, 26)); }
#[test] fn partnership_kinds_are_internal_and_recovery_is_not() { /* group consolidation */ assert!(is_internal(ProfitShare) && is_internal(PartnerDistribution) && !is_internal(EstateRecovery)); }
#[test] fn the_new_kinds_survive_a_save() { for k in [ProfitShare, PartnerDistribution, EstateRecovery] { assert_eq!(kind_from_tag(tag_of(k)), k); } }
```

  `is_internal`, `kind_from_tag` and `tag_of` stand for the existing accessors at `../stats/aggregate.rs:478` and `../stats/save.rs:910-921`; if one is not a function yet, make it one.
- [ ] **Step 2:** Run `cargo nextest run -p fes-data -E 'test(config)'` and `cargo nextest run -p fes-sim --all-features -E 'test(kinds)'`. Expected: FAIL.
- [ ] **Step 3:** Implement. The check of `loan_default_weeks` runs after `bank.grace_weeks` is read. Labels in `cash_tables.rs`: "이익 분배", "출자자 배당", "파산 회수"; class of the first two `Adjustment` as `InternalFunding`, of the third as `WriteOff`'s counterpart: a loss recovered, not income from work.
- [ ] **Step 4:** Run both again. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 1: config keys and transfer kinds`.

---

### Task 2: Saved records and figures

**Goal:** The books exist, are saved in section 14, and every derived figure is one pure function. Nothing uses them yet. Spec 5.2, 5.3, 10.

**Files:** Create `intermediation/partnership.rs`, `partnership/{records,split,figures,assets,rig}.rs`, `merchants/exits.rs`. Modify `contracts.rs:16-24`, `:352-412`, `contracts/settlement_undo.rs:87-110`, `intermediation/state.rs:241-300`, `intermediation/custody.rs:44-60`, `intermediation/hiring/valuation.rs:202-210`, `intermediation/tax/weekly.rs:479-565`. Test: inline in `figures.rs`, `split.rs`; `contracts/contracts_tests.rs`; `engine/fes-sim/tests/old_save.rs`.

**Interfaces — Produces**

```rust
// partnership/records.rs — saved_record! / saved_enum!
enum StakeForm { Closed = 0, Traded = 1 }
enum Liability { Unlimited = 0, Limited = 1 }
struct Stake { company: i32, stake: i64 /*S*/, base: i64 /*S0*/, currency: i32, liability: Liability }
struct WorkingAccount { company: i32, capital: i64 /*A*/, own: i64 /*K*/, held: i64 /*F*/, lost: i64 /*X*/,
    share: i64 /*permille*/, currency: i32, since: i32, stalled: i32, idle: i32 }
struct CapitalDebt { debtor: Account, creditor: Account, currency: i32, made: i32, taken_over: Option<i32>,
    before_successor: bool, outstanding: i64 }
struct PartnershipBook { forms: BTreeMap<i32, StakeForm>, stakes: BTreeMap<i32, Stake>,
    accounts: BTreeMap<i32, WorkingAccount>, capital_debts: Vec<CapitalDebt> }
impl PartnershipBook { fn partners(&self, company: i32) -> Vec<i32>;  /* row order */ fn members(&self, company: i32) -> Vec<i32>; fn valid(&self, world: &WorldState) -> bool; }

// intermediation/state.rs
enum DismissalCause { Wage = 0, Loss = 1, Stall = 2, Idle = 3, Loan = 4, Bill = 5 }   // Dismissal.cause

// merchants/exits.rs
struct ExitRecord { dormant_since: Option<i32>, bankrupt_week: Option<i32>, restart_from: Option<i32>,
    credit_lost_week: Option<i32>, waiting_since: Option<i32> }
struct ExitBook { rows: BTreeMap<i32, ExitRecord> }   // Task 4 adds `estates`; section 14 is not released before the package ends

// partnership/split.rs
fn split(amount: i64, weights: &[i64]) -> Vec<i64>;

// partnership/figures.rs — pure, row's currency
struct RowAssets { coins: i64, lots: i64, lots_at_cost: i64, set_aside: i64, vehicle: i64, own_debts: i64, tagged_debts: i64 }
struct RowFigures<'a> { account: &'a WorkingAccount, assets: &'a RowAssets }
impl RowFigures<'_> { fn debts(&self) -> i64; /*D*/ fn left(&self) -> i64; /*N*/ fn own_left(&self) -> i64; /*K**/
    fn profit(&self) -> i64; /*P*/ fn loss(&self) -> i64; /*L*/ fn holding(&self) -> i64; /*h*/ }
struct CompanyFigures { coins: i64, lots: i64, set_aside: i64, claims: i64 /* what former partners owe it, F15 */, rows: i64 /* Σ(h − K*) converted */, debts: i64,
    capital_debts: i64, spin_off: i64, deposits: i64, tax_due: i64 }
impl CompanyFigures { fn equity(&self) -> i64; fn gain(&self, stakes: &[&Stake]) -> i64; fn parts(&self, stakes: &[&Stake]) -> Vec<i64>; }

// partnership/assets.rs
// `taken`: debts a payment pass holds outside the table; empty elsewhere
fn row_assets(world: &WorldState, nodes: &NodeTable, taken: &[Debt], row: i32) -> RowAssets;
fn company_figures(world: &WorldState, nodes: &NodeTable, taken: &[Debt], company: i32) -> CompanyFigures;
fn own_debts<'a>(world: &'a WorldState, taken: &'a [Debt], row: i32) -> impl Iterator<Item = &'a Debt>; // both stores
fn working_cash(world: &WorldState, config: &SimulationConfig, row: i32) -> i64;   // W
fn weekly_upkeep(world: &WorldState, config: &SimulationConfig, row: i32) -> i64;  // merchants/job.rs:780-787 calls it too

// intermediation/tax/weekly.rs
fn pending_assessment(world: &WorldState, group: i32) -> BTreeMap<(i32 /*nation*/, i32 /*currency*/), i64>; // tax less advances

// partnership/rig.rs, cfg(test)
struct Firm { ctx: SimContext, company: i32, rows: Vec<i32> }
impl Firm { fn trading() -> Self; fn carrier() -> Self; fn company_coins(self, coins: i64) -> Self;
    fn partner(self, coins: i64, s: i64, a: i64, k: i64) -> Self; /* S0 = S */ fn hire(self, coins: i64, a: i64, k: i64) -> Self;
    fn lots(self, row: usize, cost: i64) -> Self; fn wages(self, coins: i64) -> Self; /* open wage debt */
    fn cash(&self, row: usize) -> i64; fn account(&self, row: usize) -> &WorkingAccount; fn stake(&self, row: usize) -> &Stake;
    fn figures(&self) -> CompanyFigures; fn total_coins(&self) -> i64; }
```

Decisions the builder cannot make:

- `lots` is the lower of tax cost and home-market value, per lot; `lots_at_cost` is tax cost. Both count own cargo (`scans::owned_cargo`) and shelf lots titled to the row.
- `set_aside` of a row: `RequestBoard` bonds (`requests/lots.rs:67`), order reserves (`order_system.rs:122`), `prepaid` where it is the buyer, escrow it paid, its part of a relocation manifest. Of a company: the same with `Account::Group`.
- `tagged_debts`: open `EmployerUpkeep`, `EmployerRouteFee` and `Toll` with `debt.row == Some(row)` and the company as debtor, plus damages and penalties due and unpaid of contracts the row carries (`carriage_progress`). Wages are not tagged.
- `deposits`: `prepaid` of contracts whose seller is the company, less `AdvanceRefund` debts already recorded.
- `Firm` sets upkeep 5 a week, reserve 12, trade weeks 8, neutral trait and vehicle, wage 0, so **W = 100**; `Firm::trading` asserts it.
- The four new records enter `SettlementUndo::begin` and `apply` as clones of the two books.

- [ ] **Step 1: Failing tests.**

```rust
#[test] fn a_split_adds_up_and_favours_the_largest_remainder() { assert_eq!(split(60, &[300, 100]), [45, 15]); assert_eq!(split(100, &[1, 1, 1]), [34, 33, 33]); assert_eq!(split(5, &[0, 0]), [3, 2]); }
#[test] fn the_split_is_exact_for_the_largest_amounts() { let w = [i64::MAX, i64::MAX - 1, 1]; assert_eq!(split(i64::MAX, &w).iter().map(|&p| i128::from(p)).sum::<i128>(), i128::from(i64::MAX)); }
#[test] fn example_6_loss_and_equity() { /* R1 A 230 K 40 coins 30 lots 70; R2 A 100 coins 100; S 165 each */ assert_eq!((r1.loss(), r1.own_left()), (130, 0)); assert_eq!((c.equity(), c.gain(&s)), (200, -130)); assert_eq!(c.parts(&s), [100, 100]); }
#[test] fn example_6_goods_are_not_a_loss() { /* A 300, coins 60, lots at cost 250 */ assert_eq!(row.loss(), -10); }
#[test] fn example_10_a_trading_loss_falls_on_the_own_capital_first() { /* A 0 K 300 coins 100 */ assert_eq!(row.own_left(), 100); }
#[test] fn example_11_a_deficit_is_shared_by_the_first_stake() { /* S 180, 100; S0 100, 100; E −120 */ assert_eq!(c.parts(&s), [-20, -100]); }
#[test] fn dead_stock_counts_at_its_market_value() { /* cost 90, home price 40 */ assert_eq!((a.lots, a.lots_at_cost), (40, 90)); }
#[test] fn a_bond_and_a_deposit_count_as_coins_set_aside() { assert_eq!(a.set_aside, bond + prepaid); }
#[test] fn pending_assessment_equals_what_the_assessment_posts() { let before = pending_assessment(&world, g); assess(&mut world); assert_eq!(before, posted_net_tax(&world, g)); }
#[test] fn debts_held_by_a_payment_pass_still_count() { let taken = take_debts(&mut world); assert_eq!(row_assets(&world, nodes, &taken, row), before); }
#[test] fn section_14_round_trips_both_books() { assert_eq!(reread(&table).partnership, table.partnership); assert_eq!(reread(&table).exits, table.exits); }
#[test] fn a_contracts_section_before_the_books_is_refused() { /* tests/old_save.rs, as for `agents.private_banks` */ for v in 11..=13 { assert!(load_error(v).contains(&format!("agents.contracts section version {v}"))); } }
#[test] fn the_settlement_undo_restores_both_books() { let bytes = section(&table); let undo = begin(&mut table); touch_books(&mut table); undo.apply(&mut table); assert_eq!(section(&table), bytes); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(partnership) | test(contracts)'`. Expected: FAIL (module missing).
- [ ] **Step 3:** Implement. `pending_assessment` is cut out of `assess_pending`; the existing tax tests prove that nothing moved.
- [ ] **Step 4:** Run the same, then `-E 'test(tax)'`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 2: saved books and figures`.

---

### Task 3: Own debts are debts

**Goal:** What an own-account row does not pay becomes a saved debt, is collected right after it acts, and its age replaces the count of weeks. Spec 6.1, A22, A24, 8 (step 2).

**Files:** Create `merchants/exits/own_debts.rs`. Modify `merchants/job.rs:751-778`, `merchants/job_sales.rs:197-201`, `merchants/state.rs:93`, `:149`, `merchants/system.rs:467-484`, `merchants/job_coins.rs:449-475`, `merchants/job_freight/payments.rs:135-180`, `intermediation/hiring.rs:447-453`, `intermediation/arrears.rs:13-99`, `:140-179`, `merchants/bankrupt.rs:182`.

**Interfaces — Produces**

```rust
enum PayRank { Wage = 2, Client = 3, Tax = 4, Operating = 6, Credit = 7, Capital = 8 }   // merchants/exits.rs
fn on_own_account(world: &WorldState, row: i32) -> bool;                   // no payroll employer
fn rank_of(kind: DebtKind) -> PayRank;                                     // Shipper, Consignor, AdvanceRefund → Client (F1)
fn oldest_age(world: &WorldState, row: i32) -> i32;                        // 0 without an open own debt; capital debts from `taken_over`
enum BankruptcyCause { OwnDebt, Loan, Bill }                               // Loan and Bill from Task 7
fn list_bankrupts(ctx: &SimContext) -> Vec<(i32, BankruptcyCause)>;        // row order, own-account rows only
fn collect_own_debts(ctx: &mut SimContext, budget: &mut ExchangeBudget);   // rows in order; oldest week, then rank, then creditor
// JobState: debt_age: Vec<i32>, filled in take_from, read by lasts_the_trip and by the list of bankrupts
```

- `pay_upkeep` and `pay_linked_carriage_cost` replace `unpaid(…)` for own-account rows with `accrue_job_debt`, kinds `OwnUpkeep` (paid as `Wage`, as today) and `OwnRouteFee`. The journal accrual stays, so statistics do not change.
- `record_job_debts` moves a toll to the group only for a member.
- The list is still handled by today's `go_bankrupt_all`. When its `recapitalize` succeeds, the row's own debts are written off there (`WriteOff`), or the new starting capital would pay the old debts. Task 5 replaces both.
- The dispatch link of a shipper's toll survives collection (`restore_linked_tolls`, `arrears.rs:219`).

- [ ] **Step 1: Failing tests** (`own_debts.rs`):

```rust
#[test] fn unpaid_upkeep_is_owed_with_its_week() { assert_eq!(debts, [(OwnUpkeep, turn, 10)]); }
#[test] fn a_row_that_can_pay_is_not_bankrupt() { /* 6.7: five weeks of 10, sells for 500 */ assert_eq!(oldest_age, 5); collect(); assert_eq!((cash, open_debts), (450, 0)); assert!(list_bankrupts().is_empty()); }
#[test] fn part_payment_takes_the_oldest_weeks() { /* sells for 30 */ assert_eq!((cash, open), (0, 20)); assert_eq!(oldest_age, 2); assert!(list_bankrupts().is_empty()); }
#[test] fn one_paid_week_does_not_reset_the_age() { /* week 1 unpaid, weeks 2–5 paid, nothing left over */ assert_eq!(oldest_age, 5); assert_eq!(list_bankrupts(), [row]); }
#[test] fn equal_ages_are_paid_by_rank() { /* wage taken over 10, tax 10, upkeep 10; coins 15 */ assert_eq!(left, [(Tax, 5), (OwnUpkeep, 10)]); }
#[test] fn payroll_and_arrears_leave_an_own_account_debt_alone() { run_payroll(); collect_arrears(); collect_operating_arrears(); assert_eq!(debts, before); }
#[test] fn a_shippers_toll_is_collected_aged_and_written_off() { /* toll_arrears of a carriage shipped by an own-account row */ assert_eq!(oldest_age, 5); collect_part(); assert_eq!(link, dispatch); bankrupt(); assert_eq!(toll_arrears, []); }
#[test] fn severance_tax_keeps_the_opening_cash_reference() { assert_eq!(merchant_start_after, merchant_start_before - paid_from_opening); }
#[test] fn the_age_decides_whether_a_row_lasts_a_trip() { /* age 3, route 1, limit 5 */ assert!(lasts); /* route 2 */ assert!(!lasts); }
```

  For the severance test read the rule at `income_tax.rs:302-325` and assert the same relation the direct call gives.
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(own_debts)'`. Expected: FAIL.
- [ ] **Step 3:** Implement; call `collect_own_debts` in `run_job` directly after `accept_supply_arrivals`.
- [ ] **Step 4:** Repair the tests of this task in the table below. Run `-E 'test(own_debts) | test(merchant) | test(arrears) | test(payment_tests)'`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 3: own debts of a merchant are saved and collected`.

---

### Task 4: The estate

**Goal:** A saved estate holds goods and claims, sells through the ordinary shelf, and pays claims by lot and rank. Spec 6.3, 6.4, 6.5 (recoveries).

**Files:** Create `merchants/exits/estate.rs`. Modify `groups.rs:24-26`, `:123-127`, `credit/liens.rs`, `../economy/markets/storage.rs:200-250`, `../stats/inventory.rs:123`, `private_banks/lender.rs`, `intermediation/tax/scope.rs:47` (not a taxpayer), `policy_system.rs:304` (excluded like a closed company), `../world/mod.rs:307`.

**Interfaces — Produces**

```rust
struct Lien { cell: i32, sequence: u64, units: i32 }
struct EstateClaim { rank: PayRank, creditor: Account, liens: Vec<Lien> /* a bill can hold parts of several lots */, open: i64, currency: i32 }
struct EstateBatch { owner: i32 /*group*/, week: i32, lots: Vec<(i32, u64)>, claims: Vec<EstateClaim> }
struct StoredGoods { batch: i32 /*week*/, node: i32, good: i32, lot: CargoLot }
struct ClientGoods { contract: i32, owner: Account, node: i32, good: i32, lot: CargoLot }
struct MerchantEstate { group: i32, batches: Vec<EstateBatch>, stored: Vec<StoredGoods>, client: Vec<ClientGoods>, receipts: Vec<(i32, u64, i64)> }
fn open_batch(ctx: &mut SimContext, row: i32) -> i32 /*estate group*/;                 // creates or reuses the row's group
fn take_shelf_lots(ctx: &mut SimContext, row: i32);                                    // retitle, keep sequence, move storage balance
fn store_goods(ctx: &mut SimContext, row: i32, goods: StoredGoods);
fn note_receipt(world: &mut WorldState, seller: Account, lot: &PaidLot);                // called by settle_liens
fn pay_estates(ctx: &mut SimContext, budget: &mut ExchangeBudget);                      // weekly: shelve stored goods, pay, end
fn move_storage_account(&mut self, from: Account, to: Account);                         // MarketStore
fn book_recovery(world: &mut WorldState, owed: Owed, from: Account, amount: i64);       // lender.rs, mirror of book_loss
```

- `ExitBook` gains `estates: BTreeMap<i32, MerchantEstate>`.
- A lien takes the price of its own units, free units are sold first, and charges fall on free units first, as `Liens::legs` does (`credit/liens.rs:102-112`).
- Every sale path reports the receipt before its early returns: the world version of `settle_liens` (`credit/liens.rs`), and the jobs' versions, which today return for any seller but a merchant or facility (`merchants/state.rs:236-241`, `merchants/flow_job.rs`, `production/job/purchase.rs`).
- Order of one receipt: the liens on that lot; then the claims of its batch by rank, pro rata inside ⑦ and ⑧ with `split`; then other batches (F2); then `Transfer` to the batch's owning group.
- Coins the estate gets outside a sale (a bill or capital debt it holds) belong to the batch that brought the claim.
- A lot found with fewer units after decay lowers its liens to the units left; at 0 the entry goes and the claim stays open at ⑦ without a lien.
- The estate ends when it has no lot, goods, claim of its own, client goods or coins; open claims are then dropped, because their loss is already booked. The group stays and is used again.
- An estate group is excluded wherever `KIND_COMPANY_ESTATE` is (`blocks_new_business`), from lending, policy, contract signing and upkeep.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_6_7_receipts_follow_lien_then_rank() { /* claims: ⑥ 25 and 10; ⑦ bank 140, bill 40 with lien on the lot */
    sell_cart(45); assert_eq!(paid_to([households, treasury, bank, holder]), [25, 10, 8, 2]);
    sell_lot(50);  assert_eq!(paid_to([bank, holder]), [20, 40]); assert_eq!(open(bank), 120); assert_eq!(coins(owner), 0); }
#[test] fn a_lien_takes_only_its_own_units() { /* lot of 10, 4 pledged, 8 sold at 5 */ assert_eq!((holder_got, rest_by_rank), (10, 30)); }
#[test] fn a_sale_inside_a_job_pays_the_estate_too() { for buyer in [Market, MerchantJob, FlowJob, Production] { assert_eq!(receipts(buyer), price); } }
#[test] fn an_estate_survives_a_load() { /* pledged lot, stored goods, client goods */ assert_eq!(payouts_after_load(), payouts_straight()); }
#[test] fn a_surplus_goes_to_the_owner_only_after_every_batch() { /* newer batch paid in full, older owes 30, receipt leaves 50 */ assert_eq!((older_open, coins(owner)), (0, 20)); }
#[test] fn a_lien_on_a_spoiled_lot_becomes_an_open_claim() { spoil_all(); pay_estates(); assert_eq!(claim.liens, []); assert_eq!(claim.open, 40); }
#[test] fn storage_owed_moves_with_the_lots_and_is_capped_by_proceeds() { assert_eq!(storage_owed(estate), 12); sell(10); assert_eq!((operator_got, claims_paid), (10, 0)); }
#[test] fn goods_without_a_shelf_wait_and_are_counted() { assert_eq!(goods_total(), before); free_room(); pay_estates(); assert_eq!((stored, on_shelf), (0, units)); }
#[test] fn an_empty_estate_ends_and_is_used_again() { assert!(!exists(row)); open_batch(row); assert_eq!(estate_group(row), first_group); }
#[test] fn an_estate_borrows_nothing_and_signs_nothing() { assert!(blocks_new_business(KIND_MERCHANT_ESTATE)); }
#[test] fn a_recovery_is_shared_as_the_loss_was() { /* loss 100: capital 60, deposits 40; recovery 10 */ assert_eq!((capital, deposits), (6, 4)); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(estate)'`. Expected: new tests FAIL, `hiring/estate_tests.rs` PASS.
- [ ] **Step 3:** Implement. `settle_liens` calls `note_receipt` when the seller is an estate group; inside the merchant job the receipts are kept in `Liens` and booked by `Liens::restore`, as bill payments are.
- [ ] **Step 4:** Run `-E 'test(estate) | test(lien) | test(storage) | test(inventory)'`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 4: the estate of a bankrupt merchant`.

---

### Task 5: Bankruptcy completes

**Goal:** A row on the list is settled in the same week: goods sold or moved to the estate, coins paid by rank, the rest written off once. Spec 6.1 (list), 6.2 (what no longer waits), 6.4, 6.5.

**Files:** Modify `merchants/bankrupt.rs:39-114`, `:201-350`, `merchants/bankrupt/titles.rs`, `merchants/system.rs:476-481`, `credit/secured.rs:609-613`, `bank_npc.rs:106-121`, `intermediation/hiring/succession.rs:817-822` (tolls join `LIQUIDATED`), `intermediation/state.rs:851-880` (a write-off may name a merchant).

**Interfaces**

- Consumes: `open_batch`, `take_shelf_lots`, `store_goods`, `rank_of`, `split`, `move_storage_account`.
- Produces:

```rust
fn go_bankrupt_all(ctx: &mut SimContext, rows: impl IntoIterator<Item = (usize, BankruptcyCause)>);
fn settle_bankruptcy(ctx: &mut SimContext, row: i32, cause: BankruptcyCause); // no return value: it always ends
struct EndedBill { holder: Account, guarantor: i32, balance: i64, liens: Vec<Lien> }
fn end_bills_of(ctx: &mut SimContext, borrower: Account) -> Vec<EndedBill>;   // secured.rs: guarantor pays, pledge and reserve released, default noted
```

Order inside `settle_bankruptcy`: cancel orders and requests (F9); close supply contracts, undelivered prepayment → `AdvanceRefund` at ③; client goods returned (the goods part of `custody::close`, split from its payments, which today write the rest of a claim off at once and leave nothing for the estate); sell cargo, own shelf lots and vehicle at the dealer price where the row stands, loan lien on cargo; rest to the estate; escrow ①; pay ② to ⑧; write off; claims enter the estate's batch. For a claim of the group (`payroll` of this row, V34, group tax) today's order row then group stands; for a debt whose debtor is the row, only the row pays (today `pay_from_estate` falls back to the group, `custody/payment.rs:337-340`). Foreign coins are converted by `ExchangeBudget`, fee from the proceeds. If the week's exchange limit is short, the coins stay with the estate and are converted later, so the row still ends this week. A held bill and a capital claim of the row pass to the estate as claims it owns.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_6_7_a_bankruptcy() { /* coins 5, cart, cargo bid 60, pledged lot, upkeep 30, toll 10, loan 200, bill 40, group 50, start 100 */
    settle(); assert_eq!(written_off([households, treasury, bank, holder]), [25, 10, 140, 40]);
    assert_eq!((cash(row), debts_of(row), loan(row), bills_of(row)), (0, 0, None, 0)); assert_eq!(estate_lots(row), 2); assert_eq!(coins(group), 50); }
#[test] fn a_loan_a_bill_a_contract_or_a_poor_group_no_longer_waits() { for block in [Loan, Bill, HeldBill, Contract, PoorGroup, NoBid] { assert_eq!(completed(rig(block)), 1); } }
#[test] fn foreign_goods_are_settled_where_the_row_stands() { assert_eq!(coins_by_currency(), before); assert_eq!(open_debts, 0); }
#[test] fn the_group_does_not_pay_the_rows_own_debts() { /* group 50, own upkeep 30 */ assert_eq!(coins(group), 50); }
#[test] fn a_debt_is_written_off_once() { settle(); settle_next_week(); assert_eq!(write_offs(creditor), 1); }
#[test] fn a_taken_over_capital_debt_is_written_off_to_the_former_partner() { /* rank ⑧, 60 owed, nothing left */ assert_eq!(written_off(partner), 60); assert!(capital_debts.is_empty()); }
#[test] fn a_guarantor_pays_the_holder_and_takes_its_place() { assert_eq!((holder_got, claim.creditor), (40, guarantor)); }
#[test] fn a_recovery_for_a_gone_creditor_reaches_its_successor() { close(creditor); sell(20); assert_eq!(coins(canonical(creditor)), 20); }
#[test] fn an_employed_row_is_never_listed() { /* member with old debts */ assert!(list_bankrupts().is_empty()); }
#[test] fn a_player_owned_row_goes_bankrupt_by_the_same_rule() { agents.owner[row] = player; settle(); assert_eq!(open_debts, 0); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(bankrupt)'`. Expected: FAIL.
- [ ] **Step 3:** Implement. `recapitalize` stays callable; a row whose group cannot pay is left without debts and is handled in Task 6 (until then it is retried every week, as today). `BankruptTitles` is rebuilt after `take_shelf_lots`, because titles move in place.
- [ ] **Step 4:** Repair this task's rows of the table below. Run `-E 'test(bankrupt) | test(insolvency) | test(custody) | test(consignment_bills) | test(merchant_below_zero)'`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 5: bankruptcy completes and ends the debts`.

---

### Task 6: Waits with an end, dormancy, restart

**Goal:** Spec 6.2, 6.6, 9.

**Files:** Create `merchants/exits/dormancy.rs`. Modify `merchants/job.rs:299-343`, `:541-603`, `merchants/system.rs:391-406`, `:476-481`, `merchants/bankrupt.rs:120-199`, `:201-217`, `intermediation/hiring/mandatory.rs`, `intermediation/custody/close.rs:269-330`, `merchant_generation.rs` (scores), `seeding/opening/opportunities.rs:153-161`, `intermediation/hiring/lifecycle.rs:607-631` (`mark_hire` ends dormancy), `merchant_membership.rs` (transfer).

**Interfaces — Produces**

```rust
fn is_dormant(world: &WorldState, row: i32) -> bool;
fn enter_dormancy(ctx: &mut SimContext, row: i32);
fn revive_dormant(ctx: &mut SimContext);        // weekly, row order, before this week's bankruptcies
fn end_dormancy(world: &mut WorldState, row: i32); // hire or transfer
fn wait_is_over(world: &WorldState, row: i32, turn: i32, limit: i32) -> bool; // held arrival: arrival_turn; else waiting_since
fn hold_client_goods(ctx: &mut SimContext, row: i32); // rest of the load to the estate as custodian, delay claim ③
```

- The dormant row stands at home, `node == home`, on a pack animal, keeps its coins, and is skipped by `execute`, credit, bankruptcy and trait scores. It pays no upkeep.
- At a bankruptcy `restart_from` is the week of the **previous** one + `restart_wait_weeks` (none before the second), and only then `bankrupt_week` becomes this turn. The first restarts at once, and so does one more than the wait after its predecessor.
- A transfer ends dormancy only when the new group can pay the start; the start is then paid as in a restart.
- For a member the wait of a pending dismissal ends in the same way; the release then runs at the next opening.
- What an arrival cannot unload after the wait goes to the estate in the owner's name; the row has arrived.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn a_first_bankruptcy_restarts_in_the_same_week() { assert_eq!((cash(row), is_dormant(row)), (start, false)); assert_eq!(coins(households), before); }
#[test] fn an_unfunded_row_is_dormant_and_costs_nothing() { run_weeks(20); assert_eq!((debts_of(row), upkeep_paid), (0, 0)); assert!(is_dormant(row)); }
#[test] fn a_restart_waits_52_weeks_from_the_earlier_bankruptcy() { bankrupt(10); bankrupt(20); assert!(is_dormant_at(61)); assert!(!is_dormant_at(62)); bankrupt(100); assert!(!is_dormant_at(100)); }
#[test] fn dormancy_ends_when_the_group_can_pay() { fund(group, start); revive_dormant(); assert!(!is_dormant(row)); }
#[test] fn a_dormant_row_can_be_hired_and_transferred() { assert!(eligible_hire(row)); hire(row); assert!(!is_dormant(row)); transfer(other, poor); assert!(is_dormant(other)); transfer(other, funded); assert_eq!((is_dormant(other), cash(other)), (false, start)); }
#[test] fn a_generation_change_leaves_debts_and_waits() { assert_eq!((exit_record, debts), before); }
#[test] fn a_held_arrival_ends_after_the_wait() { /* full shelf from week 10 */ assert!(held_at(22)); step_to(23); assert_eq!((arrived, estate_client_units), (true, load)); }
#[test] fn client_goods_in_an_estate_pass_the_load_checks() { assert!(reload(&world).is_ok()); }
#[test] fn client_goods_go_to_the_estate_and_back_to_their_owner() { assert_eq!(client_units(estate), 7); free_room(); pay_estates(); assert_eq!((client_units(estate), units_of(owner)), (0, 7)); }
#[test] fn a_pending_dismissal_ends_after_the_wait_and_the_next_opening() { assert_eq!(released_week, next_opening_after(first_wait + 13)); }
#[test] fn waits_and_dormancy_survive_a_load() { assert_eq!(run_after_load(30), run_straight(30)); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(dorman) | test(held_arrival) | test(client_goods)'`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Repair; run `-E 'test(bankrupt) | test(dorman) | test(custody) | test(hiring) | test(requests_merchants)'`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 6: every wait ends; dormant rows`.

---

### Task 7: Loans and bills end

**Goal:** Spec 6.1 (step down, no new credit), 7.

**Files:** Modify `bank_npc.rs:163-220`, `:265-346`, `:423-499`, `credit/secured.rs:641-687`, `:794-864`, `credit_system.rs:152-187`, `merchant_vehicles.rs`, `merchants/exits.rs`.

**Interfaces — Produces**

```rust
fn may_take_credit(world: &WorldState, config: &SimulationConfig, row: i32) -> bool; // not listed, not waiting, not dormant, loan wait over
fn step_down_vehicle(ctx: &mut SimContext, row: i32) -> bool;                       // at age bankrupt_weeks − 2, only with a dealer bid
fn note_credit_loss(world: &mut WorldState, row: i32);                              // sets credit_lost_week
fn credit_overdue(world: &WorldState, config: &SimulationConfig, row: i32) -> Option<BankruptcyCause>; // also used by Task 13
```

- `step_down_vehicle` runs in step 2 of the week, after `collect_own_debts` and before the list, so the bid stays with the row until next week's collection.
- `seize_merchant_cargo` loses its continent test; proceeds are converted as in `cargo_bid` sales abroad. The exclusion of committed cargo stays.
- Loan: `overdue_weeks > loan_default_weeks`. Bill: recourse and `turn − due > bill_default_weeks`. Both feed `list_bankrupts`, so bankruptcy comes in the next week's step 2.
- `lend_to_npcs`, `draw_bill`, `finance_lot` and `finance_consignments` ask `may_take_credit` for merchant borrowers.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn cargo_abroad_is_seized() { assert!(balance_after < balance_before); assert_eq!(coins_by_currency(), before); }
#[test] fn a_loan_ends_one_week_after_its_limit() { /* overdue 26 */ assert!(list().is_empty()); /* 27 */ assert_eq!(list(), [(row, Loan)]); }
#[test] fn a_recourse_bill_ends_one_week_after_its_limit() { /* due + 13 */ assert!(list().is_empty()); /* due + 14 */ assert_eq!(list(), [(row, Bill)]); }
#[test] fn a_non_recourse_bill_ends_as_before() { assert!(list().is_empty()); assert_eq!(bills_lost, balance); }
#[test] fn no_credit_for_52_weeks_after_a_loss_even_when_hired() { hire(row); assert!(!may_take_credit(at 51)); assert!(may_take_credit(at 52)); }
#[test] fn a_listed_row_draws_no_bill_on_its_cart() { assert_eq!(bills_of(row), 0); }
#[test] fn a_player_owned_rows_loan_ends_too() { assert_eq!(list(), [(row, Loan)]); }
#[test] fn a_cart_steps_down_two_weeks_before_the_limit() { /* age 3 of 5, bid 35 */ assert_eq!((vehicle, cash), (PACK, 35)); /* no bid */ assert_eq!((vehicle, cash), (CART, 0)); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(bank_npc) | test(secured) | test(exits)'`. Expected: FAIL.
- [ ] **Step 3:** Implement. **Step 4:** Run the same with `| test(systems_banks) | test(consignment_bills)`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 7: merchant loans and bills end`.

---

### Task 8: One function moves coins

**Goal:** Every movement between a company and a member goes through `move_coins`. Rows have no accounts yet, so all results stay as they are. Spec 5.4 (first table).

**Files:** Create `partnership/purse.rs`. Modify the callers below and `merchants/state.rs:62-226`.

**Interfaces — Produces**

```rust
enum Purpose { Capital, CapitalReturn, Unshared, ContractFreight, ProfitShare, HeldPaid, OwnCalled, Payout, CargoProtection, Levy }
trait MemberPurse {
    fn book(&mut self) -> &mut PartnershipBook;
    fn post(&mut self, from: Account, to: Account, coins: i64, kind: TransferKind) -> i64; // coins moved
}
struct WorldPurse<'a> { world: &'a mut WorldState }            // DetailedJob implements the trait too
/// Same currency: posts the coins, then books them.
fn move_coins(purse: &mut impl MemberPurse, company: i32, row: i32, coins: i64, purpose: Purpose) -> i64;
/// Books only, `coins` in the row's currency: for callers that moved the coins by an exchange or with a carriage link.
fn book_move(book: &mut PartnershipBook, company: i32, row: i32, coins: i64, purpose: Purpose);
fn credit_freight(book: &mut PartnershipBook, shares: &[(i32, i64)]);       // F rises; the coins went shipper → company
fn tagged_debt_ended(book: &mut PartnershipBook, company: i32, row: i32, coins: i64);  // A rises
```

Direction, kind and account by purpose are the table of 5.4; `ProfitShare` and `HeldPaid` post `TransferKind::ProfitShare`, `Payout` posts `PartnerDistribution`, `Levy` changes K only (its coins are posted by the levy), the rest post `InternalFunding`. The purpose fixes what is booked; the caller fixes the amount. Without an account only the coins move. A booking changes nothing when `company` is not the company of the row's account: a carriage can be funded by the group of its contract (`merchants/job_freight/payments.rs:143-178`).

**Callers moved in this task**

| Caller | Purpose |
|---|---|
| `seeding/opening.rs:114-121` sweep | no account yet at that moment; the coins become S in Task 10 |
| `hiring.rs:74-124` `fund_group_cash_from`, with `pay_from_unit(_with)`: `tax/weekly.rs:194`, `arrears.rs:127`, `:169`, `income_tax.rs:273`, `:312`, `relocation/schedule.rs:404`, `succession.rs:506`, `hiring.rs:137`, `:263`, `:265`, `:342` | `CapitalReturn` (Task 9 splits it into the steps of the call) |
| `hiring.rs:219-243` `pay_from_wage_currency_rows`, `custody/payment.rs:309-346` `pay_from_estate` for a group's debt | a movement to the company, then the company pays; two postings instead of one |
| `hiring.rs:328-404` linked wage and `gather_carriage_wage_shortfall` | row → company → row, `CapitalReturn` then `Capital` |
| `custody/payment.rs:287-307` | `CapitalReturn` |
| `merchants/job_coins.rs:355-392` `pay_funded_outlay`, `job_freight/payments.rs:104-122`, `:166-173` | `Capital`; the spare part `CapitalReturn` |
| `merchants/job_freight/settle.rs:475-498`, `custody/freight.rs:222-262` | `credit_freight` |
| `merchants/job_trip.rs:392-413` | `CargoProtection` |
| `carriage/dispatch.rs:343-358`, `carriage/market_load.rs:296-306` | none: Z only. Listed so that nobody "fixes" them. |
| `relocation/cash.rs:12`, `:245-261` | none: Z only |
| Payments of a debt tagged with a member: `arrears.rs:104-128`, `:140-179`, `merchants/job_freight/settle.rs:198-255` (damages, penalties), `custody/payment.rs:174-285` | `tagged_debt_ended`, for the coins paid |
| `succession.rs:867-896` `sweep_company` | Task 15 |
| `payable_without_reserve_limit` `hiring.rs:511-563`, `cash_after_senior` `succession.rs:551-583` | read only; Task 9 |
| `intermediation/relocation.rs:225-233`, `relocation/forecast.rs:135-258`, `contract_system/signing.rs:83`, `succession.rs:198`, `:246`, `opportunities.rs:158`, `:278`, `:416`, `:452`, `:877` | none: they rank, forecast or measure what a move carries, and draw nothing. Expected unchanged; Step 4 checks each. |

- [ ] **Step 1: Failing tests** (`purse.rs`; `account` built by hand):

```rust
#[test] fn each_purpose_books_what_the_design_says() { /* A 100 K 50 F 10, 20 coins each */ for (p, dA, dK, dF) in [(Capital, 20, 0, 0), (CapitalReturn, -20, 0, 0), (Unshared, 0, 0, 20), (HeldPaid, 0, 0, -10), (ProfitShare, 0, 0, 0), (OwnCalled, 0, -20, 0), (Payout, 0, 20, 0), (CargoProtection, 0, 0, 0), (Levy, 0, -20, 0)] { assert_eq!(delta(p), (dA, dK, dF)); } }
#[test] fn an_own_coin_called_raises_the_stake() { move_coins(.., company, row, 20, OwnCalled); assert_eq!((stake.stake, stake.base), (120, 100)); }
#[test] fn a_row_without_an_account_only_moves_coins() { assert_eq!(moved, 20); assert!(book.accounts.is_empty()); }
#[test] fn the_job_and_the_world_book_the_same() { assert_eq!(in_job(script), in_world(script)); }
#[test] fn an_outlay_on_the_road_is_company_capital() { /* bonded fee 30, row has 10 */ assert_eq!((account.capital, coins(company)), (20, before - 20)); }
#[test] fn a_tagged_debt_paid_shows_no_profit() { for debt in [Toll, EmployerUpkeep, EmployerRouteFee, Damages, Penalty] { assert_eq!(profit_after(debt), profit_before(debt)); } }
#[test] fn freight_funded_by_another_group_books_nothing() { assert_eq!(book, before); }
#[test] fn freight_of_one_contract_is_split_by_units_carried() { /* 30 coins, units 2 and 1 */ assert_eq!((f(0), f(1)), (20, 10)); }
```

  `HeldPaid` with 20 coins moves at most F: 10.
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(purse)'`. Expected: FAIL.
- [ ] **Step 3:** Implement and move the callers. No other file may post `InternalFunding` between a company and its member afterwards: check with the search of Task 0.
- [ ] **Step 4:** Read each reader of the last table row, `relocation/forecast.rs`, `contract_system/signing.rs` and `opportunities.rs` first. Question: does it count a member's coins as the company's, although after Task 9 the company can no longer call them (K* of a member without a stake)? Either adapt it, or state in the task report, reader by reader, why its result cannot change.
- [ ] **Step 5:** Run `-E 'test(hiring) | test(custody) | test(payment) | test(carriage) | test(relocation) | test(arrears)'`. Expected: PASS after the repairs named below; no asserted coin sum changes.
- [ ] **Step 6:** Commit: `merchant exits 8: one function moves coins between company and member`.

---

### Task 9: The call

**Goal:** The company's debts are paid in the four steps of 5.4; spin-off service counts and uses company coins only. Spec 5.4, A5.

**Files:** Create `partnership/call.rs`. Modify `intermediation/hiring.rs:74-124`, `:219-268`, `:328-404`, `:511-563`, `intermediation/hiring/succession.rs:467-583`, `intermediation/custody/payment.rs:287-346`.

**Interfaces — Produces**

```rust
/// Coins the company has for `due` after calling its members; what it already holds comes first.
fn call_members(purse: &mut WorldPurse, nodes: &NodeTable, taken: &[Debt], company: i32, currency: i32, due: i64) -> i64;
/// The same sum without moving a coin.
fn callable(world: &WorldState, nodes: &NodeTable, taken: &[Debt], company: i32, currency: i32) -> i64;
```

- `fund_group_cash_from` calls it when the group is a trading company or carrier with accounts; other groups and rows without an account keep today's draw.
- `fund_group_cash_from`, `pay_from_unit(_with)` and `pay_from_estate` get the parameter `taken` and pass on the debts their pass has detached, the one being paid included with what is still open.
- `payable_without_reserve_limit` uses `callable`. `cash_after_senior` and the payment at `succession.rs:506` use company coins only.
- A payment in a currency the company does not hold runs the same four steps among the rows of that currency.
- A row's own debt (severance, taken-over) never calls the company, and a top-up, payout, capital debt or spin-off claim never calls the rows.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_4_a_call_by_the_first_stake() { /* wages 260 */ assert_eq!((coins(r1), k(r1), s(r1)), (5, 5, 345)); assert_eq!((coins(r2), k(r2), s(r2)), (15, 15, 115)); assert_eq!((s0(r1), s0(r2), wage_debt), (300, 100, 0)); }
#[test] fn example_4_what_one_cannot_pay_the_other_does() { /* wages 300 */ assert_eq!((coins(r1), coins(r2), wage_debt), (0, 0, 20)); }
#[test] fn example_9_unshared_coins_are_called_before_own_ones() { assert_eq!((a, f, coins, wage_debt), (0, 60, 0, 0)); }
#[test] fn example_11_a_call_does_not_raise_the_payers_loss() { assert_eq!((s(r1), s0(r1), equity), (180, 100, -120)); assert_eq!(parts, [-20, -100]); }
#[test] fn a_call_changes_neither_profit_nor_gain() { assert_eq!((profits_after, gain_after), (profits_before, gain_before)); }
#[test] fn a_pass_that_holds_the_debts_calls_the_same() { /* row with an own toll debt 40 */ for pass in [run_payroll, collect_arrears, collect_operating_arrears] { assert_eq!(called_by(pass), called_directly()); } }
#[test] fn a_member_without_a_stake_keeps_its_own_coins() { /* hire K 80, coins 80 */ assert_eq!((coins(hire), wage_debt), (80, due)); }
#[test] fn a_limited_stake_is_loaded_and_not_called() { let c = reload(firm_with(Limited)); pay(); assert_eq!(coins(limited), k(limited)); }
#[test] fn a_spin_off_claim_calls_nobody() { assert_eq!((coins(r1), claim_paid), (150, coins_of_company)); }
#[test] fn a_call_across_currencies_books_the_rows_side() { assert_eq!(coins_by_currency_and_fee(), before); assert_eq!(k(foreign), k0 - row_side); assert_eq!(s(foreign), s0 + converted(row_side)); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(call)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Run `-E 'test(call) | test(hiring) | test(custody) | test(tax)'`; repair as listed. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 9: calls on partners`.

---

### Task 10: Stakes at entry

**Goal:** Every member that enters gets an account, every founder a stake; company attributes are saved. Spec 5.2, 5.3 (entry), A11, A12.

**Files:** Create `partnership/entry.rs`. Modify `seeding/opening.rs:98-142`, `intermediation/hiring/succession.rs:206-283`, `intermediation/hiring/lifecycle.rs:550-631`, `:653`, `:959-965`.

**Interfaces — Produces**

```rust
fn found_partner(ctx: &mut SimContext, row: i32, company: i32, brought: i64 /*book value before the sweep or buyout*/);
fn enter_hire(ctx: &mut SimContext, row: i32, company: i32);
fn may_enter(ctx: &SimContext, row: i32, company: i32) -> bool;   // book value not negative
fn leave_book(world: &mut WorldState, row: i32);                   // account and stake end
```

- `brought` is `row_transfer_values().book` taken before any coin moves, less the spin-off claim created for the row, at least 0. **[Amended 12-24, lead]** Coins that a self-buyout pays to the former owner are taken off too (design 5.3).
- A paid hire: account only. A row that fails `may_enter` is refused as a hire (added to `eligible_hire`) and as a role.
- `apply_roles` for a change between trading and carriage changes neither stakes nor accounts, except `share`, which keeps the contract's value.
- Until Task 14, `finish_exit` calls `leave_book`.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_1_opening_records_the_swept_coins_as_stake() { /* 300 and 100, working cash 100 */ assert_eq!((stake(0), stake(1)), (300, 100)); assert_eq!((a(0), a(1), coins(company)), (100, 100, 200)); assert_eq!(figures.gain(&stakes), 0); }
#[test] fn example_3_cargo_counts_as_stake_and_capital() { assert_eq!((s, a, k), (100, 100, 0)); }
#[test] fn example_3_an_old_loan_lowers_both() { /* coins 100, loan 60 */ assert_eq!((s, a, profit), (40, 40, 0)); repay(60); assert_eq!(profit, 0); }
#[test] fn a_spin_off_claim_is_not_a_stake() { /* brings 150, claim 105 */ assert_eq!(s, 45); }
#[test] fn a_paid_hire_has_an_account_and_no_stake() { assert!(accounts.contains_key(&row) && !stakes.contains_key(&row)); }
#[test] fn a_row_with_negative_worth_is_refused() { /* coins 10, loan 60 */ assert!(!may_enter(partner) && !may_enter(hire)); }
#[test] fn a_new_company_is_unlimited_and_closed() { assert_eq!((form, liability), (Closed, Unlimited)); }
#[test] fn a_change_of_role_keeps_stakes_and_accounts() { assert_eq!(book_after, book_before); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(entry) | test(succession)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Run with `| test(opening) | test(contracts)`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 10: stakes and accounts at entry`.

---

### Task 11: Settlement and payout at the quarter opening

**Goal:** Spec 5.5 (free and payable coins), 5.6, 5.7, 8 (steps 1 and 6), A21.

**Files:** Create `partnership/quarter.rs`, start `partnership/week.rs`. Modify `intermediation/hiring/lifecycle.rs:197-279`, `:309-394`.

**Interfaces — Produces**

```rust
struct CompanyCoins { free: i64, payable: i64 }                                    // week.rs
fn company_coins(world: &WorldState, services: &Services, company: i32) -> CompanyCoins;
fn settle_members(ctx: &mut SimContext);                                            // 5.6: all rows, then every company pays F
fn settle_row(ctx: &mut SimContext, row: i32);                                      // steps 1 to 4
fn pay_out(ctx: &mut SimContext);                                                   // 5.7 for continuing companies
fn largest_payout(distributable: impl Fn(i64) -> i64, surplus: i64) -> i64;         // B
```

- `settle_members` is the first call of `apply_opening`; `pay_out` stands between `settle_continuing_companies` and `complete_hires`. Both are inside the checkpoint, so a replay repeats them. `open_quarter` also takes the checkpoint when it has members but no hire, role or exit.
- `settle_members` posts, so it runs after the queue of `lifecycle.rs:77-110` is read.
- B: `distributable(b)` = payable − b − Σ over rows of `max(0, W − coins − part(b))` − reserve weeks × wages. It does not fall evenly, because with the largest-remainder rule a part can shrink by one coin when the total grows. A binary search over `0..=surplus` therefore finds a valid b, not always the largest. The payout is repeated with the remaining surplus until the search returns 0, as the script does; this also pays the coin that rounding leaves (5.7). **[amended 2026-12-25 (fault repair: the repeat paid out as profit what was set aside as a loan), pending the user's confirmation]** The payout is made once, as the script now does: what a row still lacks to W after it stays set aside in the company, and the check after an opening allows the few coins that rounding leaves, less than one a partner (5.7).
- `Payout` sets X = `max(0, K* − N)` directly before it raises K.
- A row's part goes to a partner's row across currencies by the company's conversion; what rounding or the exchange limit leaves stays in the company.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_1_profit_for_work_and_for_the_stake() { assert_eq!((coins(company), coins(r1), k(r1), coins(r2), k(r2)), (240, 130, 70, 110, 10)); }
#[test] fn example_2_a_loss_is_earned_back_first() { /* after quarter 1 */ assert_eq!(paid_out, 0); /* after quarter 2 */ assert_eq!((coins(company), coins(row), k), (220, 120, 40)); }
#[test] fn example_3_top_up_and_sale_share_only_the_profit() { /* state after the top-up is preset: A 190 */ assert_eq!((k, a, coins), (10, 90, 100)); }
#[test] fn example_5_an_unpaid_cost_is_no_profit() { assert_eq!((k, a, coins), (15, 55, 100)); pay_upkeep_debt(30); assert_eq!((a, d), (85, 0)); }
#[test] fn example_9_open_f_is_settled_after_the_call() { assert_eq!((k, f, equity), (30, 30, -30)); }
#[test] fn nothing_payable_is_left_by_rounding() { /* S 3, 10, 9; lacks 0, 5, 2; payable 7 */ pay_out(); assert_eq!(largest_payout(distributable, surplus), 0); }
#[test] fn example_7_a_carrier_is_paid_from_its_freight() { assert_eq!((coins(company), coins(row), a, f), (300, 170, 0, 0)); }
#[test] fn example_13_a_payout_does_not_fill_the_hole_twice() { assert_eq!((x, own_left, equity), (50, 50, 600)); next_opening(); assert_eq!((coins(r1), own_left, equity, paid_out), (100, 50, 600, 0)); }
#[test] fn a_deposit_is_never_paid_out() { /* company 80, all prepaid, surplus 80 */ assert_eq!(paid_out, 0); }
#[test] fn open_f_comes_before_profit() { assert_eq!((f, paid_out), (30, 0)); }
#[test] fn a_settlement_across_currencies_conserves_both() { assert_eq!(coins_by_currency_and_fee(), before); assert_eq!((k_gain, company_gain), (row_part, converted(company_part))); }
#[test] fn an_idle_partner_draws_by_its_stake() { assert_eq!(paid(idle), paid(working)); }
#[test] fn every_stake_at_zero_shares_equally() { assert_eq!((paid(0), paid(1)), (5, 5)); }
#[test] fn capital_debts_are_paid_without_a_surplus() { /* E below ΣS, distributable 40, debt 100 */ assert_eq!((open_capital_debt, equity), (60, equity_before)); }
#[test] fn coins_plus_f_equal_a_plus_k_plus_d_after_a_profit() { for case in cases { assert_eq!(coins + f, a + k + d); } }
#[test] fn a_repeated_opening_settles_once() { /* a declined hire replays the opening */ assert_eq!(world_bytes, world_bytes_without_the_decline); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(quarter)'`. Expected: FAIL. **Step 3:** Implement.
- [ ] **Step 4:** Run with `| test(rollback) | test(lifecycle)`; repair as in the table. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 11: settlement and payout`.

---

### Task 12: Top-up, vehicle, relocation

**Goal:** Spec 5.5, 5.3 (vehicle), 8 (step 7, last part), 10 ("When the account changes hands").

**Files:** Modify `partnership/week.rs`, `../pipeline.rs:326`, `order_system.rs:399-455`, `merchant_vehicles.rs`, `intermediation/relocation/cash.rs:153-261`.

**Interfaces — Produces**

```rust
fn close_merchant_week(ctx: &mut SimContext) -> Result<(), SimError>;            // step 7 after the levy (16): marks (13), then top_up
fn plan_top_ups(ctx: &SimContext) -> BTreeMap<i32, i64>;                 // what each row would get now; moves nothing
fn top_up(ctx: &mut SimContext);                                         // companies in group order, rows in row order
fn vehicle_delivered(world: &mut WorldState, row: i32, price: i64);      // A falls as far as it goes, the rest to F
fn vehicle_sold(world: &mut WorldState, row: i32, coins: i64);           // A rises
fn convert_accounts(world: &mut WorldState, company: i32, rate: Fx, fees: &[(i32, i64)]);
```

`close_merchant_week` runs after the operating arrears and before `finish:stats`, inside `if contracts`; before it, at the same place, the weekly payment of retained companies (Task 15). Free coins are read again after each row. A row is stepped by the test of `merchants/job.rs:377-397`, moved to a function both use.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn a_member_is_filled_to_its_working_cash() { /* coins 30, W 100, free 500 */ assert_eq!((coins, a), (100, a0 + 70)); }
#[test] fn the_next_payroll_and_open_debts_are_kept() { /* company 100, wages 60, debts 25 */ assert_eq!(given, 15); }
#[test] fn the_ceiling_stops_capital() { /* A 480, ceiling 500 */ assert_eq!(given, 20); }
#[test] fn a_deposit_may_fund_a_top_up() { assert_eq!(given, 70); }
#[test] fn no_top_up_on_the_road_when_marked_or_unstepped() { for s in [Travelling, Marked, Unstepped] { assert_eq!(given(s), 0); } }
#[test] fn example_12_the_company_owes_what_the_own_coins_paid() { order(100); assert_eq!((z, own_left), (100, 100)); deliver(); assert_eq!((a, f, profit), (0, 40, 0)); }
#[test] fn a_vehicle_sold_returns_as_capital() { assert_eq!(a, a0 + 35); }
#[test] fn a_relocating_company_keeps_its_figures() { /* K 50, F 20, coins in the wallet; rate 2, fee 3 */ assert_eq!(in_transit.own_left(), before.own_left()); assert_eq!((k, f), (100, 40)); assert_eq!(a, 2 * a0 - 3); /* A = 0: */ assert_eq!(f, 43); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(week) | test(relocat)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Same filter plus `test(pipeline) | test(order_settlement)`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 12: weekly working capital`.

---

### Task 13: Marks

**Goal:** Loss limit, stall, idleness and overdue credit mark a member. Spec 5.8 (first part), A19.

**Files:** Modify `partnership/week.rs`, `intermediation/hiring.rs:583-622`, `intermediation/state.rs:257-300`.

**Interfaces — Consumes** `credit_overdue` (Task 7), `RowFigures::loss`, `working_cash`. **Produces**

```rust
fn count_weeks(ctx: &mut SimContext);                 // stalled and idle of every stepped member
fn mark_members(ctx: &mut SimContext);                // between the levy and the top-up
fn mark(table: &mut ContractTable, row: i32, employer: i32, turn: i32, cause: DismissalCause); // first cause stays
```

Section 8 puts the marks before the top-up, and the stall depends on what this week's top-up can give. `mark_members` therefore reads `plan_top_ups` (Task 12): a stepped member that did not work, stands below W and would still stand below it after its planned sum gets one stalled week, and is marked in the same step when the count reaches `stall_weeks`. So 13 stalled weeks mark in week 13 and the next opening releases. `top_up` then plans again without the rows just marked. Several causes in one week: the order of the enum.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_6_the_loss_limit_marks() { /* limit 1 × W, L 130 */ assert_eq!(cause, Some(Loss)); }
#[test] fn goods_and_bonds_are_no_loss() { /* A 300, coins 60, goods 250 */ assert_eq!(cause, None); }
#[test] fn thirteen_stalled_weeks_mark() { assert_eq!((cause_after(12), cause_after(13)), (None, Some(Stall))); }
#[test] fn twenty_six_idle_weeks_mark_a_rich_member() { assert_eq!((cause_after(25), cause_after(26)), (None, Some(Idle))); }
#[test] fn a_trip_resets_and_an_unstepped_week_pauses() { assert_eq!((idle_after_trip, idle_after_aggregate), (0, 12)); }
#[test] fn a_wait_pauses_both_counts() { for wait in [HeldArrival, ClientGoods] { assert_eq!(counts_after(wait), counts_before(wait)); } }
#[test] fn a_member_with_an_old_loan_is_marked_not_bankrupt() { assert_eq!((cause, list_bankrupts().len()), (Some(Loan), 0)); }
#[test] fn a_missed_wage_after_a_gap_keeps_the_mark() { mark(week 10); miss_wage(week 14); assert_eq!(trigger, Some(10)); }
#[test] fn a_marked_member_leaves_at_the_next_opening() { assert_eq!(employer_after_opening, None); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(mark) | test(dismissal)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Same plus `test(lifecycle)`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 13: marks for dismissal`.

---

### Task 14: A member leaves

**Goal:** Set-off, payment, takeover of debts and capital debts for a member that is not the last. Spec 5.8 (steps 1 to 4), A7, A13, A18.

**Files:** Create `partnership/leaving.rs`. Modify `intermediation/hiring/lifecycle.rs:838-921`, `intermediation/hiring/succession.rs:353-407`, `:924-943`, `intermediation/custody.rs:44-60`, `:86-122`.

**Interfaces — Produces**

```rust
struct Leaving { excess: i64 /* h above C + K* that nothing covered */, holding: i64 /* h after the hand-over */ } // row's currency
fn settle_leaving(ctx: &mut SimContext, company: i32, row: i32) -> Leaving;   // steps 1 to 4, then leave_book
fn take_over_debts(ctx: &mut SimContext, company: i32, row: i32, amount: i64) -> i64; // V44 order, oldest first, then capital debts
fn owe_capital(ctx: &mut SimContext, company: i32, row: i32, amount: i64);
fn owe_shortfall(ctx: &mut SimContext, company: i32, row: i32, amount: i64);  // F15: debtor the row, creditor the company
// economy/markets/lots/succession.rs, beside transfer_company_stock; keeps the owner index and refreshes foreign sales in an opening
fn move_titled(&mut self, from: Account, to: Account, chosen: &[(usize /*cell*/, u64 /*sequence*/, i32 /*units*/)]);
```

- `release` calls `settle_leaving` before `pay_exit_consideration`. The receiver pays for `sold = min(excess, holding)` only: price = market value × sold ÷ holding, book = book value × sold ÷ holding, both of the row after the hand-over and rounded down; nothing when `sold` ≤ 0. What remains, `short = excess − max(0, sold)`, is booked by `owe_shortfall` inside `settle_leaving` (F15, [User 12-23]). Only a partner can have one: without a stake `C + K*` is never below 0.
- An unforced release with an account always opens the checkpoint, also with a named receiver (`guard` at `lifecycle.rs:885`); a receiver that cannot pay restores it. Otherwise coins and debts would stay moved while the row stays a member.
- `C + K* > h`: paid from `payable`, kind `PartnerDistribution`; the rest `owe_capital`.
- `C + K* < h`: coins; then unpledged lots, none with an open bank loan, at the lower value by whole units rounded down (F8), through `LotBook::move_titled` below; then set-off with a capital debt the company owes it; then `take_over_debts` for a partner.
- `move_titled`: a whole lot keeps its sequence. Of a split lot the moved units become a new lot at the end of the cell with a new sequence and basis × units ÷ lot units rounded down; the rest of the basis stays. Pledged units never move.
- A taken-over debt keeps creditor, currency, week and `row`; `tagged_debt_ended` raises A of a tagged row that stays. A capital debt gets `taken_over = Some(turn)`.
- E deducts `pending_assessment`, so a leaver's part of tax not yet assessed is in `short` too.
- `CompanyFigures.claims` = open capital debts whose creditor is the company; `equity` adds them. A payment turns the claim into coins and leaves E as it was. The write-off at the row's bankruptcy takes it out of E once, and the deficit is shared by S0. A claim is no coin: it is not free, not payable and not callable.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_6_a_dismissed_partner_bears_its_own_loss() { assert_eq!((coins(r1), lots(r1)), (30, 70)); assert_eq!(equity, 100); }
#[test] fn example_8_the_first_leaver_takes_over_wages() { assert_eq!(debts_of(r1), [(Wage, 170)]); assert_eq!(debts_of(company), [(Wage, 30), (Tax, 40)]); assert_eq!(age(r1), 13); }
#[test] fn example_10_a_leaver_is_paid_its_part() { assert_eq!((coins(company), coins(r1), coins(r2)), (100, 100, 100)); }
#[test] fn example_11_each_bears_the_same() { assert_eq!((taken(r1), taken(r2)), (20, 100)); }
#[test] fn example_12_f_is_not_paid_twice() { /* no stake, company 0 coins */ assert_eq!((coins, vehicle_book, debts), (0, 100, 0)); assert!(no_account(row)); }
#[test] fn example_14_a_deposit_is_not_paid_to_a_leaver() { assert_eq!((coins(company), capital_debt(r1), equity), (80, 100, 100)); }
#[test] fn a_debt_tagged_with_another_row_shows_no_profit() { assert_eq!((profit(stayer), own_left(stayer)), before); }
#[test] fn a_leaver_with_a_loan_gives_no_lots() { assert_eq!(lots_given, 0); }
#[test] fn a_leaving_across_currencies_conserves_both() { assert_eq!(coins_by_currency_and_fee(), before); assert_eq!(coins(r1), converted(c) + own_left); }
#[test] fn dead_stock_buys_nothing() { /* cost 90, market 0 */ assert_eq!(set_off_by_lots, 0); }
#[test] fn a_leaver_bears_tax_not_yet_assessed() { /* tax 20, two equal stakes */ assert_eq!(paid(r1), without_tax - 10); }
#[test] fn a_split_debt_keeps_its_sum_week_and_row() { assert_eq!((sum, weeks, rows), before); }
#[test] fn a_severance_is_owed_on_the_excess_only() { assert_eq!(severance_book, book * excess / holding); }
#[test] fn example_17_a_leaver_owes_its_deficit() { /* S 100 each, company 0, spent 80: once a deposit, once tax not yet assessed */ for spent in [Deposit, TaxDue] { assert_eq!((equity, worth(r2)), (-80, -40)); leave(r1); assert_eq!((price, severance, debts_of(r1)), (0, 0, vec![(Capital, 40, Account::Group(company))])); assert_eq!((equity, worth(r2)), (-40, -40)); } }
#[test] fn example_17_the_leaver_earns_and_pays() { earn(r1, 40); collect_own_debts(); assert_eq!((coins(r1), debts_of(r1).len(), coins(company), equity), (0, 0, 40, -40)); }
#[test] fn example_17_the_leaver_goes_bankrupt() { assert_eq!(oldest_age(r1), 0); after(5); assert_eq!(list_bankrupts(), [(r1, OwnDebt)]); settle(); assert_eq!((written_off(Account::Group(company)), equity, worth(r2)), (40, -80, -80)); }
#[test] fn a_leaver_sells_what_it_holds_and_owes_the_rest() { /* as example 17, r1 with a vehicle of 100: E 20, G -180, C 10 */ assert_eq!((sold, short), (90, 0)); /* deposit 280: C -90 */ assert_eq!((sold, short), (100, 90)); }
#[test] fn a_leaver_pays_with_part_of_a_lot() { /* owes 25, lot 10 units at 10 */ assert_eq!((units_given, taken), (2, 5)); }
#[test] fn own_capital_in_lots_stays_with_the_leaver() { /* A 0, K 70, all in lots; C 0 */ assert_eq!((lots(r1), paid, taken), (70, 0, 0)); }
#[test] fn a_declined_release_changes_nothing() { /* unforced, named receiver without coins, book below 0 */ assert_eq!(world_bytes, before); }
#[test] fn a_client_claim_passes_without_a_write_off() { assert_eq!((claim.passed, claim.written_off, debts_of(r1)), (15, 0, [(Shipper, 15)])); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(leav)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Run `-E 'test(leav) | test(lifecycle) | test(severance) | test(custody)'`; repair as listed. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 14: a member leaves with its part`.

---

### Task 15: Last partner, successor, retained company

**Goal:** Spec 5.8 (from "When the last partner leaves"), A14, F4, F5.

**Files:** Modify `partnership/leaving.rs`, `intermediation/hiring/succession.rs:588-908`, `intermediation/hiring/lifecycle.rs:653-775` (hire refused while retained), `:893-918`.

**Interfaces — Produces**

```rust
fn name_successor(ctx: &mut SimContext, company: i32);         // longest service (`since`), then lowest row; S = S0 = 0; marks capital debts
fn property_above_debts(ctx: &SimContext, company: i32) -> i64; // E + old capital debts + Σ(bid − vehicle book), at least 0; A in the row's lots is in E
fn pay_retained(ctx: &mut SimContext);                         // weekly: settle_memberless_estate for every KIND_COMPANY_ESTATE
fn pass_company(ctx: &mut SimContext, company: i32, heir: Heir); // coins, lots and debts in one step
enum Heir { Row(i32), Estate(i32) }                             // Estate when the row went bankrupt after the week it left
fn retained_company_of(world: &WorldState, row: i32) -> Option<i32>;
```

- `settle_final_estate` keeps its order (refunds, tax, custody, V51). `close_with_member` and `retry_estate` no longer ask a receiver to pay (`settle_consideration`, `succession.rs:364-407`): goods and debts pass to the last partner, and a company must not stay open because a group is poor (F16). Rows without an account keep today's path.
- `collect_arrears` and `collect_operating_arrears` skip a retained company; `pay_retained` pays it by rank.
- Capital debts that pass are paid by the row at once as far as its coins go; the rest has `taken_over = Some(turn)`.
- Every step of `pass_company` that can fail runs in `settle` of `try_closing`; the commit runs after the checkpoint is closed and only moves titles, with `move_titled`, to a row or to an estate's group. `write_off_liquidation_debts` is replaced by `pass_company`; only the spin-off claim is written off.
- A capital debt marked `before_successor` passes at most at `property_above_debts`, measured at the closure; the rest is written off to the former partner.
- `retain_estate`: the member first pays what it owes in coins and lots into the company; no debt passes. `eligible_hire` refuses a row with `retained_company_of`.
- An heir that went bankrupt gets a batch of its own in its estate.
- `pass_company` also passes what former partners owe the company (F15): the creditor becomes the heir or its estate, for open debts and for claims already written off in an estate. A debt whose debtor is the heir itself ends. `property_above_debts` counts an open claim at face, because E does.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn example_8_the_last_partner_takes_the_rest_and_nothing_is_written_off() { assert_eq!(debts_of(r2), [(Wage, 30), (Tax, 40)]); assert_eq!(write_offs, 0); assert_eq!(kind(company), KIND_CLOSED_COMPANY); }
#[test] fn example_8_creditors_reach_the_members() { next_week(); assert_eq!(households_got, 35 + 20); assert_eq!(written_off(Wage), [135, 10]); assert_eq!(written_off(Tax), [40]); }
#[test] fn example_15_goods_and_debts_stay_together() { client_pays(30); assert_eq!(wage_debt, 70); opening(); assert_eq!((lots(row), debts_of(row)), (100, [(Wage, 70)])); }
#[test] fn example_15_with_a_bankrupt_heir() { sell_lots(90); assert_eq!((paid_to_households_by_the_estate, coins(owner_group)), (70, 20)); }
#[test] fn example_16_a_successor_is_not_liable_for_an_older_capital_debt() { assert_eq!((coins(r2), coins(r1), written_off(r1)), (40, 40, 60)); }
#[test] fn a_successors_capital_in_goods_counts_for_the_limit() { /* old debt 100, A 50 in lots */ assert_eq!(property_above_debts, 50); }
#[test] fn a_retained_company_pays_clients_before_tax() { /* client 20, tax 20, receives 30 */ assert_eq!((client_open, tax_open), (0, 10)); }
#[test] fn a_retained_company_closes_when_its_receiver_is_poor() { assert_eq!(kind(company), KIND_CLOSED_COMPANY); }
#[test] fn the_longest_serving_member_succeeds() { /* rows 3 since 10, 5 since 4, 7 since 4 */ assert_eq!(partners, [5]); assert_eq!(stake(5), 0); }
#[test] fn a_capital_debt_taken_over_counts_from_the_takeover() { assert_eq!(oldest_age(row), 0); after(5); assert_eq!(list_bankrupts(), [(row, OwnDebt)]); }
#[test] fn a_row_of_a_retained_company_is_not_hired() { assert!(!eligible_hire(row)); close(); assert!(eligible_hire(row)); }
#[test] fn a_claim_on_a_former_partner_passes_at_the_closure() { /* r1 owes 40, r2 leaves as the last */ assert_eq!(kind(company), KIND_CLOSED_COMPANY); assert_eq!(creditor_of(debt), Account::Merchant(r2)); /* r2 bankrupt while retained: its estate */ assert_eq!(creditor_of(debt), Account::Group(estate)); }
#[test] fn a_retained_company_survives_a_load() { assert_eq!(close_after_load(), close_straight()); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(succession) | test(estate_tests) | test(leaving)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Repair as listed; run with `| test(rollback) | test(opening)`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 15: closure passes debts to the last partner`.

---

### Task 16: The levy

**Goal:** Spec 5.9, A20, 8 (step 7, first part).

**Files:** Modify `labor_market.rs:42-150`, `partnership/week.rs`.

**Interfaces — Produces** `pub(crate) fn levy_surplus(ctx: &mut SimContext)` in `labor_market.rs`; `LaborMarketSystem::execute` no longer calls `pay_wages`. `finish_turn` calls it before `close_merchant_week` and outside `if contracts`, so a world without contracts keeps its levy. Base: own account `coins`; member `min(K*, coins)`; direct hire none. Buffer, rate and pooling stay. For a member the transfer is followed by `move_coins(…, Purpose::Levy)`.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn the_levy_takes_a_part_of_the_own_capital() { /* A 100 K 400 coins 500 buffer 300 rate 10% */ levy(); assert_eq!((k, coins, a), (390, 490, 100)); assert_eq!((s, s0), before); }
#[test] fn no_levy_after_a_loss() { /* coins 300, K* 200 */ levy(); assert_eq!((k, coins), (400, 300)); }
#[test] fn a_direct_hire_pays_no_levy() { assert_eq!(levied, 0); }
#[test] fn creditors_come_before_the_levy() { /* own debt 100, coins 350, buffer 300 */ run_week(); assert_eq!((debt_open, levied), (0, 0)); }
#[test] fn the_levy_is_in_the_weeks_statistics() { assert_eq!(stats_week(SurplusLevy), 10); }
```

- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(levy)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Run `-E 'test(levy) | test(labor)'`. Expected: PASS.
- [ ] **Step 5:** Commit: `merchant exits 16: the levy reaches own capital`.

---

### Task 17: Counters and the property test

**Goal:** Spec 10 (statistics), 11 (properties, save and load).

**Files:** Create `../stats/merchant_exits.rs` (section `stats.merchant_exits`, version 1), `engine/fes-sim/tests/merchant_exits.rs` (with its `mod` line in `tests/main.rs`).

**Interfaces — Produces**

```rust
struct MerchantExitStats { bankruptcies: [i64; 3] /*by cause*/, dismissals: [i64; 6] /*by cause*/, written_off: BTreeMap<(PayRank, Bearer), i64>,
    recovered: i64, dormant_weeks: i64, calls: i64, distributions: i64, working_shares: [i64; 2] /*trading, carrier*/ }
enum Bearer { Households, Treasury, Client, Lender, Partner }
struct ExitSnapshot { dormant: i32, estates: i32, estate_lots: i32, stakes: i64, capital: [i64; 2], own: [i64; 2] } // derived, not saved
fn exit_snapshot(world: &WorldState) -> ExitSnapshot;
```

**Properties** (mirror `check_all` and the checks in `Sequence` of the model script, `2026-12-23-merchant-exits-model.py:932-962`). The test drives `Firm` by seeded random steps: earn, lose, top up, wage, call, order and deliver a vehicle, week, opening, hire, leave, mark, bankrupt, client pays, estate sale. After each step `check(&firm)`:

1. coins per currency conserved; 2. no balance and no saved figure below 0; 3. a company with members has a partner; 4. Σ C = E; 5. 0 ≤ K* ≤ K; 6. who paid a call bears no larger part of a deficit; 7. every debt is paid, open or written off, once, by kind. And at the event itself: 8. a call changes neither P nor G; 9. an unpaid debt after a call means no callable coin; 10. `coins + F = A + K + D` after a positive settlement; 11. no payout leaves E below ΣS; 12. a deposit is never paid out; 13. a leaver gets `C + K*` once; 14. nobody who stays loses by a leaving beyond rounding, fee and severance; 15. a bankrupt has no coin left before a write-off and no debt after it; 16. a leaver cannot shed a deficit by leaving: E after the exit is E before it less the leaver's C and any severance, and its debt to the company lowers E only when it is written off, once. The other checks of the script are parts of these; the builder writes a table "script check → number" into the report and adds a number for any that is not.

- [ ] **Step 1: Failing tests:**

```rust
#[test] fn random_companies_keep_every_property() { for seed in 0..64 { run(seed, 40); } }
#[test] fn the_properties_catch_a_broken_rule() { for broken in [SkipX, CallsByS, TaggedDebtUnbooked, PayoutBeforeF] { assert!(fails(broken)); } }
#[test] fn every_member_of_a_running_world_has_an_account() { /* data/free, 27 weeks */ assert!(members_without_account(&sim).is_empty()); }
#[test] fn a_run_split_by_a_save_equals_a_straight_run() { /* save at weeks 5, 13, 20 of 27 */ assert_eq!(split, straight); }
#[test] fn coins_are_conserved_over_two_openings() { assert_eq!(coins_by_currency(27), minted_and_opening); }
#[test] fn counters_survive_a_load() { assert_eq!(reloaded, stats); }
```

  `the_properties_catch_a_broken_rule` applies the broken rule in the test (it edits the book after the step), not by a switch in the engine.
- [ ] **Step 2:** Run `cargo nextest run -p fes-sim --all-features -E 'test(merchant_exits)'`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Expected: PASS, under two minutes; reduce weeks before seeds if not.
- [ ] **Step 5:** Commit: `merchant exits 17: counters and properties`.

---

### Task 18: Measurement, documents, package gate

**Files:** Create `engine/fes-sim/examples/merchant_exits_report.rs`, `.superpowers/sdd/merchant-exits/measurement.md`. Modify the documents of the amendment table (A1 to A29) and `Docs/GDD/02_Data_Formats.md` (keys, section 14) with their Korean copies.

- [ ] **Step 1:** The example runs `data/free`, seeds 1 and 2, 86 weeks, and prints: rows at 0 coins, bankruptcies tried and completed, longest wait, dormant rows and weeks, estates and lots, write-offs by bearer, dismissals by cause. "Before" is the base commit of Task 0 with the first two lines counted.
- [ ] **Step 2:** It also checks the "must hold" list of section 11 and prints each violation with row and week. A violation is a defect: report it to the Planner. The other figures have no target.
- [ ] **Step 3:** Run `cargo run --release -p fes-sim --all-features --example merchant_exits_report`. Write both tables into `measurement.md`. It is a report, not a gate.
- [ ] **Step 4:** Amend the documents exactly as section 4 of the design states.
- [ ] **Step 5:** Gate, in `engine/`: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo nextest run -p fes-data -p fes-sim --all-features -E 'test(merchant) | test(partnership) | test(exits) | test(intermediation) | test(contracts) | test(credit) | test(bank) | test(labor) | test(old_save) | test(save)'`. Expected: PASS. The full workspace run belongs to the join.
- [ ] **Step 6:** Commit: `merchant exits 18: measurement, documents, gate`.

---

## Tests and fixtures this package breaks

Files under `engine/fes-sim/src/agents/` unless named. Unchanged on purpose: every test with `KIND_COMPANY` employers (`intermediation/hiring.rs:662-903`), because direct hires keep today's draw.

| Task | Test | Why | Repair |
|---|---|---|---|
| 1 | `../stats/cash_tables.rs` coverage tests | New kinds | Add the three lines |
| 2 | `contracts/contracts_tests.rs:24`, `:236` | They read a version 3 section | Build the same supply row with `pending_legacy_close` in the current layout; keep the advance of 48, the refund of 12, the debt of 36 and the reload assertions |
| 2 | `contracts/contracts_tests.rs:119` `version_ten_dismissals_load_without_succession_data` | Version 10 is refused | Round trip of the dismissal in section 14; the refusal is asserted by the new test in `tests/old_save.rs` |
| 2 | `intermediation/tax/tests.rs:145`, `:167` | Part of each reads `legacy_fixture(4)` or `(6)` | Drop only that part's old bytes: round-trip an empty table and one without tax books in section 14, with the same assertions |
| 2 | `intermediation/tax/weekly/tests.rs:50` `reload_contract_table` | Asserts and reads version 12 | `version()` in both places |
| 2 | Every literal of `Dismissal {…}` and `CustodyClaim {…}` | New fields | `cause: Wage`, `passed: 0` |
| 3 | `tests/systems_merchants.rs:183` `merchant_below_zero_cash_is_replaced_at_home` | Uses cash −1 and weeks below zero | An own debt of age `bankrupt_weeks`; assert the debt first, then one bankruptcy, start capital and no debt |
| 3 | `tests/requests_merchants.rs:275` `bankrupt_merchant_releases_its_lot` | Sets `negative_cash_weeks` | An own debt of that age; assertion on the lot stays |
| 3 | `tests/merchant_sales.rs:324`, `:347` | `lasts_the_trip` reads weeks below zero | A dated debt; both outcomes stay |
| 3 | `merchants/system/payment_tests.rs:276` (helper), `:306` | Same | A dated debt |
| 3 | `merchants/system/payment_tests.rs:189`, `:418`, `:483`; `intermediation/tax/severance.rs:210` | They expect `collect_arrears` to pay an own-account merchant's debt (6; 6; 5; 6 then 1) | Call `collect_own_debts`; sums, order, reload and `merchant_start` stay |
| 3 | `intermediation/arrears.rs:245`, `:328` | Own-account debts are no longer collected there | Employed debtor, or call `collect_own_debts`; sums stay |
| 5 | `merchants/system/custody_transit_tests/insolvency_tests.rs:46`, `:153`, `:254`, `:296`, `:354` | Call `go_bankrupt_all` on a member of a carrier; members do not go bankrupt | The rig's row leaves the carrier first (own account), or the test runs the forced release; every assertion on titles, claims (15 paid, 25 written off) and reload stays |
| 5 | `merchants/system/custody_transit_tests.rs:76`; `intermediation/agency/transport_tests/bankruptcy_tests.rs:7`, `:38`, `:86` (ignored, long gate), through the helper at `:77` | Same | Same; repair the helper once |
| 5 | Every direct call of `go_bankrupt_all` | It takes `(row, cause)` | Add `BankruptcyCause::OwnDebt` |
| 5 | `merchants/system/carriage_tests.rs:583`, `:653` | Negative cash; unsold goods stay titled to the merchant | A debt instead of −1 and −100; goods are titled to the estate; the price paid by the dealer stays |
| 5 | `merchants/bankrupt/tax_tests.rs:15` | Vehicle listed under the merchant's title | Title of the estate; tax book 50 disposed once stays |
| 6 | `merchants/system/carriage_tests.rs:742` `named_owner_alone_funds_a_replacement` | A poor group no longer leaves the row at −1 with an empty journal | First call: no debt, dormant, group and households unchanged. One more coin and `revive_dormant`: start capital paid by the group alone |
| 6 | `tests/systems_merchants.rs:183` | Restart from the group only | Fund the group; add: households pay nothing |
| 7 | `bank_npc.rs:573`, `:611` | Seizure abroad, limit | Keep; add the foreign case |
| 7 | `tests/consignment_bills.rs` tests that leave a recourse bill unpaid beyond 13 weeks | Bankruptcy ends it | Shorten the span, or assert the end; check each |
| 8 | `intermediation/custody/payment.rs:546` `row_payer_matches_the_per_debt_lookups` | A group's debt is paid through the company | Compare sums per creditor; journal has two postings |
| 8 | `merchants/system/detailed_freight_tests.rs:371`, `:444`, `:518`, `merchants/system/payment_tests.rs:306`, `:371` | Journal order of funding | Rows without an account: expected unchanged. If one changes, the mover is wrong. |
| 9 | `intermediation/hiring.rs:724`, `:903` | Members of a trading company | Without accounts: unchanged; add the variants with accounts from Task 9 |
| 9 | `hiring/succession_tests.rs:210`, `:336` | Spin-off service no longer draws row coins | Put the coins into the company; the principal paid stays |
| 11 | `hiring/rollback_tests.rs:65`, `:161`, `:183`, `:217`, `:248`, `:299`, `:456`, `:513`, `:539`, `:553` | The opening now writes before a decline | Rows of these rigs have no account, so the journal stays empty; add one case with an account whose bytes equal after the undo |
| 11 | `hiring/succession_tests.rs:336` `p6_profit_cap_applies_only_to_ordinary_quarter_service` | Payout after the service | Assert the claim first, then the payout as a posting of its own |
| 14 | `hiring/lifecycle_tests.rs:243`, `:411`, `:479` | Release prices and severance | Direct hires: unchanged; if the rig's employer is a company, expected values follow the excess rule |
| 15 | `merchants/system/custody_transit_tests/insolvency_tests.rs:192` | Buys and sells of a retained company | Expected unchanged; run it |
| 15 | `hiring/succession_tests.rs:288` `v50_…` | Sweep is part of the equity; no price, so no set-off (F16) | Row gets 30 as before, through `pass_company`; the claim is closed by a write-off of what the company could not pay, asserted once |
| 15 | `hiring/succession_tests.rs:367` `v52_…` | Wages and tax are no longer written off at the closure | Rename; the row owes wages 15 and tax 4, only the spin-off claim 50 is written off; then its bankruptcy writes off 15 and 4 once |
| 15 | `hiring/succession_tests.rs:622`, `:649` | New stake | Add S and A; the rest stays |
| 15 | `hiring/estate_tests.rs:147`, `:181` | Closure passes debts | Coins as before; add: no debt is lost |
| 16 | `tests/merchant_wage_levy.rs:67`, `:73` | Levy moves to the week's end | Unchanged expected: independent rows |
| 17 | `intermediation/relocation/tests.rs:312`, `:360`, `:396`, `:464`, `:540` | Accounts convert (from Task 12) | Unchanged without accounts; run them in Task 12 |

Fixtures: golden recordings and web fixtures move and are re-recorded at the later join. `tests/old_save.rs` refuses by section version and stays, with the contracts case of Task 2 added. A recorded save with an older contracts section does not load until that join. Each task report lists every repaired test with the old and the new assertion.

## What collides with the two builds in flight

| Subject | `claude/state-bond-c1b` (`c34ed2b`) | `claude/stats-history-build` (`28286e9`) | Resolution when this package is cut |
|---|---|---|---|
| Transfer kinds | 47 `CrownGrant` | 48 `RoadToll` | This package takes 49 to 51. Check with `rg "=> \w+," ../stats/save.rs` that they are free. |
| Exhaustive matches | `economy/fiscal.rs:340` `receipt_class` has no wildcard | `../stats/macro_accounts/lines.rs:77` `boundary_line` has no wildcard | `ProfitShare`, `PartnerDistribution` → `Unexpected`; `EstateRecovery` → `Return` for a treasury that lost a tax or toll and for a national bank. In `boundary_line` all three are `None`, as `InternalFunding` and `Repay` are. |
| Net tax | `week_receipts` reads the week's journal | — | `EstateRecovery` to a treasury is not tax of the week; the class `Return` keeps it out. |
| Own tolls | — | `job_trip.rs` pays tolls of own-account rows as `RoadToll`; `arrears.rs` | An own toll debt is paid with the same kind as at the gate. |
| Account tags | 23, 24 (21, 22 reserved) | — | None is needed here. |
| Save | `agents.bonds` 2, new section | Statistics 25; 22 to 24 refused | `agents.contracts` 14. The statistics version rises to 26 only if a saved table is indexed by kind; Task 0 checks. The counters have a section of their own. |
| `pipeline.rs` | `fiscal::close_week` before `finish:stats` | — | Our step is named `close_merchant_week` to keep the two apart and runs before theirs: the levy must be in the week's journal when receipts and statistics are read. No step of ours pays a wallet. |
| `credit_system.rs`, `bond_desk.rs`, `credit.rs` | State bond service leaves the system; `BondTable` 2 | Per-seller flows | Task 7 touches only `service_bills` and `finance_consignments`; merge by hand. |
| `private_banks/lender.rs` | Touched | — | Task 4 adds `book_recovery`; no line in common expected. |
| `intermediation/state.rs`, `tax_books/postings.rs`, `payment_tests.rs` | Touched | Touched | Additive; keep both sides. |

## Open questions for the lead

None. The lead answered F1 to F14 and F16, the user F15 (2026-12-23).

---

## Appendix: the model script against the design (step 0)

`2026-12-23-merchant-exits-model.py` was run: 19 examples recomputed, 20 states of section 9, 6000 random sequences, and all 10 runs with one rule removed fail as they must. Line numbers are the script's.

| Design | Rule | Script |
|---|---|---|
| 5.3 | Split; D; N; K*; P; L; h | `split` 32; `Row.D` 165; `Row.cover` 170; `Row.own_left` 174; `Row.profit` 178; `Row.loss` 182; `Row.holding` 186 |
| 5.3 | X | `Row.receive_own` 189 |
| 5.3 | E; G; C | `Company.equity` 236; `gain` 242; `parts` 245 |
| 5.3 | Vehicle; entry | `Sequence.vehicle` 774; `enter` 880, `hire` 891 |
| 5.3 | W, currencies, lower value of lots, tax still to assess | Constants or one given number; not computed |
| 5.4 | Outlay; return; the call; ranks | `outlay` 274; `return_capital` 281; `call` 287; `pay_ranked` 131 |
| 5.5 | Free; payable; top-up | `free` 254; `payable` 258; `top_up` 324 |
| 5.6 | Rows; then the company | `settle` 344; `pay_unshared` 371 |
| 5.7 | Distributable; capital debts; profit | `left_after` 263; `pay_capital_debts` 383; `distribute` 392; check after it 411 |
| 5.8 | Marks | `Sequence.week` 826 (loss only); stall, idle, credit in `Life` 977 |
| 5.8 | Leaving; lots; takeover; closing the account | `leave` 420; `hand_over` 496; `take_over` 507, `uncounted` 527, `brings` 534; `close_books` 538 |
| 16 | What a leaver owes beyond what it holds | `leave` 420; `Company.expected`, `Company.pass_claims`; write-off in `fall` 628 |
| 5.8 | Successor; retained company; closure | `succeed` 578, `assess` 584; `retain` 591; `finish` 600 |
| 5.9 | Levy | `levy` 334 |
| 6.1, 6.4, 6.5 | Pass, list, settlement | `Sequence.outside` 900; `fall` 628 |
| 6.3 | Estate | `Estate.pay_out` 123 |
| 6.2, 6.6, 7.2, 9 | Waits, dormancy, limits | `Life` 977, `check_states` 1066 only |
| 7.1, 7.3, step down, storage, client goods, limited stake, spin-off, relocation, migration, aggregate mode, protection | | Not in the script |
| 8 | Week; opening | `week` 826; `opening` 838 |
| 11 | Properties | `check_all` 932 and checks at each event |

**The script does what the text does not say**

1. The successor is the first row (F3).
2. A taken-over debt starts at age 0; company debts never age (F7).
3. The limit on an old capital debt is the value of the lots; for a bankrupt heir there is none (F4).
4. The restart wait applies to a first bankruptcy in `Life`; `fall` and `outside` know no wait (F6).
5. A receipt pays batches in list order; the retained batch stands first (F2).
6. The pass of 6.1 pays loans too, and their age counts for `bankrupt_weeks`; ages rise by 3 a step; no rank order at equal age (F13).
7. `Life` never sets the stall and idle counts back; the text says "in a row".
8. Goods are handed over in whole lots (F8).
9. `call` pays all debts at once by rank; the engine pays by kind at different steps of the week.
10. Z of a bankrupt returns to the row (F9).
11. All exits of an opening run in one row order; the text puts forced ones first.
12. A vehicle is ordered and delivered in one step, except in example 12.
13. A dormant row cannot be hired (F14).
14. A hire is priced at book value; text and code use the market value.

**The text says what the script does not do:** rows marked "Not in the script" above; W's formula; S less the spin-off claim; Z of the company; the group's coins at ranks ② to ④; unpaid upkeep of own-account rows; liens in random sequences; the pass of a retained company's payments in weekly steps (F5).

For these the script proves nothing. Their proof is the tests of Tasks 4 to 7, 9, 12, 14 and 15, which take their numbers from the text.

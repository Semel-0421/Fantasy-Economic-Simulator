# Plan 4a: Full-Reserve Banking, National Bank and Private Banks — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Separate the state's cash from deposits, enforce full reserve for every bank, and add a postal bank and a trade bank per nation with deposits, maturity-matched time deposits, loans, public funds, bill guarantees, a postal network and shares the player can buy.

**Architecture:** The national wallet stays `Account::BankReserve(nation)`; customers' coins move to new custody accounts that no bank may spend. Private banks are interest groups (`GroupTable` rows) whose own capital is the group's cash; their state lives in a new module `agents/private_banks/`. A lender is identified by `LenderId` instead of a nation index, so the existing loan, bill and margin tables keep their shape.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), fixed-point `Fx`, the journal in `stats/journal.rs`, CSV config under `data/`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-4a-banking-design.md` (Korean: `.ko.md`). Rule ids below (F2, T3, G4 ...) are the spec's.

## Global Constraints

- **[User 12-14]** `2026-12-14-plan4-execution.md` governs the order of work, the grouping of tasks into packages, the gates, the long tests and what is cut or moved. Where a line of this plan differs, that file holds.
- Base: the commit the user names after V44 group 2 is done (user, 2026-12-19; replaces U4-1). It must hold Plan 3 and V44 group 2. Nothing in this plan starts before it. How Task 1 meets V44's deferred settlement: section 9 of the execution file.
- Plan 3's rules do not change. Use its node-currency lookup and currency-pair exchange budget; do not read the continent directly in new code.
- Permille arithmetic: `p_permille × x` in this plan means x × p / 1000, multiplied first, rounded down, in i64. A weekly amount from a yearly permille divides last: x × p / (1000 × 52).
- Only minting creates coins (DEC-061). Every payment goes through `stats::transfer` or the buffered variants; a write-off is a journal accrual that names the creditor, never a coin movement.
- Gates: the package gate of `2026-12-14-plan4-execution.md` section 1 before each package's commit; the full suite, the long tests at its milestones. Test failures are judged against the list in `Docs/superpowers/testing.md`; Clippy has no baseline list any more.
- Golden-hash equality is not a gate. Fixtures are re-recorded only at the milestones of the execution file. Tests that compare built sections with the old `start.save` bytes (`tests/build.rs`) are updated in the task that changes those bytes, and the report says which.
- Behaviour changes start from a failing focused test (agent rule 15).
- The bench is run only when the user asks (agent rule 16), also where a step below says "bench". The 1 s budget is abolished.
- Config values marked [Draft] are the Planner's placeholders. They may be tuned only in Task 12, with the user's approval.
- One commit per package, by path (`git commit -- <paths>`), with the co-author trailer. Never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output. No push without Antigravity's review and the user's yes.
- Reports: `.superpowers/sdd/plan4a/task-N-report.md`.
- Builders and models: as the user set for Plan 3 (Codex integrates; Claude takes a parallel piece where a task says "may split"). A question for the user goes to the Planner first.

## Review Focus

1. **Odd amounts in pro-rata splits.** A loss of 7 over three depositors, or interest of 1 over two funding sources, must leave F2 and coin conservation exact; the remainder goes to the largest holder, lowest id on a tie. Test in Task 7 (`term_loss_remainder_goes_to_largest_holder`) and Task 3 (`split_interest_remainder`).
2. **A world without city branches.** In an absorbed world banks stand only at seat nodes, and a continent may have no nation. Banks are still founded for every nation; a continent without nations has none and nothing panics. Test in Task 2 (`absorbed_world_branches_at_seats`, `continent_without_nations_has_no_banks`).
3. **No lender has money.** A borrower with a shortfall when the wallet has no excess and both banks have nothing lendable gets no loan, no negative balance and no error. Test in Task 3 (`no_lender_has_money`).
4. **The player's money at a bank that is recapitalised.** Demand deposit, time deposit and fund units are unchanged; only shares change: diluted by an issue, or cancelled when the capital is gone. Test in Task 10 (`recapitalisation_keeps_customer_accounts`).
5. **A guaranteed bill whose issuer is gone and whose bank is under its floor on the due date.** The holder is still paid the face from the guarantee reserve. Test in Task 6 (`holder_paid_when_issuer_bankrupt_and_bank_under_floor`).

---

## File map

New files (all under `engine/fes-sim/src/agents/private_banks/` unless a path is given):

| File | Responsibility |
|---|---|
| `mod.rs` | `PrivateBanks` component: which groups are the postal and trade bank of each nation, the player's main bank per nation, bank policy values; lookups |
| `lender.rs` | `LenderId`, lendable money per lender, per-lender loan rate, lender choice (L5), funding split (L2) |
| `deposits.rs` | Demand deposits and national custody: `CustodyTable`, deposit, withdraw, pay-from-deposit, D4 routing |
| `term.rs` | `TermBuckets`, `TermDeposits`: open, fund a loan, take a repayment, book a loss, mature |
| `postal.rs` | Post offices, postage, money orders, bills payable at the post |
| `guarantee.rs` | Guarantee reserve, fee, payout and takeover of the claim |
| `invest.rs` | The bank's own buying and selling of shares and bonds |
| `fund.rs` | `FundTable`: units, value per unit, subscribe, redeem, fee |
| `shares.rs` | `BankShareTable`, book capital, dividends, control, policy bounds |
| `resolution.rs` | Capital floor, stop of new business, recapitalisation |
| `../share_capital.rs` | `ShareIssuer`, `ShareChange`, the event of a changed count (Task 10); the share counts of facilities and ventures (Task 10A) |
| `system.rs` | `PrivateBankSystem` (Finance phase, order 101): weekly order of the above |
| `engine/fes-sim/src/commands/private_bank.rs` | Player commands of Tasks 2, 5, 7, 9, 10 |
| `engine/fes-sim/src/views/private_banks.rs` | Read model for the UI |
| `engine/fes-sim/tests/private_banks_*.rs` | One test file per task, named in the task |
| `engine/fes-sim/tests/common/banks.rs` | Test helpers listed in Task 1 |

Existing files changed: `stats/account.rs`, `stats/journal.rs`, `stats/save.rs`, `stats/save/validation.rs`, `stats/bond_evidence.rs`, `stats/office.rs`, `event_record.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/bank_npc.rs`, `agents/bank_seizure.rs`, `agents/loans.rs`, `agents/groups.rs`, `agents/ledger.rs`, `agents/seeding.rs`, `agents/money_ledger.rs`, `agents/asset_markets.rs`, `agents/asset_prices.rs`, `agents/bond_desk.rs`, `agents/credit_system.rs`, `agents/credit/secured.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `agents/merchants/job_sales.rs`, `agents/merchants/system.rs`, `agents/production/upkeep.rs`, `commands/bank.rs`, `commands/player_command.rs`, `commands/support.rs`, `commands/trade.rs`, `engine/fes-data/src/config/{fields,defaults}.rs`, `data/{free,fullscale}/config.csv`.

Shared names used across tasks:

```rust
// stats/account.rs — new variants, wire tags 15..=20 in this order
Account::NationalCustody(i32 /*nation*/)
Account::BankVault(i32 /*group*/)       // demand deposits
Account::BankTerm(i32 /*group*/)        // time-deposit coins not out on loan
Account::BankFund(i32 /*group*/)        // the fund's coins
Account::BankGuarantee(i32 /*group*/)   // guarantee reserve
Account::PostalTransit(i32 /*group*/)   // money orders on their way
// all six: Sector::S12. KIND_POSTAL_BANK and KIND_TRADE_BANK groups: Sector::S12.

// agents/groups.rs
pub const KIND_POSTAL_BANK: u8 = 9; // Plan 3 took 7 and 8
pub const KIND_TRADE_BANK: u8 = 10;
pub fn is_bank(kind: u8) -> bool;

// agents/private_banks/lender.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LenderId(pub i32);            // >= 0: national bank of that nation; < 0: private bank, group = !id
impl LenderId {
    pub fn national(nation: i32) -> Self;
    pub fn bank(group: i32) -> Self;
    pub fn group(self) -> Option<i32>;
    pub fn nation(self, banks: &PrivateBanks) -> i32;
    pub fn capital_account(self) -> Account;   // BankReserve(nation) or Group(group)
}
```

Config keys (in `fes-data` defaults and both `config.csv` files):

| Key | Value | Source |
|---|---|---|
| `bank.private_start_capital_permille` | 100 | spec 5.2 |
| `bank.term_weeks` | 26,52,104 | spec T2 |
| `bank.term_safety_weeks` | -1 (= `bank.loan_grace_weeks` + auction weeks) | spec T3 |
| `bank.min_capital_permille` | 100 | spec B1 |
| `bills.guarantee_fee_min_permille` / `_max_permille` | 10 / 50 | spec 12, accepting houses |
| `bank.term_margin_permille` | 200 | [Draft] |
| `bank.policy_loan_share_permille` | 500 | [Draft] |
| `bank.invest_share_permille` | 20 | [Draft] |
| `bank.liquidity_floor_permille` | 500 | [Draft] |
| `bank.fund_fee_permille` | 10 | [Draft] |
| `bank.dividend_permille` | 500 | [Draft] |
| `bank.shares` | 10000 | spec O2 |
| `share.regroup_ratio` | 10 | spec O7a, O8, K6 |
| `facility.max_outside_permille` | 490 | spec K4; replaces `facility.max_listed_shares` |
| `share.buyback_cash_permille` | 2000 | [Draft] |
| `share.buyback_permille` | 500 | [Draft] |
| `bank.buyback_above_permille` | 1500 | [Draft] |
| `bank.buyback_permille` | 200 | [Draft] |
| `bank.resolution_weeks` | 13 | [Draft] |
| `post.postage_per_1000_people` | 2 | [Draft] |
| `post.postage_per_unit` | 1 | [Draft] |
| `post.order_fee_permille` | 10 | [Draft] |
| `bills.guarantee_required_face` | 1000 | [Draft] |

---

### Task 0: Fix the base and record the baseline

> **[User 12-14]** Package A1, with Task 1. Steps 3 and 5 are done on `claude/plan4-prep`. Step 4 runs the report and the package gate only: Plan 3's final gate on the same commit is the baseline failure list.

**Goal:** Know the exact commit this plan starts from and what the economy and the test suite look like there, so that every later change is measured against it and no old failure is counted as new. Done when the base commit, the baseline failure list and the baseline report are written down.

**Files:**
- Create: `.superpowers/sdd/plan4a/baseline.md`
- Create: `engine/fes-sim/tests/common/banks.rs`, `engine/fes-sim/examples/finance_report.rs`

**Interfaces:**
- Produces: `finance_report` example: `cargo run --release --example finance_report -- --data ../data/free --seeds 1,2,3 --years 30` prints one table per seed with the columns of spec section 8 (loans by lender, time-deposit and fund balances, bank capital, recapitalisations, facility bankruptcies, household consumption met, write-offs by bearer). Columns that do not exist yet print 0.

- [ ] **Step 1:** Confirm with the Planner the commit where Plan 3 is finished. Create branch `claude/plan4a-impl` from it (`codex/` if Codex builds) and bring in `claude/plan4-prep`. Write the commit id at the top of `baseline.md`.
- [ ] **Step 2:** Re-check every `file:line` of spec section 9 against that commit; write the corrected list into `baseline.md`. If a seam named in this plan's File map no longer exists, stop and report to the Planner.
- [ ] **Step 3** (done on `claude/plan4-prep`)**:** Write `finance_report.rs` from existing state only (`NpcLoanTable`, `LoanTable`, `AssetMarkets.debt`, `FinanceState`, bankruptcy events, household consumption met).
- [ ] **Step 4:** Run it and the full gates; paste the three tables and the gate result lines into `baseline.md`.
- [ ] **Step 5** (done on `claude/plan4-prep`)**:** Commit `examples/finance_report.rs` and `tests/common/banks.rs` (empty module with a doc comment).

### Task 1: The wallet split

**Goal:** Separate the coins the state owns from the coins it only keeps for others, so that the national bank can never spend or lend a depositor's money. Done when custody sits in its own account per nation, the state's spendable money is its wallet balance alone, and the player is refused at the national bank before founding a company.

Spec: 5.1, F2, D1, D2, D5, O5, E1, E4.

**Files:**
- Modify: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `agents/asset_markets.rs`, `agents/money_ledger.rs`, `agents/seeding.rs`, `commands/bank.rs`, `commands/support.rs`, `commands/trade.rs`, `agents/shorts.rs`, `agents/roads.rs`, config files. Found on 2026-12-19, they move or read a deposit too: `agents/bank_seizure.rs`, `agents/credit_system.rs`, `agents/production/upkeep.rs`, `agents/ventures.rs`, `agents/state_projects.rs`, `agents/balance_sheet.rs`, `agents/receipts/validation.rs`, `views/receipt.rs`, `commands/securities.rs`, `commands/reject.rs`, `stats/bond_evidence.rs`
- Test: `tests/private_banks_wallet.rs`, `tests/common/banks.rs`

**Interfaces:**
- Produces:
  - `Account::NationalCustody(nation)`; `BankState.player_deposit[nation]` stays as the claim and now always equals the custody account's balance.
  - `BankState::spendable(n) -> i64` returns `reserve[n]` (no subtraction).
  - `commands::support::player_has_company(world) -> bool`, on top of the existing `commands::facility::player_company(groups)`.
  - Test helpers in `tests/common/banks.rs`: `assert_full_reserve(sim: &Simulation, what: &str)` (asserts F2 for every custody account that exists so far; later tasks extend it), `found_player_company(sim: &mut Simulation)`, `player_at_branch(sim: &mut Simulation, nation: usize)`.
- Removed: deposit interest (`bank_system.rs` step and the `bank.deposit_interest*` use), `BANK_RUN` (kind 1 is never started; `bank_run_drain`, the withdrawal cap in `support.rs`, `finance.run_cover_permille` in `judge()`), `payable_deposit`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn custody_coins_equal_deposit_every_turn()          // 104 turns with a deposit of 500: assert_full_reserve each turn
#[test] fn state_spending_cannot_touch_custody()             // wallet 0, custody 500: state wages paid == 0, custody still 500
#[test] fn withdrawal_never_refused_for_lack_of_bank_coins() // wallet drained to 0, deposit 500: BankTransfer{-500} succeeds
#[test] fn deposit_earns_nothing()                           // 52 turns: player_deposit unchanged
#[test] fn national_bank_refuses_player_without_company()    // BankTransfer / TakeLoan → Err(RejectCode::NeedsCompany)
#[test] fn national_bank_accepts_player_company()            // after found_player_company: BankTransfer{+500} ok
#[test] fn bank_run_never_starts()                           // finance.event_chance_permille 1000, 40 quarters: no event of kind 1
```

- [ ] **Step 2:** Add `mod private_banks_wallet;` to `tests/main.rs` and run `cargo test -p fes-sim --all-features --test integration private_banks_wallet::`; all seven fail.
- [ ] **Step 3:** Add the account variant (tag 15) to `Account`, `sector`, `node`, `balances`, `balance_mut`, save tags and validation.
- [ ] **Step 4:** Route every deposit movement through coins: deposit `Player → NationalCustody`, withdrawal and purchase-from-deposit `NationalCustody → Player/seller`, instalment-from-deposit `NationalCustody → BankReserve`. Credits that today go "reserve plus deposit" (dividends, coupons, rent) go `payer → NationalCustody` (routing to private banks comes in Task 2).
- [ ] **Step 5:** Make `spendable` the wallet balance; fix its callers; add `NationalCustody` to `continent_money` and `MoneyTotals`.
- [ ] **Step 6:** Remove deposit interest and the bank run; add `RejectCode::NeedsCompany` (`"needs_company"`, `commands/reject.rs`) and the company check to `BankTransfer`, `TakeLoan`, `RepayLoan` at a national branch.
- [ ] **Step 7:** Update the byte-pinned tests that this changes; list them in the report.
- [ ] **Step 8:** Run the gates and the bench. Expected: the seven tests pass, `coin_conservation` and `identity_tests` pass.
- [ ] **Step 9:** Commit.

### Task 2: Private banks exist: founding, capital, branches, demand deposits

> **[User 12-14]** Package A2 builds Tasks 2 and 3 as one commit and ends with the skeleton of the execution file, section 6.

**Goal:** Put two competing private banks into every nation and give the player a safe place for coins from the first week. Done when each nation has a postal bank and a trade bank with start capital and a branch in every city, and a demand deposit can be put in and taken out in full at any time without being lent.

Spec: 5.2, D2–D5, N2 (branches only), O2 (holders at start).

**Files:**
- Create: `agents/private_banks/{mod,deposits,system}.rs`, `commands/private_bank.rs`
- Modify: `agents/groups.rs`, `agents/ledger.rs`, `agents/seeding.rs`, `agents/mod.rs`, `agents/module.rs`, `stats/account.rs` (+ save, validation), `agents/bond_desk.rs`, `agents/policy_system.rs`, `agents/credit_system.rs`, `agents/subsidies.rs`, `agents/state_projects.rs`, `agents/production/upkeep.rs`, `agents/asset_markets.rs`, `agents/ventures.rs`, `commands/player_command.rs`, `commands/trade.rs`, config files
- Test: `tests/private_banks_founding.rs`

**Interfaces:**
- Consumes: Task 1's custody routing and helpers.
- Produces:

```rust
// mod.rs
pub struct PrivateBanks {            // component "agents.private_banks", version 1
    pub postal: Vec<i32>,            // per nation: group id
    pub trade: Vec<i32>,             // per nation: group id
    pub start_capital: Vec<i64>,     // per group id of a bank, else 0
    pub player_main_bank: Vec<i32>,  // per nation: group id, default postal
}
impl PrivateBanks {
    pub fn of_nation(&self, nation: i32) -> [i32; 2];           // [postal, trade]
    pub fn nation_of(&self, group: i32) -> i32;                 // -1 if not a bank
    pub fn has_branch(&self, world: &WorldState, group: i32, node: i32) -> bool; // NodeBanks::is_branch && node's nation == bank's nation
}
// deposits.rs
pub struct CustodyTable { holder: Vec<Account>, bank: Vec<i32>, amount: Vec<i64> }  // "agents.custody", version 1; demand deposits at private banks
pub fn deposit(world: &mut WorldState, holder: Account, bank: i32, amount: i64) -> i64;
pub fn withdraw(world: &mut WorldState, holder: Account, bank: i32, amount: i64) -> i64;
pub fn player_account_in(world: &WorldState, nation: i32) -> Account; // D4: NationalCustody, else BankVault(main bank), else Player
// commands
PlayerCommand::PrivateBankTransfer { bank: i32, amount: i64 }
PlayerCommand::SetMainBank { nation: i32, bank: i32 }
```

- Seeding: per continent, `private_start_capital_permille × coin_supply` split evenly over that continent's banks. The trade bank's capital and half of the postal bank's come out of the households' share; the other half of the postal bank's comes out of that nation's wallet seed. Journal: `Genesis → Group(bank)`, `TransferKind::Seeding`.
- A bank group is excluded from: facility ownership and founding, the groups' bond-buying offers (`bond_desk.rs`), bond issue and share listing for working cash, lobbying, subsidies, state projects, guild membership. `group_start_cash` returns 0 for both kinds.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn each_nation_has_a_postal_and_a_trade_bank()
#[test] fn start_capital_matches_config_and_supply_is_unchanged()   // sum over continent == permille × supply (± remainder to the international reserve); assert_conserved at turn 0
#[test] fn postal_bank_capital_is_half_from_the_wallet()            // wallet seed == old seed − half the postal bank's capital
#[test] fn absorbed_world_branches_at_seats()
#[test] fn continent_without_nations_has_no_banks()
#[test] fn bank_groups_take_no_part_in_ordinary_group_rules()       // 104 turns: owns 0 facilities, issued 0 bonds, no lobby fee paid, no subsidy received
#[test] fn player_deposits_at_a_private_bank_from_the_start()       // no company: PrivateBankTransfer{+300} at a city branch ok; assert_full_reserve
#[test] fn private_bank_refused_in_a_village()
#[test] fn dividends_reach_the_main_bank_without_a_company()        // player share dividend lands in BankVault(main bank)
#[test] fn bank_capital_cannot_pay_from_the_vault()                 // capital 0, vault 300: a bank payment of 10 pays 0
```

- [ ] **Step 2:** Run; all fail.
- [ ] **Step 3:** Add the kinds, `is_bank`, the sector mapping, the exclusions.
- [ ] **Step 4:** Add `Account::BankVault` (tag 16) and the other four variants (tags 17–20) now, so that the save layout changes once.
- [ ] **Step 5:** Implement founding and seeding, `PrivateBanks`, `CustodyTable`, the two commands and `player_account_in`; switch Task 1's credits to `player_account_in`.
- [ ] **Step 6:** Extend `assert_full_reserve` to `BankVault`; add all new accounts to `continent_money`.
- [ ] **Step 7:** Gates, bench, byte-pinned tests updated and listed. Commit.

### Task 3: Lenders: who lends, at what rate, to whom

**Goal:** Make lending a matter of who has money to lend: each lender has its own funds and its own rate, so credit tightens where a lender runs dry. Done when every loan names its lender, a borrower gets the cheapest lender that has the money and a branch in reach, and policy loans draw only on the treasury's surplus.

Spec: 5.1 (policy loans), L1, L2 (capital part), L5, L6, L7, E2, E3.

**Files:**
- Create: `agents/private_banks/lender.rs`
- Modify: `agents/loans.rs`, `agents/banks.rs` (`LoanTable`), `agents/bank_npc.rs`, `agents/bank_system.rs`, `agents/bank_seizure.rs`, `agents/production/bankruptcy.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `commands/bank.rs`, `commands/player_command.rs`, `commands/facility.rs`, `stats/bond_evidence.rs`
- Test: `tests/private_banks_lending.rs`

**Interfaces:**
- Consumes: `LenderId`, `PrivateBanks`.
- Produces:

```rust
pub fn lendable(world: &WorldState, lender: LenderId, last_instalment_week: Option<i32>) -> i64;
//   national: policy_loan_share × state_excess (never below 0)
//   private:  capital above the floor of Task 10 (until then: all capital) + eligible term money (Task 7; until then 0)
pub fn loan_rate(world: &WorldState, lender: LenderId) -> Fx;   // today's formula with ratio = lendable / (lendable + lent by this lender)
pub fn choose_lender(world: &WorldState, borrower_node: i32, amount: i64, last_instalment_week: Option<i32>, allow_national: bool) -> Option<LenderId>;
//   cheapest rate among lenders with lendable >= amount and a branch in the borrower's nation; tie: private before national, then lower id
pub struct Funding { pub from_capital: i64, pub from_term: i64 }
pub fn pay_out_loan(world: &mut WorldState, lender: LenderId, borrower: Account, amount: i64, last_instalment_week: Option<i32>) -> Funding;
pub fn take_repayment(world: &mut WorldState, lender: LenderId, payer: Account, amount: i64, funding: Funding, interest_part: i64) -> i64;
pub fn book_loss(world: &mut WorldState, lender: LenderId, amount: i64, funding: Funding);
PlayerCommand::TakeLoan { lender: i32 /*LenderId.0*/, amount: i64 }
PlayerCommand::RepayLoan { lender: i32, amount: i64 }
```

- `LoanTable.nation` and `NpcLoanTable.nation` become `lender: i32` (a `LenderId`), with `capital_part: i64` added to both (the rest of the balance is term-funded). Table versions go up by one.
- `allow_national` is true for NPC facilities, NPC merchant rows and the player with a company; false for the player as an individual.
- A credit crunch in a nation blocks all three of its lenders. `FinanceRecord` per nation sums its three lenders; a per-lender record is added beside it.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn npc_borrows_from_the_cheapest_lender_with_money()
#[test] fn tie_goes_private_before_national_then_lower_id()
#[test] fn no_lender_has_money()                                    // no loan row, no negative balance, no error
#[test] fn policy_loan_stops_at_the_share_of_the_wallet_excess()    // excess 1000, share 500: lends 500, then 0
#[test] fn individual_player_cannot_take_a_policy_loan()            // Err(NeedsCompany); a private bank loan succeeds
#[test] fn loan_coins_leave_the_lenders_capital()                   // Group(bank).cash down by the amount, borrower up by it
#[test] fn write_off_reduces_the_lenders_book_capital_not_coins()   // assert_conserved; accrual names Group(bank)
#[test] fn split_interest_remainder()                               // interest 1, funding 1:1 → the capital side gets it
#[test] fn crunch_blocks_all_three_lenders()
```

- [ ] **Step 2:** Run; all fail.
- [ ] **Step 3:** Implement `lender.rs`; change the two loan tables; route `lend_to_npcs`, servicing, seizure proceeds, auction surplus, facility-sale repayment and the player commands through it.
- [ ] **Step 4:** Per-lender rate and records in `finance_system.rs`.
- [ ] **Step 5:** Gates, bench, report (include `finance_report` beside the baseline). Commit.

### Task 4: Margin credit, bill discounting and price cover move to the private banks

> **[User 12-14]** Split between two packages: bills and price cover go to package A3 with Tasks 5 and 6; margin credit goes to package A4 with Tasks 7, 8 and 9.

**Goal:** Stop the state's wallet from acting as a commercial bank. Done when household margin credit, bill discounting and price cover are done by the private banks from their own capital and the national bank does none of them.

Spec: L3, L4, C1, 5.1 ("gives up"). May split: margin credit (Codex) and bills plus price cover (Claude); shared file `lender.rs` belongs to the integrator.

**Files:**
- Modify: `agents/asset_markets.rs`, `agents/credit_system.rs`, `agents/credit/secured.rs`, `agents/merchants/job_sales.rs`, `agents/merchants/system.rs`, `agents/finance_system.rs`
- Test: `tests/private_banks_products.rs`

**Interfaces:**
- Consumes: `lendable`, `pay_out_loan`, `take_repayment`, `book_loss`, `PrivateBanks::of_nation`.
- Produces:
  - `AssetMarkets.debt_by_bank: Vec<[i64; 2]>` per market (postal, trade); `debt[m]` stays as their sum. Old national debt is zero in new worlds.
  - `SecuredBill.lender` may be `Account::Group(bank)`; `lendable_bill_coins(world, lender: LenderId) -> i64`.
  - `cover_seller(world: &WorldState, home_nation: i32, premium_room: i64) -> Option<i32>` (bank group).

- Margin draws: each bank lends from capital only (`last_instalment_week = None` selects no term money; no week sentinel such as `i32::MAX`), in proportion to their lendable capital. Repayments and write-offs are split by `debt_by_bank`.
- Price cover: weekly room per bank = `hedge_bank_share × Group(bank).cash`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn margin_credit_comes_from_bank_capital_only()      // wallet unchanged by a draw; BankTerm unchanged
#[test] fn margin_debt_is_split_by_what_each_bank_lent()
#[test] fn margin_write_off_hits_each_bank_by_its_share()
#[test] fn national_wallet_discounts_no_bill()                // 104 turns: no SecuredBill with a BankReserve lender
#[test] fn bill_advance_leaves_the_banks_capital()
#[test] fn cover_premium_and_claim_use_bank_capital()         // BankReserve untouched by Premium/Claim
#[test] fn merchant_takes_cover_from_the_bank_with_room()
```

- [ ] **Step 2:** Run; all fail. **Step 3:** Implement. **Step 4:** Gates, bench, report. Commit.

### Task 5: The postal network

**Goal:** Give the postal bank an income that follows the territory and people it serves, and give everyone a way to move coins without carrying them. Done when postage reaches the postal bank every week, a money order is held in full until it is paid out, and a bill can be collected at a post office.

Spec: 6.12 N1–N5.

**Files:**
- Create: `agents/private_banks/postal.rs`
- Modify: `agents/private_banks/system.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `agents/credit/secured.rs`
- Test: `tests/private_banks_postal.rs`

**Interfaces:**
- Produces:

```rust
pub fn has_post_office(world: &WorldState, node: i32) -> bool;   // population > 0 and inside a nation
pub fn collect_postage(world: &mut WorldState);                   // weekly: households per 1000 people, groups per facility or merchant row → Group(postal bank), TransferKind::Fee
pub struct MoneyOrders { from: Vec<Account>, to_node: Vec<i32>, amount: Vec<i64>, due_turn: Vec<i32> }  // "agents.money_orders", version 1
pub fn send_order(world: &mut WorldState, payer: Account, from_node: i32, to_node: i32, amount: i64) -> Result<(), OrderError>;
//   same nation only; fee = amount × order_fee_permille / 1000 → Group(postal); amount → PostalTransit(postal); paid out next turn at to_node
PlayerCommand::SendMoneyOrder { to_node: i32, amount: i64 }       // the player collects it when at to_node
SecuredBill.payable_at: i32                                       // node of a post office, or -1
```

- A bill with `payable_at >= 0` is collected by the postal bank on the due date: issuer → holder for the face, plus the order fee from the issuer to the postal bank. It guarantees nothing: what the issuer cannot pay is not paid.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn village_has_a_post_office_but_no_bank_branch()
#[test] fn postage_follows_population()                       // two nations, populations 2:1 → postage 2:1 (± 1)
#[test] fn postage_is_capped_by_what_the_payer_holds()
#[test] fn money_order_holds_the_coins_in_full()              // between send and payout: PostalTransit == sum of open orders; assert_full_reserve
#[test] fn money_order_across_nations_is_refused()
#[test] fn order_fee_is_income_of_the_postal_bank()
#[test] fn bill_payable_at_the_post_is_collected_not_guaranteed()
```

- [ ] **Step 2:** Run; all fail. **Step 3:** Implement; extend `assert_full_reserve` to `PostalTransit`. **Step 4:** Gates, bench, report. Commit.

### Task 6: Bill guarantees by the trade bank

**Goal:** Let large bills circulate on the trade bank's name without creating money: every guarantee is backed coin for coin. Done when the guarantee reserve covers the guaranteed face on every turn, the bank pays a defaulted bill from it on the due date and takes over the claim.

Spec: 6.13 G1–G7.

**Files:**
- Create: `agents/private_banks/guarantee.rs`
- Modify: `agents/credit/secured.rs`, `agents/credit_system.rs`, `agents/private_banks/lender.rs`
- Test: `tests/private_banks_guarantee.rs`

**Interfaces:**
- Produces:

```rust
SecuredBill.guarantor: i32                                         // trade bank group, or -1
pub fn guarantee_fee(world: &WorldState, issuer: Account, face: i64) -> i64;
//   permille = min + (max − min) × defaults_of_issuer.min(4) / 4, minus (max − min)/2 when collateral cover >= 2 × face; never below min
pub fn guarantee(world: &mut WorldState, bank: i32, bill: usize) -> bool;  // false when free capital < face; moves face Group(bank) → BankGuarantee(bank); fee issuer → Group(bank), TransferKind::Fee
pub fn settle_guarantee(world: &mut WorldState, bill: usize, paid_by_issuer: i64);
//   releases paid_by_issuer back to capital; pays the holder the unpaid rest from BankGuarantee; the bank becomes the creditor of the rest with the bill's recourse and collateral
```

- `issue_bill` refuses a bill with face above `bills.guarantee_required_face` that has no guarantor. A guaranteed bill skips the borrower's collateral check at discount.
- `lendable` for a trade bank never counts `BankGuarantee`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn guarantee_moves_the_full_face_into_the_reserve()
#[test] fn reserve_is_never_below_guaranteed_face()                       // 104 turns, every turn
#[test] fn guarantee_refused_when_free_capital_is_short()
#[test] fn large_bill_needs_a_guarantee()                                 // face 1001 without guarantor: refused; face 1000: issued
#[test] fn fee_rises_with_past_defaults_and_falls_with_collateral()       // 0 defaults, cover ≥ 2×: 10‰; 4 defaults, no cover: 50‰
#[test] fn paid_bill_returns_the_reserve_to_capital()
#[test] fn holder_paid_when_issuer_bankrupt_and_bank_under_floor()
#[test] fn bank_takes_over_the_claim_with_recourse()
#[test] fn postal_bank_never_guarantees()
```

- [ ] **Step 2:** Run; all fail. **Step 3:** Implement; add the reserve check to `assert_full_reserve`. **Step 4:** Gates, bench, report. Commit.

### Task 7: Time deposits with maturity matching

**Goal:** Let savers fund loans without any coin being lent twice or promised back early. Done when a loan draws only on deposits that mature after it ends, a loss falls on the depositors of that bucket in proportion, interest is what the loans paid less the bank's margin, and no deposit leaves before maturity.

Spec: T1–T9, L2 (term part), L4.

**Files:**
- Create: `agents/private_banks/term.rs`
- Modify: `agents/private_banks/{lender,system}.rs`, `agents/bond_desk.rs`, `commands/private_bank.rs`, `commands/player_command.rs`
- Test: `tests/private_banks_term.rs`

**Interfaces:**
- Produces:

```rust
pub struct TermBuckets { bank: Vec<i32>, matures: Vec<i32>, idle: Vec<i64>, lent: Vec<i64>, interest: Vec<i64>, open_claims: Vec<i32> }  // "agents.term_buckets", v1
pub struct TermDeposits { bucket: Vec<i32>, holder: Vec<Account>, principal: Vec<i64> }                                                  // "agents.term_deposits", v1
pub fn open_deposit(world: &mut WorldState, holder: Account, bank: i32, term_weeks: i32, amount: i64) -> i64;
pub fn eligible(world: &WorldState, bank: i32, last_instalment_week: Option<i32>) -> i64;   // None → 0 (capital only); Some(w) → Σ idle of buckets with matures >= w.saturating_add(safety)
pub fn draw(world: &mut WorldState, bank: i32, last_instalment_week: Option<i32>, amount: i64) -> Vec<(i32 /*bucket*/, i64)>;  // earliest eligible bucket first
pub fn repay(world: &mut WorldState, bucket: i32, principal: i64, interest: i64);   // margin share of interest → Group(bank)
pub fn lose(world: &mut WorldState, bucket: i32, amount: i64);                      // pro rata over the bucket's deposits; remainder to the largest holder, lowest row on a tie
pub fn mature(world: &mut WorldState, turn: i32);                                   // pays idle + interest pro rata; a bucket with open_claims > 0 stays for those claims only
pub fn advertised_rate(world: &WorldState, bank: i32, term_weeks: i32) -> Fx;       // loan_rate × (1 − margin) × average lent share of that term over the last 13 weeks; 1.0 share with no history
PlayerCommand::OpenTermDeposit { bank: i32, term_weeks: i32, amount: i64 }
```

- Invariant added to `assert_full_reserve`: `BankTerm(bank)` balance == Σ (`idle` + `interest`) of that bank's buckets, and Σ principal of a bucket's deposits == `idle + lent` of the bucket.
- Each loan row records which buckets funded it and how much (a small side table `TermFunding { loan_kind: u8, loan_row: i32, bucket: i32, amount: i64 }`), so that repayments and losses return to the right bucket.
- NPC depositors each week: groups by the rule of their bond offers; household nodes from idle money. Each picks the bank with the higher `advertised_rate` for the 52-week term; tie: lower id.
- No early withdrawal: there is no command and no function for it.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn loan_uses_only_buckets_that_mature_after_it_ends()       // bucket matures week 30, loan ends week 26, safety 6 → not eligible; matures week 32 → eligible
#[test] fn margin_draw_never_uses_term_money()                       // term money idle, capital 0: a margin draw gets nothing; eligible(bank, None) == 0
#[test] fn earliest_eligible_bucket_is_drawn_first()
#[test] fn repaid_coins_can_be_lent_again_within_the_window()
#[test] fn maturity_pays_everything_due_on_the_date()               // all loans repaid: depositors get principal + interest − margin on the maturity turn
#[test] fn depositors_bear_the_loss_pro_rata()                      // principals 600 and 400, loss 100 → 540 and 360
#[test] fn term_loss_remainder_goes_to_largest_holder()             // principals 3,2,2, loss 1 → 2,2,2 ... and loss 7 over 3,2,2 → 0,0,0
#[test] fn unresolved_loan_keeps_the_bucket_open_for_that_claim_only()
#[test] fn bank_never_owes_more_than_the_coins_received()           // 30 years, 3 seeds: assert_full_reserve each turn   // [User 12-14] not a test of its own: an assertion of the long file (execution file, section 3)
#[test] fn there_is_no_early_withdrawal()                           // no PlayerCommand variant withdraws a term deposit
#[test] fn households_and_groups_pick_the_higher_advertised_rate()
```

- [ ] **Step 2:** Run; all fail. **Step 3:** Implement `term.rs`; make `lendable`, `pay_out_loan`, `take_repayment`, `book_loss` use it (term money first, then capital, L2). **Step 4:** Gates, bench, report. Commit.

### Task 8: The bank's own investing

**Goal:** Let a bank earn on a small part of its own capital without touching depositors' coins or its ability to pay. Done when only capital above the liquidity floor is invested and the postal bank buys its own state's bonds first.

Spec: I1–I3, I2a, N6.

**Files:**
- Create: `agents/private_banks/invest.rs`
- Modify: `agents/bond_desk.rs`, `agents/asset_prices.rs`, `agents/production/upkeep.rs`, `agents/credit_system.rs`
- Test: `tests/private_banks_invest.rs`

**Interfaces:**
- Produces:

```rust
pub fn weekly_offer(world: &WorldState, bank: i32) -> i64;   // invest_share × max(cash − liquidity_floor × start_capital, 0)
pub fn sell_for_liquidity(world: &mut WorldState, bank: i32); // only when cash < floor: bonds by the path of the player's SellBond, shares by the path of sell_shares_above
```

- The bank's offer joins `BondOffers` as a group holder (`!group`). Shares it buys are `ShareTable` rows with `holder = group` (the first writer of such rows). A postal bank's offer is served to state bonds of its own nation before anything else.
- A bank's offer never meets its own bond or share issue or the other bank's shares.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn bank_invests_only_capital_above_the_floor()
#[test] fn customer_accounts_are_never_invested()             // BankVault, BankTerm, BankFund, BankGuarantee unchanged by the invest step
#[test] fn coupons_and_dividends_reach_the_banks_capital()
#[test] fn postal_bank_buys_state_bonds_first()
#[test] fn bank_sells_only_under_the_liquidity_floor()
```

- [ ] **Step 2–4:** Fail, implement, gates and report. Commit.

### Task 9: Public funds

> **[User 12-14]** Spec P3b: the funds take up new shares. A fund's shares are `ShareTable` rows with holder `fund_holder(bank)`, a new holder id beside `households_holder(nation)`; its bank shares are `BankShareTable` rows with the same holder; its venture shares are rows of `FundVentureShares { fund, venture, shares }` ("agents.fund_venture_shares", v1), and `household_shares` of a venture is the count outstanding less the player's and the funds'. `unit_value` counts all three (venture shares at `venture_price`). Dividends, payouts and residuals on them go to `BankFund`. Tasks 10 and 10A issue into these rows.

**Goal:** Gather household investors into funds, so that savings reach shares and bonds through one door and at the holder's own risk. Done when households' new buying goes through the funds, a unit is worth the fund's assets over the units outstanding, a redemption pays only what comes in, and the bank earns its fee and nothing else.

Spec: P1–P6, P3a.

**Files:**
- Create: `agents/private_banks/fund.rs`
- Modify: `agents/bond_desk.rs`, `agents/asset_prices.rs`, `agents/asset_markets.rs`, `commands/private_bank.rs`, `commands/player_command.rs`
- Test: `tests/private_banks_fund.rs`

**Interfaces:**
- Produces:

```rust
pub struct FundTable { bank: Vec<i32>, units: Vec<i64>, value_last_year: Vec<Fx> }             // "agents.funds", v1; one row per bank
pub struct FundUnits { fund: Vec<i32>, holder: Vec<Account>, units: Vec<i64> }                 // "agents.fund_units", v1; households per node
pub fn unit_value(world: &WorldState, fund: usize) -> Fx;   // (BankFund coins + bonds at remaining face + shares at share_price × exchange premium) / units; 1.0 when units == 0
pub fn subscribe(world: &mut WorldState, fund: usize, holder: Account, coins: i64) -> i64;
pub fn redeem(world: &mut WorldState, fund: usize, holder: Account, units: i64) -> i64;        // pays at most the fund's coins this week, after selling by the I2a paths
PlayerCommand::BuyFundUnits { bank: i32, coins: i64 }
PlayerCommand::RedeemFundUnits { bank: i32, units: i64 }
```

- The unit value is taken once a week, before that week's subscriptions and redemptions.
- Households' weekly security buying (`take_for_security`, `raise`) is redirected: a node's offer subscribes to a fund; the funds then make the offers. Households pick the fund with the lower fee, then the higher `unit_value / value_last_year`; tie: lower id. Their existing direct bond and share holdings are not touched.
- A household node redeems `min(units, shortfall / unit_value)` when its cash is under `bond_keep_weeks × desired`.
- Fee: the fund's value × `fund_fee_permille` / (1000 × 52) each week, rounded down (never `fund_fee_permille / 52` first, which is 0), `BankFund → Group(bank)`, `TransferKind::Fee`, capped by the fund's coins.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn households_buy_no_security_directly_after_4a()     // 104 turns: no new BondTable row with a household holder, no growth of households' ShareTable rows but by an I2a sale or a short sale to them; a paid issue adds rows to the funds only
#[test] fn existing_direct_holdings_stay()
#[test] fn units_are_bought_at_the_value_before_the_weeks_trades()
#[test] fn redemption_pays_only_coins_the_fund_has()          // fund coins 10, redemption worth 50 → pays 10, 40 worth of units remain
#[test] fn the_bank_takes_only_the_fee()                      // Group(bank) gains == fee; nothing else leaves BankFund to the bank
#[test] fn fund_coins_are_counted_in_conservation()
#[test] fn households_pick_the_cheaper_then_the_faster_growing_fund()
```

- [ ] **Step 2–4:** Fail, implement, gates and report. Commit.

### Task 10: Shares, dividends, control and recapitalisation

> **[User 12-14]** Package A5 builds Tasks 10 and 10A as one commit, after package A4. New shares are taken up by the funds (spec P3b).

> **[Builder, accepted by the Planner 12-20]** A bank rests from the weekly count on: it rests in the week after the one whose count put it under its floor (`weeks_under` > 0). The rest's rate offset multiplies: rate × (1000 + offset) / 1000. `SetBankPolicy` and `TakeUpRight` ask no branch: the player may give them from anywhere.

**Goal:** Make a bank something the player can own, profit from and steer, and settle what happens to a bank that falls under its capital floor. Done when shares trade with the nation's households, dividends are paid by share, a holder of more than half the shares sets the policy within bounds (never at the postal bank), the share count changes only by a paid issue, a bonus issue, a consolidation or a cancellation, each with its own event, and a bank under its floor is dealt with by the rules of spec 6.9.

Spec: O1–O9, 5.2 (holders, book capital), B1, B2, N7, N8, G7.

**Files:**
- Create: `agents/private_banks/{shares,resolution}.rs`, `agents/share_capital.rs`
- Modify: `agents/private_banks/{mod,lender,system}.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `event_record.rs`
- Test: `tests/private_banks_ownership.rs`

**Interfaces:**
- Produces:

```rust
// PrivateBanks gains: pub shares_outstanding: Vec<i64>   // per group id of a bank, else 0; `bank.shares` at founding
pub const HOLDER_TREASURY: i32 = i32::MIN + 1;
pub struct BankShareTable { bank: Vec<i32>, holder: Vec<i32>, count: Vec<i64> }   // holders: PLAYER_HOLDER, households_holder(nation), fund_holder(bank), HOLDER_TREASURY; "agents.bank_shares", v1
pub fn book_capital(world: &WorldState, bank: i32) -> i64;
//   cash + BankGuarantee + capital_part of loans, bills and margin debt + bonds at remaining face + shares at share_price (no premium)
pub fn fundamental_price(world: &WorldState, bank: i32) -> Fx;   // max(book_capital, 0) / shares_outstanding
pub fn share_price(world: &WorldState, bank: i32) -> Fx;         // fundamental_price × the nation's stock-exchange premium; a trade's coins are count × price, rounded against the player
pub fn pay_dividends(world: &mut WorldState, turn: i32);      // quarter end: dividend_share × max(book_capital − book_capital at the last quarter end + dividends paid, 0), capped by cash above the liquidity floor
pub struct BankPolicy { pub term_margin_permille: i32, pub loan_rate_offset_permille: i32, pub dividend_permille: i32, pub invest_share_permille: i32 }
pub fn controller_is_player(world: &WorldState, bank: i32) -> bool;   // player holds more than half of shares_outstanding
pub fn under_floor(world: &WorldState, bank: i32) -> bool;            // book_capital < start_capital × min_capital_permille / 1000
pub fn issue_shares(world: &mut WorldState, bank: i32, count: i64, price: Fx) -> i64;   // O7 paid issue: to the households (postal bank: half to the treasury), as far as their money goes; returns the shares placed
pub fn bonus_issue_shares(world: &mut WorldState, bank: i32, ratio: i64);               // O7a: every holding × ratio, no coin moves
pub fn consolidate_shares(world: &mut WorldState, bank: i32, ratio: i64);               // O8: remainders paid in coins at fundamental_price
pub fn cancel_shares(world: &mut WorldState, bank: i32, holder: i32, count: i64);       // O9
pub fn buy_back(world: &mut WorldState, turn: i32);                                     // O9, quarter end after pay_dividends; trade banks only
pub fn recapitalise(world: &mut WorldState, bank: i32);                                 // B2: consolidation if due, then an issue; or a write-off and a new issue
// agents/share_capital.rs, new in this task (Task 10A adds to it):
pub enum ShareIssuer { Bank(i32), Facility(i32), Venture(i32) }
#[repr(u8)] pub enum ShareChange { PaidIssue = 1, BonusIssue = 2, Consolidation = 3, BuyBack = 4, WriteOff = 5 }
pub struct ShareCountChanged { pub issuer_kind: u8, pub issuer: i32, pub change: u8, pub count: i64, pub player_coins: i64, pub turn: i32 }
//   issuer_kind 0 bank, 1 facility, 2 venture; count is the shares added, negative when removed; player_coins is what the change paid the player, negative when the player paid; delivered as SimEventRecord::ShareCountChanged
PlayerCommand::BuyBankShare { bank: i32, count: i64 }
PlayerCommand::SellBankShare { bank: i32, count: i64 }
PlayerCommand::SetBankPolicy { bank: i32, policy: BankPolicy }
```

- Policy bounds: margin 0–500, rate offset −200 to +200, dividend 0–1000, invest share 0–100 (permille). Outside them the command is refused.
- Trades are at a branch of that bank, with the nation's households: a purchase is limited to the households' shares; a sale is filled as far as the households' idle money goes that week and the rest is refused. The player's holding of the postal bank is capped at half of its shares outstanding; `SetBankPolicy` on a postal bank is refused.
- Treasury dividends go to `BankReserve(nation)`.
- A bank under the floor makes no new loan, margin draw, bill advance, guarantee, cover sale or investment. After `resolution_weeks` consecutive weeks under it, `recapitalise` runs. With book capital above zero: when `fundamental_price` is under a tenth of `start_capital / bank.shares`, consolidate by `share.regroup_ratio`; then issue, at `fundamental_price`, the shares that bring book capital back to `start_capital`. With book capital zero or less: cancel every share without payment and issue `bank.shares` new ones for `start_capital`. The trade bank's new shares go to the households, paid from idle money as far as it goes; the postal bank's go half to the treasury (paid from the wallet's excess) and half to the households. The counter restarts.
- Identity, asserted every turn by `assert_shares_identity` in `tests/common`: for each bank the holdings in `BankShareTable` sum to `shares_outstanding`.
- In the weekly bank step a bank whose `fundamental_price` is at least `share.regroup_ratio` × `start_capital / bank.shares` makes a bonus issue.
- `SimEventRecord` gains a variant, so `web/src/sim/types.ts` and its fixture change with it (see the note in Task 11).
- `lendable` now subtracts the liquidity floor for private banks, as its Task 3 comment says.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn book_capital_ignores_the_exchange_premium()
#[test] fn player_controls_the_trade_bank_with_more_than_half()                 // 5,000 of 10,000: no; 5,001: yes
#[test] fn player_cannot_hold_more_than_half_of_the_postal_shares()
#[test] fn policy_outside_bounds_is_refused()
#[test] fn sale_is_filled_only_by_households_idle_money()                       // the player's sale at a branch; a paid issue of the bank is filled by the funds (spec P3b)
#[test] fn treasury_dividend_goes_to_the_wallet()
#[test] fn dividend_never_takes_cash_under_the_liquidity_floor()
#[test] fn bank_under_floor_stops_new_business_but_serves_customers()   // withdraw, maturity payout and redemption still work
#[test] fn recapitalisation_keeps_customer_accounts()                   // vault, term deposits, fund units unchanged
#[test] fn postal_recapitalisation_is_paid_half_by_the_wallet()
#[test] fn one_share_costs_about_a_ten_thousandth_of_the_capital()
#[test] fn issue_dilutes_but_keeps_the_players_shares()                // 1,200 of 10,000 before; after an issue of 2,000 still 1,200, of 12,000 (Task 10A adds the right and changes this test)
#[test] fn consolidation_moves_no_share_of_the_bank()                  // 1,205 shares at ratio 10 become 120, and 5 old shares are paid in coins
#[test] fn consolidation_comes_before_an_issue_when_the_price_is_low()
#[test] fn buy_back_cancels_household_shares_and_raises_the_players_part()
#[test] fn postal_bank_never_buys_back()
#[test] fn write_off_cancels_every_share_when_the_capital_is_gone()
#[test] fn bonus_issue_multiplies_every_holding_and_moves_no_coin()     // 1,200 of 10,000 become 12,000 of 100,000; the price is a tenth
#[test] fn each_change_of_the_share_count_emits_its_own_event()
```

- [ ] **Step 2–4:** Fail, implement, gates and report. Commit.

### Task 10A: Share counts of facilities and ventures

> **[User 12-14]** Spec P3b: every paid issue (`paid_issue_facility`, `paid_issue_venture`, Task 10's `issue_shares`; not `refill_as_paid_issue`, which goes to the group) and every lapsed right is sold to the funds, the fund with more coins first, each as far as `BankFund` goes, and the shares go to that fund's rows (Task 9). Nothing is added to `households_holder(nation)` by an issue. Where this task says "to the households" for new shares, read the funds.

> **[Builder, accepted by the Planner 12-20]** No regrouping (bonus issue or consolidation) while the holders' value is 0 or less: for a facility its `asking_price` less `facility_debt`, for a venture its cash, stake and `venture_value_years` years of profit. `TakeUpRight` asks no branch.

**Goal:** Give ordinary companies the same share-capital rules as banks, so that raising money, splitting shares and shrinking them are different events with different effects on a holder. Done when a facility's working-cash listing and a venture's capital raising create new shares at the price, bonus issues and consolidations keep every holder's part, facilities buy back and cancel, a facility lost in bankruptcy pays its residual and cancels every share with the short seller's gain recorded beside the holders' loss, filings list every change, and holdings sum to the shares outstanding on every turn.

Spec: 6.14 (K1–K11), O7a, O8, L7.

**Files:**
- Modify: `agents/share_capital.rs`, `agents/securities.rs`, `agents/asset_prices.rs`, `agents/credit_system.rs`, `agents/asset_markets.rs`, `agents/ventures.rs`, `agents/production/upkeep.rs`, `agents/production/bankruptcy.rs`, `agents/bank_system.rs`, `agents/shorts.rs`, `stats/disclosure.rs`, `views/publications.rs`, `commands/securities.rs`, `views.rs`, `lib.rs`, the config struct in `fes-data`, `tests/web_fixtures.rs`, `web/src/sim/types.ts`
- Test: `tests/share_capital.rs`

**Interfaces:**
- Consumes: `ShareIssuer`, `ShareChange`, `ShareCountChanged` (Task 10); today's `list_shares`, `share_fundamental`, `share_price`, `venture_fundamental`, `venture_price`, `household_shares`, `take_from_households`, `ShareTable`, `ShortTable`, `VentureTable`.
- Produces:

```rust
pub struct ShareCapital {                      // "agents.share_capital", v1
    pub facility_shares: Vec<i32>,             // shares outstanding; facility.shares at the start and at founding
    pub facility_reference: Vec<i64>,          // K3
    pub facility_change: Vec<(u8, i32)>,       // the latest ShareChange (0 none) and its turn
    pub venture_shares: Vec<i32>,              // venture.shares at the start
    pub venture_change: Vec<(u8, i32)>,
}
pub fn outstanding(world: &WorldState, issuer: ShareIssuer) -> i64;
pub fn paid_issue_facility(world: &mut WorldState, offers: &mut BondOffers, r: Refs, turn: i32, f: usize, nation: i32, payment: (Account, i64)) -> i64;
//   K4: called by credit_system.rs in place of list_shares; returns the coins raised
pub fn paid_issue_venture(world: &mut WorldState, offers: &mut BondOffers, config: &SimulationConfig, turn: i32, v: usize, want: i64) -> i64;
//   K5: called by Voyages::fit_out in place of its take_from_households
pub fn bonus_issue(world: &mut WorldState, issuer: ShareIssuer, ratio: i32);          // K6
pub fn consolidate(world: &mut WorldState, issuer: ShareIssuer, ratio: i32) -> bool;  // K6: false and no change when a remainder cannot be paid
pub fn regroup_due(world: &mut WorldState, r: Refs, turn: i32);                       // weekly, and before a paid issue of that company
pub fn buy_back_facilities(world: &mut WorldState, offers: &mut BondOffers, r: Refs, turn: i32);   // K8, quarter end
pub fn working_cash_need(world: &WorldState, r: Refs, f: usize) -> i64;               // the figure credit_system.rs compares a facility's cash with before it lists
// HoldingView gains: pub outstanding: i64, pub change: u8   // the ShareChange of this year, else 0
pub struct ShareChangeRecord {                 // one per change, kept as long as filings are kept
    pub issuer_kind: u8, pub issuer: i32, pub group: i32, pub change: u8, pub turn: i32,
    pub shares: i64,                           // added, negative when removed
    pub coins: i64,                            // raised by the company, negative when it paid
    pub proceeds: i64, pub loan_repaid: i64, pub residual: i64,     // write-off only, else 0
    pub price_before: i64,                     // the price at the start of the week of the seizure or takeover
    pub holders_loss: i64,                     // (price_before − residual per share) × (shares outstanding + short_shares)
    pub short_shares: i64, pub short_gain: i64,
}
// ShareCapital gains: pub records: Vec<ShareChangeRecord>, pub bankruptcy_price: Vec<i64>   // per facility: the price at the start of the turn of its seizure or takeover, kept until the write-off
pub fn write_off_facility(world: &mut WorldState, events: &mut EventBus, r: Refs, turn: i32, f: usize, proceeds: i64, loan_repaid: i64, new_group: i32) -> ShareChangeRecord;
//   K9, K9a: pays the residual, closes the shorts, cancels every share, restarts the count for new_group
pub fn refill_as_paid_issue(world: &mut WorldState, r: Refs, turn: i32, f: usize, group: i32, coins: i64);   // K9, third case
pub fn facility_debt(world: &WorldState, f: usize) -> i64;                           // K3a: the NPC loan only: shares exist only for NPC facilities, and a player's loans are not secured on one facility
pub struct IssueRight { pub issuer_kind: u8, pub issuer: i32, pub count: i64, pub price: Fx, pub lapses_turn: i32 }   // K4a: the player's part of a paid issue
// ShareCapital gains: pub rights: Vec<IssueRight>
pub fn lapse_rights(world: &mut WorldState, offers: &mut BondOffers, r: Refs, turn: i32);   // weekly: a right past its turn becomes a paid issue to the funds
// command TakeUpRight { issuer_kind: u8, issuer: i32, count: i64 }                   // pays the issuer as the issue does
// HoldingView gains: pub right: i64, pub right_price: Fx
// ShortTable gains: pub proceeds: Vec<i64>                                          // K9a: coins the open shares were sold for
// ShareChangeRecord gains: pub short_realised: i64                                  // proceeds − the coins paid to close
// Balance gains: pub outside_equity: Option<i64>                                   // K11
// CompanyFilingView gains: pub quarterly_share_changes: Option<Vec<ShareChangeRecord>>
```

- Every place that divides by or compares with `facility_shares` or `venture_shares` of the config reads `ShareCapital` instead: `share_fundamental`, `venture_fundamental`, `venture_price`, `household_shares`, the dividend in `upkeep.rs`, the payout in `ventures.rs`, the short room in `commands/securities.rs`.
- The cap on outside holders in `BuyShare`, in the group's own listing in `asset_markets.rs` and in `views.rs` becomes: outside shares at most `facility.max_outside_permille` of the shares outstanding. The group's own listing and buy-back in `asset_markets.rs` move existing shares and change no count.
- A paid issue issues coins taken / price shares, as `list_shares` does today, at the price before the issue. For a facility they are added to the `fund_holder(bank)` row of the fund that took them in `ShareTable`; for a venture `venture_shares` and that fund's `FundVentureShares` row grow and `player_shares` stays.
- A bonus issue or a consolidation changes every `ShareTable` row of the facility, the count outstanding (and so the group's own part), `player_shares` of a venture and every `ShortTable` row of the asset. Remainders follow spec K6 and K7. After a consolidation the count outstanding is the sum of the new holdings: an outside holder's remainder is paid by the group, the group's own remainder is dropped.
- The lent-share limit is `short_max_lent_shares` × shares outstanding / the starting count.
- `assert_shares_identity` (Task 10) also checks, for each facility, 0 ≤ outside shares − shares sold short ≤ `facility_shares` (a short sale adds the sold shares to the households' row today), and for each venture 0 ≤ `player_shares` ≤ `venture_shares`.
- Bankruptcy (spec K9): `distribute_auction_proceeds` in `bank_system.rs` calls `write_off_facility` with the proceeds and the loan repaid in place of paying the surplus to the previous group; a player's bankrupt facility in `go_bankrupt` is put into the auction in place of the family's takeover (`seize_facility_in` made to work without a loan row, for the facility's own nation), so its write-off comes from `distribute_auction_proceeds` too, with no loan to repay unless one is secured on it; the group's refill in `go_bankrupt` calls `refill_as_paid_issue` in place of its plain transfer.
- The residual per share is the residual over the shares outstanding. It is paid on every `ShareTable` row and on the group's own shares (shares outstanding − outside shares + shares sold short): the proceeds pay for the shares outstanding and the short seller's deposit pays for the shares sold short, the bank lending what the deposit lacks as `shorts::buy_back` does when financing is allowed; then the `ShortTable` row is removed with no purchase. A rounding remainder goes to the largest holder.
- Dividends: `pay_holders` in `upkeep.rs` takes the dividend on shares sold short from the short seller's deposit and not from the facility's owner (spec K7).
- Price (spec K3a): `share_fundamental` is (`asking_price` − `facility_debt`) over the shares outstanding, at least 1. `asking_price` keeps its value for buying a facility and for the auction.
- First refusal (spec K4a): `paid_issue_facility`, `paid_issue_venture` and Task 10's `issue_shares` first set aside new shares × the player's shares / shares outstanding, rounded down, as an `IssueRight` at the issue price that lapses at the end of the next turn, and sell the rest. `TakeUpRight` takes up to `count`, as far as the player's money goes. A right is not a share: it is in no holding and no identity until taken up.
- Task 10's `issue_dilutes_but_keeps_the_players_shares` changes here: on the issue turn 11,760 outstanding and a right of 240 beside the player's 1,200; after the right lapses and is sold to the funds, 1,200 of 12,000.
- Short proceeds (spec K9a): `SellShort` adds the coins received to `proceeds`; `shorts::buy_back` takes them off in proportion to the shares bought back; a bonus issue or a consolidation leaves them.
- `disclosure_eligibility` also holds a group for four quarters after a write-off of one of its facilities' shares.
- A world built before this task gets the starting counts and the reference prices of K3 when the section is first created.
- `HoldingView` changes, so the web type test changes with it (see the note in Task 11).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn working_cash_listing_creates_new_shares()                     // 100 outstanding; 10 sold: 110 outstanding, the group's own count still 100
#[test] fn paid_issue_at_premium_one_keeps_the_fundamental_price()       // within 1 coin
#[test] fn outside_holders_never_pass_the_cap()                          // at 490 permille of the shares outstanding the issue stops
#[test] fn groups_own_listing_changes_no_count()
#[test] fn venture_capital_raising_issues_shares()                       // after a wreck the player's 20 of 100 are 20 of more than 100
#[test] fn venture_payout_goes_by_shares_outstanding()
#[test] fn bonus_issue_keeps_every_part_and_the_total_value()            // price ≥ 10 × reference: counts × 10, each holding's value within 1 coin
#[test] fn consolidation_keeps_every_part_and_pays_remainders()          // 25 shares at ratio 10 become 2, and 5 old shares are paid in coins
#[test] fn consolidation_waits_when_a_remainder_cannot_be_paid()
#[test] fn short_positions_follow_a_bonus_issue_and_a_consolidation()
#[test] fn lent_share_limit_scales_with_the_count()
#[test] fn facility_buy_back_cancels_and_raises_the_other_parts()        // paid from the facility's cash
#[test] fn venture_never_buys_back()
#[test] fn auction_residual_goes_to_every_holder_by_share()                // group 60, households 30, player 10 of 100; residual 1,000: 600, 300, 100
#[test] fn residual_remainder_goes_to_the_largest_holder()
#[test] fn every_share_is_cancelled_and_the_buyer_holds_the_new_ones()
#[test] fn players_bankrupt_facility_is_auctioned_and_pays_its_residual() // no loan: the residual is the whole price; the player is paid for the shares they hold
#[test] fn groups_refill_is_a_paid_issue_to_the_group()                   // nothing cancelled; the outside holders' part shrinks
#[test] fn short_closes_at_the_residual_and_gains_what_its_holders_lose() // 10 short, price before 80, residual 12 a share: pays 120; short_gain 680 equals the loss on those 10
#[test] fn write_off_conserves_coins()
#[test] fn dividend_on_shares_sold_short_is_paid_by_the_short_seller()
#[test] fn share_price_takes_the_facilitys_loans_off()                    // asking price 10,000, loan 4,000, 100 shares: 60; a loan above the asking price: 1
#[test] fn player_may_take_up_their_part_of_a_paid_issue()                // holds 20 of 100; an issue of 10: a right of 2 at the issue price, 8 sold at once
#[test] fn right_not_taken_up_goes_to_the_funds_next_week()
#[test] fn paid_issue_adds_nothing_to_the_households_row()                 // facility, venture and bank: the new shares are in the funds' rows
#[test] fn bank_paid_issue_gives_the_player_a_right()                     // holds 1,200 of 10,000; an issue of 2,000: a right of 240
#[test] fn short_record_gives_the_realised_gain()                         // 10 sold for 950, closed for 120: short_realised 830
#[test] fn uncollected_margin_debt_is_written_off_against_the_lender()
#[test] fn filing_lists_the_write_off_with_residual_loss_and_short_gain()
#[test] fn group_publishes_for_four_quarters_after_a_write_off()
#[test] fn balance_shows_the_outside_holders_part()
#[test] fn shares_identity_holds_for_two_years()                         // seed 1, every turn
#[test] fn holding_view_gives_outstanding_and_this_years_change()
```

- [ ] **Step 2–4:** Fail, implement, gates and report. Commit.

### Task 11: Views and statistics

> **[User 12-14]** Package A6, with Task 12 Steps 1 to 3 and 5. It also carries the view to the web (UI plan Task 1); the struct exists from the skeleton of package A2.

**Goal:** Make everything the banks do visible to the player's screens, to the statistics office and to the measurement report. Done when one view carries every figure the bank screens show, its totals match the accounts, and each nation's series is the sum of its lenders.

Spec: 7, E3.

**Files:**
- Create: `views/private_banks.rs`
- Modify: `views.rs` (`statement`, the yearly figures per nation), `stats/bond_evidence.rs`, `stats/office.rs` (a `Table` variant per new series), `agents/finance.rs` (`FinanceState` and its saved `agents.finance` section), `agents/private_banks/mod.rs` (`agents.private_banks` version 3), `agents/private_banks/shares.rs`, `agents/private_banks/resolution.rs`, `examples/finance_report.rs`, `web/src/sim/types.ts` (`statement`, `privateBanks`), `tests/web_fixtures.rs`, `web/tests/fixtures/statement.json`, the byte pins of `tests/build.rs` that the two sections change
- Test: `tests/private_banks_views.rs` (with its `mod` line in `engine/fes-sim/tests/main.rs`), `tests/old_save.rs`

**Interfaces:**
- Produces the view the bank screens read. Rates are `Fx`; every amount is in coins.

```rust
// views/private_banks.rs
pub struct PrivateBanksView {
    pub here: BankHere,
    pub banks: Vec<BankView>,            // every private bank, by nation, postal before trade
}
pub struct BankHere {                    // the player's node
    pub node: i32,
    pub nation: i32,                     // -1 where the node belongs to no nation; then every field below is false, 0, -1 or empty
    pub national_branch: bool,           // a national-bank branch stands here
    pub national_open: bool,             // O5: the player has a company
    pub custody: i64,                    // the player's custody deposit in this nation
    pub policy_rate: Fx,
    pub policy_room: i64,                // the most the player's company can borrow as a policy loan now
    pub postal: i32, pub trade: i32,     // group ids of this nation's two banks
    pub postal_branch: bool, pub trade_branch: bool,
    pub post_office: bool,               // N2: true at every populated node of a nation
    pub main_bank: i32,                  // D4
    pub pay_bank: Option<i32>,           // D5: the LenderId.0 of the deposit that can pay for goods here (>= 0 national custody, < 0 a bank), None when none
    pub order_fee_permille: i32,
    pub order_destinations: Vec<i32>,    // N4: nodes a money order can be sent to from here; empty without a post office
}
pub struct BankView {
    pub bank: i32,                       // group id
    pub kind: u8,                        // KIND_POSTAL_BANK or KIND_TRADE_BANK
    pub nation: i32,
    pub lender: i32,                     // LenderId.0
    pub capital: i64, pub book_capital: i64,
    pub share_price: Fx,
    pub shares_outstanding: i64,
    pub share_event: u8,                 // the latest ShareChange this year: 0 none, 1 paid issue, 2 bonus issue, 3 consolidation, 4 buy-back, 5 write-off; read from the saved (kind, turn) of `PrivateBanks`
    pub holders: Vec<(i32, i64)>,        // (holder, shares)
    pub last_dividend: i64,              // the last dividend, all holders together: coins per share × shares, from the saved (coins per share, turn) of `PrivateBanks`
    pub share_cap: i64,                  // the most the player may hold: half of shares_outstanding at the postal bank (N7), all of them at the trade bank
    pub loan_rate: Fx,
    pub lendable: i64, pub loans_out: i64, // lendable: `lender::lendable` with the horizon `None` (capital only), as `FinanceRecord.lender_lendable`
    pub lending: u8,                     // 0 lending, 1 stopped by a credit crunch, 2 stopped under its capital floor
    pub under_floor_weeks: i32,
    pub loan_room: i64,                  // the most the player can borrow here now: collateral by today's rule and the lendable room over the loan term (choice 5: time deposits that outlast the loan count, so it may be above lendable; never above the credit limit); 0 with the borrow command's reason where it refuses
    pub demand_deposits: i64,
    pub terms: Vec<(i32, Fx)>,           // (weeks, advertised rate), one per `bank.term_weeks`
    pub term_lent_permille: i32,         // of all its time deposits, the share now out on loan
    pub buckets: Vec<(i32, i64, i64)>,   // (matures, idle, lent)
    pub fund_value: i64, pub fund_units: i64, pub unit_value: Fx,
    pub fund_fee_permille: i32,
    pub guarantee_reserve: i64, pub guaranteed_face: i64,
    pub policy: BankPolicy,
    pub policy_min: BankPolicy, pub policy_max: BankPolicy,   // O4: the config bounds
    pub player: PlayerAtBank,
}
pub struct PlayerAtBank {
    pub deposit: i64,
    pub term_deposits: Vec<(i32, i64)>,  // (matures, principal)
    pub units: i64, pub units_value: i64,
    pub shares: i64,
    pub right: i64, pub right_price: Fx, // spec K4a: new shares the player may still take up, and their price; 0 when none
    pub last_dividend: i64,              // what the player was paid by the bank's last dividend, saved in `PrivateBanks`
    pub orders: Vec<(i32, i64)>,         // (to_node, amount) waiting to be collected; postal bank only
}
pub fn private_banks(ctx: &SimContext) -> PrivateBanksView;   // as every view in `views.rs` takes it
```
- Evidence series, as `stats/bond_evidence.rs` has them: keyed by node and kind, kinds `BONDS = 0`, `DEPOSITS = 1`, `NPC_LOANS = 2`, `PLAYER_LOANS = 3`, each shown through an `office::Table` variant. `DEPOSITS` has counted custody and the private vaults since A2 and stays so; the loans are observed at each lender's capital node. The flow recorders (`record_deposit`, `record_npc_loan`, `record_player_loan`) take a nation and stay as they are. Added, not re-indexed (the four kinds keep their numbers): kinds 4 to 8, `TERM_DEPOSITS` (what depositors are owed), `FUND_UNITS`, `CUSTODY` (national custody alone), `LOANS_BY_LENDER` (both kinds of loan), `GUARANTEES` (guaranteed face), each observed at its lender's node and shown through a new `Table` variant.
- Saved for the view: `PrivateBanks` gains, per bank, the last share change (kind, turn), written by every change of a bank's count (`shares.rs`, `resolution.rs`), and the last dividend (coins per share, turn) with what the player was paid by it, written by `pay_dividend`. The section `agents.private_banks` goes to version 3; a version-2 section loads with the new columns empty. A loaded game shows the same `share_event` and `last_dividend` figures as before the save.
- Published per nation each year, in `FinanceState` and `views::statement`: loans by lender, time deposits (what depositors are owed: idle and lent principal of the term buckets), fund value (`fund_value`), bank capital (the bank's group account, spec 7). This changes the saved `agents.finance` section and its byte pins in `tests/build.rs`, the web `statement` schema and `statement.json`.
- `finance_report` fills every column of spec section 8.

- [ ] **Step 1:** Failing tests: `view_totals_match_the_accounts`, `nation_series_are_the_sum_of_its_lenders` (for each nation, the new series, time deposits, fund units, custody and guarantees, summed over its lenders equal the nation's figure; the loans already do since A2), `view_is_the_same_after_save_and_load` (the view of a played game after save and load equals the view before; the set-up gives non-zero bank figures, a share change and a dividend, and non-zero player figures, a deposit, a time deposit, units, shares and a dividend paid; A2's `the_private_banks_view_round_trips` stays), `a_version_2_private_banks_section_loads` (`tests/old_save.rs`), `here_lists_the_counters_of_the_players_node` (a city gives `national_branch`, `postal_branch`, `trade_branch` and `post_office`; a village gives `post_office` only; a node of no nation gives none), `national_custody_opens_with_a_company` (`national_open` is false at the start and true after `FoundCompany`), `loan_room_is_the_lendable_room_over_the_loan_term`, `no_loan_room_while_travelling_with_the_command_reason`, `share_cap_is_half_at_the_postal_bank`.
- [ ] **Step 2–4:** Fail, implement, gates and report. Commit.

The web screens for the new commands are a separate plan (`2026-12-13-finance-ui.md`), because the layout is the user's to decide (spec section 10). This task still keeps the web type test passing: update `web/src/sim/types.ts` and `engine/fes-sim/tests/web_fixtures.rs` for every command and event 4a adds or changes, and run `npm test` in `web/`. The web schema of `PrivateBanksView` is built here too, in package A6 (Task 1 of the UI plan).

### Task 12: Measurement, tuning, fixtures, documents

> **[User 12-14]** Part of package A6. Steps 4, 6 and 7 are done once, at milestone M2, for 4a, 4b and 4m together.

**Goal:** Prove that 4a holds over long runs and give the user the numbers the [Draft] values need. Done when the long test keeps full reserve and coin conservation on every turn, the measurement report is with the user, approved values are applied, fixtures are re-recorded and the documents are updated.

Spec: 8.

**Files:**
- Modify: `examples/finance_report.rs`; for the events of Step 2 `agents/private_banks/resolution.rs`, `agents/private_banks/fund.rs`, `agents/private_banks/term.rs`, the places that book a write-off, `event_record.rs`; `engine/.config/nextest.toml` (`[profile.long]`), `engine/fes-sim/tests/main.rs` (`mod` lines); `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`; at M2: fixtures under `engine/fixtures`
- Create: `tests/private_banks_long.rs`, `tests/unpriced_inventory_finance.rs`, `.superpowers/sdd/plan4a/measurement.md` (+ `.ko.md` for the user)

- [ ] **Step 1:** Add `tests/private_banks_long.rs`: 30 years, one test per seed (1, 2, 3), every turn `assert_full_reserve`, `assert_conserved` and `assert_shares_identity`. As execution file section 2 asks, each test carries `#[ignore = "long gate: …"]`, is listed in `[profile.long]` of `engine/.config/nextest.toml`, and the file has its `mod` line in `engine/fes-sim/tests/main.rs`. It must pass before anything else in this task. Where it runs: the 30-year runs of this step and of Step 2 run in the builder's cloud session, on its own pushed branch. If A6 is built on the user's PC, the long file is written first and its short form, not ignored, passes first; the 30-year runs then wait for the cloud run of milestone M2.
- [ ] **Step 1a (user request 2026-12-13):** Add `tests/unpriced_inventory_finance.rs` (with its `mod` line) for lots whose book cost is unknown (start stock, inputs from another continent, short production runs; Plan 3 R-21 lets such a lot carry a tax cost beside an unknown book cost). With seed 1 it checks: (a) pledged to a private bank, such a lot is valued like any lot, at min(intake price, market price), and after release or a paid loan its tax cost and unknown book cost are unchanged; (b) seized and auctioned, it books the sale with no cost error and no invented book cost; (c) every 4a statement or decision that reads inventory (bank investing in Task 8, share value and recapitalisation in Task 10, views and statistics in Task 11) reports its book cost as unknown, never as zero and never as an invented value. **[Planner 12-20]** As built, nothing in Tasks 8, 10 and 11 reads inventory, so (c) passes when it is written: it stays as a guard, with the figures of those tasks unchanged by an unpriced lot. It must pass before Step 2.
- [ ] **Step 2:** Run `finance_report` on the three seeds, with the count of each `ShareChange` by kind of issuer per year; write `measurement.md` with the baseline of Task 0 (`baseline.md`) beside it. Observations, not pass marks. Bank capital is the published figure (the group account) with book capital beside it; time deposits are what depositors are owed; fund balances are `fund_value`. Also: the fund value held in venture shares (`FundVentureShares` × venture price) and the redemptions not paid in full. Figures only the measurement needs come from events, never from new saved state. Events added by this task: a recapitalisation, an event of its own and distinct from a `PaidIssue` by rights; a write-off, with its bearer (NPC loans, depositors' losses, bank write-offs); a redemption the fund could not pay in full (units asked and paid), from `fund::redeem` and from the household redemptions inside `fund::step`.
- [ ] **Step 3: User gate.** The Planner takes the measurement and any proposed change of a [Draft] value to the user. Apply only what the user approves; re-run Steps 1 and 2 after a change.
- [ ] **Step 4:** Re-record fixtures (`fes-golden record`), list every file and the reason in the report.
- [ ] **Step 5:** Amend DEC-129 (shares no longer stay through bankruptcy and auction, spec K9; the share price takes the facility's loans off, K3a; the player's first refusal in a paid issue, K4a; a player's bankrupt facility is auctioned) and DEC-133 (a short closes at the residual; spec K9a). Write DEC-145 (the user's decisions of 2026-12-13 in spec sections 4–6, with [Draft] on the Planner's values), amend DEC-131's lender and the replaced rules in `SYS_BANKING.md`, add the new sections and keys to `02_Data_Formats.md`, add a CHANGELOG line. DEC-145 also records the choices accepted in the lead's review of A5 (`.superpowers/sdd/plan4a/lead-review-builder-choices.md`, items 1, 2, 3 and 6: a bank rests from the weekly count on; the rate offset multiplies; `SetBankPolicy` and `TakeUpRight` ask no branch; no regrouping while the holders' value is 0 or less), and brings back no floor on a venture's issue price.
- [ ] **Step 6:** Full gates of agent rules section 4, Antigravity's pre-push review. The Planner writes `.superpowers/sdd/plan4a/review.md` against the spec.
- [ ] **Step 7:** Commit. Push only with the user's yes. Then the Planner raises the Plan 2 baseline list with the user only after 4b and 4c are done.

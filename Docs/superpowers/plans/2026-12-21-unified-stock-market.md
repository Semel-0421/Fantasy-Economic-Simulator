# Unified Stock Market Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Date: 2026-12-21; the K1 audit was checked against the two reports on 2026-12-22. Status: **draft for the user's review; nothing is built before the user's yes**. Korean copy: `2026-12-21-unified-stock-market.ko.md`.

**Goal:** One stock market per continent, with its trade places, its short-selling licence, short sales by the public funds, and asset credit that is private and creates no money.

**Architecture:** `AssetMarkets` is split into priced markets (continents, then nodes) and margin books (nations, then nodes). The margin code of lane A keeps working on a book and only reads its premium from the book's market. The player's share commands ask one function where a share may be traded; a purchase across continents is paid through the international banks as a venture pays today.

**Tech Stack:** Rust, the `fes-sim` and `fes-data` crates, `cargo nextest`; the web schema in `web/src/sim/types.ts`.

**Spec:** `Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md` (approved 2026-12-20). Its rules U1-U9, M1-M6, P1-P5, K1-K4, S1-S4 are fixed. This plan argues from it; a builder reads both.

**Base:** `claude/plan4a-impl` at `03e9d9ca` (lanes A and B joined). Every path below is under `engine/fes-sim/` unless it starts with another folder. Line numbers were read at the base.

**Marks:** **[Planner]** is a choice of this plan where the spec is silent; the user may correct it. **[For the user]** needs the user's yes before it is built.

## Global Constraints

- Built after M2 and before C1 (spec T1). It does not rewrite the margin code of lane A: `Run::credit`, `lend`, `take`, `write_off` and `add_debt` in `src/agents/asset_markets.rs` change only in what Task 2 names.
- Values marked [Draft] stay drafts: `market.idle_weight_permille` 400, `fund.short_permille` 50. No balancing here (spec section 7).
- No coin is created or destroyed. Every new path moves coins with `stats::transfer` and is followed in its test by `common::assert_conserved`.
- Saves: a changed section gets a new version and refuses older ones through `Component::reads_version`, as `PrivateBanks` does (`src/agents/private_banks/mod.rs:90`). No converter.
- A refused command gives a `RejectCode` and the English text; new codes go before `Other` (`src/commands/reject.rs`).
- A new test file needs its `mod` line in `tests/main.rs`.
- Gates and long tests follow `2026-12-14-plan4-execution.md` sections 1 and 2. A test over 10 minutes alone waits for the join. Long runs, benches, joins and pushes need the user's yes each time.
- The builder is chosen at dispatch (Codex, or Claude on Opus or cheaper); the other side reviews (execution plan section 12). One commit for the package, with working commits inside it allowed; report in `.superpowers/sdd/stock-market/package-report.md`.
- Decision number reserved: **DEC-152** **[Planner]** (DEC-151 is the latest in `Docs/GDD/03_Decisions.md`; no DEC-152 exists at the base).

## Review Focus

Inputs the spec implies and its section 7 does not test. Each has its test in the task named.

1. A nation whose capital has no bank branch: it has no unified exchange, the commands refuse there and the view names none (M3). Task 3.
2. The far continent's international reserve holds too few coins: the purchase is refused whole and no coin is left in the home reserve (M4). Task 3.
3. A save made in the input window, after a short sale and before the week's systems: the week's short flow is in the save, so the reloaded week reprices the same (P1, S4). Task 4.
4. A fund with open shorts: a unit's value counts what buying them back costs, and a fund that cannot keep its margin buys back from its own coins and never borrows (S3, K1). Task 6.
5. A share count that changes (bonus issue, consolidation, write-off) while both the player and a fund are short of the same share: each row changes by the same ratio (4a K7, K9a). Task 6.

---

## K1 audit: every loan and margin path of 4a

Read against K1 ("credit on an asset is paid only from the lender's own capital or from money given up for a fixed term, never from demand deposits") and against U6 and K2 ("the state lends nothing on assets"). "Asset" is read as the spec uses it: shares, venture shares and land **[Planner]**. Every `TransferKind::Loan` in `src/` was read. On 2026-12-22, at the user's word, the findings were checked against the two reports; the result is under the changes below, and it added lines 14 and 15.

| # | Path | Where | Paid from | Verdict |
|---|---|---|---|---|
| 1 | Households' margin credit on shares | `agents/asset_markets.rs` `credit` → `lend` | `Account::Group(bank)`, the bank's cash above its liquidity floor; `lendable(.., None)` gives no term bucket (`term.rs:353`) | passes |
| 2 | Households' margin credit on land | same, a node's book | same | passes |
| 3 | Margin credit on the continental venture exchange | same; the lender is the exchange's nation, the borrowers are its households, the collateral is every venture of the continent | bank capital | passes K1. Borrower and collateral do not match; it ends in Task 2, where a venture's household shares join the book of its port's nation (M1) |
| 4 | Margin interest not paid, added to the debt | `asset_markets.rs:380` | no coin moves | passes |
| 5 | The player's loan from a private bank; the collateral pool counts shares, land and venture shares | `commands/bank.rs` `TakeLoan` → `lender::pay_out_loan` | time deposits that mature after the last instalment, then capital | passes |
| 6 | **The player's loan from the national bank (policy loan), same collateral pool** | same, national lender; limit from `balance_sheet::credit_limit` | `Account::BankReserve`, the state's wallet | **fails U6 and K2**: the state lends against shares and land. Change A |
| 7 | NPC facility and merchant loans | `agents/bank_npc.rs` `lend` | time deposits, then capital; national: the wallet's excess | passes: the collateral is the facility's value or cargo, no share and no land |
| 8 | **Forced buy-back of a short sale** | `agents/shorts.rs:175` `buy_back` | `Account::BankReserve(nation)`; booked as a loan of the national lender | **fails U6, K2 and S2**. Change B |
| 9 | **A dividend or a residual owed on shares sold short, when the deposit is short (4a K7, K9a)** | `agents/share_capital/companies.rs:168` `pay_for_short` | `Account::BankReserve(nation)` | **fails**, as 8. Change B |
| 10 | Bill advances | `agents/credit/secured.rs` `draw_bill` | a private bank's cash above its floor, or a guild's own cash; goods are pledged | passes |
| 11 | Bill guarantees | `private_banks/guarantee.rs` | capital moved into `BankGuarantee` | passes; no credit is paid |
| 12 | The margin of a short sale and its proceeds | `commands/securities.rs` `SellShort` | the player's deposit in `NationalCustody`, held in full | passes; a deposit, not credit |
| 13 | Customer accounts (`BankVault`, `NationalCustody`, `BankFund`, `BankGuarantee`, `PostalTransit`) | every `TransferKind::Loan` site | none pays a loan | passes; pinned by a new assertion (Task 8) |
| 14 | **Recapitalisation of a postal bank under its capital floor (4a B2, N8)** | `private_banks/shares.rs:414` `sell_to_treasury`, called only through `resolution.rs` | `Account::BankReserve(nation)` buys half of the new shares | no loan, but **fails K3 and D1**: the state puts coin into a lender that lost its capital, margin losses after a burst included. Change C |
| 15 | The postal bank, "about half national in character" with the treasury holding half of its shares (4a 5.2), gives margin credit and loans against shares and land as the trade bank does | `asset_markets.rs:407`, `lender::pay_out_loan` | the postal bank's capital | passes K1. Against U6 it is open: half of the capital at risk is the treasury's. Change D |

**Change A [Planner, from the reports; amends 4a 5.1].** The national bank's limit for a loan to the player leaves out shares, land and venture shares: it is `loan_to_value` of the collateral without `balance_sheet::asset_value`, less what the player already owes national lenders. Private banks keep the full pool (U6, K4). The weekly margin call (DEC-130) stays on the whole pool. This changes 4a section 5.1 ("collateral rules are those of today's loans") for the national bank only. It is built unless the user says no; then Task 5 Step 4 and its test are dropped and line 6 stays as it is.

**Change B [Planner, follows S2].** What a short seller's deposit lacks is lent by a private bank of the nation that holds the margin, from its capital alone: the cheaper of the two with the coins (`lender::cheapest`); if neither has all of it, the one with more lends what it can and the buy-back covers fewer shares, as it does today when the wallet is short. The loan goes on the player's row at that bank.

**Change C [Planner, from K3 and the reports; amends 4a N8].** The treasury buys no new shares of a bank: `issue_shares` drops `sell_to_treasury`, and the funds take the whole issue as far as their coins go, as they do for a trade bank (4a P3b). A bank's paid issue happens only under B2 (4a O7), so every such purchase is coin of the state put into a bank under its floor. The treasury keeps the shares it has; its part shrinks, or is cancelled with everyone's when the capital is gone (4a O9). It is built unless the user says no.

**Change D [For the user].** Whether the postal bank may lend on assets at all. 4a 5.2 **[User]** makes it about half national, so half of what it risks in margin credit is the state's. Two readings. **D0**, this plan's default: U6 speaks of the state's own wallet; the treasury is a shareholder that bears its loss like any other and, after Change C, adds no coin; nothing more changes. **D1**: the postal bank is treated as the national bank is: no margin credit (its room in `Run::credit` is 0) and no shares, land or venture shares in its loan limit (`credit_limit_at`). D1 leaves one margin lender a nation and adds one gate to lane A's margin code.

No other path fails.

### Checked against the two reports (2026-12-22)

R1 is `reports/프리드먼 통화주의 정책 정리.md`, R2 is `reports/통화주의 계보 학자별 연구.md`.

| Finding | What the reports say | Result |
|---|---|---|
| 6: policy loan on shares and land | The state is not the source of lending. R1 takes the 1933 form over the IMF form because in the second the state becomes the last source of loans, which collides with the fixed minting rule. No state guarantee of land and housing loans: it lowers quality and costs the treasury (R2 rule table, Meltzer 2009). Friedman lists mortgage subsidies and guarantees among what he opposes (R1). | Confirmed. Change A limits the state's own lending and is no selective control: private lenders keep every kind of collateral and their own terms, as R2 requires (nobody in the line forbids credit by the kind of collateral). |
| 8, 9: the short seller's loan from the wallet | The short seller borrows no coin, no bank money is lent, and his loss ends in the coin he tied up (R1 question b, R2 question c). | Confirmed. The reports' own form has no loan at all; they wrote it while asset credit was to end. S2, approved after them, keeps a loan and makes it private; a loan from the lender's capital is the form both wings allow (R2 table, credit funded by equity). Change B stands. |
| 14: the treasury recapitalises the postal bank | No capital for a firm that should close (Schwartz 2008, R2 question d); an insolvent lender's loss is its shareholders'; whatever last-resort lending exists keeps the loss of a lender's equity strictly out (R2). | New finding. Change C. |
| 15: the half-national postal bank lends on assets | Simons wants "least occasion for government control over the lending function" (R2). The reports say nothing of a lender partly owned by the state. | Open. Change D, for the user. |
| 1, 2, 5: private credit on shares and land from capital or fixed-term money | Plans B and C of R2 question a: the loss falls on the lender's shareholders and the stock of money does not move. | Pass confirmed. |
| 7, and policy loans as such | Friedman 1948 ends rediscounting; the state does not choose which lending is good (the design's own summary of the line). | Outside this package: policy loans are 4a 5.1 **[User]**. Noted for the user, nothing changed. |

Two limits the check found. Coin is not marked, so a policy loan on goods can still pay for shares: Change A ends the state's lending *against* assets, not every path of state coin *to* them (R2: a closed channel moves the demand to another, Brunner 1969). And the Bagehot rule of R2 lends on marketable collateral, which shares are; that is a published rule for a scramble for coin, which full reserve leaves almost no room for, and a standing policy loan is not that.

---

## File map

| File | Change | Task |
|---|---|---|
| `fes-data/src/config/{fields,defaults,asset_markets,parity}.rs`, `data/free/config.csv`, `data/fullscale/config.csv` | key deleted, key added | 1 |
| `src/agents/securities.rs` | `AssetMarkets` layout and version 4; `ShortLicences` version 2; `ShortTable` version 3 | 2, 4, 6 |
| `src/agents/asset_markets.rs` | markets and books; value, idle, reprice, publish, burst | 2, 4 |
| `src/agents/asset_prices.rs`, `src/agents/private_banks/shares.rs`, `src/agents/private_banks/lender.rs`, `src/agents/mod.rs`, `src/agents/finance_system.rs`, `src/agents/start/history/effects.rs`, `examples/finance_report.rs`, `src/testing/components.rs` | readers of the premium and the debt | 2 |
| `src/agents/trade_place.rs` (new) | where a share may be traded; payment across continents | 3 |
| `src/commands/securities.rs`, `src/commands/private_bank.rs` (bank shares only), `src/commands/reject.rs` | place checks, licence command | 3, 4 |
| `src/commands/player_command.rs` and the command samples and schema | `BuyShortLicence` field | 4 |
| `src/agents/shorts.rs`, `src/agents/share_capital/{companies,write_off}.rs`, `src/agents/production/upkeep.rs`, `src/agents/ventures.rs` | short lender; rows by seller | 4, 5, 6 |
| `src/agents/balance_sheet.rs`, `src/commands/bank.rs`, `src/views/private_banks.rs` | Change A | 5 |
| `src/agents/private_banks/shares.rs` (`issue_shares`), `tests/private_banks_ownership.rs` | Change C | 5 |
| `src/agents/private_banks/fund.rs` | fund short sales | 6 |
| `src/views.rs`, `src/views/private_banks.rs`, `tests/web_fixtures.rs`, `web/src/sim/types.ts` | views and bridge | 7 |
| `tests/stock_market.rs` (new), `tests/main.rs`, `tests/common/banks.rs`, `tests/private_banks_long.rs`, and the tests of `systems_securities`, `private_banks_margin`, `player_commands_b`, `share_capital`, `private_banks_term`, `reject_reasons`, `serde_roundtrip`, `build`, `agents_society`, `world_module`, `old_save` | new and rewritten tests | all |
| `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md` | DEC-152 and the amended decisions | 8 |

### Shared files of execution-plan section 6

This package writes these. It does not run beside a package that writes the same one; where one already does, the change goes to that lane's integrator as a patch.

- **Integrator's files:** `commands/player_command.rs`, `private_banks/lender.rs`, `views.rs`, the config field and default files, both `config.csv`, `web/src/sim/types.ts`.
- **Files both lanes change:** `agents/mod.rs`, `tests/web_fixtures.rs` with its samples, `tests/serde_roundtrip.rs`, `tests/common/` (`banks.rs`), `agents/ventures.rs`.
- **Byte-pinned tests:** `tests/build.rs`, the section pins of `tests/agents_society.rs` and `tests/world_module.rs`.
- Not written: `event_record.rs`, `stats/journal.rs`, `agents/seeding.rs`, `agents/module.rs`, `views/publications.rs`, `private_banks/system.rs`, `commands/mod.rs`, `commands/trade.rs`.

Against the packages of execution-plan section 12: **aid Task 2** and **seasons stage 1** both write config, and section 12 lists them as running beside this package. So Task 1 is committed first and joined into `claude/plan4a-impl` before either of them writes config; if one has started, Task 1's two lines go to it as a patch. Seasons stage 1 changes the production job; this package changes only `production/upkeep.rs` (the dividend loop), and the lead session checks the two do not meet before dispatch. Lane C starts after this package and shares nothing while it runs.

---

### Task 0: Seams

**Files:** none changed.

- [ ] **Step 1:** At the base, check each "Where" of the K1 audit and each line number of this plan. List what moved in the report.
- [ ] **Step 2:** Run `cargo nextest run --workspace --all-features -E 'test(/^(systems_securities|private_banks_margin|share_capital|player_commands_b)::/)'` and record the result as the package's baseline.

**Acceptance:** the report has the list and the baseline's result line.

### Task 1: Config

**Files:**
- Modify: `fes-data/src/config/fields.rs:293`, `defaults.rs:360`, `asset_markets.rs:72`, `parity.rs:580`, `data/free/config.csv`, `data/fullscale/config.csv`
- Modify: `src/agents/asset_markets.rs` `idle_weight` (one arm)

**Interfaces:**
- Produces: `SimulationConfig::fund_short_permille: i32` (key `fund.short_permille`, default 50, valid 0..=1000). `market_venture_idle_weight` and its key are gone.

- [ ] **Step 1:** Failing tests in `fes-data`: `fund_short_permille_defaults_to_50`; `fund_short_permille_out_of_range_is_refused` (1001 and -1 give the config error); `venture_idle_weight_key_is_unknown` (a `config.csv` with `market.venture_idle_weight_permille` is treated as the reader treats any unknown key).
- [ ] **Step 2:** Add the field, default, reader and bound; delete the old field, default, reader, parity row and both CSV rows. In `idle_weight` the venture arm returns `market_idle_weight` until Task 2 removes the arm.
- [ ] **Step 3:** `cargo nextest run -p fes-data`: no failure beyond the known list of `Docs/superpowers/testing.md`.

**Acceptance:** Step 3, and `cargo build -p fes-sim --all-features` passes.

### Task 2: One stock market per continent

**Files:**
- Modify: `src/agents/securities.rs:147-324`, `src/agents/asset_markets.rs`, `src/agents/asset_prices.rs:76-100,252-272`, `src/agents/private_banks/shares.rs:223,257`, `src/agents/private_banks/lender.rs:264-271`, `src/agents/mod.rs:204-206`, `src/agents/finance_system.rs:282`, `src/agents/start/history/effects.rs:107`, `examples/finance_report.rs:130-137`, `src/testing/components.rs`
- Test: `tests/stock_market.rs` (new), `tests/private_banks_margin.rs`, `tests/systems_securities.rs`, `tests/serde_roundtrip.rs`

**Interfaces — produces** (`impl AssetMarkets`):

```rust
// Markets run continents (stock), then nodes (property).
// Margin books run nations (the shares their households hold), then nodes (land).
pub fn count(&self) -> usize;                          // continent_count + node_count
pub fn books(&self) -> usize;                          // nation_count + node_count
pub fn stock(&self, continent: i32) -> usize;          // = continent
pub fn property(&self, nodes: &NodeTable, node: usize) -> usize; // continent_count + households(node)
pub fn is_stock(&self, m: usize) -> bool;
pub fn nation_book(&self, nation: i32) -> usize;       // = nation
pub fn land_book(&self, nodes: &NodeTable, node: usize) -> usize; // nation_count + households(node)
pub fn market_of_book(&self, book: usize, nodes: &NodeTable, banks: &NodeBanks) -> usize;
pub fn market_debt(&self, m: usize, nodes: &NodeTable, banks: &NodeBanks) -> i64; // M2
pub fn stock_premium(&self, continent: i32) -> Fx;     // ONE for a negative continent
```

Columns per market: `premium`, `expectation`, `quarter_premium`, `debt_history` (times `HISTORY`), `phase`, `bursts`, `published_premium`, `published_leverage`, `published_credit_growth`, `published_short_interest` (new), `idle`. Per stock market: `short_flow` (new, filled in Task 4). Per book: `debt`, `debt_by_bank`. Per nation, as today: `written_off`, `burst_nation`.

Removed: `venture`, `is_venture`, `venture_premium`, `venture_lender`, `exchange_node`, `nation_borrows` (a book under `nation_count` is a nation's), `AssetMarketKind::Venture` (the value 2 is not used again). `MarketHeated.node` and `MarketBurst.node` of a stock market are the continent's node, `nodes.level_start(WorldLevel::Continent) + continent` **[Planner]**.

**What the system does differently** (everything else in `asset_markets.rs` stays):

- `fundamentals`: per book, the collateral as today, and a venture's household shares go to the book of its port's nation (M1). New per market: the market's value (M2). For a stock market it is the sum, over the continent, of shares outstanding times the fundamental of every listed facility (the test of `exchange_check`: NPC-owned, in a group, level above 0, not state-owned, in a nation), every venture, and both private banks of every nation. For a property market it is its book's collateral, so land behaves as today.
- `week`: `credit` runs per book and its result is added to the book's market; then each market is repriced once with that sum. `credit` reads `premium`, `phase` and `expectation` at `market_of_book`; nothing else in it changes.
- `reprice`: the credit term divides by the market's value. One idle weight for stock (`market_idle_weight`).
- `idle_money`: a stock market's idle money is the sum over the nodes of its nations (M2).
- `publish`: leverage is `market_debt` over the premium times the market's value.
- `burst` of a stock market: `burst_nation` is set for every nation of the continent, without the debt-share test, as a stock burst is unconditional today (P5) **[Planner]**. Land is unchanged.
- `groups_trade` reads `stock_premium` of the facility's continent (M6).
- `share_price`, `venture_price` and the bank share price (`shares.rs:257`) read `stock_premium` of the share's continent (U2).

Save: `Component::version` 4, `reads_version(v) == (v == 4)`; write and read follow the new layout, with no "continents == 0" branch.

- [ ] **Step 1: Failing tests** in `tests/stock_market.rs`:
  - `one_premium_prices_facility_venture_and_bank_shares`: set `premium[stock(c)]` to 2.0; a facility share, a venture share and a bank share of continent `c` each cost twice their fundamental; a share of another continent does not change.
  - `market_value_counts_every_share_on_the_continent`: the value of `stock(c)` equals the hand sum over its listed facilities, ventures and banks.
  - `margin_debt_of_the_market_is_the_sum_of_its_nations`: with debts 100 and 250 on two nation books of one continent, `market_debt(stock(c))` is 350 and `published_leverage` at the quarter is 350 over the premium times the value.
  - `two_nations_of_a_continent_move_together`: margin credit drawn in one nation alone moves the share prices of both by the same ratio in that week.
  - `stock_burst_stops_credit_in_every_nation_of_the_continent`: at premium 2.5 (`market.burst_permille`) the market bursts; the next quarter every nation of the continent has `CREDIT_CRUNCH` and no nation of another continent has it from this.
  - `venture_shares_are_collateral_of_the_port_nation`: the book of the port's nation holds the venture's household shares times its fundamental; no other book does.
  - `older_market_section_is_refused`: a save whose `agents.asset_markets` is version 3 does not load.
  - `coins_hold_through_a_margin_quarter`: 13 weeks with margin credit on, `common::assert_conserved` every week.
- [ ] **Step 2:** Run them: they fail to compile or fail.
- [ ] **Step 3:** Change `AssetMarkets`, its save and its accessors. Fix every reader the compiler names; the known ones are in **Files**.
- [ ] **Step 4:** Change the system as listed.
- [ ] **Step 5:** Rewrite the cases of `tests/private_banks_margin.rs` and `tests/systems_securities.rs` that index a market by nation or use the venture market; keep what each case proves. `margin_draw_never_uses_term_money` must still pass unchanged in meaning.
- [ ] **Step 6:** Run the tests of Step 1, then `-E 'test(/^(stock_market|private_banks_margin|systems_securities|serde_roundtrip)::/)'`.

**Acceptance:** Step 6 passes, and `git diff` of `credit`, `lend`, `take`, `write_off`, `add_debt` shows only the three reads at `market_of_book` and the test for a nation's book.

**Bench.** This task adds work to every turn: the fundamental of every listed facility each week, where today only held shares are priced. The lead session puts the bench question to the user at dispatch (agent rule 16).

### Task 3: Trade places

**Files:**
- Create: `src/agents/trade_place.rs` (and its `mod` line in `src/agents/mod.rs`)
- Modify: `src/commands/securities.rs:58-98` and the six commands that use those checks, `src/commands/private_bank.rs:289-380` (bank share pair only), `src/commands/reject.rs`
- Test: `tests/stock_market.rs`, `tests/player_commands_b.rs`, `tests/reject_reasons.rs`

**Interfaces — produces:**

```rust
pub enum TradePlace { Local, Unified { home: i32, far: i32 } }   // continents

/// The node of `nation`'s unified exchange: its capital, if that has a bank branch; else -1 (M3).
pub fn unified_exchange(nodes: &NodeTable, banks: &NodeBanks, nation: i32) -> i32;

/// Where the player stands, for a share of `continent` (U4, U5).
pub fn trade_place(ctx: &SimContext, continent: i32) -> Result<TradePlace, CommandResult>;

/// What `amount` of `far` coin costs in `home` coin: converted at the week's rate, plus
/// `exchange_fee`, as `VentureSystem::outfit_cost` (M4).
pub fn cost_across(world: &WorldState, config: &SimulationConfig, amount: i64, far: i32, home: i32) -> i64;

/// Pays `payee` `amount` of `far` coin from the player's `home` coins through the international
/// banks, with `journal.link_foreign`. False, and nothing moved, when the player's coins or
/// `international_reserve[far]` are short.
pub fn pay_across(world: &mut WorldState, config: &SimulationConfig, (home, far): (i32, i32),
                  payee: Account, amount: i64, kind: TransferKind) -> bool;
```

Rules:

- `Local`: the player is not travelling, stands on the share's continent, and `NodeBanks::is_branch` holds there. A branch is a node from city level up; a village has none (DEC-040, 4a N2). The spec's test case says "a village branch"; this plan reads it as the smallest branch of another nation **[Planner]**.
- `Unified`: the player stands at `unified_exchange` of the nation there and the share is of another continent. Shares of the own continent trade there as `Local`.
- Refusals: on the share's continent without a branch, `RejectCode::TradeOnContinent` = `"trade_on_continent"`, text "Shares of this continent trade at a bank on the continent."; for another continent away from a unified exchange, `RejectCode::UnifiedExchangeOnly` = `"unified_exchange_only"`, text "Shares of another continent trade at a unified exchange." These replace "trade at its nation's bank" and "trade at the continent's exchange".
- A purchase at `Local` pays as today. At `Unified` it pays by `pay_across`: the seller (the facility's group, or the households of the venture's or the bank's nation) receives the share's coin.
- A sale at `Unified` pays the proceeds in the share's coin to the player's account in the share's nation by `deposits::pay_player` (M4, 4a D4); no exchange happens.
- The bank share pair (`private_bank.rs`) uses `trade_place` instead of "a branch of that bank". The other commands of that file keep `purse_at_branch`.
- `TakeUpRight` has no place check today and gets none.

- [ ] **Step 1: Failing tests** in `tests/stock_market.rs`:
  - `branch_of_another_nation_sells_own_continent_shares`: the player at a city branch of nation B buys 3 shares of a facility of nation A of the same continent; the cost leaves `Account::Player(continent)`; `assert_conserved`.
  - `village_has_no_trade`: the same purchase at a village is refused with `trade_on_continent`.
  - `far_share_is_refused_at_a_plain_branch`: a share of another continent at that city branch is refused with `unified_exchange_only`.
  - `far_share_is_bought_at_a_unified_exchange`: at the capital of nation B the same purchase passes; the player's home coins fall by `cost_across`; `InternationalReserve(home)` rises by it; `InternationalReserve(far)` falls by the price; the facility's group receives the price in the far coin; the journal links the two legs; `assert_conserved`.
  - `far_purchase_is_refused_when_the_far_reserve_is_short`: with `international_reserve[far]` under the price the command is refused and both reserves and the player's coins are as before (Review Focus 2).
  - `far_sale_pays_into_the_deposit_of_the_shares_nation`: a sale at the unified exchange raises the player's account in the share's nation by the proceeds, in that coin.
  - `nation_without_a_capital_branch_has_no_unified_exchange`: `unified_exchange` is -1 and the far purchase at its capital is refused (Review Focus 1).
  - `bank_and_venture_shares_trade_at_any_branch_of_the_continent`: both buy and sell at a branch of another nation of the continent.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** Write `trade_place.rs`; add the two codes with their `as_str`.
- [ ] **Step 4:** Replace `exchange_check`'s and `continental_check`'s place tests and the bank share pair's with `trade_place`; pay by the place. The other tests of those checks (unknown facility, no shares for sale, state-owned) stay.
- [ ] **Step 5:** Update `tests/player_commands_b.rs` and `tests/reject_reasons.rs` for the new places and texts.
- [ ] **Step 6:** `-E 'test(/^(stock_market|player_commands_b|reject_reasons|private_banks_ownership)::/)'`.

**Acceptance:** Step 6 passes.

### Task 4: The licence and the brake

**Files:**
- Modify: `src/agents/securities.rs:98-145` (`ShortLicences`), `src/commands/securities.rs:32-56,303-396`, `src/commands/player_command.rs` with its sample and schema, `src/agents/shorts.rs:99-110,135-190`, `src/agents/asset_markets.rs` (`week`, `publish`)
- Test: `tests/stock_market.rs`, `tests/systems_securities.rs`, `tests/serde_roundtrip.rs`

**Interfaces:**
- Consumes: `AssetMarkets::stock`, `short_flow`, `trade_place` (Tasks 2, 3).
- Produces: `ShortLicences { first_trade, licensed }` per continent, `called_turn` per nation, version 2, older refused. `BuyShortLicence { continent: i32 }` (the field `kind` is gone). `short_market(world, r, venture, asset) -> i32` returns the share's continent. `short_bank` of a venture is the nation of its port **[Planner]**: the margin of every short is in the custody of the share's nation, where its dividends are paid (M4). `AssetMarkets::record_short(&mut self, continent: i32, value: i64)`: negative for shares sold short, positive for shares bought back.

Rules:

- The licence is bought where a share of that continent can be traded (`trade_place` is `Ok`). It needs `short.licence_weeks` (52) since `first_trade[continent]`, and a free deposit of `short.licence_deposit` at the custody of one nation of that continent (S1). The fee goes where it goes today.
- `SellShort`, `CoverShort` and the forced buy-back call `record_short` with the coins of the trade. In `week`, a stock market is repriced with `net margin credit + short_flow`, and `short_flow` is then set to 0 (P1, S4). A position closed by a write-off (4a K9a) records nothing.
- `publish` writes `published_short_interest`: the cost of buying back every open short of the continent over the premium times the market's value (P4).

- [ ] **Step 1: Failing tests:**
  - `licence_is_per_continent`: a licence for continent 0 lets the player short a share of any nation of continent 0 and refuses a share of continent 1 with "Short selling needs this exchange's licence."
  - `licence_for_a_far_continent_is_bought_at_a_unified_exchange`.
  - `short_sale_lowers_the_premium`: two worlds from one save; in one the player sells short for a value `v` in the input window; after one step its `premium[stock(c)]` is lower than the other's by `market_credit_weight * v / market value`, within one raw unit and before the weekly cap.
  - `covering_raises_it_back`: the same with a buy-back, upward.
  - `save_in_the_input_window_keeps_the_weeks_short_flow`: save after the short sale, load, step; the premium equals the unsaved world's (Review Focus 3).
  - `short_interest_is_published_each_quarter`.
  - `coins_hold_through_a_short_and_its_forced_buy_back`.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `ShortLicences` per continent with its save; the command and its conversions both ways, sample and web schema.
- [ ] **Step 4:** `record_short` and its three callers; the reprice term; the published figure.
- [ ] **Step 5:** `-E 'test(/^(stock_market|systems_securities|serde_roundtrip|player_commands_b|input_store|preview_equals_applied)::/)'`, and the web gate (`npm run lint`, `npm run typecheck`, `npm test` in `web/`).

**Acceptance:** Step 5 passes.

### Task 5: Asset credit is private (K1 changes)

**Files:**
- Modify: `src/agents/shorts.rs:135-190,321-358`, `src/agents/share_capital/companies.rs:147-174`, `src/agents/balance_sheet.rs`, `src/commands/bank.rs:247-275`, `src/views/private_banks.rs:204` (`loan_room`), `src/agents/private_banks/shares.rs:392-435` (`issue_shares`, `sell_to_treasury`)
- Test: `tests/stock_market.rs`, `tests/systems_securities.rs`, `tests/share_capital.rs`, `tests/bank_commands.rs`, `tests/private_banks_ownership.rs:448`

**Interfaces — produces:**

```rust
/// The private bank of `nation` that lends a short seller `amount` from its capital: the cheaper
/// with the coins, else the one with more, with what it has (Change B). None when both have 0.
pub(crate) fn short_lender(world: &WorldState, r: Refs, nation: i32, amount: i64) -> Option<(LenderId, i64)>;

/// `collateral_value` without shares, land and venture shares (Change A).
pub fn collateral_without_assets(world: &WorldState, r: Refs, continent: i32) -> i64;

/// How much more the player may borrow from `lender`: the full pool for a private bank, the pool
/// without assets less the debt to national lenders for a national bank.
pub fn credit_limit_at(world: &WorldState, r: Refs, continent: i32, lender: LenderId) -> i64;
```

- [ ] **Step 1: Failing tests:**
  - `forced_buy_back_is_lent_by_a_private_bank`: a short whose deposit lacks 400 is bought back; `Account::BankReserve(nation)` does not change; one private bank's group cash falls by 400; the player's `LoanTable` row names that bank and its `capital_part` is the balance; `assert_conserved`; `assert_full_reserve`.
  - `buy_back_covers_fewer_shares_when_no_bank_has_the_coins`: with both banks at their liquidity floor only what the deposit and the player's coins pay is covered, and no loan row is made.
  - `dividend_on_a_short_is_lent_privately`: the same for `pay_for_short`.
  - (Change A) `national_bank_lends_nothing_on_shares_or_land`: a player with a company whose only collateral is shares worth 10,000 is refused a national loan of 1 with "Not enough collateral." and is offered a private loan up to `loan_to_value` of 10,000; with goods worth 10,000 as well the national limit is `loan_to_value` of the goods alone.
  - (Change C) `treasury_buys_no_shares_of_a_recapitalised_postal_bank`, in place of `postal_recapitalisation_is_paid_half_by_the_wallet`: a postal bank under its floor for `bank.resolution_weeks` is recapitalised; `Account::BankReserve(nation)` does not change; the funds hold the new shares as far as their coins went; the treasury's count is what it was, or 0 after a write-off; `assert_conserved`.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `short_lender`; `buy_back` and `pay_for_short` draw from it, by `transfer(.., TransferKind::Loan)` out of `lender.capital_account()`, and `lend_to_player` takes the `LenderId`. `available` in `buy_back` counts the private banks' `lendable_bill_coins` in place of the wallet.
- [ ] **Step 4 (Change A):** `collateral_without_assets`, `credit_limit_at`; `TakeLoan::validate` and `loan_room` use `credit_limit_at`.
- [ ] **Step 5 (Change C):** delete `sell_to_treasury` and its call in `issue_shares`; the funds take `rest`.
- [ ] **Step 6 [For the user], only if D1 is chosen:** the postal bank's room in `Run::credit` is 0 and `credit_limit_at` treats it as a national lender; test `postal_bank_lends_nothing_on_assets`.
- [ ] **Step 7:** `-E 'test(/^(stock_market|systems_securities|share_capital|bank_commands|private_banks_views|private_banks_lending|private_banks_ownership|private_banks_events)::/)'`.

**Acceptance:** Step 7 passes, `grep -n "BankReserve" src/agents/shorts.rs src/agents/share_capital/companies.rs` shows no loan paid from it, and `grep -rn "sell_to_treasury" src` finds nothing.

### Task 6: The funds sell short

**Files:**
- Modify: `src/agents/securities.rs:20-31` (`ShortTable`), `src/agents/shorts.rs`, `src/agents/private_banks/fund.rs`, `src/agents/share_capital/companies.rs:71,503,552,602,840`, `src/agents/share_capital/write_off.rs:31,82`, `src/agents/production/upkeep.rs:282-291`, `src/agents/ventures.rs:86-92`, `src/agents/asset_prices.rs:275-291`, `src/agents/bank_statistics_tests.rs:205-209`, `src/views.rs:402`
- Test: `tests/stock_market.rs`, `tests/private_banks_fund.rs`, `tests/share_capital.rs`

**Interfaces:**
- Consumes: `fund_short_permille` (Task 1), `record_short` (Task 4), `AssetMarkets::phase` at `stock(continent)`.
- Produces: `ShortTable` version 3 with `seller: i32` (`PLAYER_HOLDER`, or `fund::fund_holder(bank)`); `find(seller, venture, asset)`, `held(seller, venture, asset)`, `add(seller, venture, asset, bank, count)`, `rows_of(venture, asset) -> Vec<usize>`. `fund::open_short_cost(world, r, fund) -> i64`. `fund::short_step(ctx)`, called from `fund::step` after the unit prices.

Rules, where S3 is silent **[Planner]**:

- A fund sells short facility shares of its own nation only. Venture and bank shares are left to the player: they have no lending group, and the rule can widen later.
- While `phase[stock(continent)]` is `HEATED`, each fund of the continent sells short, facility by facility in index order, as far as the lending room of `SellShort` allows (`lent_share_limit`, the shares not held outside), until the cost of buying back its open shorts reaches `fund_short_permille` of `fund_value`. The buyers are the nation's households, as for the player.
- The margin is in the fund's own coins: a short is opened only while the fund's coins with the proceeds are at least `short.open_permille` (150%) of the cost of its open shorts; in a week where they are under `short.call_permille` (130%), the fund buys back at once as far as its coins go, raising coins by `raise_coins` first. A fund has nobody to answer a call, so there are no call weeks, and **no loan is ever made to a fund**.
- When the market is no longer `HEATED` (calm again or burst), the fund buys every short back.
- The fund pays the yearly `short.fee_permille` weekly to the facility's group, and the dividend and the residual owed on shares it sold short (4a K7, K9a), from its coins.
- `fund_value` subtracts `open_short_cost`, so a unit's value does not count borrowed shares as gain.
- Every site that reads one short of a share reads all rows of it: the dividend loops, the regrouping, the write-off, `short_required`, the view. `pay_for_short` takes the seller; a fund pays from `Account::BankFund(bank)` through the fund's own coin helpers, never by writing its coin column directly.

- [ ] **Step 1: Failing tests:**
  - `heated_market_makes_funds_sell_short_to_their_limit`: with the premium at 1.5 (`market.heated_permille`) at a quarter's end and lending room for more, after the next weeks each fund's `open_short_cost` is within one share's price of 50/1000 of its value and not above it; `short_flow` was negative in the week of the sale.
  - `calm_market_opens_no_fund_short`.
  - `funds_cover_when_the_market_leaves_heated`: after the burst every fund row is gone and the fund's coins rose by the proceeds less the buy-back.
  - `fund_covers_without_a_loan`: with the share price doubled, the fund buys back from its coins; no `TransferKind::Loan` names `BankFund`; `funds_are_sound` (Review Focus 4).
  - `unit_value_counts_open_shorts`: opening a short leaves `unit_value` unchanged but for rounding.
  - `regrouping_changes_player_and_fund_shorts_alike`: a bonus issue multiplies both rows by `share.regroup_ratio` (Review Focus 5).
  - `write_off_closes_both_shorts`: both sellers pay the residual and both rows are closed.
  - `coins_hold_through_a_fund_short`.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `ShortTable` with `seller`, its save (version 3, older refused) and every caller.
- [ ] **Step 4:** `short_step`, the margin rule and `fund_value`.
- [ ] **Step 5:** `-E 'test(/^(stock_market|private_banks_fund|share_capital|systems_securities|serde_roundtrip)::/)'`.

**Acceptance:** Step 5 passes. The task is the largest of the package; if it cannot be reviewed as one, the builder splits it after Step 3 into the table change and the fund's rule.

### Task 7: Views and bridge

**Files:**
- Modify: `src/views.rs:204-266,561-600`, `src/views/private_banks.rs:73`, `tests/web_fixtures.rs:750-835`, `web/src/sim/types.ts:279`
- Test: `tests/stock_market.rs`, `tests/private_banks_views.rs`, `tests/web_fixtures.rs`

**Interfaces — produces** (screens are Codex's; this is what they read):

```rust
pub struct ListingView { /* as today */ pub continent: i32, pub nation: i32 }
/// The listed facilities of `continent`, empty where the player cannot trade them.
pub fn exchange_of(ctx: &SimContext, continent: i32) -> Vec<ListingView>;
pub fn exchange(ctx: &SimContext) -> Vec<ListingView>;   // the continent the player stands on

pub struct StockMarketView {
    pub continent: i32,
    pub premium: Fx, pub leverage: Fx, pub credit_growth: Fx, pub short_interest: Fx, // as published (P4)
    pub phase: u8,
    pub licensed: bool, pub first_trade: i32,
    /// Whether the player can trade its shares where they stand, and how: 0 no, 1 at this branch, 2 at this unified exchange.
    pub tradable: u8,
}
pub fn stock_markets(ctx: &SimContext) -> Vec<StockMarketView>;   // one per continent

/// Per nation: the node of its unified exchange, -1 for none.
pub fn unified_exchanges(ctx: &SimContext) -> Vec<i32>;

pub struct MarginTerms { pub credit_share_permille: i32, pub leverage_limit_permille: i32,
                         pub call_permille: i32, pub call_weeks: i32, pub loan_to_value_permille: i32 }
// BankView gains: pub margin_terms: MarginTerms   (K2: the bank's terms, not law)
```

`SharesView.shorts` lists the player's rows only. `HoldingView` gains `continent: i32`.

- [ ] **Step 1: Failing tests:** `listing_names_continent_and_nation`; `exchange_lists_the_whole_continent_at_any_branch`; `exchange_of_a_far_continent_is_empty_away_from_a_unified_exchange`; `stock_markets_gives_one_row_a_continent_with_the_published_figures`; `unified_exchanges_names_the_capital_or_none`; `bank_view_carries_its_margin_terms` (the five config values).
- [ ] **Step 2:** Write the views.
- [ ] **Step 3:** `web_fixtures.rs` writes `exchange.json` with the new fields and `stockMarkets.json`; `types.ts` gets the schemas.
- [ ] **Step 4:** `-E 'test(/^(stock_market|private_banks_views|web_fixtures|serde_roundtrip)::/)'`, and the web gate.

**Acceptance:** Step 4 passes.

### Task 8: The long assertion, the burst case, the gate and the documents

**Files:**
- Modify: `tests/common/banks.rs`, `tests/private_banks_long.rs`, `tests/stock_market.rs`, `tests/build.rs`, `tests/agents_society.rs`, `tests/world_module.rs`, `tests/old_save.rs`, `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`

**Interfaces — produces:**

```rust
/// K1, every week: no loan was paid this week from a customer account (`BankVault`,
/// `NationalCustody`, `BankFund`, `BankGuarantee`, `PostalTransit`); and for every private bank its
/// margin debt on all books plus the player's loan at it is no more than its book capital plus its
/// time deposits (idle and lent).
pub fn assert_asset_credit_is_private(sim: &Simulation, what: &str);
```

Demand deposits covered by coin is `assert_full_reserve`, which the long file already runs every turn.

- [ ] **Step 1:** Write `assert_asset_credit_is_private`; add it to `check` in `tests/private_banks_long.rs`. Show it fails once: a test-only world where a loan is paid from `BankVault` trips it.
- [ ] **Step 2: Failing test** `burst_wipes_a_bank_and_no_coin_is_lost` in `tests/stock_market.rs`: one bank holds margin debt above its capital; the market bursts and the call writes the debt off; its book capital is 0 or less; after `bank.resolution_weeks` it is recapitalised by 4a B2 with its shares cancelled; in every week `assert_conserved` and `assert_full_reserve` hold; the player's demand deposit at it can be withdrawn in full; `Account::BankReserve` paid the bank nothing (K3). The case runs once for a trade bank and once for a postal bank.
- [ ] **Step 3:** Make it pass. If it shows a rescue path, stop and report: that is a rule question, not a fix.
- [ ] **Step 4:** Update the byte pins this package changed (`TURN0_KEYS` if a key changed, the section pins) and list them in the report. Re-record the start saves and world hashes of turn 0 with `fes-golden record --fixtures fixtures --runs --until 0` if the tool takes it at turn 0; otherwise name `build_matches_turn0_world_hash` in the report as waiting for Task 9.
- [ ] **Step 5:** The package gate of execution-plan section 1, with `stock_market\w*` added to the module filter, without the long tests; then the web gate.
- [ ] **Step 6:** Documents: DEC-152 records U1-U9 and Changes A, B and C (and D as the user decides) as decided; DEC-129, 130, 131, 132, 133, 134 and 145 get the amendments of spec section 5, and DEC-145 those of 4a 5.1 and N8; `SYS_BANKING.md` and `02_Data_Formats.md` follow (three section versions, two config keys, the command field).
- [ ] **Step 7:** Commit by path; write the report with the gate's result lines.

**Acceptance:** Step 5's result lines are in the report with no failure beyond the known list, and `reserve_coins_and_shares_hold_for_a_quarter` passes with the new assertion.

### Task 9: At the join, with the user's yes

Not run by the package's builder on the user's PC.

- [ ] **Step 1 [For the user]:** The K1 check of spec section 7: `cargo nextest run --profile long --run-ignored only -E 'test(/^private_banks_long::/)'`, three seeds, 30 years, in the cloud on the pushed branch.
- [ ] **Step 2 [For the user]:** `money_long` on the same tree, since the base holds both lanes.
- [ ] **Step 3:** Run fixtures: `fes-golden record`, every file and reason listed. By execution-plan section 3 item 5 this is done at a milestone; it is done here only if the package is pushed before M3, and otherwise at M3.

**Acceptance:** the three seeds pass, or the failing week and assertion are reported.

---

## Tests of spec section 7: where each runs

| Spec check | Test | Runs |
|---|---|---|
| Conservation every week: stock, margin, short, cross-continent | `coins_hold_through_a_margin_quarter`, `coins_hold_through_a_short_and_its_forced_buy_back`, `coins_hold_through_a_fund_short`, `far_share_is_bought_at_a_unified_exchange` | local, each under 10 minutes |
| Trade places | the eight tests of Task 3 | local |
| K1, 30 years | `private_banks_long`, three seeds | **long: at the join, in the cloud, with the user's yes** (Task 9) |
| K1, short form | `reserve_coins_and_shares_hold_for_a_quarter` with the new assertion | local, in the default run |
| A burst wipes out a bank | `burst_wipes_a_bank_and_no_coin_is_lost` | local |
| A short sale lowers the premium; funds short when heated | `short_sale_lowers_the_premium`, `heated_market_makes_funds_sell_short_to_their_limit` | local |
| Draft values let the cases run | all of the above with 400 and 50 | local |

A test here that takes more than 10 minutes alone is listed in `[profile.long]` and left to the join (execution plan section 1). None is expected to: each scripted case runs a quarter or less.

## Planner's choices to check

1. A stock burst brings the credit crunch to every nation of the continent (P5 read with today's unconditional stock rule).
2. M2 is built as written: the market's value counts every share, not only what households hold. Leverage and the credit term are therefore smaller than today's for the same debt; the second burst trigger (leverage above 0.6) will be rare until the final balancing pass tunes it.
3. "Village branch" of spec section 7 is read as the smallest bank branch, a city's: villages have no branch.
4. A short's margin stays in national custody, in the share's nation; a venture's moves from the exchange's nation to its port's nation. So short selling still needs a company, as today.
5. Fund short sales: facility shares of the fund's own nation only; cover when the market leaves heated; margin inside the fund; no loan.
6. The licence's deposit is a free deposit in one nation of the continent.
7. `MarketHeated` and `MarketBurst` of a stock market name the continent's node.
8. Changes A and C are built as what the reports require; each amends an approved rule of 4a (5.1, N8).

## Not in this package

Screens (Codex, client plan). Balancing. An order book, NPC trade across continents, a capital demand that rises with asset prices, rules on near-moneys (spec section 8). A deposit for short margin at a private bank.

## Self-review

- Spec coverage: U1-U3 Task 2; U4, U5, M3, M4 Task 3; U6, U9, K1-K4 the audit and Task 5 (K2's display in Task 7); U7, S1, S2, S4 Tasks 4 and 5; S3 Task 6; U8, D1 no rule added, K3 by Change C in Task 5 and pinned in Task 8; M1, M2, M5, M6, P1-P5 Task 2 (P1's short term and P4's short interest in Task 4); section 6 Tasks 1, 2, 4, 6, 7, 8, 9; section 7 the table above.
- Names: `stock_premium(continent)`, `record_short`, `short_lender`, `credit_limit_at`, `fund_short_permille`, `seller` are used with one meaning throughout.

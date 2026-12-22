# Unified Stock Market Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Date: 2026-12-21. On 2026-12-22 the K1 audit was checked against the two reports, the user's decisions of that day were written in (Changes A to C, the private capital market, the tax on share income), and the whole plan was read again after them; later that day it was revised after a review by Antigravity (section "Review by Antigravity"). Status: **approved by the user on 2026-12-22** (in the planning session; the user told the lead session the same day to dispatch the build). Korean copy: `2026-12-21-unified-stock-market.ko.md`.

**Goal:** One stock market per continent, with its trade places, its short-selling licence, short sales by the public funds, asset credit that is private and creates no money, the player's choice of a dealing account and a yearly income tax on share income (the last two: user 2026-12-22).

**Architecture:** `AssetMarkets` is split into priced markets (continents, then nodes) and margin books (nations, then nodes). The margin code of lane A keeps working on a book and only reads its premium from the book's market. The player's share commands ask one function where a share may be traded; a purchase across continents is paid through the international banks as a venture pays today.

**Tech Stack:** Rust, the `fes-sim` and `fes-data` crates, `cargo nextest`; the web schema in `web/src/sim/types.ts`.

**Spec:** `Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md` (approved 2026-12-20). Its rules U1-U9, M1-M6, P1-P5, K1-K4, S1-S4 are fixed. This plan argues from it; a builder reads both.

**Base:** `claude/plan4a-impl` at `03e9d9ca` (lanes A and B joined). Every path below is under `engine/fes-sim/` unless it starts with another folder. Line numbers were read at the base.

**Marks:** **[Planner]** is a choice of this plan where the spec is silent; the user may correct it; on 2026-12-22 the user approved every one of them as written ("나머지 기획자 항목도 승인"). **[For the user]** needs the user's yes before it is built.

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

Read against K1 ("credit on an asset is paid only from the lender's own capital or from money given up for a fixed term, never from demand deposits") and against U6 and K2 ("the state lends nothing on assets"). "Asset" is read as the spec uses it: shares, venture shares and land **[Planner]**. Every `TransferKind::Loan` in `src/` was read. On 2026-12-22, at the user's word, the findings were checked against the two reports; the result is under the changes below. It added lines 14 and 15, which the user then settled.

| # | Path | Where | Paid from | Verdict |
|---|---|---|---|---|
| 1 | Households' margin credit on shares | `agents/asset_markets.rs` `credit` → `lend` | `Account::Group(bank)`, the bank's cash above its liquidity floor; `lendable(.., None)` gives no term bucket (`term.rs:353`) | passes |
| 2 | Households' margin credit on land | same, a node's book | same | passes |
| 3 | Margin credit on the continental venture exchange | same; the lender is the exchange's nation, the borrowers are its households, the collateral is every venture of the continent | bank capital | passes K1. Borrower and collateral do not match; it ends in Task 2, where a venture's household shares join the book of its port's nation (M1) |
| 4 | Margin interest not paid, added to the debt | `asset_markets.rs:380` | no coin moves | passes |
| 5 | The player's loan from a private bank; the collateral pool counts shares, land and venture shares | `commands/bank.rs` `TakeLoan` → `lender::pay_out_loan` | time deposits that mature after the last instalment, then capital | passes |
| 6 | **The national bank's policy loan to the player's company, same collateral pool** | same, national lender; limit from `balance_sheet::credit_limit` | `Account::BankReserve`, the state's wallet | **fails U6 and K2**: the state lends against shares and land, which are a person's holdings. Change A |
| 7 | NPC facility and merchant loans | `agents/bank_npc.rs` `lend` | time deposits, then capital; national: the wallet's excess | passes: the collateral is the facility's value or cargo, no share and no land |
| 8 | **Forced buy-back of a short sale** | `agents/shorts.rs:175` `buy_back` | `Account::BankReserve(nation)`; booked as a loan of the national lender | **fails U6, K2 and S2**. Change B |
| 9 | **A dividend or a residual owed on shares sold short, when the deposit is short (4a K7, K9a)** | `agents/share_capital/companies.rs:168` `pay_for_short` | `Account::BankReserve(nation)` | **fails**, as 8. Change B |
| 10 | Bill advances | `agents/credit/secured.rs` `draw_bill` | a private bank's cash above its floor, or a guild's own cash; goods are pledged | passes |
| 11 | Bill guarantees | `private_banks/guarantee.rs` | capital moved into `BankGuarantee` | passes; no credit is paid |
| 12 | The margin of a short sale and its proceeds | `commands/securities.rs` `SellShort` | the player's deposit in `NationalCustody`, held in full | K1 passes: a deposit, not credit. Moved to a private bank's demand vault all the same (the private capital market, user 2026-12-22) |
| 13 | Customer accounts (`BankVault`, `NationalCustody`, `BankFund`, `BankGuarantee`, `PostalTransit`) | every `TransferKind::Loan` site | none pays a loan | passes; pinned by a new assertion (Task 8) |
| 14 | **Recapitalisation of a postal bank under its capital floor (4a B2, N8)** | `private_banks/shares.rs:414` `sell_to_treasury`, called only through `resolution.rs` | `Account::BankReserve(nation)` buys half of the new shares | passes, by the user's word of 2026-12-22: the treasury takes up its half as a shareholder of a half-national enterprise; 4a N8 stays |
| 15 | The postal bank, "about half national in character" with the treasury holding half of its shares (4a 5.2), gives margin credit and loans against shares and land as the trade bank does | `asset_markets.rs:407`, `lender::pay_out_loan` | the postal bank's capital | passes K1, and passes U6 by the user's word of 2026-12-22 |

**Change A [User 2026-12-22: the national bank does not lend to individuals].** The national bank lends to the player's company and never to the player as a person (4a 5.1 **[User]**); the command already needs a company (`company_branch`, "The national bank serves only a company."). The collateral does not keep that line yet: the limit counts the shares, land and venture shares the player holds, which are a person's asset positions and not the company's business. So the national bank's limit leaves them out: it is `loan_to_value` of the collateral without `balance_sheet::asset_value`, less what the player already owes national lenders. Private banks lend to the player as a person or as a company (4a L1) and keep the full pool (U6, K4). The weekly margin call (DEC-130) stays on the whole pool. This narrows 4a section 5.1 ("collateral rules are those of today's loans") for the national bank only. The code keeps one balance sheet for the player and the company; this package draws the line at `asset_value` and splits nothing else, so deposits, facilities, goods, cart and ship stay counted **[User confirmed 2026-12-22]**.

**Change B [User approved 2026-12-22; follows S2].** What a short seller's deposit lacks is lent by the private bank that holds the margin, from its capital alone. When its capital does not reach, or it is below its capital floor (4a B1), it lends what it can and the buy-back covers fewer shares, as it does today when the wallet is short. The loan goes on the player's row at that bank. The form the user approved took the cheaper of the nation's two private banks; with the margin now at one private bank (the private capital market, below), that bank is the lender **[Planner]**.

**The postal bank [User 2026-12-22].** A half-national enterprise is not covered by "the state lends nothing on assets" (U6, K2) or by "no lender is rescued" (K3): it also serves as the state's channel of profit. So lines 14 and 15 pass. The postal bank lends on assets as the trade bank does, and the treasury takes up its half of a recapitalisation (4a N8, 5.2 unchanged). The state of U6, K2 and K3 is the treasury's own wallet and the national bank.

**The private capital market [User 2026-12-22].** Shares, funds, short selling and company bonds are the private capital market. The state may take part in it as any holder, issuer or buyer does (the treasury's half of the postal bank, a state bond), and it is not the market's keeper: there it issues no licence, holds no margin, takes no fee, lends nothing and sets no term. Its one take is the income tax on income from share trades (the tax, below). Checked against the code at the base:

- **Changed in Tasks 4 and 5.** A short seller's margin, proceeds and licence deposit are in `NationalCustody` today, and the licence fee goes to `Account::BankReserve` (`commands/securities.rs:350-371,439-464,525`); the forced buy-back, the fee for borrowed shares and the dividend on a short read national custody (`agents/shorts.rs:157-173,257`, `agents/share_capital/companies.rs:161`). All of it moves to a private bank's demand vault, which the player may use without a company (4a D2), and the fee goes to that bank. The bank that holds the margin is the lender of Change B.
- **No change needed.** A share trade pays no fee to the state, and no tax at the trade itself (the income tax is yearly, Task 6a). The fee for borrowed shares goes to the households or the group that lends them (`agents/shorts.rs:260-272`). A company bond is paid by its group, and the state appears only as the issuer of its own bonds (`agents/credit_system.rs:284-295`). The funds are the private banks'. The figures of margin and call are the lenders' practice (K2).
- **Changed in Task 5a (Change C).** With a company, the player's dividends, coupons and rent are paid into national custody without a choice (4a D4, `deposits::player_account_in`).

Task 8 writes the principle into DEC-152 and `SYS_BANKING.md`.

**Change C [User 2026-12-22: the player chooses their dealing bank].** 4a D4 sends the player's income in a nation to national custody as soon as they have a company. From this package the player chooses, per nation, among the national bank's custody, the demand vault of either private bank and the fund of either private bank (`SetMainBank`). The fund is the choice with a return and a risk: income lands in fund units, and in a burst a redemption is paid only as far as the fund's coins come (4a P4; user 2026-12-22, way 1b of the review of the run). The national bank stays for collective actors only (4a 5.1 **[User]**), so custody can be chosen only with a company. The choice decides where dividends, coupons and rent land; it moves no deposit that is already made.

**The tax on share income [User 2026-12-22].** The state's one take in the capital market is the income tax on income from share trades; what a state facility trades is exempt. This plan's reading **[Planner]**, built in Task 6a:

- Income is the realised gain: what a sale brings less the average cost of the shares sold, and for a short the proceeds of the sale less the cost of the buy-back. Losses offset gains of the same year and nation; a net loss is not carried over. Borrowing fees and interest are not deducted, as interest is not for a company (DEC-107). The dividends the player receives on shares are income too **[User 2026-12-22]**; a dividend the player pays on shares sold short lowers the year's income, as the mirror of one received.
- The new taxpayer is the player, on facility, venture and bank shares and on shorts, at `tax.household_permille`: shares are a person's holdings (user 2026-12-22). No new config key.
- It is collected with the year's income tax (`agents/income_tax.rs`), per nation of the share, and goes to the state alone (`Account::BankReserve(nation)`), not through `nobles::collect_tax`: the user's word is that the state collects it. It is paid from the player's dealing account in that nation and then from their coins of the continent, as far as they go, which is the households' rule. With a fund as the dealing account it is paid from the coins alone: fund units pay for nothing.
- Unchanged: NPC households pay the yearly income tax on what they receive, share sales and dividends included (`HouseholdCash::year_income`). A fund pays none itself; its gain reaches its unit holders. A group that lists or buys back shares of its own facility moves equity, not profit (DEC-107). The treasury is no taxpayer, and a state-owned facility has no shares to trade (`commands/securities.rs:68`, `agents/credit_system.rs:413`), so the exemption needs no code today; the test of Task 6a pins it.
- Not taxed here, and named: the gain on fund units, and coupons and rent, which are not share income.

No other path fails.

### Checked against the two reports (2026-12-22)

R1 is `reports/프리드먼 통화주의 정책 정리.md`, R2 is `reports/통화주의 계보 학자별 연구.md`.

| Finding | What the reports say | Result |
|---|---|---|
| 6: policy loan on shares and land | The state is not the source of lending. R1 takes the 1933 form over the IMF form because in the second the state becomes the last source of loans, which collides with the fixed minting rule. No state guarantee of land and housing loans: it lowers quality and costs the treasury (R2 rule table, Meltzer 2009). Friedman lists mortgage subsidies and guarantees among what he opposes (R1). | Confirmed. Change A limits the state's own lending and is no selective control: private lenders keep every kind of collateral and their own terms, as R2 requires (nobody in the line forbids credit by the kind of collateral). |
| 8, 9: the short seller's loan from the wallet | The short seller borrows no coin, no bank money is lent, and his loss ends in the coin he tied up (R1 question b, R2 question c). | Confirmed. The reports' own form has no loan at all; they wrote it while asset credit was to end. S2, approved after them, keeps a loan and makes it private; a loan from the lender's capital is the form both wings allow (R2 table, credit funded by equity). Change B stands. |
| 14: the treasury recapitalises the postal bank | No capital for a firm that should close (Schwartz 2008, R2 question d); an insolvent lender's loss is its shareholders'; whatever last-resort lending exists keeps the loss of a lender's equity strictly out (R2). | Raised as a finding, then settled by the user: a half-national enterprise is not covered. No change. |
| 15: the half-national postal bank lends on assets | Simons wants "least occasion for government control over the lending function" (R2). The reports say nothing of a lender partly owned by the state. | Settled by the user: not covered. No change. |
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
| `src/commands/player_command.rs` and the command samples and schema | `BuyShortLicence` and `SellShort` fields | 4 |
| `src/agents/shorts.rs`, `src/agents/share_capital/{companies,write_off}.rs`, `src/agents/production/upkeep.rs`, `src/agents/ventures.rs` | short lender; rows by seller | 4, 5, 6 |
| `src/agents/balance_sheet.rs`, `src/commands/bank.rs`, `src/views/private_banks.rs` | Change A | 5 |
| `src/agents/private_banks/fund.rs` | fund short sales | 6 |
| `src/views.rs`, `src/views/private_banks.rs`, `tests/web_fixtures.rs`, `web/src/sim/types.ts` | views and bridge | 7 |
| `tests/stock_market.rs` (new), `tests/main.rs`, `tests/common/banks.rs`, `tests/private_banks_long.rs`, and the tests of `systems_securities`, `private_banks_margin`, `player_commands_b`, `share_capital`, `private_banks_term`, `reject_reasons`, `serde_roundtrip`, `build`, `agents_society`, `world_module`, `old_save` | new and rewritten tests | all |
| `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md` | DEC-152 and the amended decisions | 8 |
| `src/agents/private_banks/deposits.rs`, `src/agents/private_banks/mod.rs`, `src/commands/private_bank.rs`, `src/views/private_banks.rs` | the player's dealing account (Change C) | 5a |
| `src/agents/share_income.rs` (new), `src/agents/income_tax.rs`, `src/agents/private_banks/deposits.rs` (`pay_player`), and the player's share paths in `src/commands/securities.rs`, `src/agents/shorts.rs`, `src/agents/share_capital/`, `src/agents/ventures.rs`, `src/agents/private_banks/shares.rs`, `src/views.rs` | the cost of the player's holdings and the yearly tax on their share income | 6a |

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
- Modify: `src/agents/securities.rs:147-324`, `src/agents/asset_markets.rs`, `src/agents/asset_prices.rs:76-100,252-272`, `src/agents/private_banks/shares.rs:223,257`, `src/agents/private_banks/lender.rs:264-271`, `src/agents/mod.rs:204-206`, `src/commands/securities.rs:32-56,303-333` and `src/agents/shorts.rs:99-110` (callers of the removed accessors), `src/agents/finance_system.rs:282`, `src/agents/start/history/effects.rs:107`, `examples/finance_report.rs:130-137`, `src/testing/components.rs`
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

Removed: `venture`, `is_venture`, `venture_premium`, `nation_borrows` (a book under `nation_count` is a nation's), `AssetMarketKind::Venture` (the value 2 is not used again). `MarketHeated.node` and `MarketBurst.node` of a stock market are the continent's node, `nodes.level_start(WorldLevel::Continent) + continent` **[Planner]**.

Kept until their last caller goes, so that every task builds **[Review 12-22]**: `exchange_node` and `venture_lender`, which read only the node tables; Task 4 removes both with `short_bank` and the old licence command. A caller of `venture(continent)` reads `stock(continent)`. From this task `short_market` returns the share's continent, which is the stock market's index, for a facility and a venture alike; `traded` and `ShortLicences` index by it, and `ShortLicences::new(markets.count(), nations)` still covers every index until Task 4 sizes it by continent. `BuyShortLicence::market` gives `(stock(continent), nation)` for either `kind` until Task 4 rewrites the command.

**What the system does differently** (everything else in `asset_markets.rs` stays):

- `fundamentals`: per book, the collateral as today, and a venture's household shares go to the book of its port's nation (M1). A market's value (M2) is the sum of the collateral of its books: for a stock market, what the households of its nations hold in facility and venture shares at the fundamental; for a property market its one book, so land behaves as today. M2's "all shares on it" is read with its second sentence, as the sum over the nations of today's values. Counting every share outstanding would shrink the credit term of P1 and the leverage of P3 several times, and the design says both stay (3.2). Bank shares are priced by the premium (U2) but stay outside the market's value, as in 4a **[Planner]**.
- `week`: `credit` runs per book and its result is added to the book's market; then each market is repriced once with that sum. `credit` reads `premium`, `phase` and `expectation` at `market_of_book`; nothing else in it changes.
- `reprice`: the credit term divides by the market's value. One idle weight for stock (`market_idle_weight`).
- `idle_money`: a stock market's idle money is the sum over the nodes of its nations (M2).
- `publish`: leverage is `market_debt` over the premium times the market's value.
- `burst` of a stock market: `burst_nation` is set for every nation of the continent, without the debt-share test, as a stock burst is unconditional today (P5) **[Planner]**. Land is unchanged.
- `groups_trade` reads `stock_premium` of the facility's continent (M6).
- `share_price`, `venture_price` and the bank share price (`shares.rs:257`) read `stock_premium` of the share's continent (U2).
- Indexing **[Review 12-22]**: markets (`continent_count + node_count`) and books (`nation_count + node_count`) now differ in index and in length, so no array of one is read with an index of the other. What is kept per book (the lender, the collateral, `debt`, `debt_by_bank`) is indexed by book; what is kept per market (the value, `idle`, the premium) by market. `close_quarter` and `publish` take a market's debt from `market_debt` and write that into `debt_history`. `burst` of property market `m` writes off book `nation_count + (m - continent_count)`; of a stock market, the nation books of the continent. `node_of(m)` is the continent's node for a stock market and `m - continent_count` for a property market. A continent without a nation has no book: its market stays at premium `ONE` and calm, and `week`, `close_quarter` and `burst` skip it **[Planner]**.

Save: `Component::version` 4, `reads_version(v) == (v == 4)`; write and read follow the new layout, with no "continents == 0" branch.

- [ ] **Step 1: Failing tests** in `tests/stock_market.rs`:
  - `one_premium_prices_facility_venture_and_bank_shares`: set `premium[stock(c)]` to 2.0; a facility share, a venture share and a bank share of continent `c` each cost twice their fundamental; a share of another continent does not change.
  - `market_value_is_the_sum_of_its_nations`: the value of `stock(c)` equals what the households of its nations hold in facility and venture shares at the fundamental; shares held by groups, funds, the treasury and the player are not in it; a continent of one nation gives today's exchange value plus today's venture value.
  - `margin_debt_of_the_market_is_the_sum_of_its_nations`: with debts 100 and 250 on two nation books of one continent, `market_debt(stock(c))` is 350 and `published_leverage` at the quarter is 350 over the premium times the value.
  - `two_nations_of_a_continent_move_together`: margin credit drawn in one nation alone moves the share prices of both by the same ratio in that week.
  - `stock_burst_stops_credit_in_every_nation_of_the_continent`: at premium 2.5 (`market.burst_permille`) the market bursts; the next quarter every nation of the continent has `CREDIT_CRUNCH` and no nation of another continent has it from this.
  - `venture_shares_are_collateral_of_the_port_nation`: the book of the port's nation holds the venture's household shares times its fundamental; no other book does.
  - `older_market_section_is_refused`: a save whose `agents.asset_markets` is version 3 does not load.
  - `coins_hold_through_a_margin_quarter`: 13 weeks with margin credit on, `common::assert_conserved` every week.
  - `idle_money_of_a_stock_market_sums_its_nations`: with idle money 100 and 250 in two nations of one continent the market's `idle` is 350, and the quarter's `expectation` is the one that sum gives.
- [ ] **Step 2:** Run them: they fail to compile or fail.
- [ ] **Step 3:** Change `AssetMarkets`, its save and its accessors. Fix every reader the compiler names; the known ones are in **Files**.
- [ ] **Step 4:** Change the system as listed.
- [ ] **Step 5:** Rewrite the cases of `tests/private_banks_margin.rs` and `tests/systems_securities.rs` that index a market by nation or use the venture market; keep what each case proves. `margin_draw_never_uses_term_money` must still pass unchanged in meaning.
- [ ] **Step 6:** Run the tests of Step 1, then `-E 'test(/^(stock_market|private_banks_margin|systems_securities|serde_roundtrip)::/)'`.

**Acceptance:** Step 6 passes, and `git diff` of `credit`, `lend`, `take`, `write_off`, `add_debt` shows only the three reads at `market_of_book` and the test for a nation's book.

**Bench.** None asked: the weekly work is today's, summed per continent.

### Task 3: Trade places

**Files:**
- Create: `src/agents/trade_place.rs` (and its `mod` line in `src/agents/mod.rs`)
- Modify: `src/commands/securities.rs:58-98` and the six commands that use those checks, `src/commands/private_bank.rs:289-380` (bank share pair only), `src/commands/reject.rs`
- Test: `tests/stock_market.rs`, `tests/player_commands_b.rs`, `tests/reject_reasons.rs`

**Interfaces — produces:**

```rust
pub enum TradePlace { Local, Unified { home: i32, far: i32 } }   // continents

/// The node of `nation`'s unified exchange: its capital, `nodes.core[banks.nation_node(nodes, nation)]`
/// as in `metal_purchases.rs:374`, if `NodeBanks::is_branch` holds there; else -1 (M3). Where classes
/// are absorbed (`core.absorb = 1`, both shipped configs) the nation node itself has no branch.
pub fn unified_exchange(nodes: &NodeTable, banks: &NodeBanks, nation: i32) -> i32;

/// Where the player stands, for a share of `continent` (U4, U5).
pub fn trade_place(ctx: &SimContext, continent: i32) -> Result<TradePlace, CommandResult>;

/// What `amount` of `far` coin costs in `home` coin: the week's rate rounded up, so that the sum
/// converted back reaches `amount` (`source_to_cover`, `economy/settlement/exchange.rs:401`), plus
/// `exchange_fee` on it. Never 0 for a positive amount (M4).
pub fn cost_across(world: &WorldState, config: &SimulationConfig, amount: i64, far: i32, home: i32) -> i64;

/// The exchange before a far payment: `cost_across` goes from `Account::Player(home)` to
/// `InternationalReserve(home)`, and `amount` from `InternationalReserve(far)` to
/// `Account::Player(far)`, with `journal.link_foreign`. False, and nothing moved, when the
/// player's home coins or `international_reserve[far]` are short.
pub fn bring_across(world: &mut WorldState, config: &SimulationConfig, (home, far): (i32, i32), amount: i64) -> bool;
```

Rules:

- `Local`: the player is not travelling, stands on the share's continent, and `NodeBanks::is_branch` holds there. A branch is a node from city level up; a village has none (DEC-040, 4a N2). The spec's test case says "a village branch"; this plan reads it as the smallest branch of another nation **[Planner]**.
- `Unified`: the player stands at `unified_exchange` of the nation there and the share is of another continent. Shares of the own continent trade there as `Local`.
- Refusals: on the share's continent without a branch, `RejectCode::TradeOnContinent` = `"trade_on_continent"`, text "Shares of this continent trade at a bank on the continent."; for another continent away from a unified exchange, `RejectCode::UnifiedExchangeOnly` = `"unified_exchange_only"`, text "Shares of another continent trade at a unified exchange." These replace "trade at its nation's bank" and "trade at the continent's exchange".
- A purchase at `Local` pays as today. At `Unified` the command calls `bring_across` for the price and then pays as `Local` does, with `Account::Player(far)` as the payer, so the seller (the facility's group, or the households of the venture's or the bank's nation through today's `transfer_to_nation_households`) receives the share's coin. Every other check of the purchase comes first, so no coin is left in `Account::Player(far)`. `validate` refuses a far purchase when the player's home coins are under `cost_across` (`NoFunds`, "Not enough cash.") or `international_reserve[far]` is under the price ("The international banks hold too few of those coins now.", the text of the `Exchange` command, `commands/bank.rs:190`) **[Review 12-22]**.
- A sale at `Unified` settles as a `Local` one does, into `Account::Player(far)`, so the sale helpers and the change they hand back stay as they are (`sell_venture_shares_above`, `Desk::sell_to_households`). The command then moves exactly the proceeds from `Account::Player(far)` to the player's account in the share's nation by `deposits::pay_player` (M4, 4a D4); when that account is the purse nothing more moves, and no exchange happens. With a fund as the dealing account the proceeds buy fund units, as anything paid by `pay_player` does (Task 5a): one rule for what the player is paid in a nation **[Planner]**.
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
  - `far_venture_share_pays_the_households_of_its_nation`: bought at a unified exchange, the price reaches the households of the port's nation over their nodes as a local purchase pays them, and `Account::Player(far)` ends as it began.
  - `cost_across_is_never_zero_for_a_positive_amount`: 1 far coin of a currency worth a tenth of the home coin costs at least 1 home coin.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** Write `trade_place.rs`; add the two codes with their `as_str`.
- [ ] **Step 4:** Replace `exchange_check`'s and `continental_check`'s place tests and the bank share pair's with `trade_place`; pay by the place. The other tests of those checks (unknown facility, no shares for sale, state-owned) stay.
- [ ] **Step 5:** Update `tests/player_commands_b.rs` and `tests/reject_reasons.rs` for the new places and texts.
- [ ] **Step 6:** `-E 'test(/^(stock_market|player_commands_b|reject_reasons|private_banks_ownership)::/)'`.

**Acceptance:** Step 6 passes.

### Task 4: The licence and the brake

**Files:**
- Modify: `src/agents/securities.rs:98-145` (`ShortLicences`), `src/commands/securities.rs:32-56,303-396`, `src/commands/player_command.rs` with its sample and schema, `src/agents/shorts.rs:99-110,135-190,205-335`, `src/agents/share_capital/companies.rs:147-174,552-556,818-826`, `src/commands/private_bank.rs:47-62`, `src/commands/bank.rs:116-119`, `src/agents/balance_sheet.rs:66-82`, `src/agents/asset_markets.rs` (`week`, `publish`), `src/commands/support.rs` (`free_deposit`, `short_margin`)
- Test: `tests/stock_market.rs`, `tests/systems_securities.rs`, `tests/serde_roundtrip.rs`

**Interfaces:**
- Consumes: `AssetMarkets::stock`, `short_flow`, `trade_place` (Tasks 2, 3).
- Produces: `ShortLicences { first_trade, licensed }` per continent, `called_turn` per private bank (two a nation, in the order of `PrivateBanks`), version 2, older refused. `BuyShortLicence { continent: i32, bank: i32 }` (the field `kind` is gone). `short_market(world, r, venture, asset) -> i32` returns the share's continent. `short_bank` is removed: the margin of a short is at the private bank its row names (`ShortTable.bank` is a private bank's group; it was a nation), and that bank must be of the share's nation, a venture's being its port's (`short_households`). `SellShort { venture, asset, count, bank: i32 }`. `short_value` and `short_required` are per private bank. `ShortTable` (`agents.shorts`) goes to version 3 here, since the meaning of `bank` changes, and Task 6 adds `seller` within the same version; in a fund's row the bank is the fund's. The table leaves `native_table!`, which reads every older version and takes one `since` column: a hand-written `Component` with `version() == 3` and `reads_version(v) == (v == 3)`, as `PrivateBanks` has (`private_banks/mod.rs:90`). `AssetMarkets::exchange_node` and `venture_lender`, kept since Task 2 for `short_bank` and the old licence command, are removed here **[Review 12-22]**.

Rules:

- The licence is bought where a share of that continent can be traded (`trade_place` is `Ok`). It needs `short.licence_weeks` (52) since `first_trade[continent]`, and a free demand deposit of `short.licence_deposit` at the private bank the command names, which must be of a nation of that continent (S1). The fee goes to that bank's own account, as its guarantee fee does (`private_banks/guarantee.rs:28`). No company is needed (4a D2). The player pays it from their coins of the continent; at `Unified` the command calls `bring_across` for the fee first, as a purchase does (Task 3), so no coin crosses a continent outside the international banks **[Planner]**.
- `SellShort` names a private bank of the share's nation. The proceeds are paid into the player's demand deposit there, and the margin is checked on `free_in(Account::BankVault(bank))`. The short of one asset sits at one bank: adding to it at another is refused with "This short is held at another bank." `CoverShort` and the fee for borrowed shares pay from the row's bank. The two refusals that say "the exchange's bank" say "this bank". The number beside a short in `SharesView.shorts` (`views.rs:263`) is the private bank's group, where it was the nation. No state account is read or paid on any of these paths.
- Every reader of a short's bank now gets a private bank's group where it got a nation index, and the compiler names none of them (both are `i32`) **[Review 12-22]**. They change here:
  - `Desk::pay_fee`, `Desk::margin` and `Desk::settle` (`shorts.rs:242-335`) and `Consolidation::payable` (`companies.rs:818`) read the player's deposit with `free_in(Account::BankVault(bank))` and pay from that vault, taking the claim down with `deposits::take_claim`; they read `BankState::player_deposit[bank]` and paid from `NationalCustody(bank)`.
  - The weekly loop over `called_turn` maps slot `2 * nation + i` to `PrivateBanks::of_nation(nation)[i]`; `short_value` and the rows of a call are read with that group.
  - The nation of a bank is `PrivateBanks::nation_of(bank)`: for `nation_node`, for the events `ShortCalled` and `ShortsCovered`, and for the households that take the fee of a facility without a group.
  - The guard "The deposit holds the margin on short sales." moves from `BankTransfer` (`commands/bank.rs:116-119`) to `PrivateBankTransfer::validate` (`commands/private_bank.rs:47-62`): a withdrawal is refused when `free_in(BankVault(bank))` less the amount is under `short_margin(ctx, bank, short_open_share)`.
  - `collateral_value` (`balance_sheet.rs:66-82`) takes `short_required` of a bank off that bank's free vault deposit, not below 0, and no longer off the national deposit.
- Until Task 5 the two loans of the old rule, in `buy_back` and `pay_for_short`, still come from the state: with `nation = PrivateBanks::nation_of(bank)` they are paid from `Account::BankReserve(nation)` and booked by `lend_to_player(.., nation, ..)`, while the deposit they draw is already the vault's. Task 5 replaces both.
- `first_trade[continent]` is set by the first trade of any share of the continent, a bank share too (U2): `BuyBankShare` and `SellBankShare` call `traded` **[Planner]**.
- `SellShort`, `CoverShort` and the forced buy-back call `record_short` with the coins of the trade. In `week`, a stock market is repriced with `net margin credit + short_flow`, and `short_flow` is then set to 0 (P1, S4). A position closed by a write-off (4a K9a) records nothing.
- `publish` writes `published_short_interest`: the cost of buying back every open short of the continent over the premium times the market's value (P4).

- [ ] **Step 1: Failing tests:**
  - `licence_is_per_continent`: a licence for continent 0 lets the player short a share of any nation of continent 0 and refuses a share of continent 1 with "Short selling needs this exchange's licence."
  - `licence_for_a_far_continent_is_bought_at_a_unified_exchange`: the player's home coins fall by `cost_across` of the fee, the far bank's `Account::Group(b)` rises by the fee, each international reserve moves by its leg, and `assert_conserved` holds for both continents.
  - `short_sale_lowers_the_premium`: two worlds from one save; in one the player sells short for a value `v` in the input window; after one step its `premium[stock(c)]` is lower than the other's by `market_credit_weight * v / market value`, within one raw unit and before the weekly cap.
  - `covering_raises_it_back`: the same with a buy-back, upward.
  - `save_in_the_input_window_keeps_the_weeks_short_flow`: save after the short sale, load, step; the premium equals the unsaved world's (Review Focus 3).
  - `short_interest_is_published_each_quarter`.
  - `coins_hold_through_a_short_and_its_forced_buy_back`.
  - `short_margin_is_held_at_a_private_bank`: a player without a company sells short through bank `b`; `Account::NationalCustody(nation)` and `Account::BankReserve(nation)` do not change; the player's claim on `b` in `CustodyTable` rises by the proceeds; `assert_full_reserve`.
  - `licence_fee_goes_to_the_bank`: `Account::BankReserve` does not change and `Account::Group(b)` rises by `short.licence_fee`.
  - `short_at_a_bank_of_another_nation_is_refused`, `second_bank_for_one_asset_is_refused`.
  - `weekly_short_fee_is_paid_from_the_vault`: the player's claim on the row's bank falls by the fee and no national account changes.
  - `margin_call_names_the_bank_that_holds_the_short`: with a short at the trade bank alone and its vault under the call line, `ShortCalled` comes once, for that bank's nation, and after `margin_call_weeks` the buy-back draws that vault; the postal bank's slot stays -1.
  - `margin_deposit_cannot_be_withdrawn`: a `PrivateBankTransfer` that would leave the vault under the margin is refused with "The deposit holds the margin on short sales."; a national deposit is withdrawn freely.
  - `short_margin_is_not_collateral`: `collateral_value` counts the vault's free deposit less `short_required` of that bank.
  - `older_shorts_section_is_refused`: a save whose `agents.shorts` is version 2 does not load.
  - `a_bank_share_trade_starts_the_licence_clock`.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `ShortLicences` per continent with its save; the command and its conversions both ways, sample and web schema. `SellShort` and `BuyShortLicence` carry `bank`; `ShortTable.bank` holds a private bank's group.
- [ ] **Step 4:** `record_short` and its three callers; the reprice term; the published figure.
- [ ] **Step 5:** `-E 'test(/^(stock_market|systems_securities|serde_roundtrip|player_commands_b|input_store|preview_equals_applied)::/)'`, and the web gate (`npm run lint`, `npm run typecheck`, `npm test` in `web/`).

**Acceptance:** Step 5 passes.

### Task 5: Asset credit is private (K1 changes)

**Files:**
- Modify: `src/agents/shorts.rs:135-190,321-358`, `src/agents/share_capital/companies.rs:147-174,832-841`, `src/agents/share_capital/write_off.rs:82`, `src/agents/production/upkeep.rs:291`, `src/agents/ventures.rs:64-93`, `src/agents/balance_sheet.rs`, `src/commands/bank.rs:247-275`, `src/views/private_banks.rs:204` (`loan_room`)
- Test: `tests/stock_market.rs`, `tests/systems_securities.rs`, `tests/share_capital.rs`, `tests/bank_commands.rs`

**Interfaces — produces:**

```rust
/// What the bank that holds a short seller's margin can lend them from its capital: nothing while
/// `resolution::under_floor` (read live, 4a B1) or `resolution::resting` (latched a week earlier)
/// holds, else the coins of `Account::Group(bank)` above `liquidity_floor` (Change B).
pub(crate) fn short_loan_room(world: &WorldState, r: Refs, bank: i32) -> i64;

/// `collateral_value` without shares, land and venture shares (Change A).
pub fn collateral_without_assets(world: &WorldState, r: Refs, continent: i32) -> i64;

/// How much more the player may borrow from `lender`: the full pool for a private bank; for a
/// national bank the pool without assets less the debt to national lenders, and never more than
/// `credit_limit` (the whole pool less all debt), so that no collateral is pledged twice.
pub fn credit_limit_at(world: &WorldState, r: Refs, continent: i32, lender: LenderId) -> i64;
```

- [ ] **Step 1: Failing tests:**
  - `forced_buy_back_is_lent_by_the_margin_bank`: a short whose deposit lacks 400 is bought back; `Account::BankReserve(nation)` and the nation's other private bank do not change; the margin bank's group cash falls by 400; the player's `LoanTable` row names that bank and its `capital_part` is the balance; `assert_conserved`; `assert_full_reserve`.
  - `buy_back_covers_fewer_shares_when_the_bank_has_no_coins`: with the margin bank at its liquidity floor, and again with it below its capital floor (4a B1), only what the deposit and the player's coins pay is covered, and no loan row is made.
  - `dividend_on_a_short_is_lent_privately`: the same for `pay_for_short`.
  - (Change A) `national_bank_lends_nothing_on_shares_or_land`: a player with a company whose only collateral is shares worth 10,000 is refused a national loan of 1 with "Not enough collateral." and is offered a private loan up to `loan_to_value` of 10,000; with goods worth 10,000 as well the national limit is `loan_to_value` of the goods alone.
  - (Change A) `national_and_private_loans_share_one_limit`: with goods worth 10,000 and no other collateral, after a private loan of `loan_to_value` of 10,000 the national limit is 0 and `margin_shortfall` is not above 0.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `short_loan_room`. `buy_back` reads the deposit with `free_in(Account::BankVault(bank))` and draws it with `deposits::pay_from`. `pay_for_short` pays a nation's households, which are many accounts and no single payee: it keeps `transfer_to_nation_households`, with `Account::BankVault(bank)` as the payer, and takes the claim down by what was paid with `deposits::take_claim`. Both take the loan by `TransferKind::Loan` out of the bank's own account `Account::Group(bank)`, up to `short_loan_room`. `lend_to_player` takes the `LenderId` (`LenderId::bank(bank)`) and still gives `record_player_loan` a nation index, `PrivateBanks::nation_of(bank)`. `pay_for_short` becomes `pay_for_short(world, r, (bank, households), amount, dividend: bool) -> i64`: `r` is for `short_loan_room` and is passed through `pay_out_venture` and `Consolidation::pay`; `dividend` is true from `upkeep.rs` and `ventures.rs` and false for a residual (`write_off.rs:82`) and a remainder (`companies.rs:840`), and Task 6a reads it. `available` in `buy_back` counts `short_loan_room` in place of the wallet.
- [ ] **Step 4 (Change A):** `collateral_without_assets`, `credit_limit_at`; `TakeLoan::validate` and `loan_room` use `credit_limit_at`.
- [ ] **Step 5:** `-E 'test(/^(stock_market|systems_securities|share_capital|bank_commands|private_banks_views|private_banks_lending)::/)'`.

**Acceptance:** Step 5 passes, `grep -n "BankReserve\|NationalCustody" src/agents/shorts.rs src/commands/securities.rs` prints nothing, and `pay_for_short` in `src/agents/share_capital/companies.rs` names neither.

### Task 5a: The player's dealing bank (Change C)

**Files:**
- Modify: `src/agents/private_banks/mod.rs:41,210,262-274` (`player_main_bank` and its check), `src/agents/private_banks/deposits.rs:159-188` (`player_account_in`, `pay_player`), `src/commands/private_bank.rs` (`SetMainBank`), `src/views/private_banks.rs:362`
- Test: `tests/stock_market.rs`, and every test that expects custody under D4

**Interfaces — produces:**

```rust
/// In `player_main_bank`: the player's dealing bank in this nation is the national bank's custody.
pub const MAIN_NATIONAL: i32 = -2;
```

Rules:

- `player_main_bank[nation]` holds a private bank's group (its demand vault), `fund::fund_holder(bank)` (that bank's fund), `MAIN_NATIONAL`, or -1 for none. The default stays the postal bank's vault; founding a company changes nothing by itself.
- `player_account_in`: a private bank gives its vault, with or without a company; a fund gives the purse, since the fund's coins are not the player's and nothing may be paid from them in the player's name; `MAIN_NATIONAL` gives `NationalCustody(nation)` with a company and the postal bank's vault without one; -1 gives the purse.
- `pay_player` reads `player_main_bank` itself for a fund: the payer pays the player's purse in that nation (`purse_in`), and `fund::subscribe` then buys units with what was paid, with that purse as the holder, as `BuyFundUnits` does (`commands/private_bank.rs:227`). Coins that buy no whole unit stay in the purse, by `subscribe`'s own rule, and so does all of it when the fund sells no units. Nothing is redeemed for the player: a payment the player owes (the tax of Task 6a too) never takes fund units, since units pay for nothing (report 2, the near-money rule).
- `SetMainBank` accepts `MAIN_NATIONAL` only when the player has a company and refuses otherwise with "The national bank serves only a company." It accepts the vault and the fund of the nation's two private banks with or without a company.
- The saved check of `player_main_bank` (`private_banks/mod.rs:274`) accepts, per nation, either private bank, `fund::fund_holder` of either, `MAIN_NATIONAL` and -1; today it accepts the two banks alone, so a save with a fund chosen would not load **[Review 12-22]**. No section version changes: the package refuses older saves already.

- [ ] **Step 1: Failing tests:**
  - `with_a_company_the_player_chooses_where_income_lands`: with a company and the trade bank as main, a dividend raises the player's claim on the trade bank and leaves `NationalCustody(nation)` alone; with `MAIN_NATIONAL` it raises custody.
  - `national_custody_as_main_needs_a_company`.
  - `main_national_without_a_company_pays_into_the_postal_bank`.
  - `income_lands_in_fund_units_when_the_fund_is_the_dealing_account`: with the trade bank's fund as main, a dividend of 1,000 raises the player's units by `units_for(1000, price)` and `Account::BankFund(bank)` by 1,000; the vaults and custody do not change; `assert_conserved`.
  - `income_too_small_for_a_unit_stays_in_the_purse`.
  - `a_fund_dealing_account_can_be_caught_in_a_redemption_queue`: after a burst the player asks for all their units back; the fund pays fewer than asked and publishes `FundRedemptionShort`; the demand deposits of the same bank are paid in full that week.
  - `every_dealing_account_survives_save_and_load` (`tests/serde_roundtrip.rs`): a fund, `MAIN_NATIONAL` and -1 each load back as they were saved.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** The constant, `player_account_in`, `pay_player`, `SetMainBank`, the check and the view.
- [ ] **Step 4:** `-E 'test(/^(stock_market|private_banks\w*|bank_commands|share_capital|player_commands_b)::/)'`.

**Acceptance:** Step 4 passes.

### Task 6: The funds sell short

**Files:**
- Modify: `src/agents/securities.rs:20-31` (`ShortTable`), `src/agents/shorts.rs`, `src/agents/private_banks/fund.rs`, `src/agents/share_capital/companies.rs:71,503,552,602,806-842` (`Consolidation`), `src/agents/share_capital/write_off.rs:31,82`, `src/agents/production/upkeep.rs:282-291`, `src/agents/ventures.rs:86-92`, `src/agents/asset_prices.rs:275-291`, `src/agents/bank_statistics_tests.rs:205-209`, `src/views.rs:402`, `tests/common/banks.rs:36` (`assert_company_shares`)
- Test: `tests/stock_market.rs`, `tests/private_banks_fund.rs`, `tests/share_capital.rs`

**Interfaces:**
- Consumes: `fund_short_permille` (Task 1), `record_short` (Task 4), `AssetMarkets::phase` at `stock(continent)`.
- Produces: `ShortTable` version 3 with `seller: i32` (`PLAYER_HOLDER`, or `fund::fund_holder(bank)`); `find(seller, venture, asset)`, `held(seller, venture, asset)`, `add(seller, venture, asset, bank, count)`, `rows_of(venture, asset) -> Vec<usize>`, `total_held(venture, asset) -> i64` (all sellers). `fund::open_short_cost(world, r, fund) -> i64`. `fund::short_step(ctx)`, called from `fund::step` after the unit prices.

Rules, where S3 is silent **[Planner]**:

- A fund sells short facility shares of its own nation only. Venture and bank shares are left to the player: they have no lending group, and the rule can widen later.
- While `phase[stock(continent)]` is `HEATED`, each fund of the continent sells short, facility by facility in index order, as far as the lending room of `SellShort` allows (`lent_share_limit`, the shares not held outside), until the cost of buying back its open shorts reaches `fund_short_permille` of `fund_value`. The buyers are the nation's households, as for the player.
- The margin is in the fund's own coins: a short is opened only while the fund's coins with the proceeds are at least `short.open_permille` (150%) of the cost of its open shorts; in a week where they are under `short.call_permille` (130%), the fund buys back at once as far as its coins go, raising coins by `raise_coins` first. A fund has nobody to answer a call, so there are no call weeks, and **no loan is ever made to a fund**.
- When the market is no longer `HEATED` (calm again or burst), the fund buys every short back.
- The fund pays the yearly `short.fee_permille` weekly to the facility's group, and the dividend and the residual owed on shares it sold short (4a K7, K9a), from its coins.
- `fund_value` subtracts `open_short_cost`, so a unit's value does not count borrowed shares as gain, and it is never below 0: a unit is worth nothing at worst, and `funds_are_sound` (`fund.rs:513`) requires a price of 0 or more **[Review 12-22]**.
- A site that counts the shares sold short of an asset reads all rows of it (`total_held`): the lending room, the dividend loops, the regrouping, the write-off, `assert_company_shares`, `published_short_interest`. A site that guards the player's margin reads the player's rows alone (`seller == PLAYER_HOLDER`): `short_required`, `short_value`, `Desk::margin`, `Desk::pay_fee` and the view; a fund's row at the same bank never raises the player's margin and is never bought back from the player's deposit **[Review 12-22]**. `Consolidation::short` becomes one entry a seller (`Vec<(seller, bank, cost, kept)>`), and `payable` checks the player's vault for the player's entry and `Account::BankFund(bank)` for a fund's. `pay_for_short` takes the seller: a fund pays from `Account::BankFund(bank)` through the fund's own coin helpers, never by writing its coin column directly, and calls `raise_coins` first wherever its coins fall short of what it owes on a short: the buy-back on leaving `HEATED`, the call under 130%, the fee, a dividend, a residual. What its coins still do not reach is not paid, and no loan is made **[Planner]**.

- [ ] **Step 1: Failing tests:**
  - `heated_market_makes_funds_sell_short_to_their_limit`: with the premium at 1.5 (`market.heated_permille`) at a quarter's end and lending room for more, after the next weeks each fund's `open_short_cost` is within one share's price of 50/1000 of its value and not above it; `short_flow` was negative in the week of the sale.
  - `calm_market_opens_no_fund_short`.
  - `funds_cover_when_the_market_leaves_heated`: after the burst every fund row is gone and the fund's coins rose by the proceeds less the buy-back.
  - `fund_covers_without_a_loan`: with the share price doubled, the fund buys back from its coins; no `TransferKind::Loan` names `BankFund`; `funds_are_sound` (Review Focus 4).
  - `unit_value_counts_open_shorts`: opening a short leaves `unit_value` unchanged but for rounding.
  - `regrouping_changes_player_and_fund_shorts_alike`: a bonus issue multiplies both rows by `share.regroup_ratio` (Review Focus 5).
  - `write_off_closes_both_shorts`: both sellers pay the residual and both rows are closed.
  - `coins_hold_through_a_fund_short`.
  - `a_fund_short_never_raises_the_players_margin`: the player and a fund are short at the same bank; `short_required` of that bank, the margin call and the forced buy-back count the player's rows alone.
  - `unit_value_is_never_negative`: with the price of a shorted share ten times higher the fund's unit price is 0 and the save still loads.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `ShortTable` with `seller`, its save (version 3, older refused) and every caller.
- [ ] **Step 4:** `short_step`, the margin rule and `fund_value`.
- [ ] **Step 5:** `-E 'test(/^(stock_market|private_banks_fund|share_capital|systems_securities|serde_roundtrip)::/)'`.

**Acceptance:** Step 5 passes. The task is the largest of the package; if it cannot be reviewed as one, the builder splits it after Step 3 into the table change and the fund's rule.

### Task 6a: The income tax on share income

**Files:**
- Create: `src/agents/share_income.rs` (and its `mod` line in `src/agents/mod.rs`)
- Modify: `src/agents/income_tax.rs` (`execute`), the player's buy, sell, short, cover, write-off and count-change paths in `src/commands/securities.rs`, `src/agents/shorts.rs`, `src/agents/share_capital/`, `src/agents/ventures.rs`, `src/agents/private_banks/shares.rs`, `src/agents/bank_seizure.rs:103-170` (`sell_shares`, `sell_venture_shares`), `src/agents/private_banks/resolution.rs:78-96` (`write_off_bank`), `src/agents/mod.rs:198-214` (`add_securities_tables` adds `ShareIncome`), `src/views.rs`, `src/agents/private_banks/deposits.rs` (`pay_player`)
- Test: `tests/stock_market.rs`, `tests/serde_roundtrip.rs`

**Interfaces:**
- Consumes: `player_account_in` (Task 5a), `ShortTable` with `seller` (Task 6).
- Produces: `ShareIncome`, a new saved section `agents.share_income`, version 1: one row a holding of the player's (`kind`, `asset`, `cost`), and `year_income` per nation.

```rust
/// A holding of the player's that has a cost: shares held, or shares sold short.
pub enum Holding { Facility(i32), Venture(i32), Bank(i32), ShortFacility(i32), ShortVenture(i32) }

impl ShareIncome {
    /// Adds `coins` to the cost of a holding (for a short: to the proceeds of its sale).
    pub fn opened(&mut self, held: Holding, coins: i64);
    /// Closes `part` of `whole` of a holding for `coins` and adds the gain to `year_income[nation]`:
    /// coins less the cost of that part (for a short: the proceeds of that part less coins).
    pub fn closed(&mut self, held: Holding, part: i64, whole: i64, coins: i64, nation: i32) -> i64;
}

/// The year's tax on the player's share income in `nation`; clears its `year_income`. Returns what was paid.
pub(crate) fn collect_share_income(world: &mut WorldState, r: Refs, config: &SimulationConfig, nation: i32) -> i64;
```

Rules: those of "The tax on share income" above. Further:

- Every path that gives the player shares for coins calls `opened` (a purchase, a paid issue, a right taken up); every path that takes them for coins calls `closed` (a sale, a buy-back by the group, a write-off with its residual, 4a K9a). A change of the share count (4a K7) leaves the cost as it is; coins settled for a remainder are a `closed` of that part. A forced sale by a lender (`bank_seizure.rs`) and the cancelling of the player's bank shares in a write-off (`resolution.rs`, for 0 coins) are a `closed` as well, and so is the remainder settled on a short. `opened` and `closed` take coins of the share's own continent: at a unified exchange `opened` records the price in the far coin, not `cost_across`, and the exchange fee is no part of the cost **[Review 12-22]**.
- The nation is the facility's, a venture's port's, a bank's.
- `pay_player` adds what it paid to `year_income[nation]` when the kind is `TransferKind::Dividend`, whatever the dealing account (a fund too). `pay_for_short` takes what it paid off it when the seller is the player and its `dividend` flag is set (Task 5); a residual and a remainder pass false, each being the `closed` of its holding. Coupons, rent and a residual are not added here; a residual is the `closed` of a write-off.
- `collect_share_income` runs in the year's income tax for every nation: `tax.household_permille` of `year_income[nation]` when positive, paid to `Account::BankReserve(nation)` with `TransferKind::Tax` from the player's dealing account there and then from their coins of the continent, as far as they go; then `year_income[nation] = 0`.
- The view is `views::share_income(ctx: &SimContext) -> Vec<ShareIncomeView>`, one row a nation: `pub struct ShareIncomeView { pub nation: i32, pub year_income: i64, pub tax: i64 }`, where `tax` is what `collect_share_income` would take now: `tax.household_permille` of a positive `year_income`, else 0. Its sample and schema are Task 7's **[Review 12-22]**.

- [ ] **Step 1: Failing tests:**
  - `gain_on_a_sale_is_taxed_at_the_year_end`: the player buys 10 shares for 1,000 and sells 4 for 600; `year_income[nation]` is 200; at the year's tax `Account::BankReserve(nation)` rises by `tax_household.mul_int(200)`, no noble's account changes, and `year_income[nation]` is 0; `assert_conserved`.
  - `a_loss_offsets_a_gain_of_the_same_year_and_nation`, `a_net_loss_pays_nothing_and_is_not_carried`.
  - `a_short_bought_back_lower_is_a_gain`: sold for 900, bought back for 700, gain 200.
  - `a_dividend_received_is_taxed_with_the_gains`: a dividend of 300 and a gain of 200 in one nation and year give `year_income[nation]` 500 and a tax of `tax_household.mul_int(500)`; a coupon and a rent of the same year add nothing.
  - `a_dividend_paid_on_a_short_lowers_it`.
  - `nothing_reaches_the_state_at_the_trade_itself`: `Account::BankReserve` is the same before and after a buy and a sale within the year.
  - `the_tax_takes_only_the_coins_there_are`.
  - `state_holders_pay_none`: a holding of `HOLDER_TREASURY` and a `state_owned` facility add nothing to any taxed base.
  - `a_save_in_mid_year_keeps_the_gain` (`tests/serde_roundtrip.rs`).
  - `share_income_view_gives_the_year_so_far`: after the gain of 200 the row of that nation reads 200 and `tax_household.mul_int(200)`; with a net loss the tax reads 0.
  - `a_forced_sale_closes_the_holding`: shares sold by a lender after a default leave no cost row behind, and their gain or loss is in `year_income`.
  - `a_far_purchase_records_the_far_price`: bought at a unified exchange for 1,000 far coins and sold there for 1,000, the gain is 0 whatever the exchange cost.
- [ ] **Step 2:** Run them: they fail.
- [ ] **Step 3:** `ShareIncome` with its save, and the calls on every path.
- [ ] **Step 4:** `collect_share_income` in `income_tax.rs`; the view.
- [ ] **Step 5:** `-E 'test(/^(stock_market|systems_securities|share_capital|serde_roundtrip|private_banks\w*)::/)'`, and the unit tests of `income_tax`.

**Acceptance:** Step 5 passes.

### Task 7: Views and bridge

**Files:**
- Modify: `src/views.rs:204-266,370-423,561-600`, `src/views/private_banks.rs:73`, `tests/web_fixtures.rs:750-835`, `web/src/sim/types.ts:279`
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

// Permille fields come from the config's `Fx` by `mul_int(1000)`, which rounds: a floor would read 5 permille as 4.
pub struct MarginTerms { pub credit_share_permille: i32, pub leverage_limit_permille: i32,
                         pub call_permille: i32, pub call_weeks: i32, pub loan_to_value_permille: i32 }
// BankView gains: pub margin_terms: MarginTerms   (K2: the bank's terms, not law)
```

`SharesView.shorts` lists the player's rows only. `HoldingView` gains `continent: i32`.

- [ ] **Step 1: Failing tests:** `listing_names_continent_and_nation`; `exchange_lists_the_whole_continent_at_any_branch`; `exchange_of_a_far_continent_is_empty_away_from_a_unified_exchange`; `stock_markets_gives_one_row_a_continent_with_the_published_figures`; `unified_exchanges_names_the_capital_or_none`; `bank_view_carries_its_margin_terms` (the five config values).
- [ ] **Step 2:** Write the views.
- [ ] **Step 3:** `web_fixtures.rs`: the samples that carry `ListingView`, `HoldingView` and `BankView` gain the new fields (`exchange.json` among them), and three samples are new: `stockMarkets.json`, `unifiedExchanges.json` and `shareIncome.json` (the view of Task 6a). `types.ts` gets a schema for each.
- [ ] **Step 4:** `-E 'test(/^(stock_market|private_banks_views|web_fixtures|serde_roundtrip)::/)'`, and the web gate.

**Acceptance:** Step 4 passes.

### Task 8: The long assertion, the burst case, the gate and the documents

**Files:**
- Modify: `tests/common/banks.rs`, `tests/private_banks_long.rs`, `tests/stock_market.rs`, `tests/build.rs`, `tests/agents_society.rs`, `tests/world_module.rs`, `tests/old_save.rs`, `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`

**Interfaces — produces:**

```rust
/// K1, every week: no loan was paid this week from a customer account (`BankVault`,
/// `NationalCustody`, `BankFund`, `BankGuarantee`, `PostalTransit`); and for every private bank its
/// margin debt on all books plus the principal the player still owes it (`balance - interest`: a
/// balance carries interest that its time deposits do not) is no more than its book capital plus
/// its time deposits (idle and lent).
pub fn assert_asset_credit_is_private(sim: &Simulation, what: &str);
```

Demand deposits covered by coin is `assert_full_reserve`, which the long file already runs every turn.

- [ ] **Step 1:** Write `assert_asset_credit_is_private`; add it to `check` in `tests/private_banks_long.rs`. Show it fails once: a test-only world where a loan is paid from `BankVault` trips it.
- [ ] **Step 2: Failing test** `burst_wipes_a_bank_and_no_coin_is_lost` in `tests/stock_market.rs`: one bank holds margin debt above its capital; the market bursts and the call writes the debt off; its book capital is 0 or less; after `bank.resolution_weeks` it is recapitalised by 4a B2 with its shares cancelled; in every week `assert_conserved` and `assert_full_reserve` hold; the player's demand deposit at it can be withdrawn in full; `Account::BankReserve` paid the bank nothing (K3). The case is a trade bank's; a postal bank's treasury takes up its half of the new shares under 4a N8, which the user's word of 2026-12-22 leaves outside K3. The fixture leaves that bank no coins and no other asset beside the margin debt, so the write-off brings its book capital to 0 and 4a B2 cancels the shares; with coins left it would only be consolidated **[Review 12-22]**.
- [ ] **Step 3:** Make it pass. If it shows a rescue path, stop and report: that is a rule question, not a fix.
- [ ] **Step 4:** Update the byte pins this package changed (`TURN0_KEYS` if a key changed, the section pins) and list them in the report. Re-record the start saves and world hashes of turn 0 with `fes-golden record --fixtures fixtures --runs --until 0` if the tool takes it at turn 0; otherwise name `build_matches_turn0_world_hash` in the report as waiting for Task 9.
- [ ] **Step 5:** The package gate of execution-plan section 1, with `stock_market\w*` added to the module filter, without the long tests; then the web gate.
- [ ] **Step 6:** Documents: DEC-152 records U1-U9 and Changes A and B as decided, with the user's words that a half-national enterprise is outside U6 and K3 and that shares, funds, short selling and company bonds are the private capital market, where the state may take part and is not the keeper; DEC-133 also gets the margin, the deposit and the fee at a private bank; 4a D4 gets Change C with the fund as a dealing account, and DEC-107 the line on share income (gains and dividends); DEC-129, 130, 131, 132, 133, 134 and 145 get the amendments of spec section 5, and DEC-145 that of 4a 5.1; `SYS_BANKING.md` and `02_Data_Formats.md` follow (three section versions, the new section `agents.share_income`, two config keys, the command fields).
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

## Planner's choices, reviewed 2026-12-22

Each was checked against the design, earlier decisions, the reports and the code. Five were settled without the user; the user settled items 4 and 6 on 2026-12-22. Later that day, after the review, the user approved the rest as written, item 8 included.

1. **Settled (P5, 4a E2).** A stock burst brings the credit crunch to every nation of the continent. P5 says the crunch is "for the continent's market", and E2 says it "still follows a stock burst", without a condition; the debt-share test belonged to the venture exchange, which is gone.
2. **Settled, and changed (M2 with 3.2, T1).** The market's value is the sum over its nations of today's values (what households hold), not every share outstanding. See Task 2. The first draft of this plan read M2 the other way.
3. **Settled (DEC-040, 4a N2).** A village has a post office and no bank branch; shares trade from city level up. The words "village branch" in design section 7 are wrong and the design is left as it is; the test uses a city branch of another nation and asserts that a village refuses.
4. **Settled by the user 2026-12-22 (the private capital market).** The margin, the proceeds and the licence's deposit are at a private bank's demand vault, the fee goes to that bank, and short selling needs no company. See the paragraph under the K1 audit and Tasks 4 and 5. A short's margin was in national custody until now (DEC-133 as built in 4a).
5. **Settled (S3, K1, the reports).** Fund short sales: margin inside the fund's coins at the same 150% and 130%, no loan to a fund (the reports: a short seller borrows no coin), cover when the market is no longer heated (S3 says "when the market is heated"). That a fund shorts only facility shares of its own nation is this plan's scope; the brake works through the coins sold, whatever the share, and widening it is for the balancing pass.
6. **Settled with 4.** The licence's deposit is a free demand deposit at a private bank of the continent.
7. **Settled (technical).** `MarketHeated` and `MarketBurst` of a stock market name the continent's node, which the node table has (`level_start(WorldLevel::Continent)`).
8. **Added after the review of 2026-12-22.** A far purchase and a far licence fee are an exchange followed by the local payment (`bring_across`, Task 3), not a new way to pay: a nation's households are paid by the code that pays them today. The cost in home coin is rounded up. Bank shares stay outside the market's value. A fund's value is never below 0, and a fund that cannot pay what it owes on a short after `raise_coins` pays what it has, with no loan. The first trade of a bank share starts the licence clock. A continent without a nation keeps a calm market.

## Questions the user settled on 2026-12-22

1. **A run on a private bank [checked against the two reports 2026-12-22, at the user's request].** This plan's first answer, that a run does not fit the monetarist line, was too wide. What the reports give:
   - **A run on what a bank's own capital carries fits every wing.** The 1933 plan, Simons and Friedman (1948) put lending on shares sold to savers; a failed loan ends in the fall of those shares, with the stock of money unchanged and no rescue (report 1, the sections on full reserve and on the last resort; report 2, the table of game rules). Cochrane (2014, read in full) finds that a claim without a fixed value does not run. The engine has these forms already: a bank's shares fall on the continent's market; fund units are redeemed at their value and paid "as far as coins come in that week" (4a P4), which is a queue in a burst; a time deposit bears its losses in proportion (T4 **[User]**) and cannot leave early (T7); a bank under its capital floor stops lending and is recapitalised at its holders' cost (B1, B2, K3).
   - **A run on a claim that is paid at face on demand and is lent meanwhile** is what the Chicago wing forbids (Simons 1934 and 1936: such a claim is money; the 1933 plan; Friedman 1948; Cochrane), and DEC-144 and U9 ("credit creates no money", user 12-20) took that wing. The other wing does not forbid it: Brunner and Meltzer keep fractional reserves with capital demands, a published last-resort rule and closure; Mints leaned to deposit insurance; Friedman and Schwartz (1986) do not restate 100% reserves; Schwartz files the run on one bank under "pseudo" crises. So it is monetarist, and it is not this game's wing: the stock of money would no longer be the coins, and the fixed coin path of 4b would lose its hold (Simons 1936; report 2: the coin rule works only while near-moneys are shut out).
   - Under full reserve a run on demand deposits harms no one, since the coins are there. It cannot be the risk the player is to weigh.

   **Settled by the user 2026-12-22: way 1b.** The dealing account of Change C may be a private bank's fund (Task 5a). The private demand vault stays as safe as custody, no run on demand deposits is built, and DEC-144, 4a D1 and E1 and U9 stand.
2. **The player's dividends: taxed [User 2026-12-22].** They count with the realised gains in the yearly tax of Task 6a, at the rate households pay on theirs.

## Not in this package

Screens (Codex, client plan). Balancing. An order book, NPC trade across continents, a capital demand that rises with asset prices, rules on near-moneys (spec section 8). National credibility read from what is entrusted to the national bank (user 2026-12-22): written as section 5.1b of the 4c design (rules E1 to E9; joined into this branch on 2026-12-22). The third figure and its effect on the bond spread are the user's; the user approved E2 to E8 the same day, with what a holder owes the national bank taken off what it entrusts. Its build is Task 1A of the 4c plan, in package C1. It reads one thing from this plan: with `MAIN_NATIONAL` (Task 5a) the income of the player's company lands in national custody and is counted there (E6); a private vault or a fund as the dealing account adds nothing to it. Nothing in this plan waits for it.

## Review by Antigravity, 2026-12-22

An Antigravity worker, started through Orca, read this plan against its design and the code at `75d3e2f7` (its report is `.superpowers/sdd/unified-stock-market/agy-plan-review.md`, not tracked). Of its 33 findings 23 are on this plan: 10 blockers, 7 majors, 6 minors. The Planner checked the 10 blockers, majors 14, 15 and 17, and major 19 in part, against the code; what was checked held. Every finding is answered in the text above, marked **[Review 12-22]** where a rule was added or corrected. Three readings are the Planner's own:

- Finding 1 (Task 2 removes accessors that later tasks still call) was no blocker, since Step 3 of Task 2 has the builder fix every reader the compiler names; but what those readers do meanwhile was not stated, and now is.
- Finding 2 (one payee cannot be a nation's households) is met by exchanging first and paying locally (`bring_across`), not by a new payee type.
- Finding 30's line correction is not taken: `term.rs:353` is `fn eligible_buckets`, as the audit says. Its other half, which check `short_loan_room` reads, is taken.

Taken as given, not checked one by one against the code: findings 16, 18, 20 and 26 to 29. Task 0 re-checks every line number of this plan before the build.

## Self-review

- Spec coverage: U1-U3 Task 2; U4, U5, M3, M4 Task 3; U6, U9, K1-K4 the audit and Task 5 (K2's display in Task 7); U7, S1, S2, S4 Tasks 4 and 5; S3 Task 6; U8, D1 no rule added, K3 pinned in Task 8; M1, M2, M5, M6, P1-P5 Task 2 (P1's short term and P4's short interest in Task 4); section 6 Tasks 1, 2, 4, 6, 7, 8, 9; section 7 the table above.
- Names: `stock_premium(continent)`, `record_short`, `short_loan_room`, `credit_limit_at`, `fund_short_permille`, `seller`, `MAIN_NATIONAL`, `year_income`, `collect_share_income` are used with one meaning throughout.
- The user's decisions of 2026-12-22: Changes A and B Task 5; the private capital market Tasks 4 and 5; Change C with the fund Task 5a; the tax on share income with dividends Task 6a; all of them recorded by Task 8 Step 6.
- Read through again on 2026-12-22 after those decisions. What it changed: for a fund `player_account_in` gives the purse (it gave the fund's coin account, from which nothing of the player's may be paid); the version of `ShortTable` is raised in Task 4, where the meaning of `bank` changes; the proceeds of a far sale follow the dealing account; the file map and Task 8 Step 6 name what Tasks 5a and 6a touch.
- Revised on 2026-12-22 after the Antigravity review (see that section). Names that changed: `bring_across` replaces `pay_across`; `total_held`, `ShareIncomeView` and `share_income` are new; `pay_for_short` gains `r` and `dividend` in Task 5 and the seller in Task 6.

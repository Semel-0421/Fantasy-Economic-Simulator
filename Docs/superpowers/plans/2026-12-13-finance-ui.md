# Plan 4 UI Implementation Plan: bank counters and the money card

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **[User 12-16]** Tasks 2 to 5, 8 and the web parts of Tasks 6 and 7 are built in stage UI-M4 of `2026-12-15-ui-masterplan.md`. The engine parts stay in Plan 4 packages A6, B4 and C4. What the screens show, their texts, the review focus and the test cases below still hold. The bank tab, the framework-free panels, the file map and the stage gates are replaced by the UI-M4 brief, which must name each item it drops.

**Goal:** Give the web game a bank tab with a counter for every player command of Plans 4a and 4c, and a read-only money card for the facts of 4b and 4c.

**Architecture:** The plan has three stages, each built after the engine plan it shows. A stage first carries the engine's new view across the worker boundary (wasm view name, TypeScript schema, a sample written by the engine's fixture test). It then builds panels in the style the web already has: a function that returns `{ node, update(...) }`, DOM made with `el` and `button`, text from the catalogue, orders through `OrderActions`. The screens hold no rule: figures come from views and costs from `previewOrder`.

**Tech Stack:** TypeScript without a framework, Vite, Vitest (node), Playwright through Vitest for browser tests and captures, Rust `fes-wasm` for view names, `fes-sim` views.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-ui-design.md` (rule ids B, C, M, E, R). Draft layout: `Docs/superpowers/specs/2026-12-13-finance-ui-mockup.html`. Engine plans: `2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4c-credibility.md` in this folder.

## Global Constraints

- **[User 12-14]** `2026-12-14-plan4-execution.md` governs the order of work, the grouping of tasks into packages, the gates, the long tests and what is cut or moved. Where a line of this plan differs, that file holds.
- Stage order **[User 12-16]**: the table of lane U in `2026-12-14-plan4-execution.md`. A screen starts after the engine package that carries its view (A6, B4, C4).
- Web gates, run in `web/`: per package `npm run lint`; `npm run typecheck`; `npm test`. At the end of a stage also `npm run build`; `npm run deadcode`; `npm run dup`; `npm run test:ui`.
- The engine parts of Tasks 1, 6 and 7 (view name, sample, missing fields) are built in the engine packages A6, B4 and C4, under the engine package gate.
- Limits (GDD 05): a file at most 1,000 lines, a function at most 80 lines, no duplicated block of 100 tokens over 10 lines, no `eslint-disable` comment.
- Text (R1): every new string is a catalogue id, added to `web/src/i18n/en.ts` and to the 20 other catalogues in the same task. New ids start with `bank.` or `money.`. Parameters are `{arg1}`, `{arg2}`, as in the existing ids. No string is built by joining fragments. `tests/i18n.test.ts` passes with no fallback for a new id.
- No rule in the screens (spec section 2, R6): TypeScript works out no rate, price, fee, limit or eligibility. A figure that a screen needs and a view lacks is added to the view in the stage's bridge task.
- The fixed warnings of spec 4.2 (time deposit, fund, hoard) keep their meaning in every language. Their English text is given in the tasks.
- R2–R4: numbers through `formatNumber`; rates per year; controls at least 44 px high on phones, reachable by keyboard and labelled; a warning figure carries a word or a mark as well as its colour.
- The views are the structs of Plan 4a Task 11 (`PrivateBanksView`), Plan 4b Task 4 (`CoinageView`) and Plan 4c Task 6 (`CredibilityView`); this plan names their fields as written there. On the web a tuple is an array and an `Fx` is a raw number with 65,536 for 1.0. One helper, `percent(raw: number): string` in `bank_words.ts`, turns a raw rate into a percentage with one decimal (`0.036` gives `"3.6"`); `ratio(raw: number): string` gives two decimals (`"1.08"`).
- The layout is a draft (spec section 3): spacing, order inside a section and wording may change; no element the spec lists is dropped. A question for the user goes to the Planner.
- No new dependency. No in-game AI or network call.
- Commit by path (`git commit -- <paths>`); never `git add -A`; never stage `Packages/`, `ProjectSettings/`, `.serena/` or build output. A push needs Copilot's gate and the user's yes.

## Review Focus

1. The player stands where there is no counter (a road node, or mid-travel): the bank tab shows the heading, the purse line and one sentence, with no empty list and no error. Test in Task 2.
2. The player has no company: the national bank row is shown closed with its reason and cannot be opened. Test in Task 2.
3. An order the engine refuses (credit crunch, a bank under its capital floor, amount above the balance, households with no money for a share sale): the reason is shown, the form stays usable, and a share sale that was partly filled says how many were sold. Tests in Tasks 3 and 4.
4. Long words, right-to-left text and figures in the millions at 375 px width: no horizontal overflow in German, Arabic and Korean. Browser checks in Tasks 5, 6 and 8.
5. A save from before the stage, where the view does not exist: the tab or card says it is not available in this save and nothing throws. Tests in Tasks 2 and 6.

## File map

| File | Responsibility |
|---|---|
| `engine/fes-wasm/src/lib.rs` | View names `privateBanks`, `coinage`, `credibility` |
| `engine/fes-sim/src/views/private_banks.rs` and the 4b, 4c view files | Gain the fields of each bridge task's checklist that they lack |
| `engine/fes-sim/tests/web_fixtures.rs` | Writes one sample of each new view to `web/tests/fixtures/` |
| `web/src/sim/types.ts` | Schemas of the three views |
| `web/src/ui/tabs.ts`, `phone.ts`, `phone.css` | Tab `bank` |
| `web/src/ui/bank.ts` | Counter list, the opened counter, back control, `update` |
| `web/src/ui/bank_words.ts` | Pure functions: rows and words (tested in node) |
| `web/src/ui/bank_money.ts` | Sections: deposits, time deposits, loans, main bank |
| `web/src/ui/bank_invest.ts` | Sections: fund, bank shares, policy |
| `web/src/ui/bank_post.ts` | Section: money order |
| `web/src/ui/bank_hoard.ts` | Section: coin hoard (4c) |
| `web/src/ui/money_card.ts` | Money card and its pure functions |
| `web/src/ui/purse.ts`, `market.ts`, `reports.ts` | E1, E2, E3 |
| `web/src/main.ts` | Builds the panels, fetches the views in `refresh` |
| `web/src/i18n/*.ts` (21 catalogues) | New ids |
| `web/tests/ui/bank.test.ts`, `money_card.test.ts` | Node tests of the pure functions |
| `web/tests/e2e/bank.test.ts`, `web/vitest.ui.config.ts` | Browser tests and captures |

The builder may split a file further to stay under the limits.

## Shared names

```ts
// web/src/sim/types.ts: view names, also the names the wasm `view` call takes
'privateBanks'   // 4a PrivateBanksView
'coinage'        // 4b CoinageView
'credibility'    // 4c CredibilityView

// web/src/ui/bank_words.ts
export type CounterKind = 'national' | 'postal' | 'trade' | 'postOffice';
export interface CounterRow { kind: CounterKind; bank: number; open: boolean; title: string; detail: string; main: boolean }
export function counterRows(banks: Views['privateBanks'], purse: Views['purse'], money: Views['credibility'] | null): CounterRow[];
export function purseLine(purse: Views['purse'], banks: Views['privateBanks']): string;
export function costLine(before: Views['purse'], after: CommandPreview): string;
export function soldLine(asked: number, heldBefore: number, heldAfter: number): string | null;

// web/src/ui/bank.ts
export interface Section { node: HTMLDetailsElement; update(row: CounterRow, banks: Views['privateBanks'], purse: Views['purse']): void }
export function bankPanel(names: { node(n: number): string; nation(n: number): string }, actions: OrderActions):
  { node: HTMLElement; update(purse: Views['purse'], banks: Views['privateBanks'] | null, money: Views['credibility'] | null): void };

// web/src/ui/money_card.ts
export function moneyCard(names: { nation(n: number): string; continent(n: number): string }):
  { node: HTMLElement; update(purse: Views['purse'], coinage: Views['coinage'] | null, money: Views['credibility'] | null): void };
```

`OrderActions` (`preview`, `queue`, `ordered`) and `CommandPreview` are the existing ones in `web/src/ui/finance.ts` and `web/src/sim/types.ts`. Before the 4c stage, callers pass `null` for `money`.

---

## Stage UI-4a

### Task 1: Carry the banks view to the web

> **[User 12-14]** Done in engine package A6; no UI package of its own.

**Goal:** Let the web read the banks view without guessing its shape: the same shape on both sides, checked by a sample the engine writes. Done when `view('privateBanks')` returns the struct of Plan 4a Task 11 and the type test passes on a sample with no empty list.

Spec: R6.

**Files:**
- Modify: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`
- Create: `web/tests/fixtures/privateBanks.json` (written by `web_fixtures.rs`)

**Interfaces:**
- Consumes: 4a's `PrivateBanksView` and its view function.
- Produces: the wasm view `privateBanks`; `viewSchemas.privateBanks`; `Views['privateBanks']`.
- The view's shape is fixed in Plan 4a Task 11. If a field named there is missing from what 4a shipped, add it here on the engine side with its test.

- [ ] **Step 1: Failing tests.** In `web/`: add `privateBanks` to `viewSchemas` as an empty object schema, so that the existing loop in `tests/types.test.ts` fails on the missing fixture.
- [ ] **Step 2:** Run `npx vitest run tests/types.test.ts` in `web/`. Expected: FAIL.
- [ ] **Step 3: Implement.** Add `"privateBanks"` to the `match` in `WasmSim::view`. In `web_fixtures.rs` write the view from a world where the player holds a demand deposit, a time deposit, fund units, a bank share and a waiting money order, so that no list in the sample is empty. Write the schema in `types.ts` from that JSON.
- [ ] **Step 4:** Run the engine gates, the bench and the web gates. Expected: PASS. Commit.

### Task 2: The bank tab and the counter list

> **[User 12-16]** Tasks 2, 3 and 4: in UI-M4, after engine package A6.

**Goal:** Give the player one place that answers "what can I do with money here?". Done when the bank tab lists the counters of the player's node in a fixed order with the figures that let two banks be compared, says why a counter is closed, and says so plainly where there is none.

Spec: B1–B4, R3, R4. Review Focus 1, 2, 5.

**Files:**
- Create: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`
- Modify: `web/src/ui/tabs.ts`, `web/src/ui/phone.ts`, `web/src/ui/phone.css`, `web/src/main.ts`, `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: `Views['privateBanks']` (Task 1), `Views['purse']`.
- Produces: `CounterKind`, `CounterRow`, `counterRows`, `purseLine`, `bankPanel` as in Shared names. `Tab` gains `'bank'`, placed after `'finance'`; on phones it is hidden from the tab row and reached through "more", as `finance` and `log` are.
- `main.ts` fetches `game.view('privateBanks')`; an "Unknown view" error becomes `null`, as `legacyReportView` does for reports.

- [ ] **Step 1: Failing tests** in `bank.test.ts`. Each input is `tests/fixtures/privateBanks.json` with the named fields of `here` and `banks[]` set:
  - `lists the national, postal and trade counters in that order at a city`: `national_branch`, `postal_branch`, `trade_branch` true
  - `closes the national row with its reason without a company`: `national_open` false gives `open` false and `detail` is `"Open after you found a company · custody deposit, policy loans"`
  - `shows only the post office at a village`: only `post_office` true gives one row, `detail` is `"Money orders only"`
  - `gives no row where there is no counter`: `nation` −1
  - `marks the main bank`: the row whose `bank` equals `here.main_bank` has `main` true
  - `words a private bank row`: `terms` `[[26, 1442], [52, 2359], [104, 2621]]`, `loan_rate` 4522, `player.deposit` 3000 give `"Time deposit (52 weeks) about 3.6% a year · loans 6.9% a year · your deposits 3,000"` (the row quotes the 52-week term, or the longest term when there is none of 52 weeks)
  - `words the purse line`: local coins 12,400, `here.custody` 0, the banks' `player.deposit` 3,000 in sum and loans of 1,200 give `"Coins 12,400 · deposits 3,000 · loans 1,200"`
- [ ] **Step 2:** `npx vitest run tests/ui/bank.test.ts`. Expected: FAIL, the module does not exist.
- [ ] **Step 3: Implement.** `counterRows` and `purseLine` in `bank_words.ts`. `bankPanel` builds the heading (the node's name), the purse line and one button per row (B4); a closed row is a disabled button that still shows its reason. With no row it shows `"There is no bank or post office here."`; with `banks === null` it shows `"Banks are not available in this save."`. Opening a row replaces the list with an empty counter that has a back control; Tasks 3 and 4 fill it.
- [ ] **Step 4:** Run the web gates. Expected: PASS. Commit.

### Task 3: Deposits, time deposits, loans, main bank

**Goal:** Let the player keep, save and borrow money, and see what an order costs before sending it. Done when deposits, time deposits, loans and the main-bank choice work from the counter, each shows the cost from the engine's preview or the engine's reason for a refusal, and the time-deposit warning is on screen.

Spec: C1–C4, C10, C11. Review Focus 3.

**Files:**
- Create: `web/src/ui/bank_money.ts`, `web/tests/e2e/bank.test.ts`
- Modify: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`, `web/vitest.ui.config.ts` (add the new browser test to `include`), `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: `Section`, `CounterRow`, `OrderActions`; the commands as 4a ships them: `PrivateBankTransfer { bank, amount }`, `BankTransfer { amount }` (national custody), `OpenTermDeposit { bank, term_weeks, amount }`, `TakeLoan { lender, amount }`, `RepayLoan { lender, amount }`, `SetMainBank { nation, bank }`.
- Produces: `depositSection`, `termSection`, `loanSection`, `mainBankControl` (each returns a `Section`), `costLine`.
- Every section follows one path (C11): on input, call `actions.preview`; on `Error` show its message and keep the form; on `Ok` show `costLine` from `previewOrder`; the action button calls `actions.queue` and `actions.ordered`.
- Fixed words, English: `"You cannot take the money out before maturity. The rate is an estimate. Loan losses are shared by depositors."`

- [ ] **Step 1: Failing tests** in `bank.test.ts`:
  - `cost line reads the change in coins from the preview`: coins 12,400 before and 11,321 after give `"You pay 1,079 coins."`; 12,400 and 14,400 give `"You receive 2,000 coins."`
  - `cost line counts a payment from a deposit`: coins unchanged and deposits 3,000 to 2,500 give `"You pay 500 coins from your deposit."`
  - `term rows come from the view`: three rows for `terms` of 26, 52 and 104 weeks, two rows for two terms; `term_lent_permille` 740 gives the line `"74% of this bank's time deposits are out on loan."`
  - `a lender that is not lending shows its reason in place of the borrow button`: `lending` 1 gives `"This bank has stopped lending in the credit crunch."`, `lending` 2 gives `"This bank is under its capital floor and is not lending."`; `loan_room` 0 with `lending` 0 gives `"Your collateral allows no loan here."`
  - `an empty or zero amount leaves the action disabled`
- [ ] **Step 2:** `npx vitest run tests/ui/bank.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the four sections and `costLine`. The counter heading (C1) shows capital, money held for guarantees (trade bank) and the player's shares. The national counter has the deposit section (custody) and the loan section (policy loan) only.
- [ ] **Step 4: Browser test** `plays a deposit, a time deposit, a loan and a repayment` in `tests/e2e/bank.test.ts`, on the pattern of `tests/e2e/ui.test.ts` (build, preview server, Chromium, a fixture page under `tests/e2e/fixtures/`): at a city, put 500 into a demand deposit, open a 26-week time deposit of 500, borrow what the counter shows as allowed and repay it; where nothing is allowed, assert that the reason stands in place of the button. After each order assert the purse line. Run `npx vitest run --config vitest.ui.config.ts tests/e2e/bank.test.ts`. Expected: PASS.
- [ ] **Step 5:** Run the web gates. Expected: PASS. Commit.

### Task 4: Fund, money order, bank shares, policy

**Goal:** Let the player invest, send money and own a bank from the same counters. Done when fund units, money orders, bank shares and (for a controlling holder) the policy settings work, each counter shows exactly the sections of its kind, and a partly filled share sale says how many were sold.

Spec: C5, C6, C8, C9. Review Focus 3.

**Files:**
- Create: `web/src/ui/bank_invest.ts`, `web/src/ui/bank_post.ts`
- Modify: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: the commands `BuyFundUnits { bank, coins }`, `RedeemFundUnits { bank, units }`, `SendMoneyOrder { to_node, amount }`, `BuyBankShare { bank, count }`, `SellBankShare { bank, count }`, `SetBankPolicy { bank, policy }`.
- Produces: `fundSection`, `orderSection`, `shareSection`, `policySection`, `soldLine`.
- Which sections a counter has is the table of spec 4.2; a section the counter does not sell is not built.
- Fixed words, English: `"The value moves. Nothing is guaranteed."`

- [ ] **Step 1: Failing tests** in `bank.test.ts`:
  - `a counter has exactly the sections of its kind`: national 2, postal 7 (deposits, time deposits, loans, fund, money order, shares, main bank), trade 6 before 4c (deposits, time deposits, loans, fund, shares, main bank) or 7 with the policy section for a controlling holder, post office 1
  - `the policy section appears only above half of the shares`: `shares_outstanding` 10,000 with `player.shares` 5,000 gives none, 5,001 gives it, with each input limited by `policy_min` and `policy_max`
  - `the postal bank has no policy section at any holding`
  - `a share purchase above the view's limit is refused before it is sent`: `share_cap` 5,000 and `player.shares` 4,998 allow 2 and refuse 3
  - `words the holding as a part of the bank`: `player.shares` 1,200 of `shares_outstanding` 10,000 at `share_price` 550502 give `"You hold 1,200 of 10,000 shares (12.0%). A share costs 8.40."` A `right` of 240 at `right_price` 8.40 with the right lapsing next turn shows "You may buy 240 new shares at 8.40 until next turn." and a button that sends `TakeUpRight { issuer_kind, issuer, count: 240 }`; a `right` of 0 shows neither.
  - `words the last dividend`: `last_dividend` 1,260 and `player.last_dividend` 151 give `"Last quarter's dividend: 1,260 in all, 151 to you."`
  - `says how the share count changed this year`: `share_event` 1 gives `"This bank sold new shares this year. Your part of it is smaller."`; 2 gives `"This bank gave its holders new shares at no cost this year. Your part of it is unchanged."`; 3 gives `"This bank's shares were consolidated this year. Your part of it is unchanged."`; 4 gives `"This bank bought back and cancelled shares this year. Your part of it is larger."`; 5 gives `"This bank's shares were cancelled this year when its capital was gone."`; 0 gives no line
  - `a partly filled sale says how many were sold`: asked 10, held 30 before and 24 after give `"6 of 10 shares were sold. Households had no more money this week."`; held 20 after gives `null`
  - `a money order offers only the destinations the view gives`: the options are `here.order_destinations`, and the fee line reads `here.order_fee_permille` 10 as `"Fee 1.0%"`
  - `orders waiting name the node to collect them`
- [ ] **Step 2:** `npx vitest run tests/ui/bank.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the four sections on the path of Task 3. The share section remembers the last sale it sent and shows `soldLine` at the next `update`. The policy section shows the four settings of 4a O4 as inputs limited to the view's bounds.
- [ ] **Step 4: Browser test** `buys fund units and sends a money order`, added to `tests/e2e/bank.test.ts`. Expected: PASS.
- [ ] **Step 5:** Run the web gates. Expected: PASS. Commit.

### Task 5: Purse, market, and the stage gate

> **[User 12-16]** In UI-M4, after engine package A6.

**Goal:** Make the purse and the market agree with the new accounts, and put the real screens in front of the user. Done when the purse lists holdings by bank, paying from a deposit names the bank, the captures are with the user and what the user asked for is applied.

Spec: E1, E2, E4, E5, section 7. Review Focus 4.

**Files:**
- Modify: `web/src/ui/purse.ts`, `web/src/ui/market.ts`, `web/src/ui/finance.ts`, `web/src/ui/reports.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: `Views['privateBanks']`; `Views['shares']`, whose holdings carry `outstanding` and `change` after Plan 4a Task 10A; the event `ShareCountChanged` with `player_coins`; `Views['companyFilings']` with `quarterly_share_changes` and the balance's `outside_equity`. The holdings also carry `right` and `right_price`, and a filing's write-off row `short_realised` (4a K4a, K9a); the command `TakeUpRight { issuer_kind, issuer, count }`.
- Produces: `pursePanel(...).update(purse, banks)` with rows per bank; the market's "pay from deposit" label names the paying bank.

- [ ] **Step 1: Failing tests:** `purse lists deposits by bank, time deposits, fund units at value and loans by lender`; `purse totals are unchanged by the new rows`; `pay from deposit names the bank`; `pay from deposit is absent where that bank has no branch`. For the exchange list: `a holding shows its part of the company` (`count` 12 of `outstanding` 120 gives `"12 of 120 shares (10.0%)"`); `a holding says how the share count changed this year` (`change` 1 gives `"This company sold new shares this year. Your part of it is smaller."`, 2 `"This company gave its holders new shares at no cost this year. Your part of it is unchanged."`, 3 `"This company's shares were consolidated this year. Your part of it is unchanged."`, 4 `"This company bought back and cancelled shares this year. Your part of it is larger."`, 0 no line). For the log: `a write-off tells what the player was paid` (`ShareCountChanged` with `change` 5 and `player_coins` 100 gives `"The shares of this company were cancelled in its bankruptcy. You were paid 100."`; `player_coins` −120 gives `"The shares you sold short were cancelled in the company's bankruptcy. You paid 120 to close the sale."`). For the filings: `a filing lists the quarter's share changes` (a row with `change` 5, `proceeds` 3,000, `loan_repaid` 2,000, `residual` 1,000, `holders_loss` 7,480, `short_shares` 10 and `short_gain` 680 shows each figure under its heading); `a filing shows the outside holders' part beside equity`. For the rights: an exchange holding with `right` 2 and `right_price` 60 shows "You may buy 2 new shares at 60 until next turn." and the same button. In a write-off row of a filing `short_realised` 830 is shown as "Realised by the short seller: 830".
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Captures.** In `tests/e2e/bank.test.ts`, `captures the 4a screens`: the counter list at a city and at a village, the postal, trade and national counters, and the purse; at 1280×800 and 375×812; in `en` and `ko` (`localStorage['fes-lang']`); saved to `test-results/bank/4a-<screen>-<lang>-<width>.png`. In `de` and `ar` at 375×812 assert no horizontal overflow, as `screen()` in `ui.test.ts` does.
- [ ] **Step 5:** Run the web gates and `npm run test:ui`. Expected: PASS.
- [ ] **Step 6: User gate.** Hand the captures to the Planner, who shows them to the user. Apply what the user asks and repeat Steps 4 and 5.
- [ ] **Step 7:** Copilot's pre-push gate. Commit. Push only with the user's yes.

---

## Stage UI-4b

### Task 6: The money card

> **[User 12-16]** Web part in UI-M4. The engine files of this task are done in package B4.

**Goal:** Show the player why prices move: how much money there is against the path it may follow. Done when the money card shows supply and path target for the player's continent, says when supply is over the path, lists each nation's bullion and last mint, and the user has seen the captures.

Spec: M2, M3 (fineness left for 4c; bullion and coins minted here), M5, R6. Review Focus 4, 5.

**Files:**
- Modify: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/reports.ts` or `web/src/main.ts` (the card sits in the finance tab beside the reports), `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- Create: `web/src/ui/money_card.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/fixtures/coinage.json` (written by `web_fixtures.rs`)

**Interfaces:**
- Consumes: 4b's `CoinageView`: per continent `path_target`, `coin_supply`, `gap` (target − supply), `issued`; per nation `nation`, `continent`, `bullion_solith`, `bullion_argen`, `bullion_target`, `struck_solith`, `struck_argen`, `minted_coins`.
- Produces: the wasm view `coinage`; `viewSchemas.coinage`; `moneyCard` as in Shared names; pure functions `supplyLine(continent)`, `overPathLine(continent): string | null`, `nationRows(coinage, money, continent)`.

- [ ] **Step 1: Failing tests** in `money_card.test.ts`:
  - `words supply and path`: `"Supply 5,720,000 · path target 5,300,000"`
  - `supply under the path has no warning line`: `overPathLine` is `null` when `gap` is 0 or more
  - `supply over the path says so`: `gap` −420,000 gives `"Supply is 420,000 over the path. No standard coin is minted until it is back under."`
  - `rows are the nations of the player's continent only`
  - `a row shows solith and argen bullion and the coins minted at the last mint`
  - `a missing view says so`: with `coinage === null` the card's text is `"Money figures are not available in this save."`
- [ ] **Step 2:** Run them and `tests/types.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement.** The bridge as in Task 1 (view name, fixture, schema). The card: heading with the continent's name, the supply bar with the path target marked, `supplyLine`, `overPathLine` in the warning colour with its words, and the nation table. `main.ts` fetches `coinage`; an "Unknown view" error becomes `null`.
- [ ] **Step 4: Captures.** `captures the 4b money card` in `tests/e2e/bank.test.ts`, with the widths, languages and overflow checks of Task 5 Step 4, saved as `test-results/bank/4b-money-<lang>-<width>.png`.
- [ ] **Step 5:** Run the engine gates, the bench, the web gates and `npm run test:ui`. Expected: PASS.
- [ ] **Step 6: User gate**, as Task 5 Step 6.
- [ ] **Step 7:** Copilot's pre-push gate. Commit. Push only with the user's yes.

---

## Stage UI-4c

### Task 7: The coin hoard

> **[User 12-16]** Tasks 7 (web part) and 8: in UI-M4. The engine files of this task are done in package C4.

**Goal:** Let the player protect savings from a debasement, with the price and the risk in view. Done when the trade counter sells and buys back hoard coin, shows the premium, the risk mark-up with its words and the fee, takes the cost from the engine's preview, and the purse shows the hoard at this year's value.

Spec: C7, the premium in B2, R4, R6. Review Focus 3.

**Files:**
- Modify: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- Create: `web/src/ui/bank_hoard.ts`, `web/tests/fixtures/credibility.json` (written by `web_fixtures.rs`)

**Interfaces:**
- Consumes: 4c's `CredibilityView { nations, continents, player_hoards }`; the commands `BuyHoard { bank, coins }` and `SellHoard { bank, issuer, fineness, coins }`.
- Produces: the wasm view `credibility`; `viewSchemas.credibility`; `hoardSection`; `counterRows` adds the premium to the trade bank's row when `money` is given.
- The view's shape is fixed in Plan 4c Task 6. If a field named there is missing from what 4c shipped, add it here on the engine side with its test.
- Fixed words, English: `"A hoard earns nothing."` and `"Risk mark-up +{arg1}%: a debasement is near."`

- [ ] **Step 1: Failing tests** in `bank.test.ts`:
  - `the trade bank's row shows the premium`: `standard_premium` 70779 for the player's continent makes the detail end with `" · standard coin premium 1.08"`
  - `only the trade counter has the hoard section`
  - `the risk line appears only with the mark-up and carries its words`: `risk_markup` true and `risk_permille` 100 give `"Risk mark-up +10%: a debasement is near."`; `risk_markup` false gives no line
  - `hoard rows show this year's selling value from the view`: a row of 400 coins with `value` 432 reads 432
  - `the cost of a purchase is the preview's change in coins`
- [ ] **Step 2:** Run them and `tests/types.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the bridge as in Task 1 and the section on the path of Task 3. `pursePanel(...).update` takes `money` as a third argument and the purse (E1) gains the hoard at this year's value.
- [ ] **Step 4: Browser test** `buys and sells a hoard`, added to `tests/e2e/bank.test.ts`. Expected: PASS.
- [ ] **Step 5:** Run the engine gates, the bench and the web gates. Expected: PASS. Commit.

### Task 8: Money card for 4c, money news, and the stage gate

**Goal:** Show the player whose money is failing and why, and let them find the news about it. Done when the money card shows the standard coin, quality and trust, each nation's fineness and two reputations with a word beside every warning, what is happening now, and the newspaper can be narrowed to the six kinds of money news; the user has seen the captures.

Spec: M1, M3 (fineness, coin credibility, fiscal credit), M4, E3, section 7. Review Focus 4.

**Files:**
- Modify: `web/src/ui/money_card.ts`, `web/src/ui/reports.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: `Views['credibility']` (Task 7); the six article kinds of 4c Task 6: `Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`.
- Produces:

```ts
export function headRows(money: Views['credibility'], continent: number): { label: string; value: string; warn: boolean }[];  // M1
export function happeningRows(money: Views['credibility'], continent: number): { mark: string; text: string }[];             // M4
export const MONEY_NEWS: readonly string[];                                                                                   // the six kinds
export function moneyNews(articles: Issue['articles']): Issue['articles'];                                                   // E3
```

- [ ] **Step 1: Failing tests** in `money_card.test.ts`:
  - `the head shows the standard coin, quality and trust`
  - `a figure under 1.0 is marked as a warning and has a word beside it`: `quality` 60948 reads `"0.93"` with `warn` true and the word `"weak"`; 65536 reads `"1.00"` with `warn` false
  - `a clean-record bonus is marked as good`: `bonus` above 0 marks the nation's coin credibility as good
  - `happening now lists emergencies with their year, this year's debasements and recoinages under way`: `emergency_kind` 1 with `emergency_year` 2 gives the mark `"War"` and a text that ends `"year 2"`; `debased_this_year` and `recoining` give one row each
  - `nothing happening says so`: `"Nothing out of the ordinary."`
  - `the filter keeps exactly the six kinds`
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3: Implement.** The nation table gains fineness, coin credibility and fiscal credit. The newspaper card gains a "money news" switch that shows `moneyNews` of the chosen issue.
- [ ] **Step 4: Captures.** `captures the 4c screens`: the trade counter with the hoard section open, the money card, the newspaper with the filter on; widths, languages and overflow checks as Task 5 Step 4; saved as `test-results/bank/4c-<screen>-<lang>-<width>.png`.
- [ ] **Step 5:** Run the web gates and `npm run test:ui`. Expected: PASS.
- [ ] **Step 6: User gate**, as Task 5 Step 6.
- [ ] **Step 7:** Copilot's pre-push gate. Commit. Push only with the user's yes.

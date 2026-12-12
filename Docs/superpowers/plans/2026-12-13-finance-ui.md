# Plan 4 UI Implementation Plan: bank counters and the money card

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the web game a bank tab with a counter for every player command of Plans 4a and 4c, and a read-only money card for the facts of 4b and 4c.

**Architecture:** The plan has three stages, each built after the engine plan it shows. A stage first carries the engine's new view across the worker boundary (wasm view name, TypeScript schema, a sample written by the engine's fixture test). It then builds panels in the style the web already has: a function that returns `{ node, update(...) }`, DOM made with `el` and `button`, text from the catalogue, orders through `OrderActions`. The screens hold no rule: figures come from views and costs from `previewOrder`.

**Tech Stack:** TypeScript without a framework, Vite, Vitest (node), Playwright through Vitest for browser tests and captures, Rust `fes-wasm` for view names, `fes-sim` views.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-ui-design.md` (rule ids B, C, M, E, R). Draft layout: `Docs/superpowers/specs/2026-12-13-finance-ui-mockup.html`. Engine plans: `2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4c-credibility.md` in this folder.

## Global Constraints

- Stage order: UI-4a (Tasks 1–5) starts when Plan 4a's last task is done and reviewed; UI-4b (Task 6) after Plan 4b; UI-4c (Tasks 7–8) after Plan 4c. Each stage branches from the commit that holds its finished engine plan.
- Web gates for every task, run in `web/`: `npm run lint`; `npm run typecheck`; `npm test`; `npm run build`; `npm run deadcode`; `npm run dup`. The last task of a stage also runs `npm run test:ui`.
- A task that touches `engine/` also runs the engine gates of the engine plans (`cargo fmt --check`; clippy with no diagnostic beyond the known baseline list; `cargo test --all-features` with no failure beyond the known baseline list) and the turn bench of agent rules 16.
- Limits (GDD 05): a file at most 1,000 lines, a function at most 80 lines, no duplicated block of 100 tokens over 10 lines, no `eslint-disable` comment.
- Text (R1): every new string is a catalogue id, added to `web/src/i18n/en.ts` and to the 20 other catalogues in the same task. New ids start with `bank.` or `money.`. Parameters are `{arg1}`, `{arg2}`, as in the existing ids. No string is built by joining fragments. `tests/i18n.test.ts` passes with no fallback for a new id.
- No rule in the screens (spec section 2, R6): TypeScript works out no rate, price, fee, limit or eligibility. A figure that a screen needs and a view lacks is added to the view in the stage's bridge task.
- The fixed warnings of spec 4.2 (time deposit, fund, hoard) keep their meaning in every language. Their English text is given in the tasks.
- R2–R4: numbers through `formatNumber`; rates per year; controls at least 44 px high on phones, reachable by keyboard and labelled; a warning figure carries a word or a mark as well as its colour.
- The view field names are fixed by the engine plans' builds, not by this plan. Tests here name the behaviour and the exact words; the builder takes inputs from the fixture JSON the bridge task writes.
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

Spec: R6, and every figure of 4.1 and 4.2.

**Files:**
- Modify: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/src/views/private_banks.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `engine/fes-sim/tests/private_banks_views.rs`, `web/src/sim/types.ts`
- Create: `web/tests/fixtures/privateBanks.json` (written by `web_fixtures.rs`)

**Interfaces:**
- Consumes: 4a's `PrivateBanksView` and its view function.
- Produces: the wasm view `privateBanks`; `viewSchemas.privateBanks`; `Views['privateBanks']`.
- Checklist. The view must give each of these as a field; add what 4a did not ship:
  - for the player's node: which counters are there (national branch, postal branch, post office, trade branch), whether national custody is open to the player (4a O5), the player's main bank in this nation (4a D4), and the bank whose deposit can pay for goods here (4a D5, none when there is none);
  - for the national bank here: the player's custody balance, the policy loan rate and what can be lent;
  - per private bank: capital; money held for guarantees; loan rate; whether it is lending or the reason it is not (credit crunch, under its capital floor); how much the player's collateral allows; per term the advertised rate and the share now out on loan; fund unit value and yearly fee; share price, last dividend per share and the most shares the player may hold; the policy settings with their bounds; the money-order fee and the nodes an order can be sent to from here;
  - for the player per bank: demand deposit, open time deposits with maturity week, fund units and their value, shares, money orders waiting with the node to collect them.

- [ ] **Step 1: Failing tests.** In `private_banks_views.rs`: `here_lists_the_counters_of_the_players_node` (a city gives national, postal, post office and trade; a village gives the post office only), `national_custody_opens_with_a_company` (false at the start, true after `FoundCompany`). In `web/`: add `privateBanks` to `viewSchemas` as an empty object schema, so that the existing loop in `tests/types.test.ts` fails on the missing fixture.
- [ ] **Step 2:** Run `cargo test --all-features --test private_banks_views` in `engine/` and `npx vitest run tests/types.test.ts` in `web/`. Expected: FAIL.
- [ ] **Step 3: Implement.** Add the missing checklist fields to the view. Add `"privateBanks"` to the `match` in `WasmSim::view`. In `web_fixtures.rs` write the view from a world where the player holds a demand deposit, a time deposit, fund units, a bank share and a waiting money order, so that no list in the sample is empty. Write the schema in `types.ts` from that JSON.
- [ ] **Step 4:** Run the engine gates, the bench and the web gates. Expected: PASS. Commit.

### Task 2: The bank tab and the counter list

Spec: B1–B4, R3, R4. Review Focus 1, 2, 5.

**Files:**
- Create: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`
- Modify: `web/src/ui/tabs.ts`, `web/src/ui/phone.ts`, `web/src/ui/phone.css`, `web/src/main.ts`, `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: `Views['privateBanks']` (Task 1), `Views['purse']`.
- Produces: `CounterKind`, `CounterRow`, `counterRows`, `purseLine`, `bankPanel` as in Shared names. `Tab` gains `'bank'`, placed after `'finance'`; on phones it is hidden from the tab row and reached through "more", as `finance` and `log` are.
- `main.ts` fetches `game.view('privateBanks')`; an "Unknown view" error becomes `null`, as `legacyReportView` does for reports.

- [ ] **Step 1: Failing tests** in `bank.test.ts`, with inputs taken from `tests/fixtures/privateBanks.json`:
  - `lists the national, postal and trade counters in that order at a city`
  - `closes the national row with its reason without a company`: `open` is false and `detail` is `"Open after you found a company · custody deposit, policy loans"`
  - `shows only the post office at a village`: one row, `detail` is `"Money orders only"`
  - `gives no row where there is no counter`
  - `marks the main bank`
  - `words a private bank row`: `"Time deposit (52 weeks) about 3.6% a year · loans 6.9% a year · your deposits 3,000"`
  - `words the purse line`: `"Coins 12,400 · deposits 3,000 · loans 1,200"`
- [ ] **Step 2:** `npx vitest run tests/ui/bank.test.ts`. Expected: FAIL, the module does not exist.
- [ ] **Step 3: Implement.** `counterRows` and `purseLine` in `bank_words.ts`. `bankPanel` builds the heading (the node's name), the purse line and one button per row (B4); a closed row is a disabled button that still shows its reason. With no row it shows `"There is no bank or post office here."`; with `banks === null` it shows `"Banks are not available in this save."`. Opening a row replaces the list with an empty counter that has a back control; Tasks 3 and 4 fill it.
- [ ] **Step 4:** Run the web gates. Expected: PASS. Commit.

### Task 3: Deposits, time deposits, loans, main bank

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
  - `term rows come from the view`: three rows for a view with terms 26, 52 and 104, two rows for a view with two terms
  - `a lender that is not lending shows its reason in place of the borrow button`
  - `an empty or zero amount leaves the action disabled`
- [ ] **Step 2:** `npx vitest run tests/ui/bank.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the four sections and `costLine`. The counter heading (C1) shows capital, money held for guarantees (trade bank) and the player's shares. The national counter has the deposit section (custody) and the loan section (policy loan) only.
- [ ] **Step 4: Browser test** `plays a deposit, a time deposit, a loan and a repayment` in `tests/e2e/bank.test.ts`, on the pattern of `tests/e2e/ui.test.ts` (build, preview server, Chromium, a fixture page under `tests/e2e/fixtures/`): at a city, put 500 into a demand deposit, open a 26-week time deposit of 500, borrow what the counter shows as allowed and repay it; where nothing is allowed, assert that the reason stands in place of the button. After each order assert the purse line. Run `npx vitest run --config vitest.ui.config.ts tests/e2e/bank.test.ts`. Expected: PASS.
- [ ] **Step 5:** Run the web gates. Expected: PASS. Commit.

### Task 4: Fund, money order, bank shares, policy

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
  - `the policy section appears only above 50 shares`
  - `the postal bank has no policy section at any holding`
  - `a share purchase above the view's limit is refused before it is sent`
  - `a partly filled sale says how many were sold`: asked 10, held 30 before and 24 after give `"6 of 10 shares were sold. Households had no more money this week."`; held 20 after gives `null`
  - `a money order offers only the destinations the view gives`
  - `orders waiting name the node to collect them`
- [ ] **Step 2:** `npx vitest run tests/ui/bank.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the four sections on the path of Task 3. The share section remembers the last sale it sent and shows `soldLine` at the next `update`. The policy section shows the four settings of 4a O4 as inputs limited to the view's bounds.
- [ ] **Step 4: Browser test** `buys fund units and sends a money order`, added to `tests/e2e/bank.test.ts`. Expected: PASS.
- [ ] **Step 5:** Run the web gates. Expected: PASS. Commit.

### Task 5: Purse, market, and the stage gate

Spec: E1, E2, section 7. Review Focus 4.

**Files:**
- Modify: `web/src/ui/purse.ts`, `web/src/ui/market.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**Interfaces:**
- Consumes: `Views['privateBanks']`.
- Produces: `pursePanel(...).update(purse, banks)` with rows per bank; the market's "pay from deposit" label names the paying bank.

- [ ] **Step 1: Failing tests:** `purse lists deposits by bank, time deposits, fund units at value and loans by lender`; `purse totals are unchanged by the new rows`; `pay from deposit names the bank`; `pay from deposit is absent where that bank has no branch`.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Captures.** In `tests/e2e/bank.test.ts`, `captures the 4a screens`: the counter list at a city and at a village, the postal, trade and national counters, and the purse; at 1280×800 and 375×812; in `en` and `ko` (`localStorage['fes-lang']`); saved to `test-results/bank/4a-<screen>-<lang>-<width>.png`. In `de` and `ar` at 375×812 assert no horizontal overflow, as `screen()` in `ui.test.ts` does.
- [ ] **Step 5:** Run the web gates and `npm run test:ui`. Expected: PASS.
- [ ] **Step 6: User gate.** Hand the captures to the Planner, who shows them to the user. Apply what the user asks and repeat Steps 4 and 5.
- [ ] **Step 7:** Copilot's pre-push gate. Commit. Push only with the user's yes.

---

## Stage UI-4b

### Task 6: The money card

Spec: M2, M3 (fineness left for 4c; bullion and coins minted here), M5, R6. Review Focus 4, 5.

**Files:**
- Modify: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/reports.ts` or `web/src/main.ts` (the card sits in the finance tab beside the reports), `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- Create: `web/src/ui/money_card.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/fixtures/coinage.json` (written by `web_fixtures.rs`)

**Interfaces:**
- Consumes: 4b's `CoinageView`: per continent `path_target`, `coin_supply`, `gap` (target − supply), `issued`; per nation `nation`, `continent`, `bullion_gold`, `bullion_silver`, `minted_coins`, and the deposit and mined figures.
- Produces: the wasm view `coinage`; `viewSchemas.coinage`; `moneyCard` as in Shared names; pure functions `supplyLine(continent)`, `overPathLine(continent): string | null`, `nationRows(coinage, money, continent)`.

- [ ] **Step 1: Failing tests** in `money_card.test.ts`:
  - `words supply and path`: `"Supply 5,720,000 · path target 5,300,000"`
  - `supply under the path has no warning line`: `overPathLine` is `null` when `gap` is 0 or more
  - `supply over the path says so`: `gap` −420,000 gives `"Supply is 420,000 over the path. No standard coin is minted until it is back under."`
  - `rows are the nations of the player's continent only`
  - `a row shows gold and silver bullion and the coins minted at the last mint`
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

Spec: C7, the premium in B2, R4, R6. Review Focus 3.

**Files:**
- Modify: `engine/fes-wasm/src/lib.rs`, the 4c view file, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- Create: `web/src/ui/bank_hoard.ts`, `web/tests/fixtures/credibility.json` (written by `web_fixtures.rs`)

**Interfaces:**
- Consumes: 4c's `CredibilityView { nations, continents, player_hoards }`; the commands `BuyHoard { bank, coins }` and `SellHoard { bank, issuer, fineness, coins }`.
- Produces: the wasm view `credibility`; `viewSchemas.credibility`; `hoardSection`; `counterRows` adds the premium to the trade bank's row when `money` is given.
- Checklist. The view must give, per continent: the standard coin (issuer and fineness), its premium this year, the risk mark-up in force (0 when none) and the hoard fee; per hoard row of the player: issuer, fineness, coins, and this year's selling value. Add what 4c did not ship.
- Fixed words, English: `"A hoard earns nothing."` and `"Risk mark-up +{arg1}%: a debasement is near."`

- [ ] **Step 1: Failing tests** in `bank.test.ts`:
  - `the trade bank's row shows the premium`: the detail ends with `" · standard coin premium 1.08"`
  - `only the trade counter has the hoard section`
  - `the risk line appears only above zero and carries its words`
  - `hoard rows show this year's selling value from the view`
  - `the cost of a purchase is the preview's change in coins`
- [ ] **Step 2:** Run them and `tests/types.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the bridge as in Task 1 and the section on the path of Task 3. `pursePanel(...).update` takes `money` as a third argument and the purse (E1) gains the hoard at this year's value.
- [ ] **Step 4: Browser test** `buys and sells a hoard`, added to `tests/e2e/bank.test.ts`. Expected: PASS.
- [ ] **Step 5:** Run the engine gates, the bench and the web gates. Expected: PASS. Commit.

### Task 8: Money card for 4c, money news, and the stage gate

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
  - `a figure under 1.0 is marked as a warning and has a word beside it`
  - `a clean-record bonus is marked as good`
  - `happening now lists emergencies with their year, this year's debasements and recoinages under way`
  - `nothing happening says so`: `"Nothing out of the ordinary."`
  - `the filter keeps exactly the six kinds`
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3: Implement.** The nation table gains fineness, coin credibility and fiscal credit. The newspaper card gains a "money news" switch that shows `moneyNews` of the chosen issue.
- [ ] **Step 4: Captures.** `captures the 4c screens`: the trade counter with the hoard section open, the money card, the newspaper with the filter on; widths, languages and overflow checks as Task 5 Step 4; saved as `test-results/bank/4c-<screen>-<lang>-<width>.png`.
- [ ] **Step 5:** Run the web gates and `npm run test:ui`. Expected: PASS.
- [ ] **Step 6: User gate**, as Task 5 Step 6.
- [ ] **Step 7:** Copilot's pre-push gate. Commit. Push only with the user's yes.

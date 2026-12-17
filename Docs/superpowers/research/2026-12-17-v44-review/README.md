# V44 Frontend Review: Backend Comparison and Notes for the Frontend (2026-12-17)

[한국어](README.ko.md)

## 0. Scope and method

- **Subject.** `Tools/v44/` (frontend) and `Docs/superpowers/research/v44/` (play verification material) at `origin/codex/v44-backend-review` `872c16b`. Reference only. Not to be merged.
- **Engine compared against.** The current backend work branch `claude/relaxed-gates-83gt3t` `432a4a8`. V44 builds the engine from backup commit `737cc8c` to WASM and uses that.
- **Method.** Code and material were read only. V44's WASM preparation (`prepare.cjs`) and its check scripts were not run. The official development environment is Steam-only Rust + Tauri. WASM only reproduces the old experimental build, so it is not restored or maintained.
- **Tags.** 〔checked〕 means this review compared the files directly. 〔evidence〕 means it rests on V44 material or scripts. 〔inferred〕 means a judgment that was not verified.

## 1. Summary

1. **The public engine surface V44 uses is the same as the current engine.** 〔checked〕 `fes-wasm/src/lib.rs`, `fes-sim/src/views.rs` and `commands/player_command.rs` did not change between `737cc8c` and `432a4a8`. The 39 commands and the view names are unchanged, so the screens can be moved to native.
2. **Internal behavior and numbers changed a lot.** About 280 files changed (inventory cost, brokerage, settlement, statistics, resale and more). Numbers recorded in V44 (for example the facility 28 purchase at 9,645 G) are not valid on the current engine. The scenarios must be reproduced again on the new engine.
3. **V44's own view `binding/operations.rs` most likely does not compile on the current engine.** 〔checked〕 `holder`, `good` and `quantity` of `CargoTable` became private (`agents/cargo.rs:17-19`), and `operations.rs:76` reads these fields directly. It must be rebuilt on an official view.
4. **Only some features have a verified success path.** Of the 39 commands, about 10 have their success asserted. The rest are verified only up to preview, rejection or opening the screen (section 2).
5. **The backend must provide some things first.** Stable rejection reason codes, per-fill records with cost, a date format, travel cost attribution, and a holdings view. Without them V44 substitutes English text matching and client-side calculation (section 5).

## 2. Features players can use 〔evidence〕

Status: **checked** = the check script asserts the result. **conditional** = asserts only when the preview is allowed, or only records. **preview** = up to the preview. **rejected** = up to an eligibility rejection. **entry** = the screen only opens. **locked** = the button is disabled.

| Area | Checked | Conditional | Preview, rejected, entry, locked |
|---|---|---|---|
| Company and facility | Found company, buy facility (scenario 3 only), operating mode, set delivery request | Move operating funds, expand facility (stage 1 to 2) | Auction bid (entry), disclosure adjustment (entry), industry switch (entry), warehouse in/out (entry) |
| Land and infrastructure | | Buy and sell land | Road paving (preview), policy lobbying (preview) |
| Guild and fleet | | Join guild | Guild warehouse (entry), fleet share buy and sell (entry), buy ship (rejected), sell ship (entry) |
| Investment and finance | Buy stock, buy government bond, deposit and withdraw, loan | | Sell stock, sell bond, repay loan, license (entry); currency exchange (rejected); short-selling license (rejected); short sale and cover (entry) |
| Trade and travel | Buy, consign, travel (preview and choice recovery) | Sell (only the first sale in the scenario; blind run C has 0 sales) | Consignment recall (entry), accept delivery request (entry) |
| Other | Save and load (free mode only) | | Newspaper, statistics, disclosure (entry); talent hiring and world ranking (locked) |

Notes:
- The run logs of the 15 old commands (`check3.log`, `bankcheck.log`, `story2.log`) are not on this branch. Their status relies on the description in `evidence/ux-v43/REPORT.md`.
- The conditional assertions (land, expansion, operating funds, guild) pass silently when the preview is rejected.

## 3. Unconnected features and parts the screen imitates

### 3.1 Features the engine lacks (the screen locks or empties them)

| Feature | Design source | Status |
|---|---|---|
| Personal talent hiring and training | V44 company.md | No command or view. The engine's hiring is only an NPC aggregate |
| World ranking, collapse judgment | DEC-063, SYS_PROGRESSION | Not implemented (P14) |
| Delegation (steward, caravan hire, standing orders) | DEC-064, SYS_AUTOMATION | Not implemented, no plan. Only facility operating mode exists |
| Private and postal banks, lender choice, term deposits | Plan 4a | Not implemented. `TakeLoan { amount }` has no lender |
| Coin minting, precious metals, credibility and hoarding | Plan 4b, 4m, 4c | Not implemented. The old lobby minting policy is still accepted (conflicts with 4b R4) |
| Seasons, manor, patronage | Seasons, manor and patronage plan | Not implemented. Planned as a stage inside Plan 4 |
| Purchase limits (currency, source, maximum spend) | UI-M0 §3 | Not implemented. `BuyGoods` has no limit |

### 3.2 Where the screen imitates engine data 〔evidence〕

- **Ledger and price history.** The client builds them from the weeks it has seen (`game43.js:60-62`, `finance43.js:160-166`). They are not engine records.
- **Cash change on arrival.** It is only the difference between two records, not freight (`game43.js:92`).
- **Date.** The HUD and the graph use different formulas (`game43.js:56`, `finance43.js:164`). Year 2 week 27 shows as 79, and year 3 week 27 shows as 131.
- **Hardcoded constants:**
  - Bond unit 100, license term 1 year, license product list, short-selling license kinds [0,2]
  - 4 grades per product assumed (`id/4`), a formula to derive the country id, price as `floor(price/65536)`
- **"다음 주에 처리됩니다" ("Handled next week").** The same fixed text is used for every order (`business.js:123`, `game43.js:34`).
- **Bank branch detection.** It is decided by matching the English error sentence `'There is no bank branch here.'` (`engine43.js:11`).
- **Events.** Only 13 kinds are passed to the screen. Auction and disclosure events are silently dropped (`engine43.js:30`).
- **Map coordinates and terrain.** They are synthetic. The screen shows "실제 거리와 다름" ("differs from real distance").

### 3.3 English and untranslated text shown 〔evidence〕

- **Engine errors.** Only about 55 sentences are translated. All other rejection reasons are shown in English (`game43.js:18`). An empty-cart rejection was shown in English in real play.
- **Values shown raw:**
  - Raw keys and JSON in the ledger fallback rows
  - Raw `kind`, `tone` and `subject` in the newspaper
  - Raw data arrays in statistics
- **Mixed notation.** Money units are mixed between "G" and "코인" ("coin"). Town name translation depends on string replacement.
- **Dialogs.** The browser default `alert` and `confirm` are used.

## 4. Differences between the design and the real engine 〔checked, evidence〕

1. **When an order fills.**
   - The engine applies an order in the command phase of the next turn. It recalculates quantity and price then, so the filled amount can be less than the ordered amount (`simulation.rs:140`, `commands/trade.rs:140-205`).
   - V44 and UI-M0 treat "settle next week" as a fixed rule. DEC-113 ("handle immediately") and the V41 memo want repeated trades in the same week.
   - Stocks and bonds also use the price at the time of application. **The owner must decide.**
2. **Travel.**
   - The engine arrives automatically on the arrival turn and rejects trades while traveling (`trade.rs:53`).
   - The design memo wants weekly movement and waiting. This is a design question, not a defect.
3. **Calendar.** The engine gives only the raw turn and has no date format. Zero-based year and week are in `clock.rs`. The seasons plan will add a calendar.
4. **Error text.** `CommandResult::Error(String)` is free English text. There is no reason code, so changing one phrase silently breaks the screen.
5. **National bank company condition.** 4a O5 requires a company to use the national bank, but `bank.rs` has no such condition.
6. **Loading.**
   - The current engine rejects saves with a different data hash or with old-format sections (such as combined cash). It also does not accept scenario saves (`simulation.rs:181-260`).
   - `FORMAT_VERSION` is still 2, but many sections were added. V44's IndexedDB saves cannot be used on the current engine.
7. **Data files.** V44's `data/` and `fullscale/` CSVs are from the `737cc8c` era. They lack the current config's movement, labor and transport keys.
8. **What matches.** The short-selling license numbers (fee 1000, deposit 5000, 52 weeks, 20 shares) are the same in design DEC-133, the engine and the V44 screen.

## 5. Interfaces needed for native (Tauri) integration

### 5.1 Already present 〔checked〕

- Commands, events, views and preview types have `serde` derives (the `serde` and `scenario` features of `fes-sim`).
- `Simulation` is `Send`, so it can live on a dedicated thread.
- The start-up warm-up has a per-week progress callback (`PausedSimulation::warm_up_with`).
- The worker count can be set (`SimulationBuilder::workers`, `FES_WORKERS`), and results do not depend on it.
- A save header exists (`SaveHeader {format_version, data_hash, seed, turn}` in `fes-save`), so a slot list can be built without loading each save in full.

### 5.2 Recommended structure (proposal)

- **Game thread.** One `GameHost` owns the `Simulation` on a dedicated thread. UI commands go through a channel. Views, previews, orders and saves answer immediately, in order.
- **Long jobs.** Turn advance, new game and load accept one at a time, and any other request gets `Busy`. A turn takes 0.5 to 13 seconds natively, so do not run it on the Tauri main thread.
- **Cancel.** Cancelling in the middle of a turn is not possible. The engine has no cancel points, and an error mid-turn is not atomic. Cancel is accepted only between turns. Auto-save before each turn and wrap it with `catch_unwind`. On failure, mark the state "corrupted" and go back to the auto-save.
- **Worker count.** `max(1, cores - 2)` leaves room for UI responsiveness.

| Command | Arguments | Returns |
|---|---|---|
| `game_new` | `{mode, seed?, scenario_id?}` | `{job_id}`, then progress events |
| `game_load` / `game_save` / `save_list` | slot | header info |
| `turn_advance` / `turn_cancel` | - / `{job_id}` | `turn://done` event |
| `cmd_preview` / `cmd_queue` | `PlayerCommand` | `CommandPreview` / `{queued_id}` or `{code, message}` |
| `queue_list` / `queue_remove` | - / `{queued_id}` | **Not in the engine, must be added** |
| `view_get` | `{name, arg?}` | existing view names + new `operations` |
| `scenario_accept`, `meta` | | |

Events: `game://progress {phase, week, of}`, `turn://done {turn, events}`, `job://error {code, message}`.

### 5.3 What the backend must add (proposed priority)

| Rank | Item | Reason |
|---|---|---|
| 1 | Rejection reason code `{code, message}`, a typed `SimError` (data mismatch, save rejected, scenario ended) | Removes English exposure and dependence on text matching |
| 1 | Official view of owned and buyable assets (replaces `operations`) | V44's own view breaks on the current engine |
| 2 | Order and fill ids, and a fill record (facility, currency, order and applied turn, side, quantity, price, total, cost), expose holding cost | Ledger, profit and loss, fill display |
| 2 | A date format standard (year and week notation) | HUD and graph mismatch |
| 2 | Expose the travel quote (`TripQuote`) as a view | Freight attribution |
| 3 | Pending order list and cancel | Order management screen |
| 3 | Market stock breakdown (physical, reserved, purchasable), reasons a sale is not possible | Explains cases like grain 0 |
| 3 | Cash reconciliation per currency (opening and closing, income, expense, fees, transfers, reserved) | Finance screen |
| 3 | String keys for goods and branches, or a key-to-number table | Numbers change when the data order changes |

### 5.4 Risks 〔checked, inferred〕

- `market_view(node)` indexes without a range check and panics on a bad node. The Tauri layer must do the check the WASM wrapper used to do.
- The `expect` in purchase application is safe only if validated against the same state. Keep the preview-then-order sequence.
- A panic inside a parallel worker can leave a turn half-advanced. Recover with the auto-save.
- Money as `i64` can exceed the JS safe integer (2^53) 〔inferred〕. Consider passing large values as strings.
- The JSON form of the `Fx` fixed-point type must be checked.
- Distribution rights for the assets need a separate review (V44 README).

## 6. Improvements to pass to the frontend

**Doable now (no engine change)**
1. **One date format.** Test the boundary 51 to 52, 78, 130, scenario-relative start, and empty weeks.
2. **Use the same id throughout.** Use the same id in the header, rows, confirm screen and receipt, and tell apart different facilities with the same name.
3. **Korean default text.** For engine errors with no translation, show a Korean default text instead of the English original. Remove raw keys and JSON from the ledger, newspaper and statistics.
4. **Money unit and dialogs.** Use one money unit notation. Replace browser `alert` and `confirm` with in-game dialogs.
5. **Mark estimates.** Mark client-calculated values (ledger, cash change on arrival, price history) as "observed" or "estimated", and do not call them freight.
6. **Remove hardcoded constants.** Read the bond unit, license term, grade count and country id formula from an engine view or config. If no view exists, list them and request them from the backend.
7. **Accept all events.** Do not drop events outside the whitelist. Show them at least as a generic notice.
8. **Pending state and result notice.** Add a pending indicator, a completion notice and focus return. Test that rapid clicks and Enter during a delayed response submit the order only once.
9. **Strengthen the check scripts.** Turn conditional assertions into unconditional ones, and build scenarios for features with no success path (auction win, industry switch, warehouse, disclosure, fleet, short sale and cover, stock and bond sale, loan repayment, license). Fix the index error in `compare.cjs` (417 vs 469).

**At the native switch**

10. **Replace the WASM link layer.** Replace the WASM worker in `engine43.js` with Tauri commands and events (5.2). Detect a bank branch by a view or reason code, not by string comparison.
11. **Rebuild the `operations` view.** Rebuild V44's own view as an official engine view, and do not depend on V44's copy.
12. **Re-check the numbers.** Reproduce the V44 scenario numbers on the current engine. Discard old saves.
13. **Update the view mapping.** The meaning of `stock` in the market view changed (by owned unit, `economy/pricing/mod.rs:389`). Match the display text.

**Waiting for backend decisions (screens stay locked)**
- Talent hiring, world ranking, delegation, Plan 4 finance (lender, deposits, coins), seasons and manor
- When an order fills (next-turn application vs immediate handling)

## 7. Relation to the backend work

- The engine speed-up plan and its priorities do not change. The items in section 5.3 of this document are handled in a separate plan after the speed-up package is done.
- In the verification procedure, V44 material is reference only. V44 numbers are from the old engine, so they are not used as a comparison baseline.
- The unchanged public surface is a constraint on the speed-up work. This matches the existing rule not to change commands, views or the save format.

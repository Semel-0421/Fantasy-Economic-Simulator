# V44 frontend design implementation plan

> **Execution record** The December 27 handoff and the user’s follow-up directed the six steps. This file retains the original observations and planning checklists. See [integration results and the screen matrix](../research/2026-12-27-v44-design-integration.md) for implementation evidence and outstanding decisions. [한국어](2026-12-27-v44-frontend-design.ko.md)

**Goal** A first-time merchant can tell where they are, where they might go, what they will pay, what actually traded and what cargo remains for the next journey.

**Proposal** Review **five frames together** first. Show the atlas, route book, local market, purchase confirmation and receipt. Keep the harbor scenes and the market character. Prioritize clarity about the selected goods, the cost of committing and the remaining balance. A wholesale art replacement or menu redesign is outside this first sample.

**Architecture and stack** The Steam PC client uses Rust and Tauri 2. Style the existing HTML in `Tools/v44/native/` with CSS and local pixel art. Rust supplies economic state and outcomes. Use Node 22+ and the existing Playwright tooling.

**Spec** Start with the ten user decisions in §3 of `origin/rust-port:Docs/superpowers/plans/2026-12-27-frontend-design-handoff.md`. Next follow the Dec 20 V44 migration, Dec 17 native plan and Dec 16 Steam-only decision. Use the Dec 15 UI masterplan revision 4 and map decision, Dec 14 Market Day and Dec 13 banking reference for their approved visual intent. Retire the old web paths and queued goods flow.

## Screen comparison

The local review copy of `compare.ko.html` pairs the mockups with 29 captures. The numbers below refer to that gallery. Originals remain in its local `baseline/` folder.

| Pairs | Observation | Proposed treatment |
|---|---|---|
| 01–02 Selection | On hover the selected route changes from teal to yellow behind light text. Select grain and hover produce and two market rows turn the same teal. | **First priority** Give selection a dark teal fill and marker, pointer hover a pale fill and border, and keyboard focus its own outline. |
| 03–06 Map | Search occupies about 328 of 1280 pixels on the left. The route book replaces it. The bottom legend truncates the place name. | Preserve the transition from wide map A to left book B. Compare a variant that keeps search and location visible and collapses advanced filters. Prioritize place names and the selected path. |
| 07–08 Town and market | Works information precedes the market entrance. The merchant and order on the right anchor the scene. The unit in 2 gold 29 silver wraps by itself, as do request rewards. | Emphasize entry and selection. Widen prices and keep each number with its unit. Keep the face, quantity and preview visible together. |
| 09–11 Trade | Estimated quantity, payment and balance have the same weight. Results are split between recent order and footer. The receipt opens at the end of a 13-column ledger. | Group amount due and timing. Summarize fills, change and remaining holdings with a link to detail. Describe whole-receipt cancellation only. |
| 12–15 Finance | All six banking and exchange operations have no target in the starting village. In the test city the national and private banks use different menus and both private bank columns extend below the fold. | Design a local counter list, the selected counter's operations and a preview. Keep currency and statistics in read-only reports. |
| 16–19 Entry and secondary screens | Title, three chapter cards, a global species selector and Korean/English choices are visible. Reports use plum for selection and companies use teal. | Hand off mode-specific appearance separately. Apply one set of selection, restriction and return conventions to companies, requests, reports and settings. |

**Evidence limits** On 2026-12-27 the `Tools/v44` trees at capture revision `063a79d9` and updated fit base `75279aa3` matched. Built the presentation on `codex/v44-m3-design` and connected Edge to an existing Rust test session via `m3-screens-tests-v2.exe`. Ran Korean standard free play at 1280×720 and also viewed the route book and market at 1280×800. One low-grade grain purchase at week 27 in 멜파발 kept the week unchanged. Cash went from 500 gold 0 silver to 499 gold 0 silver, holdings from 0 to 1 and stock from 510 to 509. Four week 28 captures in 애시퍼드 used a staged location and one million gold. This pass did not verify the installer, complete chapters, a partial share fill, all languages or all input paths.

## Implementation update · Dec 27

The user has authorized all six stages, followed by independent review and a Korean Google Docs audit. The design branch owns new presentation modules and minimal script connections. Inspect conflicts with the moving fit branch. The engine, shared data, adapters and other writers' tests remain with their owners. This updates the provisional scope and handoff rules below.

Include every screen in the system inventory. Show facilities and scene-specific visual differences using disclosed local data. Connect neighboring tile materials and routes without changing the engine map. Choose charts by measure, including composition, tabular comparison, signed change and time trends. Verify improvements against real scenes and distinguish tested paths from remaining risks.

## Global constraints and ownership

- Use the separate `codex/v44-m3-design` worktree. Compare incoming fit changes by path. Under the December 27 rules, retain published history and merge upstream changes at a clean point. Push each commit to the work branch, or one finished unit per push when it has an open PR. Keep builds and private evidence local. Only reviewed changes may merge into `rust-port`. Isolate build output and avoid overlapping long runs.
- Paths below are relative to `Tools/v44/native/`. The user authorized new presentation modules and their minimal integration on the design branch, with a conflict check. Scope shared styles to `#desk` first. Use read-only native shell connections for engine-supplied values. Test the combined fit changes in an isolated directory. The original handoff list follows for traceability.
- Keep Market Day B's dark header, warm wood, pale paper and bright sea. Use teal for selection, gold for coins and one primary action per active window, and rust for risk and cancellation. Include shape or words as additional cues. Preserve approved character art. Codex makes any new images.
- One gold equals 100 silver. Always show both denominations for cash, including zero. Retain the existing price, fee and deposit format, fractional silver and signs. Allow for a future shift to silver-priced staples without hardcoding current widths.
- Move or wait by week on tiles. Choosing a destination leaves travel uncommitted. For other towns' **market information**, expose only last observed prices and their age. Exclude stock, demand and estimated profit even in tooltips and accessible names. Keep unknown values unknown.

## Review focus

| Failure mode | Expected evidence | Task |
|---|---|---|
| Hover another row or Tab away after selection | Exactly one apparent selection, distinct from focus and hover. | 1 |
| Missing or stale quote and different leg and journey fees | Identify origin, destination, observation age and the scope of each estimate. | 2 |
| Zero gold, large value, fee, partial fill or cancellation | Preserve signs and unit pairs. Distinguish estimated and actual results. | 3 |
| No branch, company required, unpublished or insufficient collateral | Explain each restriction beside the action. Unpublished values stay distinct from zero. | 4 |
| Long translation, small window, reduced motion or input switch | Actions and focus remain visible and dismissal restores focus. | 5–6 |

## Work sequence and original review checklist

The following sequence and thresholds describe the initial proposal. Under the December 27 update, the design branch reproduced screen issues, implemented corrections and added targeted tests. Numerical targets apply to this review.

### Task 1. Selection and legibility

- [ ] Compare `desk.css:35,105`, `atlas7.css:201–207` and `../base.css:5`. Hover the selected route and hover the third market row with the first selected. Route text `#fff5ce` has contrast 7.76:1 on `#14564f` and 1.23:1 on `#ffda78` before the 1.16 brightness filter. Both market rows use `#175953`.
- [ ] Preserve the selected route's check and fill and suppress the brightness filter locally. Use a pale hover only for unselected rows. Give keyboard focus an independent outline.
- [ ] Compare colors and captures at the same pointer position. Require at least 4.5:1 for normal text and 3:1 for boundaries and focus. Tab navigation and mixed use must preserve the order target.

### Task 2. Atlas and route book

- [ ] Capture current place, another destination and a long path. Inspect `#atlasIndex`, `#siteResults`, `#routeBook`, `.legs` and `.tripControls` in `atlas7.css` and `.cityPanel` in `desk.css`. Use the seven-terrain comparison for marker legibility.
- [ ] Lead with terrain and location, then origin, destination, next leg and remaining cost. Keep guards, insurance and walking reachable past the sticky controls. Compare current search and a compact filter mockup at the same camera position.
- [ ] Check camera, zoom and focus on closure. Separate local, unknown and historical quotes, tile movement and wait, land and sea travel. Distinguish a single departure from a full overland quote.

### Task 3. Town, market and first receipt

- [ ] Check `.cityPanel`, `.goodsList .columns`, `.orderDesk`, `#tradeBoard`, `#notice`, `.bookDesk` and `dialog.paper` in `desk.css` along with request rewards.
- [ ] Reallocate name and price widths. Put the order target, quantity, payment and timing ahead of other actions. Hand off unit grouping if CSS alone cannot keep the pairs together. Keep the merchant's face and confirmation visible before and after ordering.
- [ ] In free play verify purchase, current-week receipt and full cancellation. In a separate transaction check sale after travel and remaining goods. Test guidance separately in free play and Chapter 1. Derive immediate, weekly or irreversible states from the response. Avoid reusing the old mockup's blanket next-week message.

### Task 4. Banking, securities and reports

- [ ] For UI-M4 mock up no counter, a village post office and a multi-bank city. Compare the national company requirement, the main bank marker, rates and deposits of postal and trade banks, and village money orders. Return to the original counter.
- [ ] Refine `.counterMenu`, `.counterList`, `.counterForm` and `.assetRow` in `desk.css`, plus `.reportRows` and `.macroControls` in `insights.css`. Separate cash, deposits, reservations and margin, order and result, and statistical scope, units and publication time.
- [ ] Distinguish missing facilities from ineligibility. Reach controls below the fold by keyboard. Verify full, partial and zero sales after U. Do not estimate fees or deadlines while waiting for V.

### Task 5. Entry and other desks

- [ ] Apply task 1 to title, modes, chapters, company, requests, advisor and settings in `preferences.css`, `story.css`, `desk.css` and `insights.css`. Verify lock reasons, cancel and return positions, and keyboard access.
- [ ] Mock up fixed mixed chapters and random or single-species random-seed free play without a global default. Track the user-selected November 2026 Steam top 20 language target separately from the current Korean/English selector.
- [ ] Sample only unclear map markers, market signs or receipt marks. Record path, use, rights and original for adopted images. Coordinate inventory and dimension changes with the `test.cjs` owner.

### Task 6. Integration and evidence

- [ ] In `Tools/v44/native/` run each affected check once. Expect `node build.cjs` to finish without missing images or CSS references. Select `node desk.test.cjs` for tasks 1–3, `node counter.test.cjs` and `node reports.test.cjs` for 4, and `node opening.test.cjs` and `node english-screens.test.cjs` for 5 as appropriate. Record visual review separately.
- [ ] Start at 1280×720 and 1280×800. Extend to 1600×900, 1920×1080 and Windows scaling at 100, 125 and 150 percent. `desk.js:20` scales the 1600×900 scene to 0.8 at width 1280. An 18px label appears at about 14.4px. Target 16px after scaling for essential text. Allow the 40px top and bottom bars at height 800.
- [ ] Use Korean, English and long names. Exercise keyboard only and mixed input separately. Record selection, confirmation, Esc, focus return, reduced motion and restore. Distinguish Edge captures from installed WebView2 evidence.
- [ ] Commit by task with explicit paths. Record files, steps, before and after, commands, outcomes and dependencies in `.superpowers/sdd/v44-m3-design/task-N-report.md`. Recheck affected paths after fixes.

## Original handoff list

| File and element | Requested behavior and acceptance |
|---|---|
| `atlas.js` at `#atlasIndex`, `#routeBook` and `desk.js` at `#previewPlannedJourney` | Support collapsible filters and focus return. Keep fewest legs distinct from safest overland journey. Follow the engine contract for cost, time, safety and player priority changes. Confirm weekly allowance, pending movement, neighboring roads and water, and actual path tiles from V. |
| `desk.js` header, market rows and results, `journey.js` request rows, `money.js` | Show disclosed cargo near cash. Keep each number with its unit and break only between denominations. Link the latest fill to its receipt. Compare prices and age only with observations. |
| `counter.js` at `#group`, `#bankOrder`, `#securityListing` and results | Route entry through the four approved counter types. After U show n of m shares sold and unsold holdings from the result. Obtain hoard fees and weekly limit, short margin, call deadline, borrowing limit and listed ventures from V. |
| `insights.js` economy and published reports | Separate publication week from reference period with V. Design a seasonal view only after confirming the available query and disclosure scope. |
| `preferences.js` at `#species`, `#language`, `desk.js` title and `story.js` | Bind appearance to the mode, preserve chapter mixtures and connect first-trade guidance, reopening and translation entries to real support. |

**Initial review questions** The first five scenes compared filter density, space for the merchant and price columns, and order readability. Product approval is separate from integration checks.

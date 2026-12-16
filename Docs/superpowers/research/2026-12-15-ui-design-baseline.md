# Steam PC UI and art baseline · 2026-12-15

**User approved · 2026-12-15.** The user approved the revised UI planning package after the command audit and recovery review. Use this version as the baseline for the UI, UX and asset master plan. Earlier review verdicts describe the versions examined. Explicit alternatives in [open decisions](2026-12-15-ui-open-decisions.md) remain open, including pending-order save behavior and which commands to expose. Implementation, asset production and release verification are separate steps.

**Start on the wide hex map. Selecting a destination opens its route ledger. Entering the current town opens its scene.** The principal design risk is confusing what the player can see with where they are and what they have committed. Keep these distinctions visible in every subsequent screen specification. Viewing a quote or selecting a destination alone must never execute a trade or move the player.

[39 commands](2026-12-15-ui-command-audit.md) · [Settlement and recovery](2026-12-15-ui-order-recovery.md)

[Source register](2026-12-15-ui-document-index.md) · [Economy](2026-12-15-ui-system-matrix.md) · [Screen flow](2026-12-15-ui-screen-flow.md) · [Assets](2026-12-15-ui-asset-inventory.md) · [Decisions still open](2026-12-15-ui-open-decisions.md)

**After independent review.** Use this baseline for planning. The production counter is missing, bank navigation and ownership are unresolved, and the integrated desktop build remains unverified. See [review findings](2026-12-15-ui-review-antigravity.md) and [proposed checks](2026-12-15-ui-open-decisions.md#integration).

## 1. Decision record

The user brief §§3–4 in this session takes precedence for the PC target. Paths below use G = Docs/GDD, S = Docs/superpowers/specs, P = Docs/superpowers/plans, R = Docs/superpowers/research. Dates without a year are in 2026. For finance use the remote-tracking snapshot `origin/rust-port` at d32552d. Record approval separately from code, review, merge and release.

| Status | Decision and limit | Evidence |
|---|---|---|
| User approved | Windows Steam PC first. Keyboard and mouse, large world and deep trade information. Keep a path to shared web code. | G/08_Windows_Direction § Confirmed direction, brief §3 |
| User approved | Native Rust computation on a worker, Tauri 2, TypeScript/Vite, PixiJS 8/WebGL2, Svelte 5 expansion, HTML/CSS counters, batched binary delivery and selective refresh. No product migration verified. | Brief §3, D:/FES-frame-lab/STACK.ko.md |
| User approved | Map A, ledger B only after remote selection. Enter the current location, use available buildings, exit to the prior camera. Travel preparation leaves week and position unchanged. | S/12-15-world-map-decision, brief §4, G/07_Merchant_UI_Concept |
| User approved | Cheerful medieval fantasy trade in a single pixel style. Market Day B preserves the dark header, with light wood, brighter sea, teal and red accents. | S/12-14-pixel-ui-design §§2,7 |
| User approved | Last observed remote price and its age. Hide remote stock, demand and profit estimates. First-trade guidance serves scenario 1 and free play without a judging-only route. | S/12-14-pixel-ui-design §2 |
| User approved | Harbor pilot eligibility only. Buying checks stock, funds and reserved space. Selling checks cargo and remaining demand. Inspection is free. The scripted weeks stay local to the pilot. | G/06_Design_Additions §6, .superpowers/sdd/2026-12-04-harbor-pilot/task-1-report.md |
| User approved | Draft bank layout only. The detailed document awaits review. | S/12-13-finance-ui-design status and mockup |
| Design fixed | Separate physical money, actor roles and statistical scope. Use DEC-142–144 and Plan 4 for financial terminology. | G/03_Decisions, S/12-13-finance series |
| Under review | TanStack Virtual for long ledgers. No adoption decision for ordinary market rows. | Brief §3, STACK.ko.md §2 of player improvements |
| Unapproved proposal | Full pixel UI task list, specific receipt and notebook layouts, travel preparation details. | P/12-14-pixel-ui status, R/12-14-merchant-game-ux proposals 1–3 |

## 2. Delivery evidence

Evidence under `.superpowers/sdd/2026-<date>-<name>/progress.md` unless specified. Historical checks apply to their own snapshots.

| State | Evidence and impact |
|---|---|
| Implemented | 11-09-plan5-web-shell 1c64f89, 11-10-plan6-scenarios task 9, 11-09-plan7b-ui tasks 1–10 including verification 816ad96, 11-10-plan7d-korean 1026997. Retain startup, localization, interaction and accessibility references. 7c release work 4943f64 concerned the web build. |
| Implemented | 11-11-hires-asset-loader db84d17, 11-22-tag-tiles task 3, web/src/map/hex_layout.ts. Manifest paths supplied 151/231. Visual acceptance of every join is unknown (11-22-hex-joins task 4). |
| Implemented | 11-19-forecast-output-market and 11-22-stock-decay record unresolved convergence and decay rate zero at handoff. Do not promise live decay effects. Plan 2 evidence in 12-09-wholesaler/plan3-baseline.ko.md. |
| In progress | December Plan 3 through step 13 on f26bd28. Step 14 report is pre-approval measurement. Plan 4 preparation exists separately. Finance UI depends on A2, A6, B4 and C4 in sequence by package. See the economic matrix §4. |
| Superseded | WPF and the Godot comparison remain evidence. The PC stack is settled. The permanent map panel and Guild Night page background are superseded only where the later map and color decisions apply. |
| Unknown | Production Steam overlay, controller, DPI, save compatibility, native pixel provenance and commercial clearance. See R/12-15-steam-client-evidence and the inventory. |

## 3. What the measurements support

- Web today uses Worker/Wasm behind `web/src/sim/bridge.ts`, TypeScript DOM, PixiJS and Vite. `web/src/main.ts` refreshes multiple views. Reuse command semantics, IDs, localization and scene data where compatible. Native Rust ownership, save paths, async completion and Svelte component state need a separate integration check. No public API changed here.
- `D:/FES-transfer-lab/REPORT.ko.md` §§1–3. Tauri median for 12 JSON views bundled was 4.275 ms versus 11.700 ms in web order and 25.000 ms serially. A separate 3,026-caravan sum took 4.325 ms with JSON and 2.567 ms with an integer array. Array creation was excluded. Do not add independent timings.
- `D:/FES-frame-lab/REPORT.ko.md` main run and limits. 8,132 hexes, 1,580 nodes, 3,150 directed routes, up to 400 rendered caravans. Economic work consumed 96.8% (Godot) and 98.0% (Tauri). All 12 runs peaked at week 25→26 (1.16–2.26 s). Tauri median/p95 total 774.00/1,401.70 ms includes GPU readback. CPU load varied and the ranking reversed on cross-check.
- `D:/FES-frame-lab/STACK.ko.md` and frame protocol. About 75 callbacks/s at 1280×720 on GTX 1070 with direct WebGL2. The 400 paths and first 16 events are experimental samples. Preserve all player outcomes and underlying logs. PixiJS, Svelte, commercial art, full UI and Steam were outside this measurement.

## 4. Checkout snapshot

Local tracking reference only. No fetch, checkout, build, test or push. Counts use Git short status with untracked directories grouped. Ignored reports may exist even at zero. Snapshot includes concurrent work. The root index is shared and contains staged changes.

`git rev-list --left-right --count HEAD...origin/rust-port` → 1 / 16 · `origin/rust-port` d32552d

| Worktree | HEAD | Branch | Rows |
|---|---|---|---:|
| `D:/Fantasy Economic Simulator` | 817874a | rust-port | 327 |
| `C:/Users/Administrator/orca/workspaces/Fantasy Economic Simulator/formula-checks` | 1921593 | Semel-0421/formula-checks | 1 |
| `C:/Users/Administrator/orca/workspaces/Fantasy Economic Simulator/plan3-impl` | f26bd28 | codex/plan3-impl | 28 |
| `C:/Users/Administrator/orca/workspaces/Fantasy Economic Simulator/plan3-step11` | b02a255 | claude/plan3-step11 | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715` | 10fae3e | claude/plan4a-prep | 21 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715/.superpowers/wt/4b` | dba3151 | claude/plan4b-pure | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715/.superpowers/wt/4c` | bdfa4ab | claude/plan4c-pure | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715/.superpowers/wt/4m` | ece3d23 | claude/plan4m-pure | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dreamy-spence-344580` | 2d53566 | detached | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/formula-checks-f7-db44f0` | 6325b8b | claude/formula-checks-f7-db44f0 | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/nice-ellis-802ae9` | f56f32a | claude/nice-ellis-802ae9 | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/sleepy-fermi-5ad389` | f56f32a | claude/youthful-davinci-55fe5a | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/trusting-elgamal-48c4bc` | d973787 | claude/trusting-elgamal-48c4bc | 0 |
| `D:/fes-archive-v18` | b766883 | codex/archive-v18 | 1 |
| `D:/FES-work/health-aa11298` | aa11298 | detached | 4 |
| `D:/FES-work/step13-profile` | aa11298 | detached | 49 |

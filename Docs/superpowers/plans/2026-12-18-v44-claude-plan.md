# V44 follow-up plan for Claude Code · 2026-12-18

[Korean](2026-12-18-v44-claude-plan.ko.md) · [Handoff and source pins](2026-12-18-v44-claude-handoff.md)

## 0. First session

Read the handoff and the pinned Plan A constraints. Check branch, status, ancestry and existing implementations before writing code. Use a clean branch for each integration point. Inspect the difference between e1ba6a8 and 3348b71 in cargo, tax, market lots, merchant stock lookup and bids. Check for work already present on other branches. Record conflicts before adapting the plan.

Keep rev 7.2's intermediate bases and dependency order. Use 3348b71 as the final compatibility target after the intermediate review. Never replace the pinned intermediate tree silently. Historic trees include fes-wasm. Leave it untouched, run native package checks, and record the old preview edit and WASM gate as excluded. If a workspace gate requires that crate, report the outstanding check. Do not claim a full gate pass. Keep the existing native removal on integration.

## 1. Plan A, first group

Start on a branch from origin/codex/v44-backend-plan at ec92bf3. Confirm data/free against D8 (14694245040191592437). Keep the fixture and save format rules in rev 7.2. Work in engine Rust code and tests. Start Task 1 with a failing test for a typed rejection that preserves state.

| Order | Work | Evidence to record |
| --- | --- | --- |
| 1 | Typed rejection reasons | Stable codes, unchanged state on refusal, scenario guard |
| 2 | Receipt book, request records, escrow format and public receipt view | Round trip and previous save handling, no private counterparty data |
| 3 | open_week, apply_now and request replay | Open once, repeat purchases without a week increment or arbitrary cap, retry without duplicate debit, step closes once |
| 8 then 9 | trip_quote and settlement views | Pure reads, agreement with executable quotes and actual settlement, no mutation |

Free mode alone gets immediate trading. Preserve queued scenarios and explicit ScenarioUnsupported. Record group review before continuing.

## 2. Plan A, second group

On a separate branch from e1ba6a8 integrate the first group. Run the prerequisite cargo transfer, tax, order settlement and bid tests listed in rev 7.2 before Task 4. Enumerate tests with `cargo test -p fes-sim -- --list` from engine. Check actual counts. A zero-match filter is unresolved.

1. Task 4 tracks receipt lots through cart, warehouse and consignment. Check split, merge, spoilage, reload and surviving quantities.
2. Task 5 settles surviving fills at close exactly once. Reconcile cash, reserved deposits, seller, agency, fees, stock and ledger. Check the same results across reload.
3. Task 6 implements CancelPurchase by receipt for the remaining eligible quantity. Same-window resale refunds the original amount even without a bid. Do not undo older sales. After close, reject cancellation and use ordinary demand for resale. Run the specified 1,000 seeded windows.
4. Task 7 exposes trade_board using execution quotes. Compare quantities, prices and typed refusals. Verify pure reads. Review the group.

## 3. Bring the reviewed work to the published engine

On an isolated branch based on 3348b71 integrate reviewed engine changes only. Recheck the conflicts from step 0, worker-count determinism, save compatibility, scenario queue and both groups' tests. Preserve upstream optimization, physical inventory, accounting and the current data. Explain every fixture difference. Never refresh fixtures merely to clear a failure. Keep the native client separate until the engine checks pass.

## 4. Subsequent contracts

- Plan B covers known quotes and weekly journeys. Specify source week and freshness, avoid leaking undisclosed prices, and test one move or wait per week after departure, no turn-back, deadlines and save continuity.
- Plan C covers securities and native message types. Lock current price and quantity, settle once on the next turn after calculation, and check reservations, duplicate requests, rejections and reload. Keep SetDisclosure disabled by default.
- B and C need their own detailed plans and review before implementation. Preserve original economic decisions. Route unresolved rules to the user.

## 5. Native compatibility and return to Codex

With access to 5373a63 prepare an isolated native integration candidate. Keep the native-only workspace and client files intact. Inspect Tools/v44/native/src/session.rs, trade.rs, orders.rs and slot.rs for call sites. Only change isolated non-visual Rust logic and tests. For mixed files or a user-visible change, document the required mapping and leave the edit to Codex. No edits to JS, HTML, CSS, art, strings or layout.

Use disposable profiles. Build existing resources with Node 22+ from Tools/v44/native via `npm ci` and `npm run build` before Cargo embeds dist. Run focused tests first. At integration use `npm run verify` once on Windows and classify every commands.csv row by natural play, controlled setup, disabled rule or failure. Check prior saves, duplicate writers, termination recovery, single delivery payment, three chapters and report totals. Report any UI-dependent gaps explicitly.

Codex resumes UI binding, design and assets after quota recovery. Then rerun affected interaction and packaging checks, offline install, upgrade and uninstall on a clean Windows host, physical Korean input, audio and Steam readiness.

## Reporting

Follow current project rules for code. Use one local commit per task and record base, SHA, touched paths, exact commands, counts, failures, fixture reasons and next action under .superpowers/sdd/2026-12-18-v44-claude/. Keep implementation, independent review, merge and release status separate. No performance runs without request. Keep release gates separate from economic investigation. Do not push code under this document-only authorization.

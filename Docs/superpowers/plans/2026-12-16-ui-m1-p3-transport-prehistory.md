# UI-M1 P3 amendment · confirmed trade on the real free start · 2026-12-16

**Author and model** Claude Code Planner, Claude Opus 5.5 (`claude-opus-5-5`). Draft J-e158a3c4, clarifications J-928710d7 and J-e05f41fd. Static review only.
**Status** Draft, waiting for user approval. Nothing may be edited before the user approves it.
**Decisions** J-b414de2d (trace accepted, the flat-start precondition has no spec behind it) and J-882a405e (real free-mode coverage, under conditions). Korean copy `2026-12-16-ui-m1-p3-transport-prehistory.ko.md`.

## 1. Scope

- The later change touches one file, `engine/fes-sim/tests/ui_transport.rs` on `codex/ui-m1-p3`. Codex implements it (gpt-6.1-sol at high effort if available) and Copilot checks the commit batch.
- `files()` and `serialized_commands_are_fenced_and_saves_match_external_generations` stay byte-identical.
- No engine, economy, config, golden or fixture edits. No stock fixture, no fallback good, no extra cash and no other seed.
- No new test. The existing `confirmed_trade_matches_receipt_and_binary_batch` moves onto the real free start.

## 2. Evidence

- On the flat start the test fails at `ui_transport.rs:107` (`expect("a purchasable good")`).
- An empty flat start at turn 0 is intended (`Docs/superpowers/plans/2026-11-16-living-start.md:50`, `agents/start/balances.rs:19–21`). No reviewed spec guarantees a purchasable good at that node on turn 1. The cause stays unattributed.
- The shipped free data sets `world.sized_start,1` and `world.prehistory_weeks,26` (`data/free/config.csv:254–255`). The web build copies the `.csv` files of `data/free` (`copyData`).
- A `start` without a scenario calls build, which calls `resume` (`client/transport.rs` `start`, `builder.rs` `resume`). `resume` runs `apply_due` and `advance` 26 times, places the player with `resolve_start_node`, and sets `StartMark`. Scenario opening restoration requires `self.opening` to be `Some` and does not apply here. Do not substitute 26 manual advances on a flat start. The branch fork comes after that, inside `start`.
- None of this proves there is stock at the start node or that a purchase succeeds. The test has to find that out.

## 3. Steps

1. **Static cap check before any edit.** Codex reads `commands/trade.rs` (`purchase`, `settle`), `client/orders.rs` (preview, submit) and the receipt and batch paths in `client/session.rs` and `client/transport_operations.rs`. `receipt.cash[0][1] == -max_debit` (parsed as an integer) can hold only if all of the following are true.
   - Preview and execution see the same turn, no preceding order (preview before enqueue, order revision 0) and the local currency, with `pay_from_deposit` false.
   - `filled` is fixed before the cap is applied (the `purchase` comment "K never sizes the fill").
   - Verify the protected opening and its refund are inactive in free mode (`scenario/rules.rs` and `commands/trade.rs`). Check the projected cash debit used for the cap in `client/transport_orders.rs` against the actual one-unit settlement.
   - Verify statically that neither prehistory nor the first advance creates an earlier player receipt. `client/journal.rs` records the outcome and the batch flattens cash across the entire receipt history.
   If any of these cannot be confirmed statically, stop and report. Do not loosen the assertion.
2. **Helper.** Add `free_files()`. It uses the same loop as `files()`, reads `fes_core::testing::free_data_dir()` and keeps only `.csv` files. Use it only for this trade test. Verify `world.sized_start,1` and `world.prehistory_weeks,26` in the loaded CSV without rewriting it.
3. **Start.** Keep seed `9007199254740993` and branch `"11"`. Read `t0` and `r0` from `start.value.turn` and `start.value.revision`. Assert `t0 == 26`, the arrival turn after 26 prehistory weeks with no warm-up.
4. **Turns and revisions.** The first `next` sends turn `t0` and revision `r0` and asserts `closedTurn == t0+1`. The second sends turn `t0+1` with the `revision` that `submit` returned, and asserts `closedTurn == t0+2`. `batch` asks for turn `t0+2`. Advance revisions are the session counter that the replies return. The order's own `revision` comes from `previewPurchase`, where it is the queue length. Never set it by hand.
5. **Assertions.** Keep all of them. `max > 0`, reference `"91"`, the complete second `submit` response with the same value and a new call ID (`id+1`), `receipt.cash[0][1] == -max`, `decoded.seed == seed` and `decoded.table[0].1 == -max`. Check `receipt.value.reference == "91"`, `receipt.value.executionTurn == t0+1`, exactly one entry in `receipt.value.cash` and `decoded.table.len() == 1`. Explain in a test comment that the table proves one cash row only. It contains no references or receipt count.
6. **Diagnostics.** Keep `find_map` and the hard failure. For each rejected quote, record the good and the fields its `market` quote carries, plus the `previewPurchase` error code or `position.error` text. On failure, panic with the node, the purse funds from the `purse` view and that list. Use public transport operations only.

## 4. Stop criteria

Stop and report to the Planner, without changing the setup, in any of these cases.
- The CSV settings differ, `start` fails or `t0 != 26`.
- No good can be bought. Report the diagnostic message.
- The step 1 check fails, or the receipt or the batch differs from `-max`.
- Another test in this file fails, or Nextest times out the test.
- A gate shows a failure outside the two known cases in `2026-12-16-ui-m1-rebase.md` §4, `preview_fullscale::repeated_previews_with_queued_orders_change_nothing` and `scenario_s3::golden_path_sells_abroad_under_licence`. Match both name and cause.

## 5. Commands and gates

- From `engine`, `cargo test --locked --offline --all-features -p fes-sim --test ui_transport` runs both tests once.
- Next, run the gates from `2026-12-16-ui-m1-rebase.md` §3 step 5 that have not yet passed on the final tree. Reuse unaffected focused results. On the frozen tree run full Nextest with the Plan 3 profile, the seven golden checks, Clippy compared with the recorded 70 and Copilot once each.
- Allow for 26 additional prehistory advances. Keep timeouts unchanged. No timing runs and no extra commit. The change goes into the step 6 code commit. No push.

## 6. Out of scope

These are planned separately with the Plan 3 owner. An engine spec test for flat turn-0 output (the step 12 question), opening-stock tests for both starts, and a diagnostic view that reports what `units()` leaves out.

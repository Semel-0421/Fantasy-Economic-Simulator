# Engine probe baseline · 2026-12-16

Measured where a full-scale year spends its time, with the opt-in `probe` feature. Plan: `Docs/superpowers/plans/2026-12-16-engine-probe-baseline.md`, Task 3. No optimisation is in this tree.

## Conditions

- Commit d4904e7 (branch `claude/relaxed-gates-83gt3t`), Rust 1.99.1, release, LTO, one codegen unit.
- Cloud container, 4 cores, Intel Xeon 2.10 GHz, 15 GB. Nothing else ran; load average 1.00 throughout (`raw/conditions.txt`).
- Native: 3 runs per set, each run a normal pass and a profile pass on fresh worlds. WASM: 1 profile run per set, Node v22.23.5, `performance.now`, no `wasm-opt`.
- Sets: fullscale seed 1 and seed 2, 52 play weeks; S1 scenario seed 11, 53 start-up weeks. Sets differ in seed and in the weeks measured: do not add or subtract across sets.
- Values are median (min–max) of the per-run sums. Raw CSV in `raw/`, all rows in `summary.csv` (`summary.py`). `raw/rust-1.97.0/` holds an earlier measurement built with the wrong toolchain; it is not used here.

## Totals

| Set | Normal pass, s | Profile pass, s |
|---|---|---|
| fullscale seed 1, native | 210.9 (186.6–217.5) | 198.3 (196.0–207.6) |
| fullscale seed 2, native | 205.3 (198.5–215.5) | 193.4 (193.1–227.7) |
| S1 seed 11, native | 177.2 (174.2–180.9) | 180.9 (159.8–183.3) |
| fullscale seed 1, WASM | — | 312.3 (one run) |
| S1 seed 11, WASM | — | 291.9 (one run) |

Runs of one set differ by up to about 15 %. The probe's cost is inside that noise. A change smaller than about 10 % cannot be judged from three timings; judge it by the counters. The residual outside all timers is under 0.1 s per year.

## Where the year goes (profile pass, seconds per set)

| Row | fs seed 1 | fs seed 2 | S1 seed 11 | WASM fs 1 | WASM S1 |
|---|---:|---:|---:|---:|---:|
| total | 198.3 | 193.4 | 180.9 | 312.3 | 291.9 |
| `begin:queue_facility_hires` | 44.5 | 44.1 | 31.7 | 78.9 | 56.5 |
| – `queue_facility_hires/lot_loop` | 43.7 | 43.3 | 31.1 | 77.8 | 55.8 |
| `agents.merchants` | 31.7 | 32.0 | 30.8 | 50.8 | 49.9 |
| – `merchants/wholesale_bids` | 22.4 | 22.4 | 23.4 | 35.5 | 37.8 |
| – `merchants/execute` | 4.0 | 4.2 | 4.4 | 5.6 | 6.2 |
| `begin:open_quarter` | 28.4 | 24.6 | 24.2 | 35.9 | 34.8 |
| – `open_quarter/apply_opening` | 27.0 | 23.6 | 23.4 | 34.4 | 33.4 |
| – `open_quarter/checkpoint_capture` | 14.5 | 12.7 | 10.9 | 12.1 | 9.9 |
| `agents.facility_remote_sale` | 21.4 | 20.3 | 29.8 | 34.6 | 46.3 |
| `agents.contracts` | 16.0 | 16.2 | 14.3 | 26.6 | 27.4 |
| – `contracts/signing_loop` | 15.6 | 15.7 | 14.3 | 25.8 | 27.4 |
| – `contracts/signing_calendar_rebuild` | 0.4 | 0.4 | 0.4 | 0.6 | 0.6 |
| `finish:stats` | 11.9 | 12.2 | 12.9 | 17.0 | 19.9 |
| – `quarter_close/archive` | 9.8 | 9.9 | 10.5 | 13.8 | 16.1 |
| – `quarter_close/fold` | 1.3 | 1.5 | 1.6 | 2.0 | 2.7 |
| `agents.labor` (`payroll/run_payroll`) | 8.7 | 9.2 | 6.1 | 13.8 | 10.6 |
| `economy.pricing` | 8.5 | 8.1 | 7.2 | 13.3 | 12.1 |
| `finish:operating_arrears` | 7.5 | 8.6 | 5.2 | 12.3 | 8.9 |
| `agents.banks` | 5.5 | 6.2 | 1.3 | 5.6 | 1.6 |
| – `bank/auctions` | 4.9 | 5.7 | 0.9 | 4.8 | 1.0 |
| `agents.production` | 4.9 | 5.0 | 4.3 | 7.5 | 6.7 |
| `finish:company_tax` | 3.9 | 3.8 | 4.2 | 6.3 | 7.3 |
| `agents.requests` | 2.8 | 2.8 | 3.1 | 4.1 | 4.9 |

Rows marked – are nested in the row above. `checkpoint_capture` is nested in `apply_opening`, except one capture per quarter taken before it (`lifecycle.rs:242`).

By turn class, fullscale seed 1: ordinary 44 turns 66.5 s (merchants 41 %, labor 11 %, pricing 11 %, operating arrears 10 %, banks 7 %); quarter open 3 turns 76.1 s (hire queue 42 %, open quarter 32 %, remote sale 20 %); year open 1 turn 36.7 s (contracts 43 %, hire queue 32 %, remote sale 15 %); quarter close 3 turns 13.7 s; year close 1 turn 4.1 s. Opening assignment: 13.0 s, of which `plan_opening` 10.3 s and `prepare_company_tax_periods` 2.2 s.

## Counters (sum over the play weeks)

| Counter | fs seed 1 | fs seed 2 | S1 seed 11 |
|---|---:|---:|---:|
| `direct_trip.calls` | 83,494,640 | 80,747,289 | 58,322,524 |
| `direct_trip.zero_capacity` | 82,552,578 | 79,689,470 | 57,132,635 |
| `plan_direct.lots` | 1,300,262 | 1,291,071 | 858,962 |
| `plan_direct.destinations` | 83,031,167 | 80,290,521 | 56,259,887 |
| `plan_direct.candidate_rows` | 8,460,231 | 8,768,990 | 6,051,183 |
| `licensed_for_load.calls` | 3,202,443 | 3,541,855 | 4,035,359 |
| `open_quarter.checkpoint_captures` | 115 | 96 | 85 |
| `open_quarter.checkpoint_bytes` | 16.55 GB | 13.58 GB | 11.92 GB |
| `open_quarter.checkpoint_restores` | 0 | 0 | 0 |
| `fund_group_cash.full_scans` | 210,671 | 219,942 | 200,665 |
| `payable_without_reserve_limit.scans` | 165,836 | 170,428 | 164,756 |
| `group_utilisation.calls` | 73,992 | 83,808 | 82,370 |
| `prospective_cost.calls` | 118,896 | 134,120 | 131,412 |
| `company_calendar_rebuild.calls` | 212 | 218 | 218 |
| `npc_loan.find_calls` | 75,921 | 74,616 | 63,625 |

## Findings

1. **98.9 % of `direct_trip` calls return for zero capacity** (82.6 M of 83.5 M, seed 1; 98.7 % and 98.0 % in the other sets). They sit in `queue_facility_hires/lot_loop`, the largest row: 43.7 s, 22 % of the year.
2. **The quarter-opening checkpoint is captured 85–115 times a year, 12–17 GB serialised, and the restore counter stayed at 0 in all nine runs.** Capture costs 10.9–14.5 s, about half of `apply_opening`. The counter sits inside `OpeningCheckpoint::restore` (`hiring/checkpoint.rs:51`), which all five call sites use, so no restore ran in these runs. Whether a restore can run in other worlds is not shown.
3. **Wholesale bid preparation is 70 % of the merchant system** (22.4 of 31.7 s) and a third of every ordinary week.
4. **Annual contract signing is one call of 15.6 s; the calendar rebuild inside it is 0.4 s** over 212 calls.
5. **Quarter close is the journal archive** (9.8 of 11.9 s in `finish:stats`); the fold is 1.3 s.
6. **Bank time is the auctions** (4.9 of 5.5 s); loan servicing and lending are under 0.6 s together.
7. **`finish:operating_arrears` takes 7.5 s**, 10 % of ordinary weeks. It was not in the review's candidate table.
8. **`agents.facility_remote_sale` takes 20–30 s and has no sub-timers yet.**
9. **WASM is 1.57× (fullscale) and 1.61× (S1) the native profile pass.** S1's 53 start-up weeks take 291.9 s in WASM here, without `wasm-opt`.

## Candidates of the review against the measurement

| Candidate | Measured | Verdict |
|---|---|---|
| Q1 return before cargo evaluation when capacity is 0 | lot_loop 43.7 s; 98.9 % of 83.5 M calls | first |
| Q4 share destination lists between lots | 83.0 M destinations for 1.3 M lots | with Q1, same loop |
| Q3 licence cache | 3.2 M calls; time not split | keep, needs a sub-timer |
| Q9 checkpoint cost | 14.5 s, 115 captures, 0 restores | raised from "hold" to candidate; approval class stays |
| Q8 open-quarter scans | apply_opening minus capture ≈ 12.5 s, not split | keep, needs sub-timers |
| Q2, Q6 | not split | not judged |
| M1 wholesale bids | 22.4 s, 11 % of year | second |
| CT-1 group utilisation memo, CT-2, CT-4 | signing_loop 15.6 s; 74 k and 119 k calls | keep, split the loop first |
| CT-3 calendar reuse, CT-5 incremental calendar | 0.4 s | below 1 % — drop |
| M5 payroll and `fund_group_cash` | payroll 8.7 s; 211 k full scans | keep |
| M6 borrower index | NPC loan work under 0.6 s | below 1 % — drop the borrower part; cargo part not measured |
| M2 carriage contract index | `merchants/execute` 4.0 s; progress table at most 149 rows | likely below 2 %; not split |
| M3 saleable quantity per cell | pricing 8.5 s, production 4.9 s, not split | not judged |
| OT-1/2 weekly tax books | `finish:company_tax` 3.9 s | keep, small |
| OT-3 group stock once at quarter close | fold 1.3 s; archive 9.8 s | fold below 1 %; archive is the cost |
| C2 opening assignment | `plan_opening` 10.3 s | keep |

## Not measured

- Cargo table lookups: the three cargo counters were dropped (table-internal calls have no access to the probe).
- Inside `facility_remote_sale`, `apply_opening` beyond the capture, `signing_loop`, `wholesale_bids`, pricing and production.
- Aggregate paths in mode 1 (plan Task 5 step 2): no counter was added for them.
- Memory, and WASM variance (one run each).
- Windows and the browser; all figures are from one Linux container.

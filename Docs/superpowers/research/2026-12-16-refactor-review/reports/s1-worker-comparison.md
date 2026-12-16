# S1 startup on the desktop worker and WASM

Codex Builder · 2026-12-16 · model effort unavailable · codex/ui-m1-p3 on 7107e64 · staged tree ed53a12f7a046d283fad20cafe96183cad7e487b. Diagnostic copies only. No changes to production, economics, fixtures, timeout or Git index. Rebase §3.5 on hold. No gate, commit or push.

## What the measurements cover

Full-scale First Venture, seed 11. Each process starts free mode (seed 1, turn 26), then loads the same nine fullscale CSVs and data/scenarios/s1_first_venture.ron. Only the second request is compared. Both returned ok, turn 53, revision 0. This checks the response and invocation counts, without establishing accounting parity or gameplay acceptance.

Windows x64 release, desktop/src/main.rs dispatch → desktop/src/worker.rs Worker::send → fes-session → Transport. A diagnostic integration test calls the production Worker directly. No Steam client, WebView, GUI IPC or display timing. The native driver passed both times. Uninstrumented send-to-receive was 492.866 s and instrumented 521.092 s (+5.7%). The table uses the inner worker handler. The initial copy lacked dist/data. Restoring the existing web/dist resources resolved the build error.

Optimized WASM in the original web/tests/bridge.test.ts:95 case. Reused unmodified-engine host timing from s1-timeout-diagnosis.md (752.491 s) and the earlier coarse trace (696.842 s). One run per condition, overlapping external workloads and different release settings. No controlled overhead estimate or fixed platform speed ratio.

## Inclusive seconds

| Scope | Native | WASM |
|---|---:|---:|
| S1 handler | 521.0758 | 643.1457 |
| Turn 26 | 96.0080 | 82.8523 |
| Turn 39 | 87.0443 | 79.0538 |
| Turn 52 | 165.4673 | 265.8539 |
| Hire queue | 196.2076 | 190.5085 |
| Stock | 0.8368 | 0.8294 |
| Direct planning | 187.2649 | 179.9444 |
| Alternatives | 24.8428 | 27.0405 |
| Row loop through final choice | 161.7458 | 152.1368 |
| Direct trips * | 30.0556 | 56.9042 |
| Contracts | 70.3759 | 163.5533 |
| Annual signing | 70.3755 | 163.5528 |
| Widest gap | 69.6606 | 161.9008 |
| Carrier options * | 56.6413 | 131.1936 |
| Rows at source * | 50.9167 | 113.1243 |
| Company signing plan * | 11.9587 | 28.3064 |
| Final replanning | 0.2334 | 0.5442 |
| Deposit and insertion | 0.0003 | 0.0007 |
| Calendar rebuilds after signing | 0.4809 | 1.1067 |
| Outside both systems | 254.4923 | 289.0839 |

Nested times overlap. * estimates use sample mean × exact calls. Every 997th trip and every 101st contract subcall were timed with a fixed middle offset per turn. Of 56,259,887 trips, 56,429 were timed. Of 44,012 carrier searches, 436 were timed. Eligible rows use 1/97. Sampling bias, clock costs and instrumentation can push estimates above their parent. Other entries in this table time all invocations. Shared helpers (room, forecast, wholesale, agency, outside) also include other callers in the raw data. Summary CSVs select turns 26, 39, 52. The two 53-turn traces reconcile to host time and all 210 turn/scope call counts match. Vitest exit 1, timed out in 240000ms, 20 skipped by filter. Gameplay assertions remain unverified.

## Findings and constraints

- engine/fes-sim/src/agents/facilities/remote_sale.rs:137–201 and remote_sale/quotes.rs:189–229, 407–443, 539–618. 858,962 staged plans, 2,807,746 eligible rows, 56,259,887 direct trips checked, 367,209 reached local proceeds, 4 queue submissions. The rows timer includes the final choice. Each eligible row scans all markets for good availability and road horizon. No isolated timer proves how much the filter alone costs. Try lazy, ordered destination reuse within a single staged lot. Keep row capacity, assigned-row travel evidence, incumbent ties, existing employee preference, and stock restoration. Avoid sharing mutable quotes across lots.
- engine/fes-sim/src/agents/contract_system.rs:156–193, 353–398, 433–490 and contract_system/signing.rs:94–171, 204–237 and carriage_plan.rs:45–88, 199–250, 439+. At turn 52, 83 widest-gap calls, 87,320 ranking plan calls and 58 signatures. The sampled rows_at_source scan inside carrier_options is a stronger candidate than rebuilding the calendar 58 times. Consider an ascending per-source candidate index for one annual signing pass. Recheck mutable availability including bookings. Keep deposit, replanning, calendar rebuild, cache invalidation and signing order.
- Even deleting both complete phases arithmetically leaves more than 240 s on each measured trace. The residual is not an optimized runtime prediction. Further candidates include merchants and openHiring. Require stable tie order, RNG consumption, balances, goods ownership, reservation schedules, receipts and full 53-turn comparisons on identical inputs. Do not shorten the run or relax the existing test.

## Remaining time, disjoint seconds

| Stage | Native | WASM |
|---|---:|---:|
| Facility remote sale | 54.301 | 63.227 |
| Merchants | 51.512 | 59.900 |
| Hiring execution | 50.860 | 35.442 |
| Opening assignment | 23.007 | 32.068 |
| Tax and arrears | 13.614 | 26.503 |
| Statistics | 18.819 | 19.730 |
| Labor | 8.648 | 17.878 |
| Pricing | 13.873 | 14.806 |
| Other | 19.858 | 19.530 |

## Antigravity J-e2ebd55c · HOLD

Reuse the disjoint breakdown above before further runs. Next isolate destination iteration and verify state, then prioritize annual source indexing, then lot-scoped reuse if justified. Investigate remote sales, merchants and hiring execution separately. The reviewer proposed three or more controlled runs and a sub-200 s median as a margin. Neither is an approved gate. The observed spread does not establish its cause. Use field-level comparisons per project rules. No golden checks. The existing 240 s test still needs all gameplay assertions. No optimization authorized by this review.

## Evidence and reproduction
Temporary probes produced 11 parentheses warnings. Spelling check found only six inherited Lod occurrences.

D:/FES-work/ui-m1-p3/logs/s1diag23/

- instrumentation.diff · analyze.py · native/wasm (.jsonl, -weeks.csv, -scopes.csv, -summary.csv, -stages.csv)
- baseline.log · native.log · vitest.log · antigravity.txt · review-request.txt
- WASM SHA-256 aae511899f62df85d4d4750fb7221744d9cac6babb76a9e22f6bc4c731cd3cdd

```text
desktop/   cargo test --offline --locked --release --test profile -- --nocapture
engine/    cargo build --offline --locked --release --target wasm32-unknown-unknown -p fes-wasm
web/       wasm-bindgen --target web --out-dir src/sim/pkg <release>/fes_wasm.wasm  (0.2.100)
web/       node node_modules/binaryen/bin/wasm-opt src/sim/pkg/fes_wasm_bg.wasm -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-multivalue -o src/sim/pkg/fes_wasm_bg.wasm
web/       node node_modules/vitest/vitest.mjs run tests/bridge.test.ts -t "runs a scenario: intro, objectives, the offered contract accepted, results" --testTimeout 240000 --bail 1
S1_TRACE = <absolute log directory>/<native|wasm>.jsonl
logs/s1diag23/   python analyze.py
```

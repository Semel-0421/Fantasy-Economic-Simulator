# S1 startup inside the engine · 2026-12-16

**HOLD at UI-M1 rebase §3.5.** One optimized WASM trace found 696.842 s in the S1 host call. The 33 warmup advances consumed 565.865 s. Turn 52 alone took 276.097 s. No code fix or gate waiver. The call produced ok=true, turn 53, revision 0, but the single Vitest case timed out at the unchanged 240 s limit. No downstream gameplay acceptance is implied.

## Attribution

| Non-overlapping interval | Seconds | Share of S1 |
|---|---:|---:|
| Host entry through scenario definition and build entry | 0.024 | <0.01% |
| World and pipeline initialization | 0.915 | 0.13% |
| Opening assignment | 39.390 | 5.65% |
| History initialization | 0.036 | 0.01% |
| Prehistory 0–19 | 90.606 | 13.00% |
| Warmup 20–52 | 565.865 | 81.20% |
| Transition, finalization, session and reply | 0.005 | <0.01% |

The following cuts overlap the table above. Sum only within one breakdown. Times are seconds, rounded independently.

| Turn | Total | Facility hire queue | Contract system | Opening hire processing |
|---|---:|---:|---:|---:|
| 26 | 89.600 | 59.851 | <0.001 | 17.171 |
| 39 | 86.745 | 60.781 | <0.001 | 9.218 |
| 52 | 276.097 | 90.598 | 161.685 | 6.987 |

- These three turns took 452.442 s (64.93%). Facility hire queue intervals across all turns cost 211.230 s, contracts 161.685 s. Removing both intervals entirely would leave 323.927 s before the other test work. Even removing all three entire turns leaves 244.400 s. These are arithmetic bounds for this trace, not predictions.
- Under engine/fes-sim/src, pipeline.rs:195–226 queues hires at opening. On all three spikes the preceding marker was openEvidence. agents/facilities/remote_sale.rs:137–201 stages lots and maintains assigned rows. Its quotes.rs:539 onward compares automated rows and destinations. Candidate costs are unmeasured inside that interval.
- agents/contract_system.rs:156–193 runs weekly supply, then annual signing at a nonzero new year. clock.rs:5,28 and data/fullscale/config.csv:114 imply one such boundary at 52, up to eight signing iterations per nation. The system took only about 0.4 ms combined in the other 52 turns. Separate weekly work, widest_gap, plan_pair, payment, and CompanyCalendar rebuilds at 167 and 396 before attributing the cost. A prior contract can change funds and capacity.
- Other exclusive totals include merchants 67.982 s, opening hire processing 37.610 s, closeTax 27.249 s including arrears, and closeStatistics 21.704 s. Facility remote sales total 71.581 s across planned work, stock preparation and the remaining system interval. Do not count those markers again. Opening assignment includes 34.582 s through plan_opening, including preceding LOD work. Turn 25 took 9.407 s. The biggest spike here is the next year's opening, not the previous quarter close.

## Method and review

Codex Builder, effort unknown. codex/ui-m1-p3 at 7107e64 plus staged tree ed53a12f7a046d283fad20cafe96183cad7e487b, unchanged. One private copy, original bridge.test.ts:95 case only. Same nine CSVs, S1 seed 11, release wasm32, wasm-bindgen 0.2.100, wasm-opt -O3. The initial free-mode connection is outside the S1 denominator. performance.now stamps were buffered until host return. The 3,341 S1 stamps cover 53 contiguous advances. Intervals reconcile to the call and to each weekly duration. Timers include overhead, and each marker labels the interval ending there. The prior outer-only 752.491 s trace is a different run, not a controlled comparison. No native Tauri measurement. Build, binding and optimization exited 0. Scoped typos found only six pre-existing LOD terms. Vitest exited 1 (701.889 s case, 20 unrelated tests filtered). No other tests, changes to product code, commits or push.

Antigravity reviewed the measurements via agy CLI, conversation 515115db-8052-4aad-93ae-ce658524c746. Keep the gate. Next proposal is paired native and WASM measurements, then inner timings and counts before changing algorithms. Consider stable candidate indexes, immutable quote reuse and incremental calendar maintenance only if confirmed. Recheck tie order, RNG consumption, balances, ownership, contracts, receipts, all 53 advances and S1 behavior. No proof yet of quadratic scaling or rebuild dominance. A separate thread can improve responsiveness without reducing elapsed work.

## Artifacts

D:/FES-work/ui-m1-p3/logs/s1diag22/

trace.jsonl · sections.csv · weeks.csv · totals.csv · intervals.csv · instrumentation.diff · antigravity.txt · vitest.log

WASM SHA-256 d5388b51c0f06ea6f9e5ff362fdbeb2aaf013b860b65a56ab6cbb32132851e72

```text
cargo build --offline --locked -p fes-wasm --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir "$r/web/src/sim/pkg" "$b/target/wasm32-unknown-unknown/release/fes_wasm.wasm"
Set-Location "$r/web";node node_modules/binaryen/bin/wasm-opt src/sim/pkg/fes_wasm_bg.wasm -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-multivalue -o src/sim/pkg/fes_wasm_bg.wasm
node node_modules/vitest/vitest.mjs run tests/bridge.test.ts -t "runs a scenario: intro, objectives, the offered contract accepted, results" --testTimeout 240000 --bail 1
```

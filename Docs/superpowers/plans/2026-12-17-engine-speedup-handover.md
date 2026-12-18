# Engine speed-up handover (2026-12-17)

A new session reads only this note, `AGENTS.md`, `Docs/superpowers/agent-rules.md` and sections 13–19 of the [integrated plan](2026-12-17-engine-speedup-integrated.md), then continues. Korean copy: [handover.ko.md](2026-12-17-engine-speedup-handover.ko.md).

## 1. Goal and policy

- **Goal**: fullscale seed 1, 52 play weeks, total run time to 10% of the original: run B 179.17 s → 17.9 s. Cloud numbers are references; acceptance is the before/after ratio measured the same way on a Windows machine.
- **Release target**: Steam native desktop, Windows first. No wasm/browser (removal plan approved 2026-12-17; the frontend side is separating wasm while wiring the Tauri shell, so Claude and the engine lanes do not touch [remove-wasm](2026-12-17-remove-wasm.md) and the wasm32 compile check is dropped from engine speed-up verification). The front end is Codex's Tauri native shell.
- **Owner policy**: result changes are allowed, but all work in this stage has been result-identical. Keep determinism, accounting exactness, NPC and market counts, old-save compatibility. Shadow checks (testing builds compare against the old computation) are mandatory.
- **Rollback method**: keep the undo-log checkpoint (R1, copy on first write and edit logs).

## 2. Current state

- Branch `claude/relaxed-gates-83gt3t`; engine work pushed up to `19442c7`. No PR unless asked.
- Latest measurement (section 19, cloud Linux 4 cores, one run): 4 workers **47.47 s** (3.77x against the original), 1 worker 57.96 s (includes machine noise). 29.6 s to the target.
- Largest systems left (4 workers, s): merchants 10.2 (wholesale bids 2.9), hiring queue 5.4, open quarter 5.6 (succession release 3.1), pricing 5.4, remote sale 4.4, production 3.9, requests 2.6, `finish:stats` 2.6, contracts 1.9, credit 1.0.
- Measurement summary: `Docs/superpowers/research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv` (one column per stage). The raw profile CSVs remain in commit `19442c7`.
- Parallel groundwork: `ForkJoin::map` in `engine/fes-sim/src/parallel.rs` (per-worker scratch and probe sinks). Worker count from env `FES_WORKERS` or the core count (at most 8), `SimulationBuilder::workers(n)`; always 1 on wasm32. `SimContext: Sync` is asserted at compile time.

## 3. Next work (suggested order)

1. **Tax assessment in closing settlements** (`closing/final_estate/assess_tax` 1.79 s, `closing/settle` 2.24 s). The former item 1, the incremental sale currency refresh, already worked (`retitled_calls` 107, no cell to read again, 0.22 s of refreshes during closings). See section 20.2 of the integrated plan.
2. **Parallel remote sale** (`agents.facility_remote_sale` 4.4 s). Reuse the hiring queue's `StagedTitle`, `HireEvaluator`, `fork`, `PassRows`. A successful sale changes contracts, cargo, shelf lots and cash, so: survey a batch in parallel → apply in order → after the first success drop the rest and survey again. Measure the sale success rate with a counter first.
3. Re-analyse **pricing** (5.4 s), the **merchant retail queue and execute**, and **`finish:stats`**.
4. **Parallel candidates in requests and credit**: `post_towns` `household_wish` and scan, credit `finance_candidates` are read-only per cell → concatenate in cell order. `lines_of` is built twice per turn (production and requests); sharing needs a dirty flag.
5. Per batch: merge → verify once → measure → add a plan section (KO+EN) → add a column to the summary → commit and push.

## 4. Verification (once per batch; push only if all pass)

The wasm32 check is dropped from engine speed-up verification (the frontend side is separating wasm).

```bash
cd engine && cargo fmt --check && cargo check -p fes-sim --all-targets --all-features && cargo check -p fes-sim && bash scripts/check_file_length.sh
```

Harness: `Docs/superpowers/research/2026-12-16-refactor-baseline` (`fes-refactor-baseline`). Data `../../../../data`, reference digests `../2026-12-16-engine-exact-speedups/digests/{fullscale-seed1,fullscale-seed2,s1-seed11}.csv`.

1. Build: `cargo +1.99.1 build --locked --release`; shadow: `CARGO_TARGET_DIR=$PWD/target-shadow cargo +1.99.1 build --locked --release --no-default-features --features shadow`.
2. Measure (alone): `FES_WORKERS=1` and `4`, `--dataset fullscale --seed 1 --pass profile > prof-wN.csv`.
3. Compare (may run together, vary the worker count):
   - seed 1, 4 workers: `--pass normal --invariants --keep-going --digest fs1.csv --section-digest fs1-sec.csv --save-check auto --save-check-weeks 4`
   - shadow, 3 workers: `target-shadow/...` seed 1 `--invariants --keep-going --digest sh1.csv`
   - seed 2 with 8 workers, S1 (`--dataset s1`) with 2, seed 1 with 1
   - each `python3 compare.py reference.csv result.csv` → "identical N turns" (73, 73, 54)
4. `cd engine && cargo run -q -p fes-golden -- check --fixtures fixtures`, then the same with `--steps`. **Check the exit code is 0 before pushing** (missed once with the auction fix, which had to be reverted).
5. Faults: in the harness folder `CARGO_TARGET_DIR=$PWD/target-shadow cargo +1.99.1 test --locked --release --no-default-features --features shadow --test faults` → 21 pass.

Keep run output in the scratchpad. **Do not commit raw profile CSVs**; add a column to the summary.

## 5. Subagents

- Model and effort per `agent-rules.md`: Opus for engine design, determinism and parallel work; Sonnet at high effort for well-scoped fixes and probes; Haiku/Sonnet at low effort for recording and aggregation.
- Each agent: `isolation: worktree`, shared target `CARGO_TARGET_DIR=/home/user/Fantasy-Economic-Simulator/engine/target`. Allowed: `cargo fmt --check`, `cargo check` (all-targets/all-features, plain; wasm32 check dropped), its own tests (`touch fes-sim/src/lib.rs` first, confirm test names). No simulation or release build (disk, time). Commit, never push.
- Brief must state: result-identical for any worker count, no save format change, `#[cfg(feature = "testing")]` shadow checks, tests with 1, 2 and several workers, probes (wall-clock row, counters), no `RefCell`/`Cell`/`Rc` reachable from `SimContext`, no `unsafe`, no new dependency, no Mutex on hot paths, files ≤1000 lines (do not grow `hiring/lifecycle.rs` 992, `economy/markets/lots.rs` 979, `agents/facilities/lots.rs` ~999), file scopes separated between agents, commit or leave a handover note near a usage limit.
- Commit trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and a `Claude-Session:` line. No other model identifiers in pushed artifacts.
- Merge with `--no-ff`. The counter list in `engine/fes-sim/src/probe.rs` often conflicts (keep both sides).

## 6. Environment

- Disk is small (about 10 GB free). Delete `engine/target/debug/incremental` when it grows to several GB; remove merged worktrees with `git worktree remove`.
- The shared target can run another worktree's stale test binary → `touch fes-sim/src/lib.rs`.
- The cloud session cannot attach the user's PC (do not request it). Report times in KST.
- When the stop hook asks to push, push engine work only after verification passes.

## 7. Owner decisions and held items

- **PC before/after measurement**: a prompt for local Codex was given to the user (base `6a00c8c` vs latest, fullscale seed 1 `--weeks 13`, default and 1 thread). Record results in the plan as ratios, never mixed with cloud numbers.
- **wasm removal plan**: approved 2026-12-17. Decisions are in section 3 of the plan (turn bench moves to the native harness, `web` and `release` workflows keep static checks only, the last Pages deployment stays). The frontend side carries it out while wiring the Tauri shell; Claude and the engine lanes do not touch it.
- **Deferred to the balancing pass**: auction close defect fix (commit `7e20d09`, reverted by `6785bef`; changes golden fixtures, needs re-recording), R3 rule, NPC bankruptcy and storage-debt blocks, fixture re-record (owner confirmation needed).
- **Held commit**: LOD mode 1 lock `0c7b18d` is not on the remote; kept as [held/0c7b18d-lod-mode-1.patch](held/0c7b18d-lod-mode-1.patch). Apply it with the LOD aggregate-code removal plan.
- **Deferred**: test-shortening task 6, clippy cleanup, 5 known failing tests, full nextest, `fes-golden --runs`, cleanup of shadow and probe code (after the optimisation ends).

## 8. Rules in short

- Report to the user in Korean, concisely. Separate measured from estimated; never sum or chain numbers across seeds or runs.
- Stage by path (no `git add -A`). Never commit `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB, secrets. No force push or history rewrite. Re-record fixtures only when a plan step says so and the owner confirms.

## 9. Split of work: develop locally, verify and measure in the cloud (owner decision 2026-12-17)

Basis: the Windows PC before/after check (`origin/claude/windows-speed-check`, `b07d484`) gave the same play-13-week ratio for the same commit pair on Windows and in the cloud, 3.32x. The effect of result-identical optimisations is judged from cloud measurements. No re-measurement.

**Local Windows development session**
1. At start, `git fetch origin claude/relaxed-gates-83gt3t`; never overwrite local-only changes.
2. Write code and run only light checks: `cargo fmt --check`, `cargo check` (all-targets/all-features, plain; wasm32 check dropped), its own unit tests, the file length check (Git Bash). Do not run the year-long comparisons, golden `--steps`, fault tests or profile measurements locally.
3. When a batch is ready, commit and push to the working branch and ask for cloud verification. Engine changes stay on this working branch until verified.
4. Command mapping: `FES_WORKERS=4 cmd` → `$env:FES_WORKERS=4; cmd; Remove-Item Env:FES_WORKERS`, `python3` → `python`/`py -3`, shell scripts with Git Bash, outputs in a temporary folder outside the repository.

**Cloud verification session**
1. Fetch the branch tip and run section 4 as written (worker counts 1, 2, 3, 4, 8; runs may go in parallel).
2. If all pass, add a column to the measurement summary, record a plan section and push. If anything fails, do not push; report which branch or section diverged.
3. Follow the disk rules of section 6.

**PC measurement**: once, when the optimisation is being wrapped up (parallel gains show more on the PC's 8 cores than on the cloud's 4, so it is the final check). Otherwise judge from cloud numbers; never mix the two environments' numbers, compare ratios only. The 52-week PC timing at the latest commit is section 20 of the integrated plan (base 258.14 s, default 51.44 s = 5.02x, 1 worker 112.82 s; the cloud gave 3.77x for the same commit).

**No double pushes**: two sessions never push to the same branch at once. Before pushing, `git fetch` and confirm the remote tip is the one you started from.

## 10. Batch for cloud verification: nine lanes plus review fixes (2026-12-18)

Built locally by Claude subagents on the owner's instruction ("skip all tests, do all the optimisation, go straight to the final test"). Only light checks ran locally: `cargo fmt --check`, `cargo check -p fes-sim --all-targets --all-features`, plain `cargo check -p fes-sim`, file length. **No test, simulation, golden check or measurement has run on this batch.** wasm is not checked (the frontend side is removing it).

Lanes (merged with `--no-ff` on top of `432a4a8`; estimates are lane authors' guesses, cloud 4 workers):

| Lane | Commit | Change | Estimate |
|---|---|---|---|
| closing | `3891c4a` | accrual retirement deferred to one pass in `settle_continuing_companies`; payroll rows from employment records; exit inventory reads only the company's shelf cells; custody estate skips empty debt ranks | 2.0-2.4 s |
| remotesale | `d9ca7bc` | remote sale surveyed in parallel windows, applied in lot order, discard and refork after each chosen sale | 2.0-2.5 s |
| pricing | `076e3b4` | owner currency table, parallel exchange setup and shelf offers, offer kept after own withdrawal, parallel wish survey | 1.2-1.8 s |
| merchants | `5f1b77e` | cell-indexed bids, node values and route permission remembered per search, parallel household needs, queues with no due order skipped | 1.5-2.8 s |
| finish | `bd1c4d2` | parallel quarter fold and weekly company tax read, one ledger walk at quarter end, parallel sale-currency refresh | 1.3-1.7 s |
| reqcredit | `38730c8` | lines cache shared by production and requests (and across turns), parallel town scan, finance candidates and working-cash survey, request economics memo, early stop in production reach | 1.5-2.5 s |
| hiring | `a9f4565` | rows with no room toward any destination screened out before trip sampling | 1.3-1.6 s |
| contracts | `0a15588` | outside freight quotes priced once per signing run, party index | 1.1-1.3 s |
| banksdef | `9563e51` | defense purchase reads each cell's units once; new sub-timers for banks and defense | 0.1-0.25 s |

Review (Antigravity CLI and a ponytail review) found no result-changing bug in release builds. Fixes merged after it: `ffb3798` (remote sale: testing builds staged a lot twice on the staged path, which would have made the shadow run diverge; new test `sale_pass_tests.rs` over 1/2/4 workers and small windows, not yet run), `0ca4d35` (lines cache key covers every `lines_of` input, `RoadDistances` generation; test-only immediate retirement path removed; deferred retirements also run when `apply_exits` fails), `e5195da` (shared `ForkJoin::map_ranges`/`flat_map_ranges`/`map_ranges_with` in `parallel.rs`, one household wish body, one owner-currency rule, guard in `transfer_facility_title`).

**What the cloud session should do**
1. Run section 4 in full on the branch tip (no wasm check). Expect "identical N turns" (seed 1 and 2: 73, S1: 54) at every worker count, shadow build with 3 workers, golden check with `--steps` exit 0, faults 21 passed, and `cargo test` including the new `sale_pass_tests` (if it fails only on `choices > 0`, the test world sells nothing at turn 13: move it to a later turn, do not weaken the equality checks).
2. Assumptions the shadow run must confirm, and where to look if it fails:
   - closing: nothing reads `company_tax.accruals()` by position between `apply_exits` and `settle_continuing_companies` (`agents/intermediation/tax/retiring.rs`).
   - remotesale: staging then unstaging a lot whose holder carries none of its good leaves `CargoTable` unchanged (`remote_sale/sale_pass.rs`, `unstocked`).
   - reqcredit: no lot ever offers fewer than zero units (`production/job.rs` `reach_short`); the lines cache key is complete (`production/lines_cache.rs`).
   - contracts: an outside quote reads nothing signing writes (`contract_system/carriage_plan/outside_costs.rs`).
3. If one lane breaks identity, revert only that lane's merge commit (`git revert -m 1 <merge>`), re-run, and report which lane.
4. If all pass: measure 52 played weeks (default workers and 1 worker), add a column to the measurement summary and a plan section (KO/EN) with the new counters, then push.

New counters and timers are listed in each lane commit message and appended at the end of `probe.rs`.

## 11. Round-2 batch for cloud verification (2026-12-18)

Base `c95b40f` (section 21 of the integrated plan: 30.48 s at 4 workers, cloud goal 17.9 s). Built locally by Claude subagents under the same rules as section 10: only fmt, `cargo check` (all-targets/all-features and plain) and file length ran; **no test, simulation, golden check or measurement has run on this batch**. wasm not checked.

| Lane | Commit | Change | Estimate (4 workers) |
|---|---|---|---|
| custody2 | `d599dc0` | one title index per merchant bankruptcy pass; custody close reads the debt table once (`DueRanks` reused); bank auction titles read lot owners only | 1.1-1.6 s |
| merchants2 | `adaeebc` | one-walk `LotBook::available_to`; bids keep the search's route permissions; dealer bid read once; two best request sources kept while scanning; parallel `refresh_needs` stock read; new `try_start_trip/*` sub-timers | 0.4-0.7 s |
| production2 | `9fc685d` | production job surveyed in facility batches on several threads, applied in facility order; changed cells marked and lines that read them re-read; job.rs split (996 -> 693 lines) | 0.6-1.2 s |
| opening2 | `955ca50` | parallel range scans for valuations, debts, agent cash and group rows at quarter opening; early returns in two closing debt passes | 0.6-1.0 s |
| contracts2 | `44f57fc` | outside quote key (row, shipper currency, lane); group utilisation cached for the signing run; licence draw once per row | 0.5-0.7 s |
| pricing2 | `a5f6b8e` | per-pass cell titles table; withdrawal and purchase skips when nothing is free; reach cells found once; parallel price steps (agency cells and currency-pair passes stay serial) | 0.6-1.1 s |
| quotes2 | `5a246b4` | stock from the shared lines cache; outside carrier room and employed-row memos; hiring row plan memo; unit values kept across sales; hiring batch 4096 -> 16384 | about 1-2 s |

Review: Antigravity CLI and a ponytail review found no result-changing bug and no testing-only code that writes state. Fixes merged after it: `ff8a700` (testing asserts on the two closing-debt skips with shared predicates; no group-row scan for entrants; `carriage/quote.rs` 994 -> 827 lines via `quote/prospect.rs`; precondition assert in merchant bids), `0b79e2c` (one `OwnerCells` title index used by both bankruptcy passes; `BankruptTitles` rename; test-only `go_bankrupt` removed), `7f4a11b` (worker-count tests: `production/job/survey_tests.rs`, `pricing/reprice/step_survey_tests.rs`, `hiring/scans_tests.rs`, all comparing parallel and serial at 1/2/4 workers with lowered thresholds; testing-only pricing shadow no longer bumps probe counters).

**What the cloud session should do**
1. Section 4 in full on the branch tip, as in section 10, including `cargo test` with the three new test files. A new test that fails only on its "the parallel path was really taken" assertion means the test world is too small: adjust the world or turn, do not weaken the equality checks.
2. Assumptions the shadow run must confirm: production marks every lot write and re-reads lines that read a marked cell (`production/job/survey.rs`, `purchase.rs`, `output.rs`); within a bankruptcy pass the shelf only gains lots at the end of cells (`OwnerCells::has_title`); the shipper reaches outside quotes only through its currency and signing never changes group utilisation (`contract_system/carriage_plan/outside_costs.rs`); pricing refreshes a cell's titles on every withdrawal, purchase and spoilage (`economy/pricing/titles.rs`); the quotes2 memos are cleared after each sale (`remote_sale/scratch.rs`).
3. If a lane breaks identity, revert only its merge commit and report which.
4. If all pass: measure 52 played weeks (default and 1 worker), add the summary columns and a plan section (KO/EN), push. Check the new counters `production_job.lines_reread_after_a_change`, `contracts.outside_quotes.reused`, `opening_scans.parallel`, `queue_facility_hires.row_plans_reused` and the `try_start_trip/*` timers to pick round 3.

## 12. Round-3 batch (2026-12-18)

Base `c0ec38c` (section 11, round 2, pushed but not yet verified or measured). Built by Codex CLI lanes (Claude usage was low); Claude merged and committed. Only fmt, `cargo check` (all-targets/all-features and plain) and file length ran; **no test, simulation, golden check or measurement**.

| Lane | Commit | Change | Estimate (4 workers) |
|---|---|---|---|
| tax3 | `f4eeeed` | per-pass index of each company's encumbered cargo for exits; weekly company tax surveys accruals in parallel, pays in company order | 0.1-0.3 s |
| merchants3 | `0d215dc` | `try_start_trip` reuses first-stop sale value, dealer bid and affordability per destination cell (invalidated on household-demand and bid-remainder writes); wholesale bids precompute region household orders before the fork | 0.2-0.6 s |
| opening3 | `61dc1b2` | opening candidates surveyed in parallel, picked in order, re-surveyed when an earlier pick changed a reservation they read; parallel cargo survey; weekly dispatch reuses the group utilisation cache | 0.2-0.5 s |

Review (Antigravity CLI, ponytail): one must-fix, the exit cargo index could go stale when custody returns moved cargo in the same scope. Fixes: `325e649` (index scope narrowed to the exit actions after `release_mandatory`; custody returns and relocation asset moves drop it; regression test `cargo/tax_tests.rs`), `99ce667` (opening shadow no longer copies the selection loop; `carriage_plan.rs` 996 -> 860 and `opportunities.rs` 981 -> 904 lines; duplicate counter removed; opening re-survey test at 1/2/4 workers).

**Cloud session:** verify sections 11 and 12 together on the branch tip, as in section 11. If identity breaks, bisect by reverting merge commits round-3 first. New counters: `opening_candidates.{parallel,serial_fallback,resurveyed}`, `contracts.dispatch_utilisation.{read,reused}`, exit-stock index counters, `MerchantStopReused`.

## 13. Profile-guided optimisation (PGO) measurement (2026-12-18)

`bash engine/scripts/pgo_build.sh [WEEKS=26]` builds the harness (`fes-refactor-baseline`) with `-Cprofile-generate`, runs it on fullscale, seed 1, WEEKS weeks (`--pass normal`), merges the profile with `llvm-profdata` (rustup component `llvm-tools-preview`; the script prints the `rustup component add` command if it is missing) and rebuilds with `-Cprofile-use` into `target-pgo/use/`. No source, dependency, target-cpu, allocator or panic change. Env: `TOOLCHAIN` (default `+1.99.1`), `PGO_DIR`.

Cloud measurement: use the same source commit and the same seed (fullscale, seed 1, 52 weeks, `--pass profile`) for both the normal release (section 4 build) and `target-pgo/use/release/fes-refactor-baseline`; run each with `FES_WORKERS=1` and with the default worker count, alone on the machine. Report both totals as two summary columns (PGO is a build option, not a code change).

Results must stay identical: run the section 4 comparisons once on the PGO binary (digest compare at least seed 1 with 4 workers, plus 1 worker; expect "identical 73 turns"). Any difference means stop and report; do not adopt PGO.

## 14. Merchant detail measurement (2026-12-18)

Purpose: find where the serial merchant row loop spends its time (`merchants/execute/rows`, 2.92 s of 6.36 s at 4 workers in section 23). Measurement only: no code change to verify beyond new probe timers.

New sampled timers (one search in 32 is timed, `STEP_SAMPLE_EVERY`), under `merchants/execute/rows/step_sampled/act/try_start_trip/weigh_cells/`: `prepare` (stocked cell list and route slots), `stock` (the lot query per cell) and `routes` (the route loop per cell with stock).

**Scope: do only the steps below.** Skip everything else in section 4 and earlier sections: no golden check, no fault injection, no invariants, no save/load check, no other seeds or worker counts, no result comparison, no PGO build, no compile or clippy runs beyond the one release build. The new timers only read the clock.

1. Build the section 4 release (normal build only; no PGO) at this commit and run fullscale, seed 1, 52 weeks, `--pass profile`, with `FES_WORKERS=1` and with the default worker count.
2. Add summary columns `stage12-w1-run1` and `stage12-w4-run1`. In both new columns, write the `timer_s` row of **every** timer name that starts with `merchants/` or `wholesale_bids/` (not only the rows already in the summary), including all `step_sampled/*` and `try_start_trip/*` rows. Older columns may stay empty for the new rows.
3. In a short plan section (KO/EN), give a table of the `try_start_trip/*` and `weigh_cells/*` timers multiplied by 32 (the estimated full time), next to `merchants/execute/rows`. Do not commit the raw profile CSV.

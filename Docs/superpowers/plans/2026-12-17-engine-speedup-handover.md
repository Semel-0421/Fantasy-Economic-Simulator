# Engine speed-up handover (2026-12-17)

A new session reads only this note, `AGENTS.md`, `Docs/superpowers/agent-rules.md` and sections 13–19 of the [integrated plan](2026-12-17-engine-speedup-integrated.md), then continues. Korean copy: [handover.ko.md](2026-12-17-engine-speedup-handover.ko.md).

## 1. Goal and policy

- **Goal**: fullscale seed 1, 52 play weeks, total run time to 10% of the original: run B 179.17 s → 17.9 s. Cloud numbers are references; acceptance is the before/after ratio measured the same way on a Windows machine.
- **Release target**: Steam native desktop, Windows first. No wasm/browser (removal plan awaits approval; CI still compiles wasm).
- **Owner policy**: result changes are allowed, but all work in this stage has been result-identical. Keep determinism, accounting exactness, NPC and market counts, old-save compatibility. Shadow checks (testing builds compare against the old computation) are mandatory.
- **Rollback method**: keep the undo-log checkpoint (R1, copy on first write and edit logs).

## 2. Current state

- Branch `claude/relaxed-gates-83gt3t`; engine work pushed up to `19442c7`. No PR unless asked.
- Latest measurement (section 19, cloud Linux 4 cores, one run): 4 workers **47.47 s** (3.77x against the original), 1 worker 57.96 s (includes machine noise). 29.6 s to the target.
- Largest systems left (4 workers, s): merchants 10.2 (wholesale bids 2.9), hiring queue 5.4, open quarter 5.6 (succession release 3.1), pricing 5.4, remote sale 4.4, production 3.9, requests 2.6, `finish:stats` 2.6, contracts 1.9, credit 1.0.
- Measurement summary: `Docs/superpowers/research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv` (one column per stage). The raw profile CSVs remain in commit `19442c7`.
- Parallel groundwork: `ForkJoin::map` in `engine/fes-sim/src/parallel.rs` (per-worker scratch and probe sinks). Worker count from env `FES_WORKERS` or the core count (at most 8), `SimulationBuilder::workers(n)`; always 1 on wasm32. `SimContext: Sync` is asserted at compile time.

## 3. Next work (suggested order)

1. **Check the incremental sale currency refresh.** In the section 19 run the `refresh_sale_currencies.retitled_*` counters were 0 (the incremental path was never taken; full refreshes visited 22.95 million lots). Look at `economy/markets/lots/succession/shelf_owners.rs`, the full refresh call in `hiring/checkpoint.rs` and the sync point at `hiring/valuation.rs:108`. Much of the 3.1 s succession release remains.
2. **Parallel remote sale** (`agents.facility_remote_sale` 4.4 s). Reuse the hiring queue's `StagedTitle`, `HireEvaluator`, `fork`, `PassRows`. A successful sale changes contracts, cargo, shelf lots and cash, so: survey a batch in parallel → apply in order → after the first success drop the rest and survey again. Measure the sale success rate with a counter first.
3. Re-analyse **pricing** (5.4 s), the **merchant retail queue and execute**, and **`finish:stats`**.
4. **Parallel candidates in requests and credit**: `post_towns` `household_wish` and scan, credit `finance_candidates` are read-only per cell → concatenate in cell order. `lines_of` is built twice per turn (production and requests); sharing needs a dirty flag.
5. Per batch: merge → verify once → measure → add a plan section (KO+EN) → add a column to the summary → commit and push.

## 4. Verification (once per batch; push only if all pass)

```bash
cd engine && cargo fmt --check && cargo check -p fes-sim --all-targets --all-features && cargo check -p fes-sim && cargo check -p fes-sim --target wasm32-unknown-unknown && bash scripts/check_file_length.sh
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
- Each agent: `isolation: worktree`, shared target `CARGO_TARGET_DIR=/home/user/Fantasy-Economic-Simulator/engine/target`. Allowed: `cargo fmt --check`, `cargo check` (all-targets/all-features, plain, wasm32), its own tests (`touch fes-sim/src/lib.rs` first, confirm test names). No simulation or release build (disk, time). Commit, never push.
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
- **wasm removal plan**: awaiting approval (3 sub-decisions).
- **Deferred to the balancing pass**: auction close defect fix (commit `7e20d09`, reverted by `6785bef`; changes golden fixtures, needs re-recording), R3 rule, NPC bankruptcy and storage-debt blocks, fixture re-record (owner confirmation needed).
- **Held commit**: LOD mode 1 lock `0c7b18d` is not on the remote; kept as [held/0c7b18d-lod-mode-1.patch](held/0c7b18d-lod-mode-1.patch). Apply it with the LOD aggregate-code removal plan.
- **Deferred**: test-shortening task 6, clippy cleanup, 5 known failing tests, full nextest, `fes-golden --runs`, cleanup of shadow and probe code (after the optimisation ends).

## 8. Rules in short

- Report to the user in Korean, concisely. Separate measured from estimated; never sum or chain numbers across seeds or runs.
- Stage by path (no `git add -A`). Never commit `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB, secrets. No force push or history rewrite. Re-record fixtures only when a plan step says so and the owner confirms.

## 9. Continuing on local Windows (do this automatically at session start)

A session reading this note first checks where it runs. On Windows it does the steps below in order without asking the user, then continues with section 3. The commands in sections 4–6 are written for cloud Linux; translate them with the table below.

1. **Branch.** `git fetch origin claude/relaxed-gates-83gt3t`, switch to that branch and confirm it matches the remote tip. If there are local-only changes, do not overwrite them; tell the user.
2. **Tools.** If `rustup toolchain list` lacks 1.99.1, run `rustup toolchain install 1.99.1`. Find `python` (or `py -3`) and Git Bash (`bash`) and use them below. If one is missing, report only what is missing.
3. **Machine record.** Record CPU, cores and threads, memory and free disk for the measurement reports. Use one shared build folder, `CARGO_TARGET_DIR=<repo>\engine\target`.
4. **Command mapping.**
   - Environment variable: `FES_WORKERS=4 cmd` → PowerShell `$env:FES_WORKERS=4; cmd; Remove-Item Env:FES_WORKERS`
   - Executable: `target/release/fes-refactor-baseline` → `target\release\fes-refactor-baseline.exe`
   - Shell scripts: run `bash scripts/check_file_length.sh` with Git Bash
   - `python3` → `python` or `py -3`
   - `/tmp/...` scratch → a temporary folder outside the repository (e.g. `%TEMP%\fes-verify`). Never leave result files in the repository.
5. **Memory.** With less than 32 GB of memory, run the comparisons of section 4 step 3 one after another, not together. Keep the worker-count mix (1, 2, 3, 4, 8).
6. **Measurement baseline.** This machine is the acceptance machine. Once, measure base commit `6a00c8c` and the current tip under the same conditions (fullscale seed 1, 52 weeks, default worker count and `FES_WORKERS=1`) and record them in a new plan section; afterwards compare batches only with this machine's numbers under the same conditions. Never mix them with cloud numbers.
7. **Subagents.** Follow section 5, changing only the shared build folder path to this machine's. With enough disk, the cleanup rules of section 6 may be skipped.
8. **No double work.** The cloud session stopped on 2026-12-17. To avoid two sessions pushing to the same branch, check the tip with `git log origin/claude/relaxed-gates-83gt3t -1` before starting.

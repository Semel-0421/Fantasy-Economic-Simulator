# Plan to remove the wasm build · 2026-12-17

Owner decision (2026-12-17): Remove the wasm build and its checks now, all of them. The release target is the Steam native desktop (Windows first). The browser is not used.

This document is a plan. The frontend side carries out the wasm separation while wiring the Tauri frontend; Claude and the engine lanes do not touch it. The research was done only by reading the files at commit e1edf93.

## 1. What stops when we remove it

The owner must know these results before work starts.

| Item | Now | After removal |
|---|---|---|
| Game UI `web/` | Runs the wasm engine in a web worker (`web/src/sim/worker.ts`, `host.ts`, `scripts/prepare.mjs`) | The simulation cannot run. The UI code and assets stay, but they are not connected to an engine |
| `web` workflow (`.github/workflows/web.yml`) | A push to the `rust-port` branch builds wasm, runs smoke and UI checks, then deploys to Pages | It fails because there is no engine to build. The playable web deploy stops |
| `release` workflow (`.github/workflows/release.yml`) | When a tag is set, it runs the wasm turn bench and then builds | The bench and the build fail |
| Repository rule 16 (`agent-rules.md`) | After an engine change, run the wasm turn bench in `web/bench` (worst case under 1 second, average under 0.7 seconds, `ceiling.json`) | It cannot run. It must be replaced with a native bench |
| Check list in the repository rules (`agent-rules.md` line 67) | `cargo check -p fes-sim --target wasm32-unknown-unknown` | Delete it |
| Codex frontend asset work | Starts the UI in `web/` to check it | The UI cannot start without an engine. Work on the asset files themselves can continue |

**How to connect the native engine to the UI (the desktop shell) is not in the scope of this plan.** Until that design is done, there is no playable UI.

## 2. Scope

### What to delete

- The whole `engine/fes-wasm/` crate (`src/lib.rs` 259 lines, `tests/node.rs`)
- `fes-wasm` in `members` of `engine/Cargo.toml`, and the resulting update of `engine/Cargo.lock` (`wasm-bindgen`, `serde-wasm-bindgen`, `wasm-bindgen-test` and their dependencies)
- The `[target.wasm32-unknown-unknown]` runner setting in `engine/.cargo/config.toml`
- `targets = ["wasm32-unknown-unknown"]` in `engine/rust-toolchain.toml`
- `binary_id(=fes-wasm::node)` at line 31 of `engine/.config/nextest.toml`
- The `wasm32` branch at `engine/fes-sim/src/replay.rs:402-415` (keep only the native version of `timed`)
- The wasm target install and `cargo check … --target wasm32-unknown-unknown` in `.github/workflows/engine.yml`
- The steps that build `web/src/sim/pkg`: the wasm part of `web/scripts/prepare.mjs`, the `wasm` script in `web/package.json`, the `wasm-bindgen` exception in `web/knip.json`, and the `fes-wasm` path in `web/.jscpd.json`

### What to stop (do not delete)

- `.github/workflows/web.yml`, `.github/workflows/release.yml`, `.github/actions/web-build/`: Keep only manual runs, or turn the jobs off. They will be used again in the desktop shell design.
- `web/src/sim/worker.ts`, `host.ts`, `web/bench/`: Leave them as they are. They show where the engine is called. If type checks or tests break, exclude them from those checks.

### Documents to change

- `Docs/superpowers/agent-rules.md` and `.ko.md`: Replace rule 16 (turn bench) with a native harness measurement, and remove the wasm check from the check list. **This changes a rules document, so the owner confirms the wording.**
- `Docs/superpowers/delivery.md`, `AGENTS.md`: Mark the wasm build and the Pages deploy description as "stopped".

### What we do not do

- Delete the UI code and assets in `web/`
- Implement the desktop shell
- Change engine rules or numbers

## 3. What must be decided

1. **Replacement for the turn bench.** Either move the criteria of rule 16 (worst case under 1 second, average under 0.7 seconds) to the values of the native harness (`Docs/superpowers/research/2026-12-16-refactor-baseline/`), or replace them with the pass criteria of the speed improvement plan (before and after ratio, 1 year and 5 years). We recommend the second.
2. **`web` and `release` workflows.** Either turn them off, or keep only the static checks on the UI side (lint, type check, unit tests that do not need an engine). We recommend keeping only the static checks. Then the asset work of Codex is still checked.
3. **Pages deploy of the `rust-port` branch.** Either leave the last deployed build as it is, or take it down.

### Decisions (owner, 2026-12-17)

The plan is approved.

1. **Turn bench** moves to the native harness: rule 16's criteria (worst case under 1 second, average under 0.7 seconds) apply to the values of `Docs/superpowers/research/2026-12-16-refactor-baseline/`.
2. **`web` and `release` workflows** keep static checks only (lint, type check, unit tests that need no engine).
3. **Pages**: the last deployed build stays.

Section 1's "no playable screen" no longer holds: the front end is Codex's Tauri native shell, which is being tried against an older engine. Removing wasm does not affect it. Whether Codex's branch uses `web/scripts/prepare.mjs` or `web/src/sim/` (section 6) is checked in task 3.

Ownership (2026-12-18): the frontend side separates wasm while wiring the Tauri frontend; Claude and the engine lanes do not touch it.

## 4. Tasks

| # | Task | Pass condition |
|---|---|---|
| 1 | Remove the `fes-wasm` crate and the workspace settings, and clean up the branch in `replay.rs` | `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo check --workspace --all-targets --all-features`, and `fes-golden check` (normal and `--steps`) give the same result as before the change. The harness digest is the same on every turn at fullscale seed 1 |
| 2 | Remove the wasm steps from `engine.yml` | The workflow passes |
| 3 | Clean up the `web` and `release` workflows and the `web/` scripts (following the decisions in section 3) | The checks that remain pass. Write the jobs that were turned off in the documents |
| 4 | Update the rules document and the delivery document | The owner confirms the wording |

Task 1 does not change the behavior of the engine. `timed` in `replay.rs` only measures time.

## 5. Rollback

All changes are a set of commits on one branch. To roll back, revert those commits. Revert `engine/Cargo.lock` together with them.

## 6. What we could not check

- How many of the tests in `web/` run without wasm.
- Whether the frontend branch that Codex is working on now touches `web/scripts/prepare.mjs` or `web/src/sim/`.
- The relation between the `rust-port` branch and this branch. `web.yml` runs only on `rust-port`.

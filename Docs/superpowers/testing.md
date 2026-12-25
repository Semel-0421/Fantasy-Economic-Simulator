# Tests

How the engine test suite is laid out and run (2026-12-19, branch `claude/build-memory`).

## Running

Run from `engine/`. A full run is heavy on memory and CPU, so tell the user before you start one.

**Where tests run (user, 2026-12-19).** On the user's PC, run only the checks a push needs, after asking. Any other test work on pushed code goes to a cloud session started from the pushed branch. That covers investigating failures, long-gate runs, bisecting and repeated full runs.

| What | Command | Size |
|---|---|---|
| Default | `cargo nextest run --workspace --all-features` | about 1,160 tests, about 20 min |
| Long gate | `cargo nextest run --workspace --all-features --profile long --run-ignored all` | the ignored tests plus the long-profile tests that are not ignored, hours; only when the user asks; rewrites `web/tests/fixtures` |
| Build check | `cargo check --tests --workspace --all-features` | no tests run |

## Settings

- Test builds use `opt-level = 1` (dependencies `3`) with `debug = "line-tables-only"`. Debug assertions and overflow checks stay on (`engine/Cargo.toml`).
- `engine/.cargo/config.toml` sets `FES_WORKERS=1`, so concurrent test processes do not each start eight threads. Tests that compare worker counts set their own counts. An `FES_WORKERS` already set in the shell wins. The setting also applies to `cargo run` in `engine/`: set `FES_WORKERS=0` to use the machine's cores (up to eight), as CI does.
- Three older ignored tests are manual studies and are in neither profile: `fullscale_price_windows_and_loss_classes`, `full_scale_turns_0_to_53` and `economy_health`. Their files say how to run them.
- nextest stops a test after 5 minutes in the default profile and after 1 hour in `long` (`engine/.config/nextest.toml`).

## Adding a test

- `fes-sim` integration tests are one binary. A new file under `engine/fes-sim/tests/` needs a `mod <file>;` line in `tests/main.rs` and uses `use crate::common;`. The test `every_test_file_is_listed` fails otherwise. `autotests = false` keeps cargo from building one binary per file.
- A test that steps a full-scale world for many turns goes to the long gate: mark it `#[ignore = "long gate: <reason>"]` and add `test(/<name>$/)` to the `[profile.long]` default-filter.
- Build an expensive world once and load copies from its save bytes (`Simulation::save` / `Simulation::load`) instead of building it again per case.

## Known failures (2026-12-19)

- `scenario_contract_text`: 3 tests, failing before this branch.
- `tax::weekly::tests::arrears_take_priority_and_an_unpaid_advance_becomes_due_only_at_close` and `rollback_tests::a_failed_closing_leaves_the_saved_bytes_through_its_typed_undo`: probably failing since `0ca4d35`; not checked on that commit.

## Records (2026-12-25)

Recorded again on the merged M3 tree (`2767a2f6`): the runs, step files, system list, data hashes and full-scale hashes in `engine/fixtures`. Its `README.md` describes the files and the commands; `.superpowers/sdd/m3-after/bench-and-fixtures.md` lists what changed and why.

- `.github/workflows/engine.yml` runs the `fes-golden check` steps again. No `cargo test` reads the records.
- `engine/fixtures/primitives.json` is never recorded again: its arithmetic and hash vectors do not depend on game data.
- `full_scale_turns_0_to_53` is built with the feature `testing`, whose self-checks cost several times the turn itself. It compares one tree with another; it does not give the turn time of the game.

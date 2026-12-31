# Tests

How the engine test suite is laid out and run (2026-12-19, branch `claude/build-memory`).

## Running

Run from `engine/`. A full run is heavy on memory and CPU, so tell the user before you start one.

**Where tests run (user, 2026-12-19).** On the user's PC, run only the checks a merge needs, after asking. Any other test work on pushed code goes to a cloud session started from the pushed branch. That covers investigating failures, long-gate runs, bisecting and repeated full runs.

| What | Command | Size |
|---|---|---|
| Default | `cargo nextest run --workspace --all-features` | about 1,160 tests, about 20 min |
| Long gate | `cargo nextest run --workspace --all-features --profile long --run-ignored all` | the ignored tests plus the long-profile tests that are not ignored, hours; only when the user asks; rewrites `web/tests/fixtures` |
| CI | `cargo nextest run --workspace --all-features --profile ci --partition hash:N/3` | the default tests plus the three that profile leaves out; four jobs beside a lint job (`.github/workflows/engine.yml`): parts 1 to 3 by this command with `-E "not (<the test of longest>)"`, and `longest` with `scenario_s2::workshop_row_is_the_toolsmith_in_its_town` alone; 12 to 16 min in the first four runs |
| Build check | `cargo check --tests --workspace --all-features` | no tests run |

## Settings

- Test builds use `opt-level = 1` (dependencies `3`) with `debug = "line-tables-only"`. Debug assertions and overflow checks stay on (`engine/Cargo.toml`).
- `engine/.cargo/config.toml` sets `FES_WORKERS=1`, so concurrent test processes do not each start eight threads. Tests that compare worker counts set their own counts. An `FES_WORKERS` already set in the shell wins. The setting also applies to `cargo run` in `engine/`: set `FES_WORKERS=0` to use the machine's cores (up to eight), as CI does.
- Three older ignored tests are manual studies and are in neither profile: `fullscale_price_windows_and_loss_classes`, `full_scale_turns_0_to_53` and `economy_health`. Their files say how to run them.
- nextest stops a test after 5 minutes in the default profile, after 20 minutes in `ci` (one test 30) and after 1 hour in `long` (`engine/.config/nextest.toml`).
- The CI test jobs build without debug information and check out no LFS files. A failure still names its file and line.

## Adding a test

- `fes-sim` integration tests are one binary. A new file under `engine/fes-sim/tests/` needs a `mod <file>;` line in `tests/main.rs` and uses `use crate::common;`. The test `every_test_file_is_listed` fails otherwise. `autotests = false` keeps cargo from building one binary per file.
- A test that steps a full-scale world for many turns goes to the long gate: mark it `#[ignore = "long gate: <reason>"]` and add `test(/<name>$/)` to the `[profile.long]` default-filter.
- Build an expensive world once and load copies from its save bytes (`Simulation::save` / `Simulation::load`) instead of building it again per case.
- A new test falls into one of the CI parts 1 to 3 by its name. So does the test of the part `longest` when it is renamed; that part then fails with "no tests to run" until `LONGEST` in `engine.yml` has the new name.

## Known failures (2026-12-19)

- `scenario_contract_text`: 3 tests, failing before this branch.
- `tax::weekly::tests::arrears_take_priority_and_an_unpaid_advance_becomes_due_only_at_close` and `rollback_tests::a_failed_closing_leaves_the_saved_bytes_through_its_typed_undo`: probably failing since `0ca4d35`; not checked on that commit.

## No records until the M3 merge (2026-12-25)

No test and no CI step compares with recorded numbers: the recorded runs, step files, system list and data hashes were removed with the tests that read them. They are made again on the merged tree:

- `fes-golden record --all` writes them to `engine/fixtures`; its `README.md` describes the files and the commands.
- The `fes-golden check` steps go back into `.github/workflows/engine.yml` with them.

`engine/fixtures/primitives.json` stays: its arithmetic and hash vectors do not depend on game data.

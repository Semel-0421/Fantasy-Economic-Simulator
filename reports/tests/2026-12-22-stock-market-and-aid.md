# Stock market + aid Task 2: full default suite (2026-12-22)

Issue 19. Cloud session, tests only; no code changed.

- Commit tested: `af483da9` (`claude/stock-market`)
- Machine: 4 cores, 15 GB, Linux; Rust 1.99.1, cargo-nextest 0.9.154. LFS files under `engine/` and `web/tests/fixtures/` fetched.

## Result: not green (2 failures, both new on this branch)

| Command (in `engine/`) | Exit | Result | Wall time |
|---|---|---|---|
| `cargo fmt --all --check` | 0 | clean | |
| `cargo clippy --workspace --all-features --all-targets -- -D warnings` | 0 | no warnings | 47 s |
| `cargo nextest run --workspace --all-features` | 100 | `1846 tests run: 1844 passed (6 slow), 2 failed, 111 skipped` | 467 s tests, 11 min 13 s with the build |

## Failures

Each was rerun once alone on `af483da9` and failed again in the same way. Both pass on `origin/claude/plan4a-impl` at `1fa7a0ce` (`2 tests run: 2 passed`), so neither is a base failure.

**1. `fes-golden::runner reports_all_sections_not_ported_and_succeeds`**
`assert_eq!(code, 0)` fails with `left: 1, right: 0`. All four recorded runs print `data hash: MISMATCH`: `rust 17377525562183178531, fixture 17049093381233418557` for three, `rust 7322427822327552651, fixture 11982850445113795041` for the fourth. Every round trip matches and the summary says `0 different`; only the data hash is off.

**2. `fes-sim::integration systems_environment::fold_multiplies_in_list_order_with_round_shift_and_category_filter`**
Panics at `fes-sim/tests/systems_environment.rs:105`: `called Result::unwrap() on an Err value: Invalid("Save data hash 17049093381233418557 differs from the definitions' 17377525562183178531.")`. It loads the recorded `Default_Seed1_ThirtyYears/start.save` only to get a world; it stops at the load, so the modifier folding it is meant to check was not reached.

**Likely cause (both, from reading the diff; not proven by an experiment).** The data hash changed, and the recorded fixtures carry the old one. In `data/*/config.csv` the stock market package removes `market.venture_idle_weight_permille` and adds `fund.short_permille`. The new aid keys are left out of the hash at their default values (`config/aid.rs`, `omit_defaults`), so they should not be the cause. This looks like the same family as the three recorded-start tests that `001a10b5` took out of the default run until the re-record; these two were not on that list.

## Slow tests (over 60 s, none timed out)

- Over 120 s: `stock_market::far_purchase_is_refused_when_the_far_reserve_is_short`, `stock_market::far_sale_into_a_fund_buys_units`, `stock_market::far_share_is_bought_and_sold_at_a_unified_exchange`, `stock_market::margin_debt_of_the_market_is_the_sum_of_its_nations`
- Over 60 s: `coinage_mint::coins_are_conserved_and_saved`, `save_continuation::copies_made_in_mid_quarter_and_at_a_quarter_opening_match`

## Not run

- The 111 skipped tests: 26 left out by the default filter (among them the known-red and recorded-start tests), the rest marked ignored.
- `--profile long`, `fes-golden check --runs`, any 10- or 30-year run, benchmarks, re-record, `web/` checks.
- On `claude/plan4a-impl`: only the two failing tests, not the suite.

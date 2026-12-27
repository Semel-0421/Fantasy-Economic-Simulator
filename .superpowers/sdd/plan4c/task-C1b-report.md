# Plan 4c package C1b: report

Plan: `Docs/superpowers/plans/2026-12-22-state-bond-tax-anticipation.md`, Tasks 0 to 9 (Step 3 of Task 9 is the Planner's). Branch `claude/state-bond-c1b`, cut from `claude/plan4a-impl` at `50378375`, draft PR https://github.com/Semel-0421/Fantasy-Economic-Simulator/pull/24.
Every departure, false statement of the plan and mutation run is in `.superpowers/sdd/state-bond/build-report.md`, by task.

## Commits

| Commit | Task |
|---|---|
| `b826078` | the plan and the design |
| `c2aaf41` | 1: config keys and formulas |
| `39c0d69` | 2: `Fiscal`, `DebtFund`, `CrownPurse` |
| `c8fcd36` | 3: what counts as tax, `E` |
| `ddaeaa5` | 4: limit on service, room, debt ratio |
| `39bcdca` | 5a: overdue principal |
| `578599b` | 5b: debt service first, arrears |
| `21f6fc4` | 5c: the hold |
| `3186638` | 6: the pledge |
| `dce1ffb` | 7a: crown income and the grant |
| `a9db3c9` | the lead's two answers |
| `77aacdf` | 7b: the court's purchases, two stocks |
| `31c51a1` | 8: published figures and the view |
| `65ad62e` | merge of `claude/plan4a-impl` (`895c8a7`) |

## The merge

No conflict. Five files were merged by git from both sides: `agents/credit.rs`, `stats/journal.rs`, `stats/mod.rs`, `tests/common/mod.rs`, `tests/main.rs`. No change was needed by hand. A search of the merged source lines found no new payment out of a nation's wallet, so the list of spenders of Task 5c stands.

## Package gate

On the merged tree. `cargo fmt --all --check`: clean. `cargo clippy --workspace --all-features --all-targets -- -D warnings`: clean.

The filter of the execution file, section 1, with `fiscal\w*`, `consignment_bills`, `policy_commands`, `systems_finance_\w`, `systems_merchants`, `merchant\w*`, the inline tests of the changed modules and the config tests of `fes-data` added, and **without `replay`** (the order for this build rules replay runs out). Default profile, so the long tests and the paused hash tests are left out.

`Summary [ 207.433s] 967 tests run: 967 passed, 1281 skipped`

Not run: the full default suite, the long gate (`money_long.rs` has a new assertion of Task 6), replay, golden, 10- and 30-year runs, benches.

## Repaired tests

| Test | Old assertion | New assertion | Task |
|---|---|---|---|
| `systems_credit::state_bonds_move_idle_money_to_short_towns`, `player_commands_b::the_player_buys_a_state_bond_and_earns_in_the_account` | as now | unchanged; the set-up gives the nation expected tax and first asserts the room | 4 |
| `credibility_state::targets_follow_the_path_not_the_supply` | the room follows the path | the room is unchanged by the supply and rises with `E` | 4 |
| `systems_credit::state_bonds_pay_interest_and_a_part_…` | face, interest, no new bond | the same, and `overdue`, `arrears == interest + overdue` | 5b |
| `common/credibility.rs` `served_interest`, `state_interest_to_player` | interest paid by the wallet | interest paid by the wallet or the fund, in the debt service step | 5b |
| `private_banks_wallet::state_spending_cannot_touch_custody`, `build::step_without_state_changing_systems…` | as now | adapted to the new step | 5b |
| `credibility_custody::the_spread_uses_the_new_figure_from_week_one`, now `…_from_the_second_week` | the new spread in the new year's turn | the old spread in that turn, the new one in the next | 5b, lead |
| `credibility_state::week_51_arrears_that_refill_the_wallet_…` | wallet rises by the toll | the same, with no debt asserted; a twin with a bond: wallet + fund rise by the toll | 6 |
| `credibility_state::snapshot_is_taken_before_the_new_years_mint` | a deficit at 1,000 short | a deficit at 40,000 short | 7a, lead |
| `credibility_state::a_week_51_refund_…` | refund `over + 1`; wallets differ by the refund | refund `over + 100_000`; wallets differ by the refund less the difference of the grants | 7a, lead |
| `coinage_mint::new_coins_land_in_the_minting_nations_wallet` | wallet gets all coins | wallet + purse get all coins, the purse the gain, nobody else any | 7a |
| `private_banks_ownership::treasury_dividend_goes_to_the_wallet`, now `…_to_the_purse` | the wallet gains the dividend | the purse gains the same, the wallet does not move | 7a |
| `bank_commands::loans_are_limited_by_collateral_and_the_reserve` | principal and interest to the wallet | principal to the wallet, interest to the purse | 7a |
| `metals_pieces::noble_and_crown_…`, `crown_buys_pieces_only_at_its_bullion_target` | the court pays from the wallet | the same amounts from the purse; the wallet does not pay | 7b |
| `metals_treasure::crown_treasure_excludes_bullion` | on `Holder::Crown` | the same figures on `Holder::State`; the crown offers nothing | 7b |

## Task 0 and Task 5c

- Task 0: the base equals `a2f8606e` under `engine/`; all records of a turn are live between `finish:operating_arrears` and `finish:stats`; every transfer leaves a record.
- Task 5c, Step 3: no spender of the wallet was found that is on neither list of the plan.

## Fixtures that will differ at M3

`fixtures/build/systems.json` (gains `agents.debt_service`), `fixtures/runs/*`, `fixtures/data/config_*.json` (gain `fiscal.expect_keep_permille`, `fiscal.pledge_permille`), turn-0 keys (gain `economy.fiscal`). Nothing was re-recorded.

## CI

The job `engine` of the PR fails in `cargo test --all-features` at `fes-data/tests/config.rs`: `effective_values_match_csharp`, `fields_match_csharp`, `hash_matches_csharp`, `missing_key_takes_default`. The same four fail on the base `50378375`; the default nextest profile leaves them out because hash equality is paused. `cargo test` stops there, so CI runs nothing after it.

## For the lead

- In the sample world the purse is empty at the end of years 1 and 2: the grant takes all of it, so the court buys nothing there.
- `take_for_security_above` was not changed.

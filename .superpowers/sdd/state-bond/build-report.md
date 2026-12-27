# Package C1b build report

Plan: `Docs/superpowers/plans/2026-12-22-state-bond-tax-anticipation.md`. Branch `claude/state-bond-c1b`, cut from `origin/claude/plan4a-impl` at `50378375`. Draft PR: https://github.com/Semel-0421/Fantasy-Economic-Simulator/pull/24

Checks named below are run from `engine/`. `fmt` = `cargo fmt --all --check`; `clippy` = `cargo clippy --workspace --all-features --all-targets -- -D warnings`. The full default suite, the long gate, replay, golden runs and benches were not run (order of the lead). No fixture was re-recorded.

Environment note: `cargo-nextest` was not in the container and was installed with `cargo install cargo-nextest --locked` (0.9.154).

## Task 0: base and seams

- Base `50378375` (the joined tree). Plan and design taken from `origin/claude/state-bond-plan` (`ef9a0e2e`) in commit `b826078`.
- (d) `git diff --stat a2f8606e 50378375 -- engine` is empty: every `file:line` of the plan stands on the joined tree as on `a2f8606e`.
- (a) Checked by reading: `finish:operating_arrears` is at `pipeline.rs:316`, `finish:stats` at `:327`; the journal is archived and cleared only inside `stats::finish_turn` at a quarter's end (`stats/aggregate.rs:1093-1112`). So the turn's records are all live between the two.
- (c) Checked by reading: `post_transfer` (`stats/journal.rs:~944`), `transfer_buffered` (`:450`), and the deposit record (`:792`) push a `Record`; `ExchangeLedger::post` goes through `transfer`.
- (b) Not re-derived site by site by the builder; the fresh review (plan-review-3, "What I verified", N1) covers it. The run test `no_undecided_kind_reaches_a_wallet` (Task 3) and `service_is_the_first_payment_of_the_week` (Task 5b) are the mechanical checks.

## Task 1: config keys and pure formulas

- Commit `c2aaf41`. `fes-data`: `FiscalConfig` (`fiscal.expect_keep_permille` 500, `fiscal.pledge_permille` 250, refused outside 0..=1000). `fes-sim/src/economy/fiscal_math.rs`: the ten functions of the plan.
- Tests: `tests/fiscal_math.rs` (13), `fes-data/tests/config.rs` (2 new).
- Departure: the tests and the code were written before `cargo-nextest` had finished installing, so the red run of Step 2 ("does not compile") was not watched; the first run was green.

## Task 2: `Fiscal` and the two accounts

- Commit `39c0d69`. `economy/fiscal.rs` (`Fiscal`, `FiscalYear`, section `economy.fiscal` v1), `Account::DebtFund` (tag 23), `Account::CrownPurse` (tag 24).
- Tests: `tests/fiscal_state.rs` (6), helpers `tests/common/fiscal.rs`.
- `cargo nextest run --workspace --all-features -E 'test(/^fiscal_(math|state)::/) | test(/fiscal/) | test(/^(coin_conservation|credibility_properties|start_money|world_state|serde_roundtrip|systems_securities)::/) | test(/write_guard_tests/) | test(/identity_tests/) | test(/every_test_file_is_listed/)'`: 81 run, 81 passed after the fix below. `fmt`, `clippy`: clean.
- Departures and false statements of the plan:
  - `agents/ledger.rs:60-80` was **not** changed. Its `continent_money` adds `inputs.other_money`, and `seeding::other_money` now takes in the fund and the purse (`Account::fiscal_balances`); adding them in `ledger.rs` too would count them twice.
  - `CASH_FIELDS` gains `fund` and `crown` as the plan says, but the guard then flags three lines that are not coins: `agents/private_banks/fund.rs:221` (`units.fund.push`), `agents/share_capital/companies.rs:481` (`held.fund.push`), `economy/treasure.rs:82` (`t.crown = vec![..]`). Each got an exact-line exception in `allowed`.
  - `stats/save/validation.rs`: the range of the two accounts is checked against `Fiscal::nation_count()` (an absent `Fiscal` refuses them), not "as `BankReserve`", because `Account::spendable` is `None` for them by the plan.
  - The test's own account (`tests/common/fiscal.rs`) is the player's purse on the nation's continent, funded from the nation's households by journal transfers; the plan says "the test's own group".
  - `tests/systems_securities.rs:545` `own_money` gains the two balances (table row).

## Task 3: what counts as tax, the year's receipts and `E`

Built: `ReceiptClass`, `receipt_class` (every kind named, no wildcard arm), `is_tax_outflow`, `WeekReceipts`, `week_receipts`, `week_net_tax`, `close_week` in `economy/fiscal.rs`; the step `finish:fiscal_week` before `finish:stats` in `pipeline.rs`; `stats::transfer_kinds()`.

Commit: `c8fcd36`.

Tests: `cargo nextest run -p fes-sim --all-features -E 'test(/^fiscal_state::/)'` → 12 tests run: 12 passed.

Departures:
- The plan's three tests of `E` (first estimate, kept until the year's end, the new year) are one test, `e_follows_the_first_estimate_and_the_new_year`: they need the same 104-turn run.
- `stats::transfer_kinds()` was added (in `stats/save.rs`, beside the wire tags) so that the test can walk every kind; the plan names no such function.
- The twin worlds of the receipt tests differ only in the *kind* of the scripted transfer (Tax against InternalFunding), not in balances, so the two runs stay coin for coin alike.
- The red run was not watched for Tasks 1 to 3: tests and code were written together.
- Found in Task 4's run: the weekly counter `WeekReceipts::crown` tripped `cash_fields_have_no_direct_runtime_writes` (the guard matches the field name `crown`). It is renamed `crown_income` in the Task 4 commit. Task 3's own check did not run the write guard.

## Task 4: the limit on service, the room and the debt ratio

Built: `state_bonds_on`, `state_service_due`, `state_room` (new signature), `state_service_fits` in `agents/credit_system.rs`, `state_debt_limit` removed; `allotment` and the private `subscription` in `agents/bond_desk.rs`, by which `raise_as` now pays; `BuyBond` on the new room; the year-end ratio by `fiscal_math::debt_ratio`; `examples/coinage_report.rs`.

Tests: `cargo nextest run -p fes-sim --all-features -E 'test(/^(fiscal_state|fiscal_math|systems_credit|credibility_state|credibility_math|player_commands_b|private_banks_invest|private_banks_founding)::/) | test(/write_guard|debt_ratio_is_zero/)'` → 132 tests run: 131 passed, 1 failed (the write guard, see Task 3); after the rename the guard passes.

Repairs of the table: `credibility_state::targets_follow_the_path_not_the_supply`, `systems_credit::state_bonds_move_idle_money_to_short_towns`, `player_commands_b::the_player_buys_a_state_bond_and_earns_in_the_account` (each gets `give_expected`).

Departures:
- The code was written before the tests (the buyers of the desk had to be explored first); the tests then failed four times for reasons of their own set-up, not of the engine.
- `a_nation_over_the_cap_sells_nothing_and_does_not_panic` asserts that nation 0's debt did not rise and that it has no new row, not that it is unchanged: the same pass of the credit system repays the week's part. It runs with `credit.company_debt_permille,0`, see the false statement below.
- `one_more_coin_would_not_fit_with_the_desks_split` asserts that the parts sum to at most the issue, not exactly to it: the desk rounds each share down.
- `the_schedule_matches_what_the_engine_charges` and `the_year_end_ratio_is_service_over_pledge` run with `credit.state_debt_permille,0`, so that only the scripted rows exist. `state_service_due` does not read the switch.
- `BondTable::push_holding` is now `pub` (it was private): the tests need duplicate rows of one holder, and `BondTable::add` merges them.
- `state_service_fits` is one more public function than the plan lists; the two `debug_assert!` use it.
- The "town made short of wage money" is made by writing `HouseholdCash::desired_necessity` (a wish, not coins), as `systems_credit` does.

False statements of the plan:
- Task 4, test 6 assumes that a nation with room and a short town sells in a pass of the credit system at turn 0. It does not in the sample: company bonds are sold earlier in the same pass and take the whole weekly offer of the nation's funds (`agents/credit_system.rs`, the company sale runs before `sell_state_bonds`), so `raise` returns 0.
- Task 4, test 7 says the rows are "pushed"; `BondTable::add` (`agents/bond_desk.rs:315`) merges onto the holder's last row, and `push_holding` was private.

## Task 5a: overdue principal in the bond table

Built: `BondTable::overdue`, `agents.bonds` version 2 read only as version 2 (the macro `native_table!` gained the optional line `only_this_version true,`); `BondTable::move_holding`; `raise` for new issues only, `resell` and `raise_as` with the seller's row; `SellBond` and `sell_holdings` pass the row; `state_arrears`; `state_service_due` on `face − overdue`; `fiscal::validate` in the load.

Tests: `cargo nextest run -p fes-sim --all-features -E 'test(/^(fiscal_state|systems_credit|credibility_state|player_commands_b|private_banks\w*|save_load_run|old_save)::/) | test(/bond_desk|write_guard/)'` → 224 tests run: 223 passed, 1 failed (the new resale test, for its own set-up); after the repair `fiscal_state`, `old_save` and the write guard pass.

Repairs of the table: the two helpers that push bond rows column by column, the inline `issue_index…` seed, the two direct callers of `resell`, and the new case `old_save::a_bond_section_before_overdue_principal_is_refused`.

Departures:
- The red run was watched as a compile failure only (no field `overdue`, no `state_arrears`).
- The second half of the plan's `overdue_moves_with_the_face_sold` is a test of its own, `a_forced_sale_takes_each_rows_own_face`: it needs the bank kit and nation 1. It drives `sell_for_liquidity`, the public caller of `sell_holdings`.
- The resale test sells 900 as 300 and 600 to three buyers with equal offers. The desk rounds each share down, so a last coin can never be sold to three equal buyers (old behaviour of `share` in `bond_desk.rs`); the plan's 1,000 cannot be sold in full.
- The resale test rebuilds `BondOffers` and calls `SellBond::prepare` before each command: the week's offers are a cache by turn, and the test funds its buyers after the world was built.
- `resell` caps the amount at the face of the row it is given.

## Task 5b: debt service first, and arrears

Built: `agents/debt_service.rs` (`DebtServiceSystem`, id `agents.debt_service`, Environment phase, order `i32::MIN`), registered in `agents/module.rs`; `credit_system::pay_bond_holder` as a free function that takes the payer; `CreditSystem::service_bonds` serves company rows only and reads who is behind from `Credibility::behind_now`; `money_ledger::raw_state_excess`; `fiscal::validate` also compares `Fiscal::arrears` with the rows.

Tests: `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/^(systems_credit|credibility\w*|private_banks\w*|build|save_load_run|old_save|fiscal\w*|player_commands_b)::/) | test(/write_guard|bond_desk/)'` → 346 tests run: 345 passed, 1 failed. The failure is the open question below.

Repairs of the table: `systems_credit::state_bonds_pay_interest_and_a_part…` (runs the debt service before the credit system; new assertions on `overdue` and arrears), `common/credibility.rs` `served_interest` and `state_interest_to_player`, `private_banks_wallet::state_spending_cannot_touch_custody`, `build::step_without_state_changing_systems…`. In `fiscal_state::a_nation_over_the_cap…` the debt of nation 0 is now asserted unchanged, as the plan wrote it.

**STOPPED, for the lead to decide: `credibility_custody::the_spread_uses_the_new_figure_from_week_one` (`tests/credibility_custody.rs:617`) fails, 9 coins of interest against 6, for a reason the table does not list.** The table expects its number not to change. The test's own comment says: "The new year's turn: the mint fixes the figure, then the credit system serves the bond." The debt service now runs first in the week (Environment phase, order `i32::MIN`, as A5 and the plan say); `update_credibility` runs later in the same turn (`economy/coinage_system.rs:82`, Finance phase). So in week 0 of a year the state's spread is still last year's, and the new figure is used from week 1 on. Either the new year's credibility is fixed before the debt service, or the rule of that test becomes "from the second week". Both change an approved rule or its order; the test is left as it is and fails. Nothing later in this package depends on the answer.

**DECIDED by the lead (after `dce1ffb7`):** the order stays. The figure fixed at the new year's turn applies from the next debt service, the second week of the year; in the turn of the fixing the service still uses last year's spread. The test is now `the_spread_uses_the_new_figure_from_the_second_week`: it asserts the old spread in the turn of the fixing and the new one in the following turn. It passes.

Departures:
- The credibility spread of a state bond changes one week later than before this package, in the second week of a year (the lead's decision above).
- `arrears_end_by_themselves_when_tax_returns` pays twice the arrears plus 1,000, not twice the arrears: the service of that week needs the arrears and the week's own interest and part, one coin more than twice the arrears in this set-up.
- `service_draws_the_fund_before_the_wallet` uses a face of 14,560, which is owed exactly 25 in its first week.
- `holders_share_a_shortfall_in_proportion` uses three groups as holders: a household holder is paid into its household account node, which is another node for a village.
- `no_payment_is_skipped…`, `coins_are_conserved_through_arrears` and `the_arrears_figure_matches_the_bond_table` share one world (free data, seed 1, `agents.debt_service` removed and run by hand before each turn, so the test can look right after the step). The bond's face is 1,156 times the weekly tax of the first 13 weeks, and the wallet is emptied once so that the arrears come within the 60 turns.
- `company_bonds_are_served_as_before` does not assert the position `LATE + 28`; it asserts that the debt service leaves the row alone and that the credit system serves it and defaults it.
- `CreditSystem` keeps its scratch `state_behind` (it feeds the live value, which has no world to read); it is copied from `Credibility::behind_now` at the start of the pass.

False statements of the plan:
- The table says `credibility_custody.rs:276` and `:288` break because the service step writes `behind_now`. They do not break: both run single systems (`weekly_move`, `weeks_share`), never a whole turn, so the service step does not run in them. They are left unchanged.
- The table says the number of `credibility_custody.rs:617` does not change. It does, see above: the test asked for the new spread in the new year's own turn, which "service first" rules out.

## Task 5c: the hold and its spenders

Built: `BankState::debt_hold`, `held`, and `spendable` = 0 while held; `state_excess` = `raw.min(0)` while held; the service step clears and sets the hold, `DebtServiceSystem::initialize` and `on_loaded` fill it; the year-end snapshot reads `raw_state_excess`; `state_projects` (`start_next`, `plan`, `finish`) and `metal_purchases::need` obey it.

Tests: `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/^(systems_credit|credibility\w*|private_banks\w*|metals\w*|coinage\w*|save_load_run|fiscal\w*|systems_finance\w*)::/) | test(/state_projects/) | test(write_guard)'` → 568 tests run: 567 passed, 1 failed (the open test of Task 5b). Clippy and fmt clean.

Proof of the tests: the code was written before them. With `held` made to answer `false`, the seven new tests all fail (20 run: 13 passed, 7 failed); restored, all pass.

Search for spenders (Step 3). Every site in `src` with a `BankReserve` payer, and every read of `reserve[` / `bank_reserve[` that decides a payment:
- by `state_excess`: `strategic_subsidy.rs:80`, `subsidies.rs:100`, `:182`, `:435` (the stake of a producer), `production/mod.rs:194` (the week's subsidies and aid, paid in `production/job/output.rs:627` and `job/aid.rs:128`), `state_spending.rs:35`, `:49`, `state_projects.rs` `plan`, `private_banks/lender.rs:203` (policy loans), `private_banks/shares.rs:418` (with `assert_eq!(paid, coins)`; the excess is 0 while held, so 0 shares are bought and 0 paid);
- by `spendable`: `roads.rs:127`, `defense.rs:70`, `:84`, `bank_system.rs:259`, `scenario/script.rs:561`, `state_projects.rs` `start_next`;
- by `need`: `production/job/output.rs:170-214` (with `assert_eq!(paid, coins)`; the gap is 0 while held, so nothing is taken), `metal_purchases.rs:421`, `:484`, `:526`, `treasure_demand.rs`;
- by the hold itself: `state_projects.rs` `finish`;
- `credit_system.rs` `sell_state_bonds` pays the wages of a town out of what the bond just raised, and a nation behind sells none;
- not held, on the plan's list: `tax/allotment.rs`, `tax/weekly.rs`, the seizure surpluses.
No spender was found on neither list.

Departures:
- `a_behind_state_buys_no_metal` is in `tests/metals_purchases.rs` and `a_finished_project_is_kept_across_a_new_year_while_held` in `agents/state_projects_seed_tests.rs`, not in `tests/fiscal_service.rs`: the set-ups they need (`Crown`, `Stage`) are private to those files.
- The new-year test sets `debt_hold` directly; the metal test and the others reach it through the service step.
- `a_behind_state_spends_nothing` also asserts that in some of the weeks behind the wallet held coins at the close, so the rule had something to stop.

## Task 6: the pledge into the fund

Built: `economy/fiscal.rs` `pledge_week`, called per nation in `close_week` before `E` is fixed. `tests/common/fiscal.rs` gained `quiet_world` (only the debt service step runs), `indebted_world`, `net_flow` and `assert_fiscal_state`; the last is also called every turn in `tests/money_long.rs` (not run).

Tests: `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/^(systems_credit|credibility\w*|private_banks\w*|metals\w*|coinage\w*|save_load_run|fiscal\w*|systems_finance\w*|build|coin_conservation|player_commands_b|old_save)::/) | test(/state_projects|write_guard|identity_tests/)'` → 610 tests run: 608 passed, 2 failed: the open test of Task 5b, and `fiscal_state::the_schedule_matches_what_the_engine_charges`, repaired (below). After the repair: `-E 'test(/^(credibility_state|fiscal\w*|systems_finance_b|policy_commands)::/) | test(/intermediation::(tax|arrears|hiring)|payment_tests|stats::account|write_guard/)'` → 203 tests run: 203 passed. Clippy and fmt clean.

Proof of the tests: the code was written before them. With the pledge switched off, 7 of `fiscal_state` fail (34 run: 27 passed, 7 failed): the five rule tests, `coins_are_conserved_through_the_fund` and `a_run_is_the_same_after_a_load`, which both ask that a fund held coins at some time. `two_runs_are_equal` passes either way and proves no rule.

The new assertion on arrears: with `fiscal.arrears[n] = arrears` (step 4 of the service) taken out, `assert_fiscal_state` fails in `fiscal_service::coins_are_conserved_through_arrears`: "nation 0: the arrears, left: 0, right: 4237". It was shown there and not in `money_long`, which is not to be run.

Repairs: `credibility_state::week_51_arrears_that_refill_the_wallet_make_a_sound_year` asserts that its nation has no debt; its twin with a bond is `week_51_arrears_of_an_indebted_nation_are_split_with_its_fund`. `the_schedule_matches_what_the_engine_charges` (Task 4's own test, not in the table) counted the service paid from the wallet only; it now counts the fund as well, with the same exact total.

## Task 7a: crown income and the grant

Built: the mint pays its gain to `CrownPurse` and the rest to the wallet (`economy/coinage_system.rs` `mint`); the state enterprises' levy, a national bank's interest (`LenderId::interest_account`) and the dividends of the crown's bank shares go to the purse; `fiscal::grant_from_purse` in `close_week` after the pledge and before `E`; `TransferKind::CrownGrant` (code 47, class `Crown`, cash line "왕실 교부금"); `crown_received` and `crown_granted` are counted.

Tests: `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/^(fiscal\w*|coinage\w*|private_banks\w*|bank_commands|consignment_bills|coin_conservation|credibility_state|metals\w*|save_load_run|systems_finance\w*|systems_securities|views\w*|office\w*)::/) | test(/identity_tests|write_guard|cash_tables|stats::/)'` → 641 tests run: 638 passed, 3 failed: the two tests of the open question below, and `fiscal_service::a_grant_serves_the_debt_next_week`, whose expected figure was wrong (it left out the crown income of that week) and which was repaired. After the repair: `-E 'test(/^(fiscal\w*|private_banks_ownership|coinage_mint|bank_commands)::/) | test(/write_guard/)'` → 123 tests run: 123 passed. Clippy and fmt clean.

Proof of the tests: the code was written before them. With the grant switched off, 6 of the new tests fail (97 run: 91 passed, 6 failed). With the four income sites put back to the old payee, 6 fail (122 run: 116 passed, 6 failed): `the_mints_gain…`, `the_crowns_assets…`, `coins_are_conserved_across_purse_wallet_and_fund` and the three repaired tests of the table. `a_loss_at_the_mint_leaves_the_purse_alone`, `a_full_wallet_receives_nothing` and `the_purse_is_saved_and_loaded` pass in both runs: they guard against a wrong extra payment and prove no rule by themselves.

**STOPPED, for the lead to decide: two tests of package 4a break for a reason the table does not list.** The table has no row for them under this task. They are left unchanged and fail.
- `credibility_state::snapshot_is_taken_before_the_new_years_mint` (`tests/credibility_state.rs:163`): it leaves the wallet 1,000 short in week 51 and asks for a negative `year_end_excess`; it is 0.
- `credibility_state::a_week_51_refund_that_empties_the_wallet_is_a_deficit_year` (`:189`): the refund leaves the wallet 1 coin short; the wallets then differ by 1,617,462 and not by the refund, 1,617,463.

Cause: the grant at the close of week 51 fills the shortfall before the snapshot, which is what `the_year_end_sees_the_grant` asks for. With the grant switched off both pass. Proposed repair, tried and taken back: (1) 40,000 short in place of 1,000 (1,000 is covered by the grant; 100,000 is not covered by the new year's mint): passes. (2) a refund of `over + 100_000`, and the wallets differ by the refund less what the grants of the two runs differ by: passes.

**DECIDED by the lead (after `dce1ffb7`):** both repairs are taken as proposed, with a comment in each test on its amount; the assertions on the deficit year are unchanged. Both pass.

For information, the 104 turns of `coins_are_conserved_across_purse_wallet_and_fund` (sample world, seed 42, each nation with a bond):

| End of year | Nation | Purse | Wallet | Path | Granted in the year |
|---|---|---|---|---|---|
| 1 | 0 | 0 | 723,204 | 4,501,449 | 23,799 |
| 1 | 1 | 0 | 645,294 | 4,557,959 | 18,001 |
| 2 | 0 | 0 | 821,757 | 4,636,492 | 92,771 |
| 2 | 1 | 0 | 748,196 | 4,694,697 | 45,731 |

At both year ends the purse is empty: the grant had taken all of it.

Repairs of the table: `coinage_mint::new_coins_land_in_the_minting_nations_wallet` (wallet + purse = the coins, purse = the gain, no other payee); `private_banks_ownership::treasury_dividend_goes_to_the_wallet`, now `…_goes_to_the_purse` (same exact amount, the wallet did not move); `bank_commands::loans_are_limited_by_collateral_and_the_reserve` (the interest leg's payee).

Departures:
- `the_crowns_assets_pay_the_purse` covers the levy and the interest; the dividend of the crown's bank shares is covered by the repaired `private_banks_ownership` test, which has the bank set-up.
- `pay_bank_holder` pays the purse for `Dividend` only. The coins for the remainder of a share consolidation come through the same function as `Transfer` and stay the wallet's.
- The mint tests put one metal and its cost into `Coinage` by hand and run `CoinageSystem` alone.

False statement of the plan:
- The table gives `tests/consignment_bills.rs:215` and `:298` to this task. Both pass unchanged.

## Task 7b: what the court buys, and whose it is

Built: `Holder::State` and `Treasure::state` (nation × item) beside `crown`; `economy.treasure` version 2, version 1 refused, both columns refuse a negative figure and raw metal; `Holder::Crown` is located at `CrownPurse(n)` and offers nothing; `crown_purchases` pays a part of the purse, only when the nation is not held and its wallet is at its target or over; it never buys the nation's own lots; `crown_spent` is counted. `state` is taken into `metal_flows`, `views/metals.rs` (`holder_kind` 3), the bound in `metal_year.rs`, `examples/metals_report.rs` and `tests/common/metals.rs`.

Tests: `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/^(coinage\w*|metals\w*|coin_conservation|fiscal\w*|credibility\w*|old_save|save_load_run|office\w*|views\w*)::/) | test(/sovereign|identity_tests|write_guard|treasure/)'` → 439 tests run: 439 passed. This includes the two decided points of Tasks 5b and 7a. Clippy and fmt clean.

Proof of the tests: the code was written before them. In `metals_pieces` and `metals_treasure` (30 run): without the hold 1 fails (`the_court_buys_nothing_while_the_nation_is_behind`), without the condition on the wallet 1 fails (`the_court_is_paid_from_the_purse`), with the lots quoted for the purse's account 2 fail (that one and `crown_buys_pieces_only_at_its_bullion_target`).

Readers of `GoodsRecord::buyer` (Step 3): the only one that matches `BankReserve` is `economy/metal_purchases.rs:264` (`close_metal_week`, metal the mint took from mines). The court never appears there, so it needs no arm. The others go through `Account` in general (`stats/aggregate.rs`, `stats/journal.rs`, `stats/save/validation.rs`, `economy/settlement.rs`), which knows `CrownPurse` since Task 2.

Repairs of the table: the two tests of `metals_pieces.rs`, `metals_treasure::crown_treasure_excludes_bullion`, `common/metals.rs`.

Departures:
- The three tests of the court are in `tests/metals_pieces.rs`, not `tests/fiscal_service.rs`: their set-up (`Market`) is private to that file.

For the lead: `web/src/sim/types.ts` reads `holder_kind` as a number, so the new value 3 is accepted there; nothing in the web client was changed.

## Task 8: the published figures and the view

Built: `publish` in `economy/fiscal.rs`, called by `close_week` at turn 12 and in every week 51 after `E` is fixed; `Fiscal::start_year` clears the year's counters in week 51 only; `views/fiscal.rs` (`FiscalView`, `NationFiscal`) and `views::fiscal`. No file under `web/` changed.

Tests: `cargo nextest run -p fes-sim --all-features --no-fail-fast -E 'test(/^(fiscal\w*|credibility_state|serde_roundtrip|coinage_views|metals_views)::/) | test(/write_guard|every_test_file/)'` → 125 tests run: 125 passed. Clippy and fmt clean.

Proof of the tests: the code was written before them. With the figures fixed every week, 2 of `fiscal_views` fail (6 run: 4 passed, 2 failed). With the counters also cleared at turn 12, no test of `fiscal_views` fails; two of `fiscal_state` do (44 run: 42 passed, 2 failed), through `receipts_year`. So no test sees service paid before turn 12: the world of these tests starts at turn 26.

Departures:
- `weeks_behind` is `Credibility::behind_weeks` at the close of week 51.
- `room` is `state_room` for the player as the buyer, the call `BuyBond` makes.
- `the_view_shows_what_the_accounts_hold_now` is one test more than the plan has: it checks `fund_now`, `crown_now` and `behind_now` for a nation behind.
- The `credibility_state` refund test and the information lines of `coins_are_conserved_across_purse_wallet_and_fund` read the year's grants from `published`, because the counter is 0 after week 51.

## Task 9: merge, package gate and report

`claude/plan4a-impl` (`895c8a7`) was merged after Task 8, without a conflict (`65ad62e`). Gate on the merged tree: `Summary [ 207.433s] 967 tests run: 967 passed, 1281 skipped`; clippy and fmt clean. The package report is `.superpowers/sdd/plan4c/task-C1b-report.md`. Step 3 is the Planner's.

No point is open: both stopped points were decided by the lead.

## Final review 1

Review: `.superpowers/sdd/state-bond/final-review-1.md`. Fixes: `224604c`. Every finding was checked in the code first; all eight were right and all are taken. The new tests were run on the old code first: 11 failed there (one of them, the year-0 test, only because its set-up did not yet reach every counter; see 7).

| # | Decision | What changed | Tests |
|---|---|---|---|
| 1 | taken | `fiscal_math::pledge_again` carries the unpaid pledge with its exact remainder; a pledge of 0 is guarded | `fiscal_state::short_weeks_lose_no_part_of_the_pledge` (300 and 600; seven short weeks, then the sum pledged equals the sum owed; checked every week to the permille) |
| 2 | taken | `mid = high - (high - low) / 2`; saturating sums in `StateSchedule::with` | `fiscal_math::largest_face_searches_the_whole_range`, `fiscal_state::a_cap_past_the_range_of_coins_does_not_overflow` (the review's `expected`, and `i64::MAX` sold onto a held row) |
| 3 | taken | `fiscal::validate` refuses a negative face or interest on every row | `fiscal_state::a_save_with_a_negative_bond_row_is_refused` (the three refusals; for the state row the arrears show 0, as in the review) |
| 4 | taken, preferred fix | `agents.debt_service` is in `SimPhase::Commands`, order `i32::MIN` | `bank_commands::a_loan_cannot_take_the_weeks_debt_service` (a), `fiscal_service::a_bond_bought_in_a_week_without_coins_for_service_is_refused` (b) |
| 5 | taken | `subscription` clamps by the buyer's remaining offer | `fiscal_state::a_buyer_short_of_coins_leaves_no_one_above_their_offer` (the review's input; the split equals the rows `raise` writes) |
| 6 | taken | `pledge_week` without debt clears `pending` and `remainder`, returns the fund and stops | `fiscal_state::a_refund_before_the_first_bond_is_not_held_against_it` |
| 7 | all three taken | tests only | `fiscal_views::the_first_years_figures_count_from_week_zero`; `the_fiscal_view_round_trips` steps to 52 and asserts `tax_cover.is_some()`; `no_undecided_kind_reaches_a_wallet` runs on `free_data_dir()` |
| 8 | both taken | (a) new `credit_system::desk_room`: `state_room` for the desk's split, at most what the buyers offer, 0 when nothing is offered; (b) `try_get::<BondTable>()` in `StateSchedule::new` | `fiscal_state::the_desks_room_ends_at_what_is_offered`, `fiscal_state::a_world_without_bonds_has_no_service` |

Notes:

- **4, why the phase could move.** The step reads the fund, the wallet, the bond rows, the coin path, the credibility figures behind the spread and fixed config. No system of `Commands`, `Lod` or `Environment` writes any of them before it: LOD is not read, the clock's week is not read, and tax receipts and the pledge are written at the week's close (`finish:fiscal_week`), so the step uses last week's in either phase. The week's opening (`begin_turn`) still runs before it, as before. The one effect on the order: a bond the player buys is served for the first time in the next week, no longer in the week of the purchase. The recorded `fixtures/build/systems.json` will show the phase `Commands` at M3. The plan's Task 0 and its A5 row still say `Environment`; the plan was not edited.
- **6, the design.** It does not say that a refund before a first bond counts against a later pledge. A4 only sets the pledge on tax received while the fund is short of the service due, and the plan's edge case 3 speaks of a refund week of a nation that pledges. Both still hold: `a_refund_week_pledges_nothing` is unchanged.
- **7.** The review's mutation (counters also cleared at turn 12) passes every older test and fails the new one. All six counters and `weeks_behind` are above 0 for some nation before turn 12 in that test.
- **8a, callers.** Only `sell_state_bonds` changes (it calls `desk_room`). `BuyBond` and `publish` keep `state_room`: the first is bounded by the amount asked, the second shows the room of one new holder. A later caller that sells through the desk should use `desk_room`.
- Not touched: the rounding of `take_for_security_above` and `share`. Nothing was refused.

Checks: `fmt` and `clippy` clean. Package gate (without `replay`, as before): `Summary [ 202.598s] 978 tests run: 978 passed, 1281 skipped`. `claude/plan4a-impl` had moved by one documentation commit and was merged without a conflict (`d8c8d7d`); no file under `engine/` changed.

Full default suite, once, on the merged tree (`cargo nextest run --workspace --all-features --no-fail-fast`; the long gate, benches and 10- and 30-year runs were not run):

`Summary [ 425.523s] 2147 tests run: 2145 passed (4 slow), 2 failed, 112 skipped`

### The two failures: both come from this package

Both are in `agents/facilities/remote_sale_tests.rs`, neither is in the plan's table, and neither was in the package gate. Neither is about coins. They are left red for the lead's decision (stop rule on tests of another package).

1. `quarterly_facility_sales_registered` compares the systems with the committed `fixtures/build/systems.json`: 49 systems against 48. The 49th is `agents.debt_service`, added in Task 5b (`578599b`); the report of Task 9 named the fixture as one that will differ, but not this test. It stays red until the fixture is recorded again at M3, or until the default profile leaves it out as it does the other tests against stale fixtures. Re-recording is forbidden here, so nothing was changed.
2. `facility_hire_is_replayed_before_commands_in_both_modes` expects `core.commands` to be the first system after the opening. Since finding 4 that is `agents.debt_service`. What the test is about, a hire replayed before the commands, still holds. The repair below was tried and the test passed with it; the file was then restored.

```diff
diff --git a/engine/fes-sim/src/agents/facilities/remote_sale_tests.rs b/engine/fes-sim/src/agents/facilities/remote_sale_tests.rs
index c1b05e3..855d256 100644
--- a/engine/fes-sim/src/agents/facilities/remote_sale_tests.rs
+++ b/engine/fes-sim/src/agents/facilities/remote_sale_tests.rs
@@ -982,13 +982,20 @@ fn facility_hire_is_replayed_before_commands_in_both_modes() {
             .sections
             .iter()
             .any(|section| section.key == "agents.contracts"));
-        assert_eq!(step.records[1].label, "system:core.commands");
+        assert_eq!(step.records[1].label, "system:agents.debt_service");
+        assert_eq!(step.records[2].label, "system:core.commands");
 
-        step.records.truncate(2);
-        let report = replay_turn(&step, &db, &map, &["core.commands"]).unwrap();
+        step.records.truncate(3);
+        let systems = ["agents.debt_service", "core.commands"];
+        let report = replay_turn(&step, &db, &map, &systems).unwrap();
         assert_eq!(
             report.steps,
-            ["opening", "system:core.commands"].map(|label| StepResult::Equal {
+            [
+                "opening",
+                "system:agents.debt_service",
+                "system:core.commands"
+            ]
+            .map(|label| StepResult::Equal {
                 label: label.into(),
             })
         );
```

The five tests listed as known failures in `Docs/superpowers/testing.md` pass in this run.

### The two failures, after the lead's decision

- `facility_hire_is_replayed_before_commands_in_both_modes`: the repair above is applied (debt service, then commands); it passes.
- `quarterly_facility_sales_registered`: left out by name in the `default-filter` of `engine/.config/nextest.toml`, in the profiles `default` and `quick`, as the other tests against stale fixtures are; the reason is in the comment there. The fixture was not recorded. `Docs/superpowers/testing.md` had no list of what is recorded again at the M3 join, so a section "Recorded again at the M3 join" was added with this test; it points to the nextest comment for the others. The Korean copy has the same section.
- The plan now says in the A5 row and in Task 0 that the system runs in `Commands` before `core.commands` (final review 1, finding 4), in the English and the Korean copy. Task 0 has one line that covers the plan's other mentions of `Environment`, which were left as written.

Checks: `fmt` and `clippy` clean. `remote_sale_tests` and the package gate (without `replay`) in one run: `Summary [ 204.044s] 989 tests run: 989 passed, 1270 skipped`. The full suite was not run again (lead's order).

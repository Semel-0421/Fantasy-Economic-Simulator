# Task 7: The lord's toll (G1, G2)

Built on `1275d426` (Task 6 with R9 and R11). Section `agents.local_rule` stays version 1.

## Built

- **`agents/local_rule/toll.rs`:** `holder_of`, `toll_move`, the yearly review and the week's part. A territory is a region whose core town has a holder. All moves are worked out from the steps as they stood, then applied (C3).
- **System `agents.local_rule`** at `LATE + 31`, right after the national review. In the first week of a year it reviews the tolls.
- **Rates:** `NodeTolls::apply` sets them from the map's rate, the nation's step and the lord's step. It takes the place of `apply_steps` and `scale_nation`. The national review, the start, a load and the check of the services all go through `refresh_tolls`/`set_rates`.
- **Counting:** jobs collect `TollsTaken` beside the journal records and settle them when they give the purses back; the player's two commands and the flow requests count at once. Each entry names the place that took the toll.
- **The part (P-d):** `pay_parts` runs at the top of `fiscal::close_week`. A noble gets 300 permille of its territory's week as `TransferKind::TollPart` (save tag 54), a king nothing.
- **The player's tolls** are `RoadToll` now, not `Tax` (P-p).
- **`LocalRule`** got `toll_step`, `toll_dir`, `toll_year`, `toll_last` and `toll_week`. A load refuses negative sums and steps beyond the configured most.

## Decisions

| Point | Decision |
|---|---|
| Where the part is paid | before the week's tax is counted, so that it lowers `net_tax` as the plan's test asks. It is paid from what the treasury holds and never more; what is lacking is not owed. |
| `gate` income in the vote (Task 6) | stays the whole toll. The part is no cost of the gate. |
| `toll_dir` | is written only when a house moves. A year of standing still keeps the direction. |
| A territory without people or without a road | stands still, whatever its type (review focus 1). |
| Late tolls | count for no territory (P-c). |
| New refusal in the config | `lord.toll_step_permille` x `lord.toll_max_steps` must stay below 1000: from there on a toll could be lowered to nothing or below. |

## The test of all paths

`every_toll_path_is_counted` failed at first: the treasuries got more than was counted, 46,658 and 39,767 coins in half a year of `lod.mode,1`. The gap was exactly the tolls paid late, which are not to be counted, so the test was wrong and not the code. It now gives every payer coins each week, so that nobody pays late, and puts in one late toll of 100 coins that must be missing from the count. All five kinds of payer occur: companies, merchants, the player, requests and workshops.

## Older tests touched

| Test | Why |
|---|---|
| `merchants/system/custody_transit_tests.rs`, `policy_system/era_tests.rs` | a moved import; `Review::new` lost its argument for the tolls |
| `cash_tables_tests.rs`, `fiscal_state.rs` `every_kind_has_a_decided_class` | the new kind `TollPart`; `RoadToll` |
| `local_rule.rs` `a_house_lives_on_its_tax_aid_and_capital` | the toll part is income of the house |
| `flow_capacity.rs`, `systems_merchants.rs` | `FlowJob` has the field `tolls_taken` |
| `fes-data/tests/config.rs` | a row for the new refusal |
| `common/fiscal.rs` | `systems_of` split off from `world_of_systems`, for a world on another map |

## Checks

- Tests of this task and the changed ones: 71 run, 71 passed (`fes-sim`); `every_validation_error_uses_the_csharp_text`: 1 run, 1 passed (`fes-data`). Before the code: 25 run, 18 failed as meant.
- `one_and_eight_workers_count_the_same` is among them.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: 0. After that run one line moved within `fes-data/src/config/mod.rs`; clippy sees it again with R10.
- Trial join with `claude/upbeat-brown-1057qd`: the same eight files as before this task conflict (both `config.csv`, `fes-data` `dispositions.rs`, `asset_prices.rs`, `module.rs`, `private_banks/system.rs`, `share_capital/companies.rs`, `world/mod.rs`). `policy_system.rs` and `merchants/system.rs` join.

## Not checked

- The whole suite (order of 12-29), the full-scale map, and what the steps do to trade over years.

## For the next task

- `toward_mean`, the map of road neighbours and "the purse covers its keep" are in `toll.rs`. Task 8 needs them by place and moves them up to `local_rule.rs`.

## After the review

- **The part leaves the treasury before the state reads it.** The new system `agents.toll_parts` (Finance, `sim_order::EARLY`) pays it, before the first reader of that phase; `fiscal::close_week` no longer does. `net_tax` falls by it through the journal as before. No toll is taken in or after Finance: `every_toll_path_is_counted` now checks in each week that the part is three tenths of all that the land took. Production still comes before it and reads the treasury twice after the player's own tolls: for the week's subsidies and for the crown's metal (see "After the second review").
- **Trails are no roads** in `roads_between`; ways over water are. Only territories count as neighbours for the toll. The merchant guilds of Task 12 use the same function, so trails do not join them either.
- **The check of the saved steps** (and of the farms of Task 10) is `local_rule::validate`, called in `Simulation::load_with` before `notify_loaded`. The section refuses any version but its own.
- **`service:NodeTolls`** has a second entry with the writer `agents.local_rule`.
- New tests: `the_part_is_gone_before_the_state_looks_at_its_treasury`, `an_emergency_leaves_the_lord_his_part`, `trails_are_no_roads`, `a_matcher_looks_at_the_land_of_lords_alone`, `a_week_after_a_load_is_the_week_without_it`, `a_wrong_step_is_refused_whatever_systems_run`, `the_tolls_are_compared_after_the_lords_review` (`replay_services.rs`). All but the week after a load failed before the repair.
- For later: `works::followed` (Task 9, not part of this review) looks for what a neighbour built along trails too.

- Older tests that the full run showed red, each changed here:
  - `fiscal_service::a_behind_state_spends_nothing`: `TollPart` passes the hold. The lord's part is never the state's income (P-d), so it is another party's money, like a refund of company tax (decided by the lead).
  - `houses_consume::the_year_closes_with_its_tax_in_it`: `TollPart` is in the list of what a house earns. That explains the whole difference: the sums are equal again at every house in the weeks 0, 1 and 52.
  - `systems_finance_c::review_runs_yearly_and_sets_toll_rates_in_the_nation`: the expected rate is worked out from the nation's step and the lord's.
- To move the commit before Task 10: `local_rule::validate` also checks the farms (`farm::types_are_sound`); leave those three lines out there.

**Checks:** `lord_toll` 22, `lord_relief` 15, `lord_farm` 19, the tracker's test and the three older tests of the full run: 60 run, 60 passed; the same run held `guild_insurance`, with 17 passed and one red that was written for the repair of Task 12. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` clean. Nothing wider was run.

## After the second review

- **Production holds the unpaid parts back.** `toll::unpaid_parts` gives by nation what the lords still get of `toll_week`; `pay_parts` pays the same list (`parts_of_week`), so both use one sum per territory. No new column and no second time of payment.
- **The crown's metal:** `open_metal_week` asks once and adds the figure to each nation's floor. `crown_shares` now takes the week's budget in place of reading `need` a second time, so the shares of the mines and the pre-emption stand on one floor; `plan_pre_emption` is as it was. The mint's bid and `treasure_demand` run after the parts were paid and hold nothing back.
- **The subsidies:** `open_subsidies` takes the figure off the excess before the cap is worked out.
- The comment on `Review::roads` names the territory whose roads lead only to land that nobody rules.
- New tests in `lord_toll`: `the_crown_takes_no_metal_for_the_lords_part` (floors of 500 and 0 permille), `the_crown_asks_its_mines_for_nothing_on_the_lords_part`, `the_cap_of_the_subsidies_leaves_the_part_out`; these three failed before the repair. `the_mint_holds_nothing_back` passed before it as well and guards against a second deduction.
- `metals_purchases.rs`: the rig `Crown` is open to `lord_toll`, and its `shares` passes the budget. No assertion changed.
- **A third reader, not repaired here:** `agents.sites` (`sites::purse_left`, phase Production, after `agents.production`) spends the whole treasury on the state's building sites, without a floor. It is not in the review head, so it stays out of this commit. Proposal: `purse_left` takes `unpaid_parts` off a nation's coins; all three of its callers are in that system.

**Checks:** `lord_toll` 26, `metals_purchases`, the aid tests and the sites tests of the library: 73 run, 73 passed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` clean. Nothing wider was run.

One of these, `aid_tests::a_blocked_destination_gets_no_grant_serial_and_forked`, was red on the work branch before this repair and is green on the review head. The rule stands: a field is worked whatever room the shelves have (`is_seasonal(f) || has_output_room`), and in the sample world of the branch a farm happens to need a tool in that week. The test now leaves the fields without coins. That is a commit of its own, which the review head does not need.

## After the third review

- **The production job never sees the unpaid parts.** `TakenColumns::take` takes them off each nation's reserve and `restore` adds the same figures again, so no payment of the job can reach them: neither the metal nor an aid grant nor a product subsidy. `hold_back` is gone, and `crown_shares`, which reads the world, takes the wallet less the parts. `open_subsidies` is as it was. Never more is held than the treasury has, so no reserve goes below 0.
- **The other user of these columns** is `seed::with_job` (seed for the fields, tools for machines). It takes nothing out of a treasury, and it also runs in Finance, when the parts are paid but `toll_week` still stands. It therefore holds nothing back.
- New test in `lord_toll`: `no_subsidy_comes_out_of_the_lords_part`. With a floor and a target of 0 the crown buys metal for 240,000 coins and keeps the 90,000 of the lord; before the repair the subsidies of the week left 85,385. That sum is exact, so what is taken off comes back whole.
- `metals_purchases.rs`: `goods_made_before_the_mine` is open to `lord_toll`. No assertion changed.

**Checks:** `lord_toll`, `metals_purchases`, the aid tests, the tests of the production job and of the seed: 152 run, 152 passed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` clean. Nothing wider was run.

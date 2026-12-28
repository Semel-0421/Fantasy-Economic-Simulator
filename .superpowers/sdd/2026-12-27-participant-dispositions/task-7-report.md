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

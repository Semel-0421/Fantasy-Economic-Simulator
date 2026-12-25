# Long tests after M3

- Commit: `2767a2f6` (`origin/rust-port`), branch `claude/m3-after-long`.
- Command, in `engine/`: `cargo nextest run --workspace --all-features --profile long --run-ignored all --no-fail-fast -E 'not test(=web_fixtures::write_web_fixtures)'`. `write_web_fixtures` is left out because it rewrites `web/`.
- Result: 94 run, 77 passed, 12 failed, 5 timed out (limit 1 h). Wall time 15,329 s (4 h 15 min), 4 cores.
- Money below is in the engine's unit (hundredths of a gold), unless gold is named.

## Where each of the 17 stands now

| Test | Class | Now |
|---|---|---|
| `rotation_catches_the_faults_that_the_full_check_catches` | scene | repaired, passes (1,140 s) |
| `dropping_the_buyers_hold_is_noticed` | scene | repaired, passes (2,146 s) |
| `path_bounds_coins_with_transmutation` | engine, then scene | both repaired, passes (154 s) |
| `repeated_previews_with_queued_orders_change_nothing` | scene, then engine (memory) | scene repaired, still fails on the memory mark: open |
| `fullscale_supply_covers_opening_balances` | scene, then balancing | scene repaired, still fails: open |
| `restored_world_matches_for_a_year_s3` | engine (`testing` feature) | repaired, passes (5,978 s) |
| `scenario_s2::golden_path_profits_from_the_orders_the_dividend_and_the_coupon` | scenario | open, not repaired |
| `restored_scenario_plays_the_same_s2` | scenario, same cause | open, not repaired |
| `living_start_free_mode` | balancing | open |
| `living_start_free_mode_thirty_years_seed_1`, `_seed_2` | balancing | open |
| `three_years_of_seasons_hold_together_free` | balancing | open |
| `restored_scenario_plays_the_same_s3` | length | passes without a limit (5,455 s) |
| `restored_world_matches_for_a_year_s1`, `_s2` | length | pass without a limit (7,917 s, 6,499 s) |
| `every_facility_quote_matches_in_every_group` | length | passes without a limit (8,751 s) |
| `three_years_of_seasons_hold_together_fullscale` | length, then balancing | fails without a limit (8,590 s): open |

The single reruns ran two or more at a time on 4 cores, so their times are rough. No test of the class **record** was found, so none was removed.

## Ten slowest

| s | Result | Test |
|---|---|---|
| 3600 | timeout | the five tests marked length above |
| 3271 | pass | `scenario_restore::restored_scenario_plays_the_same_s1` |
| 3256 | pass | `scenario_s3::golden_path_sells_abroad_under_licence` |
| 2646 | pass | `scenario_s1::golden_path_reaches_three_times_the_starting_coins` |
| 2209 | fail | `scenario_restore::dropping_the_buyers_hold_is_noticed` |
| 2061 | fail | `scenario_restore::restored_world_matches_for_a_year_s3` |

Two passing tests are within 10 percent of the limit.

## Scene (repaired, commit "scenes of the long tests fit the tile map")

- `rotation_catches…`: `stale employed rows for (8, 74)`, [89, 88] against [88, 89]. Both sides of the comparison shared one memo while the injected fault reverses the rows. Each side has its own memo now.
- `dropping_the_buyers_hold…`: `Option::unwrap()` on `None` (`scenario_restore.rs:119`). The buyer now has cash enough to pay without the hold, so nothing changed when it was dropped. Its other cash is moved to households first.
- `repeated_previews…`: `NoStock`; the shelf holds eight and the test bought nine. It buys 3 × 2. **A check was taken out:** the end of the test saved and loaded the game, and loading a scenario save is refused by design ("Scenario snapshots cannot resume as saved games."). That the queue of a preview survives a save is no longer checked at full scale by this test. The previews now agree and leave the hash as it was; the last line fails, see engine.
- `path_bounds_coins…`: once the crash (below) was gone it failed at turn 468, `supply 225018168 over path 223777595`. Approved rule D4 lets a debasement pass the path, and `money_long` asserts the path only with emergencies and debasement shut. The test now takes the same two rows (`SOUND`, moved to `tests/common/coinage.rs`). That debasement made this excess was read from the rule, not measured at turn 468; with the rows the ten years pass.
- `fullscale_supply_covers…`: the probe set a supply of 1,000,000,000, from before the silver unit. It runs at the shipped supply now, because the banks' starting capital is a share of it. It still fails, see balancing.

## Engine

The first two are repaired, see order B; the third is open.

- `path_bounds_coins…`: `index out of bounds: the len is 167 but the index is 167` (`bond_desk.rs:155`).
- `restored_world_matches_for_a_year_s3`: `turn 57 difference MerchantSystem.pool.route_budget`.
- `repeated_previews…` (open, not repaired): `preview retained 45847524 bytes`; the mark is 20,000,000 (plan 7A). The first preview leaves this much behind and a later one 1,544 bytes, so it does not grow with each preview. Likely cause, read from the code and not measured: the buffers that `preview_queued` keeps between calls (`preview_scratch`, `preview.rs`) hold copies of world columns and are as large as the world. Smallest repair: measure those buffers and drop the largest after each preview, or set the mark again; both are the lead's call.

## Scenario 2 (open, not repaired)

Both tests stop at week 7: `command refused … The group cannot pay for them.` The golden path sells 20 shares at once and the workshop's group can pay for 3.

| Week | Share price | Group cash | Shares it can pay | Profit |
|---|---|---|---|---|
| start | 12,786 | 559,904 | 43 | 0 |
| 1 | 13,133 | 780,710 | 59 | 6,940 |
| 2 | 13,489 | 621,455 | 46 | 14,060 |
| 3 | 20,467 | 444,035 | 21 | 153,620 |
| 4 | 20,868 | 250,547 | 12 | 164,246 |
| 5 | 21,038 | 100,000 | 4 | 190,306 |
| 6 | 21,467 | 95,804 | 4 | 201,090 |
| 7 | 22,035 | 86,510 | 3 (sold 3 of 20) | 212,450 |
| 8 | 10,310 | 10,140 | 0 | 13,125 |
| 9 | 10,580 | 0 | 0 | 17,715 (bonds bought for 830,300) |
| 10–22 | 10,857 to 14,704, once 19,275 (week 13) | 0 | 0 | 129,048 in week 17 after the coupon of 65,978; 161,417 at the end |

Selling only 3 shares and playing on, both objectives are still reached (profit 1,614 gold, dividend 200 gold). What no longer works is the lesson "sell on the rumour" for 20 shares; the scenario's own intro says that the group buys back only a few shares a week.

## Balancing (none of the four classes; approved values and marks, nothing changed)

- `fullscale_supply_covers…`: by the test's own sum the continents need 5,285,567,123 to 5,493,781,617 (seeds 1 to 3) against the shipped 5,000,000,000. The engine's own check at the start passes.
- `living_start_free_mode`: arrivals with a gap above the trade band: 26.9 % (seed 1, 43 of 160), 29.4 % (seed 2, 47 of 160), 34.4 % (seed 3); the mark is 30 %. The two thirty-year tests fail on the same line only.
- `three_years_of_seasons…_free`: limit 8 weeks sold out. Bread 11, 13, 13, 13, 10 and 12 weeks in markets 11, 16, 17, 18, 23 and 25; porridge 10 weeks in market 9.
- `three_years_of_seasons…_fullscale`: 1,518 staple shelves in 1,008 markets are sold out for more than 8 weeks: grain 4, flour 151, bread 691, porridge 672. 113 of the flour shelves and 3 of the grain shelves are empty for all 156 weeks. The log of 12-24 has 1,311 (baseline) and 1,330 (seasons), so this is about 190 more than before M3; the cause was not traced. One more fault: `turn 47: farm 11893 went bankrupt while growing`. No fault of coins, stock, crops or harvests in the 156 weeks.

## Length

`every_facility_quote…` was one test per group (13) until the triage merged them (`bb04813b`). Smallest repair: split it again. The four others step a full-scale world, so they need a longer limit in `[[profile.long.overrides]]` (2 h 30 min covers every time measured here). Not changed.

## Order B: two engine repairs

1. **Bond offers** (commit "bond offers follow the number of groups"). Offers are made once a turn. A group founded later in the same week had an index beyond the list, and the 64 spare places were added only when the list was reallocated, so they ran out. The list is now sized to the groups each time it is filled, and a group that came later has offer 0 until the next turn, as a spare place gave it before. No rule or value changed. New test: `a_group_founded_after_the_offers_waits_for_the_next_turn` (100 groups founded after the offers).
2. **`live_route_origins`** (commit "the compared route budgets take the routes of their week"; `testing` feature only). It was filled only when empty. **It is refreshed each turn right after the flow makes the budgets, not where the tables are rebuilt:** the rebuild (`tile_works::build`) cannot reach the merchants' private field, and here the list always is the table that the budgets were made on.

Run: fmt; clippy for the workspace with `-D warnings`; 182 tests of the touched modules and of the changed helpers, all passed; the two long tests named in the order, both passed. Of the reruns, `restored_world…_s1`, `_s2`, `restored_scenario…_s3`, `every_facility_quote…` and the full-scale seasons ran on `2767a2f6` with the scene repairs only, without the two engine repairs. Not run: the full suite, the 30-year full-scale run that stopped at week 241 on the same fault.

Open: the scenario 2 lesson, the balancing marks above (first the full-scale shortage of staples), the memory a preview keeps, the time limits, the lost save check of the preview test.

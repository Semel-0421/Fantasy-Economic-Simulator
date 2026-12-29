# Task K2: the week of a site (BM2 to BM4)

## Built
- `agents/sites.rs`: system `agents.sites`, production phase, after production and before the request system (K-a). A site buys what its next week of work lacks (cheapest source first, price and haul under the cap), leaves a bid for the rest, pays its hands and does the week. After `site.idle_weeks` without a unit or a step it is given up (`WorkGivenUp`), and the state's project with it.
- `world/works.rs`: `Work.site`, `Work::is_ready`, `TileWorks::promised`. `world.works` is version 2; a work of version 1 loads, gets no site and ends in its week.
- `agents/buildings.rs`: section `agents.buildings` version 1, the wages of the week per place. Migration counts the hands as jobs (K-i).
- Journal kinds `Construction` (hands) and `SiteGoods` (material), in every table of kinds.
- The state and the player begin works with `open_site`. Nothing is paid at the start; sets without tile roads pay whole as before (K-k).
- K-j: a kind is no candidate where a good of its bill has no market in reach. The player's road is refused there with "No market in reach sells the material."

## Promised coins (point 5)
`raw_state_excess` takes `sites::promised` off. Its readers:

| Reader | Sees the promise taken off? |
|---|---|
| `strategic_subsidy`, `subsidies` (3), `private_banks/shares`, `private_banks/lender`, `production/mod`, `state_spending` | yes: they give away what is free |
| `state_projects` (plan) | yes: else two works are begun with the same coins |
| `debt_service` | yes: only what is free redeems early; service itself reads the wallet |
| `local_rule/toll`, `policy_system/royal_vote` | yes: "at its target" means after its works |
| `economy/state_loans` (nobles' help, the king's fill, stable weeks) | yes: a treasury that promised more than it has is short |
| `treasure_demand` | yes: the state comes first |
| `fiscal_year` (year-end excess) | yes: before K2 the coins were gone already |
| `emergency` (excess part of a bill) | yes |

All of them saw the same before K2, when a work was paid whole at its start.

**A fault my own test found:** three places worked out the target as "wallet less excess". The promise would have raised the target there: `emergency::bill_of`, `fiscal_year::snapshot_year_end`, `metal_purchases::need`. The first two now ask `state_target`; the third keeps the promise whole beside its floor. Test: `sites::tests::a_promise_is_neither_free_nor_a_target`.

Not covered by the promise: `defense` (year budget) and the refill of the international reserve read the wallet itself, as before. They can take promised coins; the site then waits.

## Decisions
- `promised(world, holder)` and `Work::is_ready(turn)` need no `db`: the site keeps its own price and weeks.
- Haul: `input_sources` makes the nearest market free of haul for a workshop. A site pays every road, as the text and the test of the plan want.
- The bid goes only as far as the purse would pay, on the first cell in reach under the cap.
- A held nation's site rests and counts idle, so it may be given up after a year.
- The builder's own goods on the shelf are not bought from himself.
- Order: by place, then by age. All six kinds of today serve, so BB1 has no key yet.
- Load refuses: a wrong length of `got`, a level of no work, a price or week out of range, a double site id.

## Contradiction to settle at the join (point 2)
The second stream's `output_dearness` in `state_projects.rs` judges by `good_usual_price`; a site counts units and caps by the base price of the Mid grade. Where the usual price stays above the cap, the state would choose a work for a dear good while its site finds the material too dear and stands idle.

`state_projects.rs`: my lines keep away from `opening_start`; I expect conflicts only at the top of `finish`.

## Older tests touched
All because a work is no longer paid whole at the start, or not finished without material:
- `state_projects/tile_tests.rs` (`build` helper, `a_project_is_finished_after_its_way_left_the_table`), `roads_tile_tests.rs` (`build` helper and the two tests of a road under way): the site is given its material by the new helper `supply_sites`.
- `fiscal_state.rs`, `stats/cash_tables_tests.rs`: the new kind in the lists.
- `world/works/tests.rs`: version 2, refused from 3.
- `common/on_tiles.rs`: `load_changed` and `start` split out of `build`.

## Checks
- `cargo nextest run -p fes-sim --all-features` with `site_week site_bill agents::buildings agents::sites tile_works state_projects tile_tests works:: fiscal_state player_commands journey cash_tables emergency fiscal_year metal_purchases web_fixtures`: 255 tests run, 255 passed.
- `cargo fmt --check`: clean. `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the whole suite, the full map, any long run. An earlier run of `disclosure`, `macro_accounts` and `migration` passed before the last repairs; they were not run again.

## For the next tasks
`sites::payer` and `SiteWeek::purse_left` are the two places a new holder needs. `supply_sites` finishes a site in a test.

## Repair: the lords' unpaid parts

A site took the whole treasury as its purse, with the lords' parts of the week's tolls still in it (`agents.toll_parts` pays them in Finance, after the sites). `SiteWeek::purse_left` now takes `unpaid_parts` off a nation's coins, never below 0. The figure is worked out once a run of `agents.sites`, and not at all in a week without an open site.

New test in `site_week`: `the_lords_part_of_the_week_builds_nothing`. A treasury that holds nothing but a toll of the week builds for seven tenths of it, and the lord then gets his whole part. Before the repair he got nothing.

Do other systems I added stand between Commands and `agents.toll_parts` and spend or measure a treasury?

| System | |
|---|---|
| `agents.sites` | yes, repaired here |
| `agents.roads` (upkeep of the works) | no: Finance, `LATE`, after the parts |
| `agents.tile_works` | no: Finance, `LATE + 20`, and it reads no treasury |
| `agents.state_projects`, `agents.local_rule` | no: Finance, after `EARLY` |
| the closings of `trade_books` and `local_rule` | no: after the pipeline |

Not mine, looked at in passing: `agents.production` holds the parts back since the third repair of Tasks 7 and 8. `agents.debt_service` runs before the commands, when last week's parts are paid.

**Checks:** `site_week`, `lord_toll`, `lord_works` and `sites::tests`: 69 run, 69 passed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` clean. Nothing wider was run.

## Repair: one purse, one continent

**Bids.** `SiteWeek::supply` only notes what is missing (payer, place, cell, cost, units). `leave_bids` goes through the notes once every site has bought and built, in the order the sites were served, with a running sum of what each payer's bids already take. So all bids of a builder come to no more than what its purse holds after everything its sites bought and paid that week. A site given up that week leaves no bid. `purse_left` is now a free function that buying and bidding share; the player's branch is never below 0.

A player with deposits in two nations: the sum runs over the one `Account::Player` of the continent, so a deposit that pays for one place also counts against the other. That bids too little, never too much.

**Saves.** `sites_fit` also asks that the `from` of every site is a settlement (`SettlementLand::tile_of`) and that the site of a nation lies on the nation's continent. Checked against every place that opens a site:

| Opens a site | Its `from` |
|---|---|
| `state_projects/on_tiles::begin_work`, farm or mine | a node of `PurseState::nation_nodes` with free land in `FreeLand::by_place`, which holds settlements only |
| the same, harbour | a port of the nation |
| the same, road or highway | the end of a route whose two ends float the nation's coins |
| `local_rule/works` | the seat of the house (`houses_fit`) |
| `commands/places`, the player's road | the end of a route |

`nation_nodes` and `node_float` come from the parents on the map, and a node has the continent of its parent. Foreign rule and provinces that change hands move `NobleState::city_holder`, never these. In the free and the full data every port and every end of a written route is a city or a village, and each city and village has its tile (counted in the files).

**Small.** The comment and the test name speak of the number, not of age: `the_lower_number_at_a_place_buys_first` was `the_older_site_of_a_place_buys_first`. The rule is the same.

**Tests**, all in `site_week`: `one_purse_backs_the_bids_for_all_goods` (also a purse above 0 that pays a part), `two_sites_do_not_bid_with_the_same_coins` (the bids, and who gets the goods), `the_wages_of_the_week_are_not_bid_with_again`, `a_site_given_up_leaves_no_bid`, `a_player_in_debt_takes_no_bid_of_others_away`, `a_state_builds_only_where_its_coins_are_spent`. All six failed on the old code. The wages test failed there on its own set-up, which I corrected; with the bids put back into each site's own turn it fails on the bids, and so does the one of the two sites. With the settlement taken out of `sites_fit` the save test fails on that line.

**Older tests touched:** the one renamed. Its set-up now uses the shared helper; its figures are the same.

**Checks:** `site_week`, `site_bill`, `sites::tests` and `household_cash::tests` (the last for the commit after this one): 38 run, 38 passed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` clean. Nothing wider was run.

**May turn red elsewhere:** tests that count on `input_bid` of a cell where a builder has two sites or lacks two goods, and saves written by hand with a site at a node that is no settlement. I know of none.

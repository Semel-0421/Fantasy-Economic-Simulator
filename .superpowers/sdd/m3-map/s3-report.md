# Stage 3 report (tables, gates, the switch)

part B pushed at 422ba962; part C: 7b43f6c7 (data and tests), 0fb7f381 (joined with `origin/claude/m3-map`, stages 1 to 5), d378c77b (scenario 1)

## Signatures stages 4 and 5 build on (changed since the stage 3 plan)

- The entries are not a service of their own. `RouteTable.land` holds `LandEntries`; `routes.entry(route) -> Option<&LandEntry>` gives the tiles, gates, danger and weeks of a land entry; `routes.between(from, to, Way::Land | Way::Water)` finds the route of a pair.
- `LandEntry.arrives_by_road: bool`: the last step is a road step (settlement surcharge is due).
- `LandEntries.levies: Vec<Vec<Levy>>` by route id. `Levy { toll: Option<i32>, surcharge: Option<i32>, market: i32 }` with `Levy::rate(tolls, surcharges, is_specialty)`.
- `RouteTable::levies(route) -> impl Iterator<Item = Levy>` and `RouteTable::border_posts(nodes, route) -> impl Iterator<Item = i32>` replace `arrival_levies_apply` (gone).
- `trade_license_needed` is now `trade_licenses_needed(nodes, routes, route) -> impl Iterator<(kind, nation)>`: a way may need more than one.
- `Travel` and `trip_quote` / `try_quote` take `way`; `TripQuote.toll` is the sum over the territories, and `Travel` pays each its own.
- `RoadDistances::path`, `path_within(routes, from, to, weeks)` and `next_hop_within(.., weeks)` keep the weeks left. `next_hop` alone is only for a first step: asked again at every stop, a way can grow beyond 8 weeks (`s3-ways-out.md`).
- `FlowJob` has a field `parent` (places of the nodes).
- `RoadDistances::path_under_way` / `hop_under_way` and `AggregateRoute::under_way`: the way of a load that was sent before a rebuild (no bound of 8 weeks). `ScenarioRules.pending_raids` holds `PendingRaid { from, to, loss_permille }`.

## Review follow-ups

Review of stages 1 and 2 (all in part B, 422ba962, except the last): marks in the `shore` column are refused with their place; a saved road on water and a settlement's tile without a road are refused on load; the section `world.tile_roads` takes version 1 only, and bytes left over are refused (`RoadState` beside it does neither: it takes any version and leaves surplus bytes unread); the road web test covers two continents; `TURN0_KEYS` has `world.tile_roads` (part C).

Review of parts A and B:

| | What changed | Commit |
|---|---|---|
| F1(b) | On tiles open entries are ranked by exact time, then by node. Paving changes no pair and no id. A set without tile columns keeps its ranking. | 946d956d |
| F1(a) | A facility load under way takes the fastest way of any length when the table holds none; without any way it stays, pays its upkeep and asks again next week. | d0b4c752 |
| F3 | A scripted raid waits for the two ends of a way. | 12112513 |
| F4 | `carry_worth` counts the tolls of goods that do not sell at the end, by the same sum that `trip_charges` pays. | 8bc3cee8 |
| F6 | The decay test looks its route up by the pair. | bbb65729 |
| Follow-up 1 | A signed aggregate load that has not left yet asks for its way without the bound of 8 weeks (`aggregate_route` calls `AggregateRoute::under_way`). Before, it waited for good with its goods and escrow locked. | 42701e43 |
| Follow-up 2 | A merchant carrying a bought request lot goes on by the fastest way when the table has none (`serve_lot` uses `hop_under_way` for the leg to the poster). The empty leg to the source stays bounded. | 07726790 |

**The other places that ask for a way** (F1a):

- `job_freight.rs` `carriage_hop` and `advance_booked_return`: no panic before, but a row whose way was gone would have stood still for good. Both use `hop_under_way` now.
- `aggregate/carriage.rs` "reachable replacement market" and "viable aggregate route": the way is asked for in the same pass that screened it, so they hold. A load that has not left yet leaves by the fastest way of any length (follow-up 1).
- `facility_direct.rs` "screened facility route": screened in the same call.
- `job_requests.rs` `serve_lot`: a bought lot goes on (follow-up 2). Without any way at all, or without a bounded way to the source, the lot is cancelled.
- `carriage_plan.rs` (own rows on their way home): without a way within 8 weeks the row counts as held until the pair has one again.

**Tests that depend on features of the map** (F6; an integration test cannot use the small sample maps of the unit tests, and a map written for them is more than a few lines):

- `tile_tolls.rs`: all read the large set. They need a road inside one region, open ground into another region, a way through two nations and one out and home again, a crossing without a post, two ports with both a road and a sea lane.
- `tile_works.rs`: the small set. They need a bare road of more than three tiles and a road tile between two places whose loss moves ids.
- `gate_tests.rs`: the small set. They need a road with one gate; the second gate, the rates and the prices are set by the test.

`flow_job/shares.rs` rounds each toll in its own coin before the exchange. That is meant: the payment rounds there too, so the sum weighed is the sum paid.

## Part C, the switch

**Data.** `data/free` and `data/fullscale` hold the files that lay in `next/`; the folder and `OverlaySource::next` are gone. `data/free/config.csv` has `road.base_fee,200` (placeholder, the fee the land routes had). `data/tools/tag-fullscale.mjs` writes specialties only and keeps the terrain tags. `TURN0_KEYS` has `world.tile_roads` and `world.works`. `Tools/map-tiles` still writes to `next/` by default, on purpose: a new map is looked at before it replaces the old one.

**The old small map as a sample.** `engine/fixtures/written_roads/` (three files) keeps the land routes written by hand and tiles without roads. `fes_core::testing::written_roads_data_dir()`, and `written_roads_config` / `build_written_roads` in `tests/common`. It is not a record: tests of a rule use it for places and trails they name.

**Scenarios (8.5).** Names of places and roads only; amounts, weeks and seeds are as they were.

| | New places | Checked |
|---|---|---|
| S1 | village k0n0r1c1v0, town k0n0r1c1, on by k0n0r1c0 to k0n0r1c4; raid on the last stretch | started before the join. The first village chosen (k0n0r1c1v2) sells no produce on the new map; k0n0r1c1v0 does (40 units can be bought) and its trip to the town is offered. The later hops and the play itself were not run |
| S2 | none: seed 10 still puts exactly one level-1 toolsmith in k0n0r1c3 | `workshop_row_is_the_toolsmith_in_its_town` run once before the join: passed, share price in the band the text names |
| S3 | k0n0r0c0, k0n1r1c1, k0n1r1c0, k0n1r0c4, k0n1r0c1; warning at k0n1r1c1, raid from there to k0n1r1c0. The border is the first hop, so the test of the missing trade licence asks for a trip to k0n0r0c1 (allowed) and to k0n1r1c1 (refused) | started before the join; 8 units bought; each hop is offered |

Stage 6: the S3 trip has four hops of one week where it had six, so the shortage of week 12 may start after the arrival. The play-throughs are long gates and were not run.

**Tests moved to the sample map** (they name a place, a trail or an amount of the old map; the rule tested is the same):

- unit: `agents/defense`, `start/history`, `intermediation/carriage/quote_tests`, `intermediation/relocation/tests`, `merchants/system/carriage_tests` and `custody_transit_tests`, `merchants/flow_job/aggregate_tests`, `facilities/remote_sale_tests`, `production/aid_tests`, `state_projects_seed_tests` (2)
- integration, whole files: `merchant_facility_demand`, `metals_smith`, `requests_merchants`, `trails_back_way`, `trails_consumers`, `trails_routes`
- integration, single tests: `output_market`, `systems_finance_a` (2, written roads), `history_events::new_road_is_cheaper_and_faster`, `player_commands_b::player_builds_a_road_and_keeps_it_up`, `old_save` (the aid habits; the load on written roads), and from stage 5 one part of `walk` (a set without territory)

- by the helper `build_two_nations` (`tests/common/credibility.rs`), which edits tiles and routes of the old map: one test each in `credibility_custody`, `credibility_debasement` and `credibility_standard`

**Back on the shipped map after the review.** These rules do not depend on the map. The helper `build_pressed` (`tests/common/pressed.rs`; tests of `credibility_debasement`, `credibility_hoards`, `credibility_recoinage`, `credibility_views`) and `private_banks_guarantee` pass there as they are. Eight failed for their scene, none for the engine, and are repaired in the scene:

| Test | Cause |
|---|---|
| `credibility_custody` set-off (3) | the group's first facility is now a butchery; its sales of the week paid the loan before the set-off. It starts far under zero |
| `credibility_emergency::nation_in_an_emergency_buys_no_metal` | the state is 6,859 short of its metal target, less than one unit (8,000 or 10,000); on the old map 10,784. It starts ten units lower |
| `systems_finance_a::rich_merchant_pays_wages…`, `systems_finance_c::association_helps…`, `systems_merchants::merchant_below_zero_cash…` | the first merchant row belongs to a trading company, which pays for it. They take a row that trades for itself (`common::on_own_account`) |
| `merchant_sales::what_households_do_not_need…` | all of the bread was sold, then the merchant loaded 1,066 for another town. The test now counts what the traders paid |

**Tests changed on the new map:**

- `map_view_tags`: compares with the tags of the data file. `facility_closing`: takes a cart that holds none of the good (the first one now does). `tile_state`: reads the shipped sets; three tests of the range rule (the synthetic map, the next small and the next large map) became one, `both_maps_hold_every_tile_by_the_range_rule`, and the synthetic map of `converted()` is no longer checked.
- `partnership/property_tests`: picks a city abroad, and prepares the tax periods in every step. The rig left that out with one currency; no engine fault.
- `journey::a_way_without_its_licence_is_not_offered`: sets the base fee to 0, which the shipped config no longer has.
- `stock_market_views_cover_every_continent_and_nation`: see "Times".

**Pins removed** (no test function is gone):

- `fes-data/tests/tiles.rs`: the size of the two grids; it now compares placed tiles with the settlements.
- `metals_veins`: "a metal site has the tag `mountain`" and "old sites have `mountain|hills`". 7.1 reads the terrain off the map and does not tie specialties to it. On the new large map many metal villages have neither tag (k0n1r0c0v2; almost all of k1n1r0 and k1n3r0).

## Counts (seed 42)

**Request ways refused** (`walk` in `job_requests.rs`, one count for each way asked for):

| | Small set, prehistory and 26 weeks | Large set, prehistory | Large set, weeks 1 to 4 |
|---|---|---|---|
| asked | 183,203 | 1,641,428 | 88,871 |
| refused | 30,074 | 282,018 | 13,774 |
| the way enters a place out of range by a trail | 47 | 21,035 | 1,005 |
| of these, the goal itself is in range | 0 | 76 | 0 |
| the way enters a place out of range by road | 30,027 | 224,430 | 10,378 |
| of these, the goal itself is in range | 0 | 1,820 | 67 |
| another reason (by the code, a missing trade licence) | 0 | 36,553 | 2,391 |
| the table has no way | 0 | 0 | 0 |

So a trail costs a group a request it could reach by another way in at most 76 of 1.7 million cases. Nearly all refusals are goals out of range. The large set ran 4 weeks only.

**Facilities of the new large map at the start** (no prehistory, `start/demand.rs`):

| Continent | Facilities | Without the terrain tag they need | Beyond the slots | Places over their slots | Beyond, by tier 1 / 2 / 3 |
|---|---|---|---|---|---|
| k0 | 2,332 | 0 | 1,029 | 169 | 456 / 243 / 330 |
| k1 | 2,391 | 0 | 1,093 | 159 | 509 / 246 / 338 |
| k2 | 2,444 | 0 | 1,114 | 179 | 526 / 251 / 337 |
| k3 | 2,441 | 0 | 1,098 | 168 | 515 / 249 / 334 |
| k4 | 2,346 | 0 | 1,100 | 166 | 513 / 248 / 339 |

Not compared with the old map.

## Choices under section 11

- **Search.** For each pair the cheapest way within 8 weeks, with the last region in the state of the search, since the toll depends on it. `path_within` keeps the weeks left, so a trip never grows beyond the bound.
- **Rebuild.** The tables are built again in full. On tiles, ids follow exact time, then node, so paving changes no pair and no id. It can in theory change the path of a pair when two ways take exactly the same time.
- **Sets without tiles** keep their written routes and their ranking; requests and walks there still value tolls at the price of the source.
- **Base fee** is due when any step of the way is by road. An open entry whose way is all road counts as `Road`. The least charge is 1 silver.
- **Tolls.** The region's toll and the settlement's surcharge are two levies, rounded one by one. "A good without a market there pays nothing" is read as: the nearest market from the core town has a price for it, or nothing is due.
- **Licences.** A merchant going home from abroad needs none; a way from home over foreign land and back home does.
- **Which way.** Loads take the cheapest within their deadline; empty and returning groups the fastest.
- **Bounds of the config keys:** vehicle capacity 1 to 1,000,000 permille; vehicle cost and danger 0 to 1,000,000; paving, danger reduction and highway bonus 0 to 1000.
- **`LastRegion`** exists in memory; saving it is stage 5.

## For balancing

- Defence cost per route grows with the number of entries. Toll income falls.
- `agents.facility_remote_sale` is the slowest system in weeks 1 and 2 on the large map.

## The client will need

- `way` in `Travel` and in the quote is optional. `toll` is a sum over the places on the way.
- The map view reads tiles; the small map has other places' surroundings and tags.

## Times

- `stock_market_views_cover_every_continent_and_nation`: the 393 s were the world it built (the full-scale start with its prehistory), not the check.
- The prehistory of the large set now takes 530 s in the `testing` build beside other tests (409 s for build and test together before the switch), so in the full run the first test of the group `fullscale-start`, `stock_burst_stops_credit_in_every_nation_of_the_continent`, was stopped at its own 600 s limit. The stock market tests check rules that need the places of the large map, not its past: all eight now share a start without prehistory (`shared_world::fullscale_opening`), built once in about 60 s.
- Times after that: `stock_burst…` 280 s (own limit 600 s; its weeks at full scale), views 62 s, the other six about 1 s each.
- Nothing else came near 300 s in the full run. The longest: `seasons_start::the_start_still_fits_the_money_supply` 135 s, `save_continuation::copies_made_in_mid_quarter…` 74 s, `credibility_debasement::no_debasement_below_the_floor…` 66 s.
- The long tests that load the full-scale start with prehistory (`living_start`, the scenarios) start slowly as well: about 2,000 s each for scenarios 1 and 3 with two builds side by side.

## Full default suite

Once, on d378c77b (the joined tree), `cargo nextest run --workspace --all-features --no-fail-fast`:

`Summary [1242.910s] 3247 tests run: 3241 passed (4 slow), 5 failed, 1 timed out, 95 skipped`

The six, each repaired in its test (no engine code changed) and run again alone, passed; the full run was not repeated:

| Test | Cause | Repair |
|---|---|---|
| `stock_market::stock_burst_stops_credit…` | time limit, see "Times" | start without prehistory |
| `input_grades::input_haul_matches_reach_rules` | pinned the rule before ca94fb5b: a market without a road was still free | now asks that a market out of reach is no source |
| `player_commands_b::player_builds_a_road_and_keeps_it_up` | the rule of written roads; on tiles stage 4 has its own (`roads_tile_tests`) | sample map |
| `macro_accounts_tests::public_wages_by_source…` | sets the owner of a written road; a tile map has no such rows | sample map; `roads_tile_tests` asks for the mark of a road wage on tiles |
| `stock_market::funds_sell_short_while_heated…` | the fund had too few coins for the margin of one share | the scene gives it coins |
| `facility_closing::a_buy_back_by_the_owner…` | the neighbour's share costs more than the households offered that week | the scene gives the households coins |

## Not checked

- The sea route k0n0r0c0 to k0n1r1c0 of the large set lets the S3 trip pass by the warning and the raid; for stage 6.
- The scenarios' play-throughs and every other long gate; no 10- or 30-year run; no bench.
- Requests on the large set beyond 4 weeks; the start counts against the old map.
- 7.6 (danger of a way) was checked by reading, not by a test of its own numbers.
- `fes-golden check`: suspended until the records are made again at M3.
- `Tools/map-tiles/roads.ts:14-15` and `map.test.mjs:49` still hold 167 (stage 1).

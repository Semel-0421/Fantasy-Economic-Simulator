# Stage 3 report (tables, gates, the switch)

part B pushed at 422ba962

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

**The other places that ask for a way** (F1a):

- `job_freight.rs` `carriage_hop` and `advance_booked_return`: no panic before, but a row whose way was gone would have stood still for good. Both use `hop_under_way` now.
- `aggregate/carriage.rs` "reachable replacement market" and "viable aggregate route": the way is asked for in the same pass that screened it, so they hold. A load that has not left yet waits at its origin while the pair has no way within 8 weeks, and its deadline runs.
- `facility_direct.rs` "screened facility route": screened in the same call.
- `job_requests.rs` `go_toward`: without a way the lot is cancelled, and the group keeps the goods it bought.
- `carriage_plan.rs` (own rows on their way home): without a way within 8 weeks the row counts as held until the pair has one again.

**Tests that depend on features of the map** (F6; an integration test cannot use the small sample maps of the unit tests, and a map written for them is more than a few lines):

- `tile_tolls.rs`: all read the large set. They need a road inside one region, open ground into another region, a way through two nations and one out and home again, a crossing without a post, two ports with both a road and a sea lane.
- `tile_works.rs`: the small set. They need a bare road of more than three tiles and a road tile between two places whose loss moves ids.
- `gate_tests.rs`: the small set. They need a road with one gate; the second gate, the rates and the prices are set by the test.

`flow_job/shares.rs` rounds each toll in its own coin before the exchange. That is meant: the payment rounds there too, so the sum weighed is the sum paid.

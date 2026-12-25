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

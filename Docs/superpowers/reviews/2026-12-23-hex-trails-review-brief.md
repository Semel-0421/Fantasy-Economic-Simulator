# Review brief: hex trails (tiles as back ways beside the roads)

For an outside reviewer who reads this repository on GitHub. Everything below is pinned to commit `8b2173be` of branch `claude/hex-trails-build`.

## Your role

You are an adversarial code reviewer of a deterministic economy simulation engine written in Rust. Find faults; do not praise, do not summarise the change. If you cannot open a link, say which, and review what you could read. Do not guess the content of a file you did not open.

## What to read

The whole change against its base, as one diff (engine code and tests; the two tile data files are large, skip them):
- https://github.com/Semel-0421/Fantasy-Economic-Simulator/compare/742ff2f...8b2173be34eeb096ea1209e4a60d2d313db46a38.diff

The builder's report (anchors, readers of distance, measurements, open questions 1 to 6): https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/.superpowers/sdd/hex-trails/build-report.md

The rules the code must follow:
- Design: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/Docs/superpowers/specs/2026-12-22-hex-trails-design.md
- Plan: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/Docs/superpowers/plans/2026-12-22-hex-trails.md

Source files as they are after the change:
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/world/trails.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/world/routes.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-data/src/tiles.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-data/src/config/trail.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-data/src/map.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/views/trails.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/views/trip_quote.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/commands/travel.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/commands/places.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/statics.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/flow_job.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/job_requests.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/job_trip.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/job_beyond.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/job_coins.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/intermediation/carriage/quote.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/seeding/opening/opportunities.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/start/history.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/state_projects.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/defense.rs

The tests:
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/world/trails/tests.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/tests/trails_back_way.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/tests/trails_routes.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/tests/trails_consumers.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-sim/src/agents/merchants/system/trail_tests.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-data/tests/tiles.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8b2173be34eeb096ea1209e4a60d2d313db46a38/engine/fes-data/tests/config_trail.rs

## Rules of the project that matter here

- Deterministic integer math: no floating point; no result may depend on hash-map iteration order; ties are broken by a stated order; overflow and division by zero must be impossible for every value a data file or a save can hold.
- Coins are conserved: every coin that moves has a payer and a payee.
- A trail is a back way: no tariff and no specialty surcharge on arrival, no trade licence between nations, no insurance. Guards, encounters, route charges, range limits and the goods licence stay as on a road. A trail cannot be paved, gets no state road works and no defence count.
- The design's anti-goals: route finding must not become slow in a week of play; a road is never made worse by the trails beside it.
- Trails and their paths are derived from the data at load and are not saved; a save from another tile file must be refused, not misread.
- A data file is a trust boundary: a bad tile file is refused with a reason, never a panic.
- Tests check mechanisms, not recorded numbers.

## What to check, with concrete inputs

1. `compute_trails`: the search over tiles, its cut at the turn limit, the cap of trails per place, the tie order, both directions of a pair. Give a small map (tiles, places) on which the result is wrong, differs between two runs, differs by the direction searched, or links places it must not (across water, across a continent, a pair that already has a road).
2. The tile file loader: sizes, wrap, terrain codes, river marks, node positions, duplicate or missing tiles, a node on water, counts that overflow before allocation. Name an input that panics, allocates without bound or is accepted though wrong.
3. The back-way rule: find every place where a tariff, a specialty surcharge, a trade licence or an insurance is charged or asked on arrival or departure, and say for each whether a trail is handled. The builder lists the sites it found; name any it missed (search for readers of tolls, licences and policies, not only the listed lines). Also the reverse: a place where a trail wrongly escapes a charge that stays (route charge, guards, goods licence).
4. Places where a trail must be skipped: road building, state road sites, defence, prehistory road changes, ports, upkeep. Any reader of all routes that now treats a trail as a road with a wrong result.
5. The builder's open questions 4, 5 and 6 (capacity shared over more ways out; the merchant search growing with the third power of the ways out; a request by road refused because the shortest way is now a trail out of range). For each: is the fault real, how large, and what is the smallest change that keeps the design's two anti-goals? For question 5, say what a memo's key must hold so that the result is the same as without it.
6. Saves and views: what happens to a save from before trails, to a save of a map without a tile file, to the map view on a map without tiles; the new view fields.
7. The tests: which rule above has no test that would fail if the rule were broken; which test passes for the wrong reason (for example a scene that switches trails off).

## Report format

First line: PASS, PASS WITH FIXES or REVISE. Then numbered findings, most serious first, each with: severity (must-fix / should-fix / note), file and function (line if you can), what is wrong, a concrete input that shows it, the smallest fix. Last: what you could not open or did not check. In English.

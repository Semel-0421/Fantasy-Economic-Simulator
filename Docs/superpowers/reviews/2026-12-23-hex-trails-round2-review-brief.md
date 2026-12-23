# Review brief: hex trails, the fix round (second review)

For an outside reviewer who reads this repository on GitHub. The fix round is pinned to commit `6a7d8987`; the tree merged with the statistics package is `8d5c8593`. Branch `claude/hex-trails-build`.

## Your role

You are an adversarial code reviewer of a deterministic economy simulation engine written in Rust. Find faults; no praise, no summary of the change. If you cannot open a link, say which, and review what you could read. Do not guess the content of a file you did not open.

## Read

- The fix round as one diff (the review pull request): https://github.com/Semel-0421/Fantasy-Economic-Simulator/compare/review/hex-trails-round2-base...review/hex-trails-round2-head.diff
- The builder's report at the merged tree, sections "Review 1 (Gemini)", "For M3: redesign" and "Merged tree 2": https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8d5c85934f4a2a01274f3729808b4519c1e2edb3/.superpowers/sdd/hex-trails/build-report.md
- The first review's brief, for the rules of the project and of trails: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/claude/review-briefs/Docs/superpowers/reviews/2026-12-23-hex-trails-review-brief.md
- Source files changed by the round, as they are after it:
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-data/src/config/reader.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-data/src/config/tiers_and_terrain.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-data/src/tiles.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/agents/merchants/job_beyond.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/agents/merchants/job_search.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/commands/travel.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/views/trip_quote.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/world/routes.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/world/trails.rs
- Tests changed by the round:
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-data/tests/config_trail.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-data/tests/tiles.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/agents/merchants/system/carriage_tests.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/agents/merchants/system/trail_search_tests.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/src/world/trails/tests.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/tests/known_quotes.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/tests/metals_flows.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/tests/trails_back_way.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/tests/trails_routes.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/tests/trip_quote.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/6a7d89874ee03585b93cdaa2e6a082732462833d/engine/fes-sim/tests/wait_on_road.rs
- Four tests repaired after the merge with the statistics package (read them at the merged tree):
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8d5c85934f4a2a01274f3729808b4519c1e2edb3/engine/fes-sim/src/agents/merchants/flow_job/aggregate_tests.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8d5c85934f4a2a01274f3729808b4519c1e2edb3/engine/fes-sim/src/stats/regional_tests.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8d5c85934f4a2a01274f3729808b4519c1e2edb3/engine/fes-sim/src/stats/save/refusal_tests.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/8d5c85934f4a2a01274f3729808b4519c1e2edb3/engine/fes-sim/tests/trails_back_way.rs

## Decided, do not argue with these

- Findings 1 and 2 of the first review (a node's capacity shared over more ways out; a request by road refused because the shortest way is a trail out of range) are NOT fixed now: the user checks them at the M3 join and designs that part anew. Do not report them again.
- The memo of the merchant search is kept although its saving on the large map is modest (19% fewer walks); timing is measured at M3.

## Check, each with a concrete input

1. Terrain values of trails (`compute_trails`, `push_trails`, `RouteTable::push`): are `terrain.trail.extra_turns` and `terrain.trail.cost_permille` now applied before the turn limit and the charge floor, once and only once, on both directions of a pair; is the rounding of the charge the same in the search and in the table; can a value inside the new config bounds (cost 1..100000 permille, danger 0..10000, extra turns 0..52) still overflow, divide by zero, break the floor or the limit, for a trail or for a data route (`saturating_add`, charges stopped at the largest i32: is anything silently wrong there)?
2. The memo `Onward` in the merchant search: the claim is that `beyond_with(at, from, hops)` depends only on the place, the hops left and the neighbour it came from, and that keeping the best value, its neighbour and the best by any other neighbour gives bit-equal results. Find an input where the memoized result differs from the plain walk: two ways out to the SAME neighbour (a road and a trail between one pair), a tie between two neighbours, a way back that is the only way, `may_go` depending on the route and not only on the neighbour, a value that depends on the route of arrival (the tariff rule: tolls apply by the route of arrival), hops 2 against hops 3 sharing an entry, a memo that outlives its good or its group.
3. The new refusals: config terrain bounds, `wrap=1` under 3 columns, BOM, repeated header key, the quote with insurance on a trail. Name a shipped or plausible file they wrongly refuse, and a bad one they still accept.
4. `trade_license_needed` with the route table: every caller; a pair joined by BOTH a road and a trail; cargo that goes by road between two nations that also share a trail (must still need the licence by road).
5. The four repaired tests: for each, does the repaired scene still prove what the test's name says, or was the assertion weakened? In particular the two statistics tests that now set an issuer or take facility 0 by hand.
6. Tests of the round: one that would still pass with its fix removed; a fix with no test (the report names `saturating_add` on data routes as untested).

## Report

First line: PASS, PASS WITH FIXES or REVISE. Numbered findings, most serious first: severity (must-fix / should-fix / note), file and function with line, what is wrong, the concrete input, the smallest fix. Last: what you could not open or did not check. English.

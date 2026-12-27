# Tile map, stage 3: two rules without the new tables

Rules: `Docs/superpowers/specs/2026-12-25-capacity-share-design.md`; tile map design 7.9 and "Out of reach" in section 9. Report: `.superpowers/sdd/m3-map/s3c-report.md`.

## Task 1: a place's carrying capacity is shared by want

- `engine/fes-sim/src/agents/merchants/flow_job.rs`: one pass over the goods and ways of a place keeps every pair worth carrying (`Outlet`) and sums the wants of each way; the part of each way comes from `flow_job/shares.rs` (`share_by_want`); the move then goes over the kept pairs in the same order as today.
- Checks: `tests/flow_capacity.rs`, on a small hand-made place: the parts stay within the capacity; ways without a want change nothing; equal wants give equal parts; wants that fit are not cut; uneven wants are cut in proportion; no want between continents while that flow is off; coins and goods conserved, two runs equal.

## Task 2: a market more than 8 weeks away is no market

- `engine/fes-sim/src/agents/production/lines.rs`: one search for the nearest market in reach serves inputs and outputs; both free hauls go.
- `engine/fes-sim/src/agents/demand_forecast.rs`: the cells a maker feeds from come from the same lines.
- Checks: a village 9 weeks from its city neither buys nor sells there; a good that nobody trades in reach has no market (cell -1); within 8 weeks the own nearest market costs no haulage and a sale pays the road; the forecast plans nothing for a city out of reach.

After each task: fmt, clippy, the tests touched and their neighbours, commit, push.

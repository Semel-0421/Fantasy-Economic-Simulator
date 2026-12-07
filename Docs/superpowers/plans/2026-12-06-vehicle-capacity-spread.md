# Vehicle capacity spread 1:3:10

2026-12-06 · `rust-port` · base `5557bad`

## Goal

Widen the gap in what each vehicle class carries and keep the per-unit charge inside the historical range. The ratio becomes pack : cart : wagon = 1 : 3 : 10, with the pack fixed at 0.5. Cost rises with it, so that per pack the cart charges 0.78 per unit and the wagon 0.60. Danger, premium and cash_times keep their values. This follows the user's decision of 2026-12-06, which chose the recommended option in `.superpowers/sdd/2026-12-06-vehicle-research/report.md` over the earlier 1:8:30 plan.

| Class | Capacity now | Capacity new | Cost now | Cost new | Per-unit charge now | Per-unit charge new |
|---|---:|---:|---:|---:|---:|---:|
| Pack (0) | 0.5 | 0.5 | 0.6 | 0.6 | 1.2 | 1.2 |
| Cart (1) | 1.0 | 1.5 | 1.0 | 1.4 | 1.0 | 0.93 |
| Wagon (2) | 3.0 | 5.0 | 1.8 | 3.6 | 0.6 | 0.72 |

The per-unit charge is cost ÷ capacity (DEC-139). It is computed from these values at build time, so no code change is needed for it. Cost also scales the base fee and upkeep, so carts and wagons cost more per trip while staying cheaper per unit.

## Before starting

- Wait for the fleet-decline investigation (`.superpowers/sdd/2026-12-06-fleet-decline/findings.md`). If it finds that carts and wagons vanish for a reason a capacity change cannot fix (for example an upgrade that never fires), report that to the user before Task 2.
- Baseline numbers: `.superpowers/sdd/2026-12-06-seed-sweep/` (20 seeds × 10 years at `5557bad`).

## Task 1: change the data and find what depends on it

- `data/fullscale/config.csv` and `data/free/config.csv`: `merchants.vehicle1.capacity_permille` 1000 → 1500, `merchants.vehicle2.capacity_permille` 3000 → 5000, `merchants.vehicle1.cost_permille` 1000 → 1400 and `merchants.vehicle2.cost_permille` 1800 → 3600.
- Find every reader of `merchant_vehicle_capacity` / `statics.vehicle_capacity` (aggregate pool, trip loading, requests, player vehicles, scenarios, web UI labels). List any place that assumes a cart carries 1, or caps a load in a way the new sizes would break (integer overflow in Fx/i64 raws included). Fix only real breakage; no tuning.
- Check that the permille reader accepts values above 1000.
- Tests: `cargo test` in `engine/` (release if debug stalls), `cargo fmt --check`, `cargo clippy --all-targets`. Golden checks will change; do not re-record yet.
- Commit: "Data: vehicles carry 1:3:10 at 0.6/1.4/3.6 cost".

## Task 2: measure

Rerun the 20-seed sweep with the same seeds and probe as the baseline, plus `economy_health` (seeds 1-3) and the web bench. Report, against the baseline:

- the merchant count by class at years 1, 3, 5 and 10, and the capacity in total (count × capacity)
- the delivered share of requests that ended
- the year-3 price gaps (the economy_health measure and the sweep's adapted measure)
- bankruptcy, carts made, bread, clothes and hand tools traded
- invariants (stock, price and reserves) and turn time (average and worst; ceiling 900 ms, DEC-110 gates)

Stop and report without tuning if any invariant breaks, if any economy_health criterion that passed now fails, or if the bench worst turn goes over 900 ms.

## Task 3: record and document

Only after the user accepts the Task 2 numbers:

- Re-record the fixtures once and update the pinned hashes (web bench expectedHash11, preview_fullscale, web goldens, capture score). Update scenario warm-ups if a scenario test breaks.
- Add a decision to `Docs/GDD/03_Decisions.md`, an entry to `CHANGELOG.md`, and update `SYS_MERCHANTS.md`.
- Commit: "Bulk trade: vehicles carry 1:3:10".

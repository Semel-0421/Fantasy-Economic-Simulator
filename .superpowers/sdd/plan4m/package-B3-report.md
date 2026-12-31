# Plan 4m, package B3: treasure, added veins, transmutation works

Branch `claude/plan4b-b3-b4c645`, cut from `claude/plan4b-impl` at `42af9b35`. Not pushed. Built on a draft of Task 4 by
Codex, taken over by Claude on 2026-12-20.

| Task | Commit |
|---|---|
| 4, treasure | `6b6fe720` |
| 2, added veins | `502cf466` |
| 5, transmutation works | `37edca83` |

## Task 4

**Kept from the draft:** the two saved sections (`economy.treasure`, `economy.metal_flows`, version 1 each), the system and
its order, the smith's content cut, the mint's bids on pieces, the purchases of nobles and nations, the loss hooks, the data.

**Changed:**
- `withdraw_own_lots` leaves a household's own lots of treasure goods on the shelf and does not count them as supply
  (the lead's rule from W2, W3, W6). Every other good is as before. This also closed the Y5 gap of 18,600: the missing
  metal was the households' own offers, taken back as eaten. Y5 is not loosened.
- The house of a village buys and sells on the market of its ancestor City. **Own choice.**
- A holder short of coins offers only for what its unsold treasure lots do not cover yet. **Own choice:** without it the
  same shortfall would be offered again every week.
- Split into smaller functions for the Clippy limits.

**Tests:** `metals_treasure`, `metals_pieces`, `metals_smith`, `metals_flows`, and cases in `metals_math` and `money_long`.
`metals_lots::sovereign_lots_are_saved_and_loaded` takes the households' lot off the shelf in its set-up; they offer raw
metal in that cell now and their older lot was served first.

## Task 2

The 14 sites of the full-scale map and the 3 of the free map approved as U4m-2. `data/tools/tag-fullscale.mjs` lists the
added sites, so running it again keeps them; its output equals the committed file byte for byte.

Units dug, `data/free`, seed 1, 5 years (Task 4 tree without and with the sites):

| metal | continent | year 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|---|
| solith before | 0 | 1763 | 1390 | 1561 | 1571 | 1316 |
| solith after | 0 | 2053 | 978 | 1180 | 1117 | 1228 |
| solith before | 1 | 0 | 0 | 0 | 0 | 0 |
| solith after | 1 | 2642 | 1345 | 1390 | 1393 | 1390 |
| argen before | 0 | 0 | 0 | 0 | 0 | 0 |
| argen after | 0 | 2511 | 929 | 1130 | 1063 | 1068 |
| argen before | 1 | 2139 | 1944 | 1889 | 2037 | 2010 |
| argen after | 1 | 1945 | 1041 | 1179 | 1122 | 1165 |

- Each nation now digs both metals and spends about as much on metal as before (83,690 to 121,206 coins a year).
- The metal a continent lacked is cheaper: argen on continent 0 falls from 91 to 52 in year 4, solith on continent 1 from
  114 to 93. Coin supply stays at the path target in every year.
- Argen on continent 0 trades at 50 to 60 from year 2, under the pre-emption price of 64. **For B4's measurement.**
- Households buy almost no jewellery or plate after year 2, with or without the sites. **For B4's measurement.**

Tests rewritten because the free map changed: `catalogue::each_specialty_tag_on_its_villages` (was `..._on_one_village`),
`fullscale_tags::each_specialty_is_rare_and_regional` (up to 10 regions for the two coin metals, 2 for the rest),
`metals_rights`: `nation_without_a_site_has_no_quota`, `first_quota_is_what_the_mines_can_dig`,
`mine_digs_no_more_than_its_share`, `quota_is_clamped_when_capacity_fell_and_no_price_was_seen` (mines are grouped by nation,
since a metal now has mines in both); `metals_purchases`: `nation_without_mines_buys_on_its_capitals_market`,
`mints_purchase_is_no_second_demand_of_the_nations_mines`, `mine_digs_the_crowns_need_over_the_market_plan` (the nation's
argen mines are removed in set-up), `gain_is_booked_when_the_metal_is_struck` (they stand idle).

## Task 5

- `transmutation_works` (Tertiary, core only, no terrain) and `transmutation_e4` (40 alchemic reagent, 10 copper → 40 solith)
  in both data sets. No aid, as decided on 12-20.
- `check_exclusive_good` refuses only a Primary facility off the good's tag. `specialty_raws_are_exclusive` checks one Primary
  maker on the tag and the works as the only other maker of solith.
- Raw metal put out by a facility without a mining allowance is booked as `MetalFlows.made`. Pre-emption needed no change:
  it goes by good and nation, and a batch with inputs is paid in full or left with the works. Rule G5a does not reach it.
- A name in the 20 language files, a manifest entry and its README row. The reagent works has no icon file in the repository
  (only era-1 facilities have), so there is no placeholder image to copy; the manifest path is reserved like the others.
  **The names were not reviewed by native speakers.**

Weekly figures at base prices: inputs 3,320, upkeep 50.

| solith sold | income | result before wages |
|---|---|---|
| all pre-empted, 80 a unit | 3,200 | -170 |
| all at par, 100 a unit | 4,000 | +630 |

**Does an NPC build one?** A throw-away check, free map at era 4, seed 42, flat start, stopped after four full years: no.
The start puts one works on each continent; none was added, while the facility count rose from 237 to 248. The two made 534
units of solith in the first year and none after it. Why they stopped was not looked into (missing inputs or the loss at the
pre-emption price are the likely reasons). In this state alchemy gives almost no metal in era 4. **A question for the Planner.**

Seen to fail first: the six tests of `metals_alchemy` that are not long, `works_may_make_an_exclusive_good_off_its_tag`, and
the two rewritten `catalogue` tests.

## Gate on the final tree

- `cargo fmt --check` and Clippy: clean.
- Package filter, `fes-data`, and `household_reach`, `pricing*`, `fullscale_tags`, `living_start`, `input_reach`,
  `map_view_tags`: 619 tests, 604 passed, 15 failed: 8 `replay::` and 7 `fes-data` parity tests, red until M2. After it one
  helper in `metals_alchemy.rs` was rewritten for Clippy and that module run again.
- `coinage_mint::coins_are_conserved_and_saved`, left out of that run and run alone: passed, 167 s (limit 300 s).
- `coinage_policy::ten_years_...`, alone: stopped by the runner at its limit of 1,200 s. Run again from the test
  binary, without the runner and its limit: passed, 828 s.
- Web: lint and typecheck clean. 376 tests, 374 passed. `hex.test.ts` (2,080 ms, budget 1,200) and `hex_gpu.test.ts`
  (233 ms, budget 200) fail on their time budgets, and the test runner reported a worker timeout; this package changes no
  code they run.
- Load: all times above, also those of the base, were taken while four `pwsh` processes of the Codex app, started on 12-20
  between 18:13 and 18:24, each used about three cores. They were not stopped.

The times swing by more than the trees differ, so they show no slowdown from this package, and do not rule out a small one.
The limit of 1,200 s is too close for this PC under load: **the lead decides** (`nextest.toml` limits are unchanged).

| `coinage_policy::ten_years_...`, alone | wall time |
|---|---|
| base `42af9b35` | 1,091 s |
| Task 4 tree | 1,137 s |
| final tree | over 1,200 s; 828 s when run again |

## Fixtures re-recorded

| Files | Reason |
|---|---|
| `build/systems.json` | Task 4: one new system |
| `start.save`, `turn0.json` of Default_Seed1_ThirtyYears, Default_Seed2, Default_Seed3, NoBills | Task 4: two new sections and changed data; Task 2: new mines |
| `start.save` of the same four runs | Task 5: the data hash |

`fixtures/data/` and every `turns.json` are unchanged, as M2 records them. `web/tests/fixtures/` was put back after each run.

## Not run

Full regression, the long gate (30 years; the 10-year alchemy and treasure tests; the 5-year treasure test), bench.
`metals_report` was run for one seed and five years only, on the free map.

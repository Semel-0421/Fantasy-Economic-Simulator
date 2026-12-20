# Fix options: town grade mismatch and the missing cooperage

Base `0b94ba5`, free data, today's settings, 5 years, seeds 1–3, release. Each prototype was a temporary edit, measured with the `request_flow` study (and a supply probe for barrels), then reverted; nothing committed. Shares below are pooled over the three seeds (delivered ÷ offered).

## 1. Town grade mismatch

Cause: a town posts for the lowest grade its market carries (`requests/town.rs`, `is_necessity_cell`). Every market carries Low, but salt, charcoal, clothes, shoes, pottery and produce are made only as Mid, so those requests can never be filled.

| Option | What changes | Measured / expected | Cost and risk |
|---|---|---|---|
| **G. Post for the lowest grade that is made** (prototyped) | A town's necessity cell is the lowest carried grade at or above the lowest grade any loaded recipe outputs for that good (static, from data). Goods with a Low maker (pickles, cheese, ale) keep Low. | Town delivered units 1,816 → 6,208 a seed (×3.4), share 14.7% → 22.3%; town units offered 12.4k → 27.8k. Facility delivered −4% (merchants spend lots on towns). Bankruptcies 0%, price-gap pass 69.5 → 69.3% (noise). | Small rule change in one function. All run fixtures re-record (towns post in flat runs too). More escrow drawn from noble purses (offered units ×2.25): their finances are not measured yet. |
| B. Merchants deliver any grade ≥ `min_grade` | Sourcing searches higher grades; posters accept them. | Not prototyped. Upper bound about 20% of NoSource (higher grade stocked in reach and in time). | Needs rules for where a higher grade goes (town market cell, facility input store), at what reward, and the cost basis. Touches merchants, settle, input store. Larger. |
| C. Recipes also output Low | Data: e.g. salt works make some Low. | Not prototyped. | Changes household supply, prices and income across the economy; balance work. Data change re-records everything. |
| D. Skip unmade grades, post nothing instead | Towns stop posting requests nobody can fill. | Removes noise and frees escrow; no extra deliveries. | Subsumed by G. |

**Recommendation: G.** Largest gain, smallest change, deterministic and data-driven. Before adopting, check noble purses (escrow now drawn for Mid requests) over 5–30 years. B can follow later for facilities if wanted.

## 2. Missing cooperage (barrels)

Cause: in the start solver (`agents/start/demand.rs`) aid demand is added per region as `run * qty / RUN`; one barrel a week per brewery, pickler and fish salter truncates to 0 in every region, so barrels have no demand and `keep_makers` (one maker per demanded good and continent) adds none.

| Option | What changes | Measured / expected | Cost and risk |
|---|---|---|---|
| **K1. Keep a maker for goods placed facilities use** (prototyped) | `keep_makers` also adds one maker per continent for a good that a placed facility takes as an input or aid, when that good has no demand. | In free data this adds exactly one cooperage per continent (barrels is the only such good, all seeds). Barrels stock 60–140 Mid a continent; ale stock up (e.g. 592 → 677 Mid), pickles and salt fish up in most seeds. Request study: facility delivered +0.4%, town +4% (noise), price-gap pass 69.5 → 71.2%, bankruptcies 0%. | A few lines in the start solver. Living start only: flat-start runs are unaffected; living-start fixtures (`Default_Seed1_Living` turns, `fullscale/turns.json`, `tests/living_start.rs`) re-record. Barrels sit mostly unsold (a cooperage makes 12 a week for about 6 users): watch that cooperage's cash. |
| K2. Stop the truncation | Keep aid demand in milli-units, or round small aid demand up. | Not prototyped. | Shifts every region's demand slightly: many placements move; same fixture scope as K1 but a wider change of the start world. |
| K3. Data: more barrels per user | Raise the aid quantity. | Not prototyped. | Fixes the symptom only; changes recipes. |

**Recommendation: K1.** Targeted, fixes the zero-demand gap for any future good of this kind, limited fixture scope.

## Order

1. K1 first: small, living start only, independent.
2. G second: needs a noble-purse check and a full fixture re-record; its delivered-units gain is the largest lever found in this study.
3. Task 5 board numbers after both (the sweep showed board numbers move little until supply and grades are fixed).

Each is a rule change: under the project rules it needs a written plan (tests first, fixture re-record step named) before implementation.

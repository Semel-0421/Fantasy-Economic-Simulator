# Supply check (b) and request life (c), S0

Branch `claude/request-board` at `0b94ba5`, free data, today's settings, seeds 1–3, release. Temporary instrumentation only (an ignored test for supply; `eprintln!` lines in the board and merchant code for request life); all removed, tree clean, study figures identical to the S0 sweep. Raw: `diag_supply.out` (session scratch, not kept), `life1.err`–`life3.err`.

## b. Supply: why whole continents have no stock

Measured: producers per continent, titled market stock per grade (3-year average), households' weekly wish per grade.

1. **Towns ask for a grade nobody makes.** A town posts for "the lowest grade the market carries" (`requests/town.rs`, `is_necessity_cell`). Every market carries a Low cell, but salt, charcoal, clothes, shoes, pottery and produce come only as Mid from their recipes (`salt_works`, `charcoal_kiln`, `tailor`, `cobbler`, `potter`, `produce_farm`: output Mid only). Low stock is 0 on both continents in all seeds, while Mid stock is large (salt Mid ≈ 3,300–5,300 a continent). Households still wish a few Low units a week (3–7), so the cell stays short and the town keeps posting requests no one can fill.
2. **Regional raws live on one continent.** saffra, luneth, varn and solith are made only on continent 0; argen only on continent 1 (all seeds). Workshops that need them (spice house, perfumery, silk mill, dye works, goldsmith, silversmith) also stand on the other continent, and requests never cross continents (abroad is barred).
3. **Nobody makes barrels.** The cooperage (strategic, core only) was not spawned on any continent in any seed; brewery, fish salter and pickler post requests for barrels as an aid.
4. Pickles and cheese Low are made (pickler, dairy output Low), but by 1–2 facilities a continent: the stock sits far from most posters (the A2/B cases of the NoSource report).

## c. Request life: why requests are not taken early

Requests posted after the player's arrival and ended within 5 years (seeds 1–3 together):

| | Town | Facility |
|---|---|---|
| Requests | 6,017 | 5,547 |
| Filled | 9% | 14% |
| Partly filled | 0% | 14% |
| Nothing delivered | 91% | 72% |
| … weighed, refused every time | 78% of these | 40% |
| … profitable for some group, but never chosen | 19% | 59% |
| … never weighed by any group | 2% | 1% |
| … taken, not delivered / lost to free trade | <1% | <1% |

- **Towns: unfillable from the first week.** In their first two weeks, unfilled town requests were refused for NoSource 45% and NoProfit 36%; only 9% were a valid pick. Dominant refusal per request: NoSource 3,602, NoProfit 541. By good: pickles Low 1,280, cheese Low 897, produce Low 745, salt Low 530 requests. Low salt is 99% NoSource. So the "late" NoSource refusals are the same requests weighed week after week until they expire (median 7 weeks weighed), not requests that became late.
- **Facilities: merchant capacity.** 59% of unfilled facility requests were a profitable pick for some group (median 4 weighings by 2 groups), but each time the group chose another request; groups take one lot at a time and only 2.6–4.9 lots are taken a week per world. In their first two weeks: Pick 30%, NoSource 29%, Barred 25%.
- Facility goods refused every time: hand tools Mid 571 requests (Barred 49%, a valid pick 25%, NoSource 23%), saffra 214, argen 127, luneth 119, varn 87, barrels 87 (100% NoSource), solith 73.
- Requests no group ever saw: about 2% (towns) and 1% (facilities). Reach is not the main limit.

## What this means

- Most unfilled town requests come from a **grade mismatch**: towns post for Low, recipes make Mid. Fixing either side would remove most town NoSource: towns post for the lowest grade made or stocked, or merchants deliver any grade at or above `min_grade` (option a), or recipes make some Low.
- Facility shortfalls are **merchant capacity**, plus **inputs placed where they cannot be had** (regional raws on the other continent, no cooperage).
- Board numbers (reach, deadline, reward cap) touch neither cause; this matches the small sweep effects.

## Not done

No rule or data change. Not checked: why hand tools requests are Barred (abroad or deadline; the log did not split Barred) and why no cooperage spawns (spawn rules for strategic, core-only facilities).

## Follow-up: the two open checks (temporary instrumentation, removed)

### Hand tools requests barred: licences

- Barred after arrival (seeds 1–3): licence 12,371, abroad 7,251, deadline 0.
- Hand tools Mid: 9,489 refusals, **all for the licence**, on both continents, each by groups standing on the poster's continent.
- `hand_tools` is not a licensed good in `goods.csv`; a nation licenses it at a yearly policy review (`policy_system.rs`, `change_licensed_goods`, DEC-058 to DEC-060). The first refusals come at turn 53, 105 and 54 (seeds 1, 2, 3), right after a review.
- Only `license.merchant_share_permille` (default 200, not set in free data) of groups hold licences, so about 80% of groups may not take hand tools requests from then on.
- Other licence refusals: varn cloth 1,562, clothes, shoes, porridge (a few hundred each). Abroad refusals are mostly regional raws and their products (salt Mid, saffra, glassware, argen, luneth).

### No cooperage: aid demand rounds to zero in the start solver

- Each continent has 2 seat cities where a cooperage may stand (core-only facilities stand only at seats, DEC-104): eligibility is not the cause.
- The start demand solver (`agents/start/demand.rs`) reports **barrels demand 0** in every region and seed, while it places 2 breweries, 2 picklers and 2 fish salters, which each use 1 barrel a week as an aid.
- `add_inputs` adds `run * qty / RUN` per region with `RUN = 1000`: a region whose brewery runs below one full run (malt demand totals 34 a week against 30 a week per brewery, spread over regions) gets `run * 1 / 1000 = 0` barrels. With zero demand, `keep_makers` (one maker per demanded good and continent) does not add a cooperage either.
- Hand tools escape this because many facilities use them (demand 90–100 a week) and `toolsmith` rounds up.

### What this means

- Hand tools shortage is a policy effect (nations license the good), plus a low share of licensed merchants. Board numbers cannot change it.
- The missing cooperage is an integer truncation in start placement: small aid demand per region is dropped. A fix (sum before dividing, or round up small aid demand) would be a rule change in the start solver and changes every start fixture.

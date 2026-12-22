# seed-founding rework 1 (from the lead)

The opposite-side review (Antigravity, `agy-review.md` beside this file) BLOCKS commit 6fb3ba01. Read it whole, check each finding against the code (it may be wrong: say so with evidence), and fix what holds. Same branch, new commit(s), same rules as before (`D:/FES-work/briefs/test-place-order.md`: fmt, check and your own tests here; use `--lib` for unit tests; the rest is for the cloud).

Must fix:
1. Boom batch: villages that share a market are quoted on the same lots, and `apply_boom` founds without checking the group's cash again. A founding must never start with less than it needs: quote the batch as a whole (or reserve lots as you go), check cash before each founding, and when a farm of the batch cannot be founded the boom takes another place or type as the brief says. No panic in `buy_input` or `buy_seed` may be reachable in play.
2. `found_facility` must not trust `Founding.seed`: it checks the seed is obtainable and paid for before it changes anything, and founds nothing otherwise. Repair `stats/facility_basis` test (it passes `seed: 0` for a grain farm) and run it.
3. Cost of a quote: no scan of all facilities, no cloned facility columns, no `TakenColumns` for a read-only quote; skip quoting when the group has no cash. State the number of quotes on the new-year turn of `data/fullscale` after the change.
4. Decided by the lead (stage-1 rule "not founded if the seed is not obtainable"): a state farm project whose seed is gone at opening does not open seedless; it waits and tries again each week until the seed is on sale and the reserve can pay.
Other findings (4 and below): fix or answer each in the report.

Add property-style tests with the engine's own seeded RNG (no new dependency): coins and goods conserved over a founding; cost paid = quote; units bought = need or nothing is founded; two foundings on one market never buy the same lot.

Append to `report.md` a section `## Rework 1` (what changed per finding, tests with output, FOR THE CLOUD list), last line `END OF REPORT R1`.

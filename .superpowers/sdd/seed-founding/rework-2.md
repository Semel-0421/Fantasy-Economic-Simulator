# Seed founding rework 2 (from the lead)

The re-review (`agy2-review.md` beside this file) confirms the first findings fixed but BLOCKS again on two new ones. Read it whole, check each against the code, fix what holds. Same branch, new commit, same test rules (build lock, `--lib`, `-j 4`).

1. Blocker 1, and the lead's answer to your question 3: a finished state farm that waits for seed must NOT hold back the nation's other projects. `next_to_start` tells a project under construction from a finished one that waits. A waiting farm also must not wait forever: the lead decides it gives up at the next new year's planning (the project is dropped, the land and cap room it holds are released; the building cost already paid to households is not refunded, since the work was done). Record this in the spec line (EN and KO) and mark it as the lead's decision pending the user's word. Tests: another project of the nation starts while the farm waits; the farm opens when seed comes back; it is dropped at the new year and its room is free again.
2. Blocker 2: a repurpose must be all or nothing. Check before any transfer or change that the facility will be able to pay its seed quote after the transfer (negative legacy cash counted); if not, the project is not taken. No `debug_assert` reachable from a loaded save. Test with a facility whose cash is negative.
3. Finding 3: `<=` at both places, with a test at exact cash.
4. Finding 4: `buy_seed` and `seed_cost` use the facility's real level (or `buy_seed` stops being `pub` and asserts level 1 at the one place that guarantees it); `SeedTaken` counts own lots when a caller shares it between existing facilities, or its doc comment forbids that use and a debug check enforces it; quote only after the cheap checks in `SubsidySystem::site`; a boom never ends below `facilities_min` or with mixed types: if the retry cannot complete it, say what happens and test it.
5. The tests the review lists as passing without the change or missing: fix or add them.

Append `## Rework 2` to `report.md` (per finding, tests with nextest summary lines, FOR THE CLOUD). Commit first; last line `END OF REPORT R2`.

Read-only adversarial review. Use only file view and search tools: no shell commands, no file changes. You are the opposite side of the builder (Claude Opus): try to break it.

Change: `.superpowers/sdd/seed-founding/agy.diff` (commit 6fb3ba01 on 49ee4eed). Builder's claims: `report.md` beside it. The rule and scope: `D:/FES-work/briefs/seed-founding-brief.md` (copy: `brief.md` beside this file).

Look for, with file:line and a concrete play sequence:
1. Coins or goods made, lost or counted twice (purchase, haul, own lots, refused or partly filled purchase, cost basis, group and facility statements, tax books).
2. Quote and purchase that can differ: another founding, a boom batch or a reserve taking the same lots between them; panics or asserts in `buy_seed` when they do; callers that pass `seed: 0` for a seed type.
3. Paths that still found or convert a seed facility without seed; paths that now refuse a facility with no seed line, or whose behaviour changed for other types.
4. `TakenColumns` take and restore, and the row that does not exist yet: index errors, stale caches, columns restored in the wrong order, two jobs at once.
5. Determinism, save and load, i32/i64 overflow, division by zero, cost per week of quoting every type at every node on the large map (figure the number of quotes).
6. Tests that would pass without the change, and rules in the brief with no test. Name properties that should hold for all inputs (conservation; cost paid = quote; units bought = need or nothing).
Already decided: a state farm project whose seed is gone at opening will wait week by week until seed is on sale (to be built next); judge only what waiting needs.
BLOCK only for a defect that can happen in normal play. Print the verdict PASS or BLOCK first, then findings by severity. Last line: END OF REVIEW

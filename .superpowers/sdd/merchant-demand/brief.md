# Merchants see facility input demand (builder: Claude Opus, opposite side reviews)

Worktree: this one (branch `claude/merchant-facility-demand`, base `origin/claude/plan4a-impl` 49ee4eed). Rust engine in `engine/`. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first. Do not push. Commit by explicit path (`git commit -- <paths>`), never `git add -A`.

## The user's decision (2026-12-22)
"공장 및 생산시설 수요도 다 체크하게 고쳐": a merchant that weighs where to carry goods must count the input demand of every factory and production facility at the destination, not only households and wholesale dealers.

## What was found (seed-founding report, diagnosis only, partly unverified)
data/free seed 1, city `bor_n1_r1_c1`: no grain on the shelf for 156 weeks, Mid grain price climbs 13 -> 62 (base 10), mill, malthouse and porridge kitchen stop (`input_cost >= output_value`). The sibling city `bor_n1_r1_c2` holds 2,000+ Mid grain at price 3 over a direct paved road (2 turns, 3 a unit, fee 5). Facilities buy inputs only in their own node and its ancestors. Grain has no household class, so a merchant's value at c1 is only a wholesale dealer bid (`agents/merchants/job_beyond.rs::stop_value`); the facilities' `markets.input_bid` (`agents/production/job/survey.rs:366`, `merchants/job_bids.rs:35`) is not a buyer for the merchant.

## Work
1. Verify first, with a short probe test you delete afterwards: is there a wholesale bid for grain at c1, what does a merchant standing in c2 compute for grain at c1, and exactly why the trip is not taken. Write the answer in the report. If the cause is different from the above, say so and fix the real cause within the decision's meaning; if that needs a rule the user has not decided, stop with `BLOCKED` and the question.
2. Make the unmet input demand of facilities at a destination cell count as demand in the merchant's valuation, in every place the merchant weighs a destination (stop value, beyond, most-paid-nearby, flow/aggregate trade, requests if they apply), for all goods and all facility kinds (factories, farms and mines that need inputs, workshops, state and player facilities alike).
   - Quantity: only the units the facilities still lack this week (need less what their store and the cell already hold), never more.
   - Price: no higher than what those facilities can really pay: the price at which each facility's own run still passes its guard (`input_cost < output_value`) and its spendable cash; never the inflated shelf price of an empty cell by itself.
   - How the goods reach the facility must be the existing path (the merchant sells or consigns in the cell and the facility buys there in its weekly run, or an existing funded bid): no second purchase path, no new money, no goods made or lost. Find out which path exists and say it in the report.
   - The price signal of an empty cell must not keep rising because of bids that can never be paid; if you find that it does and it is part of the cause, report it; change it only if the fix above cannot work without it.
3. Determinism: no new random draw, no moved draw. Memo caches in `job_beyond.rs` must stay fresh (`assert_memo_fresh`): add the new inputs to the memo key.
4. Tests (mechanical, short): a two-city sample where one city has the good cheap and the other has only facility demand: the merchant carries it, the facility runs, coins and goods are conserved; a case where the facility cannot pay: no trip. Property-style tests with the engine's own seeded RNG (no new dependency): merchant value at a cell never exceeds what its buyers can pay; units carried for facility demand never exceed the lack. Show one test red without the change.
5. Then rerun your probe on data/free seed 1 for 60 weeks from turn 26 and report grain stock and price in c1 and whether the three facilities run.

## Where tests run
Read `D:/FES-work/briefs/test-place-order.md` and follow it: on this PC only `cargo fmt --all --check`, `cargo check`, and your own new or changed tests, under the build lock `D:/FES-work/build.lock` (take with `mkdir`, write your branch name into `owner`, remove when the command ends; wait if taken). Use `CARGO_TARGET_DIR=D:/FES-work/merchant-target`, `-j 4`, and `--lib` for unit tests (`--test integration` for an integration test) so the lock is held briefly. The PC has 16 GB and other workers build too. No benches, no 10 or 30-year runs.

## Report
`.superpowers/sdd/merchant-demand/report.md`: cause as verified, design, files, tests with output, the 60-week probe numbers, decisions you took on your own (each with why), `FOR THE CLOUD` (tests not run here and recorded values expected to change), what is not checked. Last line `END OF REPORT` or `BLOCKED`.

# Review brief: Plan 4c package C2 (emergency spending, debasement and reminting)

For an outside reviewer who reads this repository on GitHub. Everything below is pinned to commit `165f358a` of branch `claude/plan4c-c2`.

## Your role

You are an adversarial code reviewer of a deterministic economy simulation engine written in Rust. Find faults; do not praise, do not summarise the change. If you cannot open a link, say which, and review what you could read. Do not guess the content of a file you did not open.

## What to read

The change (two commits, as diffs):
- Task 2A, emergencies: https://github.com/Semel-0421/Fantasy-Economic-Simulator/commit/0e4dc83c909cb58491015feec11f7edd5db1b5a1.diff
- Task 3, debasement and reminting: https://github.com/Semel-0421/Fantasy-Economic-Simulator/commit/165f358a0f8021cb661322e5820cfc332059c990.diff
- Both together against the integration branch: https://github.com/Semel-0421/Fantasy-Economic-Simulator/compare/claude/plan4a-impl...165f358a0f8021cb661322e5820cfc332059c990.diff

The builder's report: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/.superpowers/sdd/plan4c/task-C2-report.md

The rules the code must follow:
- Design: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md
- Plan (Tasks 2A and 3): https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md
- State bonds amendment, which wins where the two differ: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/Docs/superpowers/specs/2026-12-22-state-bond-tax-anticipation-design.md

The main source files as they are after the change:
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/emergency.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/debasement.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/credibility.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/credibility_math.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/sovereign_sales.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/coinage.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/coinage_system.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/metal_purchases.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/fiscal.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/economy/markets/lots/sovereign.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/agents/credit_system.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/src/agents/money_ledger/households.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-data/src/config/credibility.rs

The tests:
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/tests/credibility_emergency.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/tests/credibility_debasement.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/tests/credibility_custody.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/tests/common/pressed.rs
- https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/165f358a0f8021cb661322e5820cfc332059c990/engine/fes-sim/tests/common/crisis.rs

## Rules of the project that matter here

- Coins are conserved: every coin that moves has a payer and a payee; only the mint creates coins and only by the rules of the design. Metal is conserved the same way.
- Deterministic integer math: no floating point in money, metal or rates; no result may depend on hash-map iteration order; integer overflow and division by zero must be impossible or handled for every value a save can hold.
- Debt service comes first; a nation behind on its debt is held; no default and no moratorium (state bonds amendment).
- Crown income and the mint's gain are not tax and must not raise the bond limit.
- Policy follows the monetarist line: money growth by rule, debasement only as the design's emergency path.
- New saved state has a version and a validator that refuses what the engine could not have written, and never refuses what it did write.
- Tests check mechanisms, not recorded numbers.

## What to check, with concrete inputs

1. Emergencies (Task 2A): when one starts and ends, the weekly bill, who pays whom, what happens when the wallet is short, the metal offered for it. Any path where coins or metal appear, vanish or are counted twice; any order-of-the-week fault (the bill before debt service, a bill in the week the emergency ends, two emergencies at once).
2. Debasement and reminting (Task 3): the decision rule (is the emergency really what makes a nation debase, D1a of the design), the fineness arithmetic and its rounding, the coins and metal before and after a remint, the effect on face value, on credibility and on holders of old coins. Any way to gain coins or metal by repeating the step, by a remint of 0 coins, or at the smallest and largest sizes.
3. Where the plan of 12-13 and the amendment of 12-22 differ: does the code follow the amendment in every such place (the builder's report lists them)? Name any it missed.
4. Overflow, division by zero, negative amounts, an empty nation, a nation with no mint or no metal, the first week of a game, a save loaded in the middle of an emergency.
5. Save and load: is every new field written, read, versioned and validated; can the validator refuse a state the engine writes?
6. Determinism: iteration order, ties.
7. Tests that cannot fail, and rules of the design that no test covers.
8. Departures from the plan the report does not name.

## Report format

First line: PASS, PASS WITH FIXES or REVISE.
Then numbered findings, most serious first. Each: severity (must-fix / should-fix / note), the file and the function or line, what is wrong, a concrete input that shows it, the smallest fix.
Then: what you could not open or did not check.
Write the report in English.

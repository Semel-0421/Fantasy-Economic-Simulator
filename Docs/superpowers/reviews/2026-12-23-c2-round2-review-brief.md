# Review brief: Plan 4c package C2, the fix round (second review)

For an outside reviewer who reads this repository on GitHub. Pinned to commit `279e0cc3` of branch `claude/plan4c-c2`.

## Your role

You are an adversarial code reviewer of a deterministic economy simulation engine written in Rust. Find faults; no praise, no summary of the change. If you cannot open a link, say which, and review what you could read. Do not guess the content of a file you did not open.

## Read

- The fix round as one diff (the review pull request): https://github.com/Semel-0421/Fantasy-Economic-Simulator/compare/review/c2-round2-base...review/c2-round2-head.diff
- The builder's report, from the heading "Review 1 (Gemini)" to the end (what each fix is, the table "Can the running engine write a state that breaks the rule?", the new rule on unsold bonds, the open points): https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/.superpowers/sdd/plan4c/task-C2-report.md
- The code as it is after the round:
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/debasement.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/emergency.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/credibility.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/credibility_math.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/coinage.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/coinage_system.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/metal_purchases.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/sovereign_sales.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/economy/fiscal.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-sim/src/agents/bond_desk.rs
  - https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/engine/fes-data/src/config/credibility.rs
  - The place where the state sells its bonds is the function `sell_for_state`; if it is in none of the files above, find it in the diff.
- The rules: https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md (D0, D1, D1a, R6, X3a) and https://raw.githubusercontent.com/Semel-0421/Fantasy-Economic-Simulator/279e0cc374a1638e5b3c0794d4ba10af9736061b/Docs/superpowers/specs/2026-12-22-state-bond-tax-anticipation-design.md (it wins where they differ).

## What was decided (do not argue with these, check that the code does them)

- A nation with room to borrow whose bonds find no buyer counts as unable to borrow further: a year with coins asked of the desk and not raised for lack of buyers stands in for the debt-ratio condition of D1 and D1a. A nation behind on its debt is not covered. In an emergency the other condition is only "metal worth less than the bill" (plus one deficit year); outside one, the deficit years and the deep deficit.
- With state bonds off, or with a pledge cap of 0 at the year's end, a deep deficit stands in for the debt ratio, in and out of an emergency.
- No load rule for a fineness under the configured minimum.

## Check, each with a concrete input

1. Every load rule added in this round (ledger fineness in 1..=standard, rows sum to the supply, `COIN_LIMIT` = 2^50 on supply, path and `remint_gain`, `year_end_target` and `unsold_bonds` not negative, config ranges): trace the WRITERS in the production code (world start, `mint`, `remint`, `plan_mint`, prehistory, any command, any test helper that ships) and name a state the running engine can write that the rule refuses. A false refusal is the most costly fault. Then the reverse: a state the rules accept that makes a later step overflow, divide by zero, or write a save the rules refuse.
2. `COIN_LIMIT`: is every sum that can now reach it safe in i64 (supply times 1000, `called + more`, the reserve, the wallet), and does anything silently stop or lose coins at the ceiling (a remint row "stays as it is": is the nation's fineness, the ledger and the supply still consistent afterwards; can a row be left for ever at an old fineness; is the gain booked without coins)?
3. `unsold_bonds`: where it is counted in `sell_for_state` (the four cases in the report), when `decide` reads and clears it, what a save in the middle of the year holds. Find a way it counts when buyers were not lacking (room 0, crunch, arrears, rounding, a nation that asked for 0), a way it fails to count when they were, a double count within a week (the emergency bill and the town sale), and whether the figure survives or wrongly survives the new year for a nation that is skipped by `decide` (in recoinage, behind on its debt, at minimum fineness).
4. `pay_bill` as one payout: are the four parts booked from what really moved, do they sum to what was paid, and is any coin paid by the wrong payer (the parts have different payers: excess, grant, bonds, wallet)? Give the amounts of a bill where a part is short.
5. `need()` now counting metal on offer: does it change purchases outside the week of a draw, or after an offer is partly sold?
6. `pay_emergency_bills` acting only with weeks left; the flag in the last week; a save and load in every phase of the last week.
7. The tests of the round: one that would still pass with its fix removed; a decided rule above with no test.

## Report

First line: PASS, PASS WITH FIXES or REVISE. Numbered findings, most serious first: severity (must-fix / should-fix / note), file and function with line, what is wrong, the concrete input, the smallest fix. Last: what you did not check. English.

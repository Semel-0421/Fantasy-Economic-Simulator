Read-only adversarial review. Use only file view and search tools: no shell commands, no file changes. You are the opposite side of the builder (Claude Opus): try to break it.

Change: `.superpowers/sdd/plan4c/agy.diff` (four commits on 49ee4eed, package C1 of Plan 4c: Tasks 0, 1, 1A, 2). Builder's claims: `c1-report.md` beside it. The rules: `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` and the plan `Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md` (Tasks 0 to 2 only; later tasks are not built yet and are no finding).

Look for, with file:line and a concrete play sequence:
1. Coins made, lost or counted twice: custody moves (`move_custody`, claims per group, the player's deposit), the set-off of a claim against a loan, write-offs, bond accrual with the fiscal spread. Full reserve must hold every week: custody = player deposit + claims, per nation.
2. Integer and fixed-point errors: overflow in i64/i128, division by zero (trust 0, no nation on a continent, empty custody, zero price index), rounding that can be farmed, negative values where none may be.
3. Order within a turn and a year: the week-51 snapshot against the new-year mint, `update_credibility` before minting, the trust used by exchange rates, anything read before it is written in the first year or right after loading a save.
4. Save and load: section versions (banks 7 only with a claim, coinage 4 only with a hoard), empty claim columns after loading an old save, the builder's own "not checked" case of a group added in Cleanup, validation that refuses a state the game itself can produce.
5. Departures from the plan listed in the report: for each, is the rule still the plan's rule. And the two questions the builder left for the user: say what the spec and plan already answer.
6. Tests that would pass without the change, and rules of Tasks 0 to 2 with no test. Name properties that should hold for all inputs.
BLOCK only for a defect that can happen in normal play. Print the verdict PASS or BLOCK first, then findings by severity. Last line: END OF REVIEW

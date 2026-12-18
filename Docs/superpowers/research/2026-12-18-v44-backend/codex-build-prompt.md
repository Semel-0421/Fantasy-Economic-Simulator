# Prompt for Codex: build V44 Plan A (trade core)

Branch to read from: `claude/v44-backend-review-plan`. Engine base: `origin/codex/v44-backend-plan` `ec92bf3` (engine source equals `c95b40f`).

---

You are the Builder. The rules are those on `rust-port` since `81b0bc6`; your base tree holds older copies, so read them with `git show origin/rust-port:AGENTS.md` and `git show origin/rust-port:Docs/superpowers/agent-rules.md`. Build Plan A task by task. The design is final: build it exactly as written.

## Read first

1. `Docs/superpowers/plans/2026-12-18-v44-trade-core.md` (rev 7.2). It is the spec you build. The user reads the `.ko.md` copy.
2. `Docs/superpowers/research/2026-12-18-v44-backend/review-plan.md` §3 and §8–§16. These sections give the reasons behind the plan. Read §14–§16 before Tasks 5 and 6.
3. The source files that each task names, before you change them.

## Fixed decisions (do not reopen)

- **D2:** a purchase can be cancelled for a full refund only in its own turn, which means its input window. Reselling it in that turn is the cancel. Later turns use the normal demand-based sale.
- **D8:** base `ec92bf3`, `data/free`, data hash `14694245040191592437`.
- **D11:** cancel is per receipt, whole receipt only.
- **D12** (Plan B, not here): no turning back while travelling.
- **U1:** this turn's still-cancellable purchases count as still on the shelf, until the window closes, for the player's sale room, dealer bids and consign room.
- **Escrow design:** an immediate purchase moves the goods now. It parks the player's coins and reserves the deposit part. The counterparty side is settled at window close by the existing settlement code.
- **No economic rule changes:** no price, fee, tax, demand or encounter rule changes.

If source and plan disagree, stop that task and report the exact lines. Do not choose a design yourself.

## Order and trees

- Group 1: Tasks 1 → 2 → 3 → 8 → 9 on a new branch from `ec92bf3`. Then stop for the group review.
- Group 2: after that review, make a separate integration branch from `e1ba6a8` (`opt3/integrate`, already holding opt2's `c0ec38c`), merge group 1 into it without changing either side's behaviour, run the prerequisite tests the plan names under Global Constraints (and any others `cargo test -p fes-sim -- --list` shows for cargo moves, cargo tax and the two bid passes; a filter that runs 0 tests is not a pass), then Tasks 4 → 5 → 6 → 7. Leave the optimisation branches as they are; do not substitute `7eb52f2` or any later commit.
- Task 5 tests end before any cancel. Its after-cancel cases belong to Task 6, on the same setups. Never commit a failing task, and never stand in a fake cancel command.

## Rules for every task

- Start from a failing test (rule 15) and make one commit per task. Stage by path: `git add -- <paths>`, then `git commit -- <paths>` (new files need the add first). End each message with the `Co-Authored-By` trailer that rule 11 gives for your model. Never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB or secrets (rule 10).
- Take every check from `81b0bc6:.github/workflows/engine.yml`, not from your base tree's workflow. After every task run the task's tests, `cargo test -p fes-sim`, `cargo check -p fes-wasm` (from `engine/`), the commit-batch check and `fes-golden check` as that workflow runs it, including `--run Default_Seed1_ThirtyYears --until 520`. Run the full section 4 gate (including `web/` and the rule 16 bench) once per task group, before asking for review.
- Re-record fixtures only in Task 2 (`agents.receipts`), Task 3 (`core.turn_opening`) and Task 4 (the lot codec's receipt tag). List every changed file and the reason. Any other fixture change is a defect.
- Keep the shelf view (U1) out of buying stock and out of every NPC query.
- Ownership: you own `engine/` (`fes-sim`, `fes-golden`, fixtures) and the Task 1 compile fix in `engine/fes-wasm/src/lib.rs` (new `Rejected` → existing `PreviewJs::Error(reason.text)`; the JS contract stays the same). Claude owns `web/`, the native client and any new JS/WASM API for this work; do not add or change those. If a change must cross that line, stop and name the files and owner in the report.
- Scenario mode keeps the queued path. `open_week`, `apply_now` and `CancelPurchase` are refused there with `ScenarioUnsupported`.
- Write a report for each task in `.superpowers/sdd/v44-trade-core/task-N-report.md`: model and effort, commit hash, commands run and their results, fixtures re-recorded, any accumulator found by the equivalence tests, deviations from the plan, and concerns.

## Gate

When a task group is done, stop and report to Claude: what was built, the commit range, the section 4 check output, golden results, open risks. Follow the `81b0bc6` rules, not any Copilot instructions in your tree. Claude, not the builder, runs the Antigravity CLI review (`agy -p ... --mode plan`) on the diff (agent-rules.md: "The gate that checks a commit is never run by the agent that built it."). Fix what that review confirms. Push nothing without the user's yes.

# V44 integration review follow-up

Codex (GPT-6) checked the two minor findings in the review of `d17c24ad` on PR #144. The review found no blocking defect.

## F1. Journey priority

Both RPCs already reject duplicates. The session sends both operations to `journey::planned`. Preview calls `views::journey_quote` directly. Departure calls it through `travel_by_plan` before queueing a command. That view constructs `Planner`. In `engine/fes-sim/src/commands/journey.rs:164–169` the planner requires every member of `Criterion::ALL` to be present in an array of length three. Only the six permutations can pass.

- `node movement-live.cjs` with the compiled Rust test bridge passed. The existing case at `Tools/v44/native/movement-live.cjs:32–36` refuses a repeated cost criterion in both operations, checks state and then makes a valid journey.
- A separate probe against the same binary exercised all 27 triples. All six valid orders produced previews. All 21 invalid orders, including three copies of cost, were refused on preview and departure (42 refusals). The game view and version remained unchanged. The error was `The order names each criterion once.`

No second validation path is needed.

## F2. Quantity translation

`Tools/v44/native/english.test.cjs` contained the same Korean and English pair twice. Removing the later occurrence leaves one expectation and preserves the production dictionary. The fixture check went from 105 rows with a repeated pair to 104 distinct rows. `node --check english.test.cjs`, `node english.test.cjs`, spelling and whitespace checks passed.

Only this report and one line in the test changed. Engine, data, web, native runtime, artwork and build inputs are unchanged. The integration checks and the known Chapter 3 limitation in task 1 still apply.

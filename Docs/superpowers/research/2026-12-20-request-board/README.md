# Request board: evidence and decisions (2026-12-20)

This folder holds the evidence that the plan `Docs/superpowers/plans/2026-12-20-town-grade-and-start-rounding.md` cites, and a record of the user's decisions. Answers to issue 11, S7. Each report has a Korean copy (`.ko.md`).

The study command for every row is the following, with `FES_STUDY_CONFIG=<row>` for a sweep row. It runs in `engine/`, free data, release build, 5 years, seeds 1–3.

```
FES_STUDY_YEARS=5 FES_STUDY_SEEDS=1,2,3 cargo test --release -p fes-sim --all-features --test integration request_flow:: -- --ignored --nocapture
```

Raw logs and temporary instrumentation stayed in the session scratch folder and were not kept. The per-seed rows of every run are in `study-rows.tsv`.

## Files

| File | What | Measured on |
|---|---|---|
| `sweep-report.md` | Old plan's Task 4 sweep, rows S0–S5 | `0b94ba5` |
| `nosource-report.md` | Why requests find no source (77,195 `NoSource` weighings) | `0b94ba5` |
| `supply-and-life-report.md` | Production by grade, request lifecycle, the hand-tools licence and the missing cooperage | `0b94ba5` |
| `fix-options.md` | Fix options G, K1 and K2, with prototype runs | `0b94ba5` plus uncommitted prototypes |
| `study-rows.tsv` | One study row per run and seed: S0–S5, `proto-G`, `proto-K` (K1), `proto-LR` (K2 largest remainder) | as above |

**Caveats**
- Table figures are **means per seed**, not pooled sums (issue 11, N9).
- The S1 row (`request.loaded_takes,1`) was measured before the fixes for S1 and S2 in `bc84db6`. At that point the loaded take ignored the cost of the rest of the cart, and its `NoSource` count included goods the group did not carry. Re-measure S1 before deciding on loaded takes.
- `proto-G` used the recipe output grade only, without the input cap. The plan ships the input-capped rule, so its Task 3 measures G again and must not reuse these numbers (N10).

**Base per-seed facility units delivered** (for the K2 seed-3 claim):

| Run | Seed 1 | Seed 2 | Seed 3 |
|---|---:|---:|---:|
| S0 (base) | 23,813 | 28,099 | 18,464 |
| K2 largest remainder | 20,961 | 27,073 | 13,686 |
| K1 | 24,279 | 28,975 | 17,436 |

## Decisions so far

Recorded by the builder session from the conversation with the user.

| When | Decision |
|---|---|
| Earlier | Old plan Tasks 1–3 shipped. The Task 4 sweep ran (S0–S5) and was reported. The user did not pick a Task 5 change and asked for a diagnosis of `NoSource` first. |
| 2026-12-20 | The user approved **G**: towns post requests for a grade facilities can make. |
| 2026-12-20 | The user asked for a plan for **G and K2**, which chooses K2 over K1. K1 stays the fallback in the plan. |
| 2026-12-20 | User decisions on the six open items of issue 11 (given in chat to the builder session): |
| | 1. `request.loaded_takes` stays 0 as a study switch. It is re-measured later, not shipped and not removed. |
| | 2. The old sweep (reach, deadline, town cap, combined) runs again on the G tree, as part of the final balancing. |
| | 3. G is built with the input cap only. No uncapped variant is measured. |
| | 4. K2 goes ahead. If it misses the Task 3 acceptance lines, K1 replaces it. |
| | 5. No delivered-share pass rule is added to `economy_health`. The share stays a printed line. |
| | 6. G/K2 waits for the lane B (B2) join and is based on it. Fixtures are recorded once. |
| | Balancing (any change of config numbers, the sweep included) comes last, after all implementation. |

All six open decisions of issue 11 are settled (above).

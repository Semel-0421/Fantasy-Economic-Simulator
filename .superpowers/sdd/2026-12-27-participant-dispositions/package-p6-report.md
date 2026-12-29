# Package P6: insurance and carriers (Tasks 12 and 13)

Both tasks are built on the work branch. Task 14 is not ordered and not started.

| Task | Rules | Commits | Report |
|---|---|---|---|
| 12 | U1-U3, MG3 | `d50be6c5`, repair `6ac59104` | `task-12-report.md` |
| 13 | T1, T2 | `3b35d03b` | `task-13-report.md` |

## For the review

- **Saves:** `agents.trade_books` got four columns in Task 12 and two in Task 13 and keeps version 1. A save made before `3b35d03b` does not load.
- **Placeholders for the balancing:** the markup (100, 50, 0 permille), the premium steps, the reserve of a guild.
- **Texts not yet changed:** the view of a carrier's record, the insurer in the client, `web/tests/fixtures/events.json`.
- **Worth a second look in Task 13:** a load under contract goes even where it gains nothing, as before; a role (`quote/role.rs`) is chosen by the least freight and a clean record.

## Checks

Each task's own and neighbouring tests, fmt and clippy, with the figures in its report. Task 13: 241 run, 241 passed.

**Never run on this package:** the whole suite, the full map, any long run. The first full run is the `engine` check on the review head. Likely red there: tests with a recorded premium, claim, freight or outside sale.

## Joining

`rust-port` (`f7ef2a9c`) holds Tasks 7 and 8 as moved commits. A trial merge, not kept, shows conflicts in nine files, all of them files of Tasks 7 and 8 or lists they share with later tasks. The merge with P3 had the same picture and was solved by naming the moved commits' origin as the base. This branch is not merged with that state; no order for it.

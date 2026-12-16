# Recursion and unbounded-loop audit · 2026-12-16

Read-only audit of the Rust engine (`engine/`, 538 files, 6,419 functions) on branch `claude/relaxed-gates-83gt3t`, commit 5bbb137. Nothing was built or run.

**Result: no production code can recurse without a limit or loop forever on the shipped data.** Two configuration values have no upper limit, one event path has no cap, and two test helpers rely on assumptions.

## Findings, most severe first

| # | Location | Kind | What ends it | Enforced in code? | Verdict |
|---|---|---|---|---|---|
| 1 | `fes-sim/src/agents/merchants/job_search.rs:489` `beyond`, `job_bids.rs:84` `most_paid_nearby` | direct recursion, route search | `hops - 1` per level; nodes can be revisited | Only `merchants.judge_hops >= 1` (`fes-data/src/config/merchant_judgement.rs:12`); no upper limit | Safe with shipped value 3. A large value overflows the stack; about 15 or more makes the work grow as degree^hops. Fix: cap the value in config validation |
| 2 | `fes-sim/src/agents/start/history/planning.rs:79` `select` | direct recursion, bounded search | candidate slice shrinks; depth ≤ limit + 1 | `start.history_events_max` has no upper limit (`living_start.rs:31`) | Safe with shipped value 4. A very large value on a map that cannot fill it gives exponential time. Fix: cap the value or the candidate count |
| 3 | `fes-sim/src/events.rs:109`, `:132` event dispatch | work queue | pending events capped by `MAX_CASCADE = 10_000` (error, not a hang); handlers added during delivery are not capped | Partly | Safe today: no production code calls `subscribe`. A handler that subscribes another of the same type on every call would never end. Fix: cap or snapshot the handler list |
| 4 | `fes-sim/src/agents/intermediation/hiring/lifecycle.rs:245` opening replay loop | retry loop | every retry removes the declined rows from the plan, so the plan strictly shrinks | Yes | Cannot loop forever. At most hires + roles + 1 replays, each with a full checkpoint restore, so it can be slow. A debug assertion that declined rows belong to the plan would protect it against later edits |
| 5 | `fes-sim/src/agents/credit_system.rs:172` `service_bonds` restart | restart loop | a default deletes all bonds of the issuer | Yes | Safe; about bonds² steps |
| 6 | Map hierarchy walks (`world/nodes.rs:116,142` and others) | parent-chain loops | each parent is one level higher, validated at map load (`nodes.rs:212`); never loaded from a save | Yes | Safe; depth ≤ 5 |
| 7 | Cargo list walks (`merchants/job.rs:442` and others) | linked-list loops | lists rebuilt each run, next index always smaller; never saved | Yes | Safe |
| 8 | Route following (`intermediation/carriage.rs:93`, `job_requests.rs:192`, `flow_requests.rs:226`) | loops | visited set or 16-hop cap | Yes | Safe |
| 9 | Test helpers: `fes-golden/tests/runner.rs:118` `copy_dir`, `stats/write_guard_tests.rs:111` `scan`, `tests/systems_banks.rs:617` | recursion and a loop | directory depth; the bank test assumes the land price keeps falling | Assumed | Test only. A symlink loop would recurse forever; the price loop never ends if the price has a floor above the target |

## Checked, nothing found

Hiring succession, relocation, contract signing (capped per nation), quotes and negotiation; groups (single level, no parent or shareholding chains); command preview and validate; module ordering (cycles detected at `module.rs:35`); CSV, config and dialog readers; the length decoder (`io.rs:145`, capped); the archive reader (`journal_archive.rs:165` errors when no progress is made); market, wholesale and settlement fill loops (each pass strictly reduces units, room or cash); save types (no self-referencing types). In `web/src`, one recursion in bridge and save code: `sim/schema.ts:50` `validate`, whose depth is set by the schema in code, not by save data.

## Method and limits

Scripts flagged every function body that calls its own name, and cycles in a name-resolved call graph; every hit and every `loop` (8) and `while` (149) in production code was read. The method can miss calls through trait objects (`Box<dyn System>`, `Module`, `Command`, event handlers), function pointers, macros and 115 unresolved names; iterator chains were not checked. Termination was checked, not timing. The worst cases assume the current `data/*/config.csv`.

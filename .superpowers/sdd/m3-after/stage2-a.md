# Order S2-A: stage 2 of the time-growth repair

Branch `claude/eager-planck-4wbhpn`. One section for each part, pushed one after another.

## Part 1. The probe goes into rust-port

`origin/rust-port` (`5564163b`) is merged into the branch (`a9ced47b`), no conflict.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |
| `cargo nextest run --workspace --all-features`, whole default set, once | 3,440 run, **3,440 passed**, 96 skipped, 966.7 s |

### Lines of `633a6e8d` compiled without the feature `probe`

Three statements, all in `Pipeline::run_clocked` (`engine/fes-sim/src/pipeline.rs`):

| Line | Before | Now |
|---|---|---|
| 148 | `crate::turn_opening::start_systems(ctx)?;` | `ctx.timed("turn/opening", crate::turn_opening::start_systems)?;` |
| 162 | `finish_turn(ctx)?;` | `ctx.timed("turn/end", finish_turn)?;` |
| 163 | `crate::probe::record_sizes(ctx);` | `ctx.timed("turn/record_sizes", \|ctx\| crate::probe::record_sizes(ctx));` |

Why none of them can change a result or a save:

- `SimContext::timed` (`probe.rs`) takes a timer, calls the function on the same context, stops the timer and returns what the function returned. The same functions run in the same order, and `?` still leaves the turn on the same error.
- Without the feature, `timer` and `stop` are empty `#[inline(always)]` functions on a unit value and `record_sizes` has an empty body. Nothing is written to the world, so nothing reaches a save.
- `run_clocked` serves only `step_clocked` and `step_timed` (profiling). An ordinary `step` goes through `Pipeline::advance`, which the commit does not touch.

Everything else in the commit is under `#[cfg(feature = "probe")]`, item by item:

| File | What is under the feature |
|---|---|
| `agents/cargo.rs` | `CargoTable::census` |
| `agents/intermediation/relocation/saved.rs` | its `census` |
| `agents/intermediation/tax.rs` | its `census` |
| `agents/receipts.rs` | its `census` |
| `economy/markets/lots.rs` | `census` of the lot book |
| `economy/markets/storage.rs` | `census` of the storage bills |
| `world/undo_list.rs` | `UndoList::capacity` |
| `simulation.rs` | `probe_census`, `probe_statistics_parts` |
| `stats/save.rs`, `stats/mod.rs` | `census`, `probe_section_parts` and their re-export |
| `probe.rs`, `probe/census.rs` | the module `census` |

These functions take `&self`; they read and count, and only the measuring program calls them.

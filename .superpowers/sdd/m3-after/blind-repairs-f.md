# Blind review repairs, order F: the plan of a cell without a maker

Branch `claude/blind-repairs-f` from `8bc822e5` (tip of `claude/blind-repairs-a`). Model: Opus, no subagents. Paths under `engine/fes-sim/src/`.

**Result.** The fault is true and repaired (`dc5125de`). In five years on the small set it touches no cell, from either start, and no week changes.

- **Repair.** `agents/demand_forecast.rs`: each quarter every cell goes back to the starting plan (`DemandForecast::START_PLAN`, full capacity) before the makers write theirs. A cell with a maker gets the same plan as before.
- **Which cells.** Those the forecast plans no maker for: the last one closed, is closing after its harvest, was changed to another type, or was bought by the player. The forecast never planned the player's facilities, and they do not follow the plan.
- **Old saves.** A cell stuck in a save is set right at the next forecast.
- **Test.** `agents::investment::plan_tests::a_cell_whose_only_maker_closed_is_wanted_again`. The only maker of a cell stands at the minimum plan and `wanted` refuses; the maker closes, the forecast runs, and `wanted` accepts. It failed at that last step before the repair. The market set-up of an existing test in `aid_tests.rs` became the helper `open_markets`, used by both.

## Five years, small set (turns 0 to 260)

| | Flat start | Living start |
|---|---|---|
| Forecasts run | 19 | 21 |
| Cells reset from another plan | 0 | 0 |
| Facilities closed at the last forecast | 0 | 1 |
| `turns.json` against `62ccdaa3` | byte-equal | byte-equal |

The effect therefore shows in the test only. It should appear in longer games, where more facilities close.

## Seen, not changed

`wanted` asks for the plan at the nearest market that trades the good, from the node upwards. A maker is planned at the market it sells to, which for a village without buyers of the good is the one above. The two differ for 72 of 295 facilities (flat start) and 84 of 417 (living start) at the last forecast. For a site like theirs, `investment.min_plan_permille` reads a cell those makers do not plan, so a low plan at their real market does not stop the investor. Asking the market a new facility would sell to would change results, so it needs an order.

## Checks

- `cargo fmt` and workspace clippy with `-D warnings`: clean.
- 276 tests of `fes-sim` (investment, forecast, orders, production, closing, seed): passed. The full suite was not ordered and not run.
- The counts come from a temporary print in a separate worktree; nothing of it is committed. No golden records, no bench, no 30-year run. No wasm leftover met.

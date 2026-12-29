# Task R6: Makers answer (RB6 to RB8, CG3)

## Please look at these first

1. **Only the wanting place's own market counts.** "Members that sell at that very market" is read as: the lot lies in the cell of the place's own market. A place without a market of its own gets nothing from output; carriers and flows still serve it.
2. **A maker's own order is no sale.** If the poster is the maker itself, its goods go into its store at their own cost and the coins come back once, as `Withdraw`. No goods record, no lien, no tax base. Without this it would book a sale to itself.
3. **A load that arrives fills an entry only for a member of the guild that received it**, and only where the place's coins are the maker's own. The plan's text (Q-k) names neither limit. The first follows RB6; the second is there because an escrow has one currency and an order has no exchange step.
4. **Nobody reads the publication yet.** `GuildBooks.published` is saved and tested; no view and no screen shows it. That is client work and not in the plan's file list.

## Built

- `requests/makers.rs`: `fill_from_output`, the first step of `RequestSystem`, before flights land and before the sweep, so an entry in its last week can still be filled. Order: the board's order, then the lower facility, then the lower fitting grade, then the older lot. It uses `RequestBoard::deliver_open`, so units a carrier has reserved stay the carrier's.
- The week's output (Q-i): `MarketStore::open_output` notes the next lot number at the start of `ProductionSystem`; the filling step closes it. It is an `Option` and not saved: outside these two steps there is no "output", so a loaded world equals a live one.
- The lift (Q-j): `lifted` and `plans_with_orders`, read by `run_production` in place of `facility_plans`. Several entries for one good add up; a maker of several goods on order runs for the one that asks most. The player's facilities never read a plan (RB7).
- Arrival (Q-k): `merchants/job_orders.rs`, called where a hired row unloads and where a carrier for a fee hands over to a shelf. Agencies and supply contracts are untouched.
- Books: the board counts (`requests/tally.rs`), `regional_guilds/books.rs` takes the counts over at `finish_turn`, and at the year's end `stats/office/region_orders.rs` makes one row for each region that has a guild. The counts are kept on the board because the merchants' job takes the board out of the world while it fills entries.
- Refused at load: counts under 0, rows not in order, more rows than groups, a count for a group that is no guild, a published region without a guild. `agents.regional_guilds` is version 1; `agents.requests` stays at version 6 and got the tally.

## Where the coins of an order stand

They move only from the entry's escrow to the maker (`Purchase`) or back to it (`Withdraw`), in one step. Nothing is held anywhere new, so no figure of the money supply changes.

## Decisions

- An entry that is withdrawn or that its payers can no longer pay counts as ended, not as run out. Run out means: the deadline came with units open. R8 reads this column.
- Units a rise in the reward gives up count as left open. So for each guild ordered = filled + left + still open.
- `settle::deliver_to_poster` was split into `room` and `hand_over`, and `deliver_lot` of the merchants into `store_room` and `receive_lot`, so that all ways of delivery share them. What they do for the old callers is the same.
- A better grade goes into a workshop's store under the cap of the slot it ordered for.

## Tests

New: `tests/makers_answer.rs` (11): seven of the plan's eight, and `a_better_grade_fills_and_stays_what_it_is`, `a_workshop_stores_a_better_grade_under_the_cap_of_its_slot`, `a_small_order_lifts_the_plan_by_its_part`, `counts_of_who_is_no_guild_cannot_be_loaded`. The plan's eighth, `a_makers_own_load_fills_the_entry_where_it_arrives`, is a unit test in `custody_transit_tests/order_tests.rs`, because the scene with a load on the road exists only there; beside it is one for a carrier that works for a fee. `requests/tally.rs` (1): bad counts at load.

Against stubs 8 of the first 9 were red; the ninth, `the_players_plant_keeps_its_own_plan`, only guards. The tests for the arrival, the workshop's store and the load checks were written after their code. So I broke eight rules in two runs, and each time exactly the tests for them failed: the player's exemption, the week of the lots, the maker's guild, the maker's own order, the guild at arrival; then the arrival by a carrier for a fee, the room of a workshop's store, and the check of the saved counts.

Older tests changed:

| Test | Reason |
|---|---|
| `carriage_tests`, `detailed_freight_tests` (one line of set-up each) | the new argument of `groups_of` |
| `employment_tests` | its scene is visible to the new test file |

## Checks

- The new tests and the files with changed tests: 103 run, 103 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the suites of step 4 of the plan, the whole suite, the client.

## Older tests that may turn red

Those that count shelf stock, sales or the reward paid in a sample world where a place has an order and a member produces: it is filled from output now. Those that pin what a facility makes in such a week: the plan is lifted. Those that list the save's sections.

## For the next task

R8 reads `GuildBooks.entries`: made, ended, run out. The columns are cleared at the year's end in `close_week`, after the publication; a rule that judges the year has to run before that.

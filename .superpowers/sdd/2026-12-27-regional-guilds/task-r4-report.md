# Task R4: One board for all (RB1, RB2)

## Please look at these first

1. **Merchants and flows take one week later than before.** An entry posted this week was open to them in the same week; now from the next one (the plan's week of waiting). Every world of merchants moves a little by this.
2. **Across the sea the player takes nothing, also within 4 turns.** That is today's rule, kept: bond and reward are coins of the poster's continent. The line then says `TooFar(turns)`, although the turns may be within the reach (test: 4 turns, `TooFar(4)`). "Go there and take it" holds. If you want a state of its own for this, it is one more case of `Take`.
3. **The client gets two lists.** Its present screen shows `requests` as takeable, so that list holds only lines with `Take::Now`. All others are in a new list `elsewhere`, with `guild` and `refusal` (the reason as text). No screen shows `elsewhere` yet; that is for Codex.

## Built

- `Request.guild`, set in `open_entry`: the craft guild of the good's trade in the region of the place, else the merchants there (`GuildIndex::receiver`), else -1. `open_entry` takes the services for this (four arguments); it still knows nothing of facilities and places.
- `RequestBoard::seen_from` (everything a place reads), `take_from` (`Take`), and `visible_from` with the week of waiting. Merchants still search only the short list within reach; the flows test the same week.
- `commands::requests`: `turns_away`, `take_here`, `read_entries` in place of `turns_to`. The command refuses with the reason of `Take`. An entry the player cannot have read yet is "Unknown request.".
- `views::requests`: own continent first, then deadline, then id. On the road the list stays and every line is `NoWay`.
- Key `board.sea_weeks` = 4 in both sets.
- The board's section goes from version 5 to 6. An older one reads -1 for the guild. A guild that is no group of the kind guild is refused at load.

## Where the coins of an order stand

As in R3: in the entry's escrow, counted by `escrow_by_node`. This task moves no coin.

## Decisions

- `NoWay` also covers a place farther than the 8 turns the road table holds.
- `take_from` has the turn as an argument and does not use it yet; R8 needs it for `MembersFirst`.
- `GuildIndex` is built once for each new entry, not each week.
- The web type and its fixture got the two fields by hand.

## Tests

New: `tests/one_board.rs` (12): the nine of the plan and `across_the_sea_nothing_is_taken_within_the_reach`, `a_save_whose_entry_names_no_guild_is_refused`, `nobody_takes_in_the_week_of_posting`. With stub rules at least ten failed. `one_and_eight_workers_take_the_same` holds without the rules too. The test of the week of posting and the two that need a place 7 turns away got a new scene afterwards; I did not run these against the stubs again.

Older tests changed, with the reason:

| Test | Reason |
|---|---|
| `requests_player::the_town_behind_the_player_offers_no_request` | removed: it expected an empty list on the road. What it held about the lot and the facilities is in `one_board::on_the_road_…` |
| `trails_consumers::the_request_board_sees_a_neighbour_over_a_trail` | without the trail the entry is now read, as `TooFar(4)` |
| `requests_merchants`, `requests_aggregate`, `flow_job/aggregate_tests` (3), `web_fixtures`, `requests_player` (scene) | the entry is posted a week earlier, so that it can be taken |
| `requests_post::visible_from_follows_road_reach`, `history_events`, `lookup_tests` | `visible_from` takes the turn |
| `disclosure_tests`, `escrow_tests`, `requests_reward`, `player_commands`, `method_change` | only the call of `open_entry` |
| client `delivery_tests` (2) | took the first facility with coins; after the 26 weeks of the start that one now has an entry of its own. The scene picks one without |

## Checks

- Engine, the new test file and the files with changed tests: 106 run, 106 passed.
- Client `delivery_tests`: 2 run, 2 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the suites of step 4 of the plan, `web_fixtures` (it rewrites the web files), the rest of the client.

## Older tests that may turn red

Those that count what merchants or flows bring to an order within a fixed number of weeks, or that lean on how the sample world moves in its first weeks: one week more is needed.

## For the next task

R5 adds the households as payers in `town.rs`; `open_entry` already takes several payers in order. `add_units` takes one.

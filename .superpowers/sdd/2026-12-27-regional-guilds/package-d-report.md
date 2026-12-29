# Package D: dues and types of craft guilds (Tasks R7 and R8)

| Part | Code | Report |
|---|---|---|
| R7: craft guilds live on dues and keep no hoard | `c8b1a0a1` | `task-r7-report.md` |
| R8: craft guilds are open or closed | `53f50c18` | `task-r8-report.md` |

Before it stands the repair of R6, `5797b7ba`, with its report at the end of `task-r6-report.md`.

## The year's order of steps

One place: `GuildBooks::close_year` in `regional_guilds/books.rs`, in the last week of the year, after that week is counted:

1. what a guild holds above its spending goes back, by the dues of a year ago
2. the dues of this year
3. closed guilds are judged by their orders
4. the publication
5. the clearing

## Where the coins stand

Only steps 1 and 2 move coins, each with one `transfer` between the cash of a guild and the cash of a workshop (or of the owner of a closed one). Nothing is on the way or in a buffer in between. The columns of the books are records that no figure of the money supply reads. R8 moves no coin.

## What the reviewer should look at twice

1. **Who gets coins back** (`give_back`, `dues_to`): a workshop that changed its trade, one that has closed, and what the division leaves over.
2. **What counts as a guild's spending** (`stats::is_financing`). A payment counted wrongly changes what goes back a year later.
3. **All ways to an order**: merchants (`visible_from`), flows (`flow_requests.rs`), the player (`take_here`). Makers and a maker's own load are members only, and unchanged. A way left out would let strangers in early.
4. **The style of a merchant guild is not that of a craft guild**: style 1 is "cartel" for one and "closed" for the other. All questions go through `craft_style`.
5. **What a save may hold**: `members_until` and `right_off` are new columns in sections whose versions are new in this plan (6 and 1). Saves made on this branch between R4 and R8 do not load.

## Decisions for the lead

- A closed guild may hold back grain and flour, since only the finished product carries the class of a necessity (R8, point 3).
- Members have three full weeks, others start in the fourth (R8, point 1).
- A guild's deposits are not "held" and stay with it (R7, point 4).
- Dues do not lower the company tax of the week (R7, point 5).

## Checks

Each task ran its new tests and the files with changed tests: R7 9, R8 95, fes-data 4. All passed in the last run. Client: `delivery_tests`, 2 passed, at R8. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` were clean at the end of both.

**Not run:** the suites named in step 4 of the tasks, the whole suite, `web_fixtures`, the rest of the client, any longer run of the two sets. What closed guilds do to prices and supply over years has not been measured.

## Older tests that may turn red there

- Tests over a new year that pin the cash of a guild or a workshop, or count `Fee` and `Transfer` records of that week: `regional_guilds`, `systems_finance_c`, `agents_society`.
- Tests that count what merchants or flows bring to an order within some weeks, or that lean on which workshop or order they find in a world that has run: `requests_post`, `requests_town`, `household_orders`, `supply_dispatch*`, `trails_consumers`, the client's stories.
- The client's story test `campaigns::foreign_trade` was red before, by the approved rule W3.

# Package C: one board (Tasks R3 to R6)

| Part | Code | Report |
|---|---|---|
| R3: every request pays more than the prices around it | `a4f6b2f7` | `task-r3-report.md` |
| R4: one board that everybody reads | `c0fd5b12` | `task-r4-report.md` |
| R5: households order with their own coins | `feb94ebc` | `task-r5-report.md` |
| The mark of the player's goods on a shelf | `b7524e7e` (move only), `82e41d91` | `mark-on-the-shelf-report.md` |
| R6: makers answer | `969cefa4` | `task-r6-report.md` |
| Repair of R5: a refund goes back to those who paid | `24354724` | end of `task-r5-report.md` |

Between these lies one commit that is not of this package: `0add4e54` "Repair of K1 and K2: a purse bids once, a state builds at home", with its report in the folder of the building race.

## What the reviewer should look at twice

1. **The escrow of an entry** (`requests/least.rs`, `purse.rs`, `settle.rs`). `escrow = reward x (open + reserved - on the road)`, and since R5 a part of it belongs to the households. Every way out goes through `Request::take_out`: topping up, units given up, delivery, forfeited bond, withdrawal, expiry. A coin lost or paid twice would be here.
2. **Units a carrier has reserved** when a maker fills the same entry (`requests/makers.rs`, `RequestBoard::deliver_open`), and the arrival of a maker's own load (`merchants/job_orders.rs`).
3. **What "output of the week" is** (`MarketStore::open_output`, `close_output`). It is not saved. A lot that is counted as output though it was bought or returned would let old stock fill orders.
4. **The mark "bought where it was on order"**: one bit in the byte of the owner's kind, in the cart and on the shelf. All ways a lot changes its owner or comes back are in the report of the mark.
5. **An order counts as spending of the year**, a refund as less spending. Income tax, migration and growth of the households read this figure.
6. **What a save may hold.** The board's section went from version 5 to 6, `agents.regional_guilds` is new at version 1. The checks at load are listed in each report.
7. **The plan of a facility is lifted by orders** (`plans_with_orders`), but never that of the player.

## Decisions for the lead

- A luxury on order pays no luxury tax (R5, point 2).
- Only the market of the wanting place itself counts for its makers; a place without a market gets nothing from output (R6, point 1).
- An arriving load fills an entry only for a member of the guild that received it, and only in the same currency (R6, point 3). The plan names neither limit.
- Across the sea the player takes nothing, also within the reach of 4 turns (R4, point 2).
- The year's books of a guild are saved but shown nowhere, and the client's new list `elsewhere` and the mark `barred` have no screen (R4, R6). The screens are Codex's.

## Checks

Each task ran its new tests and the files with changed tests: R3 81, R4 106, R5 62, the mark 15, R6 103, the repair of R5 together with that of K1 and K2 38. All passed in the last run of the task; the last two commits were checked together. Client: `delivery_tests`, 2 passed, at R3 and at R4. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` were clean at the end of every task.

**Not run:** the suites named in step 4 of the tasks, the whole suite, the two sets together over a longer time, `web_fixtures`, the rest of the client. The tests of an earlier task were not run again after a later one. GitHub's full check on the review head is the first run of all of them together.

## Older tests that may turn red there

- `requests_town`, `requests_post`, `supply_dispatch*`, and tests that load a hand-made board.
- Tests that count what merchants or flows bring within a fixed number of weeks: an entry is taken one week later than before.
- Tests that count all entries of the sample world or pin what households hold, save or buy: places order from their second week on.
- Tests that count shelf stock, sales or output of a member where a place has an order.
- Tests that list the sections of a save.
- The client's story test `campaigns::foreign_trade` was red before, by the approved rule W3.

## For Task R8

It reads `GuildBooks.entries` (made, ended, run out) and has to run before `close_week` clears them at the year's end.

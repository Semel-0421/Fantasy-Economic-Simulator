# Task R7: Dues, no hoard (CG5)

## Please look at these first

1. **One column more than the plan: `dues_to`**, by facility, the guild that took the dues. A workshop can take up another trade in the year (`change_use`), and then `member_of` names another guild than the one that holds its dues. Without the column the wrong guild would give back.
2. **The part of a workshop that has closed goes to its owner** (`closing::heir_of`), as all it held did at its closing. Its row stays in the table at level 0, and coins paid there would lie dead. The plan does not name this case.
3. **What counts as spending**: every coin a craft guild pays, except what is lent, saved or paid back (the financing lines of the cash tables) and the plain `Transfer` (a bond bought from another holder, and the coins given back here). In the code of today this leaves the lobby fee.
4. **What a guild has in deposits and bonds is not "held"**: only its cash goes back. So a guild with savings in a bank keeps them. The plan says "what the guild holds above `spent_year`" and "lending on bills is no spending"; I took "holds" as cash.
5. **Dues are not deducted from the company tax of the week.** The close runs after the weekly company tax. I changed nothing in the tax.

## The year's order of steps

One place: `GuildBooks::close_year` in `regional_guilds/books.rs`, called by `close_week` in the last week of the year, after the week's orders, sales and spending are counted:

1. `give_back`: cash above the year's spending, by the dues of a year ago
2. `collect_dues`: the dues of this year; they replace the old ones
3. the publication
4. the clearing: orders, sales and spending

R8's judgement of the year goes between 2 and 3. `pipeline.rs` needed no change: `close_public_books` calls `close_week` already.

## Where the coins stand

- Dues: in the member's cash until step 2, then in the guild's cash. One `transfer` of kind `Fee`; no coin is on the way or in a buffer.
- What goes back: in the guild's cash until step 1, then in the cash of the member, or of the owner of a closed one. One `transfer` of kind `Transfer`.
- `sales_year`, `spent_year`, `dues_year` are records, no balances. No figure of the money supply reads them, so nothing is counted twice.
- New dues come in after the giving back, so they are never part of it. What the division leaves over stays with the guild.

## Built

- `dues`, `returned` as in the plan; both reckon in `i128`.
- Columns of `GuildBooks`: `sales_year`, `dues_year`, `dues_to` by facility; `spent_year` by group. The section stays at version 1 (new in this plan). Refused at load: columns of unequal length, more rows than facilities, a negative figure, dues without a guild or a guild without dues, spending or dues at a group that is no craft guild.
- `sales_year` adds up the goods records of the week whose seller is the facility; a sale paid in another coin is turned into the coin of the facility's place.
- `stats::is_financing(kind)`, read from the table of the cash lines.
- The floor of a member is `post::spendable`, the one R3 uses.
- Key in both sets: `guild.dues_permille` = 2.

## Tests

New: `tests/guild_dues.rs` (9): the six of the plan, and `the_guild_that_took_the_dues_gives_back`, `what_a_guild_lends_or_saves_is_no_spending`, `unsound_dues_cannot_be_loaded`. All nine were red on stubs. With the first two steps exchanged and every payment counted as spending, six of the nine failed; the other three (the first year, the coins over the new year, the load) do not depend on either.

No older test was changed.

## Checks

- `guild_dues`: 9 run, 9 passed. `makers_answer`, which reads the same books, passed with it once (22 run, 22 passed) before a last small change to the rounding helper.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the suites of step 4 of the plan, the client (nothing it calls has changed).

## Older tests that may turn red

Those that run over a new year and pin the cash of a guild or a workshop, or count `Fee` and `Transfer` records of that week: `regional_guilds`, `systems_finance_c`, `agents_society`.

## For the next task

`close_year` holds the entries of the year until step 4.

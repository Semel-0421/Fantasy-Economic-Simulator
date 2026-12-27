# Era change plan: the lead's second look (2026-12-28)

Plan at `d5a277f8` on `claude/relaxed-rubin-2zlkts`, repaired after the first review (`plan-review.md` beside this file). Second pass by an Opus subagent against the code of `rust-port` at `292aa8c4` (paths under `engine/fes-sim/src/`). The lead read the repairs of B1 to B4 in the plan and checked F1, F2 and F4 in the code and the rules R13, R14, X3, X5 and S5 of the design. F3, F5, F6 and F7 are the second pass's reading. Nothing was built or run.

**Verdict: the four blockers are repaired, and 28 of the 29 points (R6 partly). Seven new points, F1 to F7, are repaired before the adversarial review; F1 and F2 would send an implementer the wrong way.**

## The lead's rulings

- **F1:** `neediest_land` lets a village at `state_land_max` through only for the tile of a closed farm whose plot is on the list; no level is added there. `land_level` is the development of the village's land (DEC-072: it raises primary output there) and no count of farms, so it does not fall when a farm closes or when a workshop that is no farm takes the plot.
- **F2:** X3 counts closings, as the design says. A place is open for a new mark only if, of the rows marked by this rule there, none is still leaving and none was closed within the last 52 weeks.
- **Departure (a), R14:** decision 37 stands. The last sentence of R14 speaks of the buyer's workshops in its own nation: there the royalty abroad ends and the right of the place counts. A workshop of the same owner in a third nation that has not finished the node keeps the use it bought and pays until the seller's right ends. The plan names the sentence.
- **Departure (b):** accepted; it is X2.
- **New rules 3 to 5** (a row rests at least two years; a node finished without a right gives at once; the state's target stays whole for the first aether mine alone): accepted as the technical form of X5, R13 and A2. For rule 4 the plan names which nodes can finish without a right.
- **S5 in the design:** the two added sentences follow the code (a workshop issues shares, a group does not) and change no rule. They stay, marked as they are, and are reported to the user.

# Second pass, as written by the subagent

## Verdict per point

| id | verdict | plan line | why |
|---|---|---|---|
| B1 | repaired | 840, 156; test 845 | `only` binds place search and type search together; `neediest_land` (`agents/state_projects.rs:381`), `some_type_fits` (370) and `site_on_land` (332) are the right three functions |
| B2 | repaired | 247-249, 460, 649; test 668 | `may_use` takes the type and only `is_mine` gets past a kept right; `is_mine` is primary and state-owned (`agents/state_projects.rs:46`), so a coin-metal mine of a private owner does not slip through |
| B3 | repaired | 868-877; tests 893-900 | `WhenFree` appended last keeps the saved places in `seasons/crops.rs:111`; a due farm with an empty field counts as harvested (`seasons/crops.rs:163`) and sows nothing |
| B4 | repaired | 861, 879; test 897 | one `close_if_free` with the tax window; same three steps as `agents/facilities/closing.rs:178-194` |
| R1 | repaired | 866; test 896 | closing comes right after marking, inside the `Taxer` run |
| R2 | repaired | 157, 867; test 894 | `due` stays on the row and is what X3 reads (for the count itself see F2) |
| R3 | repaired | 878; test 895 | `set_facility_title` covers a change of owner kind; `hand_over` alone runs only on a change of group (`stats/journal.rs:681-702`) |
| R4 | repaired | 303, 319; test 331 | `investment.rs` is in the list, with both places that look at standing workshops |
| R5 | repaired | 758, 765 | `take`, `put_back`, `convert_and_pay`, `pay_exactly` (`economy/settlement/exchange.rs:74-265`) need no `Services`; `Upkeep` holds `db` and `nodes` (file list: F4) |
| R6 | partly | 930; test 953 | `land_level` stays, but the village at the cap is skipped before the closed tile is ever looked at (F1) |
| R7 | repaired | 652; test 662 | givers are dropped at the end of a right and when a node ends without one |
| R8 | repaired | 588, 652; test 672 | `gift` goes round names and R9 |
| R9 | repaired | 655; test 674 | the royalty comes off `weekly_earnings` (`agents/asset_prices.rs:193`), which asking price and share price read; no share is issued by a researching group |
| R10 | repaired | 842; test 845 | order named; agrees with K2 of the building race (given up after 52 idle weeks) and K7 (`plan`) |
| R11 | repaired | 156, 841; test 845 | only this project asks `state_excess >= cost_of`; the others keep `spendable` (`agents/state_projects.rs:160`) |
| R12 | repaired | 742 | the test for review focus 3 stands |
| R13 | repaired | 36, 458 | journal excepted for Task 9; vintage and `used` as today |
| R14 | repaired | 22, 955 | the auction without a winner is out, `WorkedOutMine` before week 0 is in |
| R15 | repaired | 491, 767, 880, 988 | one `MethodShares` a week, cheap questions first, one pass a table, `abroad` pruned |
| R16 | repaired | 55-64, 87, 928 | the three waiting plans are named with their shared places; `world.works` 3, or 2 without the race, agrees with K-m there |
| T1 `RequestBoard.opted_in` | repaired | 999 | emptied by `leave_board` at closing; referred until then |
| T2 `BillRoom.secured` | repaired | 1008 | borrower; row waits |
| T3 `TermFunding` | repaired | 1009 | borrower; row waits with its loan |
| T4 `BillTable.holder` | repaired | 1010 | row waits |
| T5 `MoneyOrders.from` | repaired | 1011 | row waits |
| T6 carrying losses | repaired | 1033 | stays with the former group, which is part of the key |
| T7 `ReceiptBook` | repaired | 1034 | told apart by the receipt's turn against `opened` (reader: F6) |
| T8 `MiningRights` | repaired | 1005 | only a valid right holds the row; a lapsed one is dropped weekly (`drop_gone_mines`) |
| T9 `ShareCapital.records` | repaired | 1021 | five quarters are shorter than the two years of rest; the config refuses less than 2 (988) |

Count: 28 repaired, 1 partly, 0 not repaired, 0 repaired wrongly.

### The check by field (line 990)

It can be built: `referred`, `clear` and `dump` destructure without `..`, which needs them to stand where private fields are visible. Two gaps, see F5.

### The lead's rulings

- B3, a due farm sows nothing: carried out (871-876).
- Decision 31 is out: 144, 148, 697, 1113, 1157. No task or test asks for a second project at a time. The words "two houses" that remain (144, 595) are the limit on standing houses, not on projects.
- Decisions 36, 40, 42 stand as ruled (153, 157, 159); the founder pays the exchange (942, 959).

### The two departures

- **(a) Use bought abroad.** The review asked to drop it when the buyer's nation finishes the node. The plan drops it when every nation has, or when the group ends (767, 1159). This follows R14 of the design ("the use stays") and decision 37 (154). It is bounded by groups times nodes, so no table grows with the years. One sentence of R14 pulls the other way: "When the buyer's own nation finishes the node, the royalty abroad ends and the right of the place counts from that day." Read literally, no royalty abroad is left after that day, yet a workshop in a third nation would go on owing one. The lead should confirm decision 37's reading; the plan does not name the sentence.
- **(b) Due farm asked weekly.** The ruling said to wait like today's `AtYearEnd` farm, which is asked once a year. The plan asks a due one every week (873, 876). That is what X2 of the design asks for. No fault left: `can_close` refuses a standing crop (`agents/facilities/closing.rs:41-54`), and `close_facility` sets `NotDue` (140), so closed rows leave the weekly look.

## New faults

F1, F2 and F3 come from the repairs or are made firm by them. F4 to F7 are gaps in what the repairs lean on.

**F1. A village at the cap cannot renew a farm.** Plan 930, 953. Code `agents/state_projects.rs:389`: `neediest_land` skips every node with `land_level >= state_land_max` before a tile is looked at. Task 21 leaves `land_level` in place, so a village at the cap stays skipped and the last half of the test at 953 cannot pass as written. The same holds when somebody else takes the plot of a closed farm: the work goes, `land_level` stays, and that village has lost a farm for good. Way out: say in Task 21 that a node at the cap is let through only for a tile of a closed farm whose plot is on the list, in `neediest_land` and in the choice of the tile. Decide whether `land_level` falls when a workshop that is no farm takes the plot; it also feeds the yield (`agents/production/lines.rs:500`).

**F2. X3 counts marks, not closings.** Plan 867; design X3: at most one workshop closes at a place in 52 weeks. One is marked in week 0, is held by a loan and closes in week 30; the next is marked in week 52, is free and closes that week. That is two closings in 22 weeks. Way out: a place is open only if no row there has `due` or `closed` within 52 weeks and none is leaving still. `closed` exists already (855). Otherwise the lead accepts "one mark in 52 weeks" and the design says so.

**F3. A test in Task 10 needs later tasks.** Plan 511: `the_shares_are_built_once_a_week` counts looks, research and tax. Research comes in Tasks 13 to 15, the tax mark in Task 20. Task 10 cannot turn it green. Way out: looks only in Task 10; research joins the test in Task 15 and the tax in Task 20.

**F4. Missing files.** (i) `agents/production/mod.rs` builds the `Upkeep` literal (638-652). The royalty column of Task 14 and the payment abroad of Task 17 go through it, but it is in neither list (629, 749). (ii) `native_table!` takes one `since` block with one column (`agents/columns.rs:116`), and `FacilityTable` uses it (`agents/facilities.rs:25`). The plan writes two at 308, two more at 855 and one at 979, and `columns.rs` is in no file list. This one was there before the repairs. Way out: add both files; let the macro repeat the block (`$(since ...)*`) in Task 4.

**F5. The check by field has two holes.** Plan 990. (i) It opens only the section's own struct. `ContractTable.intermediation` (`agents/contracts.rs:40`) is one field with many maps inside; a new map there compiles unnoticed. (ii) A section listed in `NOT_BY_ROW` is not opened at all, so a row key added to it later passes `every_save_section_is_listed`. Way out: say that nested structs are opened the same way down to the maps, and that `NOT_BY_ROW` entries are opened by field too, or carry a reason a reviewer checks.
Two fields the full reading should settle on the way: `SecuredBill.lender` (`agents/credit/secured.rs:28`) and `TermDeposits.holder` (`agents/private_banks/term.rs:57`) are both `Account`. No live code was found that puts a workshop there, as with T4.

**F6. The receipt test names no function.** Plan 1034, 1046. The test asks for "the list of the new workshop", but no reader of `ReceiptBook` by workshop was found in the engine; `views/receipt.rs` looks up one receipt by its id. Way out: name the function that lists them, or make the test ask that the old receipt is unchanged after the row is used again.

**F7. The founder's money check.** Plan 942, 959. The exchange's fee comes on top of the price of the plot. The investor compares `cost > cash` before it chooses (`agents/investment.rs`, `better`). No line says that the cost for a former owner of another coin includes the fee, so a founder with exactly the price is chosen and then cannot pay whole. Way out: one sentence in Task 21, that `plot_for` returns the price with the fee.

Looked for and not found: a repaired rule that contradicts another task, a test that asserts the old behaviour, a table that is never pruned, a weekly scan that grows with closed rows, a farm that closes with a standing crop.

## New rules the plan makes

For the lead to confirm or put into the design:

1. The use abroad lasts until every nation has the node, and a workshop in a third nation goes on paying (154, 767). See departure (a).
2. A due farm is asked every week, a farm that is not due once a year (876).
3. A closed row is asked for references only after its rest, and `era.row_rest_years` under 2 is refused (988). X5 gives two years as a number; the plan makes it a floor.
4. A node finished without a right counts as "its right has ended", so gifts to other nations start at once (652).
5. The state keeps its target whole for the first aether mine alone (841).
6. S5 of the design was reworded by the plan's author, marked [Review 3]: a group issues no shares, so what it gets reaches its owners as a payout and not through a share price. It agrees with the code (`ShareIssuer`), but it is a change in an approved text.

## Korean copy

- Tasks 25 and 25, packages A to H in both, 1,159 lines each. The tests have the same names in the same order.
- "[Review 3]" 52 times, "[검토 3]" 52 times, on the same lines.
- Every marked line and every test line was compared by script for its numbers and code names. Differences: line 3 (each names the other file), 36, 652 and 1021. All are wording: 36 adds the code name `journal`, 652 writes "a tenth" as "10분의 1", 1021 writes "two years" as "2년".
- Read against the English: 36, 148, 157, 460, 652, 767, 842, 878, 942, 1009, 1021, 1159. No differing rule.
- The faults above stand in both copies alike.

## Not checked

Nothing was compiled, so "can be built" is a reading of signatures. The balancing numbers were not judged. The whole of the three waiting plans was not read, only the tasks the table at 55-64 names.

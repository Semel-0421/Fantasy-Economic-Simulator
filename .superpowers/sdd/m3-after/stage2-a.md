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

## Part 2: the shelf lots, joined by quarter of arrival

The user chose A on 2026-12-27. Built on `origin/rust-port` `eb70228b`, with `2ad0f906` merged before this report. The analysis that led to the choice follows below, unchanged.

**At the end of year 3 the large set holds 321,767 lots; it held 904,494. The estimate was 308,706.** One point of the rule does not hold in every case: see "For the lead", point 1.

### What was built

| Point | Where | What |
|---|---|---|
| A1–A3 | `lots/join.rs`, called in `pipeline.rs` at the end of each week (`finish:join_lots`) | The lots that arrived in the current quarter join per shelf by owner, intake price, currency and kind of cost, in the place of the first. Costs are summed exactly by `InventoryBasis::rejoined`. A reserved, pledged, custody, receipt or estate lot is passed over; others join past it |
| A4 | `LotBook::quarter_start`, section `economy.markets` version 15 | The book saves the first arrival number of the quarter. An older save starts with the next number, so none of its lots joins |
| A5 | `remote_sale.rs`, `sale_pass.rs`, `hire_pass.rs` | After each load the rest of the lot is offered again, before the next lot |
| A5 | `FacilityRetailQuotes::proceeds_before` (`agency/offer.rs`) | The home sale of a load is valued at the end of its lot: the rest of the lot sells before it. Before, it was valued at the front, so a large lot looked too good at home |
| B1 | `lots/trader_shelves.rs` (`kept_cells`), `MarketStore::has_title`, `MarketStore::hand_over` | The index of `lots.traders` also holds facilities. Both functions read only the owner's cells. Under `testing` the answer is compared with the walk of every lot |
| B2 | `quotes/hiring_tests.rs` | `answers_stay_apart` picks the pair by the room and the kept loads of the rows |

Docs: wholesaler design lines 17 and 23 (English and Korean), `SYS_MARKETS.md`, `02_Data_Formats.md`, the changelog.

### Tests

| Test | Failed before |
|---|---|
| `join::tests`, 14 tests: whole cost; place of the first; order between quarters; households first; other price, currency or kind of cost; reserved, pledged, custody, receipt, estate; restored part; equal sums for each shelf and owner over 600 deliveries; same bytes after a save; an older save | yes, all 14 with the join left out |
| `owned_lots::deliveries_left_apart_in_a_save_join_as_in_the_world_that_went_on` | yes |
| `sale_pass::the_rest_of_a_lot_is_offered_until_it_finds_no_sale` | yes, with one offer for each lot |
| `sale_pass::the_home_sale_of_a_load_waits_behind_the_rest_of_its_lot` | yes, with the value at the front |
| `hire_pass::the_rest_of_a_lot_takes_further_rows`, `every_unit_of_a_lot_belongs_to_one_compared_load` (gone since Part 2b) | yes, with one offer for each lot |
| `succession::the_trader_shelves_follow_every_change_of_the_lots`, with facilities | yes, with facilities left out of the index |
| `succession::a_handover_reaches_every_lot_of_the_facility_and_no_other` | no: the index gives the same result as the walk did |
| B2: `another_shelf_or_facility_looks_the_row_up_again`, `row_loads.clear()` left out and the comparisons of `testing` off | yes |

"Failed before" was seen by taking each piece out by hand.

| Check | Result |
|---|---|
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean, also after the last merge |
| `cargo nextest run --workspace --all-features`, once | 3,488 run, 3,481 passed, **7 failed**, 96 skipped |
| `facility_closing` after the repair of its scene | 22 run, 22 passed |
| After the last merge: `probe`, `remote_sale`, `markets::lots`, `owned_lots` | 98 run, 98 passed |
| Three ignored tests of `sale_pass` and `hire_pass` for any worker count | passed |

The 7 failures were one scene of `facility_closing`: it looked for a farm with a crop, unsold goods **and** a stock of inputs, and the changed world has none that also passes its other conditions. No farm test needs the inputs, so only the scene without a crop still asks for them. The full suite was not run a second time.

### Runs

**Small, 265 weeks under `testing`, flat and living:** coin gap 0 in every week, no self-check failed. Every 13 weeks the save was loaded, had the same hash and wrote the same bytes, year ends included. Lots at the end of year 5: 8,992 and 10,843.

**Large set, seed 1, three years:** one and four workers give the same hash at every year's end. A large save made by the older engine (year 3) loads.

| Lots at the year's end | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| all, before | 445,504 | 684,168 | 904,494 |
| all, now | 247,475 | 278,663 | **321,767** |
| estimate | – | 269,691 | 308,706 |
| of banks' facilities, before | 24,656 | 91,917 | 192,681 |
| of banks' facilities, now | 18,139 | 41,263 | 68,310 |
| entries made in the year, now | 589,696 | 561,520 | 552,075 |

The book still grows, by 31,188 lots in year 2 and 43,104 in year 3; before, by 238,664 and 220,326.

| Seconds in the year, one worker | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| whole year | 74.5 → 62.6 | 84.1 → 61.8 | 101.1 → **80.2** |
| `economy.pricing` | 10.0 → 7.6 | 10.4 → 7.1 | 12.0 → 8.1 |
| `agents.production` | 3.7 → 2.9 | 5.0 → 3.2 | 6.9 → 3.7 |
| `agents.merchants` | 14.1 → 11.9 | 12.9 → 11.3 | 14.7 → 12.6 |
| `agents.facility_remote_sale` | 8.2 → 5.5 | 8.6 → 5.2 | 12.3 → 10.3 |
| `begin:queue_facility_hires` | 9.8 → 9.9 | 11.6 → 7.5 | 14.0 → 13.3 |
| `agents.banks` | 0.33 → 0.23 | 0.90 → 0.41 | 1.35 → 0.59 |
| `finish:join_lots` (new) | 0.45 | 0.41 | 0.47 |

All rows of 0.05 s or more: `stage2-a-joined-seconds.csv`. The two worlds differ, so a row is no pure comparison of code. Remote sale and hiring gain little in year 3: a third of the lots is compared, but the part "sales other than own trips" costs as much as before (6.6 → 7.4 s and 7.5 → 8.7 s). Why: Part 2b.

### For the lead

1. **"A joined lot sells no less than its fragments" holds for fragments of at least a vehicle's load, not for smaller ones.** A load is compared as a whole. Ten small deliveries can each find a buyer where one full load does not, because a small load sells sooner at its destination. Counted once for each facility lot of the small world, with ten more deliveries to its shelf, sold apart and joined:

   | Units in each delivery | Sold apart | Sold joined | Cases where the joined lot sold less |
   |---|---:|---:|---:|
   | 10 | 1,200 | 13,448 | 15 |
   | 100 | 26,348 | 46,095 | 19 |
   | 1,000 | 46,095 | 46,095 | 0 |

   The same for hires: less in 8, 12 and 0 cases. In the large set the facilities sold **more** units away from home: 27,298 before and 32,820 now over the three years, in fewer sales (1,648 and 1,040). A guarantee for small fragments would need a second, smaller offer for every load that finds no sale, and most lots find none. I left it.
2. **The value at the end of the lot also changes lots that never joined**, when they are larger than a load. Without it the joined lot sold less in 10 cases even with deliveries of 1,000 units.
3. **Joining waits for the end of the week.** Inside a week, purchases, hires and bids name a lot by its arrival number. So a new delivery stands in its own place until its week ends.
4. A lot that is held until its quarter ends stays apart for good.
5. The hiring survey records one compared load for each vehicle load, where it recorded one for each fragment. (Changed in Part 2b: one for each row taken and one for the load that takes none.)
6. `BankruptTitles` (`merchants/bankrupt/titles.rs`) may no longer be needed now that `has_title` is indexed. I left it.

### Roundings that changed (accepted in A6)

- Spoilage: the largest remainder is given out among fewer lots.
- The exchange need of a foreign lot is rounded once for the joined lot.
- A partnership's assets: the lower of cost and price is taken for the joined lot.
- A partial sale rounds its share of the cost down once for the joined lot; the remainder stays with the units left. The total over all sales is equal.

### What is left

- The large set was run for three years only; nothing is measured after that.
- The review (Antigravity).

## Part 2b: after the review

Both findings are repaired in `a8d1938a`. The whole default suite on `c8394f9c`, before the repair: **3,505 run, 3,505 passed**, 96 skipped, 851.9 s.

### F1: a lot whose load takes no row is surveyed once

`Applied::apply` (`hire_pass.rs`) returns the rest of a lot only when its load took a row. A lot is surveyed at most once more than it takes rows, on the staged and on the surveyed path. The units of a load without a row are no longer needed, so `OtherLoad` is gone and `quotes/hiring.rs` is back to what it was, plus the units of the row's load.

**Your reading holds for loads of equal size.** With fewer units ahead a load sells sooner at home, with less rent and less spoilage. Its value at home rises and a trip's gain over it falls; the rows taken only grow. It does not hold strictly in two cases:

1. The last, smaller load of a lot can be worth a trip where a full load was not, because a small load sells sooner at its destination. This is point 1 of Part 2, which you accepted.
2. When the best other sale is larger than a vehicle's load (a wholesale of the whole lot), its value at home rises by more than that of the load, so a direct trip could overtake it. No such case was seen.

Counted on `c8394f9c` in the large set, turns 0 to 176:

| Year | Surveys of a rest after a load without a row | Rows taken by them | Units |
|---|---:|---:|---:|
| before year 1 (turns 0–19) | 7,062 | 0 | 0 |
| 1 | 1,318 | 8 | 143 |
| 2 | 858 | 0 | 0 |
| 3 | 659 | 1 | 20 |

All nine are the first case: the last, small load of a lot. Eight of the rows already worked for the group, so nothing was hired. One was a new hire of 20 units (turn 156); now a later lot takes that row with 37 units. One lot was surveyed up to 83 times.

### Why year 3 gained little

**F1 is not the reason.** The repeated surveys took 0.75, 0.44 and 0.51 s of the three years; they take 0.06, 0.07 and 0.08 s now.

The time goes into the sales through outside carriers (`outside_sales`, `quotes.rs:592`). For every destination and every room of a carrier it prices one load, and it keeps the price for the other lots of the shelf. Lots that lay apart often met a kept price. So joining them removes many cheap look-ups and fewer prices:

| Counted in the large set | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| loads asked, before the joining (`eb70228b`) | 9.9 M | 19.4 M | 40.5 M |
| loads asked, now | 8.0 M | 6.6 M | 28.9 M |
| loads **priced**, before the joining | 4.7 M | 6.2 M | 10.1 M |
| loads **priced**, now | 3.6 M | 3.2 M | **12.2 M** |
| seconds of other sales in both passes, now | 9.1 | 8.1 | 24.3 |

In year 3 the loads asked for each lot rise from 6 to 18 between two quarters (turns 117 and 130), while the number of lots stays the same. So more pairs of a destination and a carrier's room are open to the same lots. I did not follow why. To make these two passes faster, this is the place, not the number of lots.

### F2: the sale pass

`SalePass::apply` keeps the assert and now drops a rest that is not smaller, so the pass goes on to the next lot. I found no way to reach it: a sale returns true only after units left the lot (first row of "What the reviewer could not read"). So no test covers it.

### Clippy after the merge

`finish_turn` had 81 lines on `c8394f9c`, one over the limit: rust-port and this branch each added a step. Two neighbouring `if contracts` blocks are one now; the order of the steps is the same. I had not run clippy on the merge.

### Tests

| Test | Failed before |
|---|---|
| `hire_pass::a_lot_whose_load_takes_no_row_is_surveyed_once`: a lot of 10,000 units among all lots of the world; staged, surveyed with one and with four workers, one lot a chunk; the decisions are equal on all three | yes: 40 surveys instead of 1 |
| `sale_pass::the_home_sale_of_a_load_waits_behind_the_rest_of_its_lot`, now on `proceeds_before`: every rest of the lot, load by load, over 1, 5 and 13 weeks, equals the lots that lie apart, and the value rises as loads leave | yes, with the rest of the lot left out of the queue |

`every_unit_of_a_lot_belongs_to_one_compared_load` checked the old behaviour and is gone.

### Checks and runs on the repaired code

| Check | Result |
|---|---|
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean on `a8d1938a`; the later commits change only this report |
| `cargo nextest run --workspace --all-features`, whole default set, once, on the same code | **3,505 run, 3,505 passed**, 96 skipped, 970.1 s |
| Three ignored tests of `sale_pass` and `hire_pass` for any worker count | passed |
| Small runs, 265 weeks under `testing`, flat and living | coin gap 0 in every week, no self-check failed; every 13 weeks the save was loaded, had the same hash and wrote the same bytes |

**Large set, seed 1, three years.** One and four workers give the same hash at every year's end. The hashes differ from those of `c8394f9c`, because the recorded travel weeks are saved. `c8394f9c` and the repaired code ran one after the other with one worker. The builds print the counts of this section and change nothing else.

| | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| lots at the year's end, `c8394f9c` and now | 247,879 | 277,616 | 320,919 |
| of banks' facilities, both | 17,557 | 40,870 | 65,588 |
| seconds, remote sale | 6.9 → 7.5 | 7.4 → 7.4 | 17.9 → 17.3 |
| seconds, hiring | 11.7 → 10.0 | 11.2 → 8.8 | 18.2 → 15.7 |
| seconds, whole year | 71.8 → 76.5 | 76.9 → 80.9 | 102.3 → 100.2 |
| units sold away from home, both | 13,707 | 13,735 | 9,524 |
| sales, both | 574 | 1,086 | 214 |
| the same units before the joining (`eb70228b`) | 12,660 | 6,900 | 7,738 |
| new hires (units), `c8394f9c` | 10 (119) | 32 (826) | 29 (696) |
| new hires (units), now | 10 (119) | 32 (826) | 29 (713) |

The clock of this machine was uneven: `economy.pricing`, whose code is the same, took 8.3 and 9.2 s in year 1. So differences below about a tenth say nothing. Year 3 is slower here than in the table of Part 2, which was taken before rust-port was merged; the world is another one since.

### What the reviewer could not read

| Question | What the code does |
|---|---|
| `accept_facility_wholesale` and `FacilityLot::ship`: true without lowering the free units? | **No.** Wholesale returns true only after `replace_named_lot` (`lots.rs:572`) took the quoted units, at least 1, off the seller's lot (`:559`, `:546`) and laid them down as a new lot of the buyer (`economy/settlement.rs:121`). `ship` ends in an assert that `withdraw_named_lot` took the units (`remote_sale.rs:344`); every failure before it leaves by `?` |
| Can `sell_choice` answer true without lowering the free units, so that the `debug_assert` of `sale_pass.rs` fires? | **No.** Its two ways to true are the row above. `quote_named_lot` (`lots.rs:545`) names only units that are neither reserved nor pledged, so taking them releases no hold: the free units fall by exactly the units sold |
| Can a load that takes a row carry 0 units? | **No.** `direct_trip` gives no trip when `lot.fill.units.min(cap)` is 0 or less (`quotes.rs:731`, `:736`), and every load of a row comes from it. So `after_load` always shortens the lot |
| Callers of `restore_held`: does one cross a week's end? | **No.** The one caller is `cancel_receipt` (`receipts/window.rs:159`), used only by `CancelPurchase` (`commands/trade/cancel.rs:86`), which needs the open input window (`:39`). The window's purchases are paid and closed before the week's first system (`turn_opening.rs:132`); lots join at the end of that week (`pipeline.rs:370`) |
| When does the lot under an estate's `Lien` change owner? | **Only once, to the estate, and before any join.** `Liquidation::run` frees the pledge (`liquidation.rs:97`) and passes the lot on (`:117`, `estate.rs:530`) in one step, with its arrival number kept. Goods the estate lays on a shelf later are its own from the start. Nothing retitles a lot of an estate: its units leave by sale, and the buyer gets a lot of its own. The estate exists while a lot of it is on a shelf (`estate.rs:821`, `payout.rs:316`), and lots of an estate that exists do not join (`join.rs:14`) |
| Does a `ConsumptionSale` outlive its turn? | **No.** It is pushed in `economy.pricing` (`pricing/reprice.rs:167`) and taken out by `settle_spending` (`purses_systems.rs:62`) at the end of the same system (`pricing/mod.rs:138`). It is not saved (`household_cash.rs:140`) |
| How do `preview.rs` and `shelf_view.rs` copy the lot book? | `preview.rs:98` clones the whole book, quarter mark and arrival numbers included, and swaps it back (`:115`). `shelf_view.rs:87` builds a book of the touched cells to read from; its quarter mark stays 0, but it is never joined, saved or put back |
| Other paths that change `entries` directly | In `lots.rs`: `deposit` (`:941`), `remove` (`:1123`, `:1139`), `restore` (`:1166`, `:1174`), loading (`:828`). `join.rs:76`. The cost only: `basis.rs:376`, `:388`, `:403`. The owner only: `succession.rs:473`, `:506`. The copy of `shelf_view.rs:125`. `merchants/state.rs:101` and `aggregate.rs:256` lend the whole book to a job and put it back |

### For the lead

1. **The hiring survey records less demand for carriage than before.** `record_compared_load` counts the travel weeks of each compared load. Lots that lay apart recorded one load each, Part 2 one for each vehicle load, and now a joined lot that takes no row records one. In travel weeks for years 1, 2 and 3: 62,716, 38,697 and 27,708 at `eb70228b`; 50,054, 13,941 and 13,751 at `c8394f9c`; 44,701, 12,495 and 11,357 now. The figure is only an estimate for a carrier without a quarter of its own behind it (`utilisation.rs:198`). In the three years of the large set it was read 0 times. If it matters later, the record can be multiplied by the number of vehicle loads without a further survey. I left it.

## Part 2, the analysis before the decision

**The design fixes the order of sale by arrival, and joining inside that order (R1, R2) leaves the growth.** Joined at the end of year 3 under R2, 796,237 lots are left of 901,375. The repair is therefore not in the engine. A tested draft of R2 is kept beside this report.

### What the design says

- `Docs/superpowers/specs/2026-12-09-wholesaler-design.md:17` **Decided**: "Household surplus has priority, followed by consignment order."
- The same file, line 23, *Proposed*: "Use turn and a persisted sequence for ties. **Merge only adjacent compatible entries with the same owner, terms, priority and pledge state when FIFO is preserved.**"
- The same file, line 27: "An uncollected reservation restores the original owner and priority."
- `Docs/superpowers/plans/2026-12-09-wholesaler.md:23`: "Household priority, then persisted FIFO."

### (c) What joining leaves

Large set, seed 1, unrepaired engine, counted on the shelf at the year ends. "Price apart": equal owner, intake price, currency and kind of cost, the cost summed. "Owner only": price and cost summed too, the least any rule can leave.

| Lots left | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| as they are | 445,567 | 683,189 | 901,375 |
| R1, price apart | 400,336 | 603,720 | 796,712 |
| R2, price apart | 400,060 | 603,409 | 796,237 |
| R2, owner only | 354,471 | 560,436 | 751,120 |
| arrival counted by quarter, price apart | – | 269,691 | 308,706 |
| arrival counted by quarter, owner only | – | 117,449 | 149,316 |
| R3, price apart | 220,289 | 210,448 | 221,516 |
| R3, owner only | 36,952 | 36,330 | 36,626 |

Without the lots of the facilities a bank holds (taken off the shelf before counting):

| Lots left | Year 2 | Year 3 |
|---|---:|---:|
| as they are | 584,124 | 707,553 |
| R2, price apart | 509,337 | 614,067 |
| R2, owner only | 468,160 | 572,332 |
| arrival counted by quarter, price apart | 231,080 | 246,572 |
| arrival counted by quarter, owner only | 102,467 | 120,143 |
| R3, price apart | 179,952 | 178,757 |
| R3, owner only | 33,999 | 33,415 |

- Strict likeness (equal cost for each unit) joins almost nothing: 856,484 left in year 3 under R2.
- **Why R2 fails:** several producers of one good deliver to one shelf every week, so another owner's entry nearly always lies between. In year 3, 653,819 of the lots lie on 1,916 shelves with three or more owners; the fullest shelf has 13,533.
- The banks' facilities make 43 % of the growth from year 2 to 3 (94,757 of 218,186, with the facilities seized in that year). The repair of the auctions helps, and the rest still grows.
- "By quarter" is an estimate: the save holds no date for a lot, so the entries made in a year are cut into four equal parts.
- **Year 10 is not measured.** The saves of B1 are deleted and this order allows no ten-year run. B1 counted 212,569 different (shelf, owner, price, currency) among 1,776,061 lots in year 10, which is near what R3 with the price apart would leave there.

### (a) Where the entries come from

| Entries made in the year | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| all | 591,035 | 563,856 | 550,081 |
| production (`production/job/output.rs:614`, `:615`) | 562,795 | 549,689 | 538,842 |
| every other path together | 28,240 | 14,167 | 11,239 |

Production makes 95 % to 98 %. The others, largest first in year 3: estates of merchants, household purses, merchants' own sales, town requests (`exits/estate.rs:798`, `purses_systems.rs:296`, `job_sales.rs:252`, `:468`, `job_requests.rs:461`). A split by a reservation or a pledge makes no entry: both are maps by arrival sequence. No player acts in these runs. All rows: `stage2-a-lot-sites.csv`.

### (b) A part that is restored

It goes back into its own entry, or its entry returns at its own place (`LotBook::restore`, `lots.rs:1138`; test `restore_keeps_sequence`). No fault. The counter `shelf_lots_restored` has nothing to do with the lot book: it counts the scratch copy of the bid pass (`demand_forecast/bid_pass.rs`, `Ledger::shelf`), which is set back at each new round. In the three years `restore` was not called once.

### (d) What joining does to the cost and tax basis

- The sum of whole lots is exact, to the coin and to the raw Q16 unit of the tax cost.
- `allocate` rounds a sold share down and leaves the remainder with the units that stay. So a later partial sale can carry up to one coin (book, group) or one raw unit (tax) less or more than from separate lots. The total over all sales is equal.
- `InventoryBasis::joined` is **not** fit for this: it drops the group and tax lines of an earlier owner. The draft uses its own exact sum.
- Joined lots also change roundings made for each lot: the largest remainder in spoilage, the exchange need of a foreign lot, and the lower of cost and price in the assets of a partnership (that one is a minimum for each lot, so summing prices would change it by more than a rounding).

### (e) Who walks the lots

| Need | Readers |
|---|---|
| a sum for each shelf and owner is enough | `cell_titles`, `shelf_offer`, `buyable_units` (`lots/cursor.rs`); `owned_by`, `available_to` (`lots/queries.rs`); `Ledger::shelf` and `allocate` (`bid_pass.rs:811`, `:871`); `assess_storage_week` (`storage.rs:119`, units × intake price); `finance_candidates_in` (`pledges.rs:36`); `market_inventory` (`stats/inventory.rs:132`); `foreign_sales_by_cell` (`succession.rs:162`) |
| units before a place in the order | `pick` (`lots.rs`), `Cursor::step` (`cursor.rs:56`), `ahead` (`offer.rs:908`), `units_before` (`queries.rs:173`), `collateral_value`, `pledge` (`pledges.rs:68`, `:80`) |
| each lot (cost, rounding or one decision for each) | `buy` (`reprice.rs:144`), settlement, merchants' `settle_fill`, production `buy_input`, `spoil_with_owners`, `survey_cell`, tax books `for_each_basis`, partnership `goods_value`, relocation quote, `stock_with` (`remote_sale.rs:409`), hiring survey |

**A warning for any rule that joins.** Remote sale and the hiring survey take one decision for each lot in a quarter, limited to the room of one vehicle. One large lot would get one sale where its fragments got several. Such a rule has to offer the rest of a lot again.

### The conflict, for the user

FIFO between owners can only be kept by keeping every delivery that another owner's delivery follows. These are the ways out:

| Choice | What changes in the game | Lots |
|---|---|---|
| **A. Arrival counts by quarter** (my recommendation) | Inside one quarter an owner's deliveries sell together, in the order of the first one; between quarters the order stays | about a third in year 3, and under a fifth of the yearly growth |
| B. One entry for each owner (R3) | An owner whose stock never sells out keeps the first place for good, and owners behind it may never sell | flat |
| C. One entry for each owner, sales shared out by stock | A new rule of sale; no first place at all | flat |
| D. Order stays as it is | Nothing; only the readers of the first group above can be made cheaper | grows |

### The draft of R2 (superseded by what was built)

`stage2-a-join-draft.patch`, against `62d6847e`: a weekly join at the end of the turn. A lot that is reserved, pledged, in custody, tagged by a receipt or part of an estate neither joins nor lets others join across it. The save format stays. Its 7 unit tests, the test of an old save with separate lots, and the other tests of `markets::lots` and `owned_lots` pass. The five-year runs and the run of the large set were **not** made for it. Choices A and B need only another test of what may join.

The auctions: `lot_owners()` and what `PendingTitles` reads are unchanged.

## Part 3: the hiring survey, results unchanged

Built on the unrepaired lot book, since part 2 stopped. The world hash is the known one at every year end, before and after, with one worker and with four; year 3 is `13388736785602858405`.

**The premise needs a correction, and it is my fault in B1.** The 5.08 billion direct trips of year 10 were counted, not made. The code already left out a row without room before the work for each lot (`RowScreen`) and only added the skipped trips to the counter. The wrong sentence in `baseline-10y.md` is corrected. In year 3, 2.02 of 2.05 billion were such trips.

**What the repair does.** For the rows that have room, each lot still tried every destination again. The receipt of a trip depends on the row and the load, not on which lot of the shelf it is. So the best trip for each row and load size is now looked up once for a shelf and kept while that shelf is surveyed; a lot only subtracts its own home sale. Equal gains still go to the earlier destination. Code: `remote_sale/quotes/hiring.rs`, `remote_sale/scratch.rs`.

| | Year 1 | Year 2 | Year 3 |
|---|---:|---:|---:|
| trips asked in the survey, before | 446,359,227 | 1,122,890,182 | 2,048,505,966 |
| of them with room (really worked out) | 4,940,283 | 8,270,179 | 28,120,109 |
| trips asked, after | 2,284,407 | 1,632,365 | 2,460,848 |
| `queue_facility_hires`, one worker, before | 15.4 s | 15.6 s | 22.7 s |
| the same, after | 12.6 s | 14.3 s | 18.7 s |
| its part for the rows (`rows_loop`), before | 6.4 s | 4.8 s | 9.0 s |
| the same, after | 4.7 s | 3.8 s | 5.0 s |
| `queue_facility_hires`, four workers, after | 6.8 s | 8.5 s | 12.2 s |

- One run each on the same machine in the same session. **Year 2 of the run after was slow everywhere** (whole year 104 s against 91 s, also in parts the change does not touch, such as `agents.merchants`, 17.1 s against 14.3 s), so the gain of year 2 is understated.
- The gain is modest: 18 % in year 3. The larger rest is `non_direct` (10.1 s in year 3), the other sales compared for each lot. That one grows with the number of lots and waits for the decision of part 2.
- There is no four-worker time from before: that run carried the counting of part 2.
- After the repair the numbers of B1 for `plan_direct.*zero*` are no longer comparable: skipped trips are not counted any more.

**Checks.** Under `testing`, every lot compares the kept trips with the old walk over all destinations (`assert_best_trips`). The kept trips live inside one pass and are dropped with the shelf; they are never saved and hold nothing after a checkpoint, a load or a command. So there is no derived index whose way back could be tested.

| Check | Result |
|---|---|
| 4 new unit tests (`hiring_tests.rs`) and the tests of remote sale, hiring, carriage, agency, workers, saves and rollback | 257 run, 257 passed |
| `cargo clippy -p fes-sim --all-targets --all-features -- -D warnings`, fmt | clean |

**On the reviewer's note:** the measuring program calls `probe_statistics_parts` at each year end, so the rows `quarter_close/archive_*` of the next turn may carry that wait, in the runs before and after alike. No figure above uses them.

### The whole default set on `cb38a4a7` (with `origin/rust-port` `8b87d3f6` merged, so with the fee check of the mining rights)

| Check | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |
| `cargo nextest run --workspace --all-features`, once | 3,444 run, **3,444 passed**, 96 skipped, 1,051.2 s |

## The lead's question: do the lots lie in stock that piles up?

**Yes. 81 % of the lots of year 3 lie on shelves whose stock grew in that year, and 1.7 % on shelves that sell out within a quarter.** Read from the two saves that are left (ends of years 2 and 3), without a new run. So "grew" means from year 2 to year 3, not over all three years. A shelf is one good and grade at one market. Under FIFO the age of its oldest lot is the time the shelf takes to sell out.

| Oldest lot on the shelf | Stock in year 3 | Shelves | Lots | Units |
|---|---|---:|---:|---:|
| within a quarter | grew | 1,194 | 7,310 | 78,110 |
| within a quarter | did not grow | 999 | 8,252 | 54,392 |
| within a year | grew | 1,180 | 21,240 | 392,569 |
| within a year | did not grow | 518 | 18,478 | 296,620 |
| older than a year | grew | 2,476 | **697,634** | 7,175,025 |
| older than a year | did not grow | 16,292 | 148,461 | 1,918,906 |

- By good over all markets: 56 goods whose stock grew hold 760,501 lots (84 %), 110 goods whose stock did not grow hold 140,874.
- Of the 697,634 lots in the largest row, 158,443 belong to facilities a bank holds.
- So most of the growth is unsold stock. How much a balanced economy would remove cannot be read from this: a shelf that sells out in a quarter still holds one entry for each delivery of that quarter.
- The ages are estimated from the arrival sequence, with the entries of year 3 cut into four equal parts. Pledged or reserved lots can make a shelf look older than its sales.

## Follow-up of the review of part 3: tests of the kept best trips

Tests only, on `origin/rust-port` `f4d9f310`. Four tests in `quotes/hiring_tests.rs` go through `ShelfQuotes::row_loads`, `Comparison::direct_row` and `Comparison::row_loads` on a small world. The unit tests of the crate build only with `testing`. So each fault was put in by hand **with the two comparisons of `testing` switched off** (in `Memo::get` and `assert_best_trips`), to see that the new test alone finds it:

| Fault put in | Test that fails |
|---|---|
| (a) `row_loads.clear()` left out | `another_shelf_or_facility_looks_the_row_up_again` |
| (b) `units` out of the key | `lots_of_different_size_on_one_shelf_get_their_own_trips` |
| (b) `skips` out of the key | `a_row_taken_by_the_first_lot_is_compared_but_not_offered` |
| (c) `None` first, then a price: price lost | `a_destination_left_to_outside_carriage_hides_no_priced_trip_of_the_same_load` |
| (c) a price first, then `None`: price lost | the same |

- Each test requires a case where a mix-up would show, and fails when the world has none. For (c) it looks from week 1 on, for at most a year.
- `fmt` and `clippy -p fes-sim --all-targets --all-features` clean; tests of `remote_sale`: 28 run, 28 passed.

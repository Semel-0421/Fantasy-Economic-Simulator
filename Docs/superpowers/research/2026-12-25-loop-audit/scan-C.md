# Scan C: engine outside agents/ (checkout D:/FES-work/m3-scan, HEAD 9021eb8e)

Read only: nothing built, run or measured. Paths are under `engine/`; `sim/` = `fes-sim/src/`.
All before/after counts are worked out by hand from the code with example prices, not measured.

**Result: no `amount`, no `stall` and no `step-search` loop in this area.** No loop here repeats like `pay_profit`.
What the unit move did make bigger: rows written per sale, bands per wholesale schedule, and two readers that scan the whole quarter each week.

## The 55 listed sites

| # | file:line | function | what bounds the passes | class | cost of one pass |
|---|---|---|---|---|---|
| 1 | fes-core/src/fxmath.rs:132 | `isqrt` (Newton) | bits of the number | bits | cheap |
| 2 | fes-core/src/fxmath.rs:237 | `Scaled::powi` | bits of the exponent | bits | cheap |
| 3 | fes-core/src/io.rs:73 | `write_string` length prefix | 7-bit groups, at most 5 | bits | cheap |
| 4 | fes-data/src/csv.rs:41 | table reader | rows of the file (load) | rows | cheap |
| 5 | fes-data/src/csv.rs:167 | `next_row` | characters of the file | rows | cheap |
| 6 | fes-data/src/csv.rs:216 | `skip_comment` | characters of the line | rows | cheap |
| 7 | sim/commands/trade/resale.rs:169 | `offer_from_dealer` | bands of the schedule + 2 | **per-unit-rows FINDING (F2)** | a band search; each pass is later one settled sale |
| 8 | sim/economy/coinage_split.rs:34 | `fill` | nations: each pass caps one off or returns | rows | one sweep of the nations |
| 9 | sim/economy/emergency.rs:66 | `offer_units` | about 2: steps by one unit of **metal**, see note N2 | rows | cheap |
| 10 | sim/economy/fiscal_math.rs:54 | `largest_face` | binary search over the bond face, about +7 passes | bits | a service sum over 52 weeks |
| 11 | sim/economy/markets.rs:326 | `proceeds` | bands + 1 | **per-unit-rows FINDING (F2)** | a `partition_point` over the bands |
| 12 | sim/economy/markets.rs:388 | `schedule` | clearance weeks = queue units / funded sales; ends at price 0; one pass if storage, spoilage and tax changes are all absent | **per-unit-rows FINDING (F2)**: passes as before, bands kept grow | one `marginal_bid` binary search |
| 13 | sim/economy/markets.rs:766 | `grade_cells` | 4 grades | rows | cheap |
| 14 | sim/economy/markets/lots/cursor.rs:66 | `step` | lots of the cell, twice | rows | cheap |
| 15 | sim/economy/markets/lots/cursor.rs:375 | `finish_walk` | lots (testing feature only) | rows | cheap |
| 16 | sim/economy/markets/lots/cursor.rs:532 | test code | lots | rows | cheap |
| 17 | sim/economy/markets/lots/succession/shelf_owners.rs:177 | `changed_cells` | merge of two maps | rows | cheap |
| 18 | sim/economy/metal_purchases.rs:452 | `pieces_within_gap` | binary search over pieces | bits | cheap |
| 19 | sim/economy/metals_math.rs:243 | `cut_to_metal` | lines: each pass empties one or ends (ceiling division) | rows | cheap |
| 20 | sim/economy/pricing/demand.rs:311 | constant table | 256, at compile time | bits | none at run time |
| 21 | sim/economy/pricing/demand.rs:314 | constant table | 8, at compile time | bits | none at run time |
| 22 | sim/economy/pricing/demand.rs:371 | test code | bits | bits | cheap |
| 23 | sim/economy/pricing/demand.rs:425 | test code | bits | bits | cheap |
| 24 | sim/economy/pricing/demand.rs:428 | test code | bits | bits | cheap |
| 25 | sim/economy/pricing/exchange_setup.rs:151 | titled cells of a market | cells | rows | cheap |
| 26 | sim/economy/pricing/mod.rs:334 | node ancestors | depth of the node tree | rows | cheap |
| 27 | sim/economy/pricing/reprice.rs:144 | `buy` | lots of the cell; every pass moves the walk on, also when it buys nothing | rows; the rows each pass writes are F1 | settles one lot |
| 28 | sim/economy/pricing/wish_survey.rs:133 | cell pointer | cells, forward only | rows | cheap |
| 29 | sim/economy/settlement.rs:94 | `quote_facility_wholesale` | bands + 1; adds up to one payment | rows (longer through F2) | a band search |
| 30 | sim/economy/settlement.rs:823 | `funded_units` | binary search over units | bits | a price sum |
| 31 | sim/events.rs:121 | event cascade | pending events, capped | rows | handlers |
| 32 | sim/events.rs:144 | handlers of an event | handlers | rows | one handler |
| 33 | sim/full_run.rs:265 | SHA padding | 64 | bits | cheap |
| 34 | sim/module.rs:35 | module order | modules | rows | cheap |
| 35 | sim/parallel.rs:185 | worker loop | chunks of work | rows | one chunk |
| 36 | sim/pipeline.rs:150 | phases | systems | rows | one system |
| 37 | sim/pipeline.rs:152 | systems of a phase | systems | rows | one system |
| 38 | sim/pipeline.rs:185 | phases | systems | rows | one system |
| 39 | sim/pipeline.rs:187 | systems of a phase | systems | rows | one system |
| 40 | sim/pipeline.rs:202 | phases | systems | rows | one system |
| 41 | sim/pipeline.rs:204 | systems of a phase | systems | rows | one system |
| 42 | sim/replay/observations.rs:81 | payload reader | bytes of the payload | rows | cheap |
| 43 | sim/scenario/contract_text.rs:12 | text fill-in | placeholders in the text | rows | cheap |
| 44 | sim/scenario/mod.rs:111 | `after_turn`, scenario end | nodes with contract cash; each pass releases the node's whole sum and removes it (stats/journal.rs:733) | rows | cheap |
| 45 | sim/stats/inventory.rs:100 | weekly notes | keeps 5 | rows | cheap |
| 46 | sim/stats/losses.rs:206 | quarter history | keeps a fixed number | rows | cheap |
| 47 | sim/stats/save/journal_archive.rs:179 | decompression | 32 KiB chunks; has a no-progress guard | rows (grows with journal rows) | one chunk |
| 48 | sim/stats/save/journal_archive.rs:771 | test code | 13 turns | rows | one turn |
| 49 | sim/stats/save/journal_archive.rs:787 | test code | 26 turns | rows | one turn |
| 50 | sim/world/nodes.rs:122 | ancestors | tree depth | rows | cheap |
| 51 | sim/world/nodes.rs:136 | subtree | nodes | rows | cheap |
| 52 | sim/world/nodes.rs:148 | ancestors | tree depth | rows | cheap |
| 53 | sim/world/road_distance.rs:185 | Dijkstra on (turns, cost) | routes; money is only a tie-break | rows | cheap |
| 54 | sim/world/trails.rs:225 | Dijkstra over tiles | tiles; label is time, then charge | rows | cheap |
| 55 | sim/world/trails.rs:259 | path walk | path length | rows | cheap |

## Sites found by the extra greps

| file:line | function | what bounds the passes | class | cost of one pass |
|---|---|---|---|---|
| sim/agents/intermediation/expected_profit.rs:276 | `marginal_bid` (called from markets.rs `price_band` and `facility_bands`) | binary search over the price, see N1 | bits | one margin formula |
| sim/economy/settlement/charges.rs:104-150 | `cash_sale_as`, `pay_market_sale` | per sold lot | **per-unit-rows FINDING (F1)** | 1 to 3 cash rows |
| sim/economy/pricing/foreign.rs:425-480 | foreign household `settle` | per sold lot | **per-unit-rows FINDING (F1)** | tax, commission, storage and exchange rows |
| sim/economy/markets/storage.rs:103 | `assess_storage_week` | (market, owner, payer) with goods | **per-unit-rows FINDING (F1b)** | one accrual row |
| sim/economy/treasure.rs:385 | `noble_outflow` | **all cash rows of the quarter so far**, twice a week | **per-unit-rows FINDING (F3)** | cheap, but over the whole journal |
| sim/stats/journal.rs:367 | `wage_shortfalls` | all accruals of the quarter, and all cash rows if any wage is short | **per-unit-rows FINDING (F4)** | cheap, but over the whole journal |
| sim/economy/hoards.rs:337, 347 | `put_by`, `take_back` | coin rows of the continent; the loop does not stop when `left` is 0 | rows | one transfer attempt |
| sim/economy/metals_math.rs:4 | `mul_div_floor` | 128 fixed | bits | cheap |
| sim/economy/metals_math.rs `mine_share`, fiscal_math.rs `share_shortfall`, pricing/fresh.rs `allocate`, markets/lots.rs `spoil_with_owners` | largest remainder | remainder is below the number of rows, one sweep | rows | cheap |
| sim/economy/fiscal.rs:415 | `week_receipts` | this week's rows (`week_start`) | rows | cheap |
| sim/stats/macro_accounts/record.rs:122, 206; stats/production_accounts/carriage.rs:28; stats/series/demand_moments.rs:50; stats/aggregate.rs:1090 `closing_sales` | statistics readers | this week's tail, from the end | rows | cheap |
| sim/seasons/spoilage.rs:32 | `survival_permille` | weeks waited | rows | cheap |
| sim/stats/series/shares.rs:127 | `gcd` (recursive) | Euclid | bits | cheap |

## Findings

### F1. Charges per sold lot now almost always write their own rows (`per-unit-rows`)
`sim/economy/settlement/charges.rs:104-150`; the same shape in `sim/economy/pricing/foreign.rs:447-463`.

- **Path.** Each lot a household or facility buys is one sale (`reprice.rs:144` loop). `pay_market_sale` splits the payment: seller, commission to the market operator, storage rent to the operator. The foreign path adds a tax row and exchange rows. `post_transfer` writes no row for 0.
- **Scene.** A 5-gold sale with a 3% commission. In gold the fee is 0.15: the carry in `markets/commissions.rs:21` saves it up and charges 1 gold about every seventh sale, so about 1.15 rows a sale. In silver the fee is 15 on every sale, so 2 rows, and 3 when rent is owed.
- **Certainty.** The mechanism is read and certain. That it is a large part of the 3.45x growth in transfers is **likely, not measured**. The 3% is my example, I did not find the shipped value.
- **Smallest repair.** Keep the split of the money as it is, but collect commission and rent per (market, seller, operator) and post them once at the end of the pass or week. That changes when the operator has the cash, so it needs a decision. First count rows by `TransferKind` in one quarter to confirm.

**F1b, same cause.** `sim/economy/markets/storage.rs:103` accrues a row only when the running balance passes a whole coin. Goods worth 20 gold at 0.5% a week: 0.1 gold, one row in ten weeks; now 10 silver, one row each week per owner and market. Certain; bounded by owners x markets, so smaller than F1.

### F2. A wholesale schedule keeps many more bands (`per-unit-rows`)
`sim/economy/markets.rs:388-400`; used at `markets.rs:326`, `commands/trade/resale.rs:169` and the settle loop at `resale.rs:290`, `economy/settlement.rs:94`.

- **Path.** `schedule` prices each clearance week and joins it to the last band only if the whole-coin price is **equal**. Later weeks are worth a little less through storage and spoilage.
- **Scene.** Price 20 gold, storage 0.5% a week, sales clear weekly. The price falls 0.1 gold a week: ten weeks share one band. In silver it falls 10 a week: ten bands.
- **Effect.** The number of passes in `schedule` hardly changes. The readers get longer lists. The visible cost is a **player's** sale to a dealer: one bid per band, and `settle` makes a goods row, a payment and a receipt line for each. The player may see ten receipt lines for one sale.
- **Certainty.** Mechanism certain; size likely. With no storage charge, no spoilage and no tax change ahead there is one band and no effect.
- **Smallest repair.** Leave the prices alone; in resale, join neighbouring bids of the same buyer into one sale and one receipt line. (Joining bands that differ by less than `LEAST_DEALER_MARGIN` is shorter but changes prices.)

### F3. `noble_outflow` reads the whole quarter twice every week (`per-unit-rows`)
`sim/economy/treasure.rs:385-394`, called at lines 367 and 378 of the same system.

- **Path.** `journal.records().iter().filter(|r| r.turn == turn)`. The journal is cleared only at quarter end, so the filter passes over every earlier week.
- **Scene.** In week 13 it reads 13 weeks of rows twice to use one. Over a quarter: 2 x (1+...+13) = 182 weeks of rows read where 26 would do, 7 times too many. The waste is old; the 3.45x more rows multiplies it.
- **Certainty.** Read and certain. Its time is not measured; it is a plain scan, so probably milliseconds, not seconds.
- **Smallest repair.** Read from the end while `r.turn == turn`, as `stats/production_accounts/carriage.rs:28` does (`week_start` needs a mutable journal, and here it is borrowed read-only). The result is identical. This is the safest fix in this report.

### F4. `wage_shortfalls` reads the whole quarter (`per-unit-rows`)
`sim/stats/journal.rs:367-386`; callers `agents/bank_npc.rs:500` and `agents/credit/secured.rs:778`.

- **Path.** All accruals of the quarter; then, if any wage is short this week, all cash rows too, although only rows of `turn` count.
- **Scene.** Week 13 with one unpaid wage: 13 weeks of accruals and of cash rows are read, once per caller. F1b adds accrual rows.
- **Certainty.** The function is read and certain. I did not check how often the two callers run; they are outside my area.
- **Smallest repair.** The same read from the end on both lanes (it assumes rows stand in week order, as the other readers already do). The result is identical.

### F5. The demand curve's memory probably hits less often (no loop; to measure)
`sim/economy/pricing/demand.rs:94-140`. `CurveMemo` relies, in its own comment, on "most ratios repeat". Its key is the exact price ratio. A price near 20 gold had a handful of values; near 2,000 silver it has hundreds. A miss costs one logarithm and up to five powers. **Guess on size**: nothing counted. Check the hit rate first; no repair without that number.

## Asked for by name

- **N1. `marginal_bid`, the "search by one silver"**: it is **binary**, not linear. It halves the range from 0 to (retail price - 100 silver); for a facility's lack the top is its cap - 100. One silver is the precision of the answer, not the step. Price 20 gold: about 5 passes before, about 11 now; always about 6 or 7 more. Called once per clearance week in `schedule` and once per lack in `facility_bands`. Not a finding.
- **`dealer_offer`** (`markets.rs:95`): no loop, `retail - LEAST_DEALER_MARGIN`. "Band search" as words is not in the code; the search for a band in `quote_after` is a `partition_point`, so also binary.
- **N2. `emergency.rs:63`**: passes by **unit of metal**, not by coin. What `metal_for` leaves uncovered is less than one unit's worth, so about 2 passes whatever the coin unit. Fine.
- **`treasure_demand.rs`**: units = budget / price, closed form, per lot. **`foreign.rs`, `exchange.rs`**: closed forms, one binary search. **`household_cash.rs`**: 5 groups, remainder given in one step. **`coinage*.rs`, `fiscal*.rs`, `credibility_math.rs`, `recoinage.rs`, `debasement.rs`**: per nation or coin row, closed forms.

## What I did not look at

- No timing, no row counts, no run: sizes in F1, F2 and F5 are reasoned.
- The shipped values of the commission and storage rates (a search of the data files did not find them), so whether F1b and the storage part of F2 are active in the default game is not confirmed.
- How often the callers of `wage_shortfalls` run, and other journal readers in `agents/`.
- Only grepped, not read in full: `views/`, most of `commands/` besides trade, `scenario/rules.rs`, `scenario/stock.rs`, world seeding, `stats/regional.rs`, `stats/office/metal_year.rs`, `stats/statement_history.rs`, `stats/save.rs`, `price_index`, `economy/currency.rs`.
- Recursive functions were not searched for systematically.
- Quarterly readers in `stats/aggregate.rs` and the archive are linear in the quarter's rows, once a quarter; I did not look for savings there.

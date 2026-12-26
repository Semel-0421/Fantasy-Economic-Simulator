# M3: loop work that moved nothing

Base `9021eb8e`, branch `claude/m3-waste`, one commit per item.

State after the second order: items 1, 2, 4, 5 and 6 change no result. **Item 3 is taken back.** Item 7 now changes who gets the rest of a bond resale, as ordered. The sections "Proof", "Items" and "Counts" describe the first round (`0412a07e`); "Second order" holds what changed since, and "Third order" replaces its rule for item 7.

## Proof that a run is the same

A probe (not committed) wrote, after each week, the hash of every saved section, of the week's events and of the journal's payment sums by (turn, payer, payee, kind). It ran on the base and on the branch: 540 weeks in six runs (free world seeds 1 and 2, sample world seeds 3, 7 and 42; two of the runs swing the stock markets between heated and calm every 10 weeks and drain the banks every 4).

| Compared with the base | Result |
|---|---|
| Branch with item 3 taken back | every section and every event equal, byte for byte |
| Whole branch | every section and event equal but `stats.history`, which holds the journal |
| Inside `stats.history`: quarter statistics, statements, metal years, news, freight, payment sums | equal |

## Items

| # | Audit's claim | Change | Test |
|---|---|---|---|
| 1 `noble_outflow` | right: the whole quarter, twice a week | reads `Journal::week_records`, the journal's tail while the turn matches | `a_houses_outflow_is_the_weeks_alone` (7 weeks of one quarter) |
| 2 `wage_shortfalls` | right. The cash rows are read almost every time, not only now and then: 238 of 240 calls found a short wage | the same tail for accruals and cash rows; moved to `stats/journal/week.rs` | `wage_shortfalls_are_the_weeks_alone` (8 weeks) |
| 3 `transfer_weighted` | right, with one limit: folding is equal only if the payer can pay the whole amount. A short payer would pay the first node more and the last ones less | the rest goes with the first share if the payer covers the amount, else last, as before | `the_rest_moves_with_the_first_share` (600 payments, short payers and payers among the payees included) |
| 4 `take_up_bank_right` | right | `affordable`, one division. `shares_for` was not used: it narrows to 64 bits and can wrap at a tiny price. Price 0 still gives the whole right | `affordable_counts_as_the_search_did` (20,000 draws, each with the exact cost and one coin to each side) |
| 5 `term_held` | right | `GroupDeposits`, summed in one pass in `npc_deposits` and read by `placeable`. No deposit opens or ends between the two readers | `a_groups_deposits_are_summed_as_the_rows_are` |
| 6 `FundDesk::sell` | right, but rare: 60 early stops in the six runs | stops when not even one share at `LEAST_SHARE_PRICE` fits the target or the margin. A higher bound would need the price of every remaining facility | `a_full_fund_stops_with_the_same_sales` |
| 7 `sell_holdings` | right | a form with the same result exists, see below | `a_rest_no_buyer_takes_passes_over_the_rows` (300 random books) |

Item 1 and 2: rows stand in turn order. With the `testing` feature the reader asserts that no earlier row has the asked turn, so every test run checks it.

Callers of `wage_shortfalls`: `lend_to_npcs` and `cash_short_consignors`. Together two calls a week (240 in 120 weeks).

Item 7: `ResalePool` holds what a nation's buyers offer in all, and the greatest single offer. If `amount × greatest < offered`, every part rounds down to 0, so the row is passed over without asking the buyers. A sale clears the pools.

## Counts, before and after

| | Sample world, seed 42, 120 weeks | Free world, seed 1, 60 weeks |
|---|---|---|
| 1 cash rows read | 6,485,300 → 861,190 | 4,098,794 → 585,580 |
| 2 accrual and cash rows read | 6,641,175 → 863,591 | 4,002,016 → 545,168 |
| 3 journal rows posted (from the week-end counts) | 446,003 → 444,978 | 291,069 → 290,548 |
| 5 deposit rows read | 51,642,472 → 137,347 | 43,661,992 → 102,014 |
| 6 facilities valued | 1,451 → 1,290 | 19,989 → 17,021 |
| 7 bond rows put to the buyers | 266 → 73 | 39 → 27 |

Item 4 runs only on the player's command: a right of 1,000,000 with coins for 1,000 took 999,001 passes, now none.

## Checks of the first round

- `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Neighbour tests: 1,463 of the library and integration tests chosen by name, all passed on the final code, though not in one nextest run. Eight `stock_market` tests share a full-scale world that takes about 11 minutes to build on this machine, and nextest stops them at 5 or 10 minutes. I ran them from the test binary: `stock_burst_stops_credit_in_every_nation_of_the_continent` passed in 731 s, and the whole module (27 tests) passed on the world an earlier run had built. The base stalls in the same place: after 5 minutes it was still building that world.
- For the joined run: on a machine as slow as this one (4 cores) those eight tests would time out in the same way. The limit is in `engine/.config/nextest.toml`; I did not change it.
- The full suite was not run, as ordered.
- No wasm leftover met. Nothing for the client: no view or command changed.

## Second order

### Why each repair keeps the result (paths under `engine/fes-sim/src/`)

- **Items 1 and 2: no posting is dated to an earlier turn.** `post_transfer` (`stats/journal.rs:925`) takes the turn from the clock. I went through every other place that builds a cash row or an accrual: each takes the running turn, also the write-offs of old debts (`write_off`, `agents/intermediation/hiring/succession.rs:961`, sets `accrual_turn` to the running turn first). Buffered journals are appended in the same week. `last_turn` (`stats/journal/week.rs:30`) asserts it in every test run.
- **Item 3: holds for the money, not for the statistics, so it is taken back.** A household node has no inner split: `post_transfer` adds to the one balance of the account (`Account::canonical`, `stats/account.rs:233`), so share + rest gives the same cash. But `reference_value` (`stats/aggregate.rs:954`) rounds each journal row to the reference currency. One row in place of two can move a world statistic by one coin when the rate is not 1. The probe did not hit such a case. The gain was about 1,000 of 446,000 rows.
- **Item 4:** `cost_of` (`agents/private_banks/shares.rs:171`) rounds up, and a rounded-up cost is within whole `coins` exactly when the unrounded cost is. So the greatest count is `floor(coins × 2^16 / price)`, which is `affordable` (`:196`). This holds while the whole right costs less than 2^63 coins; above that the old `cost_of` itself wrapped.
- **Item 6:** the count is at most `(target - cost) / price` rounded down (`agents/private_banks/fund_shorts.rs:195`), the households pay at most `count × price` (`agents/bond_desk.rs:276`) and `sold` is `taken / price` rounded down (`:210`), so the cost never passes the target. No price is under `LEAST_SHARE_PRICE` (`share_price`, `agents/asset_prices.rs:236`), so with less than that missing every later count is 0.

### Item 7: the rest of a resale

- `give_rest` (`agents/bond_desk.rs:539`): on a resale the rest of `subscription` goes round coin by coin, in the order the buyers pay, to those with room (the lower of offer and coins). It covers the rounding rest and also what a buyer short of coins had to leave. New issues do not reach it.
- `ResalePool` is removed: a small rest now finds a buyer. `sell_bonds` (`agents/private_banks/invest.rs:87`) passes over a nation's rows only once `resale_has_room` (`agents/bond_desk.rs:527`) finds no buyer with room.
- **The player is affected too:** `resell` also serves the player's bond sale (`commands/bonds.rs`), so a player's sale is now filled to the coin where the buyers have room.
- On a resale one buyer's part can now fall by a coin when the amount grows by one. Only new issues are searched by amount (`agents/credit_system.rs:192`), so nothing relies on it.

Tests: `the_need_is_met_from_bonds_and_no_share_is_sold` (every need from 1 to 23 coins), `a_resale_gives_its_rest_to_buyers_with_room` (parts add up, none over its offer or coins), `a_new_issue_leaves_its_rest` (the old split by formula), `a_rest_goes_round_coin_by_coin` (against a one-coin loop), `a_nation_with_no_buyer_left_is_passed_over` (300 random books against asking for every row).

### Probe and checks

- Probe: each of the six runs equals the base in every section and event until the first week its bonds change (week 4 to 48), and differs from there on, as the order intends.
- `cargo fmt`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Neighbour tests: 1,439 passed in one run, before a last change to one test's loop; the 19 tests of the two changed files passed again after it. The 27 `stock_market` tests passed from the test binary on the full-scale world saved in the first round, for the time limit named above. That world was built before the bond change.
- The full suite was not run.

## Third order: the least bond part on resales

`5b44997f` is merged (`446926d1`), and the rule is commit `2caacf82`.

- `give_rest` (`agents/bond_desk.rs:542`): first one gold each to buyers without a part that have room for it, in the order they pay, then coin by coin to those with a part. What remains stays unsold. New issues do not reach it and split as in `e11c071f`.
- `sell_bonds` (`agents/private_banks/invest.rs:89`) asks for at least `LEAST_BOND_PART`, never more than the row's face. It passes over rows under one gold, and a nation once `resale_has_room` (`agents/bond_desk.rs:529`) finds no other buyer with room for one gold.
- **The player is told** (fourth order; at `2caacf82` a sale under one gold still answered Ok, sold nothing and published `BondTraded` with face 0). `desk_check` (`commands/bonds.rs`) refuses 1 to 99 silver with "Bonds trade from one gold up.", for `BuyBond` as well as `SellBond`. No other path trades the player's bonds. `SellBond::validate` answers "No one is buying this week." whenever the sale would sell nothing.
- That second check needs more than `resale_has_room` with any issuer, so two things differ from the order. The function now takes the issuer, because a company does not buy its own bonds. The offers after a bad report on the issuer (`resale_offered`) must also reach one gold, because the report can take a sale under it although one buyer has room.
- A player's row that a repayment took under one gold cannot be sold and waits for repayment, as decided.

Tests, each seen to fail first on the merge: `a_resale_gives_its_rest_to_buyers_with_room` (every amount from 0 to 2,599), `a_rest_goes_by_the_gold_then_coin_by_coin` (2,000 random cases against a literal loop), `the_need_is_met_from_bonds_and_no_share_is_sold` (needs of 1 to 230, 999 and 2,300 silver), `a_nation_with_no_buyer_left_is_passed_over` (300 random books, no bought row under one gold), `the_player_sells_no_bond_part_under_one_gold`. `a_new_issue_leaves_its_rest` now uses amounts over one gold; it passed before the change too, as it should.

### Bond rows on the probe's worlds, merge (`446926d1`) → rule (`2caacf82`)

| Run | Standing at the end | Of them under one gold | Under one gold, mean per week |
|---|---|---|---|
| flat_42 (sample, 120 weeks) | 131 → 122 | 4 → 1 | 2.0 → 1.7 |
| flat_3 (sample, 120 weeks) | 165 → 155 | 2 → 3 | 3.0 → 2.7 |
| stress_7 (sample, 120 weeks) | 87 → 96 | 2 → 0 | 1.5 → 1.4 |
| free_1 (free, 60 weeks) | 112 → 112 | 2 → 4 | 1.4 → 1.5 |
| free_2 (free, 60 weeks) | 106 → 106 | 5 → 5 | 1.7 → 1.8 |
| stress_1 (free, 60 weeks) | 100 → 99 | 2 → 2 | 2.5 → 2.7 |

- **Parts sold under one gold, all six runs: 639 of 1,482 resale parts → 0 of 899.** New issues had none before or after.
- The number of standing rows under one gold hardly changes, because they do not come from sales: a row sold at one gold or more falls under it when the issuer repays part of it. In flat_42 all seven rows that first showed up under one gold were sold that same week at 125 to 184 silver and partly repaid. A seller's own row can also be left under one gold by a sale; such a row then waits for repayment.

### Checks

- `cargo fmt`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Touched files and neighbours: 1,681 tests passed in one run.
- Not run: the `stock_market` tests (this machine does not build their full-scale world inside the limit) and the full suite.

### Fourth order: checks

- Tests, each seen to fail first: `the_player_sells_no_bond_part_under_one_gold` and `the_player_buys_no_bond_under_one_gold` (99 refused, queued it publishes no `BondTraded`; 100 trades), `the_player_is_told_when_no_buyer_has_room_for_one_gold` (rooms of 99, only the issuer with room, a bad report). `no_bond_before_week_14` orders 100 silver in place of 1.
- `cargo fmt`, clippy as above: clean. Touched files and neighbours: 1,762 tests ran, 1,760 passed; the two that failed were new tests, which counted the event of their own earlier trade. Only the test helper changed after that, and the 20 tests of its module pass. The full suite and the `stock_market` tests were not run, as ordered.

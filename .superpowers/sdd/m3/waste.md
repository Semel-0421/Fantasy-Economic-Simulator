# M3: loop work that moved nothing

Base `9021eb8e`, branch `claude/m3-waste`, one commit per item. No balance, event or data value changes. Only item 3 changes the journal: two rows become one.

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

## For the lead: the rest in item 7

Not built, because it changes who gets the rest. When the bonds are passed over with a few silver missing, `sell_holdings` still sells one whole share (at least 100 silver) for them. Two possible repairs:

- `subscription` gives the rounding rest, coin by coin, to buyers that still have room. Bonds then cover the need and no share is sold. This touches every bond issue too, unless it is limited to resales.
- `sell_holdings` stops when what is missing is smaller than the number of buyers. The seller then stays a few silver short of its need.

The first keeps the need met; I would take that one, for resales only.

## Checks

- `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Neighbour tests: 1,463 of the library and integration tests chosen by name, all passed on the final code, though not in one nextest run. Eight `stock_market` tests share a full-scale world that takes about 11 minutes to build on this machine, and nextest stops them at 5 or 10 minutes. I ran them from the test binary: `stock_burst_stops_credit_in_every_nation_of_the_continent` passed in 731 s, and the whole module (27 tests) passed on the world an earlier run had built. The base stalls in the same place: after 5 minutes it was still building that world.
- For the joined run: on a machine as slow as this one (4 cores) those eight tests would time out in the same way. The limit is in `engine/.config/nextest.toml`; I did not change it.
- The full suite was not run, as ordered.
- No wasm leftover met. Nothing for the client: no view or command changed.

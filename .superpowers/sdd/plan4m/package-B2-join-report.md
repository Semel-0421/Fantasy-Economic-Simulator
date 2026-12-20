# Package B2, the join: lots half into the mine half, bullion side of 4m Task 3A

Branch `claude/gifted-meninsky-5a9f3c`, local only. Old = `6a852f7d`.

## Merges

- `20f15184` lane B docs (67ff4070): no conflict.
- `45d20e19` lots half (1a5153d4). Source conflicts were textual unions: imports, `sovereign` beside my purses
  in the job tests, the system list. No rule decision was needed. The automatic merge broke one call: `pay_market_sale`
  had lost the `TransferKind` that `cash_sale_as` passes. One test was a line over the Clippy limit.
- Merge alone: fmt and Clippy clean, 1318 run, 1303 passed, 15 failed, all known.

## Built

- `Coinage` version 3: `sold`, `offered`, `sale_proceeds`, `offer_bullion`, `withdraw_offer`, `settle_offer`.
  `take_cost` averages over bullion and offer. Version 2 is refused; there is no migration.
- `offer_bullion_lots` and `withdraw_bullion_lots` in `metal_purchases.rs`. The stubs and their log are gone.
- The queue is settled before the mint strikes, before the mint bids and before the mines' week enters bullion.
- `validate_offers` on load: `offered` is the nation's raw-metal lots plus the units open purchases hold.
- The mint quotes the open forms: it buys a noble's lot and never its own.
- The V44 note is in Task 3A (`.md`, `.ko.md`).

## The double count in the forecast

Fixed in `bid`: units bought under the target, of a metal the nation's own mines have an allowance for, are taken
out of `DemandForecast.produced`, so the fall of stock they cause is no demand. Purchases at the target, and
those of a nation without such a mine, still count.
Left: metal a merchant carries from the mine's market to the capital still counts as a sale at the mine's market.

## Metal in open receipts, storage and transit

No error today. `fine_outside_coins` does not exist (Task 4; its text already names receipts, storage rows and
custody in transit). Today's identity counts only `Coinage` figures. An open purchase closes before any system
runs, so none is open at the mint; until then `offered` keeps its units, and the check on load counts them.

## For Plan 4c

An offer raises the stock the forecast reads but is not counted as produced, so it hides real sales of that
quarter at the capital. Nothing offers bullion in the shipped game yet.

## Five years, old and new

`data/free`, seed 1. The output is identical to the old run, so one figure stands for both: no mine of either
nation sells at its capital, and nothing offers metal.

| metal | year | dug | quota | crown bought | spent on metal | short of path | market price | mines' profit | weeks at the allowance |
|---|---|---|---|---|---|---|---|---|---|
| solith | 0 | 2799 | 5200 | 1 | 80 | 0 | 114 | 1535 | 27/104 |
| solith | 1 | 876 | 4680 | 983 | 45793 | 32 | 113 | 42886 | 6/104 |
| solith | 2 | 1574 | 5148 | 1120 | 112770 | 70 | 108 | 114291 | 8/104 |
| solith | 3 | 1578 | 5200 | 1135 | 115496 | 32 | 106 | 112494 | 12/104 |
| solith | 4 | 1671 | 5200 | 1234 | 117994 | 39 | 107 | 112362 | 14/104 |
| argen | 0 | 2137 | 5200 | 0 | 0 | 0 | 99 | -4567 | 19/104 |
| argen | 1 | 1942 | 5200 | 1535 | 110684 | 40 | 96 | 105096 | 13/104 |
| argen | 2 | 1918 | 5200 | 1501 | 114067 | 15 | 86 | 108436 | 14/104 |
| argen | 3 | 2037 | 5200 | 1640 | 117455 | 43 | 87 | 111404 | 21/104 |
| argen | 4 | 2010 | 5200 | 1614 | 120942 | 8 | 87 | 114598 | 19/104 |

## Tests

- The five waiting tests, in `metals_lots.rs` and `metals_purchases.rs`. Also
  `sale_is_booked_before_new_metal_changes_the_cost`, `mints_purchase_is_no_second_demand_of_the_nations_mines`,
  version 2 refused, and a save whose `offered` differs refused.
- Seen to fail first: the new interface by compile errors; the own-lots, cost-order and forecast tests by value.
  With the settle calls taken out, the cost-order and strike tests fail.

## Gate

- fmt and Clippy clean. 284 tests of the touched areas: 283 passed; `build::load_then_save_is_identity` failed on
  the old fixtures, before they were recorded again.
- Package gate on `52156b8b`: 1325 tests, 1310 passed, 15 failed, all known. The run was cut off with one test left,
  the ten-year `coinage_policy` test; it was run alone on the same code and passed.
- `web/tests/fixtures/` was put back; the same four files as before come out different.
- Recorded again, in the merge and here: `start.save` and `turn0.json` of Default_Seed1_ThirtyYears, Default_Seed2,
  Default_Seed3 and NoBills. In the merge only: `build/systems.json`.
- Not run: full regression, long tests, bench, 30-year run.

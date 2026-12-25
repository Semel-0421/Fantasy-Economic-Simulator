# Repairs after the blind review (PR 60)

On top of `5f9c08e1`. Order of the lead, 2026-12-26. Model: Opus, no subagents.

## Which items changed results

**Only item 8**, and only for a fund whose unit price is 0. That never happens in the two five-year runs. Items 1 to 5 change no result. Items 6 and 7 cannot be made to fail, so no code changed there.

| Item | Outcome | Commit |
|---|---|---|
| 1 company tax ledger | repaired; `vehicle_books` is not a fault | `6fee2fb3` |
| 2 write-offs and claims of closed companies | repaired | `5b3dde5e` |
| 3 fund values and units | repaired; rows with 0 units stay | `ad23b8a3` |
| 4 book capital | repaired | `b7d31d31` |
| 5 time deposits | repaired; `remove_bucket`, `policy_room`, `choose_lender` left out | `f520dbf3` |
| 6 `settle_loan` | no fault found, nothing changed | none |
| 7 fund `buy_back` | no fault found, nothing changed | none |
| 8 worthless fund | repaired | `8832a62c` |

## A. Growth with age

**1. Tax ledger.** The close of a quarter now drops every assessed quarter, then every period that has ended and that no accrual, open quarter, arrears, distribution or refund names, with its allotment row (`tax/pruning.rs`). The quarter assessed last stays until the next close. Old saves are cleaned at their next quarter end. Both new tests failed first.

`vehicle_books` does not grow: it is keyed by merchant row, holds at most one book per row, and is removed at replacement, at the bankrupt listing and at a transfer. A fully depreciated book belongs to a vehicle the row still has.

**2. Closed companies.** `liquidation_write_offs` was a list of the debts lost at a closing. I found no reader in the game: the statistics take the loss from `MerchantExitStats::lost` and the journal accrual. A quarter opening now drops the entries of earlier openings, and the closed spin-off claims of closed companies. A closed claim of a living company stays, because `return_receiver` reads its creditor. The new test failed first.

Ledger rows at the end of year 5, before → after:

| Start | Quarter payments | Periods | Save, bytes |
|---|---:|---:|---:|
| flat | 527 → 20 | 33 → 25 | 8,244,230 → 8,228,812 |
| living | 688 → 22 | 34 → 27 | 9,067,422 → 9,047,260 |

No write-off or spin-off claim existed at any quarter end of these runs, so item 2 rests on its test and the neighbouring tests, not on the runs.

## B. Repeated work

Table rows visited in year 5 (52 weeks), before → after, counted in the runs without the test assertions:

| Work | Flat | Living |
|---|---:|---:|
| 3. share and bond rows for fund values | 187,595 → 46,573 | 287,887 → 94,855 |
| 3. unit rows | 3,360 → 1,344 | 952 → 448 |
| 4. loan, bill, bond and share rows for book capital | 194,672 → 44,654 | 263,517 → 60,768 |
| 5. deposit rows read by `mature` | 2,574,346 → 183,923 | 4,238,670 → 211,799 |
| 5. bucket rows read by `record_history` | 79,872 → 6,656 | 87,732 → 7,311 |
| 5. history weeks read by `best_bank` | 37,596 → 2,756 | 37,908 → 2,756 |

**The part that grew with age is `mature`.** A matured bucket whose loan is not settled stays, and each one scanned every deposit every week although it had nothing to pay. There were 28 (flat) and 44 (living) of them at the end of year 5. They are now passed over until a repayment arrives. This is likely the unexplained growth of `agents.banks`. I measured rows, not time, so that is not proven.

**3.** `step` values all funds once for the prices and the fees. A price is no input of a value, and a fee takes coins of its own fund only. `short_step` values a fund afresh, since sales change it. `redeem_holdings` reads a household's units once.

**4.** `Books` holds what each bank has beside its cash, from one pass. It serves the bonus issues and the whole quarter end, where banks only pay and are paid coins. After a recapitalisation it is made anew.

**5.** The best bank is asked once per nation and week: rates come from the lent shares of past weeks, which a new deposit does not touch.

In test builds the values of 3 (fund values) and 4 and the best bank of 5 are compared with the plain way at every use.

Left out:
- Rows with 0 units: at most one row per fund and holder, 56 rows in all. Removing them would change the saved section.
- `remove_bucket`: 183,923 (flat) and 195,748 (living) deposit rows a year. It does not grow with age beyond the deposits, and the order of its swaps decides the saved order.
- `policy_room` and `choose_lender`: 4,463 and 5,086 loan rows a year for `policy_room`. Each new loan changes the input, so a stored sum would need upkeep.

## C. Wrong results

**6. `settle_loan`: could not be made to fail.** I read every caller of `reduce_loan` and `close_npc_loan`. In each one the bank's money has arrived before the loan is lowered:
- `bank_seizure.rs` 583: `distribute_sale_proceeds`, or the asserted transfer from the reserve, comes first.
- `bank_system.rs` 531: `close` pays the lender's account first and asserts it. The auction's lender is the loan's lender, and a facility held by the bank neither pays instalments nor borrows.
- Repayments go through `take_repayment`, which asserts the payment.

`moved` could then be less than `paid` only if a bank's cash were negative, and a transfer never takes more than the payer has. In the runs there were 2,466 (flat) and 2,289 (living) settlements, none short, and no group with negative cash at any week's end.

**7. Fund `buy_back`: could not be made to fail.** Households always hold at least the shares sold short:
- both short sales add the same count to the households' row and to the short table;
- `asset_markets::buy_back` and `buy_back_order` take only what is above the shorts;
- a consolidation sets both, a bonus issue multiplies both, a write-off removes both;
- the player trades with the group, never with the households' row.

The households never held fewer at any week's end of the runs. The player's cover in `shorts.rs` has the same pattern and the same answer.

**8. Worthless fund: a fault, small.** A price of 0 was read as the least price above 0, so a holder of 65,536 units or more got one coin per 65,536 units. The new test showed 3 coins leaving a fund with price 0. Such a fund now pays nothing and the units stay. The event that a redemption fell short is published as before.

## Checks

- **Five years, small set, seed 1, both starts, old code against the final code.** Events and company filings equal in all 260 weeks. At the 20 quarter ends every saved section except `agents.contracts` is byte-equal. `agents.contracts` is equal once the same clean-up is applied to both sides.
- For that comparison the old side was this branch with the two clean-up calls of items 1 and 2 taken out and items 3 to 8 absent.
- `cargo fmt --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Full default suite, once, on `8832a62c`: 3,291 passed, 0 failed, 95 skipped.

## Open

`regime_boundaries` in the intermediation state gets a row per group and change of regime, and nothing removes it (41 rows after five years in both starts). It was not in the order, so I left it.

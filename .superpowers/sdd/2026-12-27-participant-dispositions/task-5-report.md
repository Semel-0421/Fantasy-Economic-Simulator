# Task 5: Three ways to fill the treasury (G10 to G13)

Built on `4b817a9a` (Task 3 with R7). Section `agents.local_rule` stays version 1.

## Built

- `economy/state_loans.rs`: `StateLoan`, `fill_treasury`, `lend`, `repay`, `owed`, `close_week`. It replaces `give_from_purse` and `grant_from_purse` of `fiscal.rs`; `emergency.rs` fills through it too.
- **Form by the king's type:** improver `CrownGrant`, matcher a free loan, extractor a loan with the weekly rate of the state's bonds. The amount and the time are those of before.
- **Order of the purses:** the crown's coins; if they do not reach, it gives fund units back and then resells its company bonds; then the royal house, only above its keep, as a lender of its own.
- **Repayment:** after 13 weeks in a row at or above target, without arrears and not held, half of the week's excess: lenders who asked first, in each group interest before principal, split by the sums, the rest of the rounding to the first rows.
- `LocalRule` got `stable_weeks`, `short_after_king` and `loans`. New `TransferKind::CrownLoan` (tag 53), class `Debt`; it is in `only_comes_back`, in the cash tables and in the national accounts.
- A load refuses a row of an unknown nation, node or lender, a noble of another nation, a sum that is negative, empty or over the largest coin count, interest on a free loan, and two rows with one key.

## Decisions

| Point | Decision |
|---|---|
| Signatures | `fill_treasury` takes the `SimContext`, not the world: the crown's sales need the week's bond offers. `owed` takes the node tables, because only they name the royal house. |
| A stable week | counted on the excess before the king gave. A week in which he had to help is not stable, or his own coins would start the repayment. |
| `crown_granted` | counts what leaves the crown's purse, in every form. What the royal house gives is not in it. |
| `short_after_king` | set at every filling, the emergency bill's too; the week's close sets it again. |
| Interest to the crown | added to `crown_received` at the payment, since the close has read the crown's income by then. |
| `invest_flow` | is saved now (`agents.asset_markets` version 5). What the crown takes out of a fund at the close moves the premium of the next week, so a save between the two would lose it. |
| Offers of the funds (R7) | the crown gives units back at the close and before an emergency bill, after the week's offers are built. `at_desk` now sets the funds' offers after every such sale, not only after the houses' week. |
| Small loans | the weekly interest is rounded down, so a loan too small for one coin a week bears none. |

No rule of the spec was changed.

## Older tests touched

| Test | Reason |
|---|---|
| `tests/common/fiscal.rs`, `grants` | counts what the king gives in any form, `CrownLoan` beside `CrownGrant` |
| `tests/stock_market.rs` | the refused old version of `agents.asset_markets` is 4 now, was 3 |
| `tests/old_save.rs` | a comment: "below version 5" |
| Unit tests in `treasure.rs`, `local_rule.rs`, `cash_tables_tests.rs` | extended by the new kind, nothing taken out |

## Checks

- The 12 tests of `tests/state_loans.rs` ran first without the code: 22 tests of the filter run, 10 failed for the missing rule, 12 passed.
- `the_crown_sells_its_savings_before_its_house_gives` also asks for the fund's offer. Without the refresh it failed: offer 10,000, coins 9,000.
- Before R7, on `0f0beb72`: 1,124 tests of the touched code run, 1,124 passed.
- On R7, by the new order: the 12 tests of `state_loans` and those of the changed tests and units (`local_rule`, `treasure`, `cash_tables`, `old_save`, `stock_market`, `write_guard`): 83 run, 83 passed. fmt and clippy (`-D warnings`) clean.

## Not checked

- The whole suite: left to the `engine` check, as ordered.
- The full-scale data.

## For the next tasks

- **Task 6:** `asked` is saved and `repay` obeys it; nothing sets it yet. `short_after_king` is ready for G14. A noble's loan goes through `lend`.
- **Task 13 or 14 (V1):** `owed` gives the published figure: to the king's two purses, to the nobles.

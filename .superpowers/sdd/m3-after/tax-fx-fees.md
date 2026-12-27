# Order T: exchange fees of taxes and tolls paid late

Based on `origin/rust-port` at `7bca84bb`. Local branch `claude/tax-fx-fees`, pushed to `claude/eager-planck-4wbhpn` on top of order S. Model: Opus, no subagents.

## Result

Both gaps were real. (b) was wider than reported: every tax paid at a quarter opening had it too, not only that of a retained company.

| Case | Before | Now |
|---|---|---|
| Toll paid late abroad, in the weekly collection | fee never deducted | deducted once, the next week |
| Severance tax of an employed merchant, paid late abroad | fee never deducted | deducted once, the next week |
| Company tax of a retained company | deducted twice (this week and the next) | deducted once, this week |
| Company tax at the quarter opening (a refund takes the same code, not tested on its own) | deducted twice | deducted once, this week |

## Cause

The tax books of a week read every `FxFee` posting of that week from the journal. A payment made **after** that reading is missed, so `defer_tax_fx_fee` carries its fee to the next week. Tolls and severance taxes did not call it. Payments made **before** the reading (opening, retained companies) did call it, so the journal and the carried fee both counted.

## Repair

- `defer_tax_fx_fee` carries a fee only if the books of its week have been read (`settled_week` is this week). `settled_week` is now set right after the reading; before, at the end of the same settlement. No new saved field, no new save version.
- `pay_claim` (tolls) and `pay_severance_tax_arrears` call it, as company tax does.

## Read this before the review

- **One existing test was changed:** `r18_quarter_close_fx_fee_survives_reload_and_enters_the_next_jurisdiction_once`. It paid at the opening of week 13 and never closed week 13, which the game always does; so it did not see the double count. It now pays the same tax as an arrear at the end of week 14, and the fee enters the new jurisdiction in week 15. What it checks (reload, next jurisdiction, once, amount) is the same.
- **A company without any open tax period in the world:** if no taxpayer has a period, no books are read and no fee is carried. Before, such a fee was kept and could be booked the next week.
- **Older saves:** a fee that is already waiting in a save is still booked once. If it came from a payment at an opening or of a retained company, that one fee is the second deduction, as before.
- `block`, `dismiss` and two test modules of `partnership` are now visible in the crate, for the new tests only.

## Tests

Seen failing first: late toll, late severance tax, retained company (`tax/weekly/fx_fee_tests.rs`), tax paid at the opening (`tax/weekly/tests.rs`). Late company tax passed before and after.

fmt and clippy with `-D warnings`: clean. Tax, arrears, claims, own debts, partnership, custody and succession tests: 414 passed. The full default suite was not run. The effect on tax income over years was not measured.

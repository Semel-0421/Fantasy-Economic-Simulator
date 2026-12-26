# Order T2: a carried exchange fee belongs to the taxpayer of the week it was paid in

Based on `28d3c144`, merged into `claude/relaxed-rubin-2zlkts` (pushed there, no pull request). Model: Opus, no subagents.

## Result

The finding held: all three cases failed in a test first, and pass now.

| Case | Before | Now |
|---|---|---|
| 1. Facility of a yearly group pays, the group is quarterly next week | counted by the yearly books and again by the new period | yearly books only |
| 2. Merchant of company A pays, works for B (or for nobody) next week | deducted by B (or lost) | deducted once, by A |
| 3. Merchant on own account pays, is hired next week | deducted by the employer | not deducted |
| Payer that is no taxable actor (a player) | stored; the save could not be read | not stored |

## Repair

`defer_tax_fx_fee` (`tax/weekly.rs`) now asks `quarterly_taxpayer(payer, week of the payment)`. No taxpayer: nothing is carried. Otherwise the fee is stored with that company as `payer`. `recognize_tax_fx_fees` is unchanged: for a company it finds the company itself, and still drops the fee if the company has no quarterly period in the next week.

**Saved form:** unchanged, no new field, no new save version. `taxable_actor`, the accrual's actor and the undo record all take a group. The accrual now names the company as actor, not the merchant or facility that paid; only tests read that field.

**Older saves:** a fee already waiting in a save under a merchant or facility is still booked by the old rule, once.

## Did the two older call sites have the hole before `28d3c144`? (from reading the code, not tested)

- **Company tax: yes.** The payer is the debtor. After a company passes its debts to a merchant (`attach_debts`), that merchant owes the tax. Cases 2 and 3 were both open; case 3 because a merchant on its own account paid through `pay_company_tax`, which carried every fee then. A group back under yearly tax that paid an old tax had case 1.
- **Operating arrears: yes, cases 1 and 2.** The debtor is the employing group, or the merchant that took the debts over and has a job since. Case 3 was not open: this collection skips merchants on their own account.

Since `28d3c144`, case 3 cannot be reached in the game at any call site: those merchants pay before the week's books are read. The rule covers it all the same; its test makes the payment by hand.

## To log

- **A closing company loses the fee of its last week.** Closed at the opening of the next week, it has no quarterly period, so the fee is dropped, as before. A retained company keeps its period and deducts the fee.
- **A yearly group that pays itself:** no book deducts that fee. The yearly books hold the coins of facilities and merchants, not of groups. This follows the ordered rule.

## Tests

New in `tax/weekly/fx_fee_tests.rs`, each seen failing first:

- `a_fee_paid_under_the_yearly_tax_is_not_deducted_again_by_the_new_company_period` (case 1; also checks that the yearly profit holds the fee)
- `the_fee_of_an_employed_merchant_stays_with_the_company_of_that_week` (case 2; toll and severance tax, hired by B or by nobody)
- `a_company_does_not_deduct_the_fee_of_a_merchant_hired_after_it_paid` (case 3)
- `a_carried_fee_survives_a_save_and_is_deducted_once`
- `a_fee_of_a_payer_outside_the_company_tax_is_not_carried`

The five fee tests of `28d3c144` pass unchanged. fmt and clippy with `-D warnings`: clean. Lib tests of `agents::intermediation` and `agents::income_tax`: 329 passed, 0 failed, 2 ignored. The full default suite was not run.

## Five years against `28d3c144`

Seed 1, 260 weeks, small set with living history and the flat start. The merged tree without this commit equals `28d3c144` in every week.

With this commit the events of all weeks are equal, but **the world hash is not equal in every week**: 10 weeks differ in the flat world (3 to 12) and 3 in the living world (249, 253, 260). All differences are in the stored fee records:

- Flat: a facility's fee of week 3 (314 coins) is now stored under its company, `Group(80)` instead of `Facility(196)`. The deduction has the same company, period, week and amount; the difference goes when the quarter's entries are cleared.
- Living: fees that groups 4 and 82 paid while under no company tax are no longer stored. Before, those of weeks 249 and 253 were stored and dropped a week later.

All tax entries of an exchange fee (1,129 living, 1,023 flat) are equal apart from the actor. None of the three cases led to another deduction in these two runs.

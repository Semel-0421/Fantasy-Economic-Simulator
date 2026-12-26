# Order W7: overdue interest on loans, bills and company bonds

Branch `claude/insurance-claims-later`, on top of the W5 repairs (`ca417d26`). Code: `912a6f36`. Design: `2026-12-26-overdue-interest-design.md`, sections 1 to 5. Model: Opus, no subagents.

## What changed

1. **Loans keep their rate.** `agents.loans` and `agents.npc_loans` are at version 3 with the column `rate`, the lender's yearly rate of the day. `TakeLoan` and `bank_npc::lend` set it. The validator refuses a rate below 0.
   **Older saves:** a loan of version 2 takes its lender's loan rate of the week it is loaded (`rate_older_loans`), and the next save holds that rate. An old save does not say which player loans were free covers of a short sale, so those take the rate too.
2. **Late instalments grow** (`grow_overdue`, `private_banks/lender.rs`). At the head of the week's service, before the new instalment, one week of the loan's rate on what is due and unpaid is added to the balance, the interest and what is due. The formula is `BondRate::weekly`. For a facility it also runs while the bank holds it for auction; no new instalment falls due there, as before. The write-off takes the row and ends it; the loss booked is the principal only, as before.
3. **Bills** (`grow_overdue`, `credit/secured.rs`). The code fits the row. From the week after its date, `discount / term` of all that is owed is added to the balance and to the face. The face goes along because the code reads the interest of a bill as face less advance, so the growth is paid as `Interest`. No new field and no new save version.
4. **Company bonds** (`service_bond`): the week's interest runs on the face and the unpaid interest. The default at 26 weeks is unchanged.

## Read this before the review

- **A guarantor pays at the date itself**, so at that moment nothing has run up. The holder gets the face, and the bill grows from the next week for the guarantor.
- **The growth is the bank's own claim** (`capital_part`), also on a loan made from time deposits: the depositors get what they were promised and no more (design, section 3).
- **The bill's rate is read from the config**, as the bonds' rate is. If the discount in the data changes, older bills that are late follow it.
- **The free loan to cover a short sale** has rate 0. If it joins a loan with a rate, the joint rate is lowered so that the free part adds no interest.
- **Rounding down:** at 10 % a year, less than 520 coins due bears nothing in a week.
- **A bill written off** books its whole balance as lost, so the growth is in that figure, as the discount already was. For loans only principal is.
- **Income tax:** a payment on a loan, interest included, lowers no taxable profit of a facility or merchant today. The late interest is treated the same.

## Tests

Seven new tests failed first for the missing rule: a missed instalment of the player and of a facility (the lender's rate is changed in between, the loan's is not), the growth at the auction and its end, the older save, the bill taken over by its guarantor, the bill without a guarantor, the coupon up to the default. Two tests of loans paid on time passed before and after. One more, on the free loan that joins another, was written after the code. The loan and coupon tests check every week that no coin is made or lost; the bill tests check the payments and the guarantee reserve.

`share_capital.rs` built a loan row column by column; it now uses `add`.

## Five years, small set, seed 1

Against a build of `ca417d26`. The coin gap is 0 on every continent in all four runs.

| | Flat start, before | Flat, W7 | Living start, before | Living, W7 |
|---|---|---|---|---|
| Loans late at least once | 196 | 202 | 258 | 224 |
| Weeks a loan was late | 8,151 | 8,337 | 5,033 | 5,014 |
| Interest added to loans | 0 | 133,979 | 0 | 81,712 |
| of it while waiting at auction | 0 | 130,664 | 0 | 78,399 |
| Bills drawn / late | 20 / 0 | 16 / 0 | 9 / 0 | 12 / 0 |
| Company bonds with an unpaid coupon | 525 | 469 | 595 | 812 |
| Interest added to coupons | 0 | 19,897 | 0 | 41,066 |
| Seizures | 80 | 96 | 62 | 63 |
| Borrowers seized | 65 | 76 | 58 | 57 |

A debt that is paid up and late again counts twice. Bills were never late, so only the tests cover that rule.

**Seized who was not before:** 19 borrowers on the flat start (4 facilities, 15 merchants; 8 were seized only before) and 13 on the living start (8 and 5; 14 only before). The seizures are the same up to week 69 (the first 40) and week 126 (the first 19). After that the two games differ in much more than the interest, so these numbers do not show that the interest caused a seizure. One seed is too little for a trend.

**For the balancing:** about 97 % of the interest arises while a facility waits at auction, often for months, because no bidder has the coins. How much of it is ever paid was not measured.

## Checks

fmt and clippy with `-D warnings`: clean. The full default suite, W5 repairs included: 3,320 passed, 0 failed, 95 skipped. No golden records, no bench, no run over five years.

# Repairs of the late insurance claims (W5, parts 0 and 1)

Branch `claude/insurance-claims-later` with `origin/rust-port` (`7b0ae8d0`) merged in. Code: `728a82ea`. Model: Opus, no subagents. Every new test failed first for the fault it names.

## Part 0

1. **A rest that cannot be converted.** `pay_insurance_claim` writes a claim debt off when it buys the insured no coin: one `WriteOff`, no coin moves. The test is on the principal that is left after the fee, because that is what is converted; with a small rate, a debt just at the limit would otherwise stay for ever. A rest that a payment leaves is written off a week later, if it still buys nothing. A debt of 1 in the same currency is paid.
2. **Fee bearer.** The collection uses `FeePayer::Payer` with `principal_within`, as the payment at once does, and the debt falls by `source + fee`. `principal_within` moved from `job_coins.rs` to `exchange.rs`, so both use one function. Tests: the same raid abroad (rate 0.7, fee 5 %), paid at once and paid a week later, gives the insured the same coins and the insurer the same debit (before: 9,526 against 9,550); an insured abroad with -100 coins is paid (before: panic).
3. **A claim owed by a company.** Served instead of forbidden, because that is two small edits and needs no check at creation or load:
   - `paid_by_rank` leaves out claims as it leaves out tolls, so the weekly collection pays them for a retained company.
   - `pay_own_debt` pays a claim that a merchant row took over from a company, as `TransferKind::Claim`. A row that works for a company is served by the weekly collection. At a bankruptcy the claim has the rank of clients.

## Part 1

**Change:** claims are collected at the head of `settle_weekly_company_tax`, before the week's tax books are read (`collect_claims`). Tolls and taxes are collected after it, as before (`collect_arrears`). Both are the same collection with another choice of debts.

**Why this one:** the payment is then an ordinary posting of the week, and the existing reading books it once, also in the last week of a quarter. Booking it after the collection would miss the profit of the week and of a closing quarter, both already summed. Moving the whole collection forward would deduct tolls twice, because a toll is deducted when it accrues.

**The insurer's side:** a claim is no deduction for the insurer, at once or late. Its exchange fee is read from the same week's postings, once. Guilds and households are not under the company tax today.

**Test:** a claim of 100 paid at once in week 11, or a week late in week 12, the last of the quarter: one `InsuranceIncome` entry and the same quarterly profit.

**Side effect:** claims are now paid before all tolls and taxes of the week, so an insured can use the coins for its own arrears in the same week. The statutory interest (W8) on claims belongs before `collect_claims`.

## The other kinds paid by `collect_arrears`

| Kind | Income or deduction | Exchange fee when paid in another currency |
|---|---|---|
| Toll | deducted when it accrues; no gap | **gap:** never deducted (`arrears.rs`, `pay_claim`, the toll arms) |
| Severance tax | no deduction; no gap | **gap:** the same (`income_tax.rs`, `pay_severance_tax_arrears`), if the row works for a taxed company |
| Company tax, refund | neither; no gap | carried to the next week by `defer_tax_fx_fee`; no gap |

Not repaired: it is a missing deduction, not missing income, and `defer_tax_fx_fee` keeps only the last fee of a payment, while a company's toll may be paid by several rows.

**One more point, read in the code and not tested:** `finish:retained_companies` pays company tax before the books are read and also calls `defer_tax_fx_fee` (`custody/payment.rs`, `settle_debts`). The fee is then read as a posting of this week and carried to the next one, so a retained company may deduct it twice.

## Checks

fmt and clippy with `-D warnings`: clean. All library tests of `fes-sim` and the integration tests on insurance, tax, exits, carriage, travel and saves: 1,571 passed, 0 failed. The full default suite and the five-year runs come at the end of part 2.

## Addition after the second review: a claim without an exchange rate

`pay_insurance_claim` returns 0 at a rate of 0 or less: nothing is paid or written off, and the claim waits. The write-off stays for a positive rate at which the rest buys no coin.

Tests (`arrears/claim_tests.rs`):
- `a_claim_without_a_rate_waits_until_the_rate_is_back` failed before the guard.
- `an_insurer_without_coins_still_owes_the_claim` and `a_claim_abroad_waits_for_the_reserve_of_the_other_currency` passed before it, as the code already did this. Both fail if an unpaid claim is written off (tried and undone).

- **`quote_payment`** refuses a rate of 0 or less between two currencies: `source_capacity` is then 0, so there is no fill. In one currency it does not read the rate.
- **A loaded save** with an exchange rate of 0, or below, is not refused: nothing checks `CurrencyState`. Tried with 0 and -7: both load, and the next week's `CurrencySystem` sets the rate again. Nothing changed here.

While the rate is 0, the insured's statement shows the claim at 0, as it converts at that rate; the debt itself stays whole.

Checks: fmt and clippy clean; 145 tests of arrears, claims and the weekly tax passed.

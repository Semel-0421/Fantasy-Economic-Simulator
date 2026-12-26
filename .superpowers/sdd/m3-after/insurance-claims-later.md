# Unpaid insurance claims are paid later (W5, row D5)

Branch `claude/insurance-claims-later`, on the tip of `claude/blind-repairs-c`. Commit `8e9fe91c`. Model: Opus, no subagents.

## What it does now

- **Debt.** What the insurer cannot pay of a claim is a debt of a new kind, `DebtKind::Claim`, in the insurer's currency, with its week. Merchants (`job_trip.rs`) and the player (`settle_trip_claim`) make the same debt.
- **Payment.** `collect_arrears` pays it from the insurer's own coins, oldest first, as `TransferKind::Claim`. An insured abroad bears the exchange fee, as when a claim is paid at once. A guild's members are not asked for coins.
- **Statements.** `claims_due` is the sum of the insurer's open claim debts; the insured group holds the same amount in `receivables`. A debt inside one group shows on neither side, as with storage fees. The D2 repair stands; both kinds use one helper.
- **End.** A closed group's open claims are written off with its other debts, one `WriteOff` per creditor and currency. The live place is `write_off_liquidation_debts` (`hiring/succession.rs`); `write_off_operating_arrears`, named in the order, has no caller outside tests. Today only companies close, never a guild, so no insurer reaches this yet.

## Answers

- **The insured ends.** As the debt table does for every creditor: a company cannot close while a debt is owed to it (`holds_receivables`), and a facility neither (`has_open_claim`). It waits until it is paid. A bankrupt merchant's claim stays with its row and is paid to the row after its restart; the estate does not get it. **New effect:** a poor guild can now delay the closing of a company or facility it owes.
- **Save.** The layout and the version (15) stay. An older save loads; its old running total stands in the filings already made and is dropped at the next filing. An older build refuses a save that holds a claim debt (`InvalidLength`).
- **Step of the week.** `finish:company_tax`, after all trips of the week. Only debts of earlier weeks are paid, so a new one waits one week.
- **Households as insurer.** 8 of 36 nodes have no guild, but in both runs all 366 premiums and all claim payments were with guilds: 0 cases.
- **What the player sees.** No view names the money owed to them. The trip's event shows the refund paid at once; `claims_due` in the guild's statement, seen by contact, is the total for all insured.
- **Weekly growth (W8).** It belongs before the collection: at the start of `collect_arrears` for the kinds paid there. Retained companies (`finish:retained_companies`) and merchants on their own account (in the merchant step) pay earlier in the week, so one step for the whole table must run before those.

## Five years, small set, seed 1

Open claim debts at each year's end (count, sum, oldest in weeks):

| Year | Plain start | Living start |
|---|---|---|
| 1 | 0 | 1, 196,590, 50 |
| 2 | 0 | 1, 155,924, 102 |
| 3 | 1, 389,809, 33 | 2, 936,218, 154 |
| 4 | 2, 944,976, 85 | 2, 1,183,396, 60 |
| 5 | 5, 1,193,740, 137 | 2, 732,426, 112 |

Built with debug assertions and the `testing` checks: none failed. Coins against the coin supply, every week and currency: no difference. Six weeks brought new unpaid claims in the plain run and three in the living run.

## For the lead

1. **Tax.** A claim paid at once is insurance income of the insured. One paid later is not: the week's tax books are closed just before `collect_arrears`, and nothing books it at the accrual. Read in the code (`tax/weekly.rs`, `tax_books/postings.rs`), not tested, not changed: the tax files are outside this order.
2. **A guild without income owes for years.** Guild 50 in the plain run holds 0 coins from week 122 on. Its only income is premiums; when they come (weeks 125, 133, 134 and 257 in the samples taken), what the week leaves goes to the claims at once. In a node with no insured trips nothing comes in, so the debt stays. The rule works as ordered; whether a guild should keep a reserve is a question of balance.

## Checks

- Tests first: seven new ones failed, then passed (the four of the order, the merchant's debt, households as insurer, an insured abroad). Two older tests held the running total and were changed: `disclosure_tests.rs` and `fraud_history.rs`.
- fmt and clippy with `-D warnings`: clean.
- Default suite once: 3,301 passed, 0 failed, 95 skipped (ignored by default).

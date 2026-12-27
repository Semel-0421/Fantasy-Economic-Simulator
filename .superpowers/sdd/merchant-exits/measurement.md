# Merchant exits: measurement

`engine/fes-sim/examples/merchant_exits_report.rs` on `data/free`. A report, not a gate.

**The plan's run of 86 weeks was not made.** The builder's brief forbids a multi-year run, and 86 weeks on top of the 26 weeks of prehistory pass two years. The tables below are 27 weeks, two openings. The full run, about four minutes for both seeds with the build:

```bash
cd engine && cargo run --release -p fes-sim --all-features --example merchant_exits_report -- --seeds 1,2 --weeks 86
```

## 27 weeks (to week 53)

"Before" is the base `2a1840d1`, counted by a throwaway example over the same weeks. There a row was tried in each week that its cash had been below zero for 5 weeks or more.

| Figure | Seed 1 before | Seed 1 after | Seed 2 before | Seed 2 after |
|---|---|---|---|---|
| Rows at 0 coins or below, of 128 | 69 | 48 | 69 | 51 |
| Bankruptcies tried, row-weeks | 47 | 5 | 106 | 4 |
| Bankruptcies completed | 0 | 17 (own debt) | 0 | 19 (own debt) |
| Longest wait, weeks | 13 | 2 | 52 | 1 |
| Dormant rows now, most; row-weeks | | 8, 8; 193 | | 7, 7; 177 |
| Estates now, most | | 9, 10 | | 12, 12 |
| Estate lots now, most | | 16, 67 | | 23, 51 |
| Written off, operating debts: households | | 2523 | | 4579 |
| Written off, operating debts: treasury | | 4256 | | 3801 |
| Written off, loans and bills: lender | | 359 | | 1028 |
| Recovered by estates | | 5407 | | 6851 |
| Dismissals | | none | | 2 (loss) |
| Calls on partners' own coins | | 6 | | 14 |
| Distributions | | 327696 | | 310625 |
| Working shares (all carriers) | | 435932 | | 398171 |

Completed bankruptcies, dormant weeks and all sums count from the start of the world, prehistory included; tries and waits count the 27 weeks watched. Sums add coins of different currencies. The world has no trading company, so all company figures are of carriers.

## What must hold (design 11)

The example checks these each week and prints each violation. In both runs: **none**.

| Rule | How it is checked |
|---|---|
| No bankruptcy waits longer than its limit | A standing row on the list for more than `exit_wait_weeks` + 1 weeks |
| No loan or recourse bill is older than its limit and the waits | Past its limit by more than a quarter, `exit_wait_weeks` and a week |
| No stepped member at a market is below W while its company can pay | `plan_top_ups` at the end of the week is empty |
| After an opening no company keeps profit, or coins for a capital debt or for F, that it could pay | `unpaid_after_opening`, right after the opening |
| Every member has an account | `members_without_account` |

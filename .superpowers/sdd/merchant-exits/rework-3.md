# Merchant exits design: answers to the third review (Order 3)

Design: `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` and `.ko.md`. Model: `Docs/superpowers/specs/2026-12-23-merchant-exits-model.py`. Section numbers are those of the design; code paths are under `engine/fes-sim/src/agents/intermediation/` unless named otherwise. Every finding was checked first, in the code or by recomputing its example.

## Must fix

| # | Result | Evidence | Answer |
|---|---|---|---|
| N1 | Taken, as an equivalent | The example recomputes: K* of R1 is 0 and E is 650 after the payout. | X per row is saved, but it is set only when a payout lands: `X = max(0, K* − N)`, and `K* = min(K, max(0, N + X))` (5.3). A, P, L and the ceiling keep their formulas. Example 13: E = 600, K* = 50 each, and the same after the next opening. Why not at every settlement: see below. |
| N2 | Taken | K* contains F through N. | A member without a stake is settled like a partner with C = 0; F ends (5.8 steps 3 and 4). Example 12, second part: 100, not 140. |
| N3 | Taken | `free coins` deducted neither deposits nor tax due. | New term **payable coins** = free coins − deposits received − tax not yet assessed (5.5). F, leavers, capital debts and profit are paid from these only. Example 14. |
| N4 | Taken | `hiring/succession.rs:728` returns false while a receivable is open; `hiring/lifecycle.rs:905-918` finishes the exit of a forced row and then retains the company; `succession.rs:699-719` later gives title and coins to the row. | Debts and goods stay together in the retained company, which pays first. Both pass in one step at the final closure, to the row or, if it went bankrupt since, to its estate (5.8). Example 15. |

**N1, why X is set at the payout.** If X is raised at every settlement, an opening between a loss and its recovery changes who bears the loss. A row with A = 100, K = 100 and no coins has lost 200. The review's rule moves 100 from A to X. The row then earns 100: K* = 100, and the company's 100 stay lost. Without an opening in between, the same row has K* = 0 and the company has its 100 back, as "a loss falls on K first" (M2) asks. With X set only at a payout both cases give K* = 0. One case is left: when a payout lands on a row that has also lost own capital, a later recovery restores the own capital before the older hole. Removing that needs one more saved figure; the design states and accepts it.

## Should fix

| # | Result | Evidence | Answer |
|---|---|---|---|
| T1 | Taken | 5.8 step 1 and 5.4 disagreed. | 5.8 step 1 is `min(A, max(0, coins − K*))`; A13 says K*. |
| T2 | Changed | The example recomputes: R2 would be liable for 60. | An older capital debt never passes as a liability. But if it simply ended, the successor would keep the company's cart or goods for nothing. So it counts at most at what the property brings, vehicles at the dealer's bid; the successor pays that much for what it keeps, and the rest ends as the former partner's loss (5.8). Example 16: R2 keeps the worth of its own 80, R1 gets 40. |
| T3 | Taken | One pass left F open beside coins paid in later. | Settlement has two passes (5.6), and open F is paid first in 5.7. While F is open, payable coins are 0, so nothing is distributable; a separate deduction is not needed. |
| T4 | Taken | `carriage/dispatch.rs:343-358`, `carriage/market_load.rs:296-306`: both move freight into escrow. | Both are in the caller list of 5.4, "changes Z only". |
| T5 | Taken | `../labor_market.rs:62-65`: levy, then the employment update at quarter end. | The new rate in that week is stated and accepted (5.9, 8). |

## The five undefined points

| Point | Settled |
|---|---|
| Currency and rate | S, S0, E, G and C in the company's currency; each row's part is converted once, at the rate of the moment; stakes are not revalued (5.3). |
| When a retained company's debts pass | At its final closure, with its goods (5.8). |
| Record kind of what a member without a stake is owed | A capital debt, like a partner's (5.8, 10). |
| "The fee lowers A" when A = 0 | What A does not cover is added to F, so the company bears it (10). |
| Rounding | One split function for calls, payouts and C: largest remainder, row order for ties (5.3). |

**A28** is marked [User 12-23]; "To confirm" and its paragraph in section 14 are gone.

## Faults the script found in the design

1. **A payout made new distributable coins.** Coins paid to a row lower what it lacks to W, which 5.7 had deducted before the payout. So coins above ΣS stayed in the company after an opening. Now B counts that lack after the payout (5.7).
2. **A debt taken over by a leaver gave another row a false profit.** When the debt is tagged with a row that stays, its D fell and its A did not rise, so its K* and P rose for nothing (seed 1595: 22 coins). Now such a debt counts for that row as paid by the company (5.4, 5.8).

Building the model also showed two gaps, now closed in the text: a capital debt paid to a row that is a member again would have been shared as profit (it raises K like a payout, 5.4), and a row could be hired while its retained company was still open (not allowed, 5.8).

Other failures on the way were mistakes in the script and were corrected there. One check of my own was dropped: that a payer of a call never loses part of a **profit** when others pay more. Profit follows S by decision. Your assertion, on the part of a **deficit**, stands as you gave it.

## Figures

5.3 has one table: name, formula, saved or derived, who changes it and when. Saved: S, S0, A, K, F, X and the share. N, K*, P, L, h, W, D, Z, E, G and C are derived. A and F could be one signed figure. That was not done: the ceiling on A would then count freight already received, which changes a result, and a saved figure could be below zero.

## Printed output of the script

About 20 to 30 seconds here.

```
worked examples: 18 recomputed, every stated sum holds
section 9: 20 states, 13 start weeks each, all left in time
random sequences: 6000 of 40 steps, seeds 0 to 5999
  ok in  5990 sequences: K* lies between 0 and K
  ok in   433 sequences: a bankrupt pays with its last coin before a debt ends
  ok in  6000 sequences: a call changes neither P nor E - sum of S
  ok in   591 sequences: a capital debt paid leaves E as it was
  ok in   700 sequences: a closed company leaves nothing behind
  ok in  5990 sequences: a company always has a partner
  ok in  2207 sequences: a debt stays open only when no coin is left
  ok in  2695 sequences: a delivered vehicle is no loss of the row
  ok in  4399 sequences: a leaver gets C + K* and nothing twice
  ok in  4040 sequences: a leaver takes nothing from those who stay
  ok in  5943 sequences: a member below W is topped up while there are coins and room
  ok in  2806 sequences: a payout changes the form of what a partner owns, not the sum
  ok in   203 sequences: a retained company pays first, and goods and debts pass together
  ok in  5948 sequences: a settlement gives a row its working share and nothing else
  ok in    48 sequences: a successor loses nothing to a debt older than its takeover
  ok in  4329 sequences: coins + F = A + K + D after a positive profit
  ok in  6000 sequences: coins are conserved
  ok in  6000 sequences: every debt is paid, open or written off, once
  ok in  6000 sequences: no balance and no saved figure below zero
  ok in  5838 sequences: no distributable coins above the sum of stakes after an opening
  ok in  5838 sequences: no open F beside payable coins after an opening
  ok in  5838 sequences: no open capital debt beside distributable coins after an opening
  ok in  4543 sequences: no payment out of deposits, tax due or wages
  ok in  2832 sequences: own money paid to a member stays its own
  ok in  5943 sequences: the levy takes own capital only
  ok in  5990 sequences: the parts C add up to E
  ok in  5796 sequences: who paid a call bears no larger part of a deficit
events in those sequences:
   5415 aside
    433 bankruptcy of a former member
     78 capital debt older than a takeover at closure
      2 claim of a leaver set off
    286 closure with a deficit
    439 closure without a deficit
    552 company retained
   5398 cost
   5367 debt
   5387 deposit
   2537 deposit refunded
    237 dismissal at the limit
   5375 freight
   5392 loan
   4314 member leaves with a stake
   1504 member leaves without a stake
   5948 opening
   5942 outside
    905 paid hire
   5426 prices
    203 retained company closes
   5997 trade
   5410 vehicle
    508 vehicle above A
   5994 week
one rule removed at a time, the checks must fail:
  fails as it must (seed 6, own money paid to a member stays its own): N1: the loss carried when a payout lands
  fails as it must (seed 166, a leaver gets C + K* and nothing twice): N2: F ends when a member without a stake leaves
  fails as it must (seed 0, no payment out of deposits, tax due or wages): N3: deposits and tax due are not paid out
  fails as it must (seed 22, a successor loses nothing to a debt older than its takeover): T2: an old capital debt counts at most at what the property brings
  fails as it must (seed 15, no open F beside payable coins after an opening): T3: rows pay in before the company pays out
  fails as it must (seed 6, no distributable coins above the sum of stakes after an opening): the payout counts what rows lack to W after it
  fails as it must (seed 1595, a leaver takes nothing from those who stay): a tagged debt that a leaver takes over raises A
  fails as it must (seed 7, a debt stays open only when no coin is left): M1: a call reaches unshared coins
  fails as it must (seed 27, who paid a call bears no larger part of a deficit): M3: a deficit is shared by S0
```

## What the script does not cover

- More than one currency, so also the exchange fee, the call across currencies and the rounding of a conversion.
- Relocation, old saves, generation change, and a company that changes its kind.
- The spin-off claim, aggregate mode, storage, guarantors, bills as such (a bill is a loan here), custody and contracts. A retained company is freed by a random event.
- Several companies competing for the same rows, and the real order of weekly steps across systems.
- Section 9: 20 start states run in a small model of waits and limits, which holds only the rules of 5.8 and 6. The top-up in the same week, a company without a partner, coins and capital debts left in a company, and a retained company are covered by the random sequences instead. Transfer or hire out of dormancy is not run.
- N4 has no removed-rule run; example 15 tests it. A leaver's own claim on the company is set off in only 2 of the sequences.
- Prices and bids are random numbers, so the script says nothing about how often a case occurs or whether the placeholder values are good.

No engine build or test was run; no engine code changed.

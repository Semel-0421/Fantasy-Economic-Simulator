VERDICT: REVISE

Read at `origin/claude/merchant-exits-design` (f44dbec2). The must-fixes of review 2 are really in the text. Four new money faults remain; each has a small correction. Code paths are under `agents/intermediation/` unless named otherwise.

## Must fix before approval

**N1. A payout is swallowed by a loss the partners have already borne (5.3, 5.7).** K* is capped by `coins + F + Z + lots − A − D`. If a row carries a loss beyond K, a distribution raises K but not K*.
- *Example:* S = 300 each, company 500. R1: A = 150, coins 100, K = 0 (lost 50). R2: A = 100, coins 100. G = 100, so each is paid 50. R1 now has K = 50, coins 150, **K\* = 0**; R2 has K* = 50. E is 650, not 600.
- The next settlement takes R1's 50 back as capital. After the next payout (25 each) R1 owns 25 and R2 75, at equal stakes.
- It breaks section 11: "no company holds distributable coins above ΣS … after an opening".
- *Fix:* save X per row, the loss carried beyond K. At settlement move `max(0, −(coins + F + Z + lots − A − D))` from A to X. Subtract X in P, add it in L, count A + X against the ceiling. A positive P first moves X back to A. Then E = 600 and K* = 50 each.

**N2. A leaving member without a stake gets F twice (5.8 step 4).** "What it still holds is priced without its K*", and "F still open is a debt of the company to it". K* already contains F.
- *Example (12 continued):* A = 0, K = 100, F = 40, coins 60, cart 100, company 0. It holds 160, priced at 160 − 100 = 60. It pays 60 and keeps a claim of 40: 140 instead of 100.
- *Fix:* compare K* with h, as for a partner with C = 0. The company owes a shortfall; only an excess is priced; F ends.

**N3. A leaver can be paid from a buyer's deposit and from tax due (5.5, 5.8 step 3).** 5.5 says a deposit "is never paid out (5.7)". But 5.8 pays "from free coins", which deduct neither deposits nor unassessed tax.
- *Example:* S = 100 each. The company has 80, all deposit. R2 has A = 200 in lots, R1 nothing. E = 200, C1 = 100. R1 takes the 80 and is free of company debts; the refund falls on R2.
- *Fix:* in 5.8 pay from free coins − deposits received − tax not yet assessed.

**N4. `retain_estate` separates debts from assets (5.8).** The company closes "as today (… else `retain_estate`)" and unpaid debts "pass to it"; the text does not say when.
- Closing fails while, for example, a receivable is open (`hiring/succession.rs:728`). A forced row leaves anyway (`hiring/lifecycle.rs:916-918`). A later retry gives lots and coins to the row (`succession.rs:699-719`).
- *Example:* lots 100, wages owed 100. If the debt passes at once, the row goes bankrupt and the wages are written off; later the row gets the lots.
- *Fix:* debts stay with the retained company, which pays them first, and pass only when it finally closes. If the row went bankrupt meanwhile, the remainder goes to its estate.

## Should fix

**T1. Old formula in 5.8 step 1.** `min(A, coins)` contradicts 5.4, `min(A, max(0, coins − K*))`. It takes a member's own coins while A stands in lots. Use the 5.4 formula. A13's "own capital K" should be K*.

**T2. The successor partner can take over a loss (5.8, choice 1).** Vehicles count at book.
- *Example:* the only asset is a cart at book 100, held by hire R2 (K = 80). R1 leaves with a capital debt of 100. The cart brings 40; R2 is liable for the other 60.
- *Fix:* a capital debt existing at the takeover never passes to the successor; the rest ends as the former partner's loss.

**T3. F is settled in one pass (5.6).** R1 may stay unpaid because R2 pays in later, and 5.7 then pays profit while F is owed. Take all row-to-company movements first; deduct open F from distributable coins.

**T4. The caller list is still short (5.4).** Freight into escrow is missing: `carriage/dispatch.rs:343-358`, `carriage/market_load.rs:296-306`. It changes Z only.

**T5. The levy's rate changes with its place (5.9, 8).** `labor_market.rs` levies, then updates employment at quarter end; in step 7 that week reads the new rate. Save the old rate or accept it.

## Answers

**1. Review 2.** In the text: M1 (5.4 step 3), M2 (5.3), M3 (5.3, 5.8), M4 (5.7, 5.8, 6.1, 6.4, 9), M5 (6.1, 8), M6 (4), S4 (6.2, 9), S5 (5.4, 5.7, 5.8), S6 (5.3). Partly: S1 and S2 (in E, not in coins paid to a leaver: N3), S3 (lots, not vehicles: T2), S7 (T4), S8 (fails in N2).

Examples 1–12, 5.9 and both of 6.7 recompute exactly. Coins are conserved; no balance or saved figure is below zero (E and C may be, by design).

**2. Figures.**
- S: stake with calls; S0: without. A: company capital in the row. K: nominal own capital. Z: coins set aside. D: row debts plus tagged company debts.
- F: money the company holds from the row, unsettled.
- K* = min(K, max(0, coins + F + Z + lots − A − D)).
- P = coins + F − A − K − D. L = A + D − F − coins − Z − lots at cost.
- E = assets − debts − K* − deposits − pending tax. G = E − ΣS.
- B = min(max(0, G), distributable). C = S + G by S, or by S0 if negative.

Disagreements: T1, N2, N3. Neither defined nor saved: the carried loss (N1).

Sequences:
- **(a)** R1: S 200, A 100, K 100, coins 120. R2: S 100, A 100, coins 100. Debts 250. The call takes 200 of capital and R1's last 20: S1 = 220, K = 80, K* = 0. The company then earns 130 elsewhere, pays the last 30 and tops R1 up by 100; R1 earns 150. K* = 115, E = 135, G = −185: C1 = 96.7, C2 = 38.3. R1 leaves with 211.7, R2 keeps 38.3. Fair.
- **(b)** S0 = 100 each. R1 is called for 50, then 30; 250 stays unpaid. C1 = −85, C2 = −165. Each bears 165. Fair.
- **(c)** N2: 140 instead of 100. Not fair.

**3. Choices.** (1) Successor: books balance; needs T2. (2) Deposit for a top-up: sound (E unchanged); needs N3. (3) K* in the levy base: sound.

**4. Amendments.** A18–A23, A26 and A29: quotes verbatim (A22 differs in apostrophe style only), rules match the body.

**5. Order.** Sound except N3 and T5. The levy must move: today it runs before `finish_turn` collects tax and arrears (`pipeline.rs`).

**6. Ready for a planner after N1–N4.** Still undefined:
1. Currency and rate of E, ΣS and C when rows and company differ (5.3).
2. When a retained company's debts pass (5.8, N4).
3. Record kind of F owed to a member without a stake (10).
4. "The fee lowers A" when A = 0 (10).
5. Rounding of a partner's part in a call (5.4 step 4).

## Not checked

No engine build or run. Not traced: aggregate carriage, foreign estates, relocation of stakes, player rows, the Korean copy. My script uses one currency; N1's fix was recomputed for one payout only.

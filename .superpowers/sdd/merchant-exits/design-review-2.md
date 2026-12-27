VERDICT: REVISE

Read at `origin/claude/merchant-exits-design` (14977ff4). Code paths are under `engine/fes-sim/src/agents/`. The structure and the worked examples are sound. M1–M5 fail on sequences the examples do not cover; each has a small fix.

## Must fix before approval

**M1. A call cannot reach a row's unshared profit (5.4).** Steps 2 and 3 reach at most A + K.
- *Example:* A = 100, K = 0, coins 160. The company has 0 and owes wages of 160. Step 2 takes 100 and step 3 takes 0. 60 stays unpaid while the row holds 60.
- Today the full 160 is paid (`intermediation/hiring.rs:106-112`).
- *Fix:* between steps 2 and 3, take `coins − A − K` and add it to F ("money the company holds from this row"). P is unchanged and 5.6 settles it. Also write `max(0, coins − K)` in step 2.

**M2. E subtracts K that a loss has already consumed (5.3, 5.8).** 5.8 says a loss falls on K first, but E uses the full K.
- *Example:* S = 100 each, company 100. R1: A = 0, K = 300, coins 300. R2: A = 100, coins 100. E = 200. R1 loses 200 of its own coins, so E = 100 + (100 − 300) + 100 = 0. R2 leaves with C = 0 and loses its whole stake to R1's loss.
- *Fix:* in E use `K* = min(K, max(0, coins + F + lots at cost − A − D))`. E then stays 200 and R2 gets 100. Example 6 already assumes this.

**M3. A call makes the payer bear more of the remaining loss (5.4, 5.8).** Raising S keeps `E − ΣS` unchanged, so the books balance. But C = E × S/ΣS then uses the raised S as the loss ratio.
- *Example:* S = 100 each, debts 200, no assets, only R1 has K = 80. After the call S = 180 and 100, E = −120. R1 owes 77 more and R2 owes 43. R1 bears 157 of 200 instead of 100.
- *Fix:* save the stake without calls (S0). When E < ΣS, `C = S + (E − ΣS) × S0/ΣS0`. This gives −20 and −100, so each bears 100. Profit is still paid by S.

**M4. The capital debt has no end (5.7, 5.8, 6.4, 9).**
- It is paid out of B, and B is 0 while E ≤ ΣS. A company with coins but no surplus never pays it.
- At closure it can pass to the last partner. It then has no rank in 6.4, no trigger in 6.1 and no row in section 9.
- *Fix:* pay it from distributable coins before computing B. Rank it below ⑦. Add it to 6.1 and 9.

**M5. A row that can pay is made bankrupt (6.1, 8).** Old debts are collected in step 6, but bankruptcy runs in step 2.
- *Example:* a row travels five weeks without coins, owes 50 of upkeep, arrives and sells for 500 in step 1. In step 2 its oldest debt is at the limit, so its cart is sold off.
- *Fix:* collect the row's own debts after it acts, before the test in step 2.

**M6. Section 4 is not "the complete list".** All 17 quotes exist verbatim (script check). Missing or wrong:
- **P5**, listed as "not amended": "keep each debt and collateral attached to its original legal debtor". 5.8 moves company debts to a leaving partner.
- **V06**: dismissal follows unpaid wages only. 5.8 adds three causes.
- `SYS_MERCHANTS.md:28` **[Confirmed]**: a bankrupt "is replaced by a new group". Dormancy changes this.
- `SYS_MERCHANTS.md:51-52`: bankrupt "after 5 weeks below zero". Debt age replaces it.
- `SYS_MERCHANTS.md:64`, `SYS_BANKING.md:231`: a bankrupt group "leaves its loan unpaid".
- **A5 contradicts 6.4:** A5 keeps V44 (row, then group) for own-account rows at ①–⑤; 6.4 pays the row's tax from the row only.

## Should fix

**S1. Deposits and escrow are missing from E, P and L.** A trading company is the contract party (`contract_system/signing.rs:82-84`), so a buyer's deposit enters its coins. It is `prepaid`, not a debt, until the contract closes (`contract_system/supply_week.rs:586-619`).
- *Example:* a deposit of 80 raises E − ΣS by 80 and can be paid out as profit.
- *Fix:* subtract deposits received. Add deposits paid, bonds and order reserves at face.

**S2. Quarter tax is assessed after partners leave (8).** Exits run at steps 3–4. A continuing company's assessment runs later (`intermediation/hiring/lifecycle.rs:341-345`). "Tax accrued so far" is not a saved debt then, so a leaver escapes its part.
- *Fix:* assess before computing C, or deduct the pending quarter's tax.

**S3. Lots at cost can be gamed.** A partner owing 50 may hand over lots that cost 50 and are worth 10. Dead stock also inflates every leaver's C.
- *Fix:* use the lower of cost and home-market value in C and in set-offs.

**S4. "Travelling: already finite" is false.** `merchants/job.rs:551-555` keeps a trip pending "until the shelf fits".
- *Fix:* apply `exit wait weeks` to a held arrival too. A member then still waits for the next opening; section 9 omits this.

**S5. ΣS = 0 is undefined in 5.4 and 5.8.** Old saves and indebted entrants can produce it. A last member without a stake is also undefined.
- *Fix:* equal parts; say who takes E when no partner remains.

**S6. An insolvent or late joiner shifts value.** With S floored at 0, coins 100 and a loan of 150 lower the others' E by 50. A joiner of 100 into S = 300, E = 150 can leave at once with 62. No code path does this today.
- *Fix:* drop that entry row, or refuse negative entrants and price S at E.

**S7. The caller list in 5.4 is incomplete.** Missing:
- `pay_from_unit_with` (`intermediation/hiring.rs:141`), used for tax, tolls and arrears;
- spin-off service (`intermediation/hiring/succession.rs:506`, counting row coins at `:556-561`), which draws row coins against 5.4's own ban;
- relocation (`intermediation/relocation/schedule.rs:404`) and protection funding (`merchants/job_trip.rs:392-413`).

**S8. Vehicle bought beyond A.** With A = 60 and K = 100, a cart of 100 leaves P = −40. The row's next 40 of profit pays for the company's vehicle. *Fix:* the company advances the difference first.

## Answers

**1. Arithmetic.** All correct; coins are conserved.

- 1: 240+130+110 = 480. 2: 220+120 = 340. 3: 100+10+100 = 210; with loan P = 0.
- 4: 200+60 = 260; second case 280 paid, 20 owed. 5: 55+15+30 = 100; later 85+15.
- 6: 30+70+100 = 200; losses 40+65+65 = 170. 7: 300+170 = 470.
- 8: 55 paid, 185 written off = 240. 6.7: in 5+60+45+50 = 160; out 30+10+80+40 = 160.

My sequences:
- Loss then recovery, K above W, and top-up with cargo all work.
- A partner who never works draws by stake; that follows from [User]. But if its distributions cover its upkeep, neither mark fires, and the company pays its weekly wage for ever. State it or add an idle mark.

**2. Who bears a loss.**

- A row's working loss: its K, then partners by stake (after M2). An unpaid advance: partners by stake.
- Company debt: partners (M1, M3), then creditors. A partner's bankruptcy: creditors.

Calls reach coins only. Goods, lots and the vehicle are reached through leaving and bankruptcy.

**3. Bankruptcy.**
- The estate can hold every asset kind. Storage is taken from sale proceeds, capped at them (`../economy/settlement/charges.rs:54-60`), before creditors. Say that the old storage balance moves with the lot and that the rest is written off when the estate ends.
- I found no owner gain from a creditor's loss, except S3 between partners.
- The waits in 6.6 and 7.3 strand no sound row.

**5. Code claims.** Eleven confirmed: `merchants/job.rs:426`, `:753-768`; `merchants/job_freight/settle.rs:482-489`; `seeding/opening.rs:114-142`; `merchants/job_search.rs:217-218`; `credit/secured.rs:98-103`, `:156`; `intermediation/hiring/succession.rs:817-822` (omits tolls); `intermediation/custody/payment.rs:102-120`; `private_banks/lender.rs:387-398`; `intermediation/hiring/lifecycle.rs:77-110`; `bank_npc.rs:270-272`.

**6. Order.** See M5 and S2. Row order decides which creditor meets which partner (example 8); acceptable.

**7. Levy: yes, on K, never on A.** K is the member's own property. V04's reason (the coins were the employer's) no longer holds, and a merchant should not pay less for being a partner. Base: `min(K, coins)` above the buffer. It lowers K and leaves S unchanged. It must run after step 6: today it runs right after payroll (`labor_market.rs:62`), before tax and arrears, and would take coins creditors can still call. Amend V04.

**8. A planner still lacks:** booking by purpose in the one function (5.6 step 3 pays a row without raising A, against 5.4); when an ordered vehicle leaves A (order or delivery); collection of taken-over client claims and route fees, absent from 6.1; the aggregate-mode top-up; whether Parts B and C reach player rows.

The [User] items do not contradict each other.

## Not checked

Nothing was built or run. Not traced: aggregate mode, player rows, foreign estate sales, term-deposit safety span, relocation of S, the Korean copy.

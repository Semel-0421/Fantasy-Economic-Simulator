# Merchant exits design: answers to review 2

Design: `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` (and `.ko.md`). Section numbers are the new design's; example numbers are those of 5.10. Every finding was read in the code first. No engine code was changed, and nothing was built or run. The examples were recomputed with a small script outside the repository. Paths are under `engine/fes-sim/src/agents/`.

**Result:** taken = as the review asks. Changed = the finding holds, the fix differs. Refused = not followed.

**For the lead to look at first:** A28 (a user decision of 2026-12-06 against the levy), and the three choices under "Chosen here".

## Must fix

| # | Result | Evidence in code | Answer |
|---|---|---|---|
| M1 | Taken | `intermediation/hiring.rs:106-112` draws all coins of a row | Step 3 of a call takes `max(0, coins − A − K*)` into F (5.4). Steps 2 to 4 use K* and not K: with K, a loss that has consumed K would let the company's own coins be called as the partner's and raise S. Example 9 |
| M2 | Taken | Follows from the design's formulas | K* in E, in the return of capital and in calls (5.3). It also counts Z (S1) and takes lots at the lower value (S3). Example 10 |
| M3 | Taken | Follows from the design's formulas | S0 is saved. It shares a deficit and also decides the parts of a call; profit stays by S (5.3, 5.4, 5.8). Example 11 |
| M4 | Taken | Follows from 5.7, 6.1, 6.4 and 9 of the last version | Paid from distributable coins before B (5.7); trigger from the week of takeover (6.1); rank ⑧, surplus is now ⑨ (6.4); two rows in 9. If the creditor itself goes bankrupt, the claim goes to its estate (5.8) |
| M5 | Taken | Row acts, then bankruptcy, in `MerchantSystem`; arrears are collected later in the week | One pass collects all own debts right after the row has acted, before the test (6.1, week step 2). Example in 6.7 |
| M6 | Taken, extended | Quotes compared with the documents by script | A5 rewritten to agree with 6.4. P5, V06, `SYS_MERCHANTS` and `SYS_BANKING` lines are A18, A19, A23 to A25. The further search added A21, A22 and A26 to A29; A20 is the user's levy decision |

## Should fix

| # | Result | Evidence in code | Answer |
|---|---|---|---|
| S1 | Changed in part | `contract_system/signing.rs:78-85`; `contract_system/supply_week.rs:539` (falls with delivery), `:584-619` (debt only if the refund is short). Set-aside coins: `merchants/job_requests.rs:266-283`, `order_system.rs:284-323`, `intermediation/carriage/dispatch.rs:343-358` | Deposits received are taken off E and off distributable coins. Coins set aside (Z) count in E, K* and L. They are left out of P on purpose, like unsold goods: P then shares only coins that are in hand, and sharing is only delayed (5.6) |
| S2 | Taken, second option | `intermediation/hiring/lifecycle.rs:341-345`; `intermediation/tax/weekly.rs:515-528` | E deducts the tax the pending assessment would give. Assessing earlier would change the order of plan 12-11 step 1a |
| S3 | Taken, extended | `home_market_value` in `intermediation/hiring/valuation.rs` | Lower of cost and home-market value in E, K* and every set-off, also for a member without a stake. L stays at cost, so a price move alone dismisses nobody. S and A at entry stay at book |
| S4 | Taken | `merchants/job.rs:551-555` | Held arrival has its own row in 6.2 with the exit wait; both waits before a release are in 9 |
| S5 | Taken | Old saves: S is estimated (10) | Equal parts when the sum is 0 (5.4, 5.7, 5.8). Partner gone, hires left: see "Chosen here" |
| S6 | Taken, smaller fix | No path adds a partner to an existing company | Negative entrants are refused, as partner and as hire. The late-joiner row is gone and no path is built (5.3) |
| S7 | Taken, extended | `intermediation/hiring.rs:130-215`; `intermediation/hiring/succession.rs:506`, `:552-561`; `intermediation/relocation/schedule.rs:404`; `merchants/job_trip.rs:392-413`; also `income_tax.rs:273`, `:312`, `intermediation/arrears.rs:127`, `:169`, `merchants/job_freight/payments.rs:104-122`, `:166-173` | Full list and a table by purpose (5.4). Spin-off service counts and uses company coins only |
| S8 | Changed | `order_system.rs:284-323` (reserve), `:415-459` (delivery) | On delivery the part of the price above A is added to F, and the company pays it at the settlement. The result is the same as an advance, without a payment inside the merchant job. Example 12 |

## The review's answers

| Point | Answer |
|---|---|
| 1, idle partner | Idle mark after `merchants.idle_weeks` without trip, request or load, whatever coins it has. It still draws by stake until it leaves (5.7, 5.8, 9) |
| 3, storage | The old balance moves with the lots, is paid from proceeds before creditors, and the rest is written off when the estate ends, borne by the market's operator (6.3) |
| 6, row order | Accepted, stated in 5.8 |
| 7, levy | Marked [User 12-23]; 5.9, A20. The base is `min(K*, coins)`, not `min(K, coins)`: after a loss, coins up to K are partly the company's capital, and the decision says never A or F. It runs in week step 7. Section 14 no longer asks it |
| 8, booking by purpose | Settled: table in 5.4 |
| 8, when a vehicle leaves A | Settled: on delivery (5.3) |
| 8, taken-over client claims and route fees | Settled: 6.1 and ranks ③ and ⑥ |
| 8, aggregate mode | Settled: no top-up and no mark while the row is not stepped (`merchants/job.rs:372-386`, `:421-438`); 5.5 |
| 8, player rows | Settled: Part E NPC only; B and C reach them (3). No code creates one today (`merchants/mod.rs:161-163`) and loans go to NPC rows only (`bank_npc.rs:455`; 7.2). Facts to check are in 15 |

## Chosen here, for the lead to accept or change

1. **The last partner leaves and hires remain** (5.8): the longest-serving member becomes the partner with S = S0 = 0. The company's assets then equal its debts, so it gets nothing for free.
2. **A deposit received may fund a top-up** (5.5), because it is paid in advance to buy the goods. It is never paid out as profit.
3. **K* in the levy base** (5.9), as above.

## Found beyond the review

- **A28, a conflict between two user decisions.** Plan 12-06, decision 3 (2026-12-06): merchants "pay no wage levy". It was never built: `labor_market.rs:82-125` still takes the levy, and the planned key `labor.merchant_wage_levy` does not exist. The decisions of 12-22 and 12-23 take the levy as given, so the design follows them. The user may not have had the older one in mind; section 14 lists it as one point to confirm.
- A29: plan 12-11 step 5 leaves an unfunded row "insolvent-pending". Dormancy replaces that.
- The count of weeks below zero is also read by the test whether a row would last a trip (`merchants/job_sales.rs:187`, DEC-093). It takes the age of the oldest debt too (6.1, A24).
- The last version compared C with the leaver's goods only. A leaver whose K stood in lots, or in F the company had not paid, lost it. It now compares `C + K*` with everything the leaver holds (5.8).
- The rest of a vehicle's price, wear and Z needed a place in L and E; both formulas are complete now (5.3, 5.8).
- Also amended by the design and not listed before: the quarter order of step 1a (A21), the weekly collection of plan 12-11 section 4 (A22), 4a L1 and `SYS_BANKING.md:223` (A27), `SYS_BANKING.md:228-230` (A26), DEC-011, DEC-070 and two lines of `02_Data_Formats`.

## How the documents were searched

The words of each changed rule (list in section 4 of the design) were searched, whatever their case, in plan 12-11, plan 12-06, spec 12-09, 4a, `SYS_BANKING`, `SYS_MERCHANTS`, `SYS_STATE_ECONOMY`, `02_Data_Formats` and `03_Decisions`. The hits in the first eight were read. In `03_Decisions` only lines that also name merchants, traders, carriers or groups were read. A rule stated in other words can still be missed. A script then looked up each quote of section 4 in those files: all were found.

## Checks of the examples

- Examples 1 to 12 and M5 were recomputed; the sums are in the text. Example 4 now states 280 = 260 + 20.
- 200,000 random calls on companies of one to four partners: coins are conserved, a call changes neither P nor `E − ΣS`, no coins stay with company and partners while the debt is open, no figure goes below 0, and the parts C add up to E afterwards. The script uses one currency and does not model hires, rounding of C, or random sequences of settling and leaving.
- The Korean copy has the same lines, tables, code references and numbers as the English text, compared by script.

## Refused

None in full. Not followed as written: Z in P (S1), and the advance of coins for a vehicle (S8).

## Not checked

Nothing was built or run in the engine. Not traced to the end: aggregate carriage and the split of F, foreign estate sales, the time-deposit safety span, tax on recoveries, and the player's coins at a restart. They are in section 15, with the fact to check where one is known.

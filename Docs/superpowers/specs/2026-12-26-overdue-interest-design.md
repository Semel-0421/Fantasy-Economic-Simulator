# Interest on unpaid debts: one rule (2026-12-26)

**[User 2026-12-26]** "빚 못갚으면 약정 이자를 갚는 것으로 통일해. 무상대여같은 경우는 이자 0으로만 처리하면 되잖아." A debt that is not paid pays its agreed interest, the same way for every kind of debt; a free loan is the same with interest 0.

Basis: a list of the 24 kinds of money owed in the engine and what each does today when it is not paid (read at `280666ff` by an Opus subagent, the main facts checked by the lead: `agents/bank_system.rs` 303 and 658, `agents/bank_npc.rs` 216, `agents/credit_system.rs` 506 to 511, `agents/shorts.rs` 422 to 438, `agents/intermediation/state.rs` 256; the bill of exchange is from the list alone).

## 1. The rule

1. **Agreed rate.** Every debt has the rate its contract named when it was made. A contract that names none, and a debt that comes from no contract, has rate 0. A free loan is rate 0 and has no case of its own.
2. **While unpaid.** What is due and not paid carries the agreed rate, by the week, from the week it was due until it is paid or the debt ends. It runs on the whole unpaid amount, principal and interest alike, as state bonds do (state bond design of 12-22, A6).
3. **Nothing else for lateness.** There is no penalty rate.
4. **What ends a debt does not change:** seizure and auction, the default of a company 26 weeks behind on its bonds, bankruptcy ("Bankruptcy ends the debts", user 12-23), the write-off when a group is closed. Interest runs up to that week, also while seized property waits at auction.
5. **Interest is a claim, not coin.** It is added to the debt and becomes the creditor's income when it is paid. No coin is made or lost.

## 2. What changes

| Kind | Today | After |
|---|---|---|
| Player's bank loan | The whole term's interest is put into the balance at the start; a late instalment costs nothing more (`bank_system.rs` 303) | The loan keeps the lender's rate of the day it was made. Each week the amount that is due and unpaid grows by that rate for one week |
| Loan of an NPC facility or merchant | The same (`bank_npc.rs` 216) | The same |
| Bill of exchange | After its date the unpaid face stays as it is (`credit/secured.rs`) | Its agreed rate is the discount over its term (by default 2% for 8 weeks). The unpaid face carries it by the week after the date; a guarantor who pays takes the bill over with what has run up |
| Company bond | Unpaid principal carries the bond's rate, unpaid interest carries none (`credit_system.rs` 511) | Unpaid interest carries it too, as with state bonds |
| Insurance claim the insurer could not pay | Recorded, never paid | A debt paid later, oldest first (repair plan, row D5). No rate was agreed, so 0 |

A loan, bill or bond that is never late runs exactly as today.

## 3. What stays

- **Already so:** state bonds; the margin credit of households; the former owner's claim after a spin-off, which was agreed free of interest and is rate 0.
- **Rate 0 because nothing was agreed:** wages owed; tolls; company tax and its refunds; severance tax; upkeep and route fees; supply advances not returned; damages owed to shippers and consignors; partners' capital debts; profit shares not yet paid out; storage fees; freight held in escrow; a time deposit that waits for its loans (finance 4a, T6: the bank owes nothing beyond the coins received). Nothing is built for these. If a contract of one of these kinds names a rate later, point 2 of the rule applies to it.
- **Dues that are lost in the same week and never become a debt:** the short seller's fee, wages and haul fees of a facility, a carrier's upkeep, the yearly income tax, the state's emergency bill. Not touched. Whether one of them becomes a debt is a decision of its own, as it was for the insurance claims.

## 4. The lead's calls (to be corrected by the user)

- "No rate agreed" means 0 also for debts that come from no loan. It follows the user's sentence on the free loan. Its cost: paying such a debt late is free for the debtor.
- Interest runs on unpaid interest too, for every kind. State bonds already do so by an approved rule; one formula for all.
- The discount of a bill is its agreed interest.
- Interest runs while seized property waits at auction.
- The loan forced on the player to cover a short sale (`shorts.rs` `lend_to_player`) carries no interest today and no paper names a rate for it: it stays at 0. A question for later.

## 5. Build

- **Order W5** (repair plan D5): insurance claims become debts. No interest code: every kind in the debt table has rate 0.
- **Order W7**, after W3 is joined, because it changes the same files (`bank_system.rs`, `bank_npc.rs`, `loans.rs`, `credit/secured.rs`, `credit_system.rs`): loans keep their rate (a new saved column, so a new save version), and the three rows of section 2 for loans, bills and company bonds.
- Failing tests first for W7: a loan with one missed instalment owes one week of interest more on the missed amount each week, and a loan paid on time has the same schedule as today; the same for an NPC loan, also during the auction, ending at the write-off; a bill unpaid at its date grows by its discount rate, and the guarantor takes over the grown amount; an unpaid bond coupon bears interest and the default after 26 weeks is unchanged; no coin is made or lost.
- The change moves results of a game in which loans are late (more is owed, so a borrower who would have caught up may be seized instead, and losses at a write-off are larger). Balancing comes last; golden records are recorded after the repairs.

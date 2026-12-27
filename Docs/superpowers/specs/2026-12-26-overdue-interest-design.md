# Interest on unpaid debts: one rule (2026-12-26)

**[User 2026-12-26]** "빚 못갚으면 약정 이자를 갚는 것으로 통일해. 무상대여같은 경우는 이자 0으로만 처리하면 되잖아." A debt that is not paid pays its agreed interest, the same way for every kind of debt; a free loan is the same with interest 0.

Basis: a list of the 24 kinds of money owed in the engine and what each does today when it is not paid (read at `280666ff` by an Opus subagent, the main facts checked by the lead: `agents/bank_system.rs` 303 and 658, `agents/bank_npc.rs` 216, `agents/credit_system.rs` 506 to 511, `agents/shorts.rs` 422 to 438, `agents/intermediation/state.rs` 256; the base rate: `agents/finance_system.rs` 59 to 80 and `fes-data` `config/defaults.rs` 328; the bill of exchange is from the list alone).

## 1. The rule

1. **Agreed rate.** A debt has the rate its contract named when it was made. A free loan is rate 0 and has no case of its own.
2. **Statutory rate. [User 2026-12-26: "정부 정책으로 기준이자율 정하고 그에 기반한 각자의 이자율로 함. 현실 정책과 같음."]** A debt whose contract names no rate, or that comes from no contract, carries the statutory rate of its kind: the government's base rate times the share of that kind, one share per kind in the data. The base rate is the one the national bank's loan rate is already built on (`loan_interest_per_year`, 10% a year by default). The statutory rate follows the base rate week by week and is not stored on the debt.
3. **While unpaid.** What is due and not paid carries its rate, agreed or statutory, by the week, from the week it was due until it is paid or the debt ends. It runs on the whole unpaid amount, principal and interest alike, as state bonds do (state bond design of 12-22, A6).
4. **Nothing else for lateness.** There is no penalty rate.
5. **What ends a debt does not change:** seizure and auction, the default of a company 26 weeks behind on its bonds, bankruptcy ("Bankruptcy ends the debts", user 12-23), the write-off when a group is closed. Interest runs up to that week, also while seized property waits at auction.
6. **Interest is a claim, not coin.** It is added to the debt and becomes the creditor's income when it is paid. No coin is made or lost.

## 2. What changes

| Kind | Today | After |
|---|---|---|
| Player's bank loan | The whole term's interest is put into the balance at the start; a late instalment costs nothing more (`bank_system.rs` 303) | The loan keeps the lender's rate of the day it was made. Each week the amount that is due and unpaid grows by that rate for one week |
| Loan of an NPC facility or merchant | The same (`bank_npc.rs` 216) | The same |
| Bill of exchange | After its date the unpaid face stays as it is (`credit/secured.rs`) | Its agreed rate is the discount over its term (by default 2% for 8 weeks). The unpaid face carries it by the week after the date; a guarantor who pays takes the bill over with what has run up |
| Company bond | Unpaid principal carries the bond's rate, unpaid interest carries none (`credit_system.rs` 511) | Unpaid interest carries it too, as with state bonds |
| Insurance claim the insurer could not pay | Recorded, never paid | A debt paid later, oldest first (repair plan, row D5), at the statutory rate of its kind |
| Debts without an agreed rate: wages owed, tolls, company tax and its refunds, severance tax, upkeep and route fees, supply advances not returned, damages owed to shippers and consignors, partners' capital debts | Carried without interest | Each grows by the statutory rate of its kind for every week it is unpaid |

A loan, bill or bond that is never late runs exactly as today.

## 3. What stays

- **Already so:** state bonds; the margin credit of households; the former owner's claim after a spin-off, which was agreed free of interest and is rate 0.
- **No interest, because the debtor is not late:** storage fees (no due date: they are taken from the proceeds of a sale); freight held in escrow and profit shares the exchange could not change (the coins are held, the delay is the exchange's); a time deposit that waits for its loans (finance 4a, T6: the bank owes nothing beyond the coins received).
- **Dues that are lost in the same week and never become a debt:** the short seller's fee, wages and haul fees of a facility, a carrier's upkeep, the yearly income tax, the state's emergency bill. Not touched. Whether one of them becomes a debt is a decision of its own, as it was for the insurance claims.

## 4. The lead's calls (to be corrected by the user)

- The base rate is one value for all nations today, the existing setting. A base rate of each nation that its government moves belongs to the work on state policy; what moves it is not designed yet.
- The share of every kind starts at 100% of the base rate. The numbers are for the balancing.
- Which debts without an agreed rate count as late (the last row of section 2) and which do not (section 3) is the lead's reading of the list.
- Interest runs on unpaid interest too, for every kind. State bonds already do so by an approved rule; one formula for all.
- The discount of a bill is its agreed interest.
- Interest runs while seized property waits at auction.
- The loan forced on the player to cover a short sale (`shorts.rs` `lend_to_player`) carries no interest today and no paper names a rate for it: it stays at 0. A question for later.

## 5. Build

- **Order W5** (repair plan D5): insurance claims become debts. No interest code in this order: the statutory rate comes with W8 for the whole table.
- **Order W7**, after W3 is joined, because it changes the same files (`bank_system.rs`, `bank_npc.rs`, `loans.rs`, `credit/secured.rs`, `credit_system.rs`): loans keep their rate (a new saved column, so a new save version), and the three rows of section 2 for loans, bills and company bonds.
- Failing tests first for W7: a loan with one missed instalment owes one week of interest more on the missed amount each week, and a loan paid on time has the same schedule as today; the same for an NPC loan, also during the auction, ending at the write-off; a bill unpaid at its date grows by its discount rate, and the guarantor takes over the grown amount; an unpaid bond coupon bears interest and the default after 26 weeks is unchanged; no coin is made or lost.
- **Order W8**, after W5 and W2 are joined, because it changes the debt table and its weekly collection (`agents/intermediation/arrears.rs`, hiring, custody, partnership): the statutory rate. One function gives the base rate, the data gives the share of each kind, and each week, before the collection, every late debt without an agreed rate grows by one week of its rate, with the weekly formula the bonds use. The interest is paid with the debt, oldest first, and ends with it. No new saved field. Failing tests first: a toll debt of 10,000 at a base rate of 10% and a share of 100% owes 19 more after one week; a kind with share 0 runs as today; a debt paid in the week it arose bears nothing; the write-off at a bankruptcy takes the interest with it; no coin is made or lost.
- The change moves results of a game in which loans, wages, tolls or taxes are late (more is owed, so a borrower who would have caught up may be seized instead, and losses at a write-off are larger). Balancing comes last; golden records are recorded after the repairs.

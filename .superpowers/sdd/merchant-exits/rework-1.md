# Merchant exits design: answers to review 1

Design: `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` (and `.ko.md`). Section numbers are the new design's. Every code claim was read in the code; nothing was built or run. Paths are under `engine/fes-sim/src/agents/`.

**Result:** taken = as the review asks. Changed = the finding holds, the fix differs. Refused = not followed.

## Must fix

| # | Result | Evidence in code | Answer |
|---|---|---|---|
| M1 | Taken | `merchants/job.rs:426` bars direct hires from `act`; they still pay upkeep (`:435-436`) | 5.1: members only |
| M2 | Taken | Contract freight to `terms.carrier`: `merchants/job_freight/settle.rs:482-489`, `intermediation/custody/freight.rs:237-251`. Budget: `merchants/job_requests.rs:96`; bond `:266-267`. Board requests do pay the row (`:391-392`) | Old 3.7 dropped. Top-up for carriers (5.5); figure F for the company's freight (5.3, 5.6, example 7) |
| M3 | Taken, extended | Company formed with 0 coins: `seeding/opening.rs:126-142`; sweep `:114-121` | 5.3: A = coins left, K = 0. The same for companies formed later, which also start at 0 coins with the row keeping its own (`intermediation/hiring/succession.rs:228-283`). By the second user decision all coins brought are also the row's stake |
| M4 | Changed by the user's second decision | `intermediation/hiring.rs:74-124` (group draw), `:219-243` (row pays households), `:328-404`; also `custody/payment.rs:287-307` | 5.4: one function, as the review asks. A partner's own coins may be called, for the company's debts only, last in order and booked to its stake. The protection `min(A, coins − K)` stays for a member without a stake, and for every movement that is not a debt |
| M5 | Changed | The three cases hold. The review's D ("operating debts plus borrowings since hire") is wrong with its own K, which is net of all old debts: coins 100, loan 60 gives K = 40 and P = 100 − 40 = 60 on the day of entry | D counts all open debts of the row, whenever made (5.3, example 3). F added for carriers. The return in step 4 also leaves K in the row: `coins − max(W, K)` |
| M6 | Taken, extended | `intermediation/hiring/lifecycle.rs:776-836`, `valuation.rs:153-154`. Production builds hire requests only for facilities (`facilities/remote_sale/opening.rs:101`, `hire_pass.rs:86`), so a paid hire of a member is not reached today | Rule stated (5.3): bought coins and goods are the company's capital and the row gets no stake. K is never priced (A13) |
| M7 | Taken | `Employment` holds employer and earlier group only (`intermediation/state.rs:255`); members have none. `working_cash` is transient (`seeding/opening/opportunities.rs:69-74`). Reserve: `merchants/job_search.rs:217-218` | Saved stake and working account (5.3, 10); W = upkeep × (reserve weeks + trade weeks), above the reserve |
| M8 | Changed | Follows from the draft's own formulas | Loss `L = A + D − F − coins − lots at cost`. "N weeks at the cap" is taken and widened: it also covers a company without free coins, else such a row stays stuck (5.8). The vehicle is outside A and L, so buying one is no loss (5.3) |
| M9 | Changed | Pledge must match cell and borrower: `credit/secured.rs:156`; borrower is a facility or merchant: `:98-103`; `close_bill` frees the pledge: `:620-624`. Spec 12-09 lines 54 and 60 keep unsold units in the estate | A saved estate keeps all unsold lots. The bill is closed and its lien goes on as an estate claim on the lot, so no pledge needs an estate as borrower (6.3). Lots do not go to the holder: they can be worth more than the debt |
| M10 | Taken | `merchants/bankrupt.rs:129-132` refuses when short; zero-cash enterprise: `lifecycle.rs:888-891` | Group only; dormant row (6.6). Skipping upkeep and actions has a precedent in the insolvent rows (`merchants/job.rs:322-338`) |
| M11 | Taken | Quotes compared with the documents by script | Section 4, seventeen entries. V44 stands for own-account rows, V52 for group debts. Vehicle proceeds follow V44, because the vehicle is not loan collateral (`bank_npc.rs:473-475`) and V44 is later than 4c |
| M12 | Taken | Journal note only: `merchants/job.rs:753-757`. Tolls are debts of the row: `merchants/job_coins.rs:396-407`. Close selects wage, tax, employer costs: `custody/payment.rs:102-120`, `intermediation/arrears.rs:130-136` | Upkeep becomes a debt; both at rank ⑥. The company closure list also omits tolls (`succession.rs:817-822`): added |

## Should fix

| # | Result | Evidence | Answer |
|---|---|---|---|
| S1 | Taken | `merchants/bankrupt.rs:201-217`, `:232-236`; count reset `merchants/job.rs:764-768` | 6.2 and the table in 9. The age of the oldest debt replaces the count. Only the dormant state has no time limit, by the lead's decision on M10; it is measured |
| S2 | Taken | Recourse until paid: `credit/secured.rs:643-652`; guarantor takes the claim: `private_banks/guarantee.rs:44-59` | A3, A4; rank ⑦ names the guarantor. The due-week write-off of the draft is dropped |
| S3 | Taken | `private_banks/lender.rs:387-398` calls `term::book_term_loss` | Named at rank ⑦ and in 6.5 |
| S4 | Taken | `SYS_BANKING.md:229-230` | Cited in 7.2 |
| S5 | Taken | Payroll draws before any top-up exists; `close_with_member` `succession.rs:650-688` | Owner incentive: estate (6.3). Cycling: restart wait (6.6). Lenders: 7.3. Drain: free coins after wages and debts, top-up last in the week (5.5, 8). Cascade: closure accepted, and the debts go to the last partner (5.8) |
| S6 | Taken | `lifecycle.rs:628-631` requires `is_player == 0` | Clause removed |
| S7 | Taken | `stats/aggregate.rs:478` already leaves out `InternalFunding` | `ProfitShare` is internal (10) |

## Notes and "missing for a planner"

| Item | Answer |
|---|---|
| Seed 2 figures | Corrected in section 1 |
| Payer of 4b | A10 |
| Currency, fee, rounding | 5.4 |
| Week and quarter steps | 8. Settlement runs inside `open_quarter` and its checkpoint, since no posting may come before the opening queue (`lifecycle.rs:77-110`) |
| Role change, closure, relocation, generation, transfer | 5.8, 10 |
| Saved state, migration, transfer kinds, write-off statistics | 10 |
| Tests | 11 |

## The user's second decision (partnerships), passed on by the lead during the work

| Point | Where | Evidence |
|---|---|---|
| Two attributes; liability per stake | 5.2, 10 | The group table has a kind and no owner or legal form (`groups.rs:95-110`) |
| Stake at the opening and at later formation; profit by stake | 5.3, 5.7 | `row_transfer_values().book` gives the value brought (`intermediation/hiring/valuation.rs:128-200`) |
| Call on partners, in order, booked | 5.4, example 4 | As M4 |
| Creditors reach the members | 5.8, example 8, A7 | Today closure writes the debts off (`succession.rs:721-748`, `:828-865`) |
| `share_capital` for the distribution | Not reused (5.2) | Issuers: bank, facility, venture (`share_capital.rs:21-27`); a merchant row cannot be a holder (`share_capital/companies.rs:134-153`) |
| Does a member that funds a company get a right today? | No, except the last one, which gets all coins left | `seeding/opening.rs:114-121`; `succession.rs:867-896` |
| Who owns an opening company? | Nobody. One company per home node and kind, members from any group | `seeding/opening.rs:98-142` |
| What is a direct hire's employer? | The group that owns the facility, of any kind; it hires only its own rows. No partnership | `facilities/remote_sale/opening.rs:138` |
| Later kinds | 5.2 | The manor and patronage document is not on this branch or on `origin/rust-port`; only the execution plan's line 202 was read |

It raises one question (section 14): whether the surplus levy reaches a member's own capital. V04 exempts employed rows because their coins were the employer's.

## Refused

None in full. The parts not followed are the review's D (M5) and handing pledged lots to the bill holder (one of the two options in M9).

## Found beyond the review

- A member whose company pays its wages but never has free coins would be marked by no rule. The stall mark covers it.
- On dismissal, goods bought with the company's coins would leave with the row. A partner's goods are set off against its part of the equity; a member without a stake returns them at cost (5.8).
- `update_dismissals` starts a record again, and loses its mark, when a missed wage finds a gap in weeks (`intermediation/hiring.rs:612-614`). Left to the plan.

## Not checked

Player-owned rows, aggregate mode, the tax result of estate sales and of ended debts, and whether each custody return always finishes (the exit wait covers it). They are in section 15.

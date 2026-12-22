VERDICT: REVISE

Paths are under `plan4c-c1/engine/fes-sim/src/` (tree at `fecc7ff2`). Everything was found by reading; nothing was run.

## Blockers

**B1. The journal is already empty when `close_week` runs in weeks 12, 25, 38 and 51 (Task 0(a); Tasks 3, 6, 7, 8).**
- Evidence: `finish:stats` (`pipeline.rs:313`) runs before `finish:fiscal_year_end` (`:324`). At a quarter end, `stats::finish_turn` calls `JournalArchive::close` (`stats/aggregate.rs:1093-1112`), which does `world.journal.clear()` (`stats/save/journal_archive.rs:326`). A quarter end is `turn % 13 == 12` (`clock.rs:33`), so turns 12 and 51 are both hit.
- The plan's "the only runtime `clear` is `stats/journal/week.rs:163`" is wrong: that line is inside a test.
- Effect:
  - The 13-week estimate counts 12 weeks.
  - `R` loses four weeks a year, including the week-51 tax settlement.
  - No tax is pledged in those weeks, and `crown_received` misses them.
  - A pledge or grant posted after the clear lands in the next quarter's journal with an old turn number. The test at `journal_archive.rs:719-724` forbids such records.
- Correction: call `close_week` after `finish:operating_arrears` and before `finish:stats`. Leave `snapshot_year_end` where it is. Confirm that `finish:dispatch` and later steps move no wallet coins. Rewrite Task 0(a) and the `pipeline.rs:322` instruction in Task 3.

**B2. `week_net_tax` would count earlier weeks again (Task 3 Step 3).**
- Evidence: the journal keeps the whole quarter, cleared only as in B1. The step says "one pass over `world.journal.records()`" that looks only at records touching a wallet. It names no turn filter.
- Effect: week 2 counts weeks 1 and 2, and so on. `E`, the pledge and the room are inflated.
- Correction: read only the current turn, through `journal.week_start(turn).records.rows(..)` (`stats/journal/week.rs:98`; used at `agents/intermediation/tax_books/postings.rs:96`), and still check `r.turn == turn`. Do the same for `crown_received`. Add a test with tax in two consecutive weeks of one quarter: `receipts_year` must equal their sum.

**B3. The hold does not stop two kinds of spending (Task 5; A6, SC4).** Neither site is in the plan's file list, and Step 3's search for `assert_eq!(paid,` does not lead to them.
- State projects: `start_next` tests the raw `bank.reserve[n] < cost`, then pays (`agents/state_projects.rs:139-156`, Finance `LATE + 18`). Tax that arrives after the service step can start a project while the nation is behind.
- Metal: `need` uses the raw wallet: `floor = (wallet − excess) × mint.wallet_floor_permille`, `spendable = wallet − floor` (`economy/metal_purchases.rs:134-143`). The pre-emption uses raw `bank_reserve − floor` (`agents/production/job/output.rs:170`). With the held `state_excess` the floor is half the target, or half the wallet if that is larger, so anything above it can still buy metal.
- Correction: use `BankState::spendable` in `start_next`. In `need`, take target and floor from `raw_state_excess`, and return no spendable coins, no gap and no excess while `debt_hold` is set. Add one direct test for each site; the long seeded run may never reach them.

**B4. Selling a bond breaks `overdue <= face` and drops arrears (Task 5).**
- Evidence: two paths lower the seller's `face` directly: `SellBond::apply` (`commands/bonds.rs:250`) and `sell_holdings` (`agents/private_banks/invest.rs:71`, used by banks short of cash). The buyer's row is increased or created separately (`agents/bond_desk.rs:311-346`). The plan names only `push_holding` with `overdue` 0.
- Effect: after a full sale the seller has `face` 0 and `overdue` > 0, so `face − overdue` is negative and `part = min(.., face − overdue)` reduces `overdue`. Overdue principal becomes principal that is not yet due. A resale can therefore shorten or end "behind" with no payment. `Fiscal::arrears` is stale until the next service.
- Correction: move `overdue` with the face sold, through one shared helper used by both sites, with a stated rounding rule. Clamp `part` at 0. Refuse a save with `overdue < 0` or `overdue > face`; `native_table!` checks only column lengths (`agents/columns.rs:142-165`). Test a full and a partial resale of an overdue row: Σ `overdue` must not change.

**B5. Task 0(b) is false on this tree, so Step 3 orders the builder to stop.**
- Evidence: `CommandSystem` runs in `SimPhase::Commands` (`commands/mod.rs:157`). `BuyBond::apply` pays wages from `BankReserve` (`commands/bonds.rs:153-162`). A repossessed ship's surplus is paid from the lender's capital account (`commands/licenses.rs:331`), which is the wallet for a national bank (`agents/private_banks/lender.rs:47-50`).
- Correction: list these as allowed exceptions (bond proceeds passed on, seizure surplus) and stop only for others. Restate `service_is_the_first_payment_of_the_week` as "first payment by a system after the Commands phase", with no commands queued. `begin_turn` also runs before every system (`pipeline.rs:215`, called through `turn_opening::start_systems`).

## Should fix

**S1. `a_behind_state_spends_nothing` will break in Tasks 6 and 7, and the repair table does not say so.** Its allowed list omits:
- the pledge (`InternalFunding` to `DebtFund`, Task 6) and the treasure return (`InternalFunding` to `CrownPurse`, Task 7);
- `MarketCommission` and `StorageFee` legs, whose payer is the seller, here the wallet (`stats/journal.rs`, `distribute_proceeds_as`; `economy/settlement/charges.rs:112-125`);
- seizure surpluses (`agents/bank_seizure.rs:225-238`).

Name each exception by kind and payee.

**S2. Service is understated when there are many small rows (Task 4; A3).** Each row pays `max(face / weeks, 1)` (`agents/credit_system.rs:270-274`), but `state_service_due` runs the schedule on the total face. The plan admits up to one coin a row a week. That can exceed the pledge, which A3 forbids. `service_never_exceeds_the_pledge_when_a_bond_is_sold` checks the same aggregate, so it cannot see this. Correction: sum the schedule over existing rows, state a bound for rows a new sale creates, and compare the test with the charges of the actual rows.

**S3. Overdue principal is counted twice (Task 4).** `overdue` is still part of `face`, yet `state_service_due` adds all arrears to a schedule on the total face. The fund target, ratio and tax cover are wrong while a nation is behind. Run the schedule on `face − overdue`, then add arrears.

**S4. The court can buy while the nation is behind (Task 7 rule 4).** The gate is `raw_state_excess >= 0`. A wallet refilled during the week passes it while arrears stand, and the purse then buys pieces instead of keeping coins for the grant. Also require `!debt_hold[n]`, and test it.

**S5. Tests that read the journal after a step see nothing in quarter-end weeks (Tasks 3, 5, 6, 7).** This follows from B1. `no_undecided_kind_reaches_a_wallet` would silently skip weeks 12, 25, 38 and 51, when company tax settles. The two credits-minus-debits identities over 104 turns would fail or be partial. Collect records before the clear or include the archived period, and assert that quarter-end turns were covered.

**S6. Yearly service figures do not cover year 0 (Task 8).** The counters are cleared at turn 12 and at week 51, so the first year-end publication covers weeks 13 to 51 only. `the_sources_of_service_sum_to_what_was_paid` must use year 1 or later, or the counters should not be cleared at turn 12.

**S7. `debt_hold` needs a safe default (Task 5).** It is unsaved, but `spendable` will index it. `BankState::read` rebuilds the struct column by column (`agents/banks.rs:324`), and many inline tests have no debt service system. Read it with `.get(nation).copied().unwrap_or(false)`, and decide whether it belongs in the derived `PartialEq` of `BankState` (`banks.rs:14`).

**S8. Refusal of `agents.bonds` version 1 must be specified (Task 5).** `reads_version` accepts every version by default (`world/mod.rs:53`), and the macro's `since` form fills an added column with a default instead of refusing (`agents/columns.rs:152-163`). Say explicitly that version 1 is rejected and that `since` is not used.

**S9. Task 7 is too large for one review.** It changes the mint, dividends, loan interest, court purchases, five sale-posting paths, the grant and a save tag. Split it: 7a crown income and the grant; 7b court purchases and treasure returns.

## Notes

- **Mint: confirmed.** `mint` posts all new coins from `Genesis` to `BankReserve` (`economy/coinage_system.rs:30-49`). `strike` removes the average metal cost and adds `coins − cost` to `mint_gain` (`economy/coinage.rs:322-345`). Cost is never negative, so a positive gain cannot exceed the coins. The year's reset is before the mint. The split neither creates nor loses coins.
- **Company tax: confirmed.** Collection, the move into the hold, the release and the distribution are separate wallet postings (`agents/intermediation/tax/allotment.rs:252-302`). SC1's signs net them correctly.
- **`share_shortfall`, `pledge_part` and `largest_face`:** the listed examples are consistent, and the zero cases divide by nothing. `service_year` does not fall as the face grows. Require `i128` products in `share_shortfall` and in the add-back `unpaid × 1000 / pledge`.
- **Service first:** apart from B5, I found no input of the service step that is set later in the same week. Reading this week's `behind_now` in custody (`economy/national_credibility.rs:182`, `:255`) matches SC5.
- **`CreditStats::bonds_paid`** is increased in `service_bond` (`credit_system.rs:290`). The new system should keep it, or the plan should say it now covers companies only.
- **Spec coverage:** A8 is untested here because the emergency bill is package C2; carry that test there.

Not checked: every line number in the repair table, the fixtures, the web side, and the later 4c packages beyond what this plan cites.

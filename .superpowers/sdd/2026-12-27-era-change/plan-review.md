# Era change plan: the lead's review (2026-12-28)

Plan: `Docs/superpowers/plans/2026-12-27-era-change.md` at `1e48276f` on `claude/relaxed-rubin-2zlkts`; spec `Docs/superpowers/specs/2026-12-27-era-change-design.md` (cited by line). Code paths are under `engine/fes-sim/src/` on `rust-port` at `1a959b54`. First pass by an Opus subagent. The lead checked in the code: B1 to B4, how the state and a subsidy take land, and that the plan names none of `close_annual_tax_window`, `opted_in`, `TermFunding`, `BillRoom`, the receipts and the money orders. Repairs R1 to R16, the notes and items 4 to 9 of the missed tables are the first pass's reading and were not checked again. Nothing was built or run.

**Verdict: BLOCKED on four points (B1 to B4). Repair them and R1 to R16, complete the list of Task 22, push; then one adversarial review. Nothing is built before both reviews have passed.**

## The lead's rulings

- **B3, how a due farm waits:** a farm that is due gets today's closing mark at once, with or without a crop: it sows and orders nothing, as `close_after_harvest` has it, brings in what stands, and then waits like today's farm at `AtYearEnd`. "A due workshop works on" holds for workshops without a crop only. No new rule: it is DEC-120's way of closing, which X2 names.
- **Decision 31, two houses:** take it out. R8, as approved, lets a group with nothing running choose once a year. A second house in the same week is a new rule and a lever on the speed of private research. If the runs of Task 25 show research too slow, the number of houses an owner may run becomes a value in the data then, with the user's word.
- **Decision 36, tax on royalties:** stays. S5 says a group's royalties count for tax; the company tax on what it got less what it paid for research and fees is the plain reading. Repair R9 (share price) with it.
- **Decision 42, the state takes no closed plot:** stays. A state project opens new land (`agents/state_projects.rs:606-609`: `plots += 1`); it never took a free plot, so X2 ("before any other free plot") does not reach it. Repair R6 with it, and say in the plan that a subsidised workshop does take a free plot (`agents/subsidies.rs:390-392`) and so comes under X2.
- **Line 894, the exchange's cost off the former owner's price:** change it. X2 pays the former owner the day's land price; the founder pays the fee, as the payer does in every exact payment today (`FeePayer::Payer`) and as R14 has it. That the plot is passed over for the week when the exchange cannot change the coins stays.
- **Decision 40, a due workshop does not come back:** stays; it is X2 as approved.
- The other rows of "Rule decisions made in the plan" are forms of approved rules or technical choices. None goes to the user.

## When it is built

Nothing of this plan is built before stage 3 of the time-growth repair is closed: package A loads all eras at once and so moves the time and the memory that the gates of that stage measure. After that A and B may come before the four waiting plans, as the plan proposes, and C to H right before the balance patch. The lead sets the day when stage 3 is closed.

# First pass, as written by the subagent

## Blockers

**B1 [checked by the lead]. The first aether mine can stay unplanned although a vein exists.** Plan 146: "a place is 'permitted' when `site_on_land` would take it"; 815: "`None` when ... no site is permitted."
- Evidence: `agents/state_projects.rs:334` picks the node first, by `neediest_land` (381-411). That takes the hungriest place where *any* mine fits (`some_type_fits`, 370-379); only then is the type chosen there by dearness (340-361).
- Why: a hungrier ore village hides the vein village, so the function returns an ore mine or nothing. A2 (spec 235) then rests, and era 3 may never start in that nation.
- Way out: give `site_on_land`, `neediest_land` and `some_type_fits` an optional `def_index`; add them to the file line 813. Test: an ore village hungrier than the vein village.

**B2 [checked by the lead]. A kept patent does not stop a state enterprise's ordinary workshops.** Plan 633: "Kept: `None`, except for the state's own enterprise: `Royalty`"; 238: `may_use(world, group, nation, tech)`.
- Evidence: spec 157 (R12) exempts only "the state's own mines"; spec 214 (N1): a kept patent shuts out what the state founds as well. The investor lets a `KIND_STATE_ENTERPRISE` group found types that are not `state_owned` (`agents/investment.rs:875-890`, 676-690).
- Why: the signature cannot tell a mine from a bakery of the same group, so such a group founds or changes to patented methods. Every later caller uses this signature.
- Way out: pass the type (or `is_state_mine`) from Task 1 on. Test: state enterprise with a bakery and a kept right gives `None`; its mine gives `Royalty`.

**B3 [checked by the lead]. A due farm is not carried out as the plan says.** Plan 839: "with a crop `close_after_harvest` as today; else `close_due` every week"; 840: "a due workshop works on."
- Evidence: `close_after_harvest` sets a closing mark; if the farm is still tied when the crop is in, it becomes `AtYearEnd` (`agents/facilities/closing.rs:151-192`). While any mark stands, `planned_output` is zero (`agents/production/job.rs:523-526`; `seasons/crops.rs:152-154`).
- Why, first case: a farm with a crop and a loan stops producing after the harvest, so it cannot earn the loan back and drifts to seizure. That contradicts 840 and the test at `a_loan_makes_it_wait` ("it works on").
- Why, second case: a farm due without a crop but with a loan gets no mark, so nothing named in the plan stops it from sowing again. `can_close` is then false for the crop (`closing.rs:46`), and nothing says that `close_due` sets the mark later.
- Way out: write the states down (crop yes/no, tied yes/no), say whether a due farm sows, and say what `close_due` does with `AfterHarvest` and `AtYearEnd`. Test: a farm with crop and loan together.

**B4 [checked by the lead]. Weekly closing loses the workshop's tax for the year.** Plan 833: "weekly, in agents.eras: whatever is due and free to close".
- Evidence: the existing mid-year path calls `close_annual_tax_window` before `close_facility`, and says why: `agents/facilities/closing.rs:184-190`; `agents/income_tax.rs:190-192`. The plan never names that call.
- Why: `close_facility` pays the cash out (`settle_cash`), so profit since new year is never taxed. A workshop that waits for a loan is exactly this case.
- Way out: `close_due` uses the same sequence as `close_harvested` (one shared function). Test: a due workshop with profit closes in week 20 and its tax is paid.

## Repairs

**R1. Who closes "the same week".** Plan 837: "after the tax of the year `mark_due` takes them"; 839: "the same week if `can_close`". `agents.eras` runs at LATE+13, the tax at LATE+15, so `close_due` has already run that week. Without a statement the closing slips a week and falls after the year's end (X2, spec 244). Say that `income_tax` closes what it has just marked.

**R2. An auction erases the count of X3.** Plan 147: "A new owner after an auction clears it"; 838: "`due` stays on the row after closing, so that count holds." After an auction the place shows no `due`, so a second one can be marked within 52 weeks. Decide whether a seizure counts; if it does, keep the turn apart from the state.

**R3. Clearing `due` needs a closed file.** The hand-over is `agents/bank_system.rs:604-637`; plan 29 forbids that file unless its package is joined, and Task 20's file line (825) does not name it. Name file and condition, or clear in a function outside it that only a change of owner calls. `set_facility_title` (stats) may serve; `restart_facility` does not, it stands in the closed `bankruptcy.rs` (180).

**R4. Task 4 leaves the investor out.** Plan 292 lists the files that read `def.recipe` and omits `investment.rs`. Expansion and new use of *existing* workshops read the type there (`agents/investment.rs:491-535`, 540-580). Once a row has its own method, expansion would weigh the first one. Add the file to Task 4, or say which later task moves these two.

**R5. `Upkeep` cannot reach the exchange.** Plan 142 and 738: royalty "in `Upkeep::run`", across coins by `pay_across(world, services, ..)`. `Upkeep` has no `Services` (`agents/production/upkeep.rs:31`, built at `agents/production/mod.rs:638-652`, where `run` takes only the world while `nodes` is borrowed from the services). Task 17's file line omits `production/mod.rs`. Add the field, or collect foreign royalties and pay them right after `run`; the second needs a word on the order before the dividend.

**R6. `land_level` counts a re-used farm tile twice.** Plan 149: "it takes tile and plot together"; 882. `open_facility` adds 1 to `land_level`, `plots` and `used` (`agents/state_projects.rs:606-609`), and `neediest_land` stops at `state_land_max` (389). The plan covers plots and `used` but not `land_level`, so a village reaches the cap by replacing farms. Say that it stays, and test it.

**R7. R6 (givers) in part.** Plan 636: "the row goes, `gifts[tech]` is set, the givers of that bar are dropped. A node finished without a right sets `gifts` as well." The second sentence drops no givers, although such a node will never have a right to end (spec 148). A list kept for ever is also saved for ever. Drop it in both cases and test the second.

**R8. A gift has no giver to name.** Plan 566: `enum Giver { Group(i32), State }`; 572: `give(.., giver, points)  // R9 inside`. The gift "in nobody's name" (636) has no value of `Giver`. The test at 654 expects a flat 2,500 a year, while R9 inside `give` would raise it. Add a separate `gift(..)` without R9 and state that.

**R9. Share price (S5).** Spec 257: royalties of a group "count for tax, dividends and share price". Plan 143 and 638 build tax and payout; the index (1068) says "S4 / S5: nothing to build / 14". Shares are priced per workshop, from its own asking price and debt (`agents/asset_prices.rs:231-235`), so a group's royalties never reach one. Either say how they enter (by `group_dividend`?) or ask for the spec line to be changed; test it.

**R10. Section 12 in part (Task 19).** Spec 344: the race's candidates (temple, wall, checkpoint) come after farmland and the first mine, and a site that waits for wood or tools "keeps its turn until BM4 gives it up". Plan 813-820 mentions neither, though C-H are built after that plan (plan 1). Its Task K7 rewrites `plan`, `site`, `cost_of` and K2 rewrites `start_next`, `finish`. Add both rules and one test each.

**R11. "Can be paid" is checked with another sum.** Plan 146: "`state_excess >= cost_of`". `start_next` checks `bank.spendable(n) < cost` (`agents/state_projects.rs:159-162`). Say that the aether project alone uses the stricter test, and in which function.

**R12. Review focus 3 is not pinned.** Plan 159: "A nation without people, without workshops or without companies ... (Tasks 13, 16)". The tests of Task 16 (715-722) hold no such nation. Add one with the three cases. Focus 1, 2, 4 and 5 have tests.

**R13. "So nothing changes" is not true byte for byte.** Plan 445: "the plot is paid apart from the building ... so nothing changes"; 36 compares "every save section but those whose layout the task changes".
- `found_facility` makes one payment today (`agents/investment.rs:1086-1092`); two make another journal, so Task 9 fails its own check. Name the journal as an exception.
- The vintage is recorded only when that single payment is whole (1105); say which of the two counts.
- `used` rises only if a plot is free (1083); keep that condition for a town that is full.

**R14. A closing that does not exist.** Plan 907: "after an auction nobody won". An auction without a bidder stays open: `close` "keeps a seized facility in custody until a bidder can pay" (`agents/bank_system.rs:410-412`). `close_facility` has three callers: `closing.rs:189`, `income_tax.rs:508`, `start/history/effects.rs:225`. Drop the case; test the closing in the history before week 0 instead (does its plot go on the list?).

**R15. Weekly cost and growth.**
- `reusable_row` asks eleven tables per closed row at each founding; a row referred to for ever is asked again for ever (`has_open_contract` alone scans all carriage and all lots, `closing.rs:62-82`). Collect the referred rows once per call, or keep closed rows in a queue.
- `close_due` runs `can_close` weekly per due workshop, with the same scans. Check the cheap conditions first.
- `ResearchSystem` builds a second `MethodShares` (634) although 477 says "at most once a week". Share it.
- `Rights.abroad` (739) is never pruned: drop an entry when the buyer's nation finishes the node and when the group ends.

**R16. Overlaps with the waiting plans, not all named.**

| This plan | Waiting plan | Shared |
|---|---|---|
| 9, 21, 22 | dispositions Task 10 (`open_farm`) | middle of `open_facility`, closing, auction, bankruptcy; a house's share row must go before the row is used again |
| 19 | building race K2, K7 | `plan`, `start_next`, `site`, `cost_of` |
| 21 (`Work.facility`, 875) | building race K1, K2 | `world/works.rs` and its save; race line 24 allows one version step for the stage, and this plan gives no version |
| 6, 20 (`used`, X1) | guilds R6 | the lift on `DemandForecast.plan` changes what the forecast says of a maker |
| 1, 12 | guilds R16, Q-s | named at plan 55 |

Add this table to the plan and give `world.works` its version.

## Notes

- N1. Plan 279 measures memory by `VmHWM`, which exists on Linux only; this machine is Windows. Say where the span runs, or use the peak working set.
- N2. `existing_producer` (`agents/subsidies.rs:442-`) does not test for a closed row. It matters more once rows are used again; test `level > 0`.
- N3. M5's "free place" for state foundings stands only in decision 15 (122), not in the founding rule (447). Repeat it there.
- N4. R7 at LATE+4 is right: debt service runs in the Commands phase (`agents/debt_service.rs:28-34`) and `state_excess` is not positive for a nation in arrears (`agents/money_ledger.rs:20-34`).
- N5. A bid added by the review at LATE+14 stands until next week's Markets phase (`economy/pricing/reprice.rs:427` clears it): it works as planned.
- N6. X1's second reason works for farms: `forecast_primary` is 1 in both data folders.
- N7. The index covers all rule ids; apart from R7-R10 above no rule was found without a task. The Korean copy has the same 25 tasks and 8 packages.

## Rule decisions made in the plan

Places where the plan itself says who pays, receives, may, or comes first, beyond the spec. Those marked * should go to the user.

| Plan | What it decides |
|---|---|
| 149 * | **State projects take no closed plot** except with a farm tile. Spec 245: "whoever founds next at that place takes it before any other free plot". The former owner may wait although a workshop is founded there |
| 143 * | A **new yearly tax on groups** for royalties and fees, less research and fees paid; the dividend share is passed on to owners. S5 says "count for tax", not how |
| 894 * | The exchange's cost comes **off the former owner's price**; if it cannot change the coins, that plot loses its turn |
| 147 * | A due workshop never recovers, even in good years; a new owner wipes it |
| 138 | A second house only in the same week as the first |
| 134 | House price and upkeep of `Tertiary`; a company's stands in its capital; only the player raises levels |
| 585 | House upkeep that cannot be paid is lost |
| 588 | Only companies and private enterprises found houses |
| 137 | The state stays below private givers who are at work, also where it was first |
| 135 | A term counts paid weeks; a week is paid whole or not at all |
| 133 | A bar filled by gifts before its turn finishes the week the node opens |
| 141 | The player's right starts as kept |
| 142 | Royalty after wages, before dividend, and counted in the buffer |
| 144, 743 | A use bought abroad belongs to the group for good; a workshop without a group can buy none |
| 122 | The investor never founds on a use not yet bought abroad |
| 145 | The quality limit follows the nation of the group's own node |
| 132 | A place outside every nation pays nothing (spec section 16 agrees) |
| 120 | Works are paid to households, machines through the workshop; the reserve that must stay; state mines always calculate |
| 119 | Going back after a failed input is always allowed but uses a place |
| 123 | A type that cannot change is neither ahead nor behind |
| 148, 881 | A closed plot has no book value, its price is a gain; the player's `BuyPlot` takes closed plots too |

## Facility-row tables the plan misses

Compared with rows 1-22 (plan 941-978). All paths read.

1. **`RequestBoard.opted_in`**: saved list of player workshops that post requests, `agents/requests/mod.rs:135`. Row 3 names only posts and escrow. `leave_board` clears it at closing (`agents/requests/settle.rs:133`), so `clear` may assert, but it must be listed.
2. **`BillRoom.secured`** (`agents.bill_room`): `SecuredBill.borrower` may be `Account::Facility`, `agents/credit/secured.rs:25-39`. `can_close` waits for it; still "something open", so group 1.
3. **`TermFunding.borrower`** (`agents.term_funding`): `agents/private_banks/term.rs:67`; the borrower's id is the workshop row (700-706). Lives with a loan; group 1.
4. **`BillTable.holder`** (`agents.bills`): a workshop encoded by `bill_holder_facility`, `agents/production/job.rs:26`; read at `stats/disclosure.rs:434-442`. No code outside tests was found that adds such a row: list it with an assertion, or remove it.
5. **`MoneyOrders.from`** (`agents.money_orders`): `Vec<Account>`, `agents/private_banks/postal.rs:18-27`; a workshop is accepted at 116. The only sender today is the player (`commands/private_bank.rs:169`): assertion is enough.
6. **`CarryingLossKey.owner`** (`stats.history`): `stats/losses.rs:128-137`. Past figures, keyed by group as well; group 3, with that reason.
7. **`ReceiptBook` receipts** (`agents.receipts`): `SettlementLeg.from/to`, `agents/receipts.rs:73-79`. An old receipt of the player would name the new workshop. Group 3; say how old and new are told apart.
8. **`MiningRights` rows without a valid right**: listed as row 9 ("the right of a mine"), but the row stays after a right lapses (`economy/mining_rights.rs:140-146`; removal only at 597 and 774) and holds `share`, `dug`, `dug_last_year`. If `refers` means "a row exists", a mine's row is never used again; if it means "valid", `clear` has work to do, against plan 939 ("`clear` then has nothing to do and asserts so"). Decide and say so.
9. **`ShareCapital.records`**: row 16 clears them, but they are filings of the last five quarters (`agents/share_capital.rs:301-309`), so the past of the old owner. Either move them to group 3 or say that they go.

`every_save_section_is_listed` compares section keys only. `agents.requests`, `agents.contracts`, `economy.markets` and `stats.history` each hold many maps, so a forgotten inner one (item 1) passes. Add a check per field, for instance a destructuring `let Section { a, b, .. }` without `..` in each `clear` or `dump`, so that a new field does not compile until somebody has decided on it.

## The three notes

- **(a) List and test for everything keyed by facility row:** carried out in form (Task 22, plan 938-990: list, `row_table_tests!`, `a_reference_keeps_the_row`, `every_save_section_is_listed`), not yet complete: the nine items above, and the test sees sections, not fields.
- **(b) Trunk nodes sold, never kept, only by the user's decision:** carried out. Plan 1054 asks for it in the report: "only the user decides whether trunk nodes may be sold but never kept". No task builds it ahead.
- **(c) X2 when the former owner is gone:** carried out in plan 150, 884-894 and tests 908-912. The premise "no group that can own a workshop ever ends" fits the code read: only `mark_closed` sets `KIND_CLOSED_COMPANY` (`agents/intermediation/hiring/succession.rs:951-959`). The named functions exist at the lines given; whether each is the *only* way the goods go was not traced. The exchange clause at 894 is a new rule although 150 says "No new rule and no question to the user".

## Not checked

- Nothing was compiled or run; that signatures fit the borrow checker is judged by reading only (R5).
- Task 23 (statistics), the news kinds, and the loader in `fes-data` (hash of a pair of eras) were read in the plan but not traced line by line in code.
- Not traced: where a farm decides to sow (B3 rests on the closing mark and `planned_output`); whether claims in `intermediation` can refer to a closed workshop for ever, which would stop X5 for that row.
- The numbers in the spec's examples and in the tests were not recomputed. Whether the economy moves as hoped (gears, trunk, prices) is a question for runs.
- The four waiting plans were searched for shared files and read at the tasks named in R16, not in full.

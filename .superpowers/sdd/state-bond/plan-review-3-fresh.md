VERDICT: REVISE

Fresh review of `bond-plan.md` against `bond-spec.md` and the C1 tree. The tree is at `50378375`, two report-only commits past `a2f8606e`; `git diff --stat a2f8606e HEAD -- engine` is empty, so the plan's lines apply as written. Paths below are under `engine/fes-sim/src/` unless they say otherwise.

The plan is close. One rule contradicts a user decision, and a handful of steps would make a builder stop or guess. The arithmetic and the coin paths I traced are sound.

## Blocker

**B1. Task 7b rule 2 contradicts [User 12-13d] (Task 7b, Global Constraints, SC11).**
- Evidence: `bond-spec.md:78` (8a, user): "Coins from metal and treasure sold stay plain wallet money ([User 12-13d], unchanged; the user did not reopen it)". The 4c plan, line 23: coins for "metal and pieces" are plain wallet money, "There is no tag on them", and debt service may use them.
- `bond-spec.md:87` (8b, lead's call) sends coins from treasure sold back to the purse. Task 7b builds exactly a tag (`treasure_due`) and takes those coins out of the wallet.
- The plan's Global Constraints quote 12-13d for metal only, so the contradiction is hidden from the builder.
- It is also unreachable today: the crown never offers pieces (`economy/treasure.rs:271`, `offer` is called for households and nobles only), as the plan itself says under SC11.
- Correction: take rule 2 out of C1b. That removes `treasure_due`, `return_treasure_takings`, the `good` argument on `nation_sale_paid` and `SovereignPurses::paid` with their five callers, the first test of Task 7b, and the two sovereign-sale rows of the table. Ask the user. If the answer is yes, build it in C2 with SC11, where the first crown sale appears. Task 7b keeps rule 1 only.

## Should fix

**S1. Task 2 cannot compile as written.** `Fiscal::published: Vec<FiscalYear>` is declared in Task 2, but `FiscalYear` is produced in Task 8. No wire form is given for a struct per nation or for `tax_cover: Option<i64>`. Correction: define `FiscalYear` and its encoding in Task 2 (flat columns, `tax_cover` as `-1` for none, ranges in the read check), or add the column in Task 8 and say the section stays version 1.

**S2. The `STATS_VERSION` question is already answered by the code.** The plan leaves it to the builder "unless … an account tag is written under them". Account and kind tags are written there: `stats/save.rs:900-921` (`wire_enum!`), `STATS_VERSION = 24` at `:35`. Decide it in the plan. New tags are additive and old saves are refused through `agents.bonds` version 2, so "no bump" is defensible; state it.

**S3. Task 4's `debug_assert!` panics on a legal state.** "Both sale sites end with `debug_assert!(state_service_due <= pledge_cap)`". After `E` falls at a new year a nation legally stands above the cap (A7 gives 1000). `sell_state_bonds` loops over all nations (`agents/credit_system.rs:498-540`), so an assert at the end of the function fires in the test profile. Correction: assert only inside the branch where that nation's `raised > 0` (and `paid > 0` in `BuyBond::apply`).

**S4. `sell_holdings` moves face out of the wrong row (Task 5a).** It collects `(issuer, face)` for every row of the seller (`agents/private_banks/invest.rs:56-59`) but the plan passes "the seller's last row". With two rows of one issuer, the first row's face is taken from the last row; `move_holding` then gets `face` above the row's face and leaves negative face and overdue. The same slip is in today's subtraction (`:67-72`), but the plan now calls duplicate holdings legal and adds a load check `0 <= overdue <= face` that would refuse the save. Correction: collect the row index and pass that row; `move_holding` caps at the row's face.

**S5. The `debt_hold` hooks are on the wrong type (Task 5b).** "filled in initialize and on_loaded": `BankState` is a `Component` and has no such hooks (`world/mod.rs:44-61`); they are `System` hooks (`pipeline.rs:47`, called at `simulation.rs:291`). Say `DebtServiceSystem::initialize` and `::on_loaded` fill it. Also note: the world hash is taken from written bytes (`world/mod.rs:655-665`), so `debt_hold` is not in any hash test. Only the explicit `spendable(n) == 0` assertion of `a_behind_nation_is_saved_and_loaded` guards it. Keep that assertion mandatory.

**S6. `close_week` guards (Task 3).** It is placed outside `if let Some(nodes)` (`pipeline.rs:305`), but from Tasks 6 and 7a on it needs `NodeTable` and `NodeBanks` (`raw_state_excess`). State: return unless `Fiscal`, `BankState`, `NodeTable` and `NodeBanks` are all present.

**S7. Task 5b is two tasks.** It holds a new system, the hold, three project rules, the metal gate, 17 tests and six table repairs. Split: 5b = service, arrears, `behind_now`, load check; 5c = the hold and its spenders (projects, metal, Step 3's search).

**S8. Tests that pass on a wrong build, and rules without a test.**
- The pledge add-back (Task 6 step 3, wallet cannot pay the pledge) has no test. Add: wallet drained before the close, `pending` rises, next week's fund gets it.
- `share_shortfall` with Σ owed = 0 and coins available (`&[0, 0], 5`) is not in the list; it is the division-by-zero case.
- The room through `allotment` is tested only for "service <= cap", which a room that is far too small also passes. `one_more_coin_would_not_fit` covers the one-holder split only. Add the same tightness check with the desk's split, or assert that the offers ran out.
- The hold ending: `arrears_end_by_themselves_when_tax_returns` checks `behind_now == 0` but not that `spendable(n) > 0` and `state_excess` is raw again in that same week.
- The grant at the close of week 51 before the snapshot (Task 7a rule 4) has no test.
- `two_runs_are_equal` and the three conservation runs pass with nothing built. That is fine as guards; do not count them as proof of a rule.

## Notes

- **N1. "First system of the week" is loose.** Systems of `Commands` (`commands/mod.rs:157`, `agents/travel.rs:25`) and `Lod` (`agents/lod_system.rs:89`) run before `Environment`. Neither file pays from a wallet (no `BankReserve` or `transfer(` in either). Add both to Task 0 (b) so the builder does not stop there.
- **N2. Behind for one week with a full purse.** Arrears arise at the service of week w, the grant comes at the close of w, payment at w + 1. If w is week 51, `behind_at_year_end` is 1 (`economy/fiscal_year.rs:41`) and the fiscal score is 0 although the purse could pay. This follows from two fixed decisions (the purse is no source of service; the grant covers arrears). The lead should know the effect.
- **N3. Schedule base.** The service step takes `max(face / weeks, 1)` on the whole face; `state_service_due` schedules `face − overdue`. They differ only while behind (room is 0 then); the fund target and the ratio are off by under `overdue / weeks` a week. State it or use one base.
- **N4. Overflow.** `largest_face(cap, cap × state_bond_weeks, ..)` multiplies in `i64`. Use `saturating_mul`.
- **N5. Pre-existing.** `state_bond_weeks = 0` divides by zero in `service_year` as it does today (`agents/credit_system.rs:273`). The config range check could refuse it.
- **N6. Base.** The amendment file is not on the C1 tree (`Docs/superpowers/specs/` has no `state-bond` file). Task 0 Step 1 should name the commit that carries it.
- **N7. SC2 wording.** "The fund then gets the same coins, at most a week later" is not true when the wallet spent them; the add-back covers it. No coin is lost.

## What I verified and found correct

- About 40 `file:line` statements, all right: `credit_system.rs:49/65/75/86/101/229/256/494`, `banks.rs:283`, `money_ledger.rs:19/38`, `fiscal_year.rs:12/21/41`, `pipeline.rs:327`, the archive at `stats/aggregate.rs:1093-1112`, `coinage_system.rs:30-52`, `coinage.rs:343`, `metal_purchases.rs:63/118/211`, `treasure_demand.rs:22`, `treasure.rs:164`, `lender.rs:373`, `shares.rs:379`, `upkeep.rs:340-352`, `tax/weekly.rs:669/695`, `share_capital/companies.rs:134-152`, `stats/journal/week.rs:98`, `world/mod.rs:53`, `simulation.rs:287`, `invest.rs:66-72`, `commands/bonds.rs:100/130/238-251`, `bond_desk.rs:321/441/445-530`.
- Tags: accounts 0 to 20 and kinds 0 to 46 are used, so 23, 24 and 47 are free.
- `transfer` pays at most the payer's balance (`stats/journal.rs:886-927`), so no fund, purse or wallet goes negative through the new moves.
- The desk's split is monotone in the amount (`bond_desk.rs:488-507`: postal first, then `floor(want × offer / offered)`), so the binary search is valid.
- `service_year` is monotone in the face and a later year is never larger (reasoned, not run).
- Only `invest.rs:67` and `commands/bonds.rs:248` change bond faces outside the desk and the service, so Σ(interest + overdue) holds between services and the load check is sound.
- The court's purchase needs no `Account::spendable` on its path (`economy/settlement.rs:603-640`, `settlement/charges.rs:82-127`).
- `need` at 0 while held is safe at its three readers (`metal_purchases.rs:151/188/389`, `treasure_demand.rs:27`).
- Secured bills are lent by groups only (`agents/credit/secured.rs:180`), so no `Interest` reaches a wallet outside `lender.rs:373`.
- Coins: pledge, fund return, service, grant and mint split are all journal transfers between existing balances or from `Genesis` under `Mint`. I found no creation, loss or double count, and no state that keeps coins while in arrears beyond the one-week lag of N2.

## Not checked

- Nothing was built or run.
- Every `Fee`, `Transfer` and `Tax` site for its payee; I sampled seven `Fee` sites and none paid a wallet.
- The full list of spenders behind `spendable` and `state_excess` (Task 5b Step 3 searches it).
- How two `BuyBond` commands in one turn are validated against the room.
- The table of broken tests, line by line.
- The `fes-data` config parser beyond `fields.rs:41/427`, `defaults.rs:562`, `mod.rs:162`.
- `fes-golden`, `fes-save` internals, the Korean copies and the 4c plan edits of Task 9.

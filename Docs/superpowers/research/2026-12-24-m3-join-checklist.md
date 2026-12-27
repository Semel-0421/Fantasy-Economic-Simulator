# M3 join: order of work and open list (2026-12-24)

Kept by the lead session. A working list, not a plan: it gathers what the plans, the decision log and the reports already say has to happen at M3, in the order it can be done. Nothing here changes an approved rule or value. Korean copy: `2026-12-24-m3-join-checklist.ko.md`. Source of each line: `2026-12-23-decisions-and-patch-log.md` (same folder) and `Docs/superpowers/plans/2026-12-14-plan4-execution.md`, sections 2, 5 and 10.

## 1. What has to be joined first

| Package | Branch | State on 2026-12-24 |
|---|---|---|
| Plan 4c C1, C1b, C2; statistics history and GDP; merchant facility demand; stock market and aid Task 2 | `claude/plan4a-impl` | joined |
| Seasons stage 1 | `claude/seasons-stage1-build` | joined 12-24 (`46d32f59`) |
| Hex trails with closed facilities | `claude/hex-trails-build` | joined 12-24 (`cc444179`) |
| Plan 4c C3 and C4 | `claude/eager-planck-4wbhpn` | joined 12-24 (`4b98399a`); benches, `coinage_report`, the long test and Task 7 Steps 1 to 4 owed at step 4 |
| Merchant exits | `claude/merchant-exits-build` | joined 12-24 (`7a4c854f`) |

**M3 started 2026-12-24 (user).** The tree is frozen at `062f4c53`. Known failure of the full default suite until the balancing pass: `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price` (user 12-24). **From 12-25 there is no known failure:** that test was removed with the other tests that pin records (user 12-25); the bound on kept grain stays a task of the balancing pass. Step 2.1 runs on `claude/eager-planck-4wbhpn`.


Each join: review PASS, the full default suite on the merged tree, engine and data equal to the branch, an entry in the decision log.

## 2. Order at M3, on one frozen tree

**Changed by the user on 2026-12-25:** steps 4 to 6 (long runs and benches, fixtures, balancing) move behind step 8. The merge to `rust-port` follows the map work, its reviews and the full default suite; records are made on the merged tree. Tests that pin recorded numbers are removed before the merge, and only technical faults are fixed (decision log, 12-25).

1. **Freeze.** Every package of section 1 joined; no builder writes to `claude/plan4a-impl`.
2. **Changes that move every number, before any fixture is recorded.** In this order, each as its own commit with the full default suite after it:
   1. the `log2` switch in `demand.rs` to `Fx::log2` (differs by one raw step from the old one);
   2. the silver unit move (1 gold = 100 silver; the engine already counts in silver, the data files move). Steps 2.1 and 2.2 are joined (12-25, merge `0ac1655e`).
   3. **the map work** (user 12-25; order set by the lead): land first, territory and movement on tiles, ports and sea lanes. Design `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md` on `claude/tile-territory-design`, approved by the user 12-25; next the plan, then build and review. It changes travel times, roads and tags, so it stands before every long run, fixture and balancing value. The repairs that stood before it are joined (12-25, merge `446813fa`).
3. **Milestone gate** (execution plan, section 2): the package gates; `cargo nextest run --workspace --all-features` once; the long tests (`--profile long --run-ignored only`), in the cloud.
4. **Long runs and benches**, in the cloud, asked once for the M3 join (user 12-22): the 10-year and 30-year runs, the bench of C3, the three report examples (`finance_report`, `coinage_report`, `metals_report`).
5. **Fixtures re-recorded** (`fes-golden record`, every file and reason listed). From here the four C# parity tests of `fes-data --test config` and the system-order test `quarterly_facility_sales_registered` must pass or be retired by decision; hash equality with the old fixtures is no gate (user 12-08). **12-25:** the C# parity tests and the comparison with the system list were retired (user's order to remove tests that pin records); the facility sale test stays as a rule test under the name `the_quarterly_facility_sale_runs_in_finance`.
6. **Balancing pass** (section 3), values only, after the fixtures so that each change is measured against one baseline.
7. **Redesigns the user takes at M3:** the two road faults of hex trails (`share_capacity` over more ways out; requests refused where the shortest way is a trail out of range). Both sit on the tables that the map work changes, so the lead proposes to settle them there (2.3, stage 3 of the design).
8. **Review of Plan 4c as a whole, then the push and the merge to `rust-port`** (benches and long runs are not repeated at that merge).
9. **After M3:** V44 client fitted to the new engine once; era-change research; web refit; Plan 2's six baseline failures re-checked.

## 3. Balancing list, gathered

Values are not tuned before M3 (user). Grouped by what has to be measured together.

**Food and seasons.** Aim (user 12-24): seasons make a price difference over time; makers turn the plenty into preserved food when supply is high; warehouses stock it so that spoilage stays small.
- Staple markets sold out more than 8 weeks: free data 8 (baseline) and 9 (seasons), fullscale 1,311 and 1,330; the same 150 flour markets in both. Task 9's limit is judged against the baseline until then.
- One new case with seasons (free data, flour, market 12, 30 weeks), cause not traced.
- The seasons report's own list (R-b, R-d, R-e, R-f).
- City necessities met 24 to 29%, population flat (GDD roadmap).

**Merchants.** Why merchant rows stand at 0 coins (run 7): tolls, fees, starting coins, surplus levy rate, wage levy rate (about 2% of outflow in run 7). Consignment or credit for a group without coins is not decided.

**Facilities.** A price above every facility's cap in a near-empty market. A facility whose capacity rounds to 0 reads 1000 permille utilisation. Facilities that never close (a good no market takes, an owner who cannot pay or sits on another continent); the one-year wait of `can_close`; `facility.close_loss_years` is 999 in the shipped data.

**State and money.** How often one bad week of bond sales sets the unsold figure for a year. Fewer bond issuers in the first year with trails (three seeds: week 26 6/0, 1/0, 1/2; week 52 10/3, 4/4, 7/6; week 78 15/12, 12/8, 14/12; cause not looked for).

**Roads and trails.** Vehicle and paving factors have no bounds in the config. Licence by direct route against price by shortest path. The forecast priced by the direct route was taken back and waits here.

**Map (from 2.3).** Open charge against road charge (about 6 to 1). Time in hills (500 today, about 400 in history). Sea lanes of 4 weeks against 6 to 8. State toll income, which falls when tolls stand at territories and ports only. New state spending on harbours and highways once the large map has ports. NPC merchants choosing the cheapest way within 8 weeks, no longer the fastest. The danger of open ground.

**Scenarios.** S3 earned about 38,600 gold against a target of 3,000. S2's price sentence (about 140) checked again; its web translations then change once in every file of `web/src/i18n/scenario/`, and `web/tests/scenario-i18n.test.ts` is red until then.

**Run time.** The fullscale three-year run takes 58.6 min with seasons and 69.8 min without, near the 3,600 s limit of the long profile.

## 4. Open before M3 can start

- (settled 12-25) The timing of the silver unit move: joined with step 2.
- Whether C3 and C4 start as soon as the three builds are joined (the plan's order says yes).
- Noble loans and character rules (manor and patronage): not part of M3, listed so that it is not lost.
- Outside holders of a closed facility get cash only; whether its goods are valued for them is not decided.

## 5. Not checked while writing this

The C3 and C4 task lists were not re-read against the code of today. The list of known failures in `Docs/superpowers/testing.md` was not compared with the last full suite. The seasons items R-b to R-f are named, not copied.

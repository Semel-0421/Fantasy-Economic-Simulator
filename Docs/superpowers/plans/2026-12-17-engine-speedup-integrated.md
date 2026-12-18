# Engine speed-up — integrated plan · 2026-12-17

This is a planning and review document. Engine implementation and benchmark runs start only after the owner gives approval.

This document merges the sources below after cross-checking them, and it replaces Task 3 onward of `2026-12-16-engine-exact-speedups.md`.

- Research report: `../research/2026-12-16-speedup-direction/README.ko.md` and the 6 files under `notes/`
- Codex independent review: `../research/2026-12-16-speedup-direction/codex-independent-review.ko.md` (commit 3620919)
- Antigravity independent review: `../research/2026-12-16-speedup-direction/independent-review.ko.md` (commit a3cb9bb)
- Per-item verdicts across the three sources: `../research/2026-12-16-speedup-direction/three-way-comparison.ko.md`
- The two round-2 independent reviews (Codex 4cf16d9, Antigravity d80c9ee) and their verdicts: `../research/2026-12-16-speedup-direction/round2-comparison.ko.md`
- Raw instrumentation data: run A (`…task2-run1.csv`) and run B (`…task2b-run1.csv`) in `../research/2026-12-16-engine-exact-speedups/raw/`
- Direct code check: `engine/fes-sim/src/` at commit e1edf93 (read-only, 2026-12-17)

Markers: [re-aggregated] a value recomputed from the raw CSV data. [code] a fact checked directly in the code. [source] a value reported in the literature. [estimate] a projection made in this document. All measured values are fullscale, seed 1, 52 weeks of play, a single measurement, taken on a shared 4-core Linux machine, and are reference values only.

## 1. Goal and conditions

- **Final goal**: cut the total fullscale 52-week run time to 10% of the current value. Run B baseline: 179.2 s → 17.9 s [re-aggregated]. This value is a reference from a shared Linux machine. Pass or fail is judged by the before-and-after ratio of the same build on a Windows reference machine (decision item in section 11).
- **Decision criteria (owner decision, 2026-12-17)**: few errors, a good player experience, and easy maintenance. A change that meets these criteria is allowed even if the result for the same seed differs from the previous version.
- **Always kept**: determinism (the same seed and input give the same result), accounting correctness, NPC and market counts, compatibility with existing saves (old saves can still be read).
- **Allowed**: changes to calculation order, processing timing or rule details that make the numeric results differ. Each such change is handled on its own and goes through the procedure in section 8.2.
- **Release target**: Steam native desktop, Windows first. wasm/browser is not used.
- **Structure**: keep the object-oriented design and module boundaries. Waste is removed through "index objects built once per turn or per pass".
- **Order principle**: do the result-preserving changes (stages 0–6 and the P stages) first. Do the result-changing changes (R stages) one at a time, and only if those are not enough. A before-and-after per-turn comparison catches errors most cheaply when the result is preserved. The preliminary parallelization study (P0) and the shareable design of the indexes start from the beginning.

## 2. Corrections to earlier figures

The earlier report and the early-morning report of 2026-12-17 contained three errors. Codex's remarks are correct, and they were re-checked against the raw data.

1. **Closing turns omitted.** Only 48 turns were counted; the 3 quarter-close turns and 1 year-close turn (16.8 s in total) were left out.
2. **Runs mixed.** One table combined the hiring queue from run B with everything else from run A.
3. **"31 s unattributed" and "5.8x ceiling".** Time outside the instrumentation is only 0.01 s [re-aggregated]. The 31 s was named systems (labor, banks, company tax, non-wholesale merchants, and so on). "Removing every known bottleneck gives 5.8x" is a calculation for the 9 selected items only and is not a ceiling for the whole engine. This document does not use it.

### 2.1 Time by turn type [re-aggregated]

| Turn type | Count | Run A (s) | Run B (s) |
|---|---:|---:|---:|
| Ordinary | 44 | 60.20 | 57.08 |
| Quarter-open | 3 | 70.26 | 70.77 |
| Year-open | 1 | 33.05 | 34.57 |
| Quarter-close | 3 | 13.43 | 13.01 |
| Year-close | 1 | 3.93 | 3.75 |
| Total | 52 | 180.87 | 179.17 |

The difference between the two runs comes from instrumentation code and machine load, not from any optimization. All calculations below use **run B only**.

### 2.2 Time by system, non-overlapping breakdown [re-aggregated, run B]

| System | Seconds | Turns where it mainly occurs | Main items contained |
|---|---:|---|---|
| Hiring queue `begin:queue_facility_hires` | 43.92 | quarter-open, year-open | direct-shipment planning 37.25 (row iteration 24.07, non-direct comparison 12.68), stage/unstage 5.54 |
| Merchants `agents.merchants` | 28.24 | ordinary | wholesale bids 20.31 (retail queue 15.52, scheduling 3.35, other 1.44), execution 3.54, demand update 0.58, undecomposed 3.80 |
| Quarter-open `begin:open_quarter` | 24.69 | quarter-open, year-open | eviction handling 19.60 (including checkpoint capture 12.89), continuing-firm settlement 3.44 |
| Remote sale `agents.facility_remote_sale` | 18.63 | quarter-open, year-open | `best_sale` 17.53 (non-direct 10.84, direct 1.16) |
| Contracts `agents.contracts` | 13.95 | year-open | signing loop 13.57 (`carriage_sides` 12.30) |
| Stats close `finish:stats` | 11.23 | quarter-close, year-close | journal archive 9.39 (compression 8.95), fold 1.14 |
| Labor `agents.labor` | 7.33 | ordinary | wages 7.31 |
| Pricing `economy.pricing` | 7.00 | ordinary | `serve_own` 4.99 |
| Operating arrears `finish:operating_arrears` | 6.46 | ordinary | payments 6.45 |
| Banks `agents.banks` | 4.54 | ordinary | auctions 4.06 |
| Production `agents.production` | 4.12 | ordinary | jobs 3.01 |
| Company tax `finish:company_tax` | 3.34 | ordinary | |
| Requests 2.30, credit 1.44, other 2.00 | 5.74 | ordinary | |
| Total | 179.17 | | |

Destination search time is contained within the items above (22.47 s for hiring, 8.94 s for remote sale). Do not add it separately.

- **Instrumentation cost note.** The hiring queue in run B is 3.5 s larger than in run A (40.42 s), which was taken before the sub-instrumentation was added. The machine load also differed between the two runs, so it cannot all be called instrumentation cost. Still, the hiring queue value in run B may be larger than the real one.
- **Time not analyzed.** Eviction handling outside checkpoint capture 6.71 s, merchant execution 3.54 s, merchant undecomposed 3.80 s, production 4.12 s, requests 2.30 s, credit 1.44 s, sale-currency update 0.81 s. The total is about 22.7 s. It is decomposed in stage 0.

### 2.3 What the goal requires [re-aggregated, computed]

- Ordinary turns alone take 57.08 s. Even if all open and close costs went to 0, a further 3.19x improvement would still be needed.
- So reaching 10% requires cutting open turns and ordinary turns **both** by a large amount.

### 2.4 Items that get slower as the run gets longer [re-aggregated, run B ordinary turns]

| Item | First 8 turns avg | Last 8 turns avg | Ratio |
|---|---:|---:|---:|
| `bank/auctions` | 17.3ms | 232.4ms | 13.5x |
| `pricing/serve_own` | 76.4ms | 111.5ms | 1.46x |
| `production/job` | 47.1ms | 67.2ms | 1.43x |
| Ordinary turn total | 1,259ms | 1,625ms | 1.29x |
| One checkpoint capture (turn 26 → turn 65) | 122.9MiB, 104ms | 187.3MiB, 150ms | 1.52x |

A one-year measurement cannot tell the cost of a long run (30 years). The cause of the bank auction growth was confirmed in the code (section 4.3). About 59% of the growth in ordinary turns is auctions [re-aggregated]. Checkpoint capture grows because it re-serializes the archived journal periods every time (section 4.4).

## 3. Comparison with the Codex review

The full verdict table across the three sources, including the Antigravity review, is in `three-way-comparison.ko.md`. The table below covers only the items where my check differed from Codex.

| Topic | Codex | Result of direct check | Adopted |
|---|---|---|---|
| Turn totals, run separation | Include closing turns, separate by run | Reproduced with the same values [re-aggregated] | Codex adopted |
| 5.8x ceiling | Do not apply the ceiling of selected items to the whole | Time outside instrumentation 0.01 s [re-aggregated] | Codex adopted; ceiling wording removed |
| Shared key of the destination list | (origin, good, period) | For hiring and sale the period is a constant, so (origin, good) suffices, and the two passes of the same turn can share it. Only the opening evaluation needs the period [code: `quotes.rs:261,320-330,645`] | Key unified as (origin, good, period). Lifetime starts at one pass; sharing across passes is decided later |
| Zero-load early return | Prefer comparing returns before load. A prediction failure may be classified as a row failure | `load` is a pure read, and when `units <= 0` it becomes `None` before prediction. Row-failure classification affects only instrumentation counters [code: `quotes.rs:514-608,782-831`] | Early return adopted. Condition is `units <= 0`, not `cap <= 0`. Classification risk is limited to instrumentation, so not applicable |
| Row-level precheck | Not mentioned | Most causes of zero capacity are row conditions unrelated to the destination (vehicle ready, request board, storage wait, in transit, hiring record). In the hiring pass the capacity itself is independent of the lot, so reuse across lots is exact [code: `carriage/facility_direct.rs:85-170`] | Additionally adopted. A direct way to cut the 83.03 million calls |
| Retail region reordering | Collect and sort sub-regions per cell | Confirmed. Each call gathers and sorts the subtree and recomputes node-common terms per good [code: `demand_forecast.rs:583-755`] | Codex adopted; sharing of node-common terms added |
| Repeated first-wholesaler lookup, tax-rate collection | First-wholesaler lookup, tax-rate vector collection | Confirmed. Runs per cell but depends only on (node, dealer, turn) [code: `markets.rs:185-188,353-383`] | Codex adopted. Pitfall: `caches.dealer` is the "last" wholesaler and cannot be substituted |
| Full ownership scan in auctions | Possibility raised, growth cause unconfirmed | Cause confirmed. Failed auctions are never removed and are retried every turn, and each retry scans all lots, bills, movements and groups [code: `bank_system.rs:195-200,403,441,452`, `lots.rs:353-357`] | Reflected as a confirmed cause. The retry rule itself is not touched (decision item in section 7) |
| Cargo lookup overcount | Counter accumulates the full length; search stops on first hit | Partly right. True for `quantity_of`, but `load_of` and `collect` always scan the whole table [code: `cargo.rs:447-457,688-720`] | "3,150 rows per lookup" is used only as an upper bound. Actual visit counts are measured first |
| Contract signing | Final freight cannot be shared; only common-path input should be separated | Per-party computation is right. But there is more party-independent work done twice per pair (origin row list and reservation check, company profit map regeneration, trait table allocation) [code: `carriage_plan.rs:66-69,121-131,273,312`] | Adopted with wider scope. Invalidation on signing or reservation change is required |
| Journal compression | Zlib level 6; check impact before changing | Confirmed. The compressed bytes go into the save, so changing it changes the save bytes. Old saves are still read as before [code: `journal_archive.rs:17,120,152-198,284`] | Approval item |
| Checkpoint capture reduction | Approval required; do not delete on the grounds that restore was not observed | Agreed. Restore is a reload, not a rollback, so a narrowed snapshot must reproduce what is re-derived too [code: `hiring/checkpoint.rs:23-44`] | Codex adopted, approval item |
| Verification standard | Exclude golden hash comparison | The owner approved "per-turn state digest comparison before and after the change" on 2026-12-16 | Use per-turn state digest comparison together with invariants (section 8). Keep the repository rule `fes-golden check` as well |
| Reachable speedup | Sensitivity 1.45–2.30x depending on assumptions | Range overlaps the stage-by-stage estimate in section 6 | Section 6 adopted |

## 4. What the waste is and how to fix it [code]

### 4.1 Hiring queue and remote sale (`agents/facilities/remote_sale.rs`, `remote_sale/quotes.rs`)

- **Destination list.** The inputs are only the market layout, the road distance table, the origin, the good and the period. Owner, lot, quantity, license, vehicle, stage/unstage state and assignment status are not inputs. There are no random numbers and no error paths. Inputs do not change inside the lot loop. The market layout and road table are replaced only by history application in the opening segment and by loading.
  - The order is ascending node number and is used for tie-breaking, so it must be preserved.
  - `plan_opening` (`remote_sale/opening.rs:271`) uses a different list in nearest-first order. Do not merge them.
- **Zero-load calls.** When `units <= 0`, `load` (price, exchange rate and demand lookups) runs first and its result is then discarded. The lookups are pure reads.
- **Row precheck and capacity reuse.** Of the conditions that make a row's capacity 0, only those independent of the origin, such as storage wait and in transit, can be reused per row. Vehicle ready depends on the origin, and an existing-hire row checks the facility group (`carriage/facility_direct.rs:39-46,173-183`). So the reuse key is (row, origin), and an existing-hire row adds the facility group. The capacity value is per (row, origin, destination, good). The sale pass changes contracts and cargo each time a sale succeeds, so it invalidates then.
- **Unit-price reuse.** The expensive part of `load` is the unit price, which depends only on (destination, good, owner currency).
- **What must be kept.** Row order, tie rule under strict comparison, existing-hire priority, the comparison record before the assignment check (`compared`), and the final quote per lot. The comparison record is kept even for lots that are not shipped, and it enters the jurisdiction utilisation of the next quarter (`carriage/utilisation.rs:53-64,147-155`).
- **Sharing candidate calculations.** Lots with the same (origin, good) can share the destination list, the row precheck and the unit price. Per-lot order, owner, quantity, comparison record and assignment are still handled lot by lot. This removes most of the repetition with the same result, without the rule change that evaluates grouped lots once (R4).
- **Cargo table scans in stage/unstage.** Each lot triggers 4 full scans of the cargo table (the 2 stage scans miss and run to the end; the 2 unstage scans hit at the last row). This is 5.54 s in the hiring queue [re-aggregated], and the undecomposed 5.53 s in remote sale appears to have the same cause [estimate]. An internal cargo-table index removes only the scanning.
- **What is not done.** Stage/unstage itself is not skipped or replaced with a read-only evaluation. The non-direct review reads the staged cargo, and it has not been confirmed that unstage restores row order exactly.

### 4.2 Wholesale bids (`agents/merchants/system.rs`, `agents/demand_forecast.rs`, `economy/markets.rs`)

- A single retail-queue call redoes everything: subtree collection, sorting, per-sub-region close and road checks, weekly order calculation, and shelf and wallet map construction. It is called 7.72 million times [re-aggregated].
- There is no order dependence between calls. The world is read-only, and wallets and shelves are built fresh on each call.
- Shareable: the sorted sub-region list per node (valid until the tree and roads change), the reachable flag per (target node, close turn), the common demand term of a node (valid only within a pass, because household cash changes between stages), and the shelf original.
- Not shareable: the weekly order depends on the cell's price, good, specialty status and payer, so it is computed per cell (`demand_forecast.rs:583-621`). The virtual wallet and the virtual consumption balance are kept separately per target.
- The evaluation only reads the world and has no random numbers, ledger or event records (`economy/markets.rs:127-212`). Evaluating in parallel per good and collecting in the original order gives the same result (P1).
- Approach not used: summing subtree results from the bottom up. The call result differs per target (the target cell's remainder handling, target-based conditions, shortfall handling order, shared wallets), so the same result does not come out. The road cost has an 8-turn travel cap (`world/road_distance.rs:8`), so reachability does not carry across stages. The payer's wallet is also deducted across its own cell and the upper cells, so summing would spend the wallet twice.
- Scheduling section (3.35 s, 1.65 million calls [re-aggregated]): each cell scans the whole group to find the first wholesaler and allocates a tax-rate vector. Build a per-node "first wholesaler" table and per-dealer tax rates once per pass. `caches.dealer` is the last wholesaler, so it is not used as a substitute.
- The 3 callers in other stages (`commands/trade/resale.rs:80`, `agency/offer.rs:669`, `remote_sale/opening.rs:479`) do not share pass-scoped values.

### 4.3 Repeated searches in ordinary turns

- **Bank auctions.** Failed auctions are never removed and retry closing every turn, and each attempt scans all lots. A failure is not permanent. A later player bid or household purchase may win it (`agents/bank_system.rs:402-455`). Building the "set of facility accounts holding ownership" (including the owners of lots, bills and request movements) once per pass, and rebuilding it only when a winning bid succeeds, gives the same result.
- **Arrears, wages.** `fund_group_cash` (`intermediation/hiring.rs:59-95`) scans all agents when group cash runs short. `payable_without_reserve_limit` also scans everything for debts that need currency conversion. The counter values (210,671 and 165,836 times [re-aggregated]) also count the calls that stop early, so they are only an upper bound on the real number of full scans (`hiring.rs:71-78,484-494`). The real visit count is measured in stage 0. Build an "employer group → row list (ascending row number)" per pass. Moving the limit calculation after the payment is not used (it reads values that the payment changes, so the result would differ).
- **Weekly company tax.** Every week it scans the whole quarter-accumulated journal and picks only this week's (`tax_books/postings.rs:189-190`). The 28.12 million records [re-aggregated] is the sum of the journal lengths at the time of observation and is not equal to the visit count. Remember the journal length at week start and read from there, keeping the turn condition and absolute indexes.
- **Pricing.** When foreign currency or proxy stock is present, the whole shelf is copied. A cap would change results, so switch to lazy iteration in the same order. A lot whose exchange fails is skipped and the next lot is tried (`economy/pricing/reprice.rs:138-150`), and the loop changes the shelf, so the lazy iteration must see the same shelf state as at the time of the copy. Also reduce the per-cell exchange-budget cloning and vector allocation.
- **Merchants.** The calendar is regenerated 2 or more times a week. Share the one that was built. Skipping the idle-group aggregation in mode 1 is handled in the LOD aggregation code removal plan.
- **Continuing-firm settlement (quarter-open, 3.44 s).** Each tax group filters the journal. Batching it into one pass is done only after confirming nothing reads the journal between iterations.
- **Not analyzed.** Production, requests, credit, merchant execution, merchant undecomposed, eviction handling outside checkpoint capture, NPC loan search. Decide after stage 0 instrumentation (section 2.2).

### 4.4 Contract signing, cargo, checkpoint capture, journal

- **Contract signing.** 13.57 s in a single year-open turn. The per-origin row list is already built only once (`contract_system/carriage_plan.rs:52-64`). The remaining repetition is: computing the options of both parties for every pair first (`signing.rs:133-142,212`), re-judging available rows, the company profit map rebuilt on every call (`carriage_plan.rs:273`), and cargo collection. First check whether own transport is enough, and compute the external options only when it is not (option computation is pure). Evaluating pairs in parallel is P3.
- **Cargo table.** Row order is meaningful, and deletion works by moving the last row. The index must be an auxiliary map that does not touch row order, updated on add, delete and load. A single lookup (`find`) differs from collecting everything for a holder (`collect`, `clear`, `load_of`) (`agents/cargo.rs:463-465,689-720`). Keep both a (holder, good) index and a holder → row list (ascending row number) index.
- **Checkpoint capture.** Serializes the whole world and the stats section (including every archived period). It gets more expensive as the run gets longer (section 2.4).
  - The only place that uses the archived journal periods is `finish:stats` at quarter-close (`stats/aggregate.rs:991`), and every checkpoint capture is inside `begin:open_quarter`. The archived periods do not change between capture and restore. So leaving them out of the capture and keeping them as they are at restore gives the same result (stage 6). The archived periods sit in the middle of the stats section, so a separate format for checkpoint capture is needed, and the fact that `stats_version` and the reconciliation check read the archived periods must be handled (`stats/save.rs:35-46,83,221`).
  - The 115 captures in run B are 111 succession, 4 quarter-open and 0 eviction-only [re-aggregated]. Removing the double capture gives no gain in this run.
  - The three call sites have overlapping restore scopes: the opening retry loop (`hiring/lifecycle.rs:242-265`), just before the receiving group is created (`:892-917`), and one succession (`succession.rs:574-578`). A restore reloads the section, the exchange budget, the capitalization record, the trip statistics, the sale currencies, and cuts the pending events (`hiring/checkpoint.rs:56-69`). They cannot be replaced by a single bulk cancel.
- **Journal archive.** `miniz_oxide` backend, zlib level 6. There is one compression call, it owns its input, and it is deterministic (`stats/save/journal_archive.rs:282`). Handing it to another thread and waiting only when the bytes are needed leaves the saved bytes unchanged (P2). But the next turn's checkpoint capture reads the compressed bytes, so stage 6 must come first for this to pay off.

## 5. Index design

There are five principles.

1. An index is derived data. It is not put in the save. The engine saves through `Component::write/read`, so pass-local objects and services are excluded automatically.
2. One object per index. The constructor takes a read reference to the world, the lookup API is read-only, and invalidation is an explicit method.
3. Iteration order must equal the existing full scan. Hash-map iteration is not used for results.
4. For each index, put a shadow check under the `testing` feature that asserts "index result = existing full-scan result".
5. Make every index an immutable object that can be shared between threads from the start. Build it once before the loop (`build(&world, &services) -> index`). A lazy cache filled inside the loop is not put inside the index as a `RefCell`; it is split out as a temporary object per worker. This way the indexes do not have to be rewritten in the P stages.

| Index object | Owner | Key → value | Lifetime | Update / invalidation | Memory [estimate] |
|---|---|---|---|---|---|
| Destination index | `QuoteInputs` (pass-local object) | (origin, good, period) → list of (node, cell), ascending node | One pass | None (inputs are fixed during a pass). Paths without `QuoteInputs` keep the existing per-lot `OnceCell` | To be measured. "Average 17" is a lot-weighted average, not the length per key |
| Row capacity record | `QuoteInputs` | (row, origin) → precheck result (an existing-hire row adds the facility group), (row, origin, destination, good) → capacity | One hiring pass. Cleared on sale success in a sale pass | Sale success, cargo or contract change | Only rows that pass the precheck are recorded. To be measured |
| Unit-price record | `QuoteInputs` | (destination, good, currency) → unit price | One pass. Cleared on sale success in a sale pass | Price or exchange-rate change | Under 1MB |
| Retail region index | Service next to the road distance table | node → sorted sub-regions | Whole run | Rebuilt when tree or roads are replaced (history application, load) | Node count × tree depth × 4 bytes |
| Bid pass record | Wholesale-bid preparation object | (node, close turn) → reachable / payer, node → common demand term, node → first wholesaler, dealer → tax rate. The shelf is read from the original, and only the virtual consumption balance is kept per target | One bid pass | None (fixed during a pass). Do not share with other stages | To be measured. Iterate per good to reduce the number of cells alive at the same time |
| Ownership account set | Local object of the auction close function | Set of facility accounts (owners of lots, bills and request movements) | One pass | Rebuilt when a winning bid succeeds | Facility count × 8 bytes |
| Group row list | Local object of the wage, arrears and tax passes | employer group → row list | One pass | On hiring change (confirm before implementation that none occurs during a pass) | Agent count × 4 bytes |
| Signing pass record | Local object of the signing loop | Available-row judgement, company profit map, trait table (the per-origin row list already exists) | One signing pass | Contract signing, reservation or cargo change, only for the affected rows | Under 1MB |
| Cargo auxiliary index | Inside `CargoTable` (fields made private) | (holder, good) → row number, holder → row list (ascending row number). Lookup only | Same as the table | On add; on delete, reassign the moved row; on load; on checkpoint restore. Excluded from table equality comparison. Uses the repository's `IntMap`, no new dependency | Row count × 16 bytes |
| Weekly journal position | `Journal` | record / accrual / good lengths at week start | One week | Week start, clearing at quarter-close, load | A few dozen bytes |

Pass-local objects have short lifetimes, leaving little room for invalidation mistakes. Indexes that live for the whole run (retail region, cargo) are implemented only after every update point has been enumerated.

## 6. Stages and re-estimate

The baseline is run B at 179.17 s. All savings are [estimate]. The calculation method was changed to remove the double counting pointed out in the round-2 review.

- A saving is subtracted **only from the remaining time of that system**. A later stage cannot subtract more than the earlier stages left.
- Savings by ratio (build settings) are applied once, at the very end.
- Savings without a basis (repetition not yet found, time not analyzed) are not put into the cumulative total.
- The two ends of a range are the cases where every item is at its best or at its worst at the same time. The real result lies between them. At each stage, re-measure every parent row and correct the next stage's numbers with that measurement.

### 6.1 Result-preserving changes, single thread (stages 0–7)

| Stage | Target (run B) | Method | Expected saving (s) | Cumulative after stage (s) | Cumulative factor | Correctness risk |
|---|---|---|---:|---:|---:|---|
| 0 | Baseline instrumentation and verification groundwork | Windows baseline measurement, shadow-check scaffold, more invariants, per-section comparison tool, memory instrumentation, real visit-count instrumentation, decomposition of the about 22.7 s not analyzed, preliminary parallelization study (P0) | 0 | 179.2 | 1.00 | None |
| 1 | Hiring queue 43.92 | Destination index (−20 to −21.5), zero-load early return with row precheck / capacity reuse / candidate-calculation sharing (−4 to −9), internal cargo-table index (−2 to −5) | 26–35.5 | 143.7–153.2 | 1.17–1.25 | Medium: order, ties, invalidation, index update points |
| 2 | Remote sale 18.63 | Same destination index (−8.3 to −8.7), same cargo index (−1 to −4.5), shared origin-common search for non-direct (−0 to −2) | 9.3–15.2 | 128.5–143.9 | 1.25–1.39 | Medium: invalidation after a sale |
| 3 | Wholesale bids 20.31 | Retail region index, shared node-common terms, shared shelf original (−5.4 to −10.1), first-wholesaler table and per-dealer tax rates (−1.3 to −2.3) | 6.7–12.4 | 116.1–137.2 | 1.31–1.54 | Medium: respecting pass scope |
| 4 | Repeated searches in ordinary turns 35.44 (auctions 4.06, wages / arrears 13.79, company tax 3.34, continuing-firm settlement 3.44, pricing 7.00, merchants undecomposed 3.80) | Ownership set (−2.5 to −3.8), employer index (−4 to −9), weekly journal position (−1.5 to −2.8), settlement batching (−1 to −2.5), lazy iteration (−1.5 to −3.5), shared calendar (−0 to −1.5) | 10.5–23.1 | 93.0–126.7 | 1.41–1.93 | Low to medium |
| 5 | Contract signing 13.95 | Lazy evaluation with own transport first, pass record of available rows and profit map, use of the cargo index | 6–10 | 83.0–120.7 | 1.48–2.16 | Medium: invalidation on signing |
| 6 | Checkpoint capture 12.89 | Leave the archived journal periods out of the capture. Keep them as they are at restore | 3–5.5 | 77.5–117.7 | 1.52–2.31 | Medium: separate format for checkpoint capture |
| 7 | Second instrumentation and build | Remove repetition in the sections decomposed in stage 0, compare PGO and allocator | Not put in the cumulative total | – | – | Low |

- **Stage 1.** Of the 22.47 s of destination search, generation happens 1,075,142 times with 35,768 unique keys (both are hiring-pass values), so the share that is rebuilt is 3.3% [re-aggregated]. Lookup cost remains, so the saving is set at 20–21.5 s. The target of row iteration is the rows with capacity 0 at 21.86 s minus the search, which is 9.35 s. The 5.54 s of stage/unstage is not all search time.
- **Stage 2.** Subtracting the destination search of 8.75 s from the non-direct 10.84 s leaves only 2.08 s [re-aggregated]. Sharing the common search can reduce only this part. The undecomposed 5.53 s contains comparison-object creation as well as stage/unstage.
- **Stage 4.** The counters for wages and arrears are an upper bound on the real number of full scans (section 4.3), so the lower end was set low. Recalculate after the real visit counts are measured in stage 0.
- **Stage 6.** One checkpoint capture grows by about 21MiB every quarter [re-aggregated]. If this is the archived periods, they are about 41% of the cumulative bytes [estimate]. This assumes that time is proportional to bytes. The longer the run, the larger the gain.
- **Stage 7.** PGO and the allocator together give 5–15% in cases of other programs [source: research notes]. There is no guaranteed lower bound for this engine, and it may even get slower. Compare the allocator alone, PGO alone and both on the same baseline, and keep the PGO training input apart from the evaluation input. The harness already uses LTO and one codegen unit. How much of the about 22.7 s not analyzed can be cut is known only after decomposing it.

### 6.2 Parallelization and result-changing changes (P and R stages)

P stages must keep the result. The pass condition is the same result as the serial run regardless of thread count. R stages change the result and go through the procedure in section 8.2. The savings are [estimate] taken as **a share of the time remaining in that system** after section 6.1. If the remaining time is small, the saving is small too. They are for 8 cores, and the ratios have no measured basis. They are corrected by the P0 study.

| Stage | Target and remaining time (s) | Method | What changes | Expected saving (s) | Prerequisite and risk |
|---|---|---|---|---:|---|
| P0 | – | Preliminary parallelization study. Measure, per system, the share of read-only evaluation time against sequential apply time, the conflict rate between lots, and the distribution of task sizes. Study how much work it takes to make the world and services shareable between threads | Nothing | 0 | Done in stage 0 |
| P1 | Wholesale bids 7.9–13.6 | Evaluate in parallel per good, collect in the original order | Nothing | 40–80% of the remaining time: 5.4–6.3 | Make the world and services shareable. The evaluation was confirmed to be read-only |
| P2 | Journal compression 8.95 | Hand the compression to another thread and wait only when the bytes are needed | Nothing. The saved bytes stay the same | 65–100%: 6–8.9 | Stage 6 first. If a capture is taken right after quarter-close, there is a wait |
| P3 | Contract signing 4.0–8.0 | Evaluate pairs in parallel, sign in order | Nothing | 25–65%: 2.0–2.6 | Signing changes the input of later pairs, so a re-evaluation rule is needed |
| P4 | Hiring queue 8.4–17.9, remote sale 3.4–9.3 | Parallelize the evaluation with read-only virtual loading, assign and sell in order | Nothing | 0–50%: 0–5.9 | High. Lots change assignments and cargo, so they depend on order. On conflict, re-evaluation can erase the gain. Judge by the conflict rate from P0 |
| R1 | Checkpoint capture 7.4–9.9 | Record only the changed values and roll them back, instead of serializing everything | Aim for nothing. Both the normal path and the failure path must stay the same as before | 40–80%: 4.0–5.9 | High. The three call sites have different restore scopes, and the restore targets span about 10 tables plus the exchange budget, the capitalization record, events and sale currencies |
| R2 | Journal compression | A faster implementation of the same zlib format | The compressed bytes and size of the save | An alternative to P2. Do not add | Only if P2 cannot be done. Only after stage 6 (compressed size changes the checkpoint capture cost) |
| R3 | Auctions 0.2–1.6 | Define the closing rule for auctions that do not sell | Seized collateral, remaining debt, surplus, facility ownership, warehouse claims, later bid opportunities | 0–0.2 (for 1 year). Large in long runs | Medium. Only deleting the row leaves bank-owned facilities and loans that are not settled. Specify the resume condition per failure reason and the closing journal entries |
| R4 | Hiring queue | Group lots with the same conditions and evaluate once | Per-lot assignment, the comparison-week record and next-quarter utilisation of unshipped lots, competition for the same vehicle, quotes by lot order, quantity and owner currency | An alternative to P4. Do not add | High. Only if the candidate-calculation sharing in stage 1 and P4 are not enough |
| R5 | Wholesale bids | Compute the retail queue bottom-up in one pass | Shortfall handling order, per-target remainder, reach under the 8-turn travel cap, per-stage close cycle, luxury tax, wallet use. Later bid prices and quantities | An alternative to P1. Do not add | High. Only if P1 is not enough |

- The two values in the saving column are the seconds when section 6.1 is at its worst and at its best. The better section 6.1 goes, the less time remains, and the savings in this table shrink too.
- **R6 (wage-limit calculation order, shelf copy cap) was deleted.** Moving the limit judgement after the payment would change `reserve_only_weeks`, and a shelf cap would block purchases of later lots (section 4.3). Its saving also overlaps stage 4.
- **R7 (spreading open-time work over several turns) was removed from the engine changes.** The place where hiring requests are collected changes before or after the exchange and company-tax preparation depending on whether there is a migration (`pipeline.rs:231-248`), and the tax code assumes that the open-time settlement ends in the first week (`agents/intermediation/tax/weekly.rs:65-68,269`). The perceived wait is handled separately, by splitting progress display and input handling within the same logical turn (section 11).
- **Replacing with `zstd` is not done.** It changes the save format. It stays only as a candidate if P2 and R2 are not enough.

### 6.3 Verdict against the goal

**The listed measures alone have not been shown to give a path to 10x.** The earlier version's "4.4–22x, 10% is in the middle of the range" is withdrawn. It was the sum of the upper ends of each stage.

| Range | Time left (s) | Factor | Basis |
|---|---:|---:|---|
| Result-preserving changes, single thread (stages 1–6) | 77.5–117.7 | 1.5–2.3 | Section 6.1 |
| Above plus all of P1–P4, R1 and R3 (8 cores) | 47.7–100.3 | 1.8–3.8 | Section 6.2. Extra saving is 29.8 s at best and 17.4 s at worst |
| Above plus 10% from the build and 8 s more from the sections not analyzed | About 35 | About 5 | The case where every item is at its best at once. The weakest basis |
| Goal | 17.9 | 10 | |

- Even if every measure is at its best at once, the result is about 35 s (about 5x). The real expected value is larger than this.
- Reaching 10x needs **all** of the following.
  1. Section 6.1 is achieved near its upper end (about 80 s or less on a single thread).
  2. The about 22.7 s not analyzed, the systems that remain in ordinary turns (production, pricing, wages / arrears, merchant execution), and eviction handling at quarter-open are cut once more by a large amount or parallelized. No method is decided yet. The gap of about 30 s in the table below must come from here.
  3. The parallel share is large enough. Even if the extra cost on 8 cores is 0, if the time after serial optimization is 40 s, the parallelizable share must be 63% or more, and if it is 54.5 s, 77% or more [computed]. On 4 cores, even if all 81 s were parallel, the result is 20.3 s.
- **A decision point is set.** When the stage 0 decomposition, the P0 study and the re-measurement of stages 1–3 are done, rewrite the table above with measured values. If no path to 10x is visible then, the owner decides among adjusting the goal, more parallelization, or starting R4 and R5 (section 11).

Looking by system shows where the gap comes from. The "goal budget" is an allocation estimate made from the share in run B and the room to cut, so that the sum is 17.9 s [estimate].

| System | Run B (s) | After stages 1–6 (s) | Best with P and R (s) | Goal budget (s) | Nature of the remaining gap |
|---|---:|---:|---:|---:|---|
| Hiring queue | 43.92 | 8.4–17.9 | 4.2 | 2.0 | Depends on P4. If not enough, R4 |
| Remote sale | 18.63 | 3.4–9.3 | 1.7 | 1.0 | Depends on P4 |
| Merchants | 28.24 | 14.3–21.5 | 8.0 | 3.5 | Execution 3.54 and undecomposed 3.80 are not analyzed |
| Quarter-open | 24.69 | 16.7–20.7 | 10.8 | 3.0 | Eviction handling outside checkpoint capture, 6.71, is not analyzed |
| Contracts | 13.95 | 4.0–8.0 | 1.4 | 1.0 | |
| Stats close | 11.23 | 11.23 | 2.3 | 1.0 | 2.28 outside compression |
| Wages / arrears | 13.79 | 4.8–9.8 | 4.8 | 1.5 | Rejudge after measuring visit counts |
| Pricing | 7.00 | 3.5–5.5 | 3.5 | 1.5 | |
| Banks | 4.54 | 0.7–2.0 | 0.5 | 0.3 | |
| Production | 4.12 | 4.12 | 4.12 | 1.5 | Not analyzed |
| Company tax | 3.34 | 0.5–1.8 | 0.5 | 0.3 | |
| Requests / credit / other | 5.74 | 5.74 | 5.74 | 1.3 | Not analyzed |
| Total | 179.17 | 77.5–117.7 | About 47.6 | 17.9 | Gap of about 30 s |

The largest gaps are quarter-open (7.8 s), merchants (4.5 s), requests / credit / other (4.4 s), wages / arrears (3.3 s), production (2.6 s), hiring queue (2.2 s) and pricing (2.0 s). The next study effort goes here.

## 7. Items needing owner confirmation

Result changes are allowed in principle. The items below need the owner to confirm the design or the direction before implementation.

| Item | What to confirm | When |
|---|---|---|
| R3 auction closing | Resume condition for auctions that do not sell, and how collateral, remaining debt and facility ownership are handled at closing | Early. Draft the rule before stage 4 |
| R1 restore method change | Whether to start it if checkpoint capture is still a large share after stage 6 | After the stage 6 re-measurement |
| P1–P4 parallelization | A structure change to make the world and services shareable | After the P0 study |
| R4 lot grouping, R5 retail-queue one-pass computation | Grouping criteria, assignment and distribution rules. Only if P4 and P1 are not enough | At the decision point in section 6.3 |
| Re-recording fixtures | For each result-changing change, re-record the golden fixtures and the baseline digests | Each change |
| Still forbidden | A save format change that makes old saves unreadable, reducing NPC or market counts, breaking determinism | – |

## 8. Verification method

Accounting invariants catch only errors where money or goods leak or appear. Errors where an index returns a stale value, tie order changes, or an evaluation is skipped can happen even when the accounting is correct. In the fault injection of Task 1, the mint +1 fault was caught only by the per-turn comparison. So the checks are used together.

| Check | What it catches | Stages 0–7, P stages, R1 | R2 | R3–R5 |
|---|---|---|---|---|
| Per-turn state before-and-after comparison | Every unintended change | Required. Every turn must be the same | Normalize only the compressed representation; the rest must be the same | Keep comparing the sections that must not change |
| Shadow check | Errors where an index or cache gives a different answer from the existing full scan | Required | Required | Required (compare with the simple implementation of the new specification) |
| Accounting invariants | Mismatches in money, stock and lots, ledger, contracts, ownership | Required | Required | Required |
| Determinism | Difference between two runs of the same seed. For P stages, also check that the results with 1, 2, 4 and 8 workers equal the serial result | Required | Required | Required |
| Saves | Load an old save and continue, save then load | Required | Required | Required |
| Economic indicator ranges | Side effects of a rule change | – | – | Required |

### 8.1 Result-preserving changes (stages 0–7, P stages, R1)

Rules 1–5 of the earlier plan remain valid. Every stage must pass all of the following.

- **Per-turn state comparison**: on fullscale seeds 1 and 2 (52 weeks) and S1 seed 11, the digests before and after the change are equal at every turn.
- **Shadow check**: for each index, assert "index result = existing full-scan result", including order. The old calculation is kept under the `testing` feature.
  - Comparing only the calls that were made misses the case where the optimization dropped a call itself. Compare the **target set** (missing, duplicate, empty results, order) against an independent walk of the original.
  - Run it in an ordinary week, a quarter-open week, a year-start week, a close week, right after load, and right after restore.
- **Accounting invariants**: no violation in the same run.
- **Counters**: call counts drop as predicted, and counters outside the target stay unchanged.
- **Repository-rule checks**: `fes-golden check`, formatting, full build check, file length, focused tests.
- **Time and memory**: use the machine exclusively, 3 runs before and after, median and range. Changes under 10% are judged by counters. Record the worst wait of open and close turns and the peak memory together with the total time. If there is no improvement, revert.
- **Extra conditions for P stages**:
  - The result equals the serial result when the worker count (1, 2, 4 and 8), the split size and the completion order (including artificial delays) change. A run that continues after a save is also the same.
  - A worker receives the read-only data fixed at stage start and the original sequence number, and returns candidates. Ties are resolved by the original order, not by completion order.
  - Apply is done in one place in the original order. Before applying, check again whether the candidate is still valid, and if the input changed, redo that calculation. Merely discarding the assignment of a later lot would miss the second-best candidate.
  - Ledger record order, event order, the allocation order of lot sequence numbers and contract numbers, the exhaustion order of exchange budgets, and map iteration order must not show the worker execution order. There is no floating point in the calculation [code].
  - If a worker fails, no partial apply is done.
- **Extra conditions for R1**: compare the existing restore and the new restore at the same points. Inject external rejection and error, non-payment and last-row failure after the receiving group is created, succession rejection and error, and the forced-handling branch. Include a failure in the middle of settlement (after part of it was processed). Check that earlier successes are kept, the group count, pending items, event order, regeneration of derived indexes, and the retry through to the next week.
- **Extra conditions for stage 6**: the state restored from a checkpoint capture without the archived periods equals the existing restore. `stats_version` and the reconciliation check give the same values without the archived periods.

### 8.2 Result-changing changes (R2–R5)

One change is one commit group. Do not mix several changes.

1. **Change specification.** Before implementation, write the purpose, what the player gains, what changes, what must not change, and the criterion for reverting.
2. **Fix the baseline.** Before implementation, set the baseline state, the player command sequence, failure cases, and the definitions and allowed widths of the economic indicators. Do not widen the allowed width after seeing the result.
3. **Separate the mechanism from the rule.** If an index or cache is added together, first pass that alone through 8.1, and then make the rule change on top of it separately. For a change such as R4 and R5 where the data structure is the rule, do not split it; use the reference-implementation comparison in item 4 instead.
4. **Reference implementation and minimal cases.** Compare with a slow but simple reference implementation of the new rule. An economic defect in the new rule itself passes this check, because both implementations are equally wrong, so item 6 is needed separately.
5. **Explain the difference.** Explain the first intended difference in a small case. In a full run, compare the before-and-after output distribution of the affected subsystem (for example, percentiles of bid price and quantity differences). A difference in a section not in the specification is treated as an error. The digest is only a hash and cannot locate the difference, so use the per-section comparison tool (section 8.3).
6. **Invariants, determinism, saves, economic indicators, play flow.**
   - Get the before-and-after difference by **pairing** the same seed, scenario, week and command. Do not set the allowed width from the spread between seeds. S1 has a different population from fullscale, so do not mix them in one sample.
   - Run 5–10 seeds for 1 year and 1–2 seeds for 5 years, and also run the existing `living_start` check. Look at whether all seeds lean in one direction. If the sample is too small, leave it undecided.
   - Indicators: bankruptcy rate (the first bankruptcy in the period among firms operating at period start), shortage rate by region and item (unmet quantity ÷ valid order quantity) and consecutive weeks of shortage, fixed-basket price level, money supply per currency, employment, trade (physical quantity and settlement amount), contracts (new, active, defaulted). Look by week, quarter, year, and by region.
   - Set absolute limits separately. Violations of accounting, NPC and market counts, determinism and save compatibility must be 0. Put caps on the consecutive period of essential-goods shortage and the worst region, and on the number of unclosed auctions and bank-owned facilities.
   - Run the player command check (bids, loans, trades, preview). All baseline runs are runs where the player does nothing.
   - Look separately at the difference from the previous stage and at the difference accumulated from the first approved baseline.
7. **Time and memory review, and fixtures.** Re-measure time, memory and worst wait under the same conditions, and revert if there is no improvement. Only after it passes and the owner confirms, re-record the golden fixtures and the baseline digests. State the re-recording in the plan stage of that change.

Extra conditions for R2: open a save that mixes the existing raw-text periods, the existing compressed periods and the new compressed periods, and look up every period (an old save can be loaded and may fail only when a past period is opened). Check the close turn, the version, the raw-text checksum and the reconciliation table, and check continuing and saving again. Corruption, truncation, trailing bytes, and length or checksum errors must be rejected. Even if the digest is changed to use the decompressed content, keep a separate round-trip check of save → load → save.

### 8.3 Strengthening the checks themselves (stage 0)

- **Invariant fault injection.** Of the five invariants, only money has been verified by fault injection. Check that the other four also catch deliberately injected faults.
- **Fill the areas the invariants do not see** [code: harness `invariants.rs:63-317`].
  - Conservation of goods between tables: whether a lot removed from the market entered the cargo table. Today only the internal sum of each table is checked.
  - Per-account reconciliation: opening balance per currency + inflow − outflow = closing balance. Today only the total per continent is checked.
  - Sign and consistency of bank state, loans, NPC loans, auctions, and household, group and facility cash.
  - Paid amount equals obligation (tax, wages, freight). Counterparty, currency and owned lot per trade.
  - The identifier sets of NPCs and markets. This prevents errors where only the count matches but the rows have changed.
- **Put save checks in the harness.** Today the harness never loads a save. Save mid-quarter and right after close, load, and check that the continued run equals the uninterrupted run, and that the derived indexes right after load equal the original scan. A scenario snapshot cannot be loaded as a saved game (`simulation.rs:178-182`), so check separately that a supported save continues and that a scenario is correctly rejected.
- **Per-section comparison tool.** The digest is one hash per turn and cannot locate a difference (harness `digest.rs:27-42`). Build a tool that gives per-section hashes and prints the tables and rows of the section that diverged.
- **Shadow-check scaffold.** Build it with the `testing` feature so that an index object can be compared with the existing search in one `shadow_assert` line.
- **Real visit-count instrumentation.** Count entry, early exit, visit, hit and regeneration separately (wages / arrears, weekly company tax, auctions, cargo table).
- **Multi-year run.** Put a 5-year run in the baseline to see the items that get slower as the run gets longer and the accumulated bias.

## 9. Memory plan (Windows native)

Peak usage and leaks have never been measured. The only thing confirmed is the bulk allocation and release in checkpoint capture (115 times, 16.55GB cumulative [re-aggregated]).

- **What to measure.**
  - Process: Private Bytes, Working Set, and the peak of each. Record at the end of every turn.
  - Heap: cumulative allocated bytes, peak concurrent usage, residual at run end, top call sites by allocation count.
- **Intervals.** 13 weeks, 52 weeks, 104 weeks. Compare points right after quarter-close.
- **Container records.** Every quarter, record the length, capacity and estimated bytes of the archived periods, market lots, transport in progress, auction table and cargo table.
- **Tools.** Add `dhat-rs` to the harness as an optional feature (works on Windows, makes runs slower [source]). Read process values through the Windows API (`GetProcessMemoryInfo`). Use VMMap and Performance Monitor for confirmation.
- **Leak determination.**
  1. In a multi-year run, compare the residual heap at the same calendar point (the same week each year). Count the normal growth of the journal and stats separately and subtract it.
  2. Free the world and rebuild it, then check that the residual heap returns to its initial level.
  3. Record the row counts of tables that pile up without being cleared, such as failed auctions, every turn.
- **Criteria.** Set a peak-usage budget from the first measurement, and keep `dhat` usage assertions as regression tests. After adding indexes, compare the increase in peak usage with the estimates in section 5.
- **Caution.** On Windows, allocation fails at the commit limit. One checkpoint capture needs about 144MB more at that moment [re-aggregated, computed].

Windows measurement cannot be done in the cloud. It must run on a local Windows machine (section 10).

## 10. Changes relative to the earlier plan

| Category | Item |
|---|---|
| Keep | Rules 1–5 of every task. Results of Task 1 (equivalence verification tool), Task 2 (instrumentation rows) and Task 2b (hiring queue decomposition). Task 5a withdrawal. Among the out-of-scope items: LOD aggregation code removal, test shortening, 5 known failing tests, clippy cleanup |
| Revise | Task 3: from "stop evaluating combinations that cannot be loaded" to "destination index + zero-load early return + row precheck / capacity reuse". Early-return condition is `units <= 0`. Remote sale is bundled under the same index (stages 1 and 2) |
| Revise | Task 4: target made concrete as the retail region index, node-common terms, and shared wholesaler / tax rate (stage 3) |
| Revise | Task 5 (checkpoint capture): 5b moves from "not proposed" to this: excluding archived periods goes to stage 6, which preserves the result, and replacing the restore method goes to R1 |
| Revise | Condition: from "change no result at all" to "keep determinism, accounting, NPC counts and save compatibility; allow result changes, each through the procedure" (owner decision 2026-12-17) |
| Revise | Verification: add save restore and forced failure-path checks to the stage pass conditions. Reference machine becomes Windows native |
| Remove | "About 5.8x ceiling", "31 s unattributed", the 48-turn-based turn table, the mixed run A/B table. wasm considerations |
| Remove | The research report's reading that "21.9 s of rows with capacity 0 is the main target" (12.5 s of destination search was contained within it) |
| Add | Stage 0 (Windows baseline instrumentation, memory, long-run growth). Internal cargo-table index in stage 1. Stage 4 (repeated searches in ordinary turns: auctions, wages / arrears, weekly company tax, continuing-firm settlement, pricing, merchant calendar). Stage 5 (lazy evaluation and pass record for contract signing). Stage 7 (second instrumentation, PGO, allocator). Index design principles and table (section 5). Memory plan (section 9) |
| Add | Moved from out of scope: parallelization (P0–P4) |
| Add | R stages (R1–R5) and their verification procedure (section 8.2), strengthening of the checks (section 8.3) |
| Round-2 review | Removed double counting: section 6 recalculated so that a saving is subtracted only from the remaining time of each system. The "4.4–22x" verdict is withdrawn |
| Round-2 review | Added: stage 6 (exclude archived periods from checkpoint capture), P0 (preliminary parallelization study), P1 (wholesale bids in parallel per good), P2 (compression on another thread), P3, P4, index principle 5 (shareable immutable objects), sharing of candidate calculations |
| Round-2 review | Deleted: R6 (wage-limit order, shelf copy cap). R7 (spreading open-time work) is excluded from the engine changes |
| Round-2 review | Revised: R3 is now a closing-rule design, not row deletion. R4 and R5 only if P4 and P1 are not enough. Origin added to the row-precheck key. Holder → row list added to the cargo index. The memory estimates in section 5 are now measurement targets |
| Round-2 review | Verification: before-and-after comparison is required for R1 and P, cross-check across worker counts, filling the invariant blind spots, save checks in the harness, per-section comparison tool, paired-seed comparison and absolute limits |
| Add | Five approaches not used: replacing the wholesaler lookup with the cached dealer, summing the retail queue's subtrees, moving the wage-limit calculation after the payment, capping the shelf copy in pricing, skipping stage/unstage |

## 11. Decisions for the owner

1. **Pass line.** Whether to judge the 10% by the before-and-after ratio on a Windows reference machine, or by absolute time. Decide the reference machine and core count (4 or 8 cores), the worst-wait limit of open turns, and the limit for multi-year runs. I recommend looking at 1 year and 5 years together.
2. **Starting scope.** I recommend starting with stage 0 (baseline instrumentation, verification strengthening, decomposition of the sections not analyzed, preliminary parallelization study) and stage 1.
3. **What to choose if no path to 10x is visible.** Decide at the decision point in section 6.3. The options are adjusting the goal, more parallelization, or starting R4 and R5.
4. **Who does the Windows measurement, and where.** A cloud session cannot connect to a Windows machine. I recommend having Codex run it locally.
5. **Structure change for parallelization.** Whether to start the work of making the world and services shareable between threads after the P0 study. Indexes are made as shareable immutable objects from the start (the extra cost is small).
6. **R3 auction closing rule.** I recommend deciding early. Auctions that do not sell keep piling up and slow long runs, and bank-owned facilities and loans are left unsettled.
7. **How to handle compression.** I recommend handing it to another thread (P2, saved bytes unchanged). If that does not work, a faster zlib implementation (R2). `zstd` is not recommended because it changes the save format.
8. **Perceived wait at open turns.** The plan to split the work over several weeks in the engine was removed. Decide whether to treat splitting progress display and input handling within the same turn as a task for the screen side.
9. **Wider verification.** I recommend putting paired comparison over 5–10 seeds, a 5-year run, the player command check and the invariant strengthening into stage 0. Verification run time grows.
10. **Allowed limits of the economic indicators and the support range for old saves.** Decide before the R stages.
11. **When to clean up wasm.** When to remove the `fes-wasm` crate and the wasm checks in CI. Parallelization may conflict with the wasm build, so it is better to decide before P1.

### 11.1 Owner decisions on record (2026-12-17)

| Item | Decision |
|---|---|
| Pass line | Judge by the before/after ratio on the Windows reference machine under the same build conditions. Look at a 1-year run and a 5-year run together |
| Reference core count | Judge on 8 cores and report the 4-core figure alongside |
| Start scope | Not approved yet. Engine work does not start |
| Windows measurement | Codex runs it locally and pushes the raw data to a branch |
| Verification scope | Widen all of it (stronger invariants, save checks, per-section comparison tool, paired comparison on 5–10 seeds, 5-year run, player-command checks) |
| Auction closing rule | Write a draft now. Draft: `../specs/2026-12-17-auction-closing-rule-draft.ko.md` |
| Parallelization | Decide on starting after the P0 survey. Build indexes in a shareable form from the start |
| wasm | The decision is to remove it now. However, the current screen (`web/`) runs the wasm engine in a web worker, and the CI web build and the release job depend on the wasm build [code: `web/src/sim/worker.ts`, `.github/actions/web-build/action.yml`, `.github/workflows/release.yml`]. After seeing this impact, the decision stays: remove all of it now. Plan: `2026-12-17-remove-wasm.md`. Implementation follows plan approval. There is no playable screen until the desktop shell plan is done |

## 12. What has not been confirmed

- All times are single measurements on a shared Linux machine. There are no Windows figures and no repeat-measurement ranges.
- The internal breakdown of `direct_trip` is an estimate from a 1-in-32 sample.
- It has not been checked whether the skipped arithmetic can currently cause a panic.
- It has not been checked whether unstage restores the cargo table's row order byte for byte (existing behavior, not a target of this change).
- Not every change point of the cargo table and lot ownership has been enumerated.
- It has not been confirmed whether the undecomposed 5.53 s in `best_sale` is entirely stage/unstage.
- It has not been checked whether hiring relations stay unchanged during the wage pass (`pay_current_carriage_wage` is untraced), whether anything reads the journal between iterations of the continuing-firm settlement, or whether journal records are appended only in turn order.
- Production, requests, credit, merchant execution and NPC loan search were not analyzed.
- It has not been checked whether a sale changes prices or weekly demand (which is why the sale pass invalidates on every sale).
- The parallel share, the conflict rate between lots, and the work needed to make the world and services shareable between threads cannot be known without the P0 study.
- The share of the archived journal periods in the checkpoint capture size was estimated from the growth per quarter.
- The real visit counts of wages / arrears, weekly company tax and auctions are not known.
- The inside of the about 22.7 s not analyzed is not known.
- Most memory values in section 5 are hypotheses made before measurement.
- The Steam hardware survey figure must be re-checked on the original page.

## 13. Measured result of stages 0–3 (2026-12-17)

Stage 0 (checking tools, probes) and stages 1–3 were merged, then checked and measured once. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, column `stage1-3-run1` (the raw profile CSV is in commit `19442c7`). One run in a cloud Linux container, with the same seed, data and probe method as run B. The before / after ratio on the Windows reference machine (the pass line) is not measured yet.

### 13.1 Checks [measured]

| Check | Result |
|---|---|
| Per-turn save and event comparison, fullscale seed 1 (73 turns) | Same as the reference |
| Same comparison, fullscale seed 2 (73 turns) | Same as the reference |
| Same comparison, S1 seed 11 (54 turns) | Same as the reference |
| Fullscale seed 1 with shadow checks on (index against full scan assertions) | No assertion failed, same as the reference |
| 13 invariants, every turn of the four runs above | No violation |
| Save load check (before turn 26, before turn 32, 4 weeks after) | Same bytes when saved again, same every week |
| 21 fault injection tests | Pass |
| 5 cargo index unit tests | Pass |
| `fes-golden check`, `--steps` | 0 different |
| Format, all-features compile, wasm compile, file length | Pass |

Not done: clippy, full nextest, `fes-golden --runs` (the 30-year run and others).

### 13.2 Time [measured, one run]

| Part | Run B (s) | After stages 1–3 (s) | Difference (s) | Expected saving (s) |
|---|---:|---:|---:|---:|
| Total (52 play weeks) | 179.17 | 121.54 | −57.63 (1.47x) | 42.0–63.1 |
| Hiring queue | 43.92 | 8.46 | −35.45 | 26–35.5 |
| Remote sale | 18.63 | 4.08 | −14.55 | 9.3–15.2 |
| Merchants (wholesale bids 20.31 → 8.81) | 28.24 | 17.21 | −11.03 | 6.7–12.4 |
| Everything not changed | 88.38 | 91.79 | +3.40 | 0 |

- The systems not changed came out 2–11% slower. The cost of the new probe rows and run-to-run variation are mixed, and one run cannot separate them.
- By turn kind: ordinary 57.08 → 49.80, quarter open 70.77 → 34.51, year open 34.57 → 21.09, quarter close 13.01 → 12.48, year close 3.75 → 3.65.
- 103.6 s remain to the 17.9 s goal. With all of the earlier estimate for stages 4–6 (19.5–38.6 s) the total is 82.9–102.0 s [estimate]. The verdict stays: result-identical single-thread changes alone do not reach the goal.

### 13.3 What the new probes show [measured, 72 turns including start-up weeks]

| Item | Value | Meaning |
|---|---|---|
| Exits at quarter open | `release` is 19.57 s of 20.06 s (checkpoint capture 13.18 s inside) | Nearly all remaining time is the release step |
| Merchants, 3.80 s not split before | `bankruptcies` 3.44 s | One step, bankruptcy handling, is most of it |
| Wholesale bids, remaining | Retail queue 6.55 s, schedule 0.55 s | R5 (bottom-up retail queue) can only act on 6.55 s |
| Group fund search | 279,518 calls, 362.71 million rows visited | The real target of the employer index in stage 4 |
| Payable without reserve limit | 224,373 calls, all early exits, 0 rows visited | Nothing to save here; removed from the stage 4 estimate |
| Weekly company tax | 46.08 million records visited, 6.74 million of this week | About 85% of the visits are waste |
| Auctions | All 4,979 due auctions fail on `pending_title`, 0 closed, 21.97 million lot rows scanned | No auction closes in a year. Whether this is the rule or a defect needs a look (linked to R3) |
| Sale currency refresh | 183 calls, 53.96 million lot rows visited, 0.93 s | Small, but a full scan |
| Checkpoint capture, cumulative | 2.85 GB | Target of stage 6 and R1 |

## 14. Measured result of stages 4–6 (2026-12-17)

Six result-identical branches (auction title set, employer index, weekly company tax and settlement of continuing companies, checkpoint capture without archived periods, lazy pricing traversal, contract signing) were merged, then checked and measured as in section 13. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, column `stage4-6-run1` (the raw profile CSV is in commit `19442c7`). One run in a cloud Linux container.

### 14.1 Checks [measured]

Every item of section 13.1 was run again with the same result. Fullscale seed 1 and seed 2 (73 turns each) and S1 (54 turns) are the same as the reference; the shadow run is the same with no assertion failed; the 13 invariants hold; the save load check passes; the 21 fault injection tests pass; `fes-golden check` and `--steps` show 0 different; format, all-features compile, wasm compile and file length pass. Not done is also the same (clippy, full nextest, `fes-golden --runs`).

### 14.2 Time [measured, one run]

| Part | After stages 1–3 (s) | After stages 4–6 (s) | Difference (s) | Expected saving (s) |
|---|---:|---:|---:|---:|
| Total (52 play weeks) | 121.54 | 85.01 | −36.53 (2.11x against run B) | 19.5–38.6 |
| Wages (`agents.labor`) | 7.84 | 0.22 | −7.62 | 4–9 for wages and arrears together |
| Arrears (`finish:operating_arrears`) | 6.79 | 0.05 | −6.74 | 〃 |
| Contract signing | 14.58 | 3.82 | −10.77 | 6–10 |
| Banks (auctions) | 4.65 | 0.94 | −3.71 | 2.5–3.8 |
| Quarter open | 25.10 | 20.35 | −4.75 | Settlement 1–2.5, checkpoint 3–5.5 |
| Weekly company tax | 3.71 | 3.36 | −0.35 | 1.5–2.8 |
| Pricing | 7.31 | 7.08 | −0.24 | 1.5–3.5 |

- By turn kind: ordinary 49.80 → 32.79, quarter open 34.51 → 29.87, year open 21.09 → 8.80, quarter close 12.48 → 10.50, year close 3.65 → 3.06.
- Inside quarter open, settlement of continuing companies went 3.40 → 0.12 s and checkpoint capture 13.18 → 11.98 s.
- Why three items fell short [measured].
  - **Checkpoint capture.** The archived periods were only 17% of the captured bytes (2.85 GB of 16.55 GB). The 41% estimate in section 4.4 was wrong.
  - **Weekly company tax.** Journal visits fell from 46.08 million to 13.54 million, but the time hardly moved. The cost is in handling this week's records, not in the visits.
  - **Pricing.** 3.67 million purchase calls now read 1.30 million of 27.33 million shelf lots, but the time hardly moved. The shelf copy was not the main cost. Currency lookup, exchange rate work and the per-turn exchange set-up (0.81 s) are the remaining candidates.
- 67.1 s remain to the 17.9 s goal.

### 14.3 Next targets [measured]

| Item | Remaining (s) | Basis |
|---|---:|---|
| Checkpoint capture | 11.98 | 115 captures, 0 restores. Time goes into captures that are never used. Target of R1 (undo log) or of capturing only when a restore becomes necessary |
| Merchants | 16.14 | Retail queue 6.55, bankruptcy handling 3.44, execute 3.69 |
| `finish:stats` | 11.04 | Compression 8.95 (target of P2 / R2) |
| Hiring queue | 8.15 | What stage 1 left |
| Pricing | 7.08 | Needs a new analysis |
| Exits, outside the checkpoint capture | about 6.1 | `release` 18.10 minus checkpoint capture 11.98 |

## 15. Auction close defect: deferred to the balancing pass (2026-12-17, owner decision)

- **Defect.** A bank-held facility keeps producing and puts its output on shelves in the facility's name. The auction close refuses when the facility holds any lot, so an operating facility is never sold. In one year of seed 1 all 4,979 due auctions failed for this reason [measured].
- **Fix.** Block only on what the direct facility purchase blocks on (reserved or pledged lots, storage debt, secured bills, request flights), and let plain stock pass to the buyer with the facility. Branch `parked/auction-close-fix` (commit `7e20d09`) holds the code and 5 tests.
- **Fix, measured.** Invariants, save load check and determinism pass. Closed 0 → 34, pending-title failures 4,979 → 417, no local family or not enough cash 3,907, asking price 250, open auctions in the last week 326 → 290. The main cause of the block only moves to "nobody to buy".
- **Why deferred.** What remains is the rule for an auction with no buyer (R3) and tuning, and the fix changes the golden fixtures (`fes-golden check --steps`, `Default_Seed1_ThirtyYears` from turn 51). Fixtures are re-recorded once, in the balancing pass. Until then the fix is reverted on this branch.
- **To look at together.** Ordinary NPC bankruptcy (`go_bankrupt`) may be blocked by the same test. With storage fees on, storage debt blocks the auction again.

## 16. Measured result of the undo-style rollback (R1) and of the re-analysis (2026-12-17)

The owner approved R1 (from now on the checkpoint uses this method), and pricing and weekly company tax, which fell short in section 14.2, were analyzed again and fixed. All three branches are result-identical. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, column `stage7a-run1` (the raw profile CSV is in commit `19442c7`). One run in a cloud Linux container.

### 16.1 Checks [measured]

The items of section 13.1 were run again with the same result (seed 1, seed 2 and S1 the same as the reference, the shadow run the same, invariants, save load check, 21 fault injection tests, `fes-golden check` and `--steps` pass). In addition 6 tests that force a restore gave the same bytes as the old full restore. No restore happens in the real one-year run, so the restore path rests on these tests and on the shadow check.

### 16.2 Time [measured, one run]

| Part | After stages 4–6 (s) | Now (s) | Difference (s) |
|---|---:|---:|---:|
| Total (52 play weeks) | 85.01 | 77.61 | −7.40 (2.31x against run B) |
| Checkpoint capture | 11.98 | 6.96 | −5.02 |
| Pricing | 7.08 | 4.92 | −2.16 |
| Weekly company tax | 3.36 | 1.29 | −2.07 |

- **Checkpoint capture.** A section is copied only when it is first written. The 111 succession cases close the point once the part that can fail is over. Copied bytes fell from 13.7 GB to 8.0 GB, only 41% (the estimate before the work was 75–80%), because each case still copies the contracts section of about 23 MB. To cut more, only the changed parts inside the contract table must be recorded.
- **Pricing.** The cause was not the shelf copy but counting the whole shelf again each time the stock a household can buy is asked for. The per-cell sum is now kept for the pass. Of 17.35 million lookups, 10.85 million still count again (the sum is dropped whenever the shelf changes). `serve_own` 5.00 → 2.84 s.
- **Weekly company tax.** The cause was finding the taxpayer again for every record. It is now computed once per pass.
- 59.7 s remain to the 17.9 s goal.

### 16.3 Remaining time [measured]

| Item | s | Note |
|---|---:|---|
| Merchants | 16.55 | Retail queue, bankruptcy handling, execute. Next target |
| Quarter open | 15.12 | Exit release 13.13 (checkpoint capture 6.96 inside) |
| `finish:stats` | 11.39 | Compression (target of P2 / R2) |
| Hiring queue | 8.53 | |
| Pricing | 4.92 | |
| Remote sale, contracts, production | about 4.2 each | |

## 17. Measured result of merchants, contract undo and compression off-thread (P2) (2026-12-17)

Four branches (merchant retail queue, merchant bankruptcy and execute, partial undo of the contracts section in the rollback, quarter-close compression on another thread) were merged and measured. All are result-identical. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, column `stage7b-run1` (the raw profile CSV is in commit `19442c7`). One run in a cloud Linux container (4 cores).

### 17.1 Checks [measured]

The items of section 13.1 were run again with the same result (seed 1, seed 2 and S1 the same as the reference, the shadow run the same, invariants, save load check, 21 fault injection tests, `fes-golden check` and `--steps` pass). 33 new unit tests (restore, partial undo, pending compressed period, bid pass, debt payer) pass.

### 17.2 Time [measured, one run]

| Part | Before (s) | Now (s) | Difference (s) |
|---|---:|---:|---:|
| Total (52 play weeks) | 77.61 | 59.23 | −18.38 (3.02x against run B) |
| `finish:stats` (compression) | 11.39 | 2.33 | −9.06 |
| Quarter open (checkpoint capture 6.96 → 3.08) | 15.12 | 10.81 | −4.31 |
| Merchants | 16.55 | 13.24 | −3.30 |

- **Compression.** The compression itself still takes 8.76 s, but on another thread, and the simulation thread never waited (0 waits). The last quarter's compression is waited for when the run ends, and that time is not in the turn total. A run that saves every turn gains nothing. A machine with one core gains nothing.
- **Checkpoint capture.** Copied bytes 8.0 GB → 3.5 GB. Most of the rest is the markets section, 2.75 GB (contracts 0.24 GB, household cash 0.27 GB), because the code that zeroes the tax basis of stock writes the markets section at every succession case without condition. This is the next target.
- **Merchants.** Bankruptcy handling 3.42 → 1.85 s (left: custody close 1.34, title test 0.44). Wholesale bids 8.34 → 6.84 s, with the retail queue only 6.20 → 5.67 s: the order memo helps only cells that sit under several targets. Execute, 3.39 s, is the route search itself.
- 41.3 s remain to the 17.9 s goal.

### 17.3 Remaining time [measured]

| Item | s |
|---|---:|
| Merchants (wholesale bids 6.84, execute 3.39, bankruptcy 1.85) | 13.24 |
| Quarter open (checkpoint capture 3.08 inside) | 10.81 |
| Hiring queue | 7.70 |
| Pricing | 4.63 |
| Remote sale | 4.34 |
| Production | 4.05 |
| Contracts | 4.01 |
| Requests, stats, credit, company tax, banks | 2.3 or less each |

No single large waste is left. The remaining time is spread over several systems of 4–13 s each, so reaching the goal needs the structural change that runs the loops inside a system in parallel (P1, P3, P4).

## 18. Measured result of the parallel groundwork, the parallel wholesale bid pass (P1) and removing section copies at succession closings (2026-12-17)

Three branches were merged and measured. (1) Groundwork that lets the simulation context be read from several threads (`ForkJoin`, per-worker probe sinks, a compile-time `SimContext: Sync` check), (2) pricing the nodes of the wholesale bid pass on several threads, (3) undoing a succession closing's stock, cargo, input store, requests and household cash from an edit log instead of copying whole sections. All are result-identical. The worker count comes from the environment variable `FES_WORKERS` or the core count (at most 8) and can be set with `SimulationBuilder::workers(n)`. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage8a-w1-run1` and `stage8a-w4-run1` (the raw profile CSV is in commit `19442c7`) (4 workers). One run each in a cloud Linux container (4 cores).

### 18.1 Checks [measured]

The items of section 13.1 were run with varying worker counts and all results are the same: seed 1 (4 workers and 1 worker), seed 2 (8 workers), S1 (2 workers) and the shadow run (3 workers) are the same as the reference (73, 73 and 54 turns). 13 invariants, save load check, 21 fault injection tests, `fes-golden check` and `--steps` (0 different) pass. The thread count does not change the result.

### 18.2 Time [measured, one run each]

| Part | Before (s) | 1 worker (s) | 4 workers (s) |
|---|---:|---:|---:|
| Total (52 play weeks) | 59.23 | 54.85 | 52.89 (3.39x against run B) |
| Merchants | 13.24 | 12.92 | 8.85 |
| └ wholesale bids | 6.84 | 6.66 | 2.47 |
| Open quarter | 10.81 | 7.68 | 7.96 |
| └ rollback capture | 3.08 | 0.30 | 0.32 |
| Hiring queue | 7.70 | 8.27 | 8.85 |
| Pricing | 4.63 | 4.50 | 4.75 |
| Remote sale | 4.34 | 3.83 | 4.01 |
| Production | 4.05 | 4.00 | 4.31 |
| Contracts | 4.01 | 3.84 | 3.71 |
| `finish:stats` | 2.33 | 2.19 | 2.27 |

- **Rollback capture.** Bytes copied 3.46 GB → 0.42 GB. This gain does not depend on the worker count.
- **Wholesale bids.** Wall time of the parallel part 5.99 → 1.82 s (3.3x on 4 cores).
- **Systems not yet parallel.** With 4 workers the hiring queue, pricing and production look 0.2 to 0.6 s slower. With one run this cannot be told from noise. It is measured again in the next batch.
- 35.0 s remain to the 17.9 s target.

### 18.3 Next

In progress in parallel: the hiring queue on several threads, contract pair evaluation (P3), and waste analysis with result-identical fixes for open quarter, production, requests and credit. Remote sale reuses the hiring queue's overlay.

## 19. Measured result of the parallel hiring queue (P4), contract pairs planned ahead (P3) and fixes in open quarter, production and credit (2026-12-17)

Four branches were merged and measured. (1) The quarter-opening hiring lots are surveyed on several threads and the decisions are applied on the calling thread in lot order, (2) the year-open signing's pair plans are computed ahead on several threads (signings, refusals and world writes stay in order), (3) one stock reading per cell in production, owner lookups batched in the sale currency refresh, a short-row flag and a first-guild index in credit, (4) a shelf owner index during a quarter opening and a sale currency refresh that rereads only changed cells. All are result-identical, and testing builds compare each against the old computation. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage8b-w1-run1` and `stage8b-w4-run1` (the raw profile CSV is in commit `19442c7`). One run each in a cloud Linux container (4 cores).

### 19.1 Checks [measured]

Run with the same set-up as section 18.1, all results the same: seed 1 (4 and 1 workers), seed 2 (8 workers), S1 (2 workers) and the shadow run (3 workers) are the same as the reference (73, 73 and 54 turns). 13 invariants, save load check, 21 fault injection tests, `fes-golden check` and `--steps` (0 different) pass.

### 19.2 Time [measured, one run each]

| Part | Section 18, 4 workers (s) | 1 worker (s) | 4 workers (s) |
|---|---:|---:|---:|
| Total (52 play weeks) | 52.89 | 57.96 | 47.47 (3.77x against run B) |
| Hiring queue | 8.84 | 8.89 | 5.41 |
| Open quarter | 7.96 | 5.19 | 5.57 |
| └ succession release | 5.89 | 2.82 | 3.06 |
| Contracts | 3.71 | 4.12 | 1.93 |
| Merchants | 8.85 | 15.30 | 10.21 |
| Pricing | 4.75 | 5.29 | 5.40 |
| Remote sale | 4.01 | 4.57 | 4.37 |
| Production | 4.31 | 3.95 | 3.92 |
| Credit | 1.43 | 0.98 | 0.96 |

- **Machine noise.** Merchants, pricing and remote sale, which this batch did not touch, came out 1 to 2.5 s slower. This is also why the 1-worker total (57.96 s) is above section 18 (54.85 s). It is read as machine load in a single run; the effect of the changes is judged only from the rows of the systems they touch.
- **Hiring queue.** 1.3 million lots were surveyed in parallel and none was evaluated again (2,082 lots whose surveyed row was taken by an earlier lot were decided without a re-evaluation). The serial fallback was never used.
- **Contracts.** Of 88,731 plans made ahead, 86,815 were used and 1,916 discarded (2.2%).
- **Sale currency refresh.** The incremental refresh path was never taken in this run (0 rereads, 22.95 million lots visited by full refreshes). The drop in release time comes from the owner index shortening the closing walks (1,111 indexed calls, 89 full walks). Why the incremental path is not taken is checked in the next batch.
- 29.6 s remain to the 17.9 s target.

## 20. 52 played weeks on the local Windows PC (2026-12-17)

The base commit `6a00c8c` and the latest `8619030` (its engine is the same as `19442c7`) were timed under the same conditions on the user's PC. The earlier PC check (`origin/claude/windows-speed-check` `b07d484`) covered 13 played weeks up to `9b08fa6`; this section covers 52 weeks (including the year opening) at the latest commit. Under the roles in section 9 of the handover, batches are judged on cloud numbers; this section is the PC-side reference.

- **Machine.** Windows 10 Pro, AMD Ryzen 7 2700 (8 cores, 16 threads), 16 GB memory, `cargo +1.99.1 build --locked --release`.
- **Conditions.** `fes-refactor-baseline <data> --dataset fullscale --seed 1 --pass normal`, 52 played weeks (turns 20-71), one run each, runs one after another (none at the same time). The default worker count is 8, the core-count cap.

### 20.1 Time 〔measured, one run each〕

| Part | Base `6a00c8c` (s) | Latest, 1 worker (s) | Latest default, 8 workers (s) |
|---|---:|---:|---:|
| Total (52 played weeks) | 258.14 | 112.82 (2.29x) | **51.44 (5.02x)** |
| 44 ordinary weeks | 78.98 | 54.80 | 27.21 |
| 3 quarter openings | 106.49 | 29.26 | 13.33 |
| 1 year opening | 50.00 | 20.93 | 5.55 |
| 3 quarter closings | 17.70 | 6.32 | 4.10 |
| 1 year closing | 4.97 | 1.51 | 1.24 |
| For reference: startup (outside the total) | 73.73 | 47.06 | 45.51 |

- **Goal.** 10% of the base is 25.81 s. With the default worker count 25.63 s remain.
- **Against the cloud.** For the same commit the cloud (4 cores) ratios were 3.77x with 4 workers and 3.09x with 1 worker. At `9b08fa6` the 13-week ratio was 3.32x in both, but with more parallel work (P3, P4) the PC's default run is now well ahead of the cloud (5.02x against 3.77x), while with 1 worker the PC is lower (2.29x against 3.09x). The cloud's default-run ratio is therefore a conservative lower bound for the PC's default run, but single-thread gains may come out smaller on the PC.
- **Tool.** For both the base and the latest, `Docs/superpowers/research/2026-12-16-refactor-baseline` was built from that commit with that commit's engine. Raw CSVs are not committed.

### 20.2 Correction to item 1 of section 3 of the handover

Section 19.2's "the incremental refresh was never taken" misread the counters. In the summary table `refresh_sale_currencies.retitled_calls` is 107; what is 0 is the cells (`retitled_cells`) and lots read again. Most closing companies hold no shelf lots, so there is no cell to read again. Sale currency refreshes during closings take 0.22 s in all. The 76 remaining full refreshes (22.95 million lots) are the refresh at the start of each turn (0.54 s) and the ones after a rewind.

The real cost of releasing succession closings (`open_quarter/apply_exits/release`, 3.06 s with 4 workers) is the closing settlement `closing/settle` at 2.24 s, of which tax assessment `closing/final_estate/assess_tax` is 1.79 s. The next batch targets this tax assessment, not the sale currency refresh.

## 21. Measured result of the speed-up lanes merged at `e1ea2d1` (2026-12-17)

Ten lanes were merged and measured: hiring row screening, merchants (trip search index, household needs and wholesale bid runs on several threads), remote sale surveys in parallel windows, bank and defense reuse, pricing read-only surveys with an owner currency table, cheaper closing settlement, turn-end work (quarter fold, weekly tax books, sale currency refresh) on several threads, requests, credit and production, contracts (outside carriers priced once per signing run), and review fixes. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage9-w1-run1` and `stage9-w4-run1` (the raw profile CSV is not committed). One run each in a cloud Linux container (4 cores), commit `e1ea2d1`. Not mixed with the Windows figures of section 20.

### 21.1 Checks [measured]

All results the same as the reference: seed 1 (4 and 1 workers), seed 2 (8 workers), S1 (2 workers) and the shadow run (3 workers) are identical (73, 73, 73, 54 and 73 turns). 13 invariants hold, the save load check passes, 21 fault injection tests pass, `fes-golden check` and `--steps` exit 0 (0 different). Format, compile (all targets, plain, wasm32) and file length checks pass. The fixtures needed `git lfs pull` first (they were LFS pointers in the fresh checkout).

### 21.2 Time [measured, one run each]

| Part | Section 19, 1 worker (s) | Section 19, 4 workers (s) | 1 worker (s) | 4 workers (s) |
|---|---:|---:|---:|---:|
| Total (52 play weeks) | 57.96 | 47.47 | 37.28 | 30.48 |
| Merchants | 15.30 | 10.21 | 9.32 | 7.19 |
| Hiring queue | 8.89 | 5.41 | 4.23 | 2.73 |
| Pricing | 5.29 | 5.40 | 4.64 | 3.83 |
| Open quarter | 5.19 | 5.57 | 2.93 | 3.13 |
| Remote sale | 4.57 | 4.37 | 3.28 | 2.50 |
| Contracts | 4.12 | 1.93 | 2.66 | 1.31 |
| Production | 3.95 | 3.92 | 2.39 | 2.61 |
| Requests | 2.73 | 2.59 | 1.42 | 1.42 |
| `finish:stats` | 2.40 | 2.61 | 1.96 | 1.44 |
| Credit | 0.98 | 0.96 | 0.80 | 0.64 |

- **Total.** 4 workers: 47.47 s to 30.48 s (1.56x); 1 worker: 57.96 s to 37.28 s (1.55x). The 4-worker run is 1.22x faster than the 1-worker run (section 19: 1.22x). Each figure is one run; section 19 itself noted machine noise of 1 to 2.5 s.
- **Systems touched by the lanes.** Every touched system got faster in both columns. The largest gains at 4 workers: merchants -3.0 s, hiring queue -2.7 s, remote sale -1.9 s, pricing -1.6 s, open quarter -2.4 s (section 19: 5.57 s to 3.13 s, `begin:open_quarter`), contracts -0.6 s, `finish:stats` -1.2 s.
- **Closing settlement.** `closing/settle` fell from 2.24 s to 0.37 s and `closing/final_estate/assess_tax` from 1.79 s to 0.03 s (4 workers).
- **Production.** 4 workers (2.61 s) is slower than 1 worker (2.39 s), as it was in section 19 (3.92 s against 3.95 s): this system gains nothing from workers yet.
- **Turn kinds (4 workers, s).** Ordinary 24.02 to 16.96, quarter open 13.20 to 7.56, quarter close 3.24 to 1.91, year open 5.89 to 3.40, year close 1.11 to 0.64.
- **Remaining.** 12.6 s remain to the 17.9 s target (4 workers, 30.48 s). Largest rest (4 workers): merchants 7.19 s, pricing 3.83 s, hiring queue 2.73 s, production 2.61 s, remote sale 2.50 s.
- This is a measurement of the whole merged batch. The lanes are not measured one by one.

## 22. Measured result of speed-up round 3 merged at `7ad3b37` (2026-12-18)

Round 3 (merchants, tax, opening quarter and review-fix lanes) was merged on top of section 21 and measured. Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage10-w1-run1` and `stage10-w4-run1` (the raw profile CSV is not committed). One run each in a cloud Linux container (4 cores), commit `7ad3b37`. Not mixed with the Windows figures of section 20.

### 22.1 Checks [measured]

All results the same as the reference: seed 1 (4 and 1 workers), seed 2 (8 workers), S1 (2 workers) and the shadow run (3 workers) are identical (73, 73, 73, 73 and 54 turns). 13 invariants hold, the save load check passes, 21 fault injection tests pass, `fes-golden check` and `--steps` exit 0 (0 different). Format, compile (all targets, plain, wasm32) and file length checks pass.

### 22.2 Time [measured, one run each]

| Part | Section 21, 1 worker (s) | Section 21, 4 workers (s) | 1 worker (s) | 4 workers (s) |
|---|---:|---:|---:|---:|
| Total (52 play weeks) | 37.28 | 30.48 | 36.08 | 27.55 |
| Merchants | 9.32 | 7.19 | 9.73 | 6.26 |
| Hiring queue | 4.23 | 2.73 | 3.73 | 2.33 |
| Pricing | 4.64 | 3.83 | 4.51 | 2.90 |
| Open quarter | 2.93 | 3.13 | 3.12 | 2.35 |
| Remote sale | 3.28 | 2.50 | 2.82 | 2.37 |
| Contracts | 2.66 | 1.31 | 0.63 | 0.61 |
| Production | 2.39 | 2.61 | 3.17 | 3.77 |
| Requests | 1.42 | 1.42 | 1.56 | 1.45 |
| `finish:stats` | 1.96 | 1.44 | 2.22 | 1.53 |

- **Total.** 4 workers: 30.48 s to 27.55 s (1.11x); 1 worker: 37.28 s to 36.08 s (1.03x). Each figure is one run.
- **Gains (4 workers).** Merchants -0.9 s, pricing -0.9 s, open quarter -0.8 s, hiring queue -0.4 s, year open 3.40 s to 2.46 s. Contracts at 1 worker fell from 2.66 s to 0.63 s.
- **Production got slower** in both columns (1 worker +0.8 s, 4 workers +1.2 s). Whether this is machine noise or a regression of this round is not decided by one run; hypothesis only: a change to shared production reads. Check it in the next batch.
- **Merchants at 1 worker** rose 0.4 s (9.32 s to 9.73 s) while 4 workers fell; one run, noise not excluded.
- **Turn kinds (4 workers, s).** Ordinary 16.96 to 16.07, quarter open 7.56 to 6.51, quarter close 1.91 to 1.89, year open 3.40 to 2.46, year close 0.64 to 0.62.
- **Remaining.** 9.7 s remain to the 17.9 s target (4 workers, 27.55 s).

## 23. Measured result of speed-up round 5 merged at `2c9331f`, and a PGO build (2026-12-18)

Round 5 (merchants, opening quarter, hiring and facility stock, requests and pricing, lots, production fixes, review fixes) was merged on top of section 22 and measured, together with the profile-guided build (PGO, `engine/scripts/pgo_build.sh`, training run 26 weeks). Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage11-w1-run1`, `stage11-w4-run1` (normal build) and `stage11-pgo-w1-run1`, `stage11-pgo-w4-run1` (PGO build); the raw profile CSV is not committed. One run each in a cloud Linux container (4 cores), commit `2c9331f`. Not mixed with the Windows figures of section 20. PGO is a build option, not a code change.

### 23.1 Checks [measured]

All results the same as the reference: seed 1 (4 and 1 workers), seed 2 (8 workers), S1 (2 workers) and the shadow run (3 workers) are identical (73, 73, 73, 73 and 54 turns). The PGO binary is also identical to the reference for seed 1 with 4 and 1 workers (73 turns each). 13 invariants hold, the save load check passes, 21 fault injection tests pass, `fes-golden check` and `--steps` exit 0 (0 different). Format, compile (all targets, plain, wasm32) and file length checks pass. `llvm-tools-preview` was added to the toolchain for the PGO run.

### 23.2 Time [measured, one run each]

| Part | Section 22, 1 worker (s) | Section 22, 4 workers (s) | 1 worker (s) | 4 workers (s) | PGO 1 worker (s) | PGO 4 workers (s) |
|---|---:|---:|---:|---:|---:|---:|
| Total (52 play weeks) | 36.08 | 27.55 | 35.51 | 25.45 | 40.94 | 30.06 |
| Merchants | 9.73 | 6.26 | 9.94 | 6.36 | 10.94 | 7.18 |
| Hiring queue | 3.73 | 2.33 | 3.76 | 2.25 | 4.13 | 2.61 |
| Pricing | 4.51 | 2.90 | 3.99 | 2.72 | 4.36 | 3.14 |
| Open quarter | 3.12 | 2.35 | 2.91 | 2.07 | 3.69 | 2.70 |
| Remote sale | 2.82 | 2.37 | 2.69 | 1.99 | 3.27 | 2.43 |
| Production | 3.17 | 3.77 | 2.81 | 2.74 | 3.29 | 3.24 |
| Requests | 1.56 | 1.45 | 1.19 | 1.00 | 1.36 | 1.17 |
| `finish:stats` | 2.22 | 1.53 | 2.58 | 1.48 | 3.33 | 1.90 |

- **Total (normal build).** 4 workers: 27.55 s to 25.45 s (1.08x); 1 worker: 36.08 s to 35.51 s (1.02x). Each figure is one run.
- **Gains (4 workers).** Production 3.77 s to 2.74 s (the section 22 slowdown is gone), requests 1.45 s to 1.00 s, remote sale 2.37 s to 1.99 s, open quarter 2.35 s to 2.07 s, pricing 2.90 s to 2.72 s. Merchants (6.26 s to 6.36 s), the hiring queue and `finish:stats` did not change beyond one-run noise.
- **PGO is slower here.** The PGO binary took 40.94 s (1 worker) and 30.06 s (4 workers) against 35.51 s and 25.45 s for the normal build: 15% and 18% slower, in every part. The result is identical, so it is safe but gives no gain in this setup. It should not be adopted on this evidence. Hypothesis only: the 26-week training run covers a different mix of code than the 52-week profile run; not tested.
- **Turn kinds (4 workers, s).** Ordinary 16.07 to 14.90, quarter open 6.51 to 5.86, quarter close 1.89 to 1.78, year open 2.46 to 2.30, year close 0.62 to 0.60.
- **Remaining.** 7.5 s remain to the 17.9 s target (4 workers, 25.45 s, normal build).

## 24. Merchant row detail measurement at `b454a18` (2026-12-18)

Measurement only, as handover section 14 limits it: one normal release build, fullscale, seed 1, 52 weeks, `--pass profile`, 1 worker and the default worker count (4 on this machine). No other checks were run on this commit; its only code change is sampled timers (one search in 32, `STEP_SAMPLE_EVERY`). Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage12-w1-run1` and `stage12-w4-run1` (all `merchants/` and `wholesale_bids/` timers; earlier columns hold 0 in the new rows). One run each in a cloud Linux container (4 cores). Totals of these runs: 35.53 s (1 worker) and 29.64 s (4 workers); the 4-worker total is above section 23 (25.45 s) with no relevant code change, so run-to-run machine noise of several seconds is in these runs and the totals are not compared with section 23.

### 24.1 Sampled timers times 32 [measured sample, estimated whole]

| Timer | Measured, 1 worker (s) | x32, 1 worker (s) | Measured, 4 workers (s) | x32, 4 workers (s) |
|---|---:|---:|---:|---:|
| `merchants/execute/rows` (whole, measured) | 3.02 | - | 3.31 | - |
| `step_sampled/total` | 0.113 | 3.62 | 0.123 | 3.94 |
| `try_start_trip` | 0.080 | 2.57 | 0.087 | 2.78 |
| ... `weigh_cells` | 0.047 | 1.51 | 0.052 | 1.65 |
| ...... `stock` (lot lookup per cell) | 0.018 | 0.59 | 0.021 | 0.67 |
| ...... `routes` (route loop per stocked cell) | 0.013 | 0.42 | 0.014 | 0.45 |
| ...... `prepare` (stocked cells, route slots) | 0.008 | 0.25 | 0.008 | 0.27 |
| ... `bids` | 0.020 | 0.64 | 0.021 | 0.66 |
| ... `requests` | 0.007 | 0.23 | 0.008 | 0.24 |
| ... `buy_and_depart` | 0.004 | 0.12 | 0.004 | 0.14 |
| `sell_or_carry` | 0.014 | 0.44 | 0.015 | 0.48 |

- **Where the time goes.** In the 4-worker run, the trip search (`try_start_trip`) is about 2.8 s of the 3.3 s of `merchants/execute/rows` (estimate), and `weigh_cells` is about 1.65 s of that, split about 40% lot lookup, 27% routes and 16% preparation (the rest is in `weigh_cells` itself). The bids pass inside the trip search is about 0.66 s.
- **Caveat.** The estimate sums to more than the measured row time (`step_sampled/total` x32 is 3.94 s against 3.31 s measured), so the sampling clock reads and the one-in-32 choice add error. Read the shares, not the seconds.

## 25. Final verification and timing at `21bf937` (2026-12-18)

The full verification procedure (handover section 4) was run on the branch tip, which includes all rounds since section 22 and the merchant stock lookup change (`21bf937`). Raw data: `../research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`, columns `stage13-w1-run1` and `stage13-w4-run1` (the raw profile CSV is not committed). One run each in a cloud Linux container (4 cores). Not mixed with the Windows figures of section 20.

### 25.1 Checks [measured]

All pass. Format, compile (all targets, plain, wasm32) and file length checks pass. Seed 1 (4 and 1 workers), seed 2 (8 workers), S1 (2 workers) and the shadow run (3 workers) are identical to the reference (73, 73, 73, 73 and 54 turns). 13 invariants hold, the save load check passes (turns 26 and 32), 21 fault injection tests pass, `fes-golden check` (184 ported, 4 not ported, 0 different) and `--steps` exit 0.

### 25.2 Time [measured, one run each]

| Part | Section 23, 1 worker (s) | Section 23, 4 workers (s) | 1 worker (s) | 4 workers (s) |
|---|---:|---:|---:|---:|
| Total (52 play weeks) | 35.51 | 25.45 | 37.56 | 29.63 |
| Merchants | 9.94 | 6.37 | 10.20 | 6.98 |
| Hiring queue | 3.76 | 2.25 | 3.94 | 2.73 |
| Pricing | 3.99 | 2.72 | 4.19 | 3.16 |
| Open quarter | 2.91 | 2.07 | 3.25 | 2.72 |
| Remote sale | 2.69 | 1.99 | 2.90 | 2.26 |
| Production | 2.81 | 2.74 | 3.08 | 3.33 |
| Requests | 1.19 | 1.00 | 1.27 | 1.13 |
| `finish:stats` | 2.58 | 1.48 | 2.87 | 1.80 |
| `merchants/execute/rows` | 3.08 | 2.92 | 2.75 | 2.90 |

- **No gain is shown by this run.** The 4-worker total is 29.63 s against 25.45 s in section 23, and every system is 5 to 30% higher, including those the later commits did not touch (pricing, remote sale, `finish:stats`, open quarter). The section 24 run (29.64 s with 4 workers, 35.53 s with 1 worker) is at the same level. This looks like a slower machine state, not a code regression, but one run each cannot show it; it is a hypothesis. Section 23 (25.45 s) is the best measured 4-worker total on this code line, and 29.63 s the latest.
- **Merchant stock lookup change.** `merchants/execute/rows` at 1 worker is 2.75 s (section 24: 3.02 s, section 23: 3.08 s) and at 4 workers 2.90 s (3.31 s, 2.92 s). The 1-worker row is lower while all other systems are higher, which points to a small gain (about 0.3 s at 1 worker); the 4-worker row does not show it. One run each.
- **Turn kinds (4 workers, s).** Ordinary 16.94, quarter open 6.85, quarter close 2.14, year open 2.98, year close 0.72.
- **Remaining.** 11.7 s remain to the 17.9 s target on this run's 4-worker total (29.63 s); 7.5 s against the best total (25.45 s, section 23).

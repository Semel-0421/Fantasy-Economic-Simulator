# Engine speed-up — integrated plan · 2026-12-17

This is a planning and review document. Engine implementation and benchmark runs start only after the owner gives approval.

This document merges the sources below after cross-checking them, and it replaces Task 3 onward of `2026-12-16-engine-exact-speedups.md`.

- Research report: `../research/2026-12-16-speedup-direction/README.ko.md` and the 6 files under `notes/`
- Codex independent review: `../research/2026-12-16-speedup-direction/codex-independent-review.ko.md` (commit 3620919)
- Antigravity independent review: `../research/2026-12-16-speedup-direction/independent-review.md` (commit a3cb9bb)
- Per-item verdicts across the three sources: `../research/2026-12-16-speedup-direction/three-way-comparison.ko.md`
- Raw instrumentation data: run A (`…task2-run1.csv`) and run B (`…task2b-run1.csv`) in `../research/2026-12-16-engine-exact-speedups/raw/`
- Direct code check: `engine/fes-sim/src/` at commit e1edf93 (read-only, 2026-12-17)

Markers: [re-aggregated] a value recomputed from the raw CSV data. [code] a fact checked directly in the code. [source] a value reported in the literature. [estimate] a projection made in this document. All measured values are fullscale, seed 1, 52 weeks of play, a single measurement, taken on a shared 4-core Linux machine, and are reference values only.

## 1. Goal and conditions

- **Final goal**: cut the total fullscale 52-week run time to 10% of the current value. Run B baseline: 179.2 s → 17.9 s [re-aggregated].
- **Decision criteria (owner decision, 2026-12-17)**: few errors, a good player experience, and easy maintenance. A change that meets these criteria is allowed even if the result for the same seed differs from the previous version.
- **Always kept**: determinism (the same seed and input give the same result), accounting correctness, NPC and market counts, compatibility with existing saves (old saves can still be read).
- **Allowed**: changes to calculation order, processing timing or rule details that make the numeric results differ. Each such change is handled on its own and goes through the procedure in section 8.2.
- **Release target**: Steam native desktop, Windows first. wasm/browser is not used.
- **Structure**: keep the object-oriented design and module boundaries. Waste is removed through "index objects built once per turn or per pass".
- **Order principle**: do the result-preserving changes (stages 0–6) first, and the result-changing changes (R stages) after them, one at a time. A before-and-after per-turn comparison catches errors most cheaply when the result is preserved.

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
| Merchants `agents.merchants` | 28.24 | ordinary | wholesale bids 20.31 (retail queue 15.52, scheduling 3.35), execution 3.54, undecomposed about 4.4 |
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
| Requests 2.30, credit 1.44, other 1.98 | 5.72 | ordinary | |
| Total | 179.17 | | |

Destination search time is contained within the items above (22.47 s for hiring, 8.94 s for remote sale). Do not add it separately.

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

A one-year measurement cannot tell the cost of a long run (30 years). The cause of the bank auction growth was confirmed in the code (section 4.3).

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
- **Row precheck and capacity reuse.** The five conditions that make a row's capacity 0 are independent of destination and good. In the hiring pass the tables read by the capacity do not change during the loop, so the capacity can be reused per (row, origin, destination, good). The sale pass changes contracts and cargo each time a sale succeeds, so it invalidates then.
- **Unit-price reuse.** The expensive part of `load` is the unit price, which depends only on (destination, good, owner currency).
- **What must be kept.** Row order, tie rule under strict comparison, existing-hire priority, the comparison record before the assignment check (`compared`), and the final quote per lot.
- **Cargo table scans in stage/unstage.** Each lot triggers 4 full scans of the cargo table (the 2 stage scans miss and run to the end; the 2 unstage scans hit at the last row). This is 5.54 s in the hiring queue [re-aggregated], and the undecomposed 5.53 s in remote sale appears to have the same cause [estimate]. An internal cargo-table index removes only the scanning.
- **What is not done.** Stage/unstage itself is not skipped or replaced with a read-only evaluation. The non-direct review reads the staged cargo, and it has not been confirmed that unstage restores row order exactly.

### 4.2 Wholesale bids (`agents/merchants/system.rs`, `agents/demand_forecast.rs`, `economy/markets.rs`)

- A single retail-queue call redoes everything: subtree collection, sorting, per-sub-region close and road checks, weekly order calculation, and shelf and wallet map construction. It is called 7.72 million times [re-aggregated].
- There is no order dependence between calls. The world is read-only, and wallets and shelves are built fresh on each call.
- Shareable: the sorted sub-region list per node (valid until the tree and roads change), the reachable flag per (target node, close turn), the weekly order and common demand terms of a node (valid only within a pass; household cash changes between stages), and the shelf copy per (cell, currency).
- Approach not used: summing subtree results from the bottom up. The call result differs per target (the target cell's remainder handling, target-based conditions, shortfall handling order, shared wallets), so the same result does not come out.
- Scheduling section (3.35 s, 1.65 million calls [re-aggregated]): each cell scans the whole group to find the first wholesaler and allocates a tax-rate vector. Build a per-node "first wholesaler" table and per-dealer tax rates once per pass. `caches.dealer` is the last wholesaler, so it is not used as a substitute.
- The 3 callers in other stages (`commands/trade/resale.rs:80`, `agency/offer.rs:669`, `remote_sale/opening.rs:479`) do not share pass-scoped values.

### 4.3 Repeated searches in ordinary turns

- **Bank auctions.** Failed auctions pile up, and every auction scans all lots every turn. Building the "set of facility accounts holding ownership" once per pass and rebuilding it only when a winning bid succeeds gives the same result.
- **Arrears, wages.** `fund_group_cash` (`intermediation/hiring.rs:59-95`) scans all agents when group cash runs short (210,671 times [re-aggregated]). `payable_without_reserve_limit` also scans everything for debts that need currency conversion (165,836 times [re-aggregated]). Build an "employer group → row list (ascending row number)" per pass. Moving the limit calculation after the payment is not used (it reads values that the payment changes, so the result would differ).
- **Weekly company tax.** Every week it scans the whole quarter-accumulated journal (28.12 million records [re-aggregated]) and picks only this week's. Remember the journal length at week start and read from there, keeping the turn condition and absolute indexes.
- **Pricing.** When foreign currency or proxy stock is present, the whole shelf is copied. A cap would change results, so switch to lazy iteration in the same order. Also reduce the per-cell exchange-budget cloning and vector allocation.
- **Merchants.** The calendar is regenerated 2 or more times a week. Share the one that was built. Skipping the idle-group aggregation in mode 1 is handled in the LOD aggregation code removal plan.
- **Continuing-firm settlement (quarter-open, 3.44 s).** Each tax group filters the journal. Batching it into one pass is done only after confirming nothing reads the journal between iterations.
- **Not analyzed.** Production, requests, credit, merchant execution, NPC loan search. Decide after stage 0 instrumentation.

### 4.4 Contract signing, cargo, checkpoint capture, journal

- **Contract signing.** 13.57 s in a single year-open turn. For a company party, first check whether its own calendar is enough, and compute transport options only when it is not (option computation is pure). Per candidate row, the full contract scan, cargo collection and sorting, and company profit map regeneration are shared within a pass.
- **Cargo table.** Row order is meaningful, and deletion works by moving the last row. The index must be an auxiliary map that does not touch row order, updated on add, delete and load.
- **Checkpoint capture.** Serializes the whole world and the stats section (including every archived period). It gets more expensive as the run gets longer. The final-row eviction path saves twice.
- **Journal archive.** `miniz_oxide` backend, zlib level 6.

## 5. Index design

There are four principles.

1. An index is derived data. It is not put in the save. The engine saves through `Component::write/read`, so pass-local objects and services are excluded automatically.
2. One object per index. The constructor takes a read reference to the world, the lookup API is read-only, and invalidation is an explicit method.
3. Iteration order must equal the existing full scan. Hash-map iteration is not used for results.
4. For each index, put a shadow check under the `testing` feature that asserts "index result = existing full-scan result".

| Index object | Owner | Key → value | Lifetime | Update / invalidation | Memory [estimate] |
|---|---|---|---|---|---|
| Destination index | `QuoteInputs` (pass-local object) | (origin, good, period) → list of (node, cell), ascending node | One pass | None (inputs are fixed during a pass). Paths without `QuoteInputs` keep the existing per-lot `OnceCell` | About 9 thousand keys per turn × average 17 entries × 8 bytes ≈ 1.2MB |
| Row capacity record | `QuoteInputs` | row → precheck result, (row, origin, destination, good) → capacity | One hiring pass. Cleared on sale success in a sale pass | Sale success, cargo or contract change | A few MB at most. Needs measurement |
| Unit-price record | `QuoteInputs` | (destination, good, currency) → unit price | One pass. Cleared on sale success in a sale pass | Price or exchange-rate change | Under 1MB |
| Retail region index | Service next to the road distance table | node → sorted sub-regions | Whole run | Rebuilt when tree or roads are replaced (history application, load) | Node count × tree depth × 4 bytes |
| Bid pass record | Wholesale-bid preparation object | (node, close turn) → reachable / payer, node → weekly order / common demand term, node → first wholesaler, dealer → tax rate, (cell, currency) → shelf copy | One bid pass | None (fixed during a pass). Do not share with other stages | Under 1MB |
| Ownership account set | Local object of the auction close function | set of facility accounts | One pass | Rebuilt when a winning bid succeeds | Lot count × 8 bytes |
| Group row list | Local object of the wage, arrears and tax passes | employer group → row list | One pass | On hiring change (confirm before implementation that none occurs during a pass) | Agent count × 4 bytes |
| Signing pass record | Local object of the signing loop | origin → rows / reservations, company profit map, trait table | One signing pass | Contract signing, reservation change | Under 1MB |
| Cargo auxiliary index | Inside `CargoTable` (fields made private) | (holder, good) → row number. Lookup only | Same as the table | On add; on delete, reassign the moved row; on load. Excluded from table equality comparison. Uses the repository's `IntMap`, no new dependency | Row count × 16 bytes |
| Weekly journal position | `Journal` | record / accrual / good lengths at week start | One week | Week start, clearing at quarter-close, load | A few dozen bytes |

Pass-local objects have short lifetimes, leaving little room for invalidation mistakes. Indexes that live for the whole run (retail region, cargo) are implemented only after every update point has been enumerated.

## 6. Stages and re-estimate

The baseline is run B at 179.17 s. All savings are [estimate], and overlapping items are subtracted only once. Stage pass conditions are in section 8.

| Stage | Target (run B) | Method | Expected saving (s) | Cumulative after stage (s) | Cumulative factor | Correctness risk | Approval |
|---|---|---|---:|---:|---:|---|---|
| 0 | Baseline instrumentation and verification groundwork | Re-measure on Windows, shadow-check scaffold, memory instrumentation, long-run growth measurement, decompose the undecomposed part of ordinary turns | 0 | 179 | 1.0 | None | Not needed |
| 1 | Hiring queue 43.92 | Destination index (−21.5), zero-load early return and row precheck / capacity reuse (−7 to −9), internal cargo-table index (−3.9 to −5.0) | 32–36 | 144–147 | 1.22–1.25 | Medium: order, ties, invalidation, index update points | Not needed |
| 2 | Remote sale 18.63 | Same destination index (−8.7), same cargo index (−3 to −4.5), shared origin-common search for non-direct (−0 to −3) | 12–16 | 128–135 | 1.33–1.40 | Medium: invalidation after a sale | Not needed |
| 3 | Wholesale bids 20.31 | Retail region index, shared node weekly order, shared shelf copy (−5.4 to −10.1), first-wholesaler table and per-dealer tax rates (−1.3 to −2.3) | 7–12 | 115–128 | 1.40–1.56 | Medium: respecting pass scope | Not needed |
| 4 | Repeated searches in ordinary turns (auctions 4.06, wages / arrears 13.79, company tax 3.34, continuing-firm settlement 3.44, pricing 7.00, merchants undecomposed 4.4) | Ownership set, employer index, weekly journal position, lazy iteration, shared calendar | 17–27 | 88–112 | 1.60–2.03 | Low to medium | Not needed |
| 5 | Contract signing 13.95 | Lazy evaluation, signing pass record, use of the cargo index | 6–10 | 79–106 | 1.70–2.28 | Medium: invalidation on signing | Not needed |
| 6 | Second instrumentation and build | Remove newly exposed repetition, PGO, mimalloc comparison | 5–15% of remaining time + TBD | 67–100 | 1.8–2.7 | Low | Not needed |


- Build settings: the harness already uses LTO and one codegen unit. What remains is PGO and the allocator, which the literature puts at 5–15% combined [source: research notes].
- The "TBD" in stage 6 can be known only by measuring again after stages 1–5. In the literature, fixing one bottleneck exposes the next [source: EURACE].
- Lot-batch evaluation (evaluating lots with the same conditions once) depends on group, facility, quantity / owner and assignment changes, so the result would differ. It is removed from this table and moved to R4.
- Antigravity's single-thread estimate of 4.3–7.2x is not adopted as a value in this table. It presupposes checkpoint capture replacement, compression replacement, and fixes that change results. Those fixes were moved to the R-stage candidates in section 6.1. The basis is section 4 of `three-way-comparison.ko.md`.

### 6.1 Result-changing changes (R stages)

Do these after stages 0–6. The starting value is the cumulative 67–100 s after stages 0–6. All savings are [estimate], and items whose design is not finished have wide ranges. Do one at a time and go through the procedure in section 8.2.

| Stage | Target | Method | What changes | Expected saving (s) | Cumulative after stage (s) | Cumulative factor | Risk |
|---|---|---|---|---:|---:|---:|---|
| R1 | Checkpoint capture 12.89 | Validate first and then apply, or an undo that records only changed values | How a failure path is recovered. The normal-path result must stay the same | 6–12 | 55–94 | 1.9–3.3 | High: missed recovery |
| R2 | Journal compression 8.95 | Faster implementation of the same zlib format | The compressed bytes of the save. The content is the same and old saves still load | 4–6 | 49–90 | 2.0–3.7 | Low |
| R3 | Retry of failed auctions | Set a retry condition or an expiry rule | Auction rules | 0–0.5 (for 1 year). Large in long runs | 49–90 | 2.0–3.7 | Medium: rule design |
| R4 | Remaining hiring queue time 8–12 | Group lots with the same conditions and evaluate once | Per-lot assignment results | 4–8 | 41–86 | 2.1–4.4 | High: assignment rules redesigned |
| R5 | Remaining wholesale-bid time 8–14 | Compute the retail queue bottom-up in one pass | Shortfall handling order, per-target remainder handling | 3–8 | 33–83 | 2.2–5.4 | High: demand distribution rules |
| R6 | Ordinary turn | Simplify the wage-limit calculation order, cap the shelf copy | Some payment and purchase results | 2–5 | 28–81 | 2.2–6.4 | Medium |
| R7 | Wait at quarter-open turns | Spread the open-time work across several turns | When hiring and settlement take effect | Total time unchanged. Only the worst-turn wait drops | – | – | High: only if still needed after R4 |
| P | Everything remaining | Plan in parallel, apply in order | None (same result regardless of thread count) | 4 cores 1.5–2.5x, 8 cores 2–3.5x | 8 cores 8–41 | 4.4–22 | High: structure change |

- R1 and P aim to leave results unchanged, but their structural risk is high, so they are placed in this table.
- R3 is also an error-reduction item. Today, failed auctions are never removed and keep piling up.
- R4 and R5 contribute most to the factor, but the rule design must come first. They are implemented after the owner approves the design.

### 6.2 Verdict against the goal

- **Result-preserving changes only (stages 0–6)**: 1.8–2.7x [estimate].
- **Including R1–R6, single thread**: 2.2–6.4x [estimate]. The range is wide because the designs of R4 and R5 are not decided.
- **Including parallelization (8 cores)**: 4.4–22x [estimate]. 10% is reached around the middle of this range. On 4 cores, it is reached only if the single-thread result is near the upper end.
- Keep the 10% goal. Re-measure at every stage and update the table.

## 7. Items needing owner confirmation

Result changes are allowed in principle. The items below need the owner to confirm the design or the direction before implementation.

| Item | What to confirm | When |
|---|---|---|
| R3 failed auctions | Retry condition and expiry rule | Before the R stages start |
| R4 lot-batch evaluation | Grouping criteria and assignment rules | Before the R stages start |
| R5 retail queue one-pass computation | Shortfall distribution rules | Before the R stages start |
| R7 spreading open-time work | Whether it is needed. Judge by measurement after R4 | After R4 |
| P parallelization, dedicated simulation thread | Starting the structure change | From the measurement after stage 6 |
| Re-recording fixtures | For each result-changing change, re-record the golden fixtures and the baseline digests | Each change |
| Still forbidden | A save format change that makes old saves unreadable, reducing NPC or market counts, breaking determinism | – |

## 8. Verification method

Accounting invariants catch only errors where money or goods leak or appear. Errors where an index returns a stale value, tie order changes, or an evaluation is skipped can happen even when the accounting is correct. In the fault injection of Task 1, the mint +1 fault was caught only by the per-turn comparison. So the checks are used together.

| Check | What it catches | Stages 0–6 | R stages |
|---|---|---|---|
| Per-turn state before-and-after comparison | Every unintended change | Required | Not usable (explain the first difference instead) |
| Shadow check | Errors where an index or cache gives a different answer from the existing full scan | Required | Required |
| Accounting invariants | Mismatches in money, stock and lots, ledger, contracts, ownership | Required | Required |
| Determinism | Difference between two runs of the same seed | Required | Required |
| Saves | Load an old save and continue, save then load | Required | Required |
| Economic indicator ranges | Side effects of a rule change | – | Required |

### 8.1 Result-preserving changes (stages 0–6)

Rules 1–5 of the earlier plan remain valid. Every stage must pass all of the following.

- **Per-turn state digest comparison**: on fullscale seeds 1 and 2 (52 weeks) and S1 seed 11, the digests before and after the change are equal at every turn.
- **Shadow check**: for each index, assert "index result = existing full-scan result", including order. The old calculation is kept under the `testing` feature. Run it on real fullscale inputs in an ordinary week, a quarter-open week and a year-start week.
- **Accounting invariants**: no violation in the same run.
- **Counters**: call counts drop as predicted, and counters outside the target stay unchanged.
- **Repository-rule checks**: `fes-golden check`, formatting, full build check, file length, focused tests.
- **Time**: use the machine exclusively, 3 runs before and after, median and range. Changes under 10% are judged by counters.

### 8.2 Result-changing changes (R stages)

One change is one commit group. Do not mix several changes.

1. **Change specification.** Before implementation, write what changes, why, and in which direction. Also write what must not change.
2. **Separate the mechanism from the rule.** If an index or cache is added together, first pass that alone through 8.1, and then make the rule change on top of it separately.
3. **Shadow check.** Compare the new calculation with a slow but simple reference implementation to confirm that it behaves as specified.
4. **Invariants, determinism, saves.** Pass every check in the table above. This includes a run that continues from an old save.
5. **Explain the first difference.** Find the turn and item where the digests before and after the change first diverge, and confirm that it matches the specification. A difference not in the specification is treated as an error.
6. **Economic indicator comparison.** Compare before and after on seeds 1 and 2 and on S1. Indicators: bankruptcy rate, shortage and surplus share, prices, money supply, employment, trade volume, contract count. Set the allowed width in stage 0, based on the spread between seeds. Also run the existing `living_start` check.
7. **Re-record fixtures.** Only after the above passes and the owner confirms, re-record the golden fixtures and the baseline digests. State the re-recording in the plan stage of that change.

### 8.3 Strengthening the checks themselves (stage 0)

- Of the five invariants, only money has been verified by fault injection. Check that the other four also catch deliberately injected faults.
- Build a shadow-check framework under the `testing` feature. An index object can be compared with the existing search in one `shadow_assert` line.
- If R1 (checkpoint capture) is done, force the failure path and compare the state hash after recovery.
- If R2 (compression) is done, change the digest to be computed on the decompressed content.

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
| Revise | Task 5 (checkpoint capture): 5b moves from "not proposed" to R1. Excluding archived periods and removing duplicate saves are added as candidates |
| Revise | Condition: from "change no result at all" to "keep determinism, accounting, NPC counts and save compatibility; allow result changes, each through the procedure" (owner decision 2026-12-17) |
| Revise | Verification: add save restore and forced failure-path checks to the stage pass conditions. Reference machine becomes Windows native |
| Remove | "About 5.8x ceiling", "31 s unattributed", the 48-turn-based turn table, the mixed run A/B table. wasm considerations |
| Remove | The research report's reading that "21.9 s of zero-capacity rows is the main target" (12.5 s of destination search was contained within it) |
| Add | Stage 0 (Windows baseline instrumentation, memory, long-run growth). Internal cargo-table index in stage 1. Stage 4 (repeated searches in ordinary turns: auctions, wages / arrears, weekly company tax, continuing-firm settlement, pricing, merchant calendar). Stage 5 (lazy evaluation and pass record for contract signing). Stage 6 (second instrumentation, PGO, allocator). Index design principles and table (section 5). Memory plan (section 9) |
| Add | Moved from out of scope: parallelization (P) |
| Add | R stages (R1–R7) and their verification procedure (section 8.2), strengthening of the checks (section 8.3) |
| Add | Five approaches not used: replacing the wholesaler lookup with the cached dealer, summing the retail queue's subtrees, moving the wage-limit calculation after the payment, capping the shelf copy in pricing, skipping stage/unstage |

## 11. Decisions for the owner

1. **Approval of this integrated plan and the starting scope.** Decide whether to start with stages 0 and 1.
2. **Who does the Windows measurement, and where.** A cloud session cannot connect to a Windows machine. I recommend having Codex run it locally.
3. **Whether to design the indexes for parallelization.** I recommend a "read-only plan + ordered apply" structure (the extra cost is small and there is no rework).
4. **Rule design for R3, R4 and R5.** While stages 0–6 are in progress, the design proposals are prepared separately and submitted. They are confirmed then.
5. **When to clean up wasm.** When to remove the `fes-wasm` crate and the wasm checks in CI. Until removal, keep passing the wasm checks as the repository rules require.
6. **Long-run criterion.** Whether to judge the 10% goal on a 1-year run only, or to include a multi-year run (for example 5 years). Some items get slower as the run gets longer, so I recommend setting a multi-year criterion as well.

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
- The parallel fraction for parallelization cannot be known without a measurement after stage 6.
- The Steam hardware survey figure must be re-checked on the original page.

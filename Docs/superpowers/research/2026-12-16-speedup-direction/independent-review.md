# Independent Review of the 10% Runtime Target (10x Speedup)

- **Reviewed commit**: `e1edf93` (`origin/claude/relaxed-gates-83gt3t`)
- **Scope**: Read-only verification of raw CSV telemetry (`fullscale-seed1-task2-run1.csv`, `fullscale-seed1-task2b-run1.csv`), reports, and Rust engine source (`engine/`). No engine code was modified.
- **Evidence tags**: `[CSV re-aggregation]` = directly re-summed from raw CSV rows (play 52 weeks, `turn` 20..71, `kind` in `{ordinary, quarter_open, year_open, quarter_close, year_close}` unless noted); `[Code verified]` = directly verified in `e1edf93` source; `[Estimate]` = engineering projection.

---

## 1. Raw CSV Re-aggregation Audit

`Docs/superpowers/research/2026-12-16-speedup-direction/README.ko.md` mixes figures from **three different runs** (`engine-probe-baseline` 198.3 s median, `task2-run1.csv` 180.870 s, `task2b-run1.csv` 179.170 s), omits the **4 close turns**, and includes **`init` (prehistory) turns** in one addendum figure.

| Metric / CSV row | Claimed in report | `task2-run1.csv` (play 52w, t=20..71) | `task2b-run1.csv` (play 52w, t=20..71) | Verdict |
|---|---|---|---|---|
| 52-week play total (`total`) | ~181 s | **180.870 s** `[CSV re-aggregation]` | **179.170 s** `[CSV re-aggregation]` | Matches `task2` |
| Ordinary 44 turns (`kind=ordinary`) | 66.5 s (1.5 s/t) | **60.198 s** (1.368 s/t) `[CSV re-aggregation]` | **57.078 s** (1.297 s/t) `[CSV re-aggregation]` | **Mismatch** (taken from 198.3 s baseline) |
| Quarter-open 3 turns (`kind=quarter_open`) | 76.1 s (~25 s/t) | **70.262 s** (23.421 s/t) `[CSV re-aggregation]` | **70.767 s** (23.589 s/t) `[CSV re-aggregation]` | **Mismatch** (taken from baseline) |
| Year-open 1 turn (`kind=year_open`) | 36.7 s | **33.048 s** `[CSV re-aggregation]` | **34.568 s** `[CSV re-aggregation]` | **Mismatch** (taken from baseline) |
| Quarter-close 3 + Year-close 1 (`quarter_close`, `year_close`) | **Omitted** (counted 48 turns) | **13.428 + 3.934 = 17.362 s** `[CSV re-aggregation]` | **13.007 + 3.750 = 16.757 s** `[CSV re-aggregation]` | **Omitted** |
| `begin:queue_facility_hires` | 43.9 s | **40.419 s** `[CSV re-aggregation]` | **43.917 s** `[CSV re-aggregation]` | **Run mixing** (+3.50 s probe overhead in `task2b` `[CSV re-aggregation]`) |
| Hiring destination scan (`.../destination_scan_in_{direct,non_direct}`) | ~22.5 s | Not instrumented | **12.506 + 9.959 = 22.465 s** `[CSV re-aggregation]` | Matches (note `in_direct` 12.506 s is **nested inside** `row_zero_capacity` 21.856 s `[CSV re-aggregation]`) |
| Hiring `direct_trip` zero-capacity rate | 99.3% of 83.03M | 83,031,167 (`plan_direct.destinations`) `[CSV re-aggregation]` | 82,470,163 / 83,031,167 = **99.32%** `[CSV re-aggregation]` | Matches (all callers combined: 82,552,578 / 83,494,640 = **98.87%** `[CSV re-aggregation]`) |
| Hiring lots / distinct `(origin, good)` | 1.30M / ~36k | 1,300,262 / n/a `[CSV re-aggregation]` | **1,300,262 / 35,768** `[CSV re-aggregation]` | Matches |
| Remote sale destination scan (`facility_remote_sale/.../destination_scan_*`) | ~10.6 s (`README.ko.md:98`) | Not instrumented | **0.185 + 8.754 = 8.939 s** `[CSV re-aggregation]` | **Overstated** (10.629 s includes `init` turns 1.690 s `[CSV re-aggregation]`) |
| `merchants/wholesale_bids` / `wholesale_bids/retail_queue` | 21.0 s / 16.1 s (7.72M calls) | **20.986 s / 16.074 s (7,718,984 calls)** `[CSV re-aggregation]` | 20.311 s / 15.520 s (7,718,984 calls) `[CSV re-aggregation]` | Matches `task2` |
| `agents.facility_remote_sale` / `non_direct` | 19.0 s / 11.1 s | **19.015 s / 11.069 s** `[CSV re-aggregation]` | 18.625 s / 10.838 s `[CSV re-aggregation]` | Matches `task2` |
| `contracts/signing_loop` / `carriage_sides` | 13.2 s / 12.0 s (21,913 calls) | **13.194 s / 11.955 s (21,913 calls)** `[CSV re-aggregation]` | 13.567 s / 12.302 s (21,913 calls) `[CSV re-aggregation]` | Matches `task2` |
| `open_quarter/checkpoint_capture` | 115 calls, 16.55 GB, 13.6 s, 0 restores | **115 calls** (111 succession + 4 open_quarter), **16.553 GB**, **13.576 s**, **0 restores** `[CSV re-aggregation]` | 115 calls, 16.553 GB, 12.892 s, 0 restores `[CSV re-aggregation]` | Matches `task2` |
| `quarter_close/archive` / `archive_compress` | 9.4 s / gzip 9.0 s | **9.435 s / 8.983 s** `[CSV re-aggregation]` | 9.387 s / 8.945 s `[CSV re-aggregation]` | Time matches; format is **zlib/DEFLATE level 6**, not gzip (`engine/fes-sim/src/stats/save/journal_archive.rs:120` `[Code verified]`) |
| `economy.pricing` / `finish:operating_arrears` / `agents.production` | 7.5 / 6.6 / 4.3 s | **7.465 / 6.603 / 4.337 s** `[CSV re-aggregation]` | 6.999 / 6.461 / 4.118 s `[CSV re-aggregation]` | Matches `task2` |
| Cargo lookups (`cargo.lookups`, `cargo.lookup_table_rows`) | 293,317 × ~3,150 rows | **293,317 / 923,351,881 (avg 3,148.0)** `[CSV re-aggregation]` | Identical `[CSV re-aggregation]` | Matches (but **excludes** internal `CargoTable::find` calls in `stage`/`unstage` `[Code verified]`) |

---

## 2. Refuting the "~5.8x Upper Bound" and Auditing the "Unknown ~31 s" + Ordinary Turns

The **~5.8x ceiling (`181 / 31`) is invalid.**
- In `task2-run1.csv` (play 52 weeks), the sum of all top-level rows (names without `/`, excluding `total`) is **180.870 s** — an exact match (`diff = 0.0000 s`) to `total` (**180.870 s**), with `outside_timers` = **0.0118 s (0.0065%)** `[CSV re-aggregation]`.
- There is **no unmeasured 31 s black box**. The missing **34.36 s** `[CSV re-aggregation]` (against `task2`'s 146.51 s cherry-picked subset, or ~31 s after mixing `task2b`'s 43.9 s) consists of **already-timed systems omitted from the 150 s sum**:
  - `agents.merchants` outside `wholesale_bids`: **8.654 s** (`merchants/execute` 3.823 s + `refresh_needs` 0.613 s + **4.218 s unsplit inside `agents.merchants`**) `[CSV re-aggregation]`
  - `agents.labor` (`payroll/run_payroll`): **7.459 s** `[CSV re-aggregation]`
  - `agents.banks`: **5.094 s** (`bank/auctions` 4.573 s) `[CSV re-aggregation]`
  - `finish:company_tax`: **3.484 s** `[CSV re-aggregation]`
  - `agents.requests`: **2.433 s** `[CSV re-aggregation]`
  - `finish:stats` outside `archive`: **2.037 s** (`quarter_close/fold` 1.293 s, etc.) `[CSV re-aggregation]`
  - `agents.credit`: **1.501 s**; `begin:open_quarter` outside `apply_opening`: **1.132 s**; `begin:refresh_sale_currencies`: **0.913 s**; `agents.defense`: **0.670 s**; `contracts/run_week`: **0.371 s**; 43 small rows + `outside_timers`: **0.549 s** `[CSV re-aggregation]`.
- Ordinary 44 turns (**60.198 s**, **1.368 s/turn** `[CSV re-aggregation]`) are **95.3%** `[CSV re-aggregation]` accounted for by 9 systems: `agents.merchants` (25.346 s), `economy.pricing` (6.466 s), `agents.labor` (6.198 s), `finish:operating_arrears` (5.485 s), `agents.banks` (4.323 s), `agents.production` (3.757 s), `finish:company_tax` (2.819 s), `agents.requests` (2.098 s), `agents.credit` (1.283 s) `[CSV re-aggregation]`.

### Additional Concrete Waste Identified in `e1edf93` Code

1. **Uninstrumented `CargoTable::find` linear scans in `stage`/`unstage` — ~11.1 s total** (`queue_facility_hires` `stage` 2.632 s + `unstage` 2.908 s = **5.540 s**; `facility_remote_sale/best_sale` unsplit `with_staged` **~5.53 s** `[CSV re-aggregation]`):
   - `engine/fes-sim/src/agents/facilities/remote_sale.rs:173, 183, 262, 304-321` calls `CargoTable::add_titled_lot` -> `add_lot` and `take_available_title` **2,624,797 times** (1,300,262 + 1,324,535 lots `[CSV re-aggregation]`).
   - Each stage+unstage pair triggers **4 full linear scans** (`CargoTable::find`, `engine/fes-sim/src/agents/cargo.rs:455-457, 488-492, 651-668`; `engine/fes-sim/src/agents/cargo/carriage.rs:96-126`) over ~3,150 rows `[Code verified]`. None of these are counted in `cargo.lookups`. `CargoTable::collect_holders` (`cargo.rs:698-706`) is also O(N²) `[Code verified]`.
2. **Wholesale bids (`20.986 s`): per-cell full `GroupTable` scan in `schedule` + redundant subtree simulation in `retail_queue`** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/economy/markets.rs:185-188`: Inside `WholesaleBids::for_capacity` (called **1,647,145 times** for `schedule` `[CSV re-aggregation]`), `own_shelf` linearly scans `0..groups.count()` on every cell even though `prepare_wholesale_bids` (`engine/fes-sim/src/agents/merchants/system.rs:507-518`) already passed `self.caches.dealer[node]`, and `wholesale_tax_rates(ctx, dealer)` allocates a `Vec` on every cell `[Code verified]`.
   - `engine/fes-sim/src/agents/demand_forecast.rs:682-755, 778-783`: Across **7,718,984 calls** `[CSV re-aggregation]`, `retail_queue_at` allocates and sorts `descendants` (`collect_subtree`) every call, creates two `BTreeMap`s, calls `quote_owned_where(..., i32::MAX)` copying entire shelves, and re-simulates child subtrees redundantly for every ancestor market (region/nation/continent) `[Code verified]`.
3. **Bank auctions (`bank/auctions` 4.573 s, monotonic growth 20 ms -> 460 ms)** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/agents/bank_system.rs:195-201, 402, 477-489` calls `MarketStore::has_title` (`engine/fes-sim/src/economy/markets/lots.rs:353-358`) for every due/stuck auction every week, scanning every market cell and lot across the entire world `[Code verified]`.
4. **Payroll (7.459 s) + Operating arrears (6.603 s) = 14.062 s of full `AgentTable` scans** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/agents/intermediation/hiring.rs:59-95` (`fund_group_cash`, **210,671 full scans** `[CSV re-aggregation]`) and `hiring.rs:416, 439, 466` (`payable_without_reserve_limit`, **165,836 scans** `[CSV re-aggregation]`) scan `0..agents.count()` per debt. Furthermore, `payable_without_reserve_limit` is evaluated *before* attempting `pay(...)`, even when payment succeeds `[Code verified]`.
5. **Pricing (`pricing/serve_own` 5.269 s): unconditional full-shelf copy** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/economy/pricing/reprice.rs:124-136` and `engine/fes-sim/src/economy/pricing/foreign.rs:100-125` pass `i32::MAX` to `quote_shelf` whenever `b.fx.has_foreign()` is true, allocating and copying every lot on the cell shelf regardless of `funded` `[Code verified]`.
6. **Contract signing (`contracts/carriage_sides` 11.955 s, 21,913 calls)** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/agents/contract_system/signing.rs:212-246`: `side()` computes `self.carriers.options(ctx, party, lane)` *before* checking whether a trading company's own calendar (`self.calendar.signing_plan`) already suffices, discarding `options` on hit `[Code verified]`.
   - `engine/fes-sim/src/agents/contract_system/carriage_plan.rs:94-167`: per candidate row, calls `self_carriage_booked` (full contract scan, lines 125-132), `has_cargo` (`CargoTable::collect` full scan + `Vec` alloc + sort just to check `.is_empty()`, lines 114-119), `has_open_carriage` (lines 134-140), and `aggregate_own_available` (lines 144-167) `[Code verified]`.
7. **Weekly company tax (3.484 s) + Continuing company settlement (3.364 s)** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/agents/intermediation/tax_books/postings.rs:189, 219, 243` scans the entire quarter-to-date journal (`28.12M` records, `9.45M` goods, `0.94M` accruals `[CSV re-aggregation]`) every week just to filter `turn == self.turn`; `profit_by_period` (`engine/fes-sim/src/agents/intermediation/tax/weekly.rs:161-187`) similarly scans all quarter accruals `[Code verified]`.
   - `assess_pending_company_tax` (`tax/weekly.rs:259-264, 303, 307`), called in a loop by `settle_continuing_companies` (`succession.rs:419-432`), calls `ledger.retain_accruals(...)` and `pending.profits.retain(...)` **once per taxpayer group** -> O(groups × accruals) `[Code verified]`.
8. **Unsplit `agents.merchants` (4.218 s) and repeated `build_lines`** `[CSV re-aggregation]`:
   - `engine/fes-sim/src/agents/merchants/system.rs:96, 107, 114, 408`: even under `lod_mode == 1`, `pool_idle_groups` clears/resizes 9 `Vec`s and scans all agents weekly (`aggregate.rs:45-120`); `company_job_bookings` (`carriage_plan.rs:809-810`) calls `CompanyCalendar::rebuild` every week; `utilisation::record_week` (`utilisation.rs:227-265`) scans all `CargoTable::basis_lots()` weekly `[Code verified]`.
   - `build_lines` is recomputed weekly in both `agents.production` (0.563 s `[CSV re-aggregation]`) and `agents.requests` (`requests/post.rs:55`), plus twice on quarter-open (`remote_sale.rs:389`) `[Code verified]`.
   - *Unverified*: exact sub-shares inside `agents.merchants` unsplit 4.218 s and `open_quarter/apply_exits` non-checkpoint ~7.5 s (no sub-timers yet).

---

## 3. Exactness Proof for `(origin, good, horizon)` Destination Caching

**Verdict: Caching `scan_destinations()` output (`Vec<i32>`) by `(origin, good, horizon)` is 100% result-identical** `[Code verified]`.

- `engine/fes-sim/src/agents/facilities/remote_sale/quotes.rs:320-330` reads **only**:
  1. `MarketStore::market_count()` and `try_find_cell(node, lot.good)` (static market-good layout, `markets.rs:27-30, 490-497`) `[Code verified]`.
  2. `RoadDistances::turns(lot.origin, node)` (`RoadDistances` is built only in `world/mod.rs:579` and prehistory `start/history.rs:123`, `history/effects.rs:192`; **immutable during play turns**) `[Code verified]`.
  3. `(lot.origin, lot.good, self.horizon)` (`horizon` is always `WEEKS_PER_QUARTER = 13` in `plan_direct` and `best_sale`; `13 - turn` in `opening_direct`) `[Code verified]`.
- **Zero dependence** on lot quantity/owner/basis/sequence, facility, group, row, vehicle capacity, `assigned`, prices, stock, or RNG `[Code verified]`.
- Storing the resulting ascending `node` list preserves exact iteration and tie-break order. Using existing `RoadDistances::within(origin, horizon - 2)` (`road_distance.rs:94-98`) + sorting by `node` also accelerates initial cache fill `[Code verified]`.
- **Two important boundaries**:
  1. Whole-lot memoization of `plan_direct` ("batching identical lots") is **NOT** keyed solely by `(origin, good, horizon)` — it depends on `lot.group`, `lot.facility`, `lot.fill` (units/owner/basis/sequence), and `assigned` mutations (`remote_sale.rs:203`) `[Code verified]`.
  2. Moving `if units <= 0 { return None; }` before `self.load(...)` in `direct_trip` (`quotes.rs:562-586`) and hoisting destination-independent row checks (`vehicle_ready`, `lot_of`, `pending_rows`, `has_carriage_or_agency`, `carries_cargo` in `facility_direct.rs:85-122`) outside the destination loop are also **100% result-identical** `[Code verified]`.

---

## 4. Critique of Stages 0–5 and OOP/Modular Indexing Proposal

### Gaps & Misclassifications in the Current Roadmap
1. **Stage 3a (`facility_remote_sale` 19.0 s) misdiagnosed**: `RoadDistances` is **already precomputed** (`road_distance.rs:14-86` `[Code verified]`), and ~14.5 s of 19.0 s (`destination_scan` 8.94 s + `with_staged` ~5.53 s `[CSV re-aggregation]`) is the **exact same low-risk waste as Stage 1a** — no high-risk lower-bound pruning is needed to cut ~75% of it.
2. **Stage 4 build gains double-counted**: `engine/Cargo.toml:19-23` already sets `lto = true` and `codegen-units = 1` `[Code verified]`. Only **PGO + mimalloc** remain.
3. **Stage 2b ("period-only serialization") already exists**: `journal_archive.rs:293` already calls `world.journal.clear()` every quarter close `[Code verified]`. Also, `ArchivedPeriod::write` (`journal_archive.rs:69-80`) writes compressed bytes into the save, so switching `flate2` `miniz_oxide` -> `zlib-rs` (level 1) preserves DEFLATE save-format compatibility while **changing compressed save bytes / turn digest SHA-256** (digests must compare `raw_bytes()`/`sha256` if compressed bytes change) `[Code verified]`.
4. **Low-risk ordinary-turn O(N²) wins (22.1 s total: `labor`+`arrears` 14.06 s, `bank/auctions` 4.57 s, `company_tax` 3.48 s `[CSV re-aggregation]`)** should move ahead of high-risk work.

### Modular OOP Index Architecture
1. **`CargoTable` encapsulated internal index (`CargoIndex`)**: private `FxHashMap<(i32, i32), usize>` + `FxHashMap<i32, SmallVec<[usize; 4]>>` maintained inside `change_quantity`/`remove_row_swap_back`/`read`, transparent to callers and save format, verified via `debug_assert!`. Eliminates ~11.1 s in `stage`/`unstage` plus `cargo.lookups` and `has_cargo` scans.
2. **Pass/turn-scoped immutable index objects (`QuoteInputs` + `TurnIndex`)**:
   - `DestinationCache` (`(origin, good, horizon) -> Vec<i32>`) + pre-filtered `ready_automated` in `QuoteInputs` (shared by `queue_facility_hires` and `FacilityRemoteSale`).
   - `EmployerRowIndex` (`employer -> Vec<i32>`) shared by `payroll`, `operating_arrears`, and `succession`.
   - `ActiveTitleIndex` (`HashSet<Account>`) built once per `close_due_auctions`; `JournalWeekCursor` on `Journal` for O(week) `company_tax`.
3. **Bottom-up `RetailQueueBatch`**: single per-(good, clearance-turn) tree pass replacing redundant subtree re-simulations in `demand_forecast.rs:682-755`, validated by 1:1 shadow tests against `RetailProjection::at`.

---

## 5. Feasibility of the 10% Target (18.1 s)

- **Strictly within rules (single-thread, exact results, save-compatible)**: **~25–42 s (~4.3x–7.2x)** `[Estimate]` (quarter/year open 4t: 103.3 -> 10–18 s; ordinary 44t: 60.2 -> 12–22 s; close 4t: 17.4 -> 4–6 s with `zlib-rs` L1; plus PGO + mimalloc ~10–20% `[Estimate]`). This is substantially better than the prior report's 2–3.5x estimate because ordinary-turn O(N²) hotspots are now concretely identified, yet **18.1 s single-threaded remains at the aggressive edge**.
- **Owner-approval items needed to reliably reach <= 18 s (10%)**:
  1. **Deterministic parallel planning / sequential commit** (read-only quote/pricing/wholesale/contract passes; fixed-ID commit order; multi-thread digest equivalence gate) -> 1.8x–2.5x on 6–8 cores -> **~12–18 s (10x–15x)** `[Estimate]`.
  2. **Archive compression change**: `zstd` (save v18, retaining old DEFLATE reader) or **background compression thread** to drop ~9 s `[CSV re-aggregation]` from turn wall-clock.

---

## 6. Memory Measurement Plan (Peak, Churn, Leaks vs Fragmentation)

1. **`dhat-rs` heap profiling** (`debug = 1` release) on fullscale seed 1 over **13 / 52 / 104 weeks**: capture `total_bytes` (churn), `max_bytes` (`t-gmax`), post-quarter-close `curr_bytes` trend (turns 25, 38, 51, 64, ..., 116), and `t-end`.
2. **OS-level RSS / Windows Commit**: per-turn `VmRSS`/`VmHWM` (Linux) and `WorkingSetSize`/`PeakWorkingSetSize`/`PrivateUsage` (Windows `GetProcessMemoryInfo`).
   - Rising post-close `dhat curr_bytes` -> logical accumulation/leak (`carriage_progress`, stuck `AuctionTable`, `journal_archive.periods`).
   - Flat `curr_bytes` + stair-step `PrivateUsage`/`VmRSS` -> allocator fragmentation (validate by removing 144 MB × 115 checkpoint churn and comparing `mimalloc`).
3. **Per-quarter container telemetry**: log `len`, `capacity`, and estimated bytes of `journal_archive.periods`, `MarketStore.lots`, `carriage_progress`, `AuctionTable`, and `CargoTable`.

---

## Summary

- **Agreements**: Core optimization hierarchy (skip unnecessary work -> index linear scans -> remove copies -> profile/allocator -> parallelism); verification gates (per-turn digest, accounting invariants, shadow tests); primary hotspots (`queue_facility_hires`, `wholesale_bids`, `checkpoint_capture`, `carriage_sides`); deferring parallelism approval until single-thread waste is removed.
- **Disagreements**: "~5.8x ceiling / unknown 31 s" is false (`outside_timers` = 0.012 s; omitted 34.4 s is already in CSV); report mixed 3 runs (198.3 s baseline / `task2` / `task2b`), omitted 4 close turns (17.4 s), and included `init` turns in the 10.6 s remote-sale destination scan (actual play52: 8.94 s); LTO/`codegen-units=1`, `RoadDistances`, and period-only journal serialization are already present; `facility_remote_sale` is a low-risk Stage 1 win (~14.5 s), not high-risk Stage 3a; single-thread exact potential is ~4.3x–7.2x rather than 2–3.5x.
- **Additional Waste Found**: `CargoTable::find` in `stage`/`unstage` (~11.1 s); `bank/auctions` `MarketStore::has_title` world scan (4.57 s, growing); `markets.rs:185` per-cell `GroupTable` scan (3.48 s); `pricing/serve_own` `quote_shelf(i32::MAX)` (5.27 s); `tax/weekly.rs:307` per-group `retain_accruals` (3.36 s); `signing.rs:214` eager `options()` + `carriage_plan.rs:114` `has_cargo` (`collect`+sort); `merchants` unsplit 4.22 s (`lod_mode == 1` `pool_idle_groups`, weekly `CompanyCalendar::rebuild`, `utilisation::record_week` full cargo scan); duplicate `build_lines`.
- **Recommended Order**: (0) Instrument `merchants` unsplit 4.2 s & `apply_exits` non-checkpoint 7.5 s + 3x Windows baseline + `dhat-rs`/RSS (13/52/104w) -> (1) `QuoteInputs` destination cache + `direct_trip` early exit/row hoist + `CargoTable` internal index (~50–55 s target) -> (2) Ordinary-turn O(N²) fixes (`EmployerRowIndex`, `ActiveTitleIndex`, `JournalWeekCursor`, `settle_continuing` batch retain, `serve_own` limit, `lod_mode == 1` skip + `build_lines` reuse) -> (3) `RetailQueueBatch` + `markets.rs:185`, `carriage_sides`, succession checkpoint replacement -> (4) `zlib-rs` L1 + 2nd profile + Windows PGO/mimalloc -> (5) Owner approval for deterministic parallel planning & `zstd`/async archive if >18 s remains.

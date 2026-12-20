# Plan 4 B4 • annual coinage and metals

Local branch `codex/plan4b-b4`, base `d7a2f81a`. Claude review pending. No push, merge or rebase. The B3 correction on `codex/b3-melt-limit` is separate. Integrate it under B4 only through the lead. Both touch distinct functions of `economy/metal_purchases.rs`.

## Implementation and choices

- The statistics office closes after the final week's production evidence. Coinage and metals use one close, with a live reading before the first close. Only the latest close is retained. The office differences cumulative purchases, melt, sales, strikes, spending and actual mint gain. The pre-emption path records gross fine amounts once. Market purchases exclude those amounts. Physical rights and capital prices come from MiningRights before its reset.
- `FacilityListOutput` of primary mines supplies fine extraction. `ConsignedOutput` of raw metals includes works and excludes retained goods. Cross-continent shipments count at actual unloading across three freight channels. An unknown origin cannot establish a crossing. Treasure includes unsold lots, with raw crown lots already in offered bullion. The world row uses cumulative Y5. No tuning.
- Stats history writes version 24 when it has new evidence and otherwise preserves the previous layout. No change to the bank save or component hash. Lane A uses 23 for outside equity. Before the join B rejects 23. At the join handle A's tail and the B4 tail explicitly, including validation, rollback and version selection. Old saves without an annual baseline cannot reconstruct the prior year. The first close after such a load uses the cumulative history for counters.
- Web bridge only. No money card, Tauri runtime dispatch or UI. Real output in the prepared example uses first-year average quotes by continent and graded good with a fallback base price. Listings use year-end quantities. Peak open works compared to the start can miss replacements. No inference about why era-4 works are rare. Native translation review and the missing icon remain outside B4.

## Checks

- New tests against the original library failed on missing views and annual state. Formatting, workspace Clippy with all targets and features and warnings denied, web lint and typecheck passed.
- Filtered nextest with all features and -j 2, 632 tests run, 617 passed (1 slow), 15 failed, 1094 skipped. Exactly the 7 fes-data parity and 8 replay failures also seen on 3bafdd50. All 12 added tests passed including the save round trip, Y4 and Y5 rows, mint gain timing, actual consignments and the three delivery channels. The filter uses execution §1 plus B3 suites, fes-data and the new office test, excluding the ten-year policy case.
- Web tests with one worker passed 37 files and 376 tests including both new schema samples. Restored the old generated files before the web run. The same five unrelated samples drifted as in B3 (caravans, command_preview, exchange, map, market). Only coinage and metals samples are included.
- No long tests, seed measurements, full regression, cloud jobs, golden recording, benchmark or lane integration. Per user correction, the integration check waits for all lane B work. No balance conclusions.

## Prepared only

From `engine/` the three separate invocations for a later authorized run would use `cargo run -j 2 --release --example NAME -- --data ../data/fullscale --seeds 1,2,3 --years 30` with NAME set to `coinage_report`, `metals_report` or `finance_report`. Compare like data sets and settings only. Prior free-map figures cannot stand in for full-scale baselines.

## Files and join

Reconcile views.rs, views/publications.rs, stats/aggregate.rs, stats/save.rs, tests/main.rs, tests/serde_roundtrip.rs, tests/web_fixtures.rs and generated samples, web/src/sim/types.ts and the GDD data formats, decisions and changelog with lane A. Preserve parallel private bank fields. Rebuild the samples from the joined engine later.

At handoff the B3 branch points at 3bafdd50. Also coordinate 7340903e (bullion listing demand in metal_purchases.rs) and 50ac82d6 (rights in views.rs and types.ts). Neither was integrated here.

- `Docs/GDD/02_Data_Formats.md`
- `Docs/GDD/03_Decisions.md`
- `Docs/GDD/CHANGELOG.md`
- `Docs/GDD/systems/SYS_BANKING.md`
- `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`
- `engine/fes-sim/examples/coinage_report.rs`
- `engine/fes-sim/examples/metals_report.rs`
- `engine/fes-sim/src/economy/metal_purchases.rs`
- `engine/fes-sim/src/economy/treasure.rs`
- `engine/fes-sim/src/stats/aggregate.rs`
- `engine/fes-sim/src/stats/office.rs`
- `engine/fes-sim/src/stats/save.rs`
- `engine/fes-sim/src/views.rs`
- `engine/fes-sim/src/views/publications.rs`
- `engine/fes-sim/src/world/mod.rs`
- `engine/fes-sim/tests/main.rs`
- `engine/fes-sim/tests/serde_roundtrip.rs`
- `engine/fes-sim/tests/web_fixtures.rs`
- `web/src/sim/types.ts`
- `engine/fes-sim/src/stats/office/metal_year.rs`
- `engine/fes-sim/src/stats/save/metal_year.rs`
- `engine/fes-sim/src/views/coinage.rs`
- `engine/fes-sim/src/views/metals.rs`
- `engine/fes-sim/tests/coinage_views.rs`
- `engine/fes-sim/tests/metals_views.rs`
- `web/tests/fixtures/coinage.json`
- `web/tests/fixtures/metals.json`
- `.superpowers/sdd/plan4m/package-B4-report.md`

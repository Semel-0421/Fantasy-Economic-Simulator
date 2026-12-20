# Plan 4m B3 follow-up for P0

Local branch `codex/b3-melt-limit` from `d7a2f81a`. Independent of the original B3 checkout and of B4. No join, push, configuration change, or simulation measurement.

## Mint limit

- `engine/fes-sim/src/economy/metal_purchases.rs` keeps the offer price check and affordable lot cap. The largest permitted quantity now uses the same whole-batch recovery and valuation as the gap debit. The value is monotone, including ties due to integer rounding. Raw metal is unchanged.
- `engine/fes-sim/tests/metals_purchases.rs` exercises Low plate. The failing test returned 100 instead of 99 for 8,600 gap and 8,000 cash. A 100-piece melt yields 108,000 fine thousandths worth 8,640. The three (gap, cash) cases (8600,8000), (8640,8000), (8640,7920) require 99, 100 and 99 pieces respectively.
- Only the new lines were spelling-clean. Full-file typos also flags an existing identifier at lines 351 and 589.

## Checks

- Formatting passed and workspace Clippy passed with all targets, all features and warnings denied.
- Web lint and typecheck passed. Vitest with a single worker passed 37 files and 376 tests, including hex and hex_gpu. No web change. This demonstrates one passing run, not a guarantee under load.
- Filtered workspace nextest with all features and -j 2, 621 tests run, 606 passed (2 slow), 15 failed, 1094 skipped. Only the 7 known fes-data parity and 8 replay failures. The new regression passed in 1.845 s and coins_are_conserved_and_saved passed in 213.499 s. The filter adds the B3 suites to Plan 4 execution §1 and excludes the ten-year policy case.
- Skipped the 10-year policy case, long suite, benchmarks, measurements, re-recording, release and remote gates. No changes to the works or tuning.

## Independent review requested

Read the diff from `d7a2f81a` on this branch. Check the cap, payment and recovery rounding together. Reassess both P0 blockers using the results above. The B3 owner and lead retain the original branch and integration decisions.
The sample writer regenerated tracked web JSON. Five had content drift (caravans, command_preview, exchange, map, market). Restored the pre-run samples in this isolated checkout. The cause of the drift was not determined.

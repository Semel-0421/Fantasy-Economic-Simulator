# Task 24 · Free starts and workshop methods

Builder Codex. Local branch `codex/v44-engine-client`, based on `f8287f34`. The implementation and this report share a commit. Locate it with `git log -1 --format=%h -- Tools/v44/native/src/era_tests.rs`. This is the part of task 24 supported by the current engine. Research, newspapers and statistics remain open.

## What changed

- The title asks the native session for `freeEras` and sends only the selected `startEra` when starting a free game. The session accepts a single integer in 1..=FREE_LAST, or the legacy empty object for 1. A failed start leaves the current game and version intact. Free saves reopen with their original definitions. The two map sizes still have separate manual slots. Scenario replay keeps its old view shape.
- The company desk shows the running method on owned workshops. Locally it compares the two estimates at current prices, the royalty rate, the cost including machines, and any typed refusal. `ChangeMethod` and `RepurposeFacility` use the engine's queued preview for the actual debit. Confirmation queues one command and advances a week. The ledger keeps the chosen method and quoted cost.
- In free play the policy and licence lists and remembered quotes omit unknown goods. Change-of-use choices use the engine's founding access rule. Goods and types in both free data sets have Korean names. Tile works show the earliest possible completion week and noble-house holders. Tiled roads no longer promise a fixed duration in free play.

## Opening budget

The user asked to check the maximum and allow starts through era 4 if safe. Define the per-continent budget as `initial_coin_supply`. The opening guard requires opening coins including bank reservations plus valued market stock to fit in that budget. Check that the sum of coins held on each continent equals `CurrencyState.coin_supply[c]` and that opening issuance does not exceed the budget. A budget change also changes bank allocations. Issuance can be below budget.

`COIN_LIMIT` is 2^50 silver per continent. Parsing 1,125,899,906,842,624 succeeded. Parsing that value plus one or -1 failed. The guard stays in place. The table lists provisional opening budgets. Long-run economic balance remains untested.

| Map and start | Old budget | First rejected continent at seed 42, coins + stock | Lower step rejected in seeds 1–3 | Selected budget |
| --- | ---: | ---: | ---: | ---: |
| Free 4 | 500,000,000 | 511,507,693 + 107,140,071 | 675,000,000 | 700,000,000 |
| Fullscale 3 | 5,000,000,000 | 3,786,507,590 + 1,304,908,211 | 5,000,000,000 | 5,250,000,000 |
| Fullscale 4 | 5,000,000,000 | 4,721,759,163 + 1,695,206,211 | 6,500,000,000 | 6,750,000,000 |

A local diagnostic loaded the shipped definitions, added a read-only observer after agents registered and stopped before prehistory. It reproduced the original seed 42 failures from task 12 and checked the equations above for seeds 1, 2, 3 and 42 with the selected amounts. The first passing steps in increments of 5% of each original budget were used for this build. Native save tests separately exercise the complete prehistory with the actual menu seed 1.

Per-map settings in `config.csv` override the supply only for the selected starting era. Changing raw `eras.csv` would change the file hash of unrelated worlds. Each table is read once, and save lookup considers the effective budget for each possible start. Only the three affected starts change identity. Experimental saves built outside the old menu for those starts may fail to open. No migration or fallback to a different era was added.

## Checks and evidence

Checks were run against the local changes on the base above. The pre-existing shared checkout was left in place. Only `MEMORY.md` is expected outside the commit in the isolated worktree. The local evidence folder is `v44-engine-check-20261229` next to the worktree. User saves were not used.

### Engine data

- The opening-supply regression failed first. A second regression counted four reads of the definitions while identifying a late save, then one with the shared pass.
- `cargo test --locked --offline -p fes-data --test config --test facility_eras` passed 26 config and 15 era tests. They cover all ten spans, inactive overrides, malformed and out-of-range values and one read per definition during save lookup. Data fmt and Clippy passed.

### Native client · `Tools/v44/native/`

- Initial command, session and browser tests failed on missing operations, rejected valid inputs and missing controls. The final command fixtures track 40 records and 53 routes. All goods and facilities across both free maps passed the Korean-name check.
- `node isolation.cjs`, `node build.cjs` and `npm.cmd test` passed (368 asset keys and 13 test scripts). After moving a helper to avoid a farm-branch conflict, the desktop build and `node desk.test.cjs` passed again.
- `cargo test --locked --offline --release -- session::era_tests:: --test-threads=1` passed 7, with the large join run separately. The release test binary with `--ignored --exact session::era_tests::large_free_games_reopen_in_every_offered_era --test-threads=1` passed 1. All eight free starts loaded into new sessions with matching views, saved eras and coin totals for each continent. The last holdings-only cleanup moved the group lookup, removed a clone and aligned the flag name with the farm branch. The large join predates that cleanup.
- `cargo test --locked --offline --release -- --test-threads=1 --skip campaigns:: --skip story:: --skip session::era_tests::` passed 51, with the fixture bridge ignored until invoked by the live checks. That includes bad selections, restore, trading, travel and business. Full scenario and campaign runs remain separate.
- `cargo build --locked --offline` with debug info disabled for the two local packages succeeded. `node smoke.cjs <debug-exe> eras` passed on Windows WebView2. The keyboard selected 4, the process saved and closed, a fresh process selected 2 and loaded the unchanged era 4 game. The local launcher opened the expected window and used its own save lock and WebView2 directory. It closed normally.
- In an isolated Chromium session against the release test bridge, a staged workshop changed from method 2 to 1 for 400,000 silver. Escape restored focus and did not commit. Double confirmation submitted one action, reached week 29 and survived reload with the wait visible. A second setup converted the workshop to a mill. The engine reported a shortage of 5 of the 26 mill gears needed. The preview stayed disabled and a direct request was refused without mutation. No mocked replies were used for these captures.
- Screens in `review/index.ko.html` include `title-era4.png`, `02-method.png`, `03-locked.png`, `04-preview.png`, `08-resting.png` and `09-shortage.png`. The first is the embedded Windows page. The workshop captures use the built page and the real Rust session with position, ownership and funds staged only in the test profile.
- `V44_LIVE_PROFILE=release node commands-live.cjs methods repurpose --report <evidence>/review/methods.json` executed both commands, 0 failed. It checked preview cancellation, duplicate confirmation and the journal. A port conversion bought the mill gears and cost 417,160 silver including the 400,000 building charge. The older price calculation returned only the building charge. After adding the port case, the release test filter `repurpose` passed 2, including the existing round trip.
- `cargo fmt --check` and `cargo clippy --locked --offline --all-targets --no-deps -- -D warnings` passed in the native project with `--config profile.dev.package.fes-sim.debug=0 --config profile.dev.package.fes-v44-shell.debug=0` on Clippy and the app build. There are three pre-existing dependency warnings in fes-sim for unused functions `sale_unit_price`, `finish` and `at`. No benchmark, golden comparison, release gate or installer run was requested.
- The spelling check on edited files flagged existing names and data identifiers only. No added line had those hits. `git diff --check` passed.

## Join notes

- File-level merge previews with `codex/v44-m3-design` at `735cd521` and `codex/v44-opening` at `70a8b28e` were clean. With `codex/v44-farm-display` at `f2d70f99` the remaining overlap is the end of the facilities loop in `src/holdings.rs`. Keep the farm branch's `if show_details { crate::crops::attach(ctx, &mut facilities); }` immediately after the loop, followed by this branch's nation lookup and `may_found` filter. A local combined-file preview was checked with rustfmt. No other worktree was edited or merged.
- The later P6 changes in `origin/rust-port` touch trip insurance outside this patch. Package integration, scenario playthroughs and long-run balancing are still outstanding. This report does not attest to those heads.
- Remaining task 24 depends on research views and commands, patent terms, news events and published statistics. Only currently exposed method and royalty data are displayed. No placeholder simulation or research results were added.

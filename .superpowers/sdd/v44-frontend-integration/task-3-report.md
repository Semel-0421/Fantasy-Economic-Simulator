# PR 144 on the K3 and era D engine

Codex (GPT-6, detailed integration review) updated `codex/v44-frontend-integration` at `bf5162e3` with `rust-port` at `7d73a48b`. The owner asked for a final review against the latest engine and authorized a merge if clear. This report covers the tested code tree `8131af4cd819f976eaad1a279c82d6bbf3c6e8e3`. Only this report is added afterwards. The branch update, independent verdicts, GitHub checks and final merge status are tracked separately.

## Scope

- The existing four-way integration and review follow-up retain client `413f4250`, design `735cd521`, farm `f2d70f99` and opening `70a8b28e`. The target brought in 70 commits after `a2e21d25`. The earlier K3 preview against `7210420f` was superseded by the current target.
- Seven files changed on both sides. The only textual conflict was the request heading and client label in `Tools/v44/native/journey.js`. Keep the item artwork, minimum grade and all three client kinds, with a fallback for unknown codes. The trip adapter includes the engine's maker payments. Both map files retain the new settings from the target and the era-specific supply options from the PR. No change to the supply ceiling.
- The other manual changes are in the native client. `src/holdings.rs` maps the two engine reasons for a blocked production method separately. `company.js` and `english.js` tell the player whether local research is unfinished or another company holds the patent. `insights.js` and the English dictionary name four research events and six currency events that previously exposed internal names. No new simulation decision, research command or balance adjustment.
- The same 979 PR paths remain before this report. Comparing each path's old and new mode and blob pair, 964 pairs match the original PR exactly. The other 15 are the seven shared files and eight additional native files. All 876 asset changes match task 1. No changes relative to the target in the simulation crate, web client, campaign routes, authored scenario data or workflows.

## Regression checks

The initial board test caught the incorrect settlement label for a site. The new Korean and English checks cover item art, known kinds and the unknown fallback. The method tests reproduced the missing patent message. Long wording then overflowed a staffed farm at 1280 × 720. Shorter labels fit with both crop grades, including in English. The article tests caught missing labels independently. The final language check verified the exact names of all 19 article kinds and all 109 distinct translation cases. A preliminary check mistakenly flagged two valid English titles identical to the enum names. Source spelling checks found only the existing game term used by the desk fixture and its pasture artwork.

In `engine/`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --doc --all-features` and `cargo nextest run --workspace --all-features` passed. The default profile ran 4,535 tests with 96 skipped. All 23 site order tests passed. In `web/`, lint was reused from the identical web subtree. Type checking and `npm test -- --maxWorkers=2 --minWorkers=1` passed with the new data, 377 tests in 37 files.

In `Tools/v44/native/`, `node isolation.cjs`, `cargo fmt --check` and `node build.cjs` passed. The build includes 2,821 files with the local 45-second game film. All 20 JavaScript test scripts passed, reusing the eight unaffected results from K3 and checking the affected paths on the new client. One opening run measured 562 ms against the 590 ms display threshold. A separate observation measured 615 ms from insertion to removal and the unchanged test passed again. The initial short reading remains unexplained. No timing threshold was lowered.

## Desktop and saves

Built the release test executables with `cargo test --release --locked --no-run` from the unmodified target and the integration in separate source directories. The ignored bridge served the built page in Chromium. Its save directories were disposable.

- Each of H (`a0a66e95`), K3 (`7210420f`) and D (`7d73a48b`) could reload its own regular free and Chapter 1 samples. Both D and the candidate reopened D's samples. The week, location, balance, goods, ledger, chapter objectives and statement matched. Both refused H and K3 samples with the running game, version, session and file bytes intact. The first comparison expected identical error text. The branch already distinguished a replay mismatch from a damaged record at `4e19762b`. The follow-up asserted both exact messages and the same error codes separately. No automatic migration is implied.
- At week 27 the live board had 43 facility and 43 town requests. At 1280 × 720 in Korean and 1920 × 1080 in English, the item art decoded, terms fit, preview and cancellation returned focus and no order was sent. No site appeared in the additional sample of regular free starts in eras 2 to 4, weeks 27 to 35. For the site display check, only the client kind of the selected row was changed in the outgoing response. The initial probe changed the first unsorted row, which was not the selected item. The corrected check used the selected request ID in both languages.
- A funded trial bought a produce farm for 802,829 silver and advanced from week 28 to 29. A real save and reload preserved the two crop rows and quoted 150,000 silver for switching from method 2 to 1. Cancelling preserved the state. Separate display fixtures supplied the patent refusal and four newspaper items. No claim about their natural occurrence or frequency.
- The insured departure cost matched the preview and the ledger at 456 silver including 235 silver of insurance. Of 27 priority triples, six passed preview. Both preview and departure rejected the other 21 with the version and view unchanged.

## Chapters

The compiled native suite ran with one test thread and ignored tests enabled. 68 checks passed, including all eight free starts and reloads, the five-continent world, production changes and Chapters 1 and 2. The two filtered entries were the bridge server used above and `campaigns::foreign_trade`, run separately on both builds.

The Chapter 3 route still fails its net-profit assertion at `src/campaigns.rs:167` on both builds. Each sold 7 of 9 units in 30 weeks. Revenue was 1,612,886 silver and expenses were 2,442,156 silver. The net change was −829,270 silver, also equal to 2,170,730 closing coins plus zero holdings less 3,000,000 opening coins. Both `sold_abroad` and `profit` were false. A direct comparison matched all 11 lines for the shelf, purchase, seven sales, statement and goals. The two test failures remain recorded as failures. They reproduce on the unmodified engine and are outside the mandatory engine and web checks. The older five-sale figures belong to earlier engine builds. No test, objective, price or scenario was relaxed.

## Windows

Native `cargo clippy --locked --no-deps -- -D warnings` and `cargo build --locked` passed. The local debug build disabled debug information for two packages. The engine dependency alone emitted the same unused items (`sale_unit_price` and `at`) on the stock and candidate builds. No warnings were allowed in the engine gate.

All six `node smoke.cjs <exe> <mode>` checks passed on a copy of the debug executable. Opening, eras, contract, route, trade and installed modes covered playback and failure handling, a saved era 4 game with era 2 selected for new games, overdue contract settlement, resumed travel, a refund from 49,900 back to 50,000 silver and offline market access. Installed mode exercised the copied binary. No installer was produced.

A separate first launch from a Korean path with spaces showed the supplied English artwork at 43.9 seconds, reached the end event and displayed exactly one outlined English wordmark on the Korean menu. The embedded farm CSS matched the verified source. An initial wrapper expected the launcher to exit within eight seconds although it had already opened the isolated app. The successful check watched the fresh app immediately and checked exit after closing the window. The trial launcher keeps both saves and browser storage separate.

## Limits

No release, benchmark, long-profile run, suspended golden replay, user save conversion or balance certification. Later free-start supplies remain provisional. Preserve historical save folders and keep the Chapter 3 failure visible in subsequent engine work.

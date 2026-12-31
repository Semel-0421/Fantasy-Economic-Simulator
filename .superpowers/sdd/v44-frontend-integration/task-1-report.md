# V44 desktop integration

Codex (GPT-6) integrated four desktop branches for a pull request. This report records the checked source and runtime evidence. Push approval, gate results and CI belong to the separate gate record.

## Inputs and ownership

This integration uses `rust-port` at `a2e21d25` as its first parent. The additional parents retain the work from `codex/v44-engine-client` at `413f4250` (includes `5d12feea`), `codex/v44-m3-design` at `735cd521`, `codex/v44-farm-display` at `f2d70f99` and `codex/v44-opening` at `70a8b28e`. The individual work branches and the two earlier review PRs stay independent.

Each branch merged cleanly in isolation against the initial base `84d53d11`. Pairwise and combined merge-tree checks exposed seven distinct conflicted paths. The resolution keeps the following behavior.

- `Tools/v44/native/desk.css`, `desk.js` and `desk.test.cjs` keep the new art, title and four-era selector, an editable quantity without truncating oversized pastes, the engine's limit, a single receipt action and room for the workshop controls and crop table together.
- `Tools/v44/native/src/holdings.rs` preserves the workshop methods and attaches farm rows only on the detailed path. Chapter responses retain their separate enrichment after snapshot capture.
- `Tools/v44/native/export.cjs` and `test.cjs` include the opening inputs and cover the menu with and without the local movie. The menu always uses the original outlined English wordmark. Both localized film endings use the matching supplied transparent original. The translation map contains a single entry for invalid order quantities.
- `reports/tests/2026-12-26-v44-m3-fit.md` keeps both the farm notes and the opening follow-ups.

Before applying upstream changes, the resolved source tree matched the earlier tested composition except for the two retained reports. The first candidate preserved the latest travel and delivery APIs. Guild F arrived during verification. A second merge-tree check brought it in cleanly, retaining its merchant settings and all five added CSV lines. The client, opening and web trees were identical across those bases. The contribution still had 977 paths before adding this report.

## Economics

The existing opening guard and the 2⁵⁰ silver ceiling per continent remain in force. The three provisional opening budgets per continent are 700,000,000 in regular era 4 and 5,250,000,000 / 6,750,000,000 in large eras 3 / 4. The round-trip checks require the selected era, the restored view and the equality of coins accounted for and coins issued on each continent. They establish initialization and accounting for the tested starts. Long-run balance needs separate evaluation.

## A failure found only after joining

A staffed produce farm exposed a layout defect that the isolated desk fixture missed. With two crop grades present, the facility column shrank the table to 64 logical pixels. The second grade and part of the preview fell outside the visible area. The taller English heading could hide both grades even in the management view. The original click probe scrolled the button into view and did not establish visibility.

The farm follow-up adjusts the crop layout in `desk.css`, including the counter when the player is comparing methods, and adds coverage in `desk.test.cjs`. A fixture with an actual settlement door failed on the original CSS. A first test arrangement also sent counter labels through the dictionary-only check. Those labels are selected directly in each language. The final test keeps the original translation checks, tests the populated farm separately and restores the fixture.

In a real Rust session with test funds, a produce farm cost 802,645 silver in week 28. The week 29 save reopened with grade-specific quantities (growing, received, fixed) of (0, 180, 2163) and (402, 275, 3311). At 1280 × 720 the management view, method quote and research lock fit in Korean and English. All six cases had no panel or crop list overflow. Hit testing covered the cells and preview. A conversation returned focus to the counter without losing the selected action. Larger inventories can still scroll.

## Functional evidence

- The local movie build included 1,244 asset keys. The supplied 45-second game movie stayed outside source control. SHA-256 of the input was `663818D70E63B4B31B35C58F88352110DAD117989E0F50E9570B4C3E0ACC8421`. A separate source-only export built without a movie. The menu used the same outlined title for both languages in both builds at 1280 × 720, 1280 × 800, 1366 × 768, 1600 × 900 and 1920 × 1080. The size at the 1600 × 900 layout was 760 × 302, with a 38-pixel gap to the menu. The alternate layouts used test slot information.
- The desktop UI in Chromium used the actual Rust test bridge in disposable profiles. At an era 4 start, a quantity shortcut filled 75 without placing an order. A single purchase and same-week cancellation moved cash from 50,000 to 49,900 silver and back. Distinct receipts remained individually selectable. An insured departure carried the quoted 778-silver premium into a total departure charge of 999. The harvest calendar matched all four 52-week strips and the week markers in both languages. Escape restored focus. Fourteen guild choices became available after expanding the list.
- A separate test setup provided an owned butchery with funds. Preview and Escape left the state alone, the locked choice showed a reason, and the confirmed change from method 2 to 1 used the quoted 400,000 silver and advanced week 28 to 29. Reload kept the new method and the waiting period. These are focused fixtures, not starting assets.
- Initial web fixture errors traced to LFS pointer files and one desktop source input was a font pointer. The checks used the matching LFS originals. Media verification read 2,761 objects, including all 876 changed originals. The largest changed original was 3,291,858 bytes. This change excludes the movie, generated output, test saves and installer.

## Checks and recovery

- On the integration tree based on `a2e21d25`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --doc --all-features` and `cargo nextest run --workspace --all-features` under `engine` passed. The default nextest profile ran 4,324 tests with 96 skipped. The previous base's compile was superseded before test discovery. No long profile, performance runs or suspended fixture comparisons.
- In `web`, `npm run lint`, `npm run typecheck` and `npm test` passed (377 tests). The lint inputs were unchanged when the first parent advanced. Type checking and tests used the current inputs.
- Under `Tools/v44/native`, `node isolation.cjs`, `node build.cjs`, `cargo fmt --check` and `cargo clippy --locked --no-deps -- -D warnings` passed. The dependency-only build printed three existing dead-code warnings. The standalone export used the same locked Node dependencies. Under concurrent disk load the first movie rebuild timed out invoking FFmpeg. Retrying the unchanged export and checking its isolated dependency graph passed. The game's timeouts are unchanged.
- The desktop UI suite passed before the farm follow-up. On the final CSS, the first 16 scripts passed before a transient loading-screen check failed. The test's fake reply used to arrive on a timer during the UI reads. After that was fixed, a mouse check could click an already visible row while a second page was taking its own measurements. `opening.test.cjs` now releases the slow reply after inspection and uses its existing suspended decode for the hidden-row cases. The real transition, its minimum visible duration, the visible-row checks and reduced-motion checks remain in place.
- The final four desktop scripts passed individually (`node opening.test.cjs`, `node film.test.cjs`, `node moments.test.cjs` and `node test.cjs`). Together with the preceding 16 this covers the 20 scripts on the final inputs. Only the opening test itself changed after that first group.
- `cargo test --release --locked --no-run` built the native tests. The first direct launch did not produce a test summary. The recorded runs used the compiled executable through a child process checking both the exit code and the Rust result line. `cargo build --locked` with local dev debug symbols disabled for the shell and simulator built the Windows application. Its embedded page used the corrected crop styles. At 43.86 seconds the Korean opening displayed the English original and the natural transition left a single outlined wordmark with translated controls.

One cold Windows capture showed two of the three chapter pictures. The test counted buttons while the third CSS background was still loading. A separate offline launch decoded all three originals at 1600 × 900. The old check also took a picture with a deliberately broken third image. `smoke.cjs` now waits for all three backgrounds to decode and checks that they are distinct. The affected steps captured all three and rejected the broken image in both languages. This change is confined to the screenshot check.

The Chromium desk against the Rust test bridge also completed Chapter 2. A holding of 20 shares paid 20,000 silver at the authored dividend. A 20-share sell request filled 14 (3 to the group and 11 to households) for 372,778 silver. The six unfilled shares remained held. At week 35 the saved cash and the restored cash were 1,077,758 silver. Buying 1,077,700 in bonds left 58. The chapter closed after 22 weeks with 317,248 silver net profit and both objectives met.

## Compatibility and scope

The December 29 trial used earlier engine settings and chapter behavior. Its disposable regular era 1 save and Chapter 1 save opened in that build. The integrated shell rejected the former for incompatible data and the latter for a replay mismatch. Neither load attempt changed either file. Do not silently migrate or override the validation. Use separate trial profiles. No real player slots were used.

The first parent rejected both of those same older trial files too. For a separate upgrade test, its own free game and Chapter 1 saves passed in the unmodified first parent and then in this branch. The first free game reopened in era 1. Both load operations preserved the bytes. This gives two exercised upgrade paths from this specific parent. Additional changes to active data on the target branch may change save compatibility.

### How to interpret the one failing campaign

The scenario test `campaigns::foreign_trade` is an existing issue recorded in `.superpowers/sdd/2026-12-27-era-change/task-12-report.md` and `.superpowers/sdd/2026-12-27-regional-guilds/package-d-report.md`. The production simulation tree under `engine/fes-sim`, the three authored chapters and `Tools/v44/native/src/campaigns.rs` are unchanged from the first parent. No change to the W3 dividend rule, licence prices, authored profit targets or assertions was made.

The default engine profile and the separate native campaign suite have different coverage. The default profile does not play the complete Chapter 3 route. In the native suite, 57 regular tests, 10 of the other 11 tests and the explicitly enabled five-continent round trip passed. The remaining ignored entry is a test server used separately by the browser probes. The single campaign failure remains visible. Of the four campaign tests, the first venture, investments and delivery expiry passed.

I built the first parent `a2e21d25` independently, without any of the four client tips, and ran its unchanged `campaigns::foreign_trade` with output capture disabled. Both runs sold 5/5 mid-grade units, earned 942,525 silver and spent 2,304,657 (1,922,010 for licences, 285,070 for the purchase, 76,938 for protection and 20,639 for travel). Final cash was 1,637,868 from 3,000,000, a net loss of 1,362,132 silver. Both objectives were false after 30 chapter weeks. Nine lines matched, including the purchases, settlement, each sale and the failing first-profit assertion in `src/campaigns.rs:167`. This is the tested route, not a claim about every player strategy.

The Chromium Chapter 3 run used the release test bridge with a disposable profile. A cold page navigation reached the harness timeout on the first attempt. With a longer navigation allowance and passive command logging, it resumed the trip at world week 61 and sold a unit in each of weeks 71, 72, 73, 75 and 77. The last closing statement was at world week 87 (30 chapter weeks). The assertion at `world-live.cjs:597` failed because of the same two goals. Each sale statement and the final numbers matched both Rust runs. The route, refusal at chapter end, final objectives and save rules were left intact.

```text
src/campaigns.rs:167:13
assertion `left == right` failed: {"done":false,"done_week":-1,"id":"sold_abroad","text":"Earn your first gold of net profit."}
  left: Bool(false)
 right: true
world-live.cjs:597
assert(end.goals.length && end.goals.every(([,done])=>done))
```

## Windows application

The Windows debug application passed all eleven `node smoke.cjs <exe> <mode>` checks in separate profiles. The modes were `opening`, `eras`, `trade`, `route`, `contract`, `company`, `services`, `overview`, `chapter`, `safety` and `installed`. The services run needed a retry after a WebView2 connection timeout. The same executable and test then passed. It covered 30 actions across seven service groups, a consignment and its restored ledger. The overview covered consultation, settings and ten reports. Chapter 2 restored after one week. Another instance could not write to the same profile, cancelling an overwrite kept the original file, and a forced exit recovered the last committed state.

The `installed` mode here checked offline startup and a visit to the local market on the copied debug executable. No installer was produced. The final chapter artwork check also passed on this executable in an offline WebView after the screenshot change. It exercised just the changed selection steps so the longer story run was reused.

## Target branch moving during the checks

The original integration uses `a2e21d25` as its first parent. The dividend repair and guild G subsequently reached `rust-port` at `46bd58c9`. A dry merge preserved the new maker payment in `journey.rs` and all nine added lines in each map configuration. The client still supplied its choice of route order, observed price filter and era-specific budgets.

A separate verification archive initially omitted the command guide required by `era_tests.rs`. The guide was present in the source and the regular export. The follow-up extracted it from the dry merge. Its normalized Git blob and its Windows checkout bytes matched. The native tests were compiled against that merge as an additional check.

The integration commit does not import those unrelated target commits. See the gate record and PR for subsequent checks against a moving base. The local executable and all figures above refer to the integration branch based on `a2e21d25`.

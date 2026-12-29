# V44 native desktop · Phases 4–9

[Claude Code cloud handoff](CLOUD.md)

## Plan 4 trial

The com.fes.v44.plan4 app keeps free, large and story slots and its lock under plan4-v1 in app-local data. Continue legacy games in the old app. Do not copy old slots into this profile. Species and preferences are separate. FES_V44_TEST_DIR overrides the parent directory in debug builds only.

[한국어](README.ko.md) · [M2 UI routes for 52 commands](command-links.ko.tsv) · [Historical evidence for 39 commands](commands.csv)

Isolated M2 480d61a4 and V44 b8052246 integration. The last column of commands.csv gives free-mode timing. Earlier columns are historical. Purchase cancellation and waiting on the road are separate commands.

## Windows

Use MSVC Rust, rustfmt, Clippy, WebView2, Edge, Node 22+ and LFS originals. From Tools/v44/native run:

~~~powershell
npm ci --no-audit --no-fund
npm run verify
.\target\debug\fes-v44-shell.exe
~~~

Optional source copy: run node export.cjs D:/FES-work/unused-folder and build from Tools/v44/native inside it. Keep engine/, data/free/, data/fullscale/ and data/scenarios/ at the exported root. The EXE embeds the UI and free and scenario data. Debug smoke tests use their own slot and fresh WebView2 profiles. Never use a player profile for tests.

## Scope

The small free map has 28 settlements and 54 directed links. The bundled M2 hex generator fits terrain to engine node hierarchies in both free modes and all chapters. Free games use free-1 and chapters use scenario-N. Only engine links determine travel. Zoom out for the whole world, drag or use Tab. A labelled diagram remains available if generation fails. Selecting a destination displays base travel times without moving. Select the current site to see local exchange listings and enter the market.

Free-mode purchases, sales, consignments, withdrawals and cargo transfers settle immediately without advancing the week. Open a ledger receipt for fills, fees, tax, net amount and status. Only a whole open purchase from the current week can be cancelled. Scenario trades still settle weekly.

Protocol 3 uses a per-connection UUID, increasing request IDs and state versions. The last mutation receipt is available for reconciliation within the session. Ambiguous results never trigger automatic resubmission. M3 writes free-p4-v2.slot, large-p4-v2.slot and story-p4-v2.slot under the app local data directory. Free slots include the engine bytes, data hash, week and ledger. Story slots store a replay log. The shell verifies checksums and replaces each file atomically. It reports M2 slots as older saves and leaves those files in place.

## Travel and delivery contracts

The route book quotes the next leg in weeks, fees, ship fare, guards and insurance. A toll buys a non-refundable pass at departure. In free play, an empty cart may wait on the road once per week. Waiting delays arrival by a week.

Open the request board, choose a quantity, then check the bond and deadline. Acceptance advances the week. The engine attempts delivery during weekly processing when the player is at the posting site with the full quantity before expiry. Only one active lot is supported, with no discretionary cancellation. Overdue contracts can remain visible until the next sweep. The ledger reports closure without guessing an individual outcome from public events.

Manual slots also retain travel and contract history. The node smoke.cjs check uses separate profiles and restarts for trading, travel and contracts, isolated from player saves.

## Starting era and production methods in free play

Choose a starting era from 1 to 4 before starting either free world. Era 1 is the default. Continue uses the saved era and scenarios stay in Era 1. The engine reads the opening supply for the selected era from the world's configuration. Later changes of method do not issue money.

With Change method, the route list now has 53 entries and the command log has 40. The native invalid-selection test covers 47 commands. It excludes road waiting, purchase cancellation and nine bank-specific commands.

## Company, facilities and warehouses

In free play, select an owned workshop at your current location and choose **Change method**. Compare the two annual profit estimates at current prices, the royalty and the one-time cost including machines. A blocked choice explains the wait or shortage. Preview shows the resulting local balance. Escape cancels and confirmation advances one week. Run `node commands-live.cjs methods` with the test bridge to check this using a staged workshop.

Open the company desk while stationary. Choose a focus and contribution to found a company at the current node. Personal cash, company cash and facility balances are separate. Local asking prices are candidates subject to engine validation. Select an owned facility to change control or request posting. At the site, transfer operating funds, expand, change an eligible facility's use or move cargo. A lost warehouse with an active claim permits withdrawal only.

Review and cancel with Escape or confirm to advance one week. The preview excludes unrelated weekly settlements. The journal records both requested and moved quantities from the cargo event. Manual saves retain the company, holdings, inventory and journal. The company smoke check uses a separate temporary profile. The warehouse test supplies capital only in the test world because the initial 500 coins cannot buy an opening offer.

## Services and finance

Open 업무·금융 to browse consignments, guild services, banking, land and ships, licences, policy, auctions, disclosures, bonds, stocks and short positions. Select a category, command and local target. Targets are paged in groups of five. The accounts page separates currencies, deposits, loans, bills, securities, licences and consigned inventory. Options depend on the location, assets and current engine rules.

The session resolves a selection against its own versioned list. The preview validates the command without advancing time. Confirmation advances one week and checks the command event before replacing the live snapshot. A displayed price is indicative. Current trading and settlement timing still follows the existing engine. The ledger shows submitted terms, available event details and cash after weekly processing. A submitted bid or lobbying payment does not guarantee the outcome.

The M2 source audit covers 52 commands. The service catalog has 28 actions in free play and 27 in scenarios. This is a coverage count, not a claim that all economic prerequisites were reached in normal play. Run node smoke.cjs target/debug/fes-v44-shell.exe services to check the 28 free-play controls and restart after consignment. The Rust bank fixture sets location and funds only inside a test.

## Phase 5 scenarios

Choose one of three chapters. Objectives show contracts, dialogue, time and accounts. World weeks and chapter weeks differ. Initializing the large world can take minutes in debug builds.

Save one chapter manually in story-p4-v1.slot, separate from free play. Resume rebuilds the world and replays successful commands. A checksum mismatch on the resulting view blocks loading. Compatibility across versions is unverified.

## Phase 6 reports

F2 opens weekly, monthly and annual ledgers, local trades, regional comparisons, economic indicators, filings, press, chronicle and caravans. Months use a 4–4–5 split per quarter. Local trades show fills. Regional comparisons distinguish live and last observed quotes. Filings and employment depend on published data.

## Phase 7 navigation and preferences

Search large maps by place or code in pages of five. F1 opens contextual advice. F10 controls window size, full screen, motion and volume. Escape closes the dialog. The ten V44 R3 popup portraits use provisional tips. Synthesized music and effects are placeholders. Settings → Language switches every screen and every person to English after a restart, or at once on the title screen.

## Pre-integration checks and offline Windows installation

Run npm test for the adapter, ledger, desktop and offline page. The desktop test covers Korean composition events, route selection and return focus. Run cargo test --locked campaigns:: -- --test-threads=1 for the full-scale scenarios. These tests queue the shipped weekly commands directly. They do not establish that the current desktop can issue multiple actions in the same week.

New scenario saves carry an outer checksum checked before replay. Free saves use FES-P4/free/1 and scenarios use FES-P4/story/1. Loading an older save, including a headerless scenario, leaves it on disk and reports old_save. Free slots retain their separate format. A failed load leaves the active session intact.

Build on Windows x64 with the .NET Framework compiler and WebView2 installed.

~~~powershell
node build.cjs
cargo build --release --locked
./package.ps1
node smoke.cjs target/release/fes-v44-shell.exe installed
~~~

Use target/package/FES-V44-Plan4-Setup.exe to install under the current user's local Programs folder. Confirm the prompt and launch the EXE in the opened folder. Run the same installer again to remove that build. Saves and settings remain. The installer is unsigned and does not download WebView2. The /verify switch checks install, repeat install and removal in a fresh temporary directory. The installed smoke mode never saves. Other smoke modes require a debug executable and isolated test slots.

## Pre-integration follow-up

F3 opens five illustrated guide pages. Unavailable services show prerequisites. Disclosure adjustments stay disabled under the default free-mode rules. Short orders report the outstanding position before and after processing. A second process using the same profile exits. Reopen the last manual save after an interrupted session.

The `native_status` column in `commands.csv` records earlier checks. The current `commands-live.cjs` checks cover preview cancellation, double clicks and refusals for invalid inputs. Closing a preview must leave the command unsubmitted. Delivery tests stage the request and cargo. The disclosure fixture enables the rule and supplies eligible financing.

Set V44_REPORT_FIXTURE to target/mature.json and run cargo test --locked branch_and_asset, then node desk.test.cjs in this directory. The UI test exercises the public reports of a funded player company after the short-licence waiting period. The optional upgrade mode of smoke.cjs requires the C4 debug binary at target/baseline-24f0a4fe/fes-v44-shell.exe.

## Local encounters and portraits

In a free game or any of the three fullscale chapters, enter the current settlement and select Local people. Settings → Character appearance switches between human, elf and furry portraits for introductions, advice and the guide. The preference is local to the device and does not affect a save or advance time.

Fullscale uses the world week for rotations. A blank stop means transit. Candidates offer interviews only. Regional records explain access conditions without granting an audience or opening a transaction. Ten village introductions use a first greeting in scenario replay. A return line requires leaving and revisiting the village. Earlier saves have no greeting until one is made.

With the debug build, run `node smoke.cjs target/debug/fes-v44-shell.exe species world` from this directory. The tests use temporary profiles. The fullscale test enters chapter 2, checks the three appearances, then travels to a village.

## Five-continent free play

Choose Large free mode for a new five-continent game or Large continue to load its manual save. Large free play and the chapters load the fullscale map, including the engine's tile roads and water routes.

Search for 국제은행 to locate the five exchange ports or 항구 for all 25 ports. Use Services → Banking and exchange before sailing. Buy the destination currency while you can still exchange it. A passenger pays the existing water passage charge in addition to the route fee. A usable ship at the departure port waives passage. Cargo may also require a trade licence and destination currency for tolls. Check each leg's quote. No vessel is required for the first passenger trip.

V44 map labels stay within their hexes. Hover or focus a site for its full name and jurisdiction in the bottom bar. National borders are solid and regional boundaries dashed. Sea links are dotted and selected legs are gold.

# V44 native desktop · Phases 4–9

[Claude Code cloud handoff](CLOUD.md)

## Plan 4 trial

The com.fes.v44.plan4 app keeps free, large and story slots and its lock under plan4-v1 in app-local data. Continue legacy games in the old app. Do not copy old slots into this profile. Species and preferences are separate. FES_V44_TEST_DIR overrides the parent directory in debug builds only.

[한국어](README.ko.md) · [UI routes for 68 player commands](command-links.ko.tsv) · [Timing and evidence for 50 commands](commands.csv)

The route index covers all 68 variants of `PlayerCommand`, including planned journeys, walking, discarding cargo, hoard purchases and sales. The earlier [design inventory](../../../Docs/superpowers/research/2026-12-27-v44-design-inventory.md) covered the 57 commands available at the time.

This M3 client builds on the isolated integration of M2 480d61a4 and V44 b8052246. The last column of commands.csv gives free-mode timing. Earlier columns are historical. Purchase cancellation and waiting on the road are separate commands.

## Windows

For the opening, put the approved `FES-opening-48s-R5.mp4` in `Tools/opening/out/` or set `FES_OPENING_MP4` to its local path. The R5 renderer is in `Tools/opening/promo` in the full checkout. Fetch the menu logo from Git LFS and put FFmpeg and ffprobe on PATH. The build copies the 1600×900 film with its stereo mix unchanged and takes the menu map at 40.5 seconds, before the pen, lettering and title. Supply the video separately for a source export.

R5 plays once per profile, including profiles that have seen the old 45-second film. Reduced motion skips playback. Press Escape, Enter or Space, or click to skip. English lettering and the animated logo are in the film. Korean subtitles appear below them when Korean is selected.

Without the file, the default development build warns and keeps the earlier title for source previews. An explicitly configured missing file fails the build. Run `node smoke.cjs <debug-executable> opening` to check the embedded opening in a temporary Windows profile. This check requires the film.

Use MSVC Rust, rustfmt, Clippy, WebView2, Edge, Node 22+ and LFS originals. From Tools/v44/native run:

~~~powershell
npm ci --no-audit --no-fund
npm run verify
.\target\debug\fes-v44-shell.exe
~~~

To export the sources, choose a new folder outside the repository. For example, run `node export.cjs ../../../../v44-source` from `Tools/v44/native` and build in the exported `Tools/v44/native` directory. Keep engine/, data/free/, data/fullscale/ and data/scenarios/ at the exported root. The EXE embeds the UI and free and scenario data. Debug smoke tests use their own slot and fresh WebView2 profiles. Never use a player profile for tests.

## Scope

The small free map at seed 1 had 28 settlements and 150 directed links in the design audit. Both free modes and the chapters read the engine's hex tiles, road connections and route geometry. A link without tile geometry stays in the list without a guessed line on the map. Select a destination to see base times before departure. In free play, rank cost, time and safety in Settings (F10) or on the overland quote. Changing the order refreshes the estimate and recommendation and saves your choice for next time. You can depart by any available route. The inset follows the confirmed path. Zoom out for the whole world, drag or use Tab. Select the current site to see local exchange listings and enter the market.

Free-mode purchases, sales, consignments, withdrawals and cargo transfers settle immediately. Receipts show fills, fees, tax, net amount, wallet changes by currency and purchase cost. To cancel a purchase, return to the original market before the week closes with the entire purchase still in your cart. Scenario trades settle weekly.

Protocol 3 uses a per-connection UUID, increasing request IDs and state versions. The last mutation receipt is available for reconciliation within the session. Ambiguous results never trigger automatic resubmission. M3 writes free-p4-v2.slot, large-p4-v2.slot and story-p4-v2.slot under the app local data directory. Free slots include the engine bytes, data hash, week and ledger. Story slots store a replay log. The shell verifies checksums and replaces each file atomically. It reports M2 slots as older saves and leaves those files in place.

## Travel and delivery contracts

In free play, use the map to walk to a tile. Each confirmed walk uses part of this week’s movement. You can walk again while you have time and funds, and trade at settlements along the way. End the week before starting a full journey after walking.

The route book shows the next leg’s duration, fees, passage, guards and insurance. If a free-play leg offers both land and water, compare the two quotes and choose how to depart. Tolls buy non-refundable passes at departure. On an eligible journey with an empty cart, waiting delays arrival by one week.

Choose a quantity on the request board and check the bond and deadline. Accepting advances the week. In free play, compare eligible and excluded units with your cart total. Goods bought at the posting market while it requested them cannot fill that order. Weekly processing attempts delivery at the posting site if you have the full eligible quantity by the deadline. You can hold one contract at a time and cannot cancel it. Check the weekly ledger for the recorded outcome, tax and bond settlement.

Manual slots also retain travel and contract history. The node smoke.cjs check uses separate profiles and restarts for trading, travel and contracts, isolated from player saves.

## Territory and region reports

Turn on **Territories** at the foot of the world map. Select a region to centre the map on it. Point to a settlement or focus it with the keyboard to see its assigned tiles in orange. Cities reach two tiles and villages one. The nearer eligible settlement in the same nation wins an overlap, with the lower settlement number breaking ties. Land beyond their reach remains crown waste. This overlay does not change the size of the world.

In free play, open **Region report** from the map or town. The small map shows the district and its settlements. Pick a town to see it on the route map. Welfare shows the current settlement’s last-quarter discontent, this quarter’s pressures, tax collection, temple relief, splendour and protected goods. The other pages show public building plans, work in progress, missing supplies, rights and maintenance, carriage records and bank policies.

Choose **Guilds → Requests** to see deliveries handled by one guild. Distant and member-priority requests show why they are unavailable. **Show all requests** clears the filter. Travel and walking estimates include the makers’ share when protected goods leave their region. The insurance quote names the guild when one provides cover.

**My exhibits** lists treasure on display across the world. Exhibit or reclaim goods at the current settlement. Purchases become eligible next week. Exhibiting consumes luxury goods. Return to the same place to reclaim a treasure. Compare the quantity requested with the projected quantity. Confirming advances one week and records the result in the ledger.

## Starting era and production methods in free play

Choose a starting era from 1 to 4 before starting either free world. Era 1 is the default. Continue uses the saved era and scenarios stay in Era 1. The engine reads the opening supply for the selected era from the world's configuration. Later changes of method do not issue money.

The native test for invalid selections checks that rejection leaves the game unchanged. It covers the commands in the evidence table plus mining rights, subscription rights, hoard trades, planned journeys, walking and discarding cargo. It excludes road waiting, purchase cancellation and nine bank commands.

## Company, facilities and warehouses

In free play, select an owned workshop at your current location and choose **Change method**. Compare the two annual profit estimates at current prices, the royalty and the one-time cost including machines. A blocked choice explains the wait or shortage. Preview shows the resulting local balance. Escape cancels and confirmation advances one week. Run `node commands-live.cjs methods` with the test bridge to check this using a staged workshop.

Open the company desk at a settlement. Choose a focus and contribution to found a company there. Personal cash, company cash and facility balances are separate. You can buy an eligible local facility only at the seller’s asking price. From any settlement, change management or request posting for an owned facility. Visit the facility to transfer funds, expand, change its use or move cargo. After losing a warehouse, withdraw goods by the displayed deadline or lose what remains.

In free play, open Research houses to compare industry quality by nation and check idle time. Technology licences can include an open patent from your home nation for use at a foreign workshop. Check each workshop’s access before buying.

Press Escape to cancel a preview. In free play, a cargo transfer takes effect immediately. Other company orders advance one week. Previews exclude unrelated weekly settlements. The journal records requested and moved quantities. Manual saves retain the company, holdings, inventory and journal. The company smoke check uses a separate temporary profile. The warehouse test adds capital because the initial 500 gold cannot buy an opening offer.

## Services and finance

Open 업무·금융 to browse consignments, guild services, banking, land and ships, licences, policy, auctions, disclosures, bonds, stocks and short positions. Select a category, command and local target. Targets are paged in groups of five. The accounts page separates currencies, deposits, loans, bills, securities, licences and consigned inventory. Options depend on the location, assets and current engine rules. Use the ship’s dock link to find its port on the map.

Under **Services → Bonds and shares**, open **Securities market releases** and select a market and a company. The listing shows the seat, state, disclosed owners, price, shares held and bond exposure. In free play, eligible joint-stock companies offer buy and sell controls. The preview separates expected cash movements by currency. Households may buy only part of a sale. The ledger shows the amount requested and positions before and after weekly settlement. For overseas sales, check where the proceeds went, including any automatic fund purchase.

When more than five listings are eligible, enter the facility or fleet number and press Enter to select the listing. A buy preview shows the quote currency, local debit and projected cash if the order can be isolated. A facility sale reports the actual company and household fills. The ledger marks holdings at order entry. For fleet sales and short positions the weekly change may include effects of settlement. Check the issue history and dilution for facility and fleet shares in your holdings.

Previews leave the week open. In free play, consignments and withdrawals from consignment take effect immediately. Other service orders advance one week. Compare the exchange fee and proceeds before confirming. The ledger distinguishes requested and actual warehouse transfers and loan repayments, the auction price of a seized ship and weekly road payments. Bids and lobbying payments do not guarantee an outcome. Currency issuance is unavailable for lobbying.

In free play, choose a main account for each nation from eligible deposits, funds and national bank custody. Custody requires a company. The bank directory shows capital, share limits and fund value per unit. A unified exchange can offer bank shares even without a local branch. A controlling shareholder of a trade bank can set the term deposit margin, loan rate adjustment, dividend rate and investment share together in one weekly order.

The M2 source audit covers 52 commands. The base service catalog lists 30 actions in free play and 27 in scenarios. Eligible companies add share orders. Run `node smoke.cjs target/debug/fes-v44-shell.exe services` to compare all the free-play service controls with the catalog and restart after consignment. The bank test supplies the required location and funds.

Run `node community-live.cjs` to check territory, public records, guild filtering, share orders and ledger restoration. The test gives a temporary profile a listed company and funds.

## Phase 5 scenarios

Choose one of three chapters. Objectives show contracts, dialogue, time and accounts. World weeks and chapter weeks differ. Initializing the large world can take minutes in debug builds.

Open How net profit is calculated in the final accounts to check share and bond valuations, starting funds and the sign of other costs.

Save one chapter manually in `story-p4-v2.slot`, separate from free play. Resume rebuilds the world and replays successful commands. If the replayed state differs from the saved one, the game explains why it cannot resume and leaves the file intact. Different versions can produce different outcomes even with the same save format. Cancel the overwrite prompt when saving a new chapter to keep the previous file.

## Phase 6 reports

F2 opens weekly, monthly and annual ledgers, local trades, regional comparisons, economic indicators, filings, press, chronicle and caravans. Months use a 4–4–5 split per quarter. Local trades show fills. Regional comparisons distinguish live and last observed quotes. Filings and employment depend on published data.

Select a continent, nation or region in Published reports without travelling there. Check the release period for public finances, debt service, financial statistics, money supply, state credit, national custody, emergency finances and precious metal balances. Open a company filing for its financial details. News articles identify the nation when disclosed. The weekly ledger records consignment proceeds, margin calls and deadlines, forced short covering and related loans, seizures, auctions and warehouse losses when they occur.

## Phase 7 navigation and preferences

Search large maps by place or code in pages of five. F1 opens contextual advice. F10 controls window size, full screen, motion and volume. Escape closes the dialog. The ten V44 R3 popup portraits use provisional tips. Synthesized music and effects are placeholders. Settings → Language switches every screen and every person to English after a restart, or at once on the title screen.

## Pre-integration checks and offline Windows installation

Run npm test for the adapter, ledger, desktop and offline page. The desktop test covers Korean composition events, route selection and return focus. Run cargo test --locked campaigns:: -- --test-threads=1 for the full-scale scenarios. These tests queue the shipped weekly commands directly. They do not establish that the current desktop can issue multiple actions in the same week.

New scenario saves carry an outer checksum checked before replay. Free saves use `FES-P4/free/2` and scenarios use `FES-P4/story/2`. Loading an older save, including a headerless scenario, leaves it on disk and reports old_save. Free slots retain their separate format. A failed load leaves the active session intact.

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

Enter the current settlement on the world map and choose Local people. On the title screen choose Random, Human, Elf or Furry for a new free game. Settings → People in this game also changes portraits during free play. The choice applies to locals, advice and the guide. All three chapters use the same fixed cast with a mix of species.

Saving a game stores its portrait selection on this device separately for the regular and large slots. Leaving a new game unsaved leaves the earlier selection intact. An older preference applies only to slots without their own selection. Copying a save file to another device leaves the portrait selection behind. Portraits have no effect on the week, economy or world generation.

Fullscale uses the world week for rotations. A blank stop means transit. Candidates offer interviews only. Regional records explain access conditions without granting an audience or opening a transaction. Ten village introductions use a first greeting in scenario replay. A return line requires leaving and revisiting the village. Earlier saves have no greeting until one is made.

With the debug build, run `node smoke.cjs target/debug/fes-v44-shell.exe species world` from this directory. The tests use temporary profiles. The small test cycles through all three species. The fullscale test verifies fixed portraits in chapter 2 and travels to a village.

## Reading published figures

Press F2 and open the Statistics office. Select a scope, period and measure. Compare the observation period with the release week at the top. Published reports opens the source page for the selected measure. The ring compares four output components before intermediate inputs. Quarterly and annual changes use separate series. The chart leaves gaps where values are missing. Switching scope keeps the same year and quarter when available.

For a nonconstant series strictly above or below zero, choose Include zero to change the vertical scale. No value in report means the selected measure has no value in that release. No report means there is no release for that period. The [screen audit](../../../Docs/superpowers/research/2026-12-27-v44-design-integration.md) gives examples and verification limits.

Open the Harvest calendar under the local sign or in the News tab. Each cell is a week of the year. The vertical line marks this week. Compare the usual season with the forecast when one has been published. The local calendar closes during travel. Check the market for available stock and actual bids.

## Five-continent free play

Choose Large free mode for a new five-continent game or Large continue to load its manual save. Large free play and the chapters load the fullscale map, including the engine's tile roads and water routes.

Search for 국제은행 to locate the five exchange ports or 항구 for all 25 ports. Use Services → Banking and exchange before sailing. Buy the destination currency while you can still exchange it. A passenger pays the existing water passage charge in addition to the route fee. A usable ship at the departure port waives passage. Cargo may also require a trade licence and destination currency for tolls. Check each leg's quote. No vessel is required for the first passenger trip.

V44 map labels stay within their hexes. Hover or focus a site for its full name and jurisdiction in the bottom bar. National borders are solid and regional boundaries dashed. Sea links are dotted and selected legs are gold.

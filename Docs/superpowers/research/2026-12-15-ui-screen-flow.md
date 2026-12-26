# UI Screen Flow: Current, Approved, and Open Work

2026-12-15 · Read-only synthesis of the web interface and Windows client direction.

## Status legend

- **[EXISTS]** Present in the checked-in/current web source or documented Windows prototype.
- **[APPROVED]** User-approved screen structure or existing product direction. Approval of screen structure does not authorize implementation.
- **[PROPOSAL]** Design direction in a draft plan/spec; it is not an approved product requirement unless marked otherwise.
- **[GAP]** Not established by the reviewed implementation or evidence. Verify before treating it as complete.

## Executive summary

The web game already has a functional map-and-panel shell: menu, free/scenario starts, an interactive generated hex map, travel selection and orders, market/cargo/finance/log tabs, weekly advancement, growth presentation, dialogs, results, saves and first-run guidance. This is an existing implementation, not evidence that all UX requirements or accessibility acceptance checks pass.

**[APPROVED]** Start on wide map A without a destination. Remote selection opens ledger B without changing position or week. Prepare travel separately. Enter the current settlement to use its buildings, then return to the previous map position. Sources are the 15 December map decision and user brief §4. Implementation remains separate.

The user brief §3 supersedes the earlier comparison. Steam PC uses Tauri 2, native Rust, PixiJS 8/WebGL2, TypeScript/Vite and Svelte 5 with HTML/CSS. Godot is a historical comparator. WPF is prototype evidence. Product integration remains unverified.

## Evidence and scope

This report reads the current working tree and these project documents: `Docs/superpowers/specs/2026-12-15-world-map-decision.md`, `Docs/superpowers/specs/2026-12-14-pixel-ui-design.md`, `Docs/superpowers/plans/2026-12-14-pixel-ui.md`, `Docs/GDD/07_Merchant_UI_Concept.md`, `Docs/GDD/08_Windows_Direction.md`, `Docs/superpowers/research/2026-12-15-godot-vs-tauri.md`, and the finance UI plan/spec from `origin/rust-port` (`Docs/superpowers/plans/2026-12-13-finance-ui.md`, `Docs/superpowers/specs/2026-12-13-finance-ui-design.md`). The named remote finance docs were read with `git show origin/rust-port:<path>` because they are not present as files in the current working tree. The world-map decision and pixel UI plan/spec are current-tree documents absent from that remote ref.

The shared checkout contains unrelated modified and untracked files. This report changes only itself and its Korean companion. No build, test, runtime capture, Steam run, or implementation verification was performed. Thus “exists” means source/document presence, not that the behavior was observed in a running client.

## Screen inventory and status

| Screen/state | Current web implementation | Approved structure / draft direction | Main gap |
|---|---|---|---|
| Main menu and settings | **[EXISTS]** `web/src/ui/menu.ts`, `credits.ts`; `main.ts` starts scenario/free mode and resumes/saves. Volume/music settings and credits exist. | Pixel UI plan retains scenarios, free mode, continue, saves, settings and credits. | Steam client launch, offline behavior and platform settings are not represented as a production client flow. Accessibility hub/settings are incomplete (see below). |
| World map, first entry | **[EXISTS]** `web/src/map/map.ts` creates an interactive generated hex map with zoom/fit, labels, selected/current markers and route list through `web/src/ui/travel.ts`. `web/src/ui/hud.ts` embeds it beside tabs. | **[APPROVED]** Open at wide A composition, current settlement marked, destination unset, ledger collapsed. | Current shell is map + side tabs with travel controls overlaid; no approved A/B map-ledger state transition is present as a dedicated screen flow. No runtime check was made. |
| Destination selection | **[EXISTS]** selecting a map node updates the selection and travel panel; queued travel uses existing command/preview route. | **[APPROVED]** Selecting another settlement expands B ledger on the same map; keep current place unchanged; show travel time and last-seen price age; “Prepare travel” is explicit. Selection alone must not move or advance time. | UI needs a distinct “selected destination” state and explicit distinction from current location. Evidence for complete observation-age pricing is not confirmed here. |
| Enter current settlement | **[GAP]** No local town scene / building-selection view was found in the web shell. Existing market, finance and cargo panels are global tabs. | **[APPROVED]** At current location, “Enter Naru” opens its town scene; available local market, bank and production buildings can be selected. | Scene entry, availability by settlement, building keyboard list and activity gating need design/implementation. Keep local browsing separate from advancing the week. |
| Leave settlement and return to map | **[GAP]** No nested map/town scene stack or camera snapshot/restore API was identified in the reviewed web map and main flow. | **[APPROVED]** Return to the previous map position (user brief §4). | **[PROPOSAL]** Restore zoom, selection, ledger and focus when valid. Verify keyboard and pointer paths. |
| Production facility | **[GAP]** Five command schemas, no management panel in web/src/ui. | **[APPROVED]** Enter an available local facility. | **[PROPOSAL]** Inspect inventory, labor and output before opening eligible actions. See system-matrix §2. |
| Market/order | **[EXISTS]** `web/src/ui/market.ts`: buy, sell, consign, withdraw, quantity/deposit input, preview and queue actions. | **[PROPOSAL]** Keep one item/grade through town comparison; show only locally observed destination quote with observation week/age; no inferred remote stock, demand or profit. Modify orders only after a fresh preview; queued work is not a fill. | The reviewed Plan 4 UI specification describes its bank-counter and money-card additions but does not itself implement the pixel plan’s quote notebook. The current market source was edited in the shared checkout, so confirm its exact present state before planning edits. |
| Cargo and travel | **[EXISTS]** `web/src/ui/cargo.ts`, `travel.ts`; route preview and queue are wired from `main.ts`. | **[APPROVED]** Destination selection is inspection; prepare/execute travel remains explicit. Actual arrival is separate from selection. | Make “current”, “selected”, “travelling to”, and “arrived” distinct in every responsive layout and accessibility announcement. |
| Finance and bank | **[EXISTS]** generic finance tab panels in `web/src/ui/finance.ts` include purse, reports, exchange, bonds and licences. | **[PROPOSAL in origin Plan 4 UI]** Add a bank tab with a location-specific counter list, counter detail actions and a read-only money card; no rules in the UI, figures come from engine views/previews. User-approved plan says stage ordering follows Plan 4 execution. | This report’s checkout does not contain the Plan 4 UI documents or implementation state. The current source inspected did not show the proposed `bank` tab. Do not conflate existing bonds/exchange with full counter UI. |
| Weekly turn and feedback | **[EXISTS]** `web/src/ui/hud.ts` disables tabs/map controls while busy and reports elapsed seconds; `web/src/main.ts` advances, refreshes and presents growth; reduced-motion is checked in growth. | **[PROPOSAL]** While a long turn runs, preserve map navigation/read-only ledger and Steam callbacks where safe; lock repeat orders/travel. Show stage and elapsed time if percent is unknown. | Current HUD makes tab/map tools inert during a turn; this differs from the desktop research proposal and should be an explicit policy choice. No long-turn client comparison was run. |
| Receipts and guidance | reports.ts 24–45, 95–100 displays positive trade fills and consignment events. A week without receipts leaves the prior dated panel. guide.ts and results.ts handle different flows. | **[PROPOSAL]** Link each order to fill, zero fill or refusal. | A dated panel is not persistent order history. Keep the general event record distinct. |
| Save/load | **[EXISTS]** `web/src/save/store.ts`; free mode save controls and menu resume. | Windows research proposes safe local saves, recovery and optional Steam Cloud that does not block offline play. | IndexedDB behavior is not a native desktop save/Cloud design. Conflict, crash recovery, migrations and offline-first behavior require desktop design and package testing. |

## Full player flow: approved target and implementation status

1. **Launch.** Existing web: menu → scenario/free mode/continue. Windows: **[GAP]** choose Steam launch versus direct launch, startup failure/recovery and offline path in the native shell. Keep this platform flow outside game rules.
2. **Start or resume.** Existing web creates/loads `SimBridge`, obtains map/goods views, creates HUD, mounts map and panels. A proposed single Rust simulation instance should own the authoritative world and save.
3. **Explore world.** **[APPROVED]** Start with no destination. Show wide hex map, current settlement, terrain and routes. Do not make the mockup’s already-selected Solhang state the default.
4. **Inspect destination.** **[APPROVED]** Select another settlement; reveal the route ledger on the same map (desktop left ledger; mobile collapsible bottom sheet). Show route/travel time and, if available, last-seen quote observation age. Current place and week stay unchanged. Closing the ledger returns to wide exploration.
5. **Enter current town.** **[APPROVED]** A separate explicit action at the current settlement enters its local scene. Show only buildings/services available there. The scene can offer market, bank, production and ledger activities, but mere inspection does not move time. There is no implementation in the reviewed web source.
6. **Interact with a building.** The building and an equivalent named keyboard list select the same target; opening a service keeps town identity and provides an obvious return. Financial actions use engine views and previews. Plan 4’s proposed bank screen is location-aware and contains only products available at that counter.
7. **Exit town.** User brief §4 approves returning to the prior map position. GDD 07 line 41 is a draft. Suggested behavior is to restore the zoom and selection if still valid, or focus the current town if the previous target disappeared. Persistence after reloading a save is a separate choice.
8. **Prepare and execute travel.** Return to world map, choose an explicit prepare-travel action, inspect route/time/known quote age, then issue the travel order. Selection is not a command. During travel, label current location and destination separately; settlement buildings are not interactive as if the player had arrived.
9. **Arrive and trade.** Refresh local quote and cargo, allow a fresh editable preview and explicit queue. Distinguish queued order, processed order, filled quantity, actual unit price, proceeds, fees and wallet change. Link the dated receipt to the event that produced it; no assumptions from a similar amount.
10. **Advance.** playTurn advances before autosave and refresh. A failed refresh can unlock input even after a successful advance. **[PROPOSAL]** Resynchronize the committed week before allowing the next command. Retry only the failed read or save.
11. **Save and resume.** Free-mode manual saves omit pending orders and loading clears the queue. Scenario saves are disabled. **[PROPOSAL]** Warn and block pending manual saves until supported. Keep observations tied to the slot. Steam Cloud and persistent camera context are open choices.

[39 commands](2026-12-15-ui-command-audit.md) · [Settlement and recovery](2026-12-15-ui-order-recovery.md)

## Accessibility and Steam requirements

### Present foundations versus open acceptance

**[EXISTS in web source]** visible `:focus-visible` styles (`web/src/ui/styles.css`), ARIA tablist and arrow/Home/End support (`tabs.ts`), an accessible canvas label and keyboard zoom/fit controls (`web/src/map/map.ts`), dialog Escape/return focus (`dialog.ts`), reduced-motion branches (`growth.ts`, CSS), live turn log/status and language catalogues. The web Playwright UI test includes Axe scans, focus checks and horizontal overflow checks.

**[GAP]** This is not a complete accessibility feature set or a pass result. The reviewed implementation does not establish: a central accessibility settings screen; remappable keyboard/pad actions; text-size/UI-scale control; high-contrast/pattern mode; per-channel subtitle and caption controls if meaningful voice or audio cues are added; hold/toggle options; full controller navigation; screen-reader alternative for map node/town interaction; reliable state announcements for current vs selected vs destination; target-size compliance on every frame; or WCAG contrast across pixel-art backgrounds. The current E2E source checks only selected states and stores violation data; it is not proof that all listed screens, sizes, languages, DPI scales or modalities pass.

### Desktop/Steam design checklist (proposal to validate, not a new approval)

- **Input:** keyboard/mouse and controller must both reach map, route ledger, town buildings, market, bank, confirmations, reports and settings. Provide rebindable actions; avoid drag-only, hover-only or icon-only paths. Preserve focus/selection when closing ledger, town service or Steam overlay.
- **Readability:** scalable UI/text with a Steam Deck/1280×800 review; verify the smallest rendered text physically reaches Valve’s cited 9-pixel review threshold at that output size. Use readable body type, not pixel title fonts for dense ledgers; numeric columns align. Avoid relying on colour alone for current/selected/destination, warnings, route types and fills.
- **Motion/sensory:** honor OS reduced-motion and expose the preference; disable camera shake, unnecessary transitions, animated backgrounds and count-up presentation. Visual sound cues and separate music/effects volume are reasonable options to test. Subtitles/captions need a path if narration or meaningful sound cues are introduced.
- **Interaction:** target sizes and spacing, focus visibility, no focus trap except modal dialogs, text alternatives to map canvas and status changes announced without repeated noisy narration. Offer confirmations for irreversible or costly actions and explain disabled reasons.
- **Display:** user-controlled scale, fullscreen/windowed mode and DPI/ultrawide checks; do not assume browser CSS pixels equal native logical pixels.
- **Steam-specific:** test overlay open/close while idle, travelling and processing a week; pause/route inputs correctly and restore focus. Steam Input action sets and glyph switching need a separate package-level implementation. Offline first launch and Cloud conflict/recovery must be tested. Neither Godot nor Tauri compatibility is proven by literature alone.

These are verification candidates. Steam API scope and accessibility options remain open.

## Frontend comparison: reuse and gaps

| Concern | Web now | Tauri 2 target | Godot 4 comparison | WPF prototype/evidence |
|---|---|---|---|---|
| Map | Existing TypeScript generator, hex layout, PixiJS shaders/labels and map controls under `web/src/map/`. | Can preserve Vite/TypeScript/PixiJS; still test WebView2 output, overlay and large map texture behavior. | Must reproduce map rendering/generation or share/port deterministic world data; compare against common coordinates, not assumed pixel parity. | Historical map was a graph/route schematic because engine view lacked terrain coordinates; not equivalent to generated geographic map. |
| Town/building screens | No local town scene/building selection in reviewed `main.ts`/HUD flow. | Implement a Pixi town scene with a DOM accessible building list; coordinate canvas and DOM focus. | Scene editor and focus-neighbor graph suit place/building hierarchy; costs new scenes, art and interactions. | Separate WPF town with a stall, cart and gate. See .superpowers/mockups/windows-scene/handover.md, Pixel-art revision. |
| Market/cargo/finance | DOM modules `market.ts`, `cargo.ts`, `finance.ts`, `purse.ts`, `reports.ts`; English/21-language catalogs. | Highest reuse potential for TypeScript/DOM, subject to native packaging, window sizing and Steam tests. | Rebuild controls, tables, localization layout, input/focus and accessibility; reuse data and behavior specs, not DOM tests. | Prototype verified quote lookup, buy, cargo increase, a week, travel order; not full 21-language merchant shell. |
| Finance counters | Current generic finance panels; proposed Plan 4 bank UI described by remote docs. | Reuse tab/DOM patterns when Plan 4 UI is integrated; keep engine as source of facts/previews. | Build counter list/detail scenes; use the same engine view fixtures and values for parity. | Not verified in prototype evidence. |
| Steam and controller | Browser/web is not a Steam client certification. | Tauri 2/WebView2 output and overlay are unresolved; first experiment should de-risk overlay before UI migration. | Rendering API alignment appears closer to Valve’s documented overlay path, but actual Steam integration remains untested; controller/Deck requires explicit work. | WPF proves Windows-native shell/process communication only; no Steam/Input evidence. |
| Saves and offline | IndexedDB browser saves and web deployment behavior. | Need native local save/backup/migration; Steam Cloud optional and independent of offline play. | Need native save/backup/migration; share same engine semantics. | The map spike kept state in memory. The later town prototype added one optional autosave and three manual slots (windows-scene/handover.md, System UI prototype). Steam compatibility is unknown. |

Compare web and PC for player-visible state, eligibility, focus recovery and receipts with the same seed and scenario.

## Open decisions and acceptance evidence

1. Approve implementation scope and sequencing for world-map ledger → town entry → building selection → camera restoration. The map decision itself does not approve implementation.
2. Verify Steam overlay behavior on the approved Tauri stack.
3. Define a small accessibility options screen: which items (scale, reduced motion, remapping, contrast, controller prompts, audio/subtitles) are in first release; identify platform-native versus game-owned settings.
4. Reconcile Plan 4 UI docs from `origin/rust-port` with the current checkout and current engine/package work before claiming the bank screen is implemented or scheduled.
5. Create one interaction contract/state diagram for current place, selected destination, travel queued, travelling, arrived, town scene, selected building/service and prior-map return state.
6. Validate parity with keyboard-only, mouse-only and controller paths; screen reader; Windows scale 100/125/150%; 1280×800 and compact frames; low-height/embedded frame; overlay interruption; offline start; failed save; multiple languages and RTL. Capture source/client versions and actual result lines.

No economic rules, simulation calculations, engine behavior, UI implementation or Steam integrations are changed by this report.

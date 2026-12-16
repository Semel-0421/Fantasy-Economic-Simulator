# Choosing a Steam client for Fantasy Economic Simulator

2026-12-15 · Windows x64 · [한국어](2026-12-15-godot-vs-tauri.ko.md) · [Steam evidence](2026-12-15-steam-client-evidence.md) · [Terrain comparison](../mockups/2026-12-15-hex-tiles/comparison.png)

## 1. Decision summary

**Godot 4 is the long-term Steam candidate. Test Tauri 2 first.** The web client already generates continents, places settlements and presents markets, cargo and finance. Retaining those parts could save substantial work. For a product that values Steam overlay and controller support, the savings remain uncertain until the WebView2 presentation path is verified.

- **Windows keyboard and mouse, detailed ledgers and ongoing web releases** favor Tauri if packaged input, overlay and save checks pass.
- **Growing libraries of interactive town scenes, animation and controller-first play on handhelds or TVs** favor Godot if the project can support map generation and multilingual ledger work.
- **Recommendation.** Start with a small Tauri Steam window experiment. Price the map reproduction and a long ledger in Godot. If both pass with the same initial scope, choose Tauri. Prefer Godot when an essential overlay fails on the ordinary Tauri path or when recurring savings on scene production and controller work cover the initial gap. Develop one production client.

Both keep the native Rust economy. **No evidence shows that changing frontends alone shortens turn computation.** This is research. It leaves technology selection, implementation and Steam account work subject to approval.

### Comparison

| Criterion | Godot 4 + GDScript + Rust | Tauri 2 + TypeScript and PixiJS 8 + Rust | Evidence |
|---|---|---|---|
| Current map | Reproduce placement, tiles and camera | Candidate for retaining generation, labels and shaders | Source inspection, output untested |
| Larger maps | Grouped rendering and dynamic layers | Region cache beyond texture limits | Design and capacity model, no FPS data |
| Economy and saves | Separate Rust process and asynchronous transport | Same separate process initially, possible in-process Rust later | Prior Windows prototype supports transport feasibility only |
| Trade and ledgers | Rebuild tables, input, localization and focus | Reuse DOM, CSS, translations and tests where applicable | Repository |
| Towns and input | Author scenes, props and focus links in the editor | Coordinate DOM transactions and PixiJS interactions | Design judgment |
| Steam | Native graphics APIs closely match Valve guidance | WebView2 presentation and overlay are the main unknowns | Documentation and historical reports |
| Long-term cost | Two UI implementations if web continues | Shared screens with browser and WebView2 regression work | Operating assumptions |

### Scope and reproducibility

Inspected local `rust-port` HEAD `817874a` plus a dirty checkout. This snapshot excludes any assurances about upstream or the separate Plan 3 worktree. Entry point, bridge, trading and reports UI, and translations had ongoing changes. Product assumptions come from [Windows direction](../../GDD/08_Windows_Direction.md), [merchant UI](../../GDD/07_Merchant_UI_Concept.md), [map decision](../specs/2026-12-15-world-map-decision.md) and [pixel UI design](../specs/2026-12-14-pixel-ui-design.md).

Compared first-party documentation against source. External references cover stable Godot, Tauri 2 and PixiJS 8.x at review time. [The package](../../../web/package.json) uses PixiJS 8.10.2. Context7 returned 8.12.0 as its nearest indexed version, so patch-specific behavior needs local confirmation. No game launch, builds, Cargo, benchmarks or Steam sessions were run. Derived values, historical observations and proposed targets are distinguished below.

## 2. Map scale and GPU cost

### 2.1 Locations, cells and pixels

[Full-scale CSV files](../../../data/fullscale/) contain 5 continents, 25 nations, 50 regions, 250 cities and 1,250 villages. That gives **1,580 locations**, 316 per continent, and 3,150 directed routes. The 98 goods, 81 facility definitions and 1,297 recipes count catalog rows excluding headers. These counts do not specify active facilities or visible rows.

Assume successful generation with the default full-scale inputs. [Location placement](../../../web/src/map/hex_layout.ts) rounds 316 × 1.2 up to 380 required land cells per continent, 1,900 total. [World generation](../../../web/src/map/gen/world.ts) and the [grid formula](../../../web/src/map/gen/grid.ts) give target T = 1,900 × 1.4 ÷ 0.33. Round √(T ÷ (40/28)) up for rows, then T ÷ rows up for columns. [Pointy-top coordinates](../../../web/src/map/hex.ts) use width 28, row step 24 and tile height 32.

| Required land multiplier | Columns × rows | All cells | Base dimensions | Two layers at 1× | Two layers at 2× |
|---|---:|---:|---:|---:|---:|
| Current 1× | 107 × 76 | 8,132 | 2,996 × 1,832 | 41.9 MiB | 167.5 MiB |
| Hypothetical 4× | 214 × 151 | 32,314 | 5,992 × 3,632 | 166.0 MiB | 664.2 MiB |
| Hypothetical 16× | 429 × 301 | 129,129 | 12,012 × 7,232 | 662.8 MiB | 2,651.1 MiB |

**Formula.** Columns × 28 × (rows × 24 + 8) × scale² × 4 bytes × 2 layers ÷ 1,048,576. Assume RGBA8 for the terrain and grid caches in [the drawing code](../../../web/src/map/hex_draw.ts). Three positions reference the same texture per layer. Excludes source art, transient targets, display buffers, mipmaps and driver overhead. Larger cases scale land demand only. They imply neither a content commitment nor successful allocation.

[The current renderer](../../../web/src/map/map.ts) queries the maximum texture dimension and defaults to 4,096 when unavailable. It drops to 1× when 2× will not fit. With a 4,096 limit, the current 5,992-pixel doubled width drops to 1×. At four times the demand, even 1× needs 5,992. At sixteen times, 1× exceeds 8,192. **Single-texture dimensions can become the first constraint.** This calculation does not estimate Godot memory.

### 2.2 Rendering the same world

| Work | Godot | Tauri |
|---|---|---|
| Terrain and regions | Separate [hex TileSet](https://docs.godotengine.org/en/stable/classes/class_tileset.html) and [TileMapLayer](https://docs.godotengine.org/en/stable/classes/class_tilemaplayer.html) layers for terrain, borders and selection. Start with default 16×16 rendering quadrants and Y sorting off on static ground. | Retain the [layout worker](../../../web/src/map/gen/layout_async.ts), [join shader](../../../web/src/map/hex_shader.ts) and [drawing code](../../../web/src/map/hex_draw.ts). Verify coast and road continuity with WebGL2 probe failure. |
| East-west seam | Use canonical coordinates for selection. Duplicate only visible edge regions. Verify camera, selection and paths across the seam. | Retain the cylinder and shared texture references. When subdividing, sample at least one cell beyond the boundary for road and coast joins. |
| Dynamic layers | Avoid per-cell scenes. Pool visible caravans and labels. Route selection and caravan movement leave the ground intact. | Retain [label placement](../../../web/src/map/labels.ts). Update visible names and measure CPU costs of text changes and culling following [PixiJS guidance](https://pixijs.com/8.x/guides/concepts/performance-tips). |
| Zoom and growth | Compare 16- and 32-cell display regions. Rendering groups alone do not implement data streaming or eviction. | Keep the existing bake if it performs well. When dimensions or memory require it, try 32×32 regions with a one-region margin and eviction by recency. |

A 32×32 region before padding measures 896×776, about 21.2 MiB at 2× for both layers. Eight resident regions consume about 170 MiB, similar to today's full pair. Benefits depend on visibility and retention at close zoom. Use a separate lower-resolution overview.

**World generation is the hidden Godot migration cost.** The Windows prototype drew a route diagram. Web code generates geology, climate and rivers, partitions regions, places settlements and retries with a seed suffix. First feed both candidates identical completed coordinates, rivers, paths and tags to isolate rendering. Then budget for new worlds and restoring old positions. Consider a shared native generator or versioned stored layouts. Saving layouts alone does not generate new worlds.

Use the same [seven pixel tiles](../mockups/2026-12-15-hex-tiles/index.html). One south-facing coastline cannot represent every orientation. Follow the existing [ground and feature split](../../../web/src/map/hex_patterns.ts) for shared ground, forest and mountain features, and edges adjoining water. Do not assume direct PNG replacement. Compare corners and seams for all 64 water masks across six neighbors.

## 3. Economic data and persistence

### 3.1 Keeping the screen responsive during long turns

[Historical engine research §2.4](2026-12-14-engine-optimization-research.md) used a different commit `dddc48f` and seed 1. In release settings, 104 full-scale turns averaged 3.432 seconds and peaked at 9.046 seconds. Free mode averaged 52.0 ms over 260 turns. Another workload overlapped. Full-scale initialization took 35.3 seconds, saving 217 ms and loading 463 ms. The **test configuration** reported a 104 MB full-scale save. These figures inform waiting, save failure and shutdown scenarios. Neither current client has measured performance here.

The uncommitted [web entry point](../../../web/src/main.ts) sends turn and ten view requests together in `refresh`, then requests the local market after reading the purse. That means twelve requests plus three for scenarios. Advancing a week and autosaving are separate. [SimBridge](../../../web/src/sim/bridge.ts) numbers requests. The [worker](../../../web/src/sim/worker.ts) and [host](../../../web/src/sim/host.ts) dispatch them to the engine. Concurrent requests tell us neither CPU parallelism nor a latency multiplier.

**Start with the same native Rust executable owning one world in both cases.** The [Windows prototype](../../GDD/08_Windows_Direction.md) establishes a precedent for standard streams. Its automatic week advancement, fixed seed, remote quotes and transient progress are outside production assumptions.

| Boundary | Godot | Tauri |
|---|---|---|
| UI to simulation | Run a separate process with [OS.execute_with_pipe](https://docs.godotengine.org/en/stable/classes/class_os.html#class-os-method-execute-with-pipe). Keep I/O off the frame loop and update the [active scene tree](https://docs.godotengine.org/en/stable/tutorials/performance/thread_safe_apis.html) on the main thread. | Reuse [Vite output](https://v2.tauri.app/start/frontend/vite/) and types. Measure the extra hop from the UI through the Rust host to a [sidecar](https://v2.tauri.app/develop/sidecar/). |
| Bulk responses | Use versioned small messages and length-framed batches. Keep diagnostics on a separate stream. | Commands for small responses, [binary responses](https://v2.tauri.app/develop/calling-rust/) for bulk and [ordered channels](https://v2.tauri.app/develop/calling-frontend/) for progress. |
| Second-stage options | Price a native extension only if transport proves limiting. | Measure a dedicated simulation thread inside the Rust host separately. Removing a boundary reduces crash isolation. |

Record input wait, Rust compute, query and serialization, transport and decoding, presentation and save completion separately. Avoid double-counting overlapping intervals. During settlement, lock new travel commands and repeated confirmation while preserving panning, read-only previous reports and Steam callbacks. When completion percentage is unknown, show phase and elapsed time.

### 3.2 Financial correctness

- **Unit of comparison.** Week, market, item, grade, currency and quantity unit identify a quote. Compare like units. Purchase principal is the sum of filled quantities times execution prices. Reconcile change in cash against actual receipts minus payments and separately charged fees. Avoid deducting netted fees twice. Distinguish consignment dispatch from settlement and reservations from expenses. Reconcile each currency independently.
- **Authority.** Rust supplies the values. [Web types](../../../web/src/sim/types.ts) use numbers for integers and raw fixed-point values. Given the [JavaScript safe range](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Number/MAX_SAFE_INTEGER) and [Godot JSON number conversion](https://docs.godotengine.org/en/stable/classes/class_json.html), send larger amounts using decimal strings with units or integer bytes. Round-trip 2⁵³−1, 2⁵³, 2⁵³+1, negatives and zero to catch single-unit loss.
- **Consistency.** Tie responses to session, week, queue revision and request ID. Refresh quotes after queue changes within a week. Reconcile history and queued orders after lost acknowledgments before retrying commands.
- **Volume.** Group week, location, balances, cargo and travel at one revision. Request detailed reports when opened. Compare 50–100-row pages and visible-row recycling. Use stable ID tie-breakers. Distinguish page totals from full-result totals.
- **Plan 3 and 4 boundaries.** Use only supported observations, cancellation, fees and banking availability. Distinguish discarding an unsubmitted draft from canceling a submitted order. Never infer available funds or unobserved remote prices in the UI.

### 3.3 Saves and Steam Cloud

[Web saves](../../../web/src/save/store.ts) use IndexedDB with one automatic slot, three manual slots and a map seed. [Turn handling](../../../web/src/ui/turn.ts) autosaves free mode only. Do not assume that the Tauri webview can see a user's browser save.

In both clients, let Rust write a temporary file per user, validate it, replace the slot and retain a known-good backup. Send only progress and results to the UI. When a save fails after settlement, retry only the save. Verify format, data and generator versions, seeds and recoverability of actual placement. Web import is separate compatibility work.

[Valve's 100 MB limit](https://partner.steamgames.com/doc/features/cloud) concerns an individual `FileWrite` or `FileWriteStreamWriteChunk` call. The historical 104 MB figure needs exact byte count, encoding and compression checks before drawing conclusions. Compare directory-based Auto-Cloud with direct streaming. Exclude temporary files, webview profiles and device resolution. Preserve both copies of divergent offline saves and show their weeks, timestamps and play details.

## 4. Player experience

**Use one play journey.** Start on map A, select another settlement to open ledger B, enter the current town's market, buy medium-grade apples, travel to Solhang and sell. Remote facilities remain inaccessible before arrival. These details test the [approved structure](../specs/2026-12-15-world-map-decision.md).

| Scene | Checks | Implementation difference |
|---|---|---|
| Exploration to ledger | Both route endpoints remain visible with the left ledger open. Restore camera and selection on dismissal and return from town. | Godot separates the camera and screen UI. Tauri moves existing right tabs and reconciles canvas resizing and pointer coordinates. |
| Price comparison | Week 7, local price 6 silver. Solhang's 8 silver was seen in week 4, three weeks ago. Show unknown for unvisited destinations and omit live remote stock, demand and estimated profit. | Godot rebuilds lists and tips. Tauri reuses [market controls](../../../web/src/ui/market.ts) with separate historical observations. |
| Town to facilities | Markers and keyboard lists target the same buildings. Show actual banks and production sites and explain unavailable actions. | Godot composes backgrounds, props and hit areas in reusable scenes. Tauri shares selection between the PixiJS scene and DOM list. |
| Buy, travel, sell | Cover adjusted quantity, refreshed quote, cancel, confirm, partial fill or consignment, and receipt. Separate preparation from arrival. | Godot defines [focus neighbors](https://docs.godotengine.org/en/stable/tutorials/ui/gui_navigation.html). Tauri retains default table, input and dialog behavior and restores focus to the row. |
| Ledger to next week | Retain sort, filter and row selection. Check header alignment on 10,000 synthetic rows. | Godot tests a recycled row pool. Tauri limits DOM rows and reflow. |

Check Korean and English at 1280×800, 1920×1080 and 2560×1440 with 100%, 125% and 150% Windows scaling. Enter during Korean composition must not submit a trade. Reserve Galmuri11 for titles, target at least 16 logical pixels and 4.5 to 1 contrast for body and tables. Provide directional symbols, press and focus states and disabled reasons. Keep native pixel art sharp at integer scale and retain smooth filtering on high-resolution art. Separate text scaling from the map when implementing [Godot scaling](https://docs.godotengine.org/en/stable/tutorials/rendering/multiple_resolutions.html) and [internationalization](https://docs.godotengine.org/en/stable/tutorials/i18n/internationalizing_games.html). Sample long strings and right-to-left screens in existing translations.

## 5. Steam release differences

See [Steam evidence](2026-12-15-steam-client-evidence.md) for SDK and third-party sources. Windows x64 comes first. Deck certification remains optional.

1. **Overlay.** [Valve's FAQ](https://partner.steamgames.com/doc/features/overlay) warns about browser redraw. [This map](../../../web/src/map/map.ts) renders on demand. Drawing the map and presenting the final window are separate stages. A continuous map loop alone cannot guarantee WebView2 integration. [BOverlayNeedsPresent](https://partner.steamgames.com/doc/api/ISteamUtils#BOverlayNeedsPresent) reports presentation demand. Test Shift+Tab and notifications at rest, during travel and during settlement.
2. **Window owner.** Give one client component responsibility for [Steamworks initialization and callbacks](https://partner.steamgames.com/doc/sdk/api). Evaluate GodotSteam with standard export templates, or steamworks-rs in the Tauri Rust host. Avoid duplicate initialization by the simulation process. Issue achievements from settled receipts, avoiding duplicates from previews and reconnections.
3. **Deployment.** Pin [Godot Windows exports](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_windows.html), renderer, plugin and DLL combinations. Tauri depends on [WebView2](https://v2.tauri.app/reference/webview-versions/). Compare update responsibility and package size for [Evergreen and Fixed Version](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution). A Steam executable launch might bypass [installer runtime provisioning](https://v2.tauri.app/distribute/windows-installer/).
4. **Controller and Deck.** Separate map, ledger and confirmation actions. Suspend game input during overlay and restore selection when closed. Check the [Valve review](https://partner.steamgames.com/doc/steamhardware/compat) minimum actual glyph height of 9 pixels at 1280×800. Windows resolution testing cannot establish Proton compatibility. A native Linux port requires separate Tauri WebKitGTK and Windows WebView2 verification.

## 6. Development and maintenance

### 6.1 Initial effort model

**These are planning assumptions, with no measured delivery history.** One person-day covers development and self-checking by a practitioner familiar with the stack. Allow 1–3 days to integrate a reusable feature group and 3–6 days for a new interaction group. Both Windows x64 comparison builds use a completed full-scale layout, one town with entry to three kinds of facility, one functional trading journey, a ledger, saves and a Steam check. Banking and production stop at entry and status.

| Comparison build work | Godot days | Tauri days | Cost driver |
|---|---:|---:|---|
| Launch, Rust transport and recovery | 3–6 | 3–6 | Godot transport versus Tauri host and sidecar |
| Map, selection, seam and zoom | 7–13 | 2–5 | Coordinate, label and transition work |
| Ledger, trade, localization and input | 6–12 | 3–6 | Reuse of DOM trade flow and language resources |
| One town and facility entry | 3–6 | 4–8 | Scene authoring versus canvas and DOM focus |
| Saves, Steam and packaging | 4–8 | 4–8 | Normal path only, excluding special overlay work |
| Common journey validation and fixes | 3–6 | 3–6 | Resolution, input and recovery |
| **Total** | **26–51** | **19–39** | Ranges overlap. Midpoints differ by 9.5 days. |

Price new-world generator migration, old saves, full content, all languages, custom rendering, physical Deck work, art, review delays and engine tuning separately. Staffing does not translate linearly to elapsed time. Using a completed layout can particularly understate Godot production costs.

The checkout contains 28 TypeScript files under [map](../../../web/src/map/), 33 TypeScript and CSS files under [UI](../../../web/src/ui/) and 44 `*.test.ts` files across [web tests](../../../web/tests/). Desktop installation and Steam need additional checks. Godot can share fixtures, expected behavior, art and source translations. Existing DOM assertions require adaptation. File counts do not quantify reuse.

### 6.2 When costs reverse

Estimate candidate person-days as **initial work + additional migration + special cases + releases × regression work + additional towns × marginal production**. Multiply by actual daily cost and add hardware and outsourcing. Staffing and rates remain unknown.

For illustration, midpoints are 38.5 Godot days and 29 Tauri days. Holding all else equal, saving half a day per additional town in Godot reaches parity at 19. If parallel web releases cost two extra days six times, parity moves to 43. A Tauri-only 10-day overlay fix would erase its initial midpoint advantage. These examples measure sensitivity. Count distinct layouts and interaction groups, treating renamed instances of one template as one.

| Operational area | Godot | Tauri |
|---|---|---|
| Updates | Pin engine, export templates, plugin and Steam DLL as a unit. Check two UIs if web releases continue. | Pin Rust, Tauri, Vite and PixiJS. Repeat checks around WebView2 updates. Restrict [capabilities](https://v2.tauri.app/security/capabilities/) to required local operations. |
| Frequent changes | Track savings from reusable scenes as props, camera and room layouts change. | Track savings from shared screens as price columns, reports and translations change. |
| Shared ownership | Maintain save and protocol versions, legacy loading, rollback and diagnostic records for both. | Keep economic rules in Rust and verify presentation against common contract samples. |

The [Godot license](https://godotengine.org/license/) and [Tauri repository licenses](https://github.com/tauri-apps/tauri) make porting and verification the larger cost questions. Review attribution and redistribution conditions separately for plugins, fonts, artwork and SDKs.

## 7. How to choose

These proposed checks follow approval. Run the most informative parts of the effort table first. Project targets below are separate from Valve criteria.

1. **Start with Steam windows.** Prepare the Tauri package and a matching minimal Godot window. With account and App ID authorization, use Steam launches. Open and close the overlay ten times per condition at 60 seconds idle, while panning and during a simulated ten-second turn. Target zero blank displays, missed input, duplicate orders and lost focus. Record DLLs, init order, GPU, WebView2 version and window mode. Re-estimate any custom presentation work.
2. **Attach the full map and a ledger.** Fix layout and routes, confirm all 1,580 locations are selectable and resolve to the same IDs across the seam. Compare an integrated and a discrete GPU under the same power, resolution, release and data settings. Record renderer, driver and runtime versions. Alternate runs. Separate five cold starts from five warmed 60-second pan and zoom runs. Measure process-tree private memory, GPU memory, p50, p95 and p99 frame intervals, idle CPU and GPU, and time to first map. Initial 60 Hz targets are p95 ≤ 20 ms and p99 ≤ 33.3 ms during motion.
3. **Replay the same orders and saves.** Use the same local Rust version, start and inputs. Sort and search 100, 1,000 and 10,000 rows. Target p95 ≤ 100 ms from selection to detail display. Replay both short and long waits. Measure real turn computation only with separate performance approval. Compare fills, per-currency balances, stock, consignments, weeks and receipts. Retain a good save after termination, disk exhaustion, conflicts or corrupt slots.
4. **Observe the first ten minutes.** Counterbalance the order of exposure. Ask participants to select a destination, enter town, buy, travel, sell and find the receipt. Record unaided completion, time to first trade, stale price misconceptions, mistaken facility entries and disorientation after canceling. Avoid generalizing a small sample to the whole audience.

**Decision rule.** Resolve save loss, duplicate charges and incorrect amounts first. Compare candidates meeting the required Steam features on task success and actual effort with identical art and scenarios. If Rust compute dominates slow turns in both, treat that as a separate engine issue. Neither candidate has passed these checks yet.

# Decisions before the UI master plan

2026-12-15 · [Baseline](2026-12-15-ui-design-baseline.md) · [Evidence register](2026-12-15-ui-document-index.md)

## 1. Precedence and conflicts

| Earlier evidence | Disposition | Evidence to use |
|---|---|---|
| 11-09 Plan 7b Guild Night, GDD 06 §4 | Keep the dark bar and number legibility. Light wood replaces the dark page. Check every contrast pair again. | 12-14-pixel-ui-design §§2,7 |
| Persistent panels in 12-14-pixel-ui | Only the map switches to A then B. The selected town in the gallery is illustrative. PC left positioning is a review direction. | 12-15-world-map-decision, Reading the mockups |
| GDD 08 WPF remote quotes and immediate week advancement | Historical behavior. Do not leak fresh prices or advance on selection. Resolve when a committed order advances time separately. | Pixel design §2, map decision action table, GDD 08 open items |
| 12-15-godot-vs-tauri §7 and STACK.ko.md Svelte trial | User brief §3 confirms Svelte 5 for UI expansion. TanStack Virtual remains under consideration for long ledgers. Preserve validation issues. Web constraints continue on the web target. | 12-15-steam-client-evidence, all three sections |
| 11-11-ui-assets revision and Docs/assets/asset-worklist §6 | Historical 4x production and the new uniform pixel look can coexist only after visual inspection. The old zero counts and empty-assets README are stale. | Manifest, present.json and disk agree on 151 available paths. See inventory. |
| 11-22-tag-tiles vs 11-11-ui-assets deferred tag work | Use implemented tag mapping. Check markers with missing textures. Code fallback does not imply delivery. | web/src/map/hex_layout.ts and hex_draw.ts, tag_tiles.test.ts |
| November Plans 3/4 vs December Plans 3/4 | Keep the month and title. Banking totals prove neither local counter availability nor UI implementation. Gate records for the finance documents cover documents only. | d32552d 12-14-plan4-execution §§3–5, .superpowers/sdd/plan4m/gate-report.md |
| GDD/references/CHROMA_AWARDS_S2.md Dates, Hard requirements | Contest snapshot dated Nov 4. Preserve tool logs and submission constraints separately. Recheck official terms before submission. No new rule verification here. | Docs/assets/asset-log.md disclosure section, 12-14-pixel-ui-design §2 |

## 2. Evidence to prepare without reopening approved decisions

1. Pin the chosen engine revision. For each screen list read data, player action, eligibility, refusal and authoritative outcome. Confirm whether Pixel §5 E1–E4 exist on that revision (remove pending order, route costs, saved quotes, market history). Leave missing information unknown. Never substitute live remote values.
2. Trace a single product from local offer through preview, queued order, week close, partial fill or refusal, receipt, inventory and cash. Check duplicate goods orders and separate currencies. Define how to correlate outcomes before promising a receipt. See 12-14-merchant-game-ux proposals 1–2 and the economic matrix §3.
3. Catalog settlement types and actual facilities before sizing the art workload. Verify map, building and keyboard entry reach the same state. Include no bank, closed market, unknown quote, no valid route and focus on exit. Sources GDD 06 §§2–5, 07 screen decisions and windows-scene/handover.md.
4. Review a map, town, order table and ledger at Korean and English text lengths. Mark pixel source, downsampled art, UI drawn by code, missing art and rights evidence separately. Check compact occlusion documented under Replacement pixel-art review. No new art or measurements in this study.
5. Keep overlay, focus, offline saves, DPI, input and quarter-close responsiveness as future product checks. A controller prompt requires a working action. No benchmark target can be inferred from the lab callbacks. See 12-15-steam-client-evidence and D:/FES-frame-lab/REPORT.ko.md limits.

## 3. Product choices for the next review

These alternatives are unapproved. Technical verification belongs to the team.

| Choice | Trade-off and evidence |
|---|---|
| Building shortcuts | Frequent local actions via keyboard or tabs versus scene-first navigation. Both must enforce location and eligibility. GDD 06 §4. |
| Variety of towns | Shared base scenes with regional layers versus distinct landmark towns. Derive quantity from the facility census. GDD 06 §5. |
| Artwork acceptance | Which 4x images survive alongside native grids, and how to handle outlines, animation and scale. Compare the hex sets and Art-v2 at actual size. Asset inventory. |
| Time and saves | When to commit travel and weekly orders, whether to carry web saves forward and whether camera context persists after reload. GDD 08 open items, Pixel §5. |
| PC release scope | Minimum display target, full controller/Deck launch support, Steam Cloud and optional accessibility controls. Retain basic keyboard and readable text. Steam evidence §§2–3. |

<a id="integration"></a>

## 4. Proposed integration checks before scheduling work

**Review status.** These are recommendations following the independent audit. No new platform, middleware, UI shortcut or release threshold has been approved. No application was built or exercised for this report.

### Establish the reference revision

The study compared the working files on 817874a with Plan 3 at f26bd28 and finance documents at d32552d. They are separate snapshots. Before assigning implementation, record a single integrated commit, its local changes, the step 14 review outcome, the request-board rule in effect and which A/B/C views exist. Reconcile against the actual web schemas and native responses. Keep unavailable commands out of acceptance claims.

### One bank interaction across entry points

The finance plan at d32552d (12-13-finance-ui, Tech Stack and file map) assumes framework-free TypeScript and a bank tab. The pixel plan also touches main.ts and shared UI. Recommended boundary for review: keep existing web panels, use a Svelte 5 counter for new bank interactions, and let any approved local shortcut open that same counter. The town selects the location and building. The counter owns transient form state. Rust checks eligibility, prices and settlement. A single owner should integrate shared navigation, purse and view-schema changes.

U1 needs the A2 sample, U2 the A6 private bank view, U3 B4 and U4 C4. Respect the Plan 3 approval dependency in 12-14-plan4-execution §§3–5. Compare building and shortcut paths at the same bank and week. Both should see the same balance, previewOrder result, refusal reason and single receipt. A remote selection or a town without a bank must never allow a local bank order. Recheck eligibility when the week or queue changes.

### Data and interaction checks

| Existing boundary | Proposed acceptance scenario |
|---|---|
| web/src/sim/types.ts map.nodes has identity, hierarchy and tags. requests covers a subset of facilities. | Verify the full site list with stable IDs, eligibility and closure reasons. Distinguish unknown data, an absent building and a closed service. Test zero, one and several production facilities. |
| web/src/map/map.ts MapScreen lacks a public camera snapshot and restore pair. | Enter from a panned and zoomed map, resize the window, then exit. Restore the prior map position within new bounds without issuing travel or advancing time. Test keyboard focus separately. |
| Pixel design §5 E1–E4, web/src/sim/types.ts market.quotes and sim/bridge.ts previewOrder | Check cancellation support before offering undo. Omit unquoted route costs, timestamp observations per save and use unknown for unvisited towns. Distinguish local observation history from complete market history. |
| web/src/ui/hud.ts L104–112 locks tabs and map tools. | If reading during computation is adopted, freeze commands and saves while allowing a clearly dated read-only snapshot. Apply the next week once. Test late responses, failure, retry and duplicate input. |

### Packaged Steam trial

Use the approved stack with representative terrain, a Svelte order form, Korean and English text and a large ledger. Compare normal weeks with 25→26 at 8,132 hexes, 1,580 settlements, 3,150 directed paths and up to 400 displayed caravans. Exercise a 7,218-event case with a player result beyond the first 16. Reconcile counts, rejected orders, partial fills and cash with the full log. Check focus and order quantity after refresh. Measure computation, transfer, rendering and input delay separately only when authorized.

Check offline startup, local save recovery, overlay open and close at idle and during settlement, controller focus and DPI changes. Record Windows, WebView2 and Steam versions. A lost receipt, duplicate order, corrupt save or inaccessible interaction blocks the affected flow. Log an unsupported overlay separately and resolve its release scope. Neither a particular Steam binding nor a fixed frame rate follows from the lab. See 12-15-steam-client-evidence and D:/FES-frame-lab/REPORT.ko.md.

## 5. Remaining product choice

Choose whether manual saves with pending orders should be temporarily blocked with an explanation or preserve the entire queue. The existing free-mode path does neither. Specify the intended player-facing subset of the 26 commands without direct UI before estimating screens.

[39 commands](2026-12-15-ui-command-audit.md) · [Settlement and recovery](2026-12-15-ui-order-recovery.md)

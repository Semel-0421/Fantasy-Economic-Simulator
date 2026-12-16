# Delivery packages and command coverage

[Master plan](2026-12-15-ui-masterplan.md) · [39 source mappings](../research/2026-12-15-ui-command-audit.md) · [Accounting and recovery](../research/2026-12-15-ui-order-recovery.md) · [Economic systems](../research/2026-12-15-ui-system-matrix.md)

Revision 4 · 2026-12-15. The user approved the command split subject to scenario coverage, the pending-save restriction and the verification stages in the [evidence check](../research/2026-12-15-ui-rev2-evidence-check.md). [UI-M0](2026-12-15-ui-m0.md) remains open. Implementation requires separate approval.

## 1. Scope ledger

| Stage | Approved scope | Command keys | Exit evidence |
|---|---|---|---|
| UI-M2 | Preserve 2 | BuyGoods, SellGoods | Dated receipt reconciles quantity and payment currency. |
| UI-M3 | Preserve 5 | Travel, ConsignGoods, WithdrawConsignment, TakeRequest, SetFacilityRequests | Reconcile actual arrival, custody, due dates and final posting state. |
| UI-M4 | Preserve 6 | BuyBond, BuyLicense, BuyTradeLicense, BuyShare, SellShare, SetDisclosure | Check issuers, holdings, authorizations and control of the reporting company. |
| UI-M4 | Candidate 4 | BankTransfer, Exchange, TakeLoan, RepayLoan | Resolve the bank, amount, currency pair, balances, fees and rejection reason against the accepted Plan 4 model. |
| UI-M4 | Candidate 6 | MoveCargo, MoveFacilityCash, SetFacilityControl, BuyFacility, ExpandFacility, RepurposeFacility | Confirm ownership, eligible site, available cash, recipe, capacity and resulting balances. |
| Later | Defer 6 | Bid, SellBond, BuyShortLicence, SellShort, CoverShort, FoundCompany | Revisit when price discovery, collateral and company control have defined views. |
| Later | Defer 6 | JoinGuild, MoveGuildHallCargo, BuyPlot, SellPlot, BuyShip, SellShip | Revisit when ownership, storage and docking constraints can be shown before confirmation. |
| Later | Defer 4 | Lobby, BuildRoad, BuyVentureShare, SellVentureShare | Revisit after jurisdiction and venture reporting are specified. |

The 13 existing paths remain available while checks are phased. The 10 candidates cover funding, moving goods and operating a site. The other 16 remain in the engine. Do not remove existing functionality, including scenario-specific actions outside this list. Reconcile each new Plan 4 command separately when its schema lands. Never infer player contracts from NPC-only Plan 3 work. The UI-M3 SetFacilityRequests switch in web/src/ui/requests.ts 88–93 controls postings only. It does not authorize UI-M4 ownership, staffing or production changes.

Record all 13 paths before replacement and repeat the 2/5/6 groups at M2/M3/M4. Evaluate the 10 candidates without committing to delivery. For each scenario preserve start, dialogs, objectives, results and return (web/src/main.ts). Compare data/scenarios/*.ron with engine/fes-sim/tests/scenario_s*.rs at the accepted revision.

- S1 uses BuyGoods, SellGoods and Travel with protection choices. Preserve direct acceptContract outside the 39 keys and automatic delivery (§5).
- S2 uses BuyShare, SellShare and BuyBond. Weeks 12 and 15 suggest selling bonds in s2_shares_and_bonds.ron. The NetProfit goals and scenario_s2.rs do not require SellBond, and web/src/ui/finance.ts offers bond purchases only. Keep SellBond deferred. Flag the wording for Planner resolution before declaring coverage. Escalate any required scope change to the user. Week 20 also leaves the asset ambiguous. See [proposed text for all three events](2026-12-15-ui-m0-handoff.md) §4.
- S3 uses BuyGoods, Travel, SellGoods, BuyTradeLicense and BuyLicense. Verify the international licence before departure and the destination licence for solith_jewellery before sale. Keep licences_anywhere specific to the scenario.

## 2. Ownership and interfaces

Paths below identify current integration points. A desktop package, Svelte components and additional views are future work. Request and response responsibilities are proposed semantics. Freeze the concrete transport format only after checking the chosen engine revision.

| Owner | Boundary and inputs | Required output and consumer |
|---|---|---|
| Engine | engine/fes-sim/src/views.rs, preview.rs, simulation.rs. Read the chosen session, actor, week, location and queue. | Local facilities and eligibility, preview, actual results, settlement currency and save compatibility. Never let the client recompute authority or prices. |
| Platform | web/src/sim/bridge.ts, protocol.ts, host.ts and engine/fes-wasm/src/lib.rs. One desktop worker owns the mutable simulation. | Same player operations across web and PC. Read static geography once per world. Deliver a versioned batch for changed views, compact moving paths and a report reference. Fetch long histories by range. |
| Shell | web/src/main.ts and ui/hud.ts. Own navigation, selection, focus, session replacement and pending state. | Publish a coherent week to all panels. Keep text input, selection and scroll on a non-destructive refresh. Reject late results from a previous world. |
| Map and town | web/src/map/map.ts, camera.ts, hex_draw.ts and caravans.ts. Read geometry, focus, visible routes and local building IDs. | One target ID for map, labels and accessible lists. Preserve world position independently of screen pixels. Keep route illustration independent from travel timing. |
| Counters | web/src/ui/market.ts, travel.ts, requests.ts, finance.ts, purse.ts and reports.ts. The proposed Svelte adapter owns form drafts only. | A single submission path for each service. Use the same bank balance, authority and refusal for building and shortcut. No parallel queue in a UI store. |
| Saves | web/src/save/store.ts and ui/turn.ts. Use the same committed week for game state, slot metadata and known observations. | Keep prior valid saves intact on failure. Reopen a slot without future quotes or pending commands from another session. |

**Preview boundary.** In web/src/sim/host.ts 45–52 both paths use preview_queued. The simple preview answers eligibility, while main.ts 169 already uses previewOrder for the market. Require explicit evidence for unit price, currency, payment source and costs in monetary confirmations. The current detail schema at sim/types.ts 284–295 does not guarantee every fee. Show unavailable information as unknown and disable commitment when cost cannot be bounded. See UI-M0 §3.

**Purchase consent.** Bind the limit, currency and permitted funding sources to the intent. Before consuming opening protection or moving funds, calculate the final debit using settlement rules. With other checks passing, a limit of 30 permits 30 and refuses 31 with cash, deposits, cargo and protection unchanged.

**Manual save.** Allow only while idle in a mode that supports saving. Block while acknowledgment is uncertain, orders are queued or a week is advancing. Explain how to return and explicitly advance once status is known. Restart from the last durable slot without automatic advance or replay. Mark later unsaved progress unconfirmed. Loading clears the queue (pipeline.rs, notify_loaded).

### Finance handoff

Read `d32552d:Docs/superpowers/plans/2026-12-14-plan4-execution.md` §§3–5 and the companion 12-13-finance-ui plan. Require the applicable Plan 3 step 14 review before integrated Plan 4 work. U1 may review A2’s sample only as a layout. U2 depends on A6, U3 on B4, U4 on C4. A money card is read-only. Hold commands whose eligibility or preview is missing. Preserve the original finance plan until its owner approves adapting the framework-free bank tab to a local Svelte counter.

## 3. Handoff checklist for each implementation package

- [ ] **UI-M0 · Source check.** Use [handoff §1](2026-12-15-ui-m0-handoff.md) for P2, its data and save versions. Check the 39 commands and separate scenario actions against that tree. Record any deviations and keep Plan 3 integration separate.
- [ ] **UI-M1 · Bridges.** Send identical M0 cases through web/tests/bridge.test.ts and a native driver. Keep one route and order form. Cover both previews, reversed licence replies, consent, save blocking and recovery. Reject old sessions. In the current timeline check an existing reference before queue revision. Return recorded status for identical retries, reject changed content and refresh stale previews for new intents. Distinguish double clicks from deliberate repeats, including lost replies, close and reload. No full bank or facility UI required.
- [ ] **UI-M2 · Town.** Repeat through the real order UI and ledger in web/tests/map.test.ts and web/tests/e2e/ui.test.ts. Check remote selection, absent services, keyboard, pointer, cancellation, focus after resize and changed location. Synthetic 5+5 → 3+0 shows A paying 30, B zero, C separately refused, closing at 3 units and 70 coins. Separately exhaust stock with A on the engine path. Match B’s CommandRejected to its reference, reason and zero movement. Repeat at M3.
- [ ] **UI-M3 · Settlement.** Repeat via travel, ledger and save screens with web/tests/save.test.ts and requests.test.ts. Selling 3 of 5 leaves 2. Track consignment custody and count payments and fees once. Fail a read after 25→26 and activate twice more. Require one commit and week 26 in engine, UI and receipt. Resolve lost replies before retry. Retry only saving after autosave failure. Reject a late 26 write after 27. Restore A without B-only observations or B’s revised quote for the same town. Check quote age 3→0, price, week, grade, side, currency and remote data leakage.
- [ ] **UI-M4 · Management.** Align engine/fes-sim/tests/web_fixtures.rs with web/tests/types.test.ts for the agreed views. In one quarter compare opening and closing cash by actor and currency with operating, investing, financing and unclassified flows. Check direct trade separately from consignment settlement, pledged stock and loan repayment. Never replace missing cost or a null warning with zero or false.
- [ ] **UI-M5 · Product.** Record build, runtime versions, locale, input method, viewport, scale and asset set per result. Proposed PC checks include 1280×720, 1280×800 and 1920×1080 with 100%, 125% and 150% scaling where supported. Keep the web narrow layout regression separate. Only advertise devices actually checked. The 200% art comparison tests sampling and fallback digits only. Record it separately from supported configurations.

### Evidence limits and stop conditions

Use the trial protocol in [open decisions §4](../research/2026-12-15-ui-open-decisions.md#integration). The earlier 8,132 hexes, 1,580 settlements and 3,150 directed routes establish the reference workload. The 400 caravan cap is visual only. Preserve every player outcome even beyond the first 16 events. The week 25→26 close and a 7,218-event load are separate scenarios. Direct WebGL2 callback rates cannot certify PixiJS, Svelte or Steam performance. Run new performance measurements only on explicit request. No golden comparisons in investigation work.

If identity, money, save recovery or accessible control fails, hold the affected flow and record the exact reproduction. A missing optional integration can be deferred by its owner with an accurate release claim. Keep the previous web path and valid slots available. Do not overwrite incompatible data or use another renderer without a separate decision.

## 4. Ownership and verification record

Claude as Planner reviews each dependency and issues bounded implementation tasks. The Builder assigns a single writer to each shared file, adds a failing behavior check first, confirms failure, makes the minimal change and reruns the focused check. Reuse unchanged evidence. Reserve broad gates for the appropriate stage. Attach exact paths, revision, commands, output, deviations, unverified items and next owner in `.superpowers/sdd/ui-masterplan/task-N-report.md`. Copilot checks each commit batch and the pre-push range under [shared rules](../agent-rules.md). Push requires the user's separate approval.

This draft is planning work only. No runtime test, implementation commit, launch, account action, benchmark or asset delivery is recorded. After approval, split each package into testable changes with named paths and owners before editing code.

## 5. UI-M0 initial evidence · checked statically

| Case | Input in this checkout | Check after integration |
|---|---|---|
| Guided trade | data/scenarios/s1_first_venture.ron, seed 11, 500 coins, 20 playable weeks after 33 warmup weeks. Start at k0n0r0c1v2, inspect produce and travel to k0n0r0c1. | Show the protected opening condition only when active. The first-sale objective uses NetProfit(1). The 1,000 net-profit objective is separate. Keep the engine verdict even if receipt proceeds are positive. |
| Delivery | S1, one offer per run at k0n0r0c1 or fallback week 3. Warning at k0n0r0 or fallback week 6. No teleport or remote stock. | Accept an open funded offer at player week 15. Refuse new acceptance at 16. An accepted order delivers automatically through week 16 when stationary at k0n0r0c0 with 6 hand_tools. Outstanding orders expire at 17. Compare actual payment to the promised 1,600. |
| Free trade | data/free/map_nodes.csv and map_routes.csv. aur_n1_r1_c1_v1 ⇄ aur_n1_r1_c1 has one base week in each direction. The city has international_bank=1. grain appears in goods.csv. | Use grain only when locally offered and affordable. Check current route conditions and actual services before displaying them. The village tag, blank bank flag and base price do not prove service absence or stock. Select the second currency and limited-service case from the integrated run. |

Record the free-play seed and actual start. Verify an unserved market separately. Place known player events at positions 17, 201 and 7,218 and reconcile references, quantities, refusals and money with the full report. The experimental sample of 16 and the HUD slice of 200 do not limit player records.

These sources are candidates on the shared working tree. Recheck the data revision and record actual availability before closing M0. No seed was simulated here.

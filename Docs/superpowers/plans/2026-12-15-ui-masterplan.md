# Fantasy Economic Simulator · Steam PC UI, gameplay and art master plan

> Revision 4 · 2026-12-15. The user approved the scope, pending-save rule and verification approach in §4. Implementation, production and release remain separate decisions.

[UI-M0 detailed plan](2026-12-15-ui-m0.md) · [Cursor and Antigravity review](../research/2026-12-15-ui-masterplan-dual-review.md)

**Revision 4.** [Review](../research/2026-12-15-ui-m0-rev3-review.md) · [Audit](../research/2026-12-15-ui-m0-rev3-audit.md) · [Handoff](2026-12-15-ui-m0-handoff.md). Compare against P2 only, distinguish completed weeks from recoverable saves and separate stale submissions, blocked previews and execution-time refusals. These refinements await review.

**Goal** — Let a merchant decide what to buy, where to go and what to do after a disappointing sale. At every step the player should be able to explain what they knew, what they committed, what changed and when they can act again.

**Architecture** — Rust owns simulation facts and validation. The web Worker and desktop worker expose equivalent player operations. PixiJS draws the shared world and town. HTML owns text, focus, orders and tables. Svelte components expand the existing TypeScript UI one counter at a time.

**Approved technology** — Native Rust, Tauri 2, TypeScript/Vite, PixiJS 8 with WebGL2, Svelte 5, HTML/CSS, asynchronous weekly calculation, batched binary transfer and selective updates. TanStack Virtual remains a candidate for long histories.

**Spec** — [Approved baseline](../research/2026-12-15-ui-design-baseline.md) · [Map decision](../specs/2026-12-15-world-map-decision.md) · [Player journeys](2026-12-15-ui-player-journeys.md) · [Art direction](2026-12-15-ui-art-direction.md) · [Delivery and command coverage](2026-12-15-ui-delivery.md)

## 1. First playable experience

The first review follows one crate from an offer to a receipt. The next follows it to another town. A third asks whether the merchant should keep trading, invest in capacity or borrow. These are successive playtests of one economy. They use actual available goods and routes. Naru and Solhang are examples, never mandatory seed values.

| Moment | Decision | What the player sees |
|---|---|---|
| Find a market | Enter here or inspect a destination? | A wide map shows location and routes. Selecting another town opens ledger B. A price last seen three weeks ago remains three weeks old on reopening. |
| Commit capital | Can I afford the cargo and still travel? | Local stock, spendable balance, capacity and pending commitments share the same week. If travel cost is unavailable, show the unknown cost and avoid a profit estimate. |
| Wait for settlement | Was it accepted? | Show pending confirmation until the engine acknowledges the order. After close show the requested and filled quantities, actual payment, currency and refusal reason if applicable. |
| Recover | What about the unsold balance? | For a five-unit sale filled for three, two remain if there was no other movement. Offer only supported actions such as holding, consignment or preparing travel. |
| Expand | Is the obstacle supply, transport or liquidity? | Compare input shortages, capacity, outstanding obligations and realized cash movements. Separate firm assets from personal funds. |

## 2. Global constraints and review focus

- Preserve the approved Market Day B look, bright medieval fantasy trade and a consistent pixel style. Keep map A → ledger B, local building entry and prior map position on exit. Remote towns show only the last observed price with age. No remote stock, demand or predicted profit.
- Share onboarding through local purchase and receipt. Free play then offers an open trade choice. Scenario 1 hands control back to its existing travel, protected sale and delivery objectives. Keep the web client, language catalogs, trigger timing and permissions intact. No in-game AI or network calls.
- Keep the Chroma submission path and the Steam product separate. Carry the art provenance ledger forward. Recheck submission terms only when preparing a submission. No judge-only flow or assumption that an entry was submitted.

| Failure to catch | Owning stage and observable check |
|---|---|
| Stale preview after a licence or another order | UI-M1. Revalidate against the new queue. Preview alone changes no settled balance. |
| Remote selection leaks current stock or changes time | UI-M2. Inspect an unvisited destination by mouse and keyboard. Location, week and observed prices stay unchanged. |
| Duplicate confirmation, partial fill, no fill or refusal | Define identity at UI-M0, exercise it at UI-M1, verify two local purchases at UI-M2 and repeat across travel and reload at UI-M3. |
| Restore or recover | UI-M1 checks the bridge. UI-M3 repeats through the interface. No cross-slot observations, duplicate advance or replay of unsaved orders. |
| Different currencies and missing sites | UI-M4. No combined nominal total, fabricated zero or actionable bank at an unserved town. |

## 3. Proposed delivery order

UI-M numbers belong to this plan. They are independent of Plan 4 milestone numbers. Milestones express dependencies, not calendar estimates. A sample can support layout review. Only the real engine path can close a gameplay check.

### UI-M0 · Agree on the playable boundary

- [x] Record the scope, save and verification decisions in §4.
- [ ] Confirm the accepted revision and data separately from the study snapshot. Reconcile the 39 commands and separate scenario actions before replacing entry paths.
- [ ] Confirm the local field case, the scenario branch and the minimum art set. Assign ownership for submission identity, observation history, pending saves and recovery.
- [ ] Record decisions and unresolved dependencies in §6 of UI-M0. Separate what can be planned from what can be built. A missing bank view holds the bank package only.

### UI-M1 · Establish desktop and data feasibility

- [ ] Use a minimal packaged desktop trial with a real PixiJS route layer and one Svelte order form. Compare the same observation and preview with the web bridge. Exercise offline startup, overlay focus and resizing. Keep the existing web client usable if desktop packaging fails.
- [ ] Run identical controlled requests on both bridges. Check reference reuse, reversed previews, the 30/31 spending boundary, stale writes, a lost advance reply and recovery after a failed read. Record any missing fields. UI-M0 §§3–5 define the expected results.

### UI-M2 · Complete one local trade

- [ ] Connect new game → map A → ledger B → current town → market → preview → queue → next week → receipt → cargo → prior map position. Test 5+5 → 3+0 separately as a display fixture. On the real engine preserve rejection when stock is exhausted. Limit art to the selected route and screens. Distinguish closed, absent and unknown services.
- [ ] Exit when a player can identify the price source, correct an input before committing, explain the result and return without losing location. Repeat without a pointer, with Korean and English labels, and with insufficient cash and no fill. Only then propose broad art production.

### UI-M3 · Close the inter-town trade loop

- [ ] Repeat the UI-M2 order checks across travel and free-mode reload. Verify arrival, sale, custody, delivery and dated prices. Scenario 1 must cover both early arrival and the week 3 fallback. Keep its offer, delivery city and engine profit objectives distinct.
- [ ] Exit with item and currency reconciliation, pending-order save proof, dated history and a reproducible recovery trace for week 25→26. Confirm that a failed update never silently advances the next week.

### UI-M4 · Add management without breaking trade

- [ ] Sequence independent branches for bank services, production, and corporate books. Start only those backed by the accepted engine views. Reuse the same town, order and result patterns. Keep unapproved player controls out of the shipped navigation.
- [ ] Exit when a player can distinguish lack of materials, lack of cash and lack of labor using evidence, inspect the relevant bank or owner and reconcile one quarter without mixing currencies or counting pledged goods twice. Missing measurements must remain visible as unknown.

### UI-M5 · Release readiness

- [ ] Repeat M2–M4 on a packaged build with release graphics and all approved inputs. Inspect offline startup, save integrity, focus after overlay changes, localization, accessibility, missing resources, art provenance and rollback to a compatible build. Compare functional results on the web client.
- [ ] Report release blockers, deferred features and untested configurations separately. Require no lost order, duplicated week, corrupted save or blocked core input in the accepted cases. Publish only through separate user authorization and the project release process.

## 4. Approved boundaries and remaining decisions

**Approved for planning.** Retain 13 paths, evaluate 10 candidates and defer 16 subject to scenario coverage. Keep next-week settlement and restrict manual saves as specified in UI-M0 §4. Verify both bridges at M1 and repeat on real screens at M2–M3. Approval covers evaluation of the ten candidates only.

| Decision due | Open proposal | Trade-off |
|---|---|---|
| UI-M1 | Start with separate PC saves. Design web import as an explicit copy only after compatibility review. | Saves remain isolated until a migration path is proven. Steam Cloud and controller/Deck release claims stay pending. |
| UI-M2 | Use local building entry with optional keyboard shortcuts to the same service. Keep global read-only ledgers accessible. Restore map position, then selection and focus when still valid. | Fewer repeated clicks without bypassing travel. Save-file camera persistence is optional. |
| UI-M2 | One modular town plus regional layers before unique landmarks. Compare native pixel and existing reduced artwork at actual size. | Approving the style sample before multiplying scenes limits rework. Decide exceptions per asset family. |

## 5. First handoff

[M0 review packet](2026-12-15-ui-m0-handoff.md) · Candidate baseline, proposed bridge exchanges and Scenario 2 wording. Acceptance remains open.

**Next handoff.** Attach the accepted version, applicable data, a reference exchange for each M1 case and the list of unavailable views. Use UI-M0 §6 to record which operations can proceed.

The accepted study remains the source for approved direction. This draft does not close the independent review, change the finance execution plan, assert a release date or grant implementation permission.

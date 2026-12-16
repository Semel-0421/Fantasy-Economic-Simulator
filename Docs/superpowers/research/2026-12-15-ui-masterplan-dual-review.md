# Steam PC master plan · Cursor and Antigravity review

2026-12-15 · [Master plan](../plans/2026-12-15-ui-masterplan.md) · [Journeys](../plans/2026-12-15-ui-player-journeys.md) · [Art](../plans/2026-12-15-ui-art-direction.md) · [Delivery](../plans/2026-12-15-ui-delivery.md)

**Decision.** The user endorsed the implementation direction. Both reviewers support continuing planning. Neither considered the full plan ready for implementation. Proceed with UI-M0 scope and contract work. Resolve the order contract before committing to the first playable milestone. The findings below are recommendations. This review does not amend the plan, approve individual scope choices or replace Planner and release review.

## 1. Independent verdicts

| Reviewer | Verdict | Principal concern |
|---|---|---|
| Cursor · J-9e193943 | Planning is coherent. Implementation is not ready. | Distinguish simple and detailed previews, retain zero fills, separate scenario objectives from gross receipts and align milestone checks. |
| Antigravity · J-0029e027 | Conditional planning pass. Hold implementation. | Missing order correlation, fallback timing, save ownership, integrated revision and ambiguous artwork scope. |

Both jobs ran concurrently and completed with exit code 0. They received identical line-numbered English texts of all four plans and extracts from seven source files. Neither saw the other response. Line references are to those English snapshots. Codex checked selected claims against working files on rust-port 817874a and local tracking reference d32552d. No independent Korean translation audit, execution, benchmark, packaging or art inspection was performed.

## 2. Joint findings and qualification

### A · Receipt identity and zero fills — resolve first

Master lines 35, 56 and Journeys 27–28 require distinguishable results. web/src/sim/host.ts 42–44 returns null after queueing. web/src/sim/types.ts 69,137 carries no stable order reference in GoodsTraded or CommandRejected. web/src/ui/reports.ts 27,95–100 skips zero fills, keeps the previous dated panel on an empty receipt list and replaces rows otherwise. web/src/main.ts 378 reports refusals separately. The issue concerns receipt attribution and history. General event loss is unproven.

**Recommendation.** Define submission identity and retry behavior at UI-M0. Verify them in UI-M1, show the local result in UI-M2 and repeat with a remote journey and reload in UI-M3. Submit two intentional five-unit buys, replay one acknowledgment and obtain three and zero units. Expect two results, three added units, two and five unfilled units respectively and no debit for the zero fill. A rejected third order gets its own reason. A quiet week keeps dated history separate.

### B · Shared onboarding and scenario-specific success

Both reviewers flagged a potential conflict in Master 28,56 and Journeys 19–22. The text requires a local purchase, not a mandatory local sale. Delivery 63–64 already distinguishes NetProfit(1) and the contract. The actionable gap is the handoff from the guide to the scenario objective. A week-3 fallback is intentional. Suppressing it would change the game.

**Check.** Follow data/scenarios/s1_first_venture.ron 6–26. Complete the local purchase at k0n0r0c1v2, present travel to k0n0r0c1, and let the engine determine first-sale profit. Gross proceeds and the 1.5× opening condition do not determine objective completion. Exercise both early arrival and week 3 without arrival. Verify one offer, no teleport or remote stock exposure, six hand_tools due at k0n0r0c0 by week 16, promised reward 1,600. Do not carry protected opening into free play.

## 3. Other findings and disposition

| Source | Codex assessment | Proposed check and owner |
|---|---|---|
| Cursor · Preview | Partly supported. host.ts 45–52 uses preview_queued for both calls. The simple response carries eligibility only. main.ts 169 already uses previewOrder for the market. types.ts 284–295 does not guarantee a fee breakdown for every counter. | UI-M1 platform and counter owners compare the projected amount, currency and refusal after a queued licence. Require detailed data only where the form promises it. Never synthesize missing fees. |
| Antigravity · Saves | Valid risk. pipeline.rs 78–79 clears the queue on load. ui/turn.ts 64–72 autosaves after advancement. A failed refresh alone does not prove a lost order. | UI-M0 decides pending-save policy and who persists observations. UI-M3 restores slots A/B and retries a failed read after advance without issuing another next. |
| Antigravity · Revisions | Delivery 37–41 already separates working tree, Plan 3 and finance documentation. A single integrated revision is still missing. The Plan 4 dependency affects the relevant bank work, not all map planning. | Planner records the integration revision and data version. Verify Plan 3 step 14 acceptance and A2/A6/B4/C4 for the respective U1–U4 work before claiming integration. |
| Antigravity · Art | Art 25,36 and Master 57 use different scopes of reachability. The 80 missing paths include six audio files. No evidence requires all 80 at UI-M2. | Art owner freezes IDs visible in one selected town and route, a stall, cart, gate, representative goods and receipt states. Record fallback and rights by ID. Expand after sample approval. |
| Cursor · Phase boundaries | SetFacilityRequests is a posting switch in requests.ts 88–93. Preserving it in UI-M3 does not require full UI-M4 facility control. Art 28 tests 200% sampling. Delivery 46 proposes product checks through 150%. | Identify the switch separately. Distinguish art sampling from supported display claims. Compare Korean and English digits and focus at each declared scale. |
| Cursor · Remote prices | types.ts 232 exposes stock and offer, while main.ts 342 requests the current node. The API creates a misuse risk. Visible leakage was not demonstrated. | In UI-M2, verify an unvisited destination remains unknown. Opening the route ledger must not refresh the recorded observation or show live stock. |

**Positive checks.** Cursor confirmed the 13 + 10 + 16 split. Antigravity confirmed queued previews. Both recognized the free-play-only autosave boundary. See the [command audit](2026-12-15-ui-command-audit.md) and [recovery cases](2026-12-15-ui-order-recovery.md) for supporting evidence. These are static findings. No product behavior passed a runtime test in this review.

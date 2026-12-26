# Revision 2 · Evidence check and proposed decisions

2026-12-15 · [Combined review](2026-12-15-ui-rev2-adversarial-review.md) · [Master](../plans/2026-12-15-ui-masterplan.md) · [M0](../plans/2026-12-15-ui-m0.md) · [Delivery](../plans/2026-12-15-ui-delivery.md) · [Journeys](../plans/2026-12-15-ui-player-journeys.md)

**Decision status.** Keep M0 open. The 7+7 entries track the original ranked findings in order. Cursor J-b9d96558 found insufficient evidence for M1 readiness and exit. Antigravity J-9ec58115 explicitly recommended withholding M1/M2 implementation approval. Attributing the same stop instruction to both overstates Cursor’s wording. Both treated the command split and save choice as open. These are recommendations for review, with no new approval.

## 1. What to change in the acceptance criteria

C and A refer to the ranks in the two original replies. M0 numbers refer to §5. Paths below are relative to the project root.

### C3 · A2 · M0 1–2 — submission and settlement

- **Separate the two tests.** M0 line 57 explicitly uses synthetic data. Use 5+5 → 3+0 to test presentation. A pays 30, B pays zero and the fixture closes with 3 units and 70 coins. C has a separate rejection reason. On the real path, if A exhausts available stock, B fails validation and emits CommandRejected. Show zero movement with a refusal reason. Do not require a successful zero-fill purchase event. See engine/fes-sim/src/commands/trade.rs 119–151, 175–191 and commands/mod.rs 133–156. A synthetic result cannot close master lines 45, 60.
- **Suggested order of checks.** Bind a reference to one user intent. For an active timeline look up a retry before checking a new submission’s queue revision. Identical replay returns the recorded status, changed content fails, an old session cannot write, and a new intent needs a fresh preview if its revision changed. Exercise double click, two deliberate orders, lost reply, retry after close and reload. Compare each echoed input reference and actual movement. web/src/sim/bridge.ts 35, 182–190 matches messages, while host.ts 42–44 returns null on queue.

### C4 · A3 · M0 4 — estimate and consent

The cost gap is real at the contract level. BuyGoods uses execution-time price and has no caller-approved ceiling. preview_queued simulates earlier orders. Revalidation alone does not compare against consent. No actual overcharge was demonstrated. See engine/fes-sim/src/commands/trade.rs 66–79, 139–180, preview.rs 159–205 and economy/settlement.rs 73–100.

Propose a binding ceiling for purchases, with currency and permitted funding sources. Quote the final debit using the same settlement calculation before any opening authorization or deposit movement. With sufficient funds and all other checks passing, allow 30 against a cap of 30 and refuse 31 without changing cash, deposits, cargo or protection. If the ceiling is unavailable block confirmation. Reverse licence preview responses both ways. Retain the current revision with no settled balance change.

### C1, C2, C7 · A1, A5 · M0 5, 9 — recovery

| Case | Proposed pass condition |
|---|---|
| Read failure after 25→26 | Two more activations during recovery yield one commit total. Engine, UI and receipt all show 26. A lost advance reply requires authoritative status before retry. |
| Save delay | Reject a late week 26 write after 27 has saved. If the worker died, identify the last durable slot and mark later progress unconfirmed. Never promise recovery of unsaved state. |
| Pending policy, recommended | Allow idle manual save. Block while acknowledgment is uncertain, queued or advancing. Explain return and explicit advance. Restart reads the last durable slot. No automatic advance or replay. If persistence is chosen, separately require ordered exactly-once restoration. |
| Observation isolation | Keep age 3→0. Also restore A without a town known only to B. Separately revisit the same town in B at a changed price. Compare A’s original price, week, grade, side and currency. Inspect ledger payloads for remote stock, demand or forecast leakage after a week. |

Journeys 40–42 already covers B-only observations and separate save errors. Reuse those cases. web/src/main.ts 364–404 refreshes before recording trades and unlocks in finally. A failed read can therefore skip receipt recording. web/src/ui/turn.ts 64–72 separates free autosave failure. engine/fes-sim/src/pipeline.rs 79 clears the queue on load. This is a risk analysis, with no fault injection performed.

### C5, C6 · A6, A7 · M0 2, 3, 7, 8 — player actions and coverage

- **Scenario 1.** Compare early arrival and week 3 fallback with one offer per run, no teleport or remote inventory. Preserve direct contract acceptance outside the 39 commands. An open, funded offer may be accepted at player week 15. New acceptance fails at 16. Already accepted delivery is automatic through week 16 when at the destination, stationary with six tools. An outstanding contract expires at 17. Check the route warning on arrival or fallback week 6 and actual payment separately from the promised 1,600. See data/scenarios/s1_first_venture.ron 19–35, engine/fes-sim/src/scenario/script.rs 169–193, 222–303, 461–472 and web/src/main.ts 294–301.
- **Preservation.** Check the 13 existing paths before replacement and again at M2/M3/M4 in groups of 2/5/6 (delivery 11–20). Include scenario start, offer, objectives, results and return. Record free-play seed and start, since engine/fes-sim/src/agents/player.rs 52–74 resolves configuration or a seeded village. F3 has international_bank=1 in data/free/map_nodes.csv. Use a separately verified unserved market for absence. For a 3/5 sale retain two units, transfer custody on consignment and count payment and fees only once.
- **Event evidence.** Sixteen is an experimental sample, 200 is the web HUD display slice and 7,218 is an observed weekly count. Insert known player results at positions 17, 201 and 7,218 in a proposed controlled case. Reconcile IDs, quantities, refusals and money against the complete report. Avoid requiring thousands of visible rows. See ui-design-baseline line 48, D:/FES-frame-lab/REPORT.ko.md line 62, web/src/ui/hud.ts 137–139 and engine/fes-wasm/src/lib.rs 149. Keep the seven art candidates, six audio gaps and 200% art comparison separate from product-scale checks.

## 2. A4 · M0 6 and §6 — release of dependent work

1. **User choices.** Recommend retaining 13, assessing 10 and deferring 16 subject to scenario coverage. Prefer the pending-save restriction above for the first version. Neither is approved here.
2. **Planner and platform.** Record accepted source and data versions, deviations, reference lifetime, cost rules, recovery responses and the minimum examples above. Block affected operations if unresolved. Keep finance dependencies local to the relevant bank work.
3. **Evidence split.** At M1 run the same requests against both bridges with a small test driver. Keep the single route and order form. At M2/M3 repeat through the actual ledger, travel and save UI. Full bank or facility screens are unnecessary for M1.

Static check against the two replies and local rust-port 817874a with concurrent changes. No builds, tests, plan edits or new external review.

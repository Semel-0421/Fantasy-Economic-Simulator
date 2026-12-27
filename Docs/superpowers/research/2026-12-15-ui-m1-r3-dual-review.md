# UI-M1 revision 3 · Adversarial review
2026-12-15 KST · Cursor J-6f7f155e (19:36:24) · Antigravity J-0458a898 (19:36:26)

Both reviewers independently received the same numbered English packet without tool access in the assignment. M = [M1](../plans/2026-12-15-ui-m1.md) 1–170, H = [handoff](../plans/2026-12-15-ui-m0-handoff.md) 27–66, local .superpowers/sdd/ui-masterplan/review.md 32–57, [M0](../plans/2026-12-15-ui-m0.md) 20,27,70,93,96–97 and [rules](../agent-rules.md) 64–70. References use English lines. The seven checks below follow the [revision 2 review](2026-12-15-ui-m1-r2-dual-review.md).
- EN SHA-256 3566BE644038F0627FACDD3071F8A1ECB7157E33A1EA94E0DBC8C01DC5E85D37
- KO SHA-256 861CD2EA013E2FB6BF6994A8727FE096E5678CC46D1704551A0B87B3C4DE5C28

## Decision
**Hold dispatch.** Antigravity found all seven previous issues closed and recommended review and dispatch subject to authorization. Cursor withheld both, citing two gaps. Codex recommends two focused clarifications before acceptance, plus a scenario probe. No technical disagreement remains on the five other requirements. Both jobs exited 0 and the packet matched on re-extraction. These are static findings only.

| Requirement | Cursor | Antigravity | Codex · evidence |
|---|---|---|---|
| Quarantine | Partial | Closed | Partial · M108–113,121. Ordinary load with idle W lacks a negative test. |
| Status under saturation | Closed | Closed | Closed · M123–124. Both pending combinations, before release and after drain. |
| Installed faults | Closed | Closed | Closed · M125–133,160–164. Distinct evidence per build. |
| Web regression | Closed | Closed | Closed · M27,161. Same ordinary purchase in separate launches. |
| B then A | Partial | Closed | Partial · M115, H62. Verify full identity again after the fork. |
| Retry | Closed | Closed | Closed · M54,107,116,163. New call ID and original intent. |
| Baseline | Closed | Closed | Closed · M33–48,165–166. No automatic exemption. |

## Proposed acceptance checks
1. **M111 · Accept the test gap.** “Recovery only” already implies fencing. A proven bypass cannot be inferred. With quarantine active and no unresolved W, reject ordinary load with proposed QUARANTINED. With unresolved W retain BUSY. In each case preserve the session, slot bytes, generation and write reference. Only explicit recovery may fence the old session, verify bytes and create a fresh session. Deliver a delayed old write and require SESSION_CHANGED.
2. **M115 · Accept the assertion, correct the example.** Cursor misread 12 as a week. H62 and the Korean plan specify price 12. Preserve the existing B then A test. After the separate revisit, restore the fork from bytes and confirm price 12. Discard live state and restore A again. Compare site, item, grade, side, currency, price 10 and observed turn 22 to the original A. Require age 0 and an unknown B-only town. A restored at price 10 but observed at 21 must fail even if the displayed price matches.

## Codex source cross-check
**Scenario path · M108–111,121 and H58.** P2 (ba1ca20abfc9ad6664bd706e105e860429e0345c) web/src/sim/host.ts 37–43 sends accept directly through engine/fes-wasm/src/lib.rs 130–131 to engine/fes-sim/src/simulation.rs 253–264. It can mutate scenario state without submit. The five quarantine probes omit this path. In a separate scenario fixture with an eligible offer, quarantine after an injected partial change. Reject direct acceptContract at the session boundary, preserving offer state and reserved funds. Keep the healthy repeat-acceptance control. A scenario cannot save. With no verified recovery slot, offer exit or an explicit fresh start after fencing, with no replay. This is a missing negative case, not an observed M1 failure.

**Status access · M113,124.** P2 web/src/sim/host.ts 90–104 chains requests on one promise and calls step synchronously at 40–41. Reusing this queue alone cannot demonstrate status reads while blocked. Hold the barrier after recording acceptance. Show that the status replies arrive before release and belong to the correct session. Never infer failedNoCommit from delayed delivery.

## Handoff
Correct the English article in M110 on the next edit. Scope the next review to §§6–7 and their Task 7 evidence. No implementation, build, test, benchmark, plan edit, commit or push. Planner acceptance and implementation authorization remain outstanding.

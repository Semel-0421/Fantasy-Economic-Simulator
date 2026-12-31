# UI-M1 revision 4 · Focused adversarial review
2026-12-15 KST · Cursor J-f8b5d83a (19:44:44) · Antigravity J-8525c95e (19:44:46)

## Review scope
The two reviewers received identical numbered English inputs and instructions to work independently without tools or edits. They assessed the [three remaining issues](2026-12-15-ui-m1-r3-dual-review.md) and Task 7 evidence. M refers to [M1](../plans/2026-12-15-ui-m1.md) lines 1–184 and H to the [handoff](../plans/2026-12-15-ui-m0-handoff.md) lines 27–66. All line numbers refer to English.
- EN SHA-256 0ACC72D4E168DBEC2F836554ABD9939E6FA4689639773DC14212EA212E6F6B4D
- KO SHA-256 9D06F4479854F7BE48B81B774EF27C37AEE384DC5DF1EC7E582E9F68EEBD4ECA
- [M0](../plans/2026-12-15-ui-m0.md) 20,27,70,93,96–97 · [Rules](../agent-rules.md) 64–70 · .superpowers/sdd/ui-masterplan/review.md 32–57
- P2 (ba1ca20abfc9ad6664bd706e105e860429e0345c) · web/src/sim/host.ts 31–44 · engine/fes-wasm/src/lib.rs 130–132 · engine/fes-sim/src/simulation.rs 253–264 · web/src/save/store.ts 4

## Decision
**All three planning issues closed.** Cursor, Antigravity and Codex found no remaining blocker in this scope. Both jobs exited 0. The input packet matched on re-extraction. Move revision 4 to Planner review. Within this scope the plan is technically ready for dispatch after authorization. Planner acceptance and an implementation brief remain outstanding. No further revision is recommended solely for these issues.

| Case | Cursor | Antigravity | Codex · required Task 7 evidence |
|---|---|---|---|
| Quarantined load | Closed | Closed | Closed · M170 · ui_recovery, save.test.ts |
| Fork identity | Closed | Closed | Closed · M171 · ui_journal, ui_recovery |
| Direct acceptance | Closed | Closed | Closed · M172 · ui_recovery, bridge.test.ts, parity.rs and installed IPC |

## Codex cross-check and future evidence
1. **M112–114,170 · H58–60.** During quarantine, ordinary load returns BUSY with W unresolved and QUARANTINED otherwise. Check the same session ID, quarantined state, slot bytes, generation and reference. Repeat immediately after W resolves. Explicit recovery fences the old writer and verifies saved bytes before publishing the new session. On failure remain quarantined. On success compare cash, cargo, receipts and turn, then deliver the old write and require SESSION_CHANGED with no slot change.
2. **M119–120,171 · H62.** P2 has three manual slots. Use manual1 for A, manual2 for B and manual3 for the fork. Discard live state before each restore. B then A retain price 10 observed at turn 22, aged 3 and 0. The fork shows price 12 for the same key. Reload A and compare site, item, grade, side, currency, price 10, observation turn 22, age 0 and the unknown B-only town. Changing only the comparison input to turn 21 must fail. This tests the comparator without corrupting a save.
3. **M115,126–127,172.** The P2 accept path bypasses submit. Codex additionally inspected engine/fes-sim/src/scenario/script.rs 222–239 and stats/journal.rs 471–481 under the same source root. Repeated acceptance returns early. A zero reward moves no money. Use an eligible funded open contract with positive reward R and no other flows. Record changes to household cash and contract cash at the buyer account node. The first healthy call gives (−R, +R), the repeat (0, 0). After quarantine, a direct call must yield QUARANTINED before script entry with unchanged offer and (0, 0). Capture both Worker and installed native IPC traces. These are proposed observations, not runtime results.

## Nonblocking notes and handoff
- Cursor · M170 summarizes M113–114. Keep all invariants and failed verification cases. Reopening the original B after the fork is an optional extra check. M177–178 purchase evidence cannot satisfy M172.
- Antigravity · M99 requires storage of the observation turn. M120 does not explicitly check the updated turn on the fork. Record the actual revisit turn alongside price 12. Use the proposed M129 driver web/tests/e2e/m1-native.ts and M131–133 procedure for a separate direct-call trace under M172. Keep test-only and release evidence separate per M176.
- Static review only. Tasks 0–7 remain unstarted. This review does not certify other milestones or runtime behavior. No plan or source edits, builds, tests, benchmarks, commits or pushes.

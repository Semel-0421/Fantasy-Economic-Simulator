# UI-M1 revision 2 · Adversarial re-review
2026-12-15 KST · Cursor J-d6de7d8a (19:26:57) / Antigravity J-ece1a302 (19:26:59)
Both reviewers received identical English excerpts and six issue groups from the [first review](2026-12-15-ui-m1-dual-review.md). No tools or edits were requested from them. M = [M1](../plans/2026-12-15-ui-m1.md) 1–152, H = [M0 handoff](../plans/2026-12-15-ui-m0-handoff.md) 27–66, P = local .superpowers/sdd/ui-masterplan/review.md 32–57. Line numbers refer to English.
- EN SHA-256 FB432C431D06303C6535AB8895C38F31037931048C186FE89D370F4F58D86568
- KO SHA-256 5319C3C54FD14FDB4C93EFC8C20EB8DB798C39B3BC0CA51D0068AE13FA5B1B65

**Decision.** Ready for Planner review. Hold technical dispatch. Cursor withheld acceptance, Antigravity recommended minor edits. Both withheld dispatch even assuming later authorization. Codex confirms P34–46 are specified, with unresolved recovery and verification details. Both jobs completed successfully. The English packet matched on re-extraction.

## Coverage of earlier findings
| Group | Cursor | Antigravity | Codex and evidence |
|---|---|---|---|
| G1 Installed journey | Closed | Partial | Partial · M115–119,129,145–149. Define how installed faults are triggered. |
| G2 Purchase ceiling | Closed | Closed | Closed · M82–87,138. Reprice after acceptance and separate funding changes. |
| G3 Dates | Closed | Closed | Closed · M58–74,109,129. Four boundary cases and durable turn. |
| G4 Persistence | Closed | Closed | Partial against broader M0 · M96–97,110–111 cover future quotes and S2. See B below. |
| G5 Faults | Partial | Partial | Partial · M106–109,117–121. Fence writes and keep status readable. |
| G6 Sequence | Partial | Closed | Closed · M27,31–46,148,150 and shared rules §4. |

## Disposition of all six reviewer findings
1. **Cursor 1 + Antigravity 1 · Accept, Task 4 first.** M106–110 blocks another N after a partial debit but leaves the full quarantine policy implicit. Reject submit, next, confirmQuoteDisplay, manual save and autosave while quarantined. Propose QUARANTINED. Allow status queries. Fence unresolved writes before verified recovery into a fresh session. A paused W still blocks ordinary load. Inject a partial debit, prove the good slot and generation unchanged, then match restored cash, cargo, receipts and turn to that slot.
2. **Antigravity 2 · Accept the test, Task 5.** M109,117–118 and H59 require readable status. A single saturated queue is possible, not prescribed. Pause W and saturate mutation capacity. Before releasing either, query saveStatus and advanceStatus for known references in the active session. Require correct status without admitting a rejected mutation. A separate read path is one option.
3. **Antigravity 3 · Accept the evidence gap, Tasks 5 and 7.** M119,145–149 can coexist. Identify the installed artifact, real IPC boundary, suppression point and reproducible trigger for each fault. Prefer external control. If a test-only package is needed, label the difference, verify release excludes fault controls and run the ordinary offline purchase on release separately. Never credit untested faults to release.
4. **Cursor 2 · Reject waiver.** [Shared rules](../agent-rules.md) §4 limits the fast commit check to staging and repository hygiene. Full tests and Clippy belong to the pre-push gate. Historical failures cannot establish a commit deadlock. Keep M33,46,148 triage and report any blocked full gate. M15 and M0 line 20 also state the disputed 13/10/16 counts.
5. **Cursor 3 · Clarify wording.** Replace “web fallback evidence” in M25 with “independent web Worker regression evidence” per M7,116,125,146,149. Compare identical inputs across two launches. No new in-session transport switch or embedded fallback is warranted.

## Additional Codex checks
- [M0](../plans/2026-12-15-ui-m0.md) 97, H62, M110–111. Explicitly reload B from bytes at 25 before reloading A. Require 10 aged 3 then 10 aged 0 for the same key. Test the revisit at 12 on a separate branch. An in-memory B display can hide a missing observation in the save. The S2 receipt check alone cannot expose this.
- P2 web/src/sim/bridge.ts 176–188 allocates per-call IDs. H31 and M52,105,146 imply logical comparison excluding the call ID. Repeat A with a new ID and the original revision after settlement. Return the original outcome. Change only K and require REF_CONFLICT. Verify two deliberate confirmations still produce two references (M0 93).

## Handoff
Revise §§1,6,7,9 before dispatch review. Keep fresh P2 data_hash, component inventory, actual loads, F1/F2, licence order, IPC, display and Steam evidence pending execution. This static review grants no approval. No plan or source edits, builds, tests, benchmarks, commits or pushes.

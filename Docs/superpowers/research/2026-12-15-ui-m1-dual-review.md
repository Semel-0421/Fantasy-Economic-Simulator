# UI-M1 draft 1 · Independent review reconciliation
**Send to Planner for review. Hold implementation dispatch.** Cursor found it reviewable and Antigravity conditionally reviewable. Both withheld dispatch. Codex recommends tightening the evidence required by Tasks 0–7. No new product decisions, Planner acceptance or implementation authorization are recorded here.

## Scope and evidence
2026-12-15 KST · Cursor C1–C5 (J-55024ce6, 19:16:55) and Antigravity A1–A5 (J-6a65f925, 19:16:56) independently reviewed the same numbered English extracts without repository tools. Both jobs exited 0. The packet matched the files again after review. References below use English line numbers.
- M [M1](../plans/2026-12-15-ui-m1.md) 1–127 · SHA-256 2D2F6C98B8912D63E3331D9243CFDCCEB541FF5FDA96077F2FEF69DD44EA8A07
- H [M0 handoff](../plans/2026-12-15-ui-m0-handoff.md) 27–66 · P `.superpowers/sdd/ui-masterplan/review.md` 32–57
- Codex also checked [M0](../plans/2026-12-15-ui-m0.md) 70, selected Korean M1 clauses and P2 sources via git show (ba1ca20abfc9ad6664bd706e105e860429e0345c). No runtime checks. C1–C4 and A1–A3 were rated high, C5 and A4–A5 medium by their authors.

## Planner criteria
All three are specified at the level P34–46 asks for. Antigravity's reading holds. Cursor's concern about P36 is useful for integration, but M29–42 names the base, path, six failures and accepted Plan 3 step 14 as the forward target. P36 does not demand a future SHA today. M79–84 provides Rust-owned ui.merchant_history v1, empty if absent, unchanged stats.history v17 and growth checks before M2. M69–73 specifies a failing Rust cap test first, queue enforcement and 39-key parity. All remain unexecuted here.

## Findings and proposed acceptance evidence
### 1 · C1 + A2 + A5 · Accept the installed journey gap (M5,23,49,97–107,118–124)
Separate drivers and startup logs can miss the real bridge. Task 5 should specify payloads and packaged frontend, data and fonts. Task 7 should trace offline route inspection and local purchase through native-port.ts, Tauri IPC and the native worker. Compare decoded bytes, seed 9007199254740993, negative i64, decimal control strings, typed errors, advanceStatus and saveStatus with the web Worker. P2 web/src/sim/types.ts 1–4 and bridge.ts 178–194 use numbers and message errors.
Drop the submit reply after acceptance in a live session. Retry the same envelope, advance once, verify one debit, cargo delta and one receipt. Separately drop the advance reply, query status and recover the batch. Exercise WebGL2 loss, keyboard focus and save access in both builds. Reject C1's unconditional settlement after process death. H60 and M93 permit only verified durable recovery with no replay.

### 2 · A1 + C5 · Clarify an existing guard (M69–73,116 and H46–47)
Queue one unit at 30 with K=30. Keep the unchanged success control. Raise final debit to 31 after acceptance. Require one LIMIT_EXCEEDED outcome before opening authorization, with no order-caused cash, deposit, reserve, cargo, stock or protection changes. Vary currency and permission separately for FUNDING_CHANGED. H47 already requests a changed quote. Allow rejection during validation or application. See engine/fes-sim/src/commands/mod.rs 133–156 and trade.rs 139–180.

### 3 · C2 · Add date vectors, retain the schema (M54–63,115 and H45,50)
Free play, execution → receipt year/week → current year/week after close.
- 0 → 1/1 → 1/2
- 12 → 1/13 → 1/14
- 25 → 1/26 → 1/27
- 51 → 1/52 → 2/1

M60 resolves H50. Compare formatted execution dates, never require the displayed week number to differ from closeTurn. Both can equal 26. Save metadata follows the durable snapshot. See engine/fes-sim/src/simulation.rs 44–58 and web/src/ui/turn.ts 11–28,64–74.

### 4 · C3 + A5 · Join the reload checks (M79–83,90–93,117 and H33,61–62)
Restore a saved receipt through a new session S2. Compare its full contents and count with the journal, then reject reuse of its reference. In the notebook case, observe 10 at turn 22 in slot A. At 25 in B without a revisit show 10 aged 3. Revisit at 12 in B. Restore A at 10 aged 0 and hide B-only towns. Retain M0 line 70's unknown treatment for future observations. Flag the anomaly and prevent reuse as valid data. Malformed sections still fail.

### 5 · C4 + A3 · Verify fault boundaries (M88–100 and H56–60)
M91 already requires quarantine. Inject partial debit and forbid a fresh N. Require proof of unchanged state including cash, cargo, clock and receipts for failedNoCommit. Unknown holds the lock. A full channel returning BUSY must admit no request. Two extra clicks after one acceptance produce one commit.
M92 already requires atomic publication. Delay W at generation 8, turn 25. One option is to fence submit, advance and load until publication while allowing status reads. Verify one IndexedDB transaction and a native record containing metadata and bytes together. Crash before replacement restores 8, after durable replacement restores 9. Never mix generations. Check lost W acknowledgment and stale snapshot separately. P2 web/src/save/store.ts 72–86 writes the raw value.

### 6 · A4 + C5 · Separate task evidence (M25–50,63–70,77,88,98,113–124)
Task 0 compares names and causes, including new failures, against six historical tests at 2366fcd and 81 P2 Clippy diagnostics. Track build.rs and input_reach.rs compilation separately. Escalate changes or blocked checks. Task 1 owns codec and time vectors, 2 uses an in-memory outcome recorder, 3 persists, 4 owns session recovery and turn.ts, 5 compares transports, 6 exercises the UI and 7 reconciles baseline evidence and installed traces. Reuse valid results under Docs/superpowers/agent-rules.md 59,72. Pin the accepted step 14 SHA before rebasing and recheck schemas there.

## Handoff
Recommended next edit covers the six groups above in both M1 documents before dispatch review. Keep fresh data_hash, section inventory, negative loads, F1/F2/F3, S1–S4, L, dependency pins, runtime and overlay evidence open where applicable (P48–56, M30,84,104,123). Measure journal bytes at 0/100/1000 receipts before M2. Track rights per asset separately. No plan edits, engine or web changes, build, test, benchmark, commit or push in this review.

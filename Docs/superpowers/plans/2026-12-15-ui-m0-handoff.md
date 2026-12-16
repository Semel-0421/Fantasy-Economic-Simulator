# UI-M0 · Integration and contract review packet

2026-12-15 · [M0 §6](2026-12-15-ui-m0.md) · [Master §4](2026-12-15-ui-masterplan.md) · [Delivery](2026-12-15-ui-delivery.md) · [Art](2026-12-15-ui-art-direction.md)

**Revision 4 · review draft.** [Findings](../research/2026-12-15-ui-m0-rev3-review.md) · [Audit](../research/2026-12-15-ui-m0-rev3-audit.md). The scope and manual save policy are approved. The rules below select one expected outcome per case for Planner review. Proposed message names, retention and failure policies are not implemented.

## 1. Which version to reproduce

| Reference | Evidence and disposition |
|---|---|
| rust-port 3278c87 | Documentation advanced since 817874a. Committed engine, web and data are unchanged. HEAD has 11 warm-up weeks in First Venture and no previewOrder in host.ts. Shared edits use 33 weeks and previewOrder. Neither is the reference below. |
| P2 · ba1ca20abfc9ad6664bd706e105e860429e0345c | Sole reference for the proposed M1 comparison. Use its engine, web and data together with no local patches. S1 seed 11, 500 coins, 33 warm-up weeks. Record any implementation delta against this base separately. Integration acceptance remains pending. |
| Plan 3 · f26bd28 → 3a72d14 | Separate comparison only. The latter is step 14a with state share unset. Confirm full step 14 acceptance before dependent finance integration. Recheck S1 opening funds and S3 stock on any migration. |

**P2 trees** · engine 30c6c25ecede084cd9f43ca12d42e394127ba92c · web deb7a9a2cbeeaa92d5d47756a4d976588800f985 · data ea7c9fcac8388683f784ad8f2687c7bb9133b11c

**Compatibility · C4/A3.** For the reference round trip use a fresh P2 free-play save, outer format 2, stats.history 17. Capture the engine data_hash and section key/version list from that run. Git tree IDs cannot supply them. Require the matching definitions and successful component loads in a temporary world before swapping. Reject incompatible inputs without modifying either the live session or the slot. M1 must separately version any new UI journal or slot metadata. No automatic import of older or web slots.

**Negative cases.** Isolate wrong data_hash, a corrupt section and unsupported statistics version 18. At 3278c87 the writer uses 3 by default or 6 with bond evidence. The shared files write 16. Plan 3 at 3a72d14 uses 18–21. The local v16 reader rejects 17. P2 has a reader for v16 archive periods but whole-save migration remains unverified. P2 paths: engine/fes-save/src/lib.rs 9–11, engine/fes-sim/src/simulation.rs 134–222, stats/save.rs 20,95,116–119 and stats/save/journal_archive.rs 300–305.

**Comparison method.** Read commit contents with git ls-tree and git cat-file --batch. Normalize CRLF only. Count .ts, .rs, .csv and .ron in web/src/{sim,ui,save,i18n/scenario}, web/src/main.ts, engine/fes-sim/src/{commands/trade.rs,preview.rs,scenario,simulation.rs}, engine/{fes-wasm,fes-save}/src and data/{free,fullscale,scenarios}. Ignore generated sim/pkg declarations. Include untracked files such as web/src/ui/reports.ts. A wider comparison of nonignored files in engine, web/src and data finds 590 of 600 committed files identical to codex/plan2-complete plus one local probe. This does not compare build dependencies or establish runtime equivalence.

Differences under engine/fes-sim include src/agents/{credit/secured,merchants/bankrupt,merchants/system/carriage_tests}, src/economy/{settlement,settlement/charges}, src/stats/{disclosure_tests,save,save/journal_archive} and tests/{consignment_bills,requests_lookup_timing}, all .rs. Local only: tests/local_pricing_snapshot_probe.rs. Recheck settlement and save behavior on the selected tree. Use the actual engine data_hash and component versions for save compatibility, never a Git tree identifier.

**Finance hold.** In the Plan 3 worktree, .superpowers/sdd/plan3/task-14-report.md and review.md R-81/R-82 do not establish final acceptance of step 14. The later accepted revision is needed for dependent Plan 4 integration per d32552d:Docs/superpowers/plans/2026-12-14-plan4-execution.md §§3–5. Do not substitute 10fae3e or block independent map review.

## 2. Proposed bridge contract for M1

**Boundary.** web/src/sim/protocol.ts and host.ts 37–59 currently use per-call IDs, return null for queue, and route both previews through preview_queued. web/src/sim/types.ts 36–37 and 284–295 lack consent and durable references. The following notation describes decoded values on both bridges, independent of binary layout. Each row inherits its stated context. Codes are proposed, localized by the client.

**Identity · C2/A2.** Reject stale sessions before lookup. Within one session, reserve one reference per user confirmation. Compare actor, week, site, queue revision, command, item, side, quantity, maximum debit, currency and permitted sources. Any change under A, including only the cap, returns REF_CONFLICT without mutation. Identical retry precedes revision checks and returns the recorded status even after settlement. Unknown status permits only a retry of the same envelope.

**Lifecycle.** Preview errors consume no reference. A stale first submission records a final refusal outside the queue. A re-quote requires a new intent and reference. A queued failure produces a terminal receipt. Persist terminal receipts by branch and week for the playable history. Retain request responses for the live session. On reload issue a new session and fork the saved history. receipt(S2,A) returns A only if the snapshot contains it. Disallow new writes reusing inherited references. Old writes return SESSION_CHANGED. Measure journal growth before accepting retention.

**Controlled purchase P.** Free play, session S, player P1 at X, week 25, queue revision 0. Cash 100 in currency C, no fees or other flows. Good 7 costs 10 per unit with stock 3 and sufficient capacity. D is BuyGoods(good=7, quantity=5, pay_from_deposit=false). K is maximum total debit 30, currency C, cash only. Values are test inputs independent of actual map IDs. Each alternative starts fresh unless stated.

| Request | Expected response | Failing case and invariant |
|---|---|---|
| previewOrder(S,25,0,D) | eligible, projected 3/5, unit 10 C, debit 30 C, cash, revision 0 | Unknown mandatory fee → COST_UNKNOWN, disable submission. Settled purse remains 100. |
| queue(S,25,0,A,D,K) | accepted(A,1), one queued, cash 100 | Double click or lost reply → status(S,A), replay same envelope if needed. A with quantity 4 → REF_CONFLICT. |
| Q1 · queue(S,25,0,B,D,K) after A | STALE_REVISION, status(S,B) confirms refusal | No second queue entry or cash change. |
| Q2 · previewOrder(S,25,1,D) after A | No stock, disable submission | No B receipt. In a separate forced queue fixture that reaches execution with no stock, require CommandRejected and zero additional movement. |
| Q3 · fresh stock 10, cash 100, each cap 50 | Queue A at 0, preview again at 1, confirm with new B at 1, close at revision 2 | Two fills of 5, debit 100 C, cash 0, cargo +10. |
| Q4 · repeat Q3 with cash 70 | A fills 5, B fills 2 with sufficient room | Debit 50 + 20, cash 0. The cash constraint reduces B. The ceiling never reduces units. |
| next(S,25,1,N) after A only | committed(N,26), receipt(A,26,X,7,buy,5,3,30,C), cash 70, cargo +3 | Replaying A returns its terminal outcome. A stale session after reload → SESSION_CHANGED. Never match by product and price alone. |
| Settlement boundary, separate input | One unit at 30 C with K succeeds | One unit at 31 C → LIMIT_EXCEEDED before mutation. Changed currency or unauthorized deposit → FUNDING_CHANGED. No cash, deposit, cargo or opening-protection changes. |
| Q5 · five available at 10, cash 100, K=30 | Calculate feasible units before the cap. Five cost 50 → LIMIT_EXCEEDED. Four at 10 also fail. | No partial debit or protection change. If the preview already exceeds the limit, block submission. Test the engine guard independently with a controlled changed quote. |
| L · previewOrder(S,25,0,SellGoods(7,1)) → queue BuyLicense(7) → previewOrder(S,25,1,SellGoods(7,1)) | At a valid issuing seat, with one unit, a funded bid, sufficient licence funds and no other barrier, require licence denial at 0 and eligibility at 1. | Deliver 0→1 and 1→0. Only 1 enables submission. Neither preview changes settled cash. Remove the bid as a negative control. |

Receipt fields above are reference, closing week, site, item, side, requested units, filled units, actual payment and currency. Add outcome, reason if available, actual funding split, and a link to the original lot for consignment. Distinguish pre-submit errors from queued refusals. Keep the M0 3+0 display example separate. For a controlled queue where the second command reaches validation after exhaustion, expect CommandRejected with zero movement. See engine/fes-sim/src/commands/{trade.rs,mod.rs}.

## 3. Recovery and observation examples

| Request or fault | Required outcome |
|---|---|
| next(S,25,1,N) and advanceStatus(S,N) | At most one commit per session and starting week. Bind N to the week and revision. Identical replay reads pending, committed(26) or failedNoCommit. Refuse changed input. A different N while pending is BUSY, after close STALE_WEEK. Only failedNoCommit fences the old attempt and allows a new N for 25. Unknown status never triggers another advance. |
| batch(S,26) fails, two more clicks | One committed advance. Publish views, receipt and engine week 26 together. Retrieve receipt A by reference even if omitted from visible events. |
| manualSave(S,slotA,snapshot25,expectedGen=8,saveRef=W) | Free play idle → saved(W,9,25). Unconfirmed order, queued, advancing, synchronizing or unresolved slot write → BUSY with reason for a new request. Scenario → MODE_FORBIDDEN. Validate the current immutable snapshot, active session and slot generation atomically at publication. |
| Lost save acknowledgment · saveStatus(S,W) | Query status even while busy. Return pending, saved(W,9,25) or failedNoWrite. Same W and identical payload returns the prior result before any generation check. A changed snapshot, slot or generation with W → REF_CONFLICT. New W2 with generation 8 after 9 → STALE_SLOT. A delayed snapshot25 after advance → STALE_SNAPSHOT even if the generation still matches. |
| Crash after 26 commits, before autosave succeeds | Current 26, last durable 25. Never label 26 as saved. Store the write reference and generation with the slot in one transaction. If the worker dies or status cannot be recovered, fence old writes and inspect durable metadata. Restore only a verified save without replay. Never infer failure from a lost reply. |
| load(slotA) | Fresh session. Check FORMAT_VERSION, data_hash and compatible components before replacement. Reject corrupt or incompatible data without replacing the active world or slot. |
| ledger(X,7,standard,buy,C) | After confirmation at week 22 save A with price 10. Save B at 25 without revisiting → 10 aged 3. Reload A → exact key, price 10, observed week 22, age 0. A town visited only in B is unknown. Separately revisit in B at 12 and verify A still holds 10 at 22. No live remote demand, inventory or profit fields. |

**Observation · C5/A5.** Rust issues a token T for a local price bound to session, site, week, item, grade, side, currency, price and view revision. After rendering, confirmQuoteDisplay(S,T) → observed(T,22). Same token retries have no new effect. Reject new stale confirmations after travel, load or advance. No quote means retain the previous dated observation. Remote and background reads never confirm.

**Ordering.** Serialize confirmations already sent before the snapshot or advance. Require a definitive outcome before proceeding. A quote first displayed after the autosave snapshot belongs to the next save. Drop an old-week confirmation delayed beyond the boundary without changing the notebook. Current references: web/src/main.ts 328–404, ui/turn.ts 64–76, save/store.ts 72–86.

## 4. Scenario 2 · proposed copy without SellBond

[Player journeys §M4](2026-12-15-ui-player-journeys.md) owns the proposed wording for weeks 9, 12, 15, 17 and 20. The previous three-line draft is superseded. Keep SellBond deferred and preserve the 22-week scenario. At event execution use issuer −1 face value, integer 8% and the available budget. For face 100 and budget 5, verify an upper bound of 5 and show the actual transfer. A later purchase cannot earn the past coupon.

**Localization.** For every changed English RON key, match Korean and 19 other non-English catalogues. Preserve event IDs, triggers, placeholders and financial effects. Test actual receipts with holdings before and after the event and check NetProfit(500) and NetProfit(1000) separately.

Sources: data/scenarios/s2_shares_and_bonds.ron, web/src/i18n/scenario/catalogues.ts, engine/fes-sim/src/scenario/{mod.rs 92–96,script.rs 547–572,statement.rs 215–232}. No localization files were edited.

## 5. Review record

- [x] Static P2 comparison · All 39 Rust PlayerCommand variants match the web playerCommandSchema keys and both delivery tables. host.ts separates contract acceptance from queue. Scenario 3 retains licences_anywhere. The five English Scenario 2 event texts each occur in 20 translation files. This confirms key coverage only.
- [x] Builder · Pin P2 for comparison. C1/C2/A2/A4 → §2, C3/A1 → §3, C4/A3 → §1, C5/A5 → §§3–4. All are planning checks awaiting review.
- [x] UX candidate · F1 aur_n1_r1_c1_v1 ↔ aur_n1_r1_c1, grain if affordable. Scenario 1 uses k0n0r0c1v2 → k0n0r0c1 and produce. Use the seven art appendix candidates for F1 only where applicable. Label produce with text if no cleared matching icon exists.
- [ ] Platform · For direct acceptContract(S,order), repeat a lost acknowledgment without a second reservation. Reconcile against the contract state before retry. Keep financial orders on the queue. Check receipt counts, save size and page access over the agreed play horizon before accepting retention.
- [ ] Planner · Record accepted source and data, local exceptions and the decision on §4. Reconcile scenario actions on that tree.
- [ ] Platform and Planner · Accept or amend §§2–3, including retention, quote visibility and save compatibility. Record message and schema versions before M1. Check actual receipts against the examples after implementation authorization.
- [ ] UX and art · Verify actual start, route, camera, visible IDs, rights and substitutions on the accepted reference. Leave production and release gates separate.

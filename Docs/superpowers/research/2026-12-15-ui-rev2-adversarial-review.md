# Steam PC · Revision 2 adversarial review

2026-12-15 · [Master plan](../plans/2026-12-15-ui-masterplan.md) · [UI-M0](../plans/2026-12-15-ui-m0.md) · [Delivery](../plans/2026-12-15-ui-delivery.md) · [Journeys](../plans/2026-12-15-ui-player-journeys.md) · [First review](2026-12-15-ui-masterplan-dual-review.md)

**Joint conclusion.** Continue planning with M0 open. The nine earlier checks have owners and stages but no runtime evidence. Both reviewers found ways to pass individual checks despite broken behavior. The approved direction stands. The fourteen findings overlap and describe potential failures. They do not establish fourteen product defects.

**Method.** Concurrent independent read-only jobs started at 15:58:00 and 15:58:01 KST, both exit 0. Both received the same numbered English master (94 lines), M0 (99 lines) and delivery lines 1–36. They were asked to find counterexamples using only that packet. Codex cross-checked the working files on rust-port 817874a with local changes. Line numbers refer to English files at review time. No translation review by the external agents, runtime test, benchmark, approval or plan edit.

## 1. Cursor · J-b9d96558

**Verdict.** Mapping the earlier findings does not prove readiness. Cursor distinguishes unresolved proposals from contradictions. Codex dispositions follow in reviewer order.

1. **Repeated advance · M0 67–73, 85.** Accept. After a failed read, activate advance twice more during recovery. Require exactly one commit and week 26 in engine, view and receipt. A deliberate new action after recovery may advance normally.
2. **Quote integrity · M0 61–63, 85.** Accept. Save the original observed price and full key. In a separate revisit case change the price in B. Restoring A must reproduce A’s value even if both displayed ages would be valid.
3. **Reference and cash · M0 47–57, 81–82.** Partial. Feed identical reference inputs to each bridge and verify the engine echoes them. Separate independent runs need no identical random IDs. In the controlled example, settled cash stays 100 until settlement, then 70 with three units. A different ID alone cannot prove a duplicate intent.
4. **Preview race · M0 52, 84.** Accept. Reverse reply order in both directions around a licence submission. Retain the current queue revision or disable confirmation. The preview alone must leave settled cash unchanged.
5. **Journey exclusions · M0 38, 54, 83, master 26.** Accept. Check location and hidden remote inventory after the week 3 offer, including subsequent arrival. Selling three of five must leave two absent other movements. Handing those two to a consignee creates no sale proceeds.
6. **Preservation · delivery 20, master 49, 60–61.** Partial. Inventory each of the 13 existing paths and separate scenario actions. Check availability on the existing client before replacement and again when its replacement ships. Requiring every M3/M4 feature on a new M2 screen would expand scope.
7. **Save decision · M0 62, 85, 95, 99.** Accept the missing test matrix. M0 already requires scope decisions. A pending owner cannot count as a decision. For the selected policy specify idle, awaiting acknowledgment, queued, committed and interrupted restart cases with expected slot, queue count and balance.

## 2. Antigravity · J-9ec58115

**Verdict.** Keep M0 open and withhold M1/M2 implementation approval. The following dispositions are Codex’s assessment of all seven findings in reviewer order.

1. **Save isolation and recovery · M0 61–70, 85.** Accept with qualification. A global cache can pass the age 3 → 0 test. Journeys 40–42 already adds a B-only town and separate save failure. Require both tests. Restore A and require the B-only quote to be unknown. Drop the advance reply after 25→26, recover at 26, then delay a failed save retry until 27 and verify it cannot overwrite the newer slot.
2. **Identity and revision · M0 52–54, 81, 84, 96.** Accept. A double click can generate two valid IDs. Require one submission until the user deliberately starts another. Reject a new submission against an outdated queue revision. An identical retry after close returns the old outcome without executing again. After restoring another timeline, ignore delayed replies and distinguish a genuinely new identical order.
3. **Spending limit · M0 47, 52, delivery 35.** Conditional risk. web/src/sim/types.ts 284–295 describes projections. It does not establish unlimited costs or a guaranteed ceiling. Define what is binding for each command. With a confirmed cap of 30, a proposed debit of 31 must never post without renewed consent. Disable commitment when required costs cannot be bounded.
4. **M0 exit · M0 15, 94–99, master 49–56.** Strengthen the existing accepted-version requirement. Record reproducible inputs and the minimum request, response, error and recovery examples for both bridges. An unresolved outcome affecting M1 blocks that operation. A clean shared checkout is unnecessary.
5. **Ledger B · M0 61, 89.** Accept. Inspect the payload as well as the display. After a week, reopen by keyboard and pointer. Check grade, side and currency independently. Remote stock, demand and predicted profit must be absent and observation dates unchanged.
6. **Pending saves and cases · M0 26–39, 62.** Partial. Explicit player advancement remains possible, so a deadlock is unproven. Explain how to return, settle and save. Record the actual F1 start and route, check F3 currency separation at M4, and check the S4 warning on arrival or week 6 plus the week 16 deadline against engine results. See data/scenarios/s1_first_venture.ron 24–35.
7. **Consignment and scale · M0 54, 82, 85, 87–88.** Add a sale of 3 out of 5 followed by consignment of 2. Check custody, proceeds and fees once per settlement. At 7,218 events verify every player receipt, separately from quarter close. Cross-reference the art appendix for fallback digits, focus and audio classification. No new performance threshold or production batch is approved.

## 3. Integrated priorities and limits

- **Before M0 exit.** User decisions on the 13/10/16 proposal and pending saves remain open. Planner and platform should pin the accepted inputs, submission identity, binding costs, observation snapshot and recovery rules before dependent M1 work. Require expected outcomes for the cases above, including how to distinguish an identical retry from a new submission.
- **M1.** Prior checks 1, 4 and the recovery part of 5 require bridge evidence. web/src/sim/host.ts 42–52 currently returns null on queue and uses preview_queued on both paths. engine/fes-sim/src/simulation.rs 88–90 queues commands and pipeline.rs 79 clears them on load. web/src/ui/turn.ts 64–72 saves after a free-mode advance. These facts motivate the checks without proving a runtime failure.
- **M2–M4.** Prior checks 2, 3, 7 and 9 cover local trades, journeys, sample art and ledger isolation. Repeat 5 across travel and slots. Check 8 spans M1–M4. For 6 require accepted dependencies only where used. Name an unserved town separately from F1’s bank city. Preserve dated old receipts with an explicit quiet-week label. Keep Cloud, Deck, art production and finance decisions separate.

# UI-M0 · Accuracy audit of the revision 3 review

2026-12-15 · [Review](2026-12-15-ui-m0-rev3-review.md) · [Handoff](../plans/2026-12-15-ui-m0-handoff.md) · [M0](../plans/2026-12-15-ui-m0.md)

**Verdict.** Keep M0 open. All ten ranked items correspond to the retrieved replies. The five findings from each reviewer overlap. Neither reviewer established the statistics version difference. Codex found it during source inspection. This supports a compatibility restriction when mixing snapshots. It does not require changing an otherwise self-contained candidate or supporting cross-version imports.

**Scope.** Read the original completed jobs Cursor J-d46f5788 and Antigravity J-67598693 again, including their unranked qualifications. Compared both report languages, the handoff and M0 with the rust-port 817874a working files and selected committed blobs at ba1ca20abfc9ad6664bd706e105e860429e0345c. No new reviewer, app run, build or save round trip. C and A identify the original rank.

## 1. Finding-by-finding audit

| ID | Assessment | Evidence or qualification |
|---|---|---|
| C1 | Correct with context | Handoff 33 in Korean specifies payment 100. In English the final amount was ambiguous. With no other flows, starting 100 minus 100 leaves zero. Exhaustion before submission and execution-time refusal are different cases. See trade.rs 114–127 and commands/mod.rs 145–153. |
| C2 | Proposed rule | M0 64 sets a ceiling. The equality fields and refusal of 4 × 10 against 30 are proposed checks. The current BuyGoods fields in web/src/sim/types.ts 36 supply no approved cap. No bypass was demonstrated. |
| C3 | Correctly qualified | Cursor proposed tying displayed commitment to slot durability. Codex instead separates simulation week and last successful save. web/src/ui/turn.ts 64–76 returns a completed report even when autosave fails. A delayed old buffer remains a proposed fault case. |
| C4 | Correct | The targeted 93-file match did not cover all engine code. Handoff 15–17 already disclosed a wider comparison and ten differences. The gap is baseline acceptance and compatibility, not an omitted comparison of every differing file. |
| C5 | Partial | M0 §5 already requires the observation key, price and week. Snapshot ordering and the coupon cutoff need explicit checks. The reviewer's final reservation on user approval conflicts with M0 3 and 107 and the user's approval. |
| A1 | Clarify attribution | Antigravity expects STALE_SLOT on retry with expected generation 8 after 9 is saved. The report proposes returning saved(9) for the identical W and rejecting a different write expecting 8. This refinement needs an explicit rule for W with changed content. Neither behavior exists in web/src/save/store.ts 72–86. |
| A2 | Clarify preconditions | A fresh reference after STALE_REVISION may succeed only if still eligible. In Handoff 33, A has exhausted stock. B must remain blocked. Use the separate stock-ten case to test successful retry after a new preview. Receipt lookup across reload is not permission to replay an old write. |
| A3 | Confirmed in one direction | The reviewer identified missing component rules. The measured distinction is a static source finding detailed below. No file corruption was observed. |
| A4 | Conditional | The 5+2 example requires stock, capacity, funds and no other flows. A licence alone does not ensure sale eligibility. SellGoods also checks cargo and bids in engine/fes-sim/src/commands/trade.rs 231–249. preview.rs 185–190 applies earlier queued commands. |
| A5 | Correct with count clarification | The proposed confirmation token is a design option. Each of the three original keys occurs in 20 non-English catalogues, including Korean. English is the source. Beyond Korean there are 19 additional translations to review. No new wording was applied. |

## 2. Evidence that changes the interpretation

- **Save direction.** Both use engine/fes-save/src/lib.rs 9–11 format 2 and stats.history. In engine/fes-sim/src/stats/save.rs 20,95,116–119 the candidate writes 17 and the local reader allows 1–16. simulation.rs 101,150,222 writes the statistics section, checks data_hash on load and reads statistics. A candidate save is rejected by the working reader at that check if reached. In reverse, the candidate's stats/save/journal_archive.rs 300–305 explicitly dispatches 8–16 to read_periods(r,false). Other requirements still apply. Neither universal incompatibility nor full reverse compatibility follows.
- **Scenario 2.** engine/fes-sim/src/scenario/mod.rs 92–96 and script.rs 547–572 use holdings at the scripted event after turn processing. For issuer −1, face 100 and available budget 5, the 8% calculation is limited to 5 before transfer. The actual transfer determines reported payment. statement.rs 215,232 values shares at market and bonds at face. Check the three keys for review_bonds, coupon_choice and closing against web/src/i18n/scenario/catalogues.ts. No evidence here guarantees a payment solely from the week number.
- **Residual findings.** Antigravity also raised retention, non-queue actions and valuation. The report covered all three. web/src/sim/bridge.ts 130–140 separates direct acceptance from queue. web/src/ui/finance.ts and main.ts 152,270 route financial orders through command handling. Storage growth and direct-accept duplicate protection remain unverified.

# Orders, settlement and recovery · evidence and proposals

2026-12-15 · [Command audit](2026-12-15-ui-command-audit.md) · [Original critique](2026-12-15-ui-adversarial-review.md) · [Integration](2026-12-15-ui-open-decisions.md#integration)

**Additional check before editing.** Antigravity reviewed supplied source excerpts after it could not locate the checkout. Codex checked the full command list and surrounding code on the working tree at 817874a. The second opinion rejected blanket claims about stale previews, visible remote-price leaks and automatic double advancement. The review covers source behavior only. All changes to game behavior below are unapproved recommendations.

## 1. What the source shows

| Boundary | Evidence and limitation |
|---|---|
| Preview and queue | web/src/sim/host.ts 42–52 maps both preview calls to preview_queued. engine/fes-sim/src/preview.rs 155–186 runs earlier orders first. The simple path returns a refusal, the detailed path also provides projections. A later change can invalidate an earlier result. UI refresh and engine simulation are separate. |
| Receipts | web/src/ui/reports.ts 24–45, 95–100 shows positive GoodsTraded fills and consignment events. No new receipt leaves the previous dated panel visible. New rows replace the old ones. CommandRejected is not a trade receipt. main.ts 370–380 forwards events to the HUD. The panel cannot prove log loss or durable history. |
| Money | engine/fes-sim/src/views.rs 129–140, 216–240 separates coins by continent, deposits by national bank and bonds by issuer. web/src/ui/purse.ts 20–23 and finance.ts 199 add nominal amounts without checking currency. Same-currency sums can be valid. Mixed units require attribution before comparison. |
| Quotes | web/src/main.ts 342 queries purse.node. engine/fes-wasm/src/lib.rs 237–251 accepts in-range node indices. web/src/sim/types.ts 232 has no observation week. No disclosure was shown in the ordinary refresh path. The integer shift alone is not proof of rounding loss because engine/fes-sim/src/economy/pricing/mod.rs 352–365 constructs price with Fx::from_int. |
| Manual save | web/src/ui/hud.ts 88–93,111 and main.ts 407–411 allow free-mode saves between turns. simulation.rs 88–117 in engine/fes-sim/src queues into ctx.commands but saves world sections and statistics. web/src/save/store.ts 72–76 stores no separate queue. simulation.rs 224 calls pipeline.rs 78–79, which explicitly clears commands. Pending orders therefore cannot round-trip on that path. |
| Autosave and errors | web/src/ui/turn.ts 64–72 advances once, then autosaves free play and reports a separate saveError. Scenarios cannot be saved. web/src/main.ts 366–403 catches refresh failures along with advance failures and restores input. A second click can request another week. The catch block makes no automatic second call. |

## 2. Proposed player-visible rules

- Give each accepted submission a stable reference within the save timeline. Carry it through preview revision, queue acknowledgment, execution and the receipt. A retry of the same submission must not create an extra order. Two intentional identical orders remain distinct. Recheck before confirmation if the location, week or queue changed. Show pending quantities separately from settled inventory.
- Label submitted, refused, unfilled, partially filled and filled outcomes. Reconcile requested units = filled + unfilled for a resolved one-week order. Keep carried quantities separate for multi-week contracts. A consignment moves custody first. Recognize sale proceeds only at settlement and avoid subtracting a fee twice. Preserve the dated prior receipt under history and mark a week without executions explicitly.
- Per account and currency reconcile closing minus opening cash to posted inflows minus outflows, including non-trade movements. Show issuer, bank, currency, principal, fees and actual payment account when evidenced. Unknown units stay unknown. Growth in the destination currency (main.ts 383–386) is not portfolio profit. A combined valuation needs a disclosed rate and date.
- Keep the approved remote display to observed price and age. Save the town, item, side, unit, price and observation week with the same slot snapshot. Only a local observation updates it. Reopening a ledger or querying a destination cannot change it. Restore unknown for absent or future observations. Never expose remote live stock, demand or projected profit. Keep historical saves intact on incompatible data (simulation.rs 150–155).
- Until queue persistence is supported, recommend blocking manual saves with pending orders and explaining why before leaving. Do not silently discard orders or advance time. If preserving orders is later approved, restore the queue in sequence and revalidate it. After advance succeeds, retry only failed snapshot reads or saves. When completion is uncertain, inspect the authoritative week before issuing another advance. Drop responses from a replaced session. Keep irreversible actions unavailable until the displayed week matches the engine.

## 3. Acceptance scenarios for later implementation · not run

| Input or fault | Required observation if adopted |
|---|---|
| Queue a licence and preview a sale, then change the queue | Earlier licence affects preview. Stale approval cannot be used. Preview leaves actual balances unchanged. |
| Two identical orders, one repeated acknowledgment, fills 3/5 and 0/5 | Two submissions, two attributable results, three units moved. A rejected third order has a reason. A quiet week shows no new trade. |
| Two banks with 100 units in different currencies, then travel | Separate balances and debt. No unlabeled 200 or fabricated gain. |
| Save A, observe another town three weeks later, save B, reload A | A cannot inherit B’s observation. Remote inspection does not change age. A queued manual save is visibly blocked under the proposed default. |
| Advance 25→26, fail a view request, retry and reopen an overlay | One advance, one set of receipts, week 26 restored with focus. Repeat separately with save failure, late response from a prior game, and a result outside the first 16 events. |

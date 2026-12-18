# V44 native 4-1 backend consultation: review and plan

[한국어](review-plan.ko.md) · 2026-12-18 · Claude Code (Planner) · no implementation

Reviewed: `Docs/superpowers/research/2026-12-18-v44-backend/README.ko.md` and `engine/fes-sim` at `origin/codex/v44-backend-plan` (ec92bf3). The optimization work is untouched. Source was **read only, nothing was run or reproduced**; the causes below are hypotheses.

## 0. Code facts

- Player commands are queued (`Simulation::queue`) and applied only in the Commands phase of `step()`. No apply-now API exists. `preview_queued` applies queued + new command, reads the result, then restores state.
- `BuyGoods`: unit price = current market price; total = filled × price. `SellGoods::bids` builds the bids; an empty list gives one message, "No funded buyer is bidding for this good here."
- Rejections are free English strings (`CommandResult::Error(String)`), no code or arguments.
- `GoodsTraded` carries one unit price, filled, requested, currency, turn. No IDs, fees, taxes, per-fill prices or wallet deltas.
- `MapView`: nodes (`id`, `key`, `name`, `level`, `parent`, `continent`, `tags`) and directed routes (`from`, `to`, `turns`, `terrain`). No coordinates.
- `Travel` pays everything at departure and fixes `arrival_turn`; there is no weekly choice, and trading is blocked while travelling. `TripQuote` exists but `try_quote` is internal.
- `views::exchange` lists shares only, and only where a bank branch exists.

## 1. Support table

✅ supported · 🟡 partial · ❌ missing · ❓ unchecked

**Priority 1: trade**

| # | Need | Now | Design decision | Module | Check |
|---|---|---|---|---|---|
| 1-1 | Repeat same-week trades, decoupled from time | ❌ | `apply_now` (validate, apply, receipt); queue non-empty behaviour; in-week price rule (D1) | `simulation.rs`, `commands/mod.rs`, `trade.rs` | two buys, buy-then-sell, save/restore |
| 1-2 | Partial fills, rejection, save right after | 🟡 | mid-week save contents | `simulation.rs` `save` | save mid-week, load, same result |
| 1-3 | Resale rejection cause | ❌ one message | section 2 | `resale.rs` | diagnostic table |
| 1-4 | Stable reject codes + args | ❌ | `RejectReason{code,args}`; keep old text | `commands/mod.rs`, `support.rs` | every `fail` has a code |
| 1-5 | Buyable stock vs cart vs sellable vs market price vs real bid | 🟡 | `views::trade_board(good)` incl. bid ladder | `views.rs`, `resale.rs` | view equals actual fill |
| 1-6 | Receipts: IDs, per-fill qty/price/currency, fee, tax, cost, net, wallet deltas | ❌ | `TradeReceipt`, saved; ID rule (D4) | `trade.rs`, `settlement.rs`, `stats` | cash diff = receipt sum |
| 1-8 | **Same-turn resale = purchase cancel (user, 12-18).** Anything bought this turn can always be cancelled for a full refund regardless of demand; other turns use the normal sale | ❌ same-turn resale is `SellGoods`: refused without demand, and dealer offer if it sells | `CancelPurchase{receipt}` tied to the original receipt: refund total and costs, restore market stock and cart load; the receipt records created lot ids, quantity and turn (D11, per receipt); cancel is allowed when the receipt's turn is the current turn | `trade.rs`, `cargo.rs`, `settlement.rs` | buy then cancel leaves cash, stock, cart, ledger as before; cancel refused next turn |
| 1-7 | Accounting identity, no change on reject, lost-reply replay | 🟡 reject is state-neutral by construction | request id (idempotency) + receipt lookup | same | resend creates no double charge |

**Priority 2: map and settlement**

| # | Need | Now | Decision | Check |
|---|---|---|---|---|
| 2-1 | Stable IDs, terrain, coordinates | 🟡 `key`, `terrain`, `tags`; `id` is an index; no coordinates | app persists `key`; coordinates later or keep sketch (D5) | same data hash gives same key↔id |
| 2-2 | Direction, base turns vs expected turns and fare | 🟡 | public read-only `views::trip_quote`; choosing a destination changes nothing | state hash unchanged after query |
| 2-3 | Weekly move/wait while travelling | ❌ | the README's goal (section 3, D3): design weekly legs of the departure-fixed model with cost attribution, abort refunds and encounters | step after design approval |
| 2-4 | Observation week of stale prices | ❌ | who stores it (D6) | no remote or NPC-private data in responses |
| 2-5 | Settlement entry list: market, bank branch, public facilities, availability and lock reason, ownership | ❌ | `views::settlement(node)`; check `places.rs` first (unread) | lock reasons share the reject-code scheme |

**Priority 3:** securities order state machine and reservations (❓ `securities.rs` unread, reuse receipt shape); money and date precision (coins are `i64`, so send decimal strings or `BigInt`, never `Number`); manual slots keep engine save + data hash + turn + ledger (`SaveHeader` has `format_version`, `data_hash`, `seed`, `turn`), compatibility policy per D7.

## 2. Resale rejection: hypotheses from the code (unverified)

`SellGoods` needs **all** of: C1 a wholesaler group at this node (a village may have none, and then only a fallback contract can bid); C2 dealer cash > 0; C3 `WholesaleBids` ready room > 0; C4 `consign_room` > 0; C5 `dealer_offer(price)` > 0; C6 `resale_room` > 0 (funded retail demand after competing stock; goods just bought may already cover it). The observed 10/10 refusal at Aurelia village 1 fits C1 or C6, both normal behaviour, not necessarily bugs.

Diagnostic plan (test harness, no engine edit): compute C1–C6 read-only for the 10 goods × (village 1, two cities) from the same seed. If all fail on C1, ask whether "villages cannot resell" is intended (D2). A city row that sells is the reproducible success; C1/C6 failures are the controls. Adding buyers or adjusting numbers is a separate decision.

### 2-R. Diagnostic result (step A done, 12-18)

Method: detached worktree at `ec92bf3` (`D:/cache/v44-diag`), `data/free` seed 1, release build, read-only test (`resale-diag.rs.txt`). Start turn 26, start node 18 (Aurelia Hamlet 1). Cash raised to 100,000 for the test. To read C3/C6 four items were made `pub` **in the scratch tree only**; no repository change.

- The 10 goods buyable at the start node match the README's IDs, and **all 10 refuse to resell**: reproduced.
- **C1 refuted:** all 7 nodes tested (3 villages, 3 cities, start hamlet) have one wholesaler with 13k–74k cash. C2, C4, C5 pass everywhere. Tier schedule refuted (`tier_due=true`).
- **C6 is the cause:** `resale_room` was 0 in nearly all ~60 cases; only one (good 117, price 112, village 1-1-2) had room 1 and sold. Buying good 4 at the start node for 10 consecutive weeks (turns 26–35) was refused every time.
- `RetailQueue` shows `units` (funded retail demand) mostly 0–14 while `ahead` (competing stock) is tens to thousands: there is no resale demand, or the shelves already cover it, in villages and cities alike. Field meanings are inferred from names; the body of `retail_queue_at` was not read.

**Conclusion:** no evidence of a bug; at the start there is almost no demand to resell into, which looks designed. On this result the user decided D2 (12-18): same turn is a purchase cancel (1-8), other turns the normal demand-based sale. Guidance when no demand exists comes from 1-4 and 1-5 (reject codes, real bid view).
**Limits:** one seed, turns 26–35, 7 nodes, one unit; measured at turn 26 / cash 100,000, not the README's turn 27 / cash 500.

## 3. Decisions and question review (12-18, checked against earlier decisions and source)

**Decided**
| ID | Content | Source |
|---|---|---|
| D2 | Same-turn resale is a purchase cancel, always allowed with full refund; other turns use the normal demand-based sale. Built as 1-8 | user 12-18 |
| D8 | Base commit `ec92bf3` (engine source = `c95b40f`), data `data/free` hash 14694245040191592437; local experiment results not assumed | user 12-18 |
| D11 | Purchase cancel is per receipt; it reverses only that receipt's cart lots, and only while the receipt's turn is the current turn | user 12-18 |

**Dropped from the questions** (already decided, or technical)
| ID | Why dropped | What the plan does |
|---|---|---|
| D1 in-week price | Market prices change only in the pipeline's repricing (`economy/pricing/reprice.rs`); trade commands never change them. Fixed in-week price is current behaviour, so keeping it is no rule change (AGENTS rule 14); it also fits D2's full refund | same price for same-week reorders; stock and load update at once |
| D3 weekly move/wait | The README states it as the goal; costs, refunds and allowed commands are asked of the backend | write a weekly travel design under priority 2 for plan approval; the earlier "not in 4-1" recommendation is withdrawn |
| D4 IDs and retention | technical | monotonic integer + request id (idempotency); keep for the slot's life |
| D5 coordinates | answer to the README's scope question: the data has none | no coordinates (sketch map), app persists `key` |
| D6 observation week | user decision 12-14 (pixel UI): other towns show only the last-seen quote and its age; engine-held known quotes are already engine item E3 | merge with E3; never send remote live quotes, stock or demand |
| D7 slot compatibility | load already rejects a data-hash mismatch (`simulation.rs` line 203); keeping saves across patches is a release-stage decision, not needed now | revisit at the priority 3 plan; keep rejecting until then |
| D9 fees and taxes | the README already asks for fee, tax, cost and net amounts | all in the receipt; NPC-private decisions excluded |
| D10 golden gate | holds either way once the plan states the re-record step; free-mode fixture runs never issue the new commands | run `fes-golden check` per engine step; if a new saved section changes the hash, re-record in that step and list it in the report |

**My readings** (change on objection)
- D1: same-week reorder price stays fixed, as now.
- D11: partial cancel allowed within the receipt's remaining quantity.
- D6: the 12-14 "last-seen quote" is backend-held (E3).
- Existing engine items: E1 (queued-order cancel) overlaps 1-8 and E2 (route cost quote) overlaps 2-2; merge them.

**Questions for the user now: none.**

## 4. Order

**Independent of the optimization:** A diagnostic harness (**done**, section 2-R); B reject-code table (doc); C view struct designs (doc); D receipt/ID/idempotency spec (after D4).
**After optimization merges (same files):** E `apply_now` (`simulation.rs`, `preview.rs`, which collides with `preview_scratch`); F `RejectReason` rollout; G `TradeReceipt` in saves (with `format_version` and D7); H securities after E and G.
**Sequence:** D8 (done) → A (done) → D2, D11 (done) → B, C, D → merge → E → F → G (with 1-8 purchase cancel) → settlement and map views, weekly travel design → H.

## 5. Minimal change plan (when built)

1. `RejectReason` beside the existing string; replace `fail(..)` calls incrementally.
2. `TradeReceipt` as an extra event; keep `GoodsTraded`.
3. `Simulation::apply_now(cmd, request_id)`, allowed only when the queue is empty so Commands-phase order is unchanged.
4. Three read-only views: `trade_board`, `trip_quote`, `settlement`.
5. Failing test first for each; the new views and receipts must not alter simulation state.

## 6. Gates and limits

Engine steps follow AGENTS rules 13–14; a hash change from a new saved section is re-recorded in that step and reported (section 3, D10). Benchmarks and investigative golden-hash comparisons are excluded as requested. No push; nothing committed.
Not read: the later half of `settle` (how several bid prices become the event's single price), `settlement.rs`, `securities.rs`, `places.rs`. The README's figures (seed 1, hashes, 55-step path) were quoted, not reproduced.

## 8. Codex review (73def0e) and further decisions (12-18)

**User decision**
| ID | Content |
|---|---|
| D12 | **No turning back while travelling (user, 12-18).** A departed trip runs to arrival; each week offers only move or wait. Intended game risk on trade journeys |

**Settled by the question review** (derived from existing decisions, not user questions)
- Cancel scope: D2 plus existing rules (sell only from the cart at the current market; no trading on the road). Goods moved to a warehouse and back in the same turn keep their lot ids and stay cancellable.
- No partial cancel: D11 (per receipt) means the whole receipt. The earlier partial-cancel reading is withdrawn, and with it the split of coins and deposit.
- Waiting has no extra cost or encounter: DEC-017 (fee once per trip), DEC-026 (one roll per trip).
- Toll: per DEC-014 (charged on entering), quote fixed and held at departure, paid on entry; the amount equals current behaviour. With D12 there is no refund path.
- Seller proceeds hold: the seller of a cancellable purchase cannot use those proceeds to pay for the player's sales that turn (mechanism guaranteeing D2).

**Codex points**
- Adopted: `try_quote` is already public (my error); sales emit one event per bid; corrected meaning of `RetailQueue.units/ahead` (conclusion unchanged); good 117 only passed validation; never expose raw `TripQuote` (destination prices); a new saved section changes hashes of runs that do not use it (state the re-record step); E1 is separate from 1-8; deposit-funded part returns to the deposit and the bank-run withdrawal record is restored; lot ids, shelf title restored in original order, all or nothing.
- Modified: six symbols were widened in the scratch tree (not four or five); Copilot gate steps no longer apply after 12-17.
- Rejected: locking the cart and staging actions until week close (the cancel scope above suffices); proportional split for partial cancel (none); deferring departure to the next week boundary (unneeded); turning-back design (D12).

**Optimization overlap** (checked): in `c95b40f..c0ec38c` only `economy/markets.rs` and `economy/markets/lots/*` touch the build areas. Only `CancelPurchase` waits for the opt2 merge; the rest can start now. The blanket "after merge" barrier in section 4 is withdrawn.

**Build order** (Codex's, adopted): reject codes (4) → receipts (3) → immediate apply (1) → purchase cancel (2, after opt2) → views (5, 6, 7) → known quotes (8) → weekly travel (9) → securities (10); wire format (11) schema now.
- Immediate apply runs after `begin_turn` (tax periods, currency refresh, quarter open, relocation; `pipeline.rs:220`): split the week into opening → player immediate commands → the rest. Order is preserved, so no rule change.
- Answers to Codex: the natural older-cargo sale control is test material for receipts (3). The first plan covers free mode only; scenarios get an unchanged-behaviour regression check, adoption is a separate milestone.

## 9. Codex re-review (3dfb834) (12-18)

Codex agrees with the direction and the order. Four additions go into the build plan. User decisions D2, D8, D11, D12 stand.

**9-1. Part of a receipt in a warehouse or on consignment** (derived from D2, D11)
- Cancel is accepted only when every lot of the receipt is in the cart at the market of purchase. If some are in a warehouse, reject with `RejectReason::ReceiptNotInCart`; moved back to the cart in the same turn they keep their lot ids and can be cancelled.
- Consigned units can be cancelled only after the consignment is withdrawn to the cart. If there is no withdraw command, consigning makes the receipt uncancellable. No new withdraw command is built.
- Once any unit is sold (to anyone) or departs, the receipt cannot be cancelled that turn. No partial cancel (D11).
- Proceeds hold: the whole receipt amount is held on the seller's side until the turn ends or the receipt becomes uncancellable, whichever is first. The seller cannot use it to pay for the player's sales. NPC phases are unaffected (the hold ends within the turn).
- Tests: part in warehouse → reject; back to cart → cancel succeeds, same lot ids; part sold → reject; consigned → reject; both hold-release points.

**9-2. No double `begin_turn` across a mid-week save and load**
- Today saves happen only between turns. After the turn split (opening → immediate commands → rest) a save can happen right after the opening, so the save gains "this week opened" (`opened_turn: Option<i32>`); `step` skips `begin_turn` when it equals the current turn.
- The turn's receipts, cancellable state, proceeds holds and bank-run withdrawal record go in the same saved section, so cancel still works after a load.
- Regression tests: (a) opening → save → load → rest equals an uninterrupted run (state hash); (b) immediate buy → save → load → cancel equals the uninterrupted run; (c) a between-turn save has the new section empty.
- The new section changes hashes; it is part of the re-record step in section 8.

**9-3. Held tolls are excluded from cash robbery**
- Player travel (`commands/travel.rs` `apply`) pays the toll before rolling the encounter, so robbery works on cash after the toll. Excluding the held toll gives the same result; not a rule change.
- The held toll sits in its own account inside the trip state, outside the cash at risk. Test: same seed, robbery amount equal under hold and under current payment.

**9-4. Gate procedure**
- `AGENTS.md` and `Docs/superpowers/agent-rules.md` still describe Orca launches and the Copilot gate (section 4). The user's rules of 12-17: no Orca, no Copilot for now, pre-push review by the Antigravity CLI (`agy -p ... --mode plan --effort high`, read-only, output to a file).
- This plan's gate follows 12-17: Codex runs tests and gates and commits locally → Antigravity pre-push review → push after the user's yes. Consultation docs skip the review.
- Whether to edit `AGENTS.md` itself is for the user to approve.

## 10. Codex re-review (3dbdfe7) (12-18)

Codex agrees with the direction and the toll hold. Three additions. User decisions D2, D8, D11, D12 stand.

**Corrections to 9-1 (checked in source).**
- A withdraw command exists: `WithdrawConsignment` (`commands/trade/consignment.rs`). The "no withdraw command" sentence is withdrawn.
- Cart lots (`CargoLot`) have no id: bases merge on add, consigning turns them into market-owned lots, and withdrawing rebuilds them with `CargoLot::in_currency`. So "lot ids survive a warehouse round trip" does not hold today; receipts must add their own tag.

**10-1. Keep the original receipt through consignment and withdrawal**
- `CargoLot` and market-owned lots carry a receipt tag (`receipt_id`, lot index in the receipt). Cart→warehouse→cart and consign (`ConsignGoods`)→withdraw (`WithdrawConsignment`) move the tag; bases merge only within the same tag.
- Units consigned and withdrawn in the same turn, with every unit of the receipt back in the cart, can be cancelled. If any unit sells while consigned, no cancel (9-1 unchanged).
- Tests: consign→withdraw→cancel succeeds with the same receipt id and lot indices; partial withdrawal rejects; same good under different tags never merges.

**10-2. The proceeds hold covers every real recipient**
- The hold covers every account the receipt's settlement paid: seller net, sale commission (`charge_commission`, including the rounding remainder `commission_carry`), taxes and other fees. The receipt records settlement legs per account; holds and reversal follow those legs.
- Cancel reverses the legs in reverse order, returning every account to its pre-purchase state, the commission remainder included. This is what D2 (full refund) requires in the books; not a rule change.
- Tests: in a market with commission, buy→cancel leaves every balance and `commission_carry` as before the buy; a held commission recipient cannot use that money to pay for the player's sales.

**10-3. No lost or doubled events across a mid-week save; receipt retention**
- Events dispatch after each phase. A save after immediate commands can hold undispatched events (`GoodsTraded`, `ConsignmentChanged`, ...). The pending event queue goes into the saved section and dispatches once, in original order, after load. Do not switch to immediate dispatch (subscriber results could change).
- Receipts are kept for the slot's life (D4). At turn end only the cancellable flag clears.
- Regression tests: (a) immediate buy→save→load→close the turn equals the uninterrupted run in event list and state hash (nothing lost or doubled); (b) loading the same save twice and closing each gives the same result; (c) after several turns a save/load keeps past receipts and cancel on them is rejected.

## 11. Commission carry, event delivery correction, consultation closed (12-18)

Codex (re-review of 59f09fd) agrees. Its last request (A then B from the same seller, cancel A) is settled below. User decisions stand.

**Facts checked:** player purchases pay a sale commission per seller (`economy/settlement/charges.rs` `cash_market_sale` → operator commission and storage). The commission keeps one rounding remainder per (market, seller) (`commission_carry`, permille fraction) shared by every sale. Load accepts only 1..999 (`read_commissions`).

**Rule:** B's settlement never changes; A's cancel absorbs the rounding.
- A receipt keeps per key `milli = gross × permille` and the coins charged.
- On cancelling A: `c = carry_now − milli_A + 1000 × coins_A`, which lies in −999..1998 (coins are floored, so `1000 × coins − milli ≥ carry_before − 999` and `≤ carry_before ≤ 999`).
- c < 0: the operator returns `coins_A + 1`, carry `c + 1000` (a later receipt paid one extra coin because of A's fraction; that coin comes from the later receipt's held commission, same turn).
- c ≥ 1000: return `coins_A − 1` (then coins_A ≥ 1), carry `c − 1000` (A crossed the coin boundary).
- Otherwise return `coins_A`, carry c; carry 0 deletes the key.
- Invariant: `1000 × operator coins kept for the key + carry = carry before A + Σ milli of surviving receipts`. Cancelling both A and B restores the pre-A state exactly.
- Storage has no rounding; the owed storage is restored as is.
- Regression tests are in Task 6 of the build plan (three cases, both cancel orders, save/load, 1,000 random cases).

**Correction to 10-3 (events):** no production code subscribes an event handler (`subscribe` is called only in tests). Instead of saving an undispatched queue, `apply_now` returns the events its command published and drains them from the turn log; after a save and load, `step` reports only the rest, so nothing is lost or doubled. A test fails if a handler is ever subscribed to these events.

**Consultation closed:** no open issues. The build plan is `Docs/superpowers/plans/2026-12-18-v44-trade-core.md` (Korean `.ko.md`), covering builds 4, 3, 1, 2, 5, 6, 7; builds 8–9 follow as Plan B, 10–11 as Plan C.

## 12. Plan A re-review (8a4879f) (12-18)

Codex's report `D:/FES-work/v44-plan-8a4879f-review.ko.md` was checked against source. User decisions stand. Plan A is now rev 2.

| Point | Verdict | Reason and change |
|---|---|---|
| 1 hold mismatch | adopted | Example confirmed: 13-coin A and B at 4%, B charged 1 coin, carry 40; cancelling A returns 1 coin (carry 520), the operator really holds 0, yet B's legs would hold 1. Legs also run seller-gross then seller→operator commission, so summing inflows double counts. Hold = per-account net + per-key rounding adjustment; commission legs are left out of the plain reversal and returned only through `reverse_commission`; after B is disposed the operator's commission stays held while a same-key receipt is open. Storage records and restores custody (`storage_owed_for`) |
| 2 first rejection vs opening | adopted (separation) | Opening changes state (quarter, relocation, tax), so a rejection after it is not neutral. `open_week()` is separate; `apply_now` on an unopened week is `WeekNotOpen` and changes nothing; views and trades see the same opened state; one guard on three pipeline paths; a counter instead of probe labels |
| 3a `Rejected` must block | adopted | `commands/mod.rs` line 145 filters only `Error`; apply only on `Ok`, `preview.rs` `run` too |
| 3b request replay | adopted | Hash plus receipt id cannot replay events or a cancel. Store the canonical request and the outcome (receipt, events); look up before opening and queue checks; six immediate commands listed; rejections are not stored |
| 3c event slice | adopted | `publish` only queues; the turn log fills at dispatch (`events.rs`). Return and remove only the slice after the command's start; keep earlier events. `open_week` returns the opening events (load empties the queue) |
| 4 several deposit draws | adopted | Confirmed `commands/bank.rs` direct withdrawals also set `last_withdraw_turn`. Recompute from the value at week open plus a count of surviving withdrawals |
| Tasks 2/7 public vs internal | adopted | public `ReceiptView`, no counterparty |
| §8 controls missing | adopted | natural older-cargo sale and no-demand control added to Task 2 |
| FX test | adopted | confirmed `BuyGoods` buys in local coin; test on a real exchange path, else assert fee 0 |
| Task 4 ordinary sale | adopted | D2 (reselling this turn = cancel) applied as is: `SellGoods` never sells tagged units, `CancelInstead`; disposal only by consigned sale or departure |
| Task 7 order | adopted | after Task 6 |
| Task 8 equal-fields test | adopted | confirmed guards and insurance depend on cargo value; compare with actual departure postings; base vs adjusted weeks |
| Task 9 `RemoteNode` | adopted | `Result`, place keys, per-action locks, facility purchase |
| Re-record scope | adopted | Tasks 2, 3, 4 only |
| Gate owner | adopted | `rust-port` `81b0bc6` rules, not the base tree's AGENTS.md |
| opt3/integrate | adopted | include `e1ba6a8` in the integration tree for Tasks 4–6; cargo-tax and bid regressions first |

Rejected points: none. Codex's arithmetic check (546,273 cases) agrees with the §11 formula.

**Further approval needed:** none. Refusing `SellGoods` follows D2; separating `open_week` keeps the existing order of work.

## 13. Plan A rev 2 re-review (f78dac7) (12-18)

Codex's report `D:/FES-work/v44-plan-f78dac7-review.ko.md` was checked against source. User decisions stand. Plan A is now rev 3.

| Point | Verdict | Reason and change |
|---|---|---|
| 1 reversal order | adopted | Confirmed: `transfer` pays only up to the payer's balance (`stats/journal.rs` `post_transfer` → `payable`); a normal sale credits the seller the gross and passes the commission on at once, leaving only the net (`distribute_sale_proceeds`). Reclaiming the gross before returning the commission refunds only 24 from a seller with no other cash. Plan the whole cancel, check it, post commission returns and storage refunds first and the gross last; assert each transfer pays in full |
| 2 shared storage | adopted | Confirmed: owed storage accumulates per (market, owner, payer, agency) key in permille and the key is deleted when paid off (`storage.rs` `record_storage_payment_for`). Writing an old value erases B's payment. Receipts keep the full key, operator and amount; cancel adds only its share to the current balance and recreates a deleted key |
| 3 leftover cargo of disposed receipts | adopted (simpler) | Right that a disposed receipt's tag would block selling next week. More basically, consigned sales and departures all happen inside `step`, after the input window. `step` now closes receipts before any system and clears tags in every holder; disposal can never happen inside the window, so the `Disposed` state and `ReceiptDisposed` are removed |
| 4 replay after week close | adopted | Rev 2's `close_turn` dropped events, contradicting the replay contract. Request results (including receipt-less ones) and events are kept until the end of the next turn; later replays return the result with `events_expired`. A replay executes and publishes nothing |
| 5 NPC hold scope | adopted (simpler) | Confirmed rev 2 closed receipts in `finish_turn`, after NPC systems. Now `step` closes them before any system, so holds are 0 in NPC phases; `held` is read only by the immediate `SellGoods` bidder check. Equivalence test against a run with holds forced to 0 |
| Facility `NoFunds` | adopted | Confirmed `commands/facility.rs` "Not enough cash."; coded in Task 1 with the price fixed at the asking price |
| Direct withdrawal test order | adopted | Confirmed bank withdrawal is a queued command and during a bank run a same-turn withdrawal makes `withdrawable` 0 (`support.rs`); test follows deposit buy → cancel → queued withdrawal → `step` |

Rejected points: none.

**Further sweep (similar gaps, as asked):**
- Non-transfer accumulators: goods statistics (`record_goods`) and the seller's tax-book cost (`note_player_market_cost` / `note_market_cost`) are reversed explicitly. Others (e.g. repricing inputs) could not all be found by reading, so a full equivalence test — buy → cancel → `step` against `step` alone over every saved section, economic totals and next week's prices — catches them; any found is named in the report.
- The agency's running `sold` total in `check_agency_receipts` is a local of one order's quote, not saved state; nothing to reverse.
- Owed storage grows only in `finish_turn` (`accrue_storage`), so inside the input window there are only payments; adding back the cancelled share is enough.

**Further approval needed:** none. "The turn" for cancel being the input window is D2 as stated: it is the only time the player acts in that turn.

## 14. Plan A rev 3 re-review (3e48a70) (12-18)

Codex's report `D:/FES-work/v44-plan-3e48a70-review.ko.md` was checked against source. User decisions stand. Plan A is now rev 4.

| Point | Verdict | Reason and change |
|---|---|---|
| 1 one-coin shortfall with commission and storage | adopted, design change | Reproduced: carry 520, owed 25; A (commission 1, storage 12, carry 40, owed 13), B (commission 0, storage 13, carry 560, owed 0). Cancelling A under rev 3 returns 0 commission and 12 storage; the seller cannot pay 13. Cause: `take_operator_charges` (`charges.rs`) takes commission first and storage only up to what is left, so carry and owed make one sale's charges depend on the seller's earlier sale. Instead of more adjustment ledgers, the counterparty side of an immediate purchase is settled at window close (Task 5). A cancelled purchase was never paid to anyone, so nothing needs reversing |
| 2 agency contract records | adopted (same fix) | Confirmed: after a fill `agency::settle_sale` changes `storage_withheld`, reimbursement due and paid, sales, commission balance and claims, and the reimbursement is limited by balance and the exchange budget. A cancelled purchase never reaches close-time settlement, so none of this is written. §13 was right about `sold` but missed the contract records |
| 3 queued trades bypass the same-turn limit | adopted | Confirmed: queued commands run in `CommandSystem` after close. Queued trades settle at once as today with receipts issued `Closed`. `SellGoods`, immediate or queued, skips units of this turn's receipts; tags clear in `finish_turn`. Consigned sales stay allowed |
| 4 event expiry | adopted | Rev 3's "older than turn − 1" was a week late. `close_window(t)` drops events of requests with turn < t: a turn-T request has events through T+1's window, `events_expired` from T+2 |

Rejected points: none. Points 1 and 2 are met by moving the settlement time rather than by Codex's suggested adjustment ledger, which would have to recompute balance-limited reimbursements and exchange budgets counterfactually and would reopen the same kind of gap with every new combination.

**Combined-condition sweep:**
- Counterparty state (carry, storage owed, agency contracts, goods statistics, tax books, seller and operator cash) is produced only at close, by the existing code settling the surviving receipts in order. The result equals queuing the same purchases in the same order; a cancel never touches it.
- A cancel reverses only the player side: escrow (exactly what was paid), the deposit draw (week-open withdrawal history), shelf lots and cart. Escrow equals the payment, so a full refund is always possible.
- No NPC acts in the input window, so deferring settlement to its close gives the same economic result as settling at once. A seller cannot spend unpaid proceeds in the window — the same effect as rev 3's hold.
- Exchange: player purchases (`clear_market_order`) do not use the supply exchange budget; the FX fee and reserve moves are in the money part and are deferred with it.
- Can close-time settlement fail? The quote-time check (`check_market_receipts`) tests only for overflow; no failing path was found, and the 1,000-window random test checks it.

**Further approval needed:** none. The seller is paid at the window close instead of at the click, but no NPC acts in between, so game rules and results are unchanged.

## 15. Plan A rev 4 re-review (bd74560) (12-18)

Codex's report `D:/FES-work/v44-plan-bd74560-review.ko.md` was checked against source. User decisions stand. Plan A is now rev 5; one economic-rule question (U1) was approved by the user as recommended.

| Point | Verdict | Reason and change |
|---|---|---|
| 1 buy to open sale room, then cancel | valid, rule question U1 | Confirmed: `resale_room` is `retail_queue_at`'s `room`, computed from the shelf left (`demand_forecast.rs` `serve`, `finish`). Buying the shelf opens room; selling old cargo and then cancelling the buy restores the shelf but keeps the sale. `consign_room` (`consignment.rs`) has the same shape: consign into the freed shelf space, cancel, and the shelf exceeds its capacity. Recommended: until close, units of open receipts count as still on the shelf for both |
| 2 quote vs settled charges | adopted | Confirmed: the quote's commission and storage predate the settlement of the same seller's earlier receipts. Seller charges are only the legs posted at close; an open buy receipt shows "counterparty settlement pending". The quote-time check only tests overflow, so close safety rests on asserting that close payments never exceed the receipt's escrow and deposit reservation, and on writing settlement and `Closed` in one call with no fallible step between |
| 3 deposit cancel and withdrawal evidence | adopted, simpler | Confirmed: `change_deposit` records deposits and withdrawals separately in `bond_evidence::record_deposit`; a reversal inflates both by 20. The deposit part is now reserved at the buy and drawn at close exactly as `BuyGoods` draws it today, so a cancelled buy leaves no `Withdraw` line, deposit, reserve, `last_withdraw_turn` or bond-evidence change. Rev 4's withdrawal counters are dropped; the bank-run limit counts reservations |
| Property-test baseline | adopted | Full equivalence for buy/cancel-only windows; mixed windows reconcile confirmed sales and surviving buys; counterparty compared on recorded fills (original seller, shelf sequence, agency contract) |
| `settle_market_money` dependencies | adopted | takes `ctx` (services, exchange budget) |

Rejected points: none.

**Similar paths:**
- The player's immediate commands that read shelf quantity are `SellGoods` (sale room, contract protection) and `ConsignGoods` (consign room); U1 covers both.
- Prices change only in `step`'s repricing, so window buys cannot move them.
- Bidder funds exclude a seller's unpaid proceeds through the escrow design.
- Cart space is only taken by a buy and freed by its cancel, with no gain.
- Warehouse moves are blocked by the cancel condition (all units in the cart).
- NPC phases run after close and see no open receipt.

**User question U1:** count this turn's still-cancellable purchases as remaining on the shelf, until the window closes, when computing the player's sale room and consign room? Recommended: yes. With no, "buy → sell old cargo → cancel" jumps the shelf queue at no cost. The alternative "no cancel after a related sale or consignment" narrows D2 (cancel allowed within the turn) and is not recommended.

## 16. Plan A rev 5 re-review (7eba0a5) and plan close (12-18)

Codex's report `D:/FES-work/v44-plan-7eba0a5-review.ko.md` was checked against source. User decisions (D2, D8, D11, D12, U1) stand. Plan A is now rev 6 and final.

| Point | Verdict | Reason and change |
|---|---|---|
| 1 bank reserve double-booked | adopted | Confirmed: `BuyGoods::funds` (`commands/trade.rs`) is `withdrawable(n).min(reserve[n])`. Taking the reservation off the deposit only gives a second limit of 30 with cash 0, deposit 100, reserve 30, reserved 20, and close would have to pay 40 from a reserve of 30. Limit = `max(0, min(withdrawable, reserve) − open reservations)`, one function for every path |
| 2a U1 and consign room | adopted, §15 corrected | Confirmed: `consign_room` (`lots/intake.rs`) is the lesser of sequence room and `i32::MAX − physical − pending intake`; it is not a shelf-space limit, so §15's "the shelf exceeds its capacity after a cancel" was wrong. U1 counts open receipt units as physical: a buy never raises the limit and a cancel's restore always fits |
| 2b U1 and bid prices | adopted | Confirmed: besides `resale_room`, `SellGoods` uses `WholesaleBids::at`, whose bid price bands come from the retail queue's `room` and `ahead` (`economy/markets.rs`). Capping quantity only would still move prices. One queue computation over the shelf with open receipts' source lots back at their original owner, sequence and agency feeds sale room, contract protection and dealer bids |
| 3a escrow deposit field | adopted | `Escrow.deposit` added; rev 5 already dropped the withdrawal-counter instruction (checked) |
| 3b public receipt scope | adopted | A test expecting seller charges in the public view contradicted the spec. Seller side is checked on internal legs; the public view on the player's own amounts and status |
| 3c failure after close | adopted | Confirmed: systems and event dispatch after close can fail (`pipeline.rs`), and `step` is not transactional (existing behaviour). A related gap found: after such a failure `opened_turn` stays set and `apply_now` would accept trades after close. `window_closed` blocks it; close settles only `Open` receipts, so a rerun pays nothing twice |

Rejected points: none.

**Double-booking and spec-consistency sweep:**
- The limits of an immediate buy that read a balance the window leaves unchanged are the deposit and bank reserve (point 1) and the international reserve (`purchase_capacity`). Player buys are in local coin (`BuyGoods::order`, `pair.0 == pair.1`), so the international reserve is not used; asserted in the immediate path.
- Seller bid funds, shelf stock and cart space are either updated at the buy or not paid before close, so nothing is double-booked.
- Checked that rev 4's withdrawal counters and rev 3's disposed state, holds and commission reversal appear nowhere in the plan.

**Plan close:** no further issue; Plan A rev 6 is final. Implementation goes to Codex on the user's instruction.

# V44 native shell JSON contract

Original S0 baseline: `origin/claude/plan4a-impl` at `f814cf83`. Plan: `Docs/superpowers/plans/2026-12-20-v44-client-migration.md`, sections 3 to 6. Consumers: Codex tasks C2 to C4 and C6 (shell), Codex tasks S1 to S8 (screens). Mock replies are in `fixtures/` (see `fixtures/README.md`).

The S0 fixtures illustrate the baseline. Later sections describe the native implementation in source. They do not certify a test run. Section 5 records checks missing at the original ref.

### Free play and workshop methods

`freeEras` reads the supported starting eras without changing the version. Only `start` and `startLarge` accept `{"startEra": 2}`. An empty object starts in Era 1. Other payloads must contain just the integer `startEra` in the offered range. The free view reports `startEra` from the loaded definitions. Loading a save uses its own definitions. Story views keep their original shape.

An active owned facility exposes `method` in free play. At its location, `methods` lists the engine's `era`, `running`, annual `gain`, `royaltyPermille`, `cost` and `blocked`. Gain and cost are decimal silver strings. Cost is null for the current or a blocked method. The optional block gives a `kind`, plus `untilWeek` for a waiting period or `name`, `units` and `missing` for a machine shortage. `previewBusiness` and `business` take `{"kind":"ChangeMethod","facility":21,"method":1}`. Only the latter queues the change and advances one week.

On M3, the shell also handles `trade_on_continent` and `unified_exchange_only`. For a direct free-play leg with both land and water routes, the player must choose one (§3.4). Chapters with tile roads quote a planned journey with the engine's default criterion order and use the same destination confirmation. M3 writes separate `*-p4-v2.slot` files. When a v2 slot is absent, an M2 slot is discoverable and loading it returns `old_save`.

### Territory, public records and company shares

- `geography.reach` contains the configured city and village radii and `bySettlement`, tile indices by settlement node. The latter is null without territory. The shell partitions mapped regional land by engine distance, breaking ties by lower node ID. `map_tiles.land.holder` still determines territory. Nation nodes hold crown waste. Neither this read nor changes of display mode change a save.
- `community` is a free-play read. The settlement is null while travelling. The response groups the current local facts, public houses, guilds, firms, national debt, construction sites and player exhibits. `baseKeys` indexes base goods, including protected names and building materials. Cargo and exhibits use graded good IDs. Concealed firm habits never reach the screen. The two carriage counts decay each year.
- `previewShow` and `show` take exactly `kind` (ShowGoods or TakeBackTreasure), `good` and `quantity`. The engine selects the current settlement. The result carries the request and the quantity it can process in `filled`. A confirmed order advances a week. Recover lost replies via `lastReply` with the original request ID.
- Guild links filter both sections of the request board. Only `board.requests` are eligible for acceptance at a settlement with no active lot. Travel and walking quotes include `makers` in the departure currency, separate from regional tolls. Route quotes identify the insuring guild when present.
- `securities.companies` contains public listings that can be traded here, local firms and companies with player exposure. In free play, choose a BuyCompanyShare or SellCompanyShare option by index and submit its positive decimal share count as a string to `previewCounter` or `counter`. The preview gives signed currency movements only if attributable to this order. The receipt records the requested count and holdings before and after weekly settlement. Other settlement effects can affect the final holding.

## 1. Conventions (kept from protocol 3)

- **Naming style.** Op names and every key the shell writes into a reply or the view are **lowerCamelCase** (`previewTravel`, `storyStart`, `arrivalWeek`, `departureCost`, `localContinent`, `minGrade`). New ops and new keys follow it. Engine snake_case fields are renamed one to one (`buy_max` → `buyMax`, `fee_currency` → `feeCurrency`). Payload keys of the old `counter` and `business` ops stay as they are (they use engine names such as `to_warehouse`); new ops use camelCase payload keys.
- **Enum values** the shell writes are lowercase camelCase strings (`"buy"`, `"open"`, `"buyFacility"`), as `trade::Side` already does with `rename_all = "lowercase"`.
- **Refusal codes** are the engine's wire names from `RejectCode::as_str` (`"no_funds"`), not the serde form of `RejectCode` (which would be `"NoFunds"`).
- **Weeks.** The engine counts turns from 0. The shell shows `week = turn + 1` and `arrivalWeek = arrival_turn + 1`. Durations stay unchanged. The research read exposes raw `turn` and `idle_since` for computing idle time.
- **Money.** `trade::amount` returns a number or a decimal string when `|n| > 2^53 − 1`. Some views always use decimal strings, including settlement amounts. Screens must accept both.
- **Tuples.** Engine tuples become objects with the names given in the engine's doc comment (for example `cancellable: Vec<(ReceiptId, i32, i64)>` → `{receipt, units, refund}`).
- **Absent values.** `Option::None` → `null`; empty `Vec` → `[]`. A key is never omitted.
- **Currencies** are continent indices (`i32`), as `PurseView.coins` uses them.
- **Envelope** (unchanged except `error`):
  - success: `{"id": u64, "session": "uuid", "version": u64, "ok": true, "value": <op value>}`
  - refusal: `{"id", "session", "version", "ok": false, "error": {"code", "args", "text"}}` (section 2)
  - lost re-read: `{"id", "session", "version", "ok": false, "missing": true}` (op `lastReply`)
- **Versions.** Read ops (`view`, `readSlot`, `tradeBoard`, `receipt`, all `preview*`) do not bump `version`. Every op that changes state does, including the immediate trades that do not advance the week.

## 2. Refusal envelope

```json
"error": {"code": "no_demand", "args": {"room": 0}, "text": "No funded buyer is bidding for this good here."}
```

| Field | Type | Meaning |
|---|---|---|
| `code` | string | `RejectCode::as_str`, or a shell code (`old_save`, `other`). Screens key on this. |
| `args` | object `{name: integer}` | `RejectReason.args` (`Vec<(String, i64)>`) as an object. `{}` when none. Values pass through `amount`. |
| `text` | string | `RejectReason.text` (English) or the shell's own message. Fallback only; screens never show it when they know the code. |

Mirrors `engine/fes-sim/src/commands/reject.rs::{RejectCode, RejectReason}` and `CommandResult::reject()` (`commands/mod.rs`). Every preview and every apply path returns this shape (C2). An uncoded `CommandResult::Error(text)` arrives as `code: "other"`. Shell-made errors (session expired, version changed, bad input, I/O) use `code: "other"` with the shell's existing text, except `old_save`.

### Refusal codes

26 engine codes plus the shell code `old_save`. At the ref only `no_demand` carries an arg.

| Code | `args` | When it arises (engine site at `f814cf83`) |
|---|---|---|
| `not_arrived` | `{}` | Player not started: `CommandSystem` (`mod.rs:168`), `apply_now` window check, `trade_board`, `CancelPurchase`. |
| `invalid_quantity` | `{}` | Quantity ≤ 0: `BuyGoods`/`SellGoods` (`trade_check`), `MoveCargo`. |
| `not_traded_here` | `{}` | Market does not trade the good: `trade_check`, `trade_board`. |
| `travelling` | `{}` | On the road: trades, `CancelPurchase`, `BuyPlot` (`places.rs:211`), `trip_quote`. |
| `no_licence` | `{}` | Selling or consigning a good that needs this nation's licence (`trade.rs:361`, `consignment.rs:48`). |
| `cart_full` | `{}` | No cart room: `BuyGoods::nothing_code`, `MoveCargo`, `WithdrawConsignment`. |
| `no_funds` | `{}` | Not enough cash or units: `BuyGoods`, `BankTransfer` (`bank.rs:108,114`), `BuyFacility`, `JoinGuild`, `BuyPlot`, private-bank commands. |
| `no_stock` | `{}` | Nothing to buy or sell: no shelf stock, cart holds none (`trade.rs:367`), nothing to move, nothing to consign. |
| `no_bidder` | `{}` | Sale finds no bid (`resale.rs:263`). |
| `no_demand` | `{"room": 0}` | Bids exist but the market has no room left (`resale.rs:260`). |
| `cancel_instead` | `{}` | Selling units bought in this input window (D2): cancel the purchase instead (`trade.rs:371`). |
| `scenario_unsupported` | `{}` | Immediate trade, `open_week`, `CancelPurchase` or `WaitOnRoad` in a scenario. |
| `week_not_open` | `{}` | Immediate trade or `CancelPurchase` outside the input window. |
| `queue_not_empty` | `{}` | Immediate trade while a command is queued (`turn_opening.rs:310`). |
| `not_immediate` | `{}` | Command given to `apply_now` that runs with the week. Shell bug if it reaches a screen. |
| `request_conflict` | `{}` | Request id reused for a different command (`turn_opening.rs:282`). Shell bug if it reaches a screen. |
| `receipt_not_found` | `{}` | `CancelPurchase` of an unknown receipt. |
| `receipt_expired` | `{}` | `CancelPurchase` of a receipt that is no longer open (another week, or already cancelled). |
| `receipt_not_in_cart` | `{}` | `CancelPurchase` when not all of the purchase is still in the cart (D11: whole receipt only). |
| `remote_node` | `{}` | `CancelPurchase` of a purchase made elsewhere; `settlement` while travelling. |
| `not_travelling` | `{}` | `WaitOnRoad` when not on the road. |
| `carrying_goods` | `{}` | `WaitOnRoad` with goods in the cart (D12). |
| `week_spent` | `{}` | `WaitOnRoad` a second time or in the departure week, or starting `Travel` or `PlannedJourney` after walking this week. |
| `needs_company` | `{}` | National bank used by a player without a company (`bank.rs:81`). |
| `not_offered` | `{}` | Reserved: no engine site at the ref (A6 private banks). |
| `other` | `{}` | Uncoded `Error`, unknown good, unknown destination, no route, scenario opening limit, and shell-made errors. |
| `old_save` | `{}` | Shell: a slot of an older format (`FES-V44/free/1`, story header `2`) on `load` or `storyResume`. The file is left on disk (C6). |

The arg list per code is taken from every `RejectCode::` site under `engine/` at the ref, tests excluded. New args may appear later; screens must ignore unknown args.

## 3. Ops and views

### 3.1 `tradeBoard` (new read op)

Request payload: `{"good": i32, "payFromDeposit": bool}` (`payFromDeposit` optional, default `false`).
Reply `value` (mirrors `views/trade_board.rs::TradeBoard`, serde derive present):

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `good` | i32 | id | Good index. |
| `price` | i32 | coins/unit | Today's market price. |
| `currency` | i32 | continent | Market currency. |
| `stock` | i32 | units | Shelf stock at this price, own consignment included. |
| `buyMax` | i32 | units | Most one purchase can fill now. |
| `buyLimit` | string \| null | code | Why `buyMax` is 0 (`RejectCode` only, no args). `null` when buying works. |
| `cartOrdinary` | i32 | units | Cart units not bought in this window (the only ones that can be sold). |
| `cancellable` | `[{receipt: u64, units: i32, refund: amount}]` | | Purchases cancellable now; `refund` = escrow `buyer_debit` (coins + reserved deposit). `[]` when none. |
| `saleable` | i32 | units | Ordinary units that sell now (sum of `bids[].units`). |
| `bids` | `[{price: i32, units: i32}]` | coins, units | Bid tiers, best first. `[]` when `sellLimit` is set. |
| `sellLimit` | `{code, args, text}` \| null | | Why nothing sells (full refusal, section 2). |
| `weekOpen` | bool | | Input window open (`turn_opening::window_open`). |

Refusal (whole board): `not_arrived`, `travelling`, `not_traded_here`, `other` (from `market_cell`).

### 3.2 `receipt` (new read op; the old re-read op becomes `lastReply`)

Request: `{"receipt": u64}`. Reply `value` (mirrors `views/receipt.rs::ReceiptView`; **no serde derive**, C5), or `null` when the id is unknown (`receipt()` returns `Option`).

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `id` | u64 | | `ReceiptId`. |
| `week` | i32 | week | `turn + 1`. |
| `marketKey` | string | | Node key of the market. |
| `good` | i32 | id | |
| `side` | `"buy"` \| `"sell"` | | `receipts::Side` (no serde). |
| `requested`, `filled` | i32 | units | |
| `fills` | `[{units: i32, unitPrice: i32, currency: i32}]` | | Per fill. |
| `gross` | amount | coins | Σ units × unit price. |
| `buyerCosts` | amount | coins | Fees paid on a purchase beyond the price. 0 on a sale, and 0 while a purchase is `open` (pending legs hold no fees). |
| `sellerCharges` | amount | coins | Commission, storage and other fees on a sale. 0 on a purchase. |
| `tax` | amount | coins | |
| `net` | amount | coins | Received − paid, deposit draws excluded. Negative for a purchase. |
| `wallet` | `[{currency: i32, amount}]` | | Cash change per currency; zero entries dropped. |
| `deposit` | amount | coins | Drawn from the deposit to pay. |
| `basis` | `{amount, currency: i32}` \| null | | Book cost of bought goods; `null` on a sale. |
| `status` | `"open"` \| `"cancelled"` \| `"closed"` | | An open purchase awaits settlement. Cancellation requires the original market and all purchased units in the cart in the same input window. |

### 3.3 Immediate trades: `buy`, `sell`, `counter` (`ConsignGoods`, `WithdrawConsignment`), `business` (`MoveCargo`), `cancelPurchase`

Requests: `buy`/`sell` `{"good", "qty", "payFromDeposit"?}` (as today plus the optional flag for `buy`); `counter` and `business` payloads unchanged; `cancelPurchase` `{"receipt": u64}` (new op; `CancelPurchase` in `commands/trade/cancel.rs`).

These run through `Simulation::apply_now(cmd, request)` in free mode and do not advance the week (C3). Reply `value` is **`{"outcome": Outcome, "view": View}`**: the outcome is not part of the saved view and the screen needs it at once; `view` is the full view as every write op returns today. Scenarios keep queue + step and return the view alone, as today.

`Outcome` mirrors `turn_opening.rs::ApplyOutcome` (**no serde derive**; the shell maps it). Only `Ok` reaches `outcome`; `Err(RejectReason)` becomes the refusal envelope.

| Field | Type | Meaning |
|---|---|---|
| `receipt` | u64 \| null | Receipt made by this command (`Ok(Option<ReceiptId>)`). `null` when none was made: **not verified** for `cancelPurchase`, `MoveCargo`, consignment (by reading `run_now` they make none unless the command records a receipt). |
| `replayed` | bool | The stored outcome of an earlier identical request id. |
| `eventsExpired` | bool | Replayed, and its events are no longer kept (`events` is then `[]`). |
| `events` | array | The events the command published, mapped as below. |

Events kept in full by the engine for immediate trades (`agents/receipts/requests.rs`) and their shape here, `kind` first:

| `kind` | Fields | Engine type |
|---|---|---|
| `goodsTraded` | `market, good, bought: bool, requested, filled, price, priceContinent: i32\|null, week` | `commands/trade.rs::GoodsTraded` |
| `purchaseCancelled` | `receipt, market, good, units, refund: amount, currency, week` | `commands/trade/cancel.rs::PurchaseCancelled` |
| `consignmentChanged` | `market, good, requested, change (+in / −out), pending` | `commands/trade/consignment.rs::ConsignmentChanged` |
| `cargoMoved` | `facility, good, toWarehouse: bool, requested, moved` | `commands/trade.rs::CargoMoved` |
| `commandApplied` | `week` | `SimEventRecord::CommandApplied` (the command itself is left out: the screen sent it) |

Other events are dropped from `outcome.events`. See section 2 for refusals. The ledger row appended by `finish()` includes `receipt` (u64 | null).

### 3.4 `previewTravel` → trip quote (changed read op)

`previewTravel` and `travel` take `destination`, `guards`, `insurance` and optional `way` (`"land"` or, in free play, `"water"`). When both direct routes exist in free play and `way` is omitted, the preview returns `{choices: [landQuote, waterQuote]}`. Each choice adds `way`, `insurable` and `ownShip` to the fields below. Commit requires an explicit choice for that leg.

Otherwise the preview returns one quote.

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `to` | i32 | node | Destination. |
| `baseWeeks` | i32 | weeks | Map travel weeks before terrain. |
| `weeks` | i32 | weeks | Weeks `Travel` uses. |
| `fee`, `passage`, `guards`, `insurance` | amount | coins in `feeCurrency` | Costs. `guards`/`insurance` are 0 when not chosen. Note: in the reply these are costs, in the request they are flags. |
| `feeCurrency` | i32 | continent | |
| `makers` | amount | coins in `feeCurrency` | Makers’ share for protected goods. |
| `insurer` | i32 \| null | guild | Insurance provider, if any. |
| `toll` | amount | coins in `tollCurrency` | Travel pass: paid at departure, never refunded (DEC-151). |
| `tollCurrency` | i32 | continent | |
| `affordable` | bool | | Whether the player can pay the quoted costs. |
| `arrivalWeek` | i32 | week | Shell: `turn + weeks + 1`, as the old quote. |
| `refusal` | `{code, args, text}` \| null | | Shell: `sim.preview(&Travel).reject()`, so the screen can show the quote and why departure is refused. |

The old keys `encounterPercent`, `guardCost`, `insuranceCost`, `departureCost`, `feeContinent`, `tollContinent`, `turns` go: the engine quote has no encounter chance by design. Whole-quote refusal: `travelling`, `other` (unknown destination, no route).

### 3.5 `wait` (new write op)

Request `{}`. Runs `WaitOnRoad` (`commands/travel.rs`): queued and one week stepped, like `advance` (it is not an immediate command). The shell previews first and refuses with the code without stepping. Reply `value` = view; its ledger row is `{"action": "wait", "events": [...]}` as `advance` writes. Refusals: `not_travelling`, `carrying_goods`, `week_spent`, `scenario_unsupported`.

`view.journey` gains `waitLimit`: code \| null, from `WaitOnRoad.validate().reject()` (shell key; `PlayerState.week_spent` is not in any public view). `null` while waiting is allowed.

### 3.6 `view.knownQuotes` (new view key)

Array, mirrors `views/known_quotes.rs::KnownMarket` (serde derive present); `[]` before any market is seen.

| Field | Type | Meaning |
|---|---|---|
| `node` | i32 | Market node. |
| `currency` | i32 | Continent. |
| `seenWeek` | i32 | `seen_turn + 1`. |
| `weeksAgo` | i32 | `turn − seen_turn`; 0 for the town the player stands in (live prices). |
| `prices` | `[{good: i32, price: i32}]` | Every good that market trades, by good. |

### 3.7 `view.settlement` (new view key)

Mirrors `views/settlement.rs::SettlementView` (serde derive present). `null` while travelling (`settlement()` gives `remote_node`).

| Field | Type | Meaning |
|---|---|---|
| `nodeKey` | string | |
| `market` | bool | The node has market cells. |
| `bankBranch` | i32 \| null | Nation whose bank has a branch here. |
| `places` | `[{key, kind, ownedByPlayer, actions}]` | `key`: `"bank:<nation>"`, `"facility:<id>"`, `"guild:<id>"`, `"land"`. `kind`: `"bank" \| "facility" \| "guild" \| "land"`. |
| `places[].actions` | `[{action, code}]` | `action`: `"deposit" \| "withdraw" \| "buyFacility" \| "joinGuild" \| "buyPlot" \| "sellPlot"`; `code`: refusal code \| null (`null`: would apply now). |

### 3.8 Accounts and bank orders

The live shell reads the engine purse into `view.accounts` display rows, `view.journey.wallets` and `view.journey.localContinent`. Free-play loan rows include the lender ID as the fourth entry. `loanMargin` exposes an active shortfall and `saleWeek`. `ship.dock` identifies the port when known.

`privateBanks` entries expose `mainAccount`, `capitalReport`, `equity`, optional fund data and eligible `orders`. `previewCounter` and `counter` resolve a bank order from `bank` and `index`.

- `SetMainBank` takes only those two keys. The selected order supplies the eligible account ID for a deposit, fund or national custody. Custody requires a company.
- For `BuyBankShare` and `SellBankShare`, send the share count as a positive decimal string in `value`. The order’s `stockTrade.market` is `local` or `unified`. A unified exchange can offer a bank with no local branch. A sale offer's `stockTrade.destination` describes the intended account. On preview and execution use `audit` for the actual proceeds, including any fund purchase and wallet remainder.
- `SetBankPolicy` adds `policy`, an array of four canonical decimal integer strings in permille. In order they set term margin, loan rate offset, dividend rate and investment share. `current`, `min` and `max` use the same order. One confirmation advances one week and records `bankPolicy.before` and `bankPolicy.after`.

### 3.9 Holdings, orders and weekly results

- `shareHoldings` exposes facility and fleet positions, `outstanding`, `change`, `history` and `rights`. Share counts are decimal strings. History rows include `week`, `change`, `shares`, `before` and `after`.
- A free-play `board.lot` includes `eligible` and `barred` as decimal strings. Goods bought at the posting market while the request was open are excluded.
- `SetFacilityControl` and `SetFacilityRequests` require the player to be at a settlement. The owned facility may be elsewhere. `BuyFacility.price` must match the seller’s current asking price. `research.offers` can include home patents for foreign workshops.
- Service previews and receipts can include `audit` for guild cargo, repayment, ship purchases, exchange, bank and company share sales and road construction. Use the receipt to distinguish actual transfers and payments from the amount requested. For `SellCompanyShare` and `SellBankShare`, `filled` is the executed count, `coins` the proceeds and `destination` one of `none`, `wallet`, `national`, `bank` or `fund`. A fund subscription includes `fundUnits` and `fundAmount`.
- When a command closes a week, its ledger row may include `settlements` for `orderWeek`. Event kinds are `request`, `consignment`, `loan`, `short`, `cover`, `seizure`, `auction`, `bankruptcy`, `expiry` and `road`. Warehouse claims show the last recovery week as `claimThrough` when available.
- For a staged player road, `paid` includes the week's direct costs and paid material orders. `reserved` is the signed change in escrow through the end of the week, including refunds. Adding these fields gives the net outflow. `remaining` is the base estimate for unfinished work less closing escrow. It does not predict the final price.

`macroReports` with `{}` returns the world and local reports. The first entry’s `scopes` lists all selectable keys. Request `{scope: key}` for a single report or `section` for `news`, `filing`, `fiscal`, `finance`, `credit` or `metals`. A filing also requires `group`, `year` and `quarter` (0 for annual). Unknown selections return `{kind: "unavailable"}`.

### 3.10 `lastReply` (renamed op)

The protocol's re-read of the last mutation reply, formerly `receipt`. Request `{"target": id, "op": name}`; reply as today. Write ops `cancelPurchase` and `wait` join the stored set.

### 3.11 `old_save`

On `load` (free slot) or `storyResume` (story slot) of an older format: `{"ok": false, "error": {"code": "old_save", "args": {}, "text": "..."}}`; the file is not touched and the live session is kept. `readSlot`/`readStory` still return `true` for such a file.

## 4. Client decisions

1. **Request ids across sessions.** The shell sends the next saved ledger ordinal (ledger length + 1) to `apply_now`. A preview discards its candidate. A successful immediate trade appends one row. Saving and loading preserve the ledger, so reconnecting cannot reuse an earlier engine request number. Protocol ids restart after `hello` and identify requests only within the session. Retrying the latest identical immediate request returns the cached outcome with `replayed: true`. A different payload under that id returns `request_conflict`.
2. **No serde at the baseline:** `ReceiptView`, `receipts::Side`, `ReceiptStatus` (C5), `ApplyOutcome`. The shell maps them by hand to the shapes above.
3. **Serde forms differ from this contract:** `RejectCode` serde gives `"NoFunds"` (contract: `as_str`); `args` serde gives `[["room",0]]` (contract: object); tuples serialize as arrays (contract: named objects); field names are snake_case (contract: camelCase). Passing serde output through unchanged is not enough.
4. **`SimEventRecord::CommandRejected`** skips `code` and `args` in serde. The shell reads the Rust event fields directly before serialization to retain the refusal code and arguments.
5. **Reply shapes.** Immediate trades return `{outcome, view}`. `walkTiles` returns the updated view. `previewTravel` returns a quote or `choices` (§3.4). `settlement` is null while travelling. `receipt` returns null for an unknown ID.
6. **Trade limits.** `buyLimit` is a code without args, while `sellLimit` is a full refusal (engine shape). Kept as the engine has it.
7. `not_offered` has no site at the ref; `NotOffered` is kept in the table for A6.

## 5. Not verified at the ref

- Whether `CancelPurchase`, `MoveCargo`, `ConsignGoods`, `WithdrawConsignment` create a receipt (so `outcome.receipt` may be non-null for them).
- That `apply_now` publishes exactly the event kinds in 3.3 for each command (read from the doc comment of `requests.rs`, not from a run).
- Fixture numbers (good and node ids, prices, fees) are illustrative, not taken from a run of free-mode seed 1.
- The `HoldingView.change` value set (`ShareChange`).
- Nothing was compiled or run (`cargo` and `npm` were out of scope).

## 6. Free-mode tile travel

- `journey.place` includes tile, region, travel status and movement left this week (`leftPermille`).
  `queuedSteps` and `queuedLeftPermille` describe the engine queue. An open tile has no arrival week.
  `journey.roadCargo` lists goods you may discard there.
- `previewPlannedJourney` takes `destination`, `guards`, `insurance` and an optional `order`.
  The order must list cost, time and safety once each. Older callers default to that
  order. The reply includes the order, the three ways and the engine recommendation.
  `plannedJourney` takes the same options and the selected criterion as `way`. Direct legs use `travel` (§3.4).
- `tilesInReach` takes `guards` and returns paths, costs, `timePermille` and `leftPermille`.
  `walkTiles` takes `tiles` and `guards` and applies the walk immediately. The week stays open for further walks and settlement trades.
  Use `advance` to close it before starting a full journey. The next week restores the movement allowance.
  `leaveGoods` takes `good` and `quantity` and still advances the week.

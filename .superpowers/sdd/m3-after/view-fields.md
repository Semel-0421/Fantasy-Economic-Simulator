# View fields for the M3 screens (order V)

Model: Opus, no subagents. Branch `claude/m3-view-fields`, from `origin/rust-port` `05e896b4`. No pull request.

All six items are done. Views only: no rule, data file, command, saved state or save version changed. Some private helpers of the commands were split so that the view and the command call the same code; `SellShare` and its preview are untouched.

| Item | Commit |
|---|---|
| 1 Hoards | `8634afa6` |
| 2 Short sales | `ed22f018` |
| 3 Ventures of the exchange | `a59b1901` |
| 4 Macro calendar | `0511622d` |
| 5 The week on the tiles | `694e881c` |
| 6 Map | `f92093f9` |

**One shape changed:** `SharesView.shorts` was `Vec<(HoldingView, i32)>` and is now `Vec<ShortView>`. The old pair is `holding` and `bank`. Everything else is added.

All types are exported from `fes_sim::views`. "Silver" below is an amount in the coins of the bank or place named. A "turn" is a week number as in `ctx.turn()`.

## 1. Hoards and the trade bank's branch

`CredibilityView.player_hoards[]` (`HoardRow`), new:

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `sale_fee` | `i64` | silver | The fee if the whole row is sold in one order. The sale pays `value - sale_fee`. |

`CredibilityView.hoard_counter: Option<HoardCounter>`: the money changer the player stands at. `None` away from a trade bank's branch and while travelling.

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `bank` | `i32` | id | The bank to name in the order. |
| `nation` | `i32` | id | The nation of the bank. |
| `sale_limit` | `i64` | silver | What the bank sells in this week. It is a share of the bank's free money, so an order of the same week moves it. |
| `sold` | `i64` | silver | Sold this week so far. |
| `left` | `i64` | silver | The most coins the next purchase can ask for. |

For an amount the player types, two functions give the price and the fee, or the `RejectReason` of the order:

- `buy_hoard_quote(ctx, bank: i32, coins: i64) -> Result<HoardQuote, RejectReason>`: the purchase pays `price + fee`.
- `sell_hoard_quote(ctx, bank: i32, issuer: i32, fineness: i32, coins: i64) -> Result<HoardQuote, RejectReason>`: the sale gets `price - fee`.
- `HoardQuote { price: i64, fee: i64 }`, silver.

The fee depends on the amount, so there is no single buying fee to publish as a field.

## 2. Short sales

`SharesView.shorts[]` (`ShortView`). The margin is **one deposit per bank**, not one per position: rows with the same `bank` show the same `margin`, `margin_required`, `call_line` and `cover_turn`. Do not add them up.

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `holding` | `HoldingView` | | The share, the quantity short and today's price, as before. |
| `bank` | `i32` | id | The private bank that holds the margin. |
| `proceeds` | `i64` | silver | What the sale of the shares still short brought. |
| `entry_price` | `i64` | silver a share | `proceeds` per share, rounded down. |
| `margin` | `i64` | silver | The player's deposit at `bank`, less what open purchases hold of it. |
| `margin_required` | `i64` | silver | The deposit up to this is locked, and a new short sale must leave as much. |
| `call_line` | `i64` | silver | If `margin` is under this at the week's advance, the bank calls. It is lower than `margin_required`. |
| `cover_turn` | `Option<i32>` | turn | `None` without a call. Else the turn whose advance buys everything back if `margin` is then still under `call_line`. |
| `can_borrow` | `i32` | shares | The most shares `SellShort` adds here now, all of them sold; 0 where the order is refused. |

A call that the player has topped up stays shown until the next advance removes it: compare `margin` with `call_line` to tell.

## 3. Ventures of the exchange

- `venture_exchange(ctx) -> Vec<VentureListingView>`: the continent the player stands on.
- `venture_exchange_of(ctx, continent: i32) -> Vec<VentureListingView>`.

Both are empty where the exchange does not let the player trade (the same check as the order).

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `venture` | `i32` | id | The id for `BuyVentureShare` and `SellVentureShare`. |
| `port` | `i32` | node | Where it sails from. |
| `destination` | `i32` | node | The far port of its charter. |
| `price` | `i64` | silver a share | The live unit price. |
| `held` | `i32` | shares | What the player holds. |
| `on_offer` | `i32` | shares | The most one purchase can ask for. |
| `continent` | `i32` | id | The continent of the exchange. |

## 4. Macro figures

`MacroView`, new: `release_week: i32`, the turn at which the office released the period.

- `macro_period(ctx, scope, period) -> Option<MacroPeriodView>`: one period, released or not. `None` for a period that cannot exist.
- `macro_calendar(ctx, scope) -> Vec<MacroPeriodView>`: the quarters the office keeps and the running one, then the years it keeps and the running one, each list oldest first.

| Field of `MacroPeriodView` | Type | Unit | Meaning |
|---|---|---|---|
| `year` | `i32` | year | |
| `quarter` | `u8` | | 1 to 4; 0 for the year. |
| `release_week` | `i32` | turn | When it was or will be released. |
| `status` | `MacroStatus` | | See below. |

| `MacroStatus` | Meaning |
|---|---|
| `Released` | `macro_release` has it. |
| `Running` | Held back: the period is not over. |
| `Compiling` | Held back: the period is over and comes out at `release_week`. |
| `NoFigures` | The release week has passed, but the office has no figures: not observed in full, or older than it keeps. |

## 5. The week on the tiles

`PlayerPlaceView` (from `player_place`), new:

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `left_permille` | `i32` | permille of a week | The time left for steps now: 1000 at the start of a week, 0 when no order can walk (on a trip, the week's travel decided, the cart overloaded). |
| `queued_steps` | `Vec<i32>` | tiles | The tiles of the walks that wait for the week's advance, in order. A walk that would be refused is not in it. |
| `queued_left_permille` | `i32` | permille of a week | The time after these steps; equal to `left_permille` with none. 0 when they end in a settlement, which ends the week. |

It is the unit of `time_permille` and `left_permille` in `tiles_in_reach`. Of the queue only the walks are counted: a queued purchase of goods or a queued trip does not change these fields, as in `tiles_in_reach`.

## 6. Map

`MapLandView`, new, one entry per tile:

| Field | Type | Meaning |
|---|---|---|
| `road_joins` | `Vec<u8>` | Bit `d` (0 to 5) is set when the step to the neighbour in direction `d` is by road. The directions are those of `flow`. |
| `water` | `Vec<i32>` | The id of the body of water, -1 on land. Water tiles that touch have one id, from 0 in the order of their first tiles. |

- `road_joins` is what walks and routes count. The engine counts the roads again once a week, so a road built or lost can show in `road` before it shows in `road_joins`.
- `water` is a new reading of the map: the engine had no table of bodies of water and no rule uses one. The view joins touching water tiles and decides nothing else. It does not say which body is the open sea; `shore` still marks the tiles on it.

`MapRouteView.tiles: Vec<[i32; 2]>`, `(q, r)`: the field already existed and already held the whole path of every land route and trail, both ends included. Its comment said trails only; that is corrected, and a test now walks every path.

## Left out, and why

- **The path of a water route.** The map data holds none, so `tiles` stays empty. The same holds for land routes of a set whose tiles hold no roads. A path would have to be made up.
- **Other reasons for holding macro figures back.** The engine knows only the release lag. `NoFigures` does not tell its two causes apart, because the office does not.
- **Missing figures before their release week.** A period with a gap stays `Compiling` until its week comes; the player could not know earlier.

## Checks

- `cargo fmt --check` clean; `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean at `f92093f9`.
- Tests of the touched modules and their neighbours, all passed. Items 1 to 4 ran at their own commits: hoards 250, short sales 325 (with `player_commands`, `stock_market`, `share_capital`, `private_banks`, `preview`), ventures the new test and its siblings, macro 31. At `f92093f9`: 260 (walks, journeys, tiles, map, trails, roads, `stats_series`, `serde_roundtrip`, `web_fixtures`, `js_safe`).
- Failing first: item 1's tests did not compile on the old source. For items 2 to 6 the finished view was made wrong on purpose, the new tests failed, and it was put back. In item 5 the test of the plain allowance was not among those that failed; the other three were.
- Not run: the full suite, long tests, benches, golden fixtures (not ordered).
- No wasm leftover met. `web/` and `Tools/v44/` untouched: the client has to follow the new shape of `shorts`.

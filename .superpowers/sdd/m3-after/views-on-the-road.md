# Views on the road (order V2)

Model: Opus, no subagents. Branch `claude/m3-view-fields`, on top of `d4a39458`. No pull request.

On a planned trip and on a tile without a settlement, `PlayerState.node` is the town behind the player. Three views offered things of that town; they no longer do. No rule, command, data or saved state changed, and every refusal is as it was.

| Commit | What |
|---|---|
| `a612315c` | `private_banks`: no counters |
| `b190cdbb` | `requests`: no requests to take |
| `4853d6c0` | The command preview: no stock; `PurseView` says that the player is on the road |
| `210993b2` | Tests only: the views that were right already |

Each was cherry-picked alone onto `d4a39458` and passed `cargo check` with its tests. (`4853d6c0` later got one more line, an expected string in a test.) No line that order V changed was touched.

## For the client: changed fields

| Field | Type | Meaning |
|---|---|---|
| `BankHere.on_the_road` | `bool`, new | The player is on a trip or on a tile without a settlement: there is no counter. |
| `BankHere`, all other fields but `node` | as before | On the road they have the form of a place of no nation: `nation`, `postal`, `trade` and `main_bank` are -1, `pay_bank` is `None`, the rest false, 0 or empty. |
| `BoardView.on_the_road` | `bool`, new | As above: no request can be taken. |
| `BoardView.requests` | as before | Empty on the road. `lot` and `facilities` stay. |
| `PurseView.on_the_road` | `bool`, new | As above. It is also in `CommandPreview.purse`. |
| `CommandPreview.stock` | as before | Empty when `purse.on_the_road`. |

`node` in `BankHere` and `PurseView` keeps its value: on the road it is the settlement last left or passed. Ask `on_the_road` before using it as the player's place.

The JSON of these three views has one more key each.

## The sweep

Every view, and what it calls, that reads where the player is. "Trip" is in transit on a planned trip, "tile" a bare tile after a walk.

### Repaired

| View | Before, trip and tile | Now, trip and tile |
|---|---|---|
| `private_banks().here` | The branches, post office, money order destinations, paying deposit and main bank of the town behind | Nothing here, `on_the_road` |
| `requests().requests` | The requests in reach of the town behind; `TakeRequest` refuses every one | Empty, `on_the_road` |
| `preview::position` and `preview_queued`, `stock` | The shelf stock of the town behind | Empty, `purse.on_the_road` |
| `purse()` | `node` is the town behind; on a tile nothing told it from standing there | The same `node`, with `on_the_road` |

### Right already

| View | Trip | Tile |
|---|---|---|
| `settlement` | `RemoteNode` | `RemoteNode` |
| `trade_board` | `Travelling` | `Travelling` |
| `trip_quote` | `Travelling` | `Travelling` |
| `journey_quote` | `Travelling` | `Travelling` |
| `tiles_in_reach` | `Travelling` | The tiles in reach of the tile, as it should |
| `player_place` | `node` is the town left, `on_the_road` | `node` is the town last left or passed, `on_the_road` |
| `private_banks().banks[].loan_room`, `loan_refused` | 0, "There is no bank branch here." | The same |
| `credibility().hoard_counter` | `None` | `None` |
| `buy_hoard_quote`, `sell_hoard_quote` | The refusal of the order | The same |
| `exchange`, `exchange_of`, `venture_exchange`, `venture_exchange_of` | Empty | Empty |
| `stock_markets().tradable` | 0 | 0 |
| `shares().shorts[].can_borrow` | 0 | 0 |
| `known_quotes` | The markets seen, each with the week it was seen; none as of now | The same |
| `newspapers`, `company_filings` | Only by way of the places of the player's own facilities | The same |

Still shown on the road, because it is not tied to the place: `purse` (coins, deposits, loans, bonds), `cargo`, `shares`, `private_banks().banks` with the player's deposits, time deposits, units, shares and money orders, `player_bills`, `consignments`, `receipt`, `licences`, `contracts`.

`calendar_view`, `forecast_view` and `crop_view` take the place or facility from the caller and do not read where the player is.

## Decided here

- **The preview is repaired too.** `src/preview.rs` is beside `views/`, not under it, but it is the same fault. It is a commit of its own and can be left out. The preview of a departure now shows no stock, because the player is then on the road.
- **`PurseView` got the field** although it offers nothing: the client reads the player's town from it, and `CommandPreview.stock` needed a way to tell the road from a town without goods.
- **`BankHere.custody` and `main_bank` go blank** with the rest of `here`, the form it already had. The custody stays in `PurseView.deposits`, by nation, less what open purchases hold. The main bank by nation is in no other view; if a screen has to show it on the road, it needs a field of its own.

## Checks

- Failing first: for each of the three repairs the new test ran with the old rule put back, failed on the trip, and passed with the repair. The test stops at the first failure, so the tile was not seen to fail on its own. All three tests cover both.
- The test of `210993b2` passed at once, as it should. It first checks that the town offers something, then that the road does not, for: `settlement`, `trade_board`, `journey_quote`, `hoard_counter`, bank loans, `tradable`, `exchange`, `known_quotes`. For `trip_quote`, `venture_exchange`, `tiles_in_reach` and `player_place` it checks the road only.
- Read in the code, without a new test: the hoard quotes, `can_borrow`, `newspapers`, `company_filings`. They use the same place checks as the orders, or ask `is_travelling()`.
- `cargo fmt --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean.
- 198 tests of the touched modules and their neighbours: 197 passed. The one failure was the test that pins the preview's JSON, which lacked the new key. It was corrected, and it passed with 20 others in a second run.
- Not run: the full suite, long tests (not ordered).
- No wasm leftover met. `web/` and `Tools/v44/` untouched.

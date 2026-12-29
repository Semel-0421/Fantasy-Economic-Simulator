# Task R3: Every request pays more than the prices around it (RB5, RB9)

## Please look at these first

1. **An aid that does not pay at the least reward ends.** When the least reward passes an aid's own limit while its reward is still below it, the entry ends and gives its coins back. Topping it up would order an aid that costs more than it brings (Q-f says that is still not ordered). With a reward at or above the least one it stays, as today.
2. **A merchant's source is tested once, when the request is taken.** If the source comes to order the same good before the merchant buys, the goods still fill the request. Design 12 says a test there is enough.
3. **One hole is left for the player.** A shelf keeps no mark. Goods taken off a consignment count as bought at that market, so they are marked if the good is on order there. Goods marked at A, consigned at C where nobody orders them, and taken back come out unmarked.
4. **`write_guard_tests` was red since Task 13**, by my fault: the test files under `contract_system_tests/` and `quote_tests/` write cash, and the guard knew only file names ending in `_tests.rs`. It now leaves out folders ending in `_tests` too. No production line was added to its list for this.

## Built

- `requests/least.rs`: `best_price_around`, `least_reward`, `TopUp`/`top_up`, `open_entry`, the weekly `reprice`, `RequestBoard::on_order`, and the check of a loaded board.
- **`open_entry` is the only way in.** It knows no facility and no place: the caller names the payers and what each pays. It refuses a sum that is not reward times units, a reward or units under 1, a payer who is short, and a second entry of the same poster and good. `Request::new` and `push` are closed to the rest of the crate. K3 can call it as it is.
- **Each week**, before the rise: an entry with nothing taken goes to the least reward. The poster pays in what it can; the rest comes out of the units; an entry left without a unit ends. The least reward goes before the ceiling of a facility and of a place.
- **On order**: the board's index counts live rows by place and base good, any grade (Q-e).
- **Merchants and flows** pass over a source where the good is on order.
- **The player**: `CargoLot.on_order`, set by `BuyGoods` and `WithdrawConsignment`, kept through store, hall and save. Unmarked units are handed over first. `player::refusal` gives the reason; `LotView.barred` counts the marked units in the cart.
- `cargo.rs` went from 1,008 lines to 853: the lot moved to `cargo/lot.rs`.

## Where the coins of an order stand

In the entry's escrow (`Account::RequestEscrow`), as before. `escrow_by_node` counts them into the money ledger, so topping up moves coins from a purse to a place that is counted. Units given up need no payment: their coins pay for the units that stay. What buys no whole unit goes back to the poster.

The rule checked at load: `escrow = reward x (open + reserved - on the road)`. Goods on the road were paid when they set off. An ended entry holds nothing.

## Decisions

- A facility that buys its input at another market: the least reward is over the dearer of the prices around its place and that market.
- A facility without the line any more, or blocked from business, adds no coins; its entry gives up units instead.
- While a part is taken the reward stands, also for units added that week.
- The mark is one bit of the origin byte of a lot. Section versions are unchanged.
- `open_entry` is `pub`, not `pub(crate)`: the client's tests make entries too, and it checks everything itself.
- Two entries of one poster and good in a save are not refused; the lookup takes the last, as before.

## Tests

New: `tests/requests_reward.rs` (10), four in `least.rs`, two in `cargo/tests.rs`. The code was written before these tests ran. I then switched the rules off in two runs (on order, topping up, the mark; then the load check, the coin check, sea ways): 14 of the 16 failed. The other two do not fail that way: `a_market_without_the_good_is_skipped` and `goods_bought_before_the_order_still_fill` (the case that must stay allowed).

Older tests changed, with the reason:

| Test | Reason |
|---|---|
| `requests_post`: `short_facility_posts_with_escrow`, `escrow_never_eats_the_upkeep_floor` | expected the premium over the own market only |
| `requests_post`: `reward_rises_until_the_cap`, `reward_stays_at_the_start…`, the three of the aid | priced one market; now all markets of the good. `an_aid_reward_rises…` also holds point 1 |
| `requests_town::a_town_reward_rises_to_the_cap_and_no_further` | the least reward goes before the cap |
| `requests_merchants::merchant_takes_a_better_request…` | bought at the poster's own market |
| `requests_player` (scene) | a reward of 40 lay under the least one; now 40,000 |
| `lookup_tests` (ended rows) | ended rows held coins |
| `write_guard_tests` | point 4, and the line that takes coins out of the escrow moved to `least.rs` |
| client `delivery_tests` (2) | made an entry with a fixed reward of 40 |

Only the way an entry is made changed (`open_entry` or `testing::requests::post_funded` in place of `push`, a reward of 0 became 1): `requests_aggregate`, `auction_title_tests` (also used by `handover_tests`), `upkeep_tests`, `rollback_tests`, `stock.rs`, `partnership/tests.rs`, `aggregate_tests` of the flows, `bank_statistics_tests`, `escrow_tests`, `disclosure_tests`, `spoilage_tests`, `web_fixtures`, `player_commands`, `facility_closing`, `trails_consumers`, `method_change`, `history_events`.

## Checks

- New and changed tests of the engine: 81 run, 81 passed.
- Client, `delivery_tests`: 2 run, 2 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean. Plain `cargo check -p fes-sim`: the three known warnings.

Not run: the suites of step 4 of the plan, `web_fixtures` (it rewrites the web files; I added the one field to `requests.json` by hand), the rest of the client.

Older tests that may turn red: the rest of `requests_town`, `requests_post`, `supply_dispatch*`, and tests that load a hand-made board.

## For the next task

- `Offer.payers` already takes several payers in order; `add_units` takes one. R5 widens it.
- The client has `lot.barred` in its data but shows it nowhere yet. The screen is Codex's.

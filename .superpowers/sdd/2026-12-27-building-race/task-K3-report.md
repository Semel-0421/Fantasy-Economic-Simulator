# Report: repairs of G, five points of H, the grade of requests, and building race B (Task K3)

Base: `rust-port` at `46bd58c9`, merged in `921fd83e`. Commits in order: `fcada55b`, `f0bc1a1a` (A), `bdc07cf9`, `083d59e8` (B), `94148592`, `e6e701d5` (C, D), `de5557fe` (E).

## Please look at these first

1. **A lord's work rests for most of a year in the test worlds (B, rule as written, not judged a fault).** A house pays a work only from coins above its keep. Its weekly living takes about 2 % of the same purse first, and `set_aside` does not protect the promised coins from it. In the two worlds of the tests the houses have almost no income in the first year. With 100,000 above the keep, every work rested after 3 to 5 weeks for the rest of the year, while the purse still held over a million. Neither map has enough stone in reach either.
2. **Coins in an order are bound.** What a site has laid into an order cannot buy the same good on the market until the order shrinks or ends. The part a taker holds is not bought elsewhere; if the lot runs out, the site has waited for nothing. Both follow from "nothing comes twice".
3. **Goods for a site that is gone go to the market in the builder's name.** For a treasury or a house this needs `consign_sovereign`, because the normal way refuses them; the first run of `a_late_cart_keeps_its_stone` stopped the game there. `land_flights` therefore takes the context, not the world.
4. **`agents.buildings` keeps version 1** although part A is already on `rust-port`, because the plan says so. A save of part A with this section is refused by its length, not by its version.

## A. The two repairs of guild package G

- `fcada55b`: an aggregate dispatch charged the makers' part of every load in the hold, also of other contracts and of loads already on the road. Now only the load that leaves (`pay_makers` with a filter). The test showed `[500, 1200]` instead of `[500, 700]` before.
- `f0bc1a1a`: goods with two marks, sold to a shelf with less room than the bid, could leave a part of 0 units, and dividing by it stopped the game. Such parts are dropped before the sale. The test panicked before.
- Checks: `custody_transit_tests` and the resale tests: 63 run, 62 passed. The one failure was the new resale test, which lacked a service in its set-up; after that `maker_tests` and `resale`: 14 of 14.
- Limit: the small data has no place with roads to two different other regions, so the two destinations of the test may lie in the same one.

## B. The five points of package H

- `bdc07cf9`: tolls and the king's relief are read at the land and the seat the rules use. A lord's work ends within the year. The guild views are tested against a name of another region and against a merchant who trades no more.
- `083d59e8`: the view shows no type for a trade bank the player controls (failed before, passes after). DEC-158 item 9 and DEC-159 items 1 and 3 say what the review asked for.
- Checks: `dispositions_world` and `regional_world`: 8 of 8. Two faults put in on purpose were both caught.
- The finding is point 1 above.

## C and D. The count, and the grade of requests

The whole count is in `orders-of-places-count.md`. In short (26 weeks, before → after):

| | sample world | small map |
|---|---|---|
| entries seen, of these in a grade nobody makes | 562, 363 → 501, 0 | 95, 55 → 96, 0 |
| units filled by workshops | 1,207 → 441 | 164 → 132 |
| units filled by merchants and flows | 493 → 1,638 | 20 → 258 |
| units given up | 1,623 → 1,436 | 668 → 545 |
| coins in the accounts at the end | 4,229,392 → 8,846,044 | 1,096,564 → 1,932,289 |

- The condition to stop was not met: before the change only workshops with a better grade filled the entries nobody makes; no carrier and no player did.
- Built: `GameDatabase::grade_to_order`, used by the places (`requests/town.rs`) and the sites (`sites/orders.rs`).
- Decision: the test for a shortage runs on the grade that is ordered. Home-grown goods in the lowest grade do not count against a wish for Mid.
- A save may hold an old Low entry beside a new Mid one until its deadline, at most 8 weeks.
- Goods whose market carries none of the made grades: none in either world.
- Checks: `fes-data` 198 of 198; `household_orders`, `requests_town`, `one_board`, `requests_post`: 66 of 66. With the rule switched off exactly its own test failed.

## E. Task K3: a site orders what the market lacks

### Built
- `agents/sites/orders.rs`: once a week, after all sites have bought and left their bids, each site shrinks its orders to what is still missing, raises the rewards nobody has answered, and orders what four weeks of work need and no market in reach offers. One order a good.
- `Poster::Site`. The id is `(id * 3 + kind) * goods + good`. `agents.requests` is version 8, `stats.history` 28; the tags of coins owed to the old posters are unchanged.
- A delivery (carrier, flow, player, member maker) goes to `got`. The market buying of a site leaves out what takers hold or have on the road.
- A site that is given up: its orders end, the coins go back to the treasury, house or player. A house's `set_aside` rises again by them.
- `agents.buildings` keeps a row for each site that has ordered (place, builder, bill). It stays until the books of the quarter are closed and the board holds nothing of the site; its number is not given again before.
- `Docs/GDD/02_Data_Formats.md`: the two versions.

### Decisions
- Room of a site = the open and reserved part of its order. So `got`, open and on the way never exceed the bill, and a loaded save that breaks this is refused.
- Coins: the purse pays the bids of the week first, then the rewards that rise, then new orders. `promised` counts what is still needed less what stands in the accounts, at least 0. Material that came early is not deducted.
- Material paid from an account is `SiteGoods`, the coins laid in are `Deposit`, those that come back `Withdraw`. A house's coins for its site count as saved, not as living costs.
- An entry of a site keeps `payer = -1`; the builder comes from the register. An entry with another payer is refused on load.
- A delivery ends the idle weeks.
- The player's own site is an own request: not shown, and `TakeRequest` refuses it.
- A returned part of the player's deposit goes to the purse, not back to the bank.
- Views: `poster_kind` 2.

### What changed against the plan's names
| Plan | Code |
|---|---|
| `order_missing(ctx, at)` | `Desk::new(ctx, at, …).pass()`: it also needs the lords' parts and the coins of the bids |
| `withdraw(world, site)` | takes the context, for the events |
| `poster_account(poster, payer)` | also takes the world: the builder of a site is in the register |
| escrow by sector in `stats/aggregate.rs` | `Account::principal(world)` in `stats/account.rs`, used by both readers |
| `units - got - reserved` | `reserved` is `coming_to`: lots, carts and flights |

### Differs from the plan
- The grade is not simply Low but the lowest a recipe makes [Lead 12-30].
- `it_orders_four_weeks_of_what_is_missing` checks the temple's 24 by the function and the whole week on the harbour yard of the K2 tests (68 stone, 21 lumber).

### Behaviour to know
- An order stays open while the market offers the good again, until the bill is met or the deadline comes.
- The bids of the week and the order show the same lack.
- A builder whose whole purse is pledged by bids orders nothing.

### Tests
- New: `tests/site_orders.rs`, 23 tests, with all eleven of the plan. One each in `makers_answer`, `lookup_tests`, `escrow_tests` and `agents::buildings`; cases added in `least` and `treasure`.
- They were written before the code but could not compile without it, so no run showed them failing first. `the_player_does_not_answer_its_own_site` and the second half of `a_number_in_the_books_is_not_given_again` came after it. Instead 21 faults were put into the finished code one by one. 20 were caught at once. For the 21st (an order of a site that is gone, on load) the test was refused for another reason; it now checks the reason, and catches it.
- For the poster kinds, the tests cover the id, the owed coins and a save in the middle of an order.

| Older test touched | Reason |
|---|---|
| `site_week::no_stone_no_wages_no_step`, `after_a_year_without_progress_it_is_given_up` | coins of a site now also stand in its orders |
| `makers_answer::an_order_is_filled_before_a_site_of_the_place_buys` | the site orders too; it counts only the workshop's order |
| `world::works::tests::a_site_takes_the_lowest_free_id…` | `free_site` leaves out the numbers still in the books |
| `one_board` | one more kind in a `match` |
| `auction_title_tests`, `handover_tests`, `spoilage_tests`, `facility_closing`, `requests_aggregate` | `land_flights` takes the context |
| `merchant_ownership`, `production_accounts_tests`, `journal_archive`, `stats_series`, `old_save` | version 27 → 28 |

### Checks
- Last run before the commit, by name: `site_orders`, `site_week`, `requests_*`, `one_board`, `coin_conservation`, `makers_answer`, `merchants::`, `state_projects`, `treasure`, `views`, `web_*`, `lord_works`, `household_orders`, `dispositions_world`, and the save, version and escrow tests: **728 run, 728 passed**.
- `cargo fmt --check` clean. `cargo clippy --all-targets --all-features -- -D warnings` exit 0.
- Client: `english`, `journey`, `desk` and `english-screens` (Node) pass.

### Not run
The whole suite, any long run, the time of a week, and the build of the native client crate. By a search it calls none of the changed functions.

### Older tests that may turn red
Tests that let a world with tile roads run for months and read coins or stocks: sites now lay coins into orders, and merchants carry stone and lumber to them. Tests that pin `stats.history` 27 or `agents.requests` 7 outside the list above.

### For the client's builder
`journey.js` and `english.js` name the new poster ("건설 현장", "Building site"). Nothing else of the screens was changed.

### For the next task
`Request` gets `chest_part` in K5; the refund of a site is in `settle::refund`. A new kind of builder needs `sites::payer`, `purse_left`, `fund` and `consign_landed`.

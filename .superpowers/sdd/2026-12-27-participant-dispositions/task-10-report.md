# Task 10: Farms of a house (G6)

`agents.local_rule` stays version 1 with one more column (`farm`, by node: the type of the farm the house builds, or -1), so a save made before this commit does not load.

**For the balancing, an extractor's farm with the values of `data/free`:** the price is 500,000 (field) + 50,000 (cash) + 15,000 (seed of a grain farm at base price) = 565,000, so it needs an expected profit of 565,000 / 3.2 = 176,563 a year, about 3,400 a week; with a new family (+100,000) 665,000 and 207,813 a year, about 4,000 a week. For comparison, at base prices a grain farm sells 120,000 a week and sows 15,000; wages and upkeep are not taken off here, and nothing was measured.

## To decide: who can found a farm at all

Not a fault of the code, but two rules of the plan hardly meet in the data:

1. **No town has fields.** Every farm type asks for a terrain tag of the place, and no city of `data/free` (8) or `data/fullscale` (250) has one. The state's farms stand in villages for the same reason. So the houses of towns, and the kings, who build at the town they hold, never found a farm; an improver there paves, a matcher whose neighbour finished a farm builds nothing.
2. **An extractor never compares.** The toll belongs to the house of a town, fields to villages. A village's extractor sees only the farm, a town's only the road. The comparison of P-h is built and tested in a map whose town has fields.
3. **"Farm" is what the state calls a farm:** every primary type that is not the state's, so a quarry or a logging camp too. An improver whose people lack food takes the type whose output is dearest, as the state does, and that need not be food.

I changed no rule. Proposal: leave 1 and 2 as they are; for 3, let the improver take only types that make a necessity.

## Built

- **`agents/state_projects/on_land.rs`** (new, shared with the state): `NewLand` (room of a place, the dearest type, first costs) and `Opening` (what an opening takes, and the opening itself). `open_facility` is now one call of `Opening::open`; the state's rules are meant to be the same as before.
- **`agents/local_rule/farm.rs`** (new): `FarmLand` (the choice), `open_farm`, `is_lords_farm`, and the two steps of the system. `FarmLand::admits` is the **one place where a kind is admitted**, for the choice and for `open_farm`.
- **`works.rs`:** `Payback` replaces `repays` and serves road and farm; `soonest`; the farm arm of `begin`.
- **`agents.local_rule`** opens built farms in any week. In the year's first week it gives up those that have waited since an earlier week, as the state does; the material is lost.
- `finish_works` finishes only works on roads. `sites::give_up` clears the type. `Seeding` is not spending on living (P-m).
- `listing_room`, `lent_share_limit` and `paid_issue_facility` give 0 for a house's farm. `buy_back` touched only rows of households before, so it needed no change.
- **The three ends needed no code:** closing and auction already cancel every row and pay its holder through `pay_share_holder`; a bankrupt farm keeps the row until it is sold. Each has its own small test.

## Decisions

- `open_farm` returns `Option<usize>` and is `pub`, for the tests. It gives `None` and changes nothing if the type is not admitted, the house has no built field on the tile, the seed cannot be bought, or the coins above the keep do not cover it.
- The price that must pay for itself is everything until the farm is open: field, cash, seed, and the stake of a new family.
- Room counts a field that a house has begun, for the state too. A field the state has planned at the place goes first (G7).
- Where road and farm pay back equally fast, the road.
- While a farm is under way the review also keeps what the opening takes.
- Two houses that buy seed from one market in the same week go by node; the second waits a week if nothing is left.
- A load refuses a farm type that is no farm, a type without a field and a field without a type.

## Tests touched

- `lord_works.rs`: `Manor` is public and has `stock_of` and `choice`; `an_extractor_paves_only_where_it_takes_the_toll` asks `Payback`; `a_matcher_follows_what_a_neighbour_finished_this_year` expects a farm where it expected nothing, in a town with fields.
- `common/land.rs`: `LandMap::fertile`, Middle City with fields. `treasure.rs`: one kind more in its unit test.

## Checks

- `cargo nextest run -p fes-sim --all-features lord_farm an_extractor_paves a_matcher_follows a_houses_outflow`: 23 tests run, 23 passed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- Before the code 16 of 16 tests of `lord_farm` failed, all at the same line of their set-up (no farm was offered), so they were not seen failing one by one. Their first set-up was a town; that is how point 1 above came up, and they stand in a village now. `the_house_of_a_town_founds_no_farm`, `a_farm_whose_seed_is_not_sold_drops_out` and `a_site_given_up_takes_its_type_with_it` were written after the code.

Not run: the tests of `state_projects` and `share_capital`, whose code changed here (order: only new and changed tests), the whole suite, the full map, any long run.

## For the join and later

- Era change: `open_farm` and the state share `Opening`, so `(method, first)` goes in there; the check for an unlearned kind belongs in `FarmLand::admits`. `investment.rs` has its own code for the stake of a new family; I left it alone.
- `BuyFacility` (the player buys a facility from its group) leaves share rows as they are, so the house keeps its part under the new owner. G6 names only closing and auction.

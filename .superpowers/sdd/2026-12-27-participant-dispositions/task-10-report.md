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

## Fit of Tasks 9 and 10 to era C and the building race

On `claude/upbeat-brown-1057qd`, on top of rust-port `61c078a2` and the repair of the aid choice. Task 9 and P-h are three commits as they came (`5de6b999`, `55b38a43`, `1d416834`); they compile and pass clippy without a change. **The fit of Task 10 stands inside its moved commit** (`0993463c`, taken as `75dd6896`): alone it does not compile here, because it names `Founder::Owner` and `starting_method`, which era C removed. Then the first report and `7f96bc9d` as they came.

### Where two sides met, and what I took

| Place | Taken |
|---|---|
| `local_rule.rs` | The farm check stands in `validate`, `on_loaded` is gone; `Roads` and `roads_between` are `pub(crate)` (as `2cce96e0`) |
| `sites.rs` | The code of K1-K2; `give_up` also clears the farm of a house |
| `state_projects.rs`, what the state opens with | Era C whole: `NewWorkshop::of_state`, the later method only from what lies above the reserve's target, else the first from the reserve, `method_turn` |
| `on_land.rs`, dearness | The usual price (era C), not the base price. This place had no conflict mark |
| `on_land.rs`, `Opening` | Carries `method: Method` in place of `starting_method`; `open` sets `method_turn` and buys the first costs. The state and a house both open through it, there is no second copy |
| `on_land.rs`, `NewLand::dearest` | Whether a type can start is asked of the caller, as a closure: the state asks `of_state`, a house its own choice |
| `state_projects_seed_tests.rs` | Only the call changed (`opening`, then `Opening::open`) |
| `tests/main.rs` | Only `lord_farm`; `long_run_report` of that branch does not exist here |

### How a house chooses the method (`FarmLand::start`)

- The founder is `Founder::Group` of the family of the place. Of the methods it may use there, with room by M5 and the machines on sale, it takes by `best_start` the one that earns most among those whose whole price (field still to pay, cash, first costs, stake) lies within the coins above the keep.
- **Unlike the state, a house tries the methods between the newest and the first**, as `best_start` does for every private founder.
- **Where it can pay none in full, the plan counts the type's first method**, and the house saves for that. So a house that has not the coins for the machines does not save for them; it takes the later method if it has the coins when it plans or opens. The plans do not say what a house saves for; this reading keeps "the first method needs neither" and changes no price of Task 10. Say so if it should save for the later one.
- `next` (price), `Payback` (gain), `still_takes` and `open_farm` all go through this one function, so they mean the same method and the same coins.

**If the machines have become dearer since the plan:** the method is chosen again in the week of the opening. The house pays the higher price if all its coins above the keep cover it. If not, it takes the next best method it can pay, at the end the first, and opens in the same week; no machine is bought, and what it had set aside beyond the price stays set aside. It never waits for a price to fall.

**Where the place has no family:** the owner is founded with the farm, so the choice is made for `Founder::Group(-1)`, whom the code treats as an owner without a group; its stake joins the price.

**A right that is kept:** `may_use` does not read the group today (patents are package D), so a right that one group keeps from another cannot be set up. The test uses the other thing that shuts an owner out: the only methods of a type belong to a node that is not finished.

### Tests

New in `lord_farm.rs`: `a_house_founds_as_its_owner_may` (machines there and paid: method 2, `method_turn` the week, 26 gears gone, coins conserved; one gear too few, one coin too few, or the method not known: method 1, none bought), `a_house_takes_the_next_best_method`, `a_full_place_gets_a_farm_of_the_first_method`, `a_right_the_owner_has_not_shuts_the_house_out`, `a_family_founded_with_the_farm_takes_the_best_method_too`, `the_price_of_a_farm_holds_from_the_plan_to_the_opening`, `dearer_gears_are_paid_from_above_the_keep_or_left`, `an_extractor_counts_the_harvest_of_the_method_it_pays_for`. They were written after the code. Two more for rules that no test held yet: `a_crop_whose_price_is_usual_is_not_dear` (usual, not base price) and, in `era_founding.rs`, `a_state_keeps_its_target_from_the_machines` (a later method only from above the reserve's target).

**No expected value of an older test changed**, only signatures. Two helpers are new: `fiscal::systems_in` (a world that begins with a span of eras) and `Manor::living`.

**Do the tests notice a fault?** Eleven small faults were put into `farm.rs`, `on_land.rs` and `state_projects.rs`, one at a time (another did not compile). Ten make a test fail, two of them only since the two tests above. One is noticed by none: that the state opens a type without first costs whatever its reserve holds (`first.total() == 0`). That line is era C's, unchanged.

### Checks

- `lord_farm`, `lord_works`, `era_founding`, `state_projects`, `method_change`, `investment`, `share_capital`, `subsid`, `local_rule`: 232 tests run, 232 passed. After `7f96bc9d`, `lord_farm` and `lord_works` again: 48 run, 48 passed.
- `cargo fmt --all --check` and `cargo clippy -p fes-sim --all-targets --all-features -- -D warnings`: clean. All files touched stay under 1,000 lines.
- Not run: the whole suite, any sweep, any long run (order).

## Company tax deducts the luxury tax a shop withholds

Commit `64c09b65`, one commit of its own on top of the fit above.

**The fault, seen in a test first:** a company sells for 60; the shop withholds 4 of luxury tax, 2 of commission and 3 of storage; the goods cost 21. Its taxable profit was 34 and is now 30.

### How it works

| Where | What |
|---|---|
| `agents/purses_systems.rs`, `pay_household_sales` | After each sale is settled, the tax withheld from it (after `apportion_tax`, in the coins the seller did not get) is noted at its goods row. One place for home, abroad and agency sales |
| `stats/journal.rs`, `withheld_taxes` | Goods row and coins. Only the latest turn's notes are kept |
| `tax_books/postings.rs`, `goods_rows` | Beside `GoodsRevenue = sale.value` (gross, unchanged) it books the noted tax as `Fee`: same seller, same posting, same currency, same conditions |

- **Kind:** `Fee`, no new kind 27. The kind is read only by `is_revenue`; a commission withheld from a sale is a `Fee` already, and entries are never merged, so the posting still tells the two apart.
- **Not the way of `foreign_household_commissions`:** that finds a charge through the currency flow of a foreign sale. A sale at home has none, and a foreign sale whose seller is left with nothing to convert has none either (tested). A note at the goods row serves all three, so there is no second way for the same charge.
- **Nothing new is saved, no section version is raised.** Sale and booking are in the same turn: `settle_spending` runs in the pricing system (`economy/pricing/mod.rs:138`) or in `purses_systems.rs:43`, `settle_weekly_company_tax` in `finish_turn` (`pipeline.rs:330`); a save is made between turns. The replay of observations (testing feature only) carries the notes and refuses one that is larger than its sale.
- **Orders:** the note is made only from what `settle_spending` withheld from a shop sale. An order that books its goods at the lesser value makes no note, so nothing is deducted twice.
- No coin moves otherwise. The annual tax, GDP and the statistics were not touched.

### Tests (`economy/pricing/reprice/withheld_tax_tests.rs`)

| Order | Test |
|---|---|
| (a), (b) | `a_company_is_taxed_on_a_sale_without_the_luxury_tax_withheld`, at home and abroad; `a_sale_that_leaves_no_receipt_deducts_its_tax` |
| (c) | `only_a_company_whose_sale_is_taxed_deducts`: also a seller outside company tax |
| (d) | `the_deductions_of_a_place_add_up_to_its_tax`: 1 and 3 of 4, also with the second seller abroad |
| (e) | `the_forecast_and_the_books_tax_a_sale_alike` |
| more | `the_consignor_deducts_the_tax_of_an_agency_sale`, `a_week_deducts_only_its_own_sales`, `replay_brings_the_tax_withheld_from_a_sale` |

- The first six were run before the code and failed. The last two were written after it. The set-up of (e) was changed after the code: its tax is now a quarter, so the books round nothing, and only the households of the place shop.
- (e) sets commission and storage to 0. The forecast takes the commission from the gross value, the shop from what is left after the tax, so with a commission the two differ by a little. That is older than this change and was left alone. The cost of the goods is added back, because the forecast leaves it to its caller.
- **No older expected value changed.**

### Checks

- On the final code: `withheld_tax`, `replay`, `tax_books`, `purses`, `market_tests`, `reprice`, `coin_conservation`, `stats`: 373 tests run, 373 passed (afterwards only comments of one test were moved, and its module was run again).
- Before the last tidying of `goods_rows` (same behaviour, less nesting), a wider set: 739 unit tests of pricing, intermediation, tax and stats, and 129 integration tests of coins, taxes, purses and households, all passed.
- `cargo fmt --all --check` and clippy (`-D warnings`, all targets, all features): clean. `stats/journal.rs` was over 1,000 lines before (1,141, now 1,163).
- Not run: the whole suite, any sweep (order). The client needs nothing for this change.

## Repairs after review 1

Two commits: `a839996d` (the five points and their tests) and `cbd3cd07` (the red mine test, a test only). They stand on top of the first workflow commits of the split check and touch none of their files, so they can be moved alone.

| Point | Repair | Test (`tests/lord_farm.rs`) |
|---|---|---|
| 1. The farm of a house keeps its shares closed | `Desk::is_closed`: such a farm is not regrouped, and a refill by the family brings the coins and no new share | `a_refilled_farm_issues_no_shares`, `the_shares_of_a_farm_are_not_regrouped` |
| 2. The player buys such a farm | `BuyFacility::apply` calls `write_off_facility`, as the auction does: the house gets its part of what the family received, and the row goes | `a_bought_farm_takes_the_row_with_it` |
| 3. An extractor | Of the methods the house can pay, the best one that pays back in time. If none does, as before | `an_extractor_takes_the_best_method_that_pays_in_time`, `a_built_field_opens_though_no_method_pays_in_time` |
| 4. The room of a place | `NewLand::has_room` counts the state's projects on the land in both caps | `a_mine_under_way_leaves_no_room_for_the_last_field` |
| 5. A recipe without an aid | `RecipeSite::run` weighs it once | none: speed only, the results are the same for every recipe the data can make (see below) |

Five of the six tests were red before the code. `a_built_field_opens_though_no_method_pays_in_time` was green: it states what already held, so that point 3 does not break it.

Decisions:

- **Point 2:** the family first repays the farm's bank loan from the price, as before. The house's part is counted on what is left, by the count of shares, and the family pays it: the same way as at an auction.
- **Point 3:** the choice of the method and the later check of the works list now use one calculation (`FarmLand::payback`): the whole price of the field plus what it takes to open. It takes the place of `profit`.
- **Point 4 also reaches the state's own planner.** `neediest_land` asks the same `has_room`, so the state too no longer starts a field at a place whose last room is taken by a project under way. I left that: the cap is one rule for both.

- **Point 5 turned one unit test red, and I had not run it:** `investment::margin_tests::the_higher_grade_is_priced_at_the_town`. It kept the kind of the aid (`Quality`) and emptied its lines, so it relied on an aid that costs nothing. The data takes the kind from the first aid line, so no such recipe exists. The full run found it; `37516599` gives the test one aid line with a price of its own. The tests of all callers of the calculation then ran: 158 of 158 passed.

### The red mine test

`metals_rights::a_mine_whose_output_grows_holds_the_fee_on_the_day_it_is_asked`. **No fault of a rule or of the code: the sample world only moves in another way.** The last week in both runs of the old test:

| | Ore in store after the week | Buffer before the week | Cash before → after | Dividend | Income |
|---|---|---|---|---|---|
| Base `61c078a2`, run 1 | 2,846 | 1,359,098 | 3,395,097 → 3,740,997 | 38,253 | 384,153 |
| Base, run 2 | 2,326 | 1,359,098 | 1,670,297 → 2,055,154 | 0 | 384,857 |
| `a5486878`, run 1 | 2,846 | **1,492,868** | 3,528,867 → 3,874,756 | 38,253 | 384,142 |
| `a5486878`, run 2 | 2,326 | 1,359,098 | 1,536,697 → 1,921,554 | 0 | 384,857 |

- The mine digs, sells and earns the same on both heads (ore at 943 in the shop, the crown takes the week's metal), and no coin goes to a wrong place. Only the buffer of run 1 differs, by 133,770. The old test measured the income in run 1 and set the cash of run 2 from it, so a difference larger than half the dividend (19,126) turned it red.
- The buffer is 26 weeks of costs at the market's price of tools. In week 46 of run 1 the price of `hand_tools@mid` at the mine's market goes 37,197 → 42,272 instead of down to 36,693, because the clay pit next to it bids for one tool in that run and not in the other.
- By bisection, the first red commit is `64c09b65`, the company tax that deducts the luxury tax a shop withholds. From week 0 the trading companies keep a little more coin (one of them 8,506 instead of 6,770), so their trade goes another way. `b7fface2` and `89c4892d` before it give the numbers of the base.

The test now states its last week: what the mine dug this year, what it digs in the week, the crown as buyer at 8,000 a unit, the buffer read in that same week, and the cash. No year is run and nothing is carried from one run into the other.

- It holds the same rule: the fee of the year just ended, its last week included, is there on the day it is asked, and no dividend is taken from it. A second case shows that a mine that has saved enough pays a dividend in the same week (38,253, as before), larger than what the first mine has left over the fee. So the first case is one in which the dividend would have broken the fee.
- **With the saving switched off it fails:** without this year's output in the fee the mine is 22,429 short, without any saving 119,714 short.

### Checks

- After the five repairs: 339 tests run by name (shares, farms and works of a house, commands, closing, state projects, recipes, eras, caps, bankruptcy, mines), 338 passed, the one failure was the mine test above.
- After the rewrite of the mine test: `metals_rights`, `lord_farm`, `lord_works`, `share_capital`, `state_projects`, `recipe_profit`, `player_commands`: 194 run, 194 passed. The mine test then took its buffer from the week itself, and `metals_rights` ran again: 44 run, 44 passed.
- `cargo fmt --check` and clippy (`-D warnings`, all targets, all features): clean on the final code.
- Not run: the whole suite, any sweep (order). The client needs nothing for these repairs.
- Not touched, as ordered: the way back at unusual prices of a tool, seed sold out at the new year, stricter tests of a hand-made save.

# Report: splendour, package B "The race" (Tasks S4 to S6) and ordered treasure

Commits in order: `b6177984` (S4), `81f05cf1` (ordered treasure), `5c9a5d05` (S5), `c8212929` (S6). Base: `ba184e4f`.

No rule and no value of the plan was changed. Where the plan names something the code does not have, it stands in point 1 and in the tables.

## Please look at these first

1. **Three things of the plan do not exist in the code as named.** Please confirm the reading.
   - S5, "arrears" of a bond: `BondTable.overdue` is never set for companies. `behind_weeks > 0` is used.
   - S5, coins promised to a site: a firm cannot promise any, `WorkHolder` has no group. Only houses have that protection (S4).
   - S4, `treasury_at_target`: exists nowhere. `raw_state_excess(..) >= 0` is used, as other places do.
2. **S6: the first week after a faster pace.** The purse part of a week is measured by the wishes of the week before, as for every change of wishes today. So in the first week after a close a place may spend more than that week's spare part. It never pays coins it does not hold (the purchase is cut to the cash). From the second week on the spare part holds; the test measures that week. Nothing was changed.
3. **With `race_permille` 0 alone the world is that of package A only without the owners' purchases of S5.** They are a rule of their own with their own switch (S-r). `splendour_houses::without_a_race_splendour_moves_no_coin` runs 15 weeks with `race_permille` 0, once from empty figures and once from huge ones: same coins, prices and records. No owner has closed a year in that time. The comparison with the earlier commits (see Checks) sets both switches to 0.
4. **The code of S5 was written before the first run of its tests.** So each of its rules was then broken alone, 13 faults, and each turned at least one test red. The test of the moved seat was seen red first.

## Ordered treasure (`81f05cf1`)

- **Correction of point 4 of the report of package A.** That point no longer holds: treasure that a place orders now joins the treasure of its households when it arrives, by all four doors (maker, detailed merchant, aggregate flow, player). It counts in the figure from then on and does not stand for sale. The old file had already been corrected once (`ba184e4f`), before the answer came; it is left as it is.
- A place asks for one week of treasure, for four weeks of anything else (`weeks_ordered`). A wish that is not met does not pile up.
- A full shelf stops no ordered treasure, for it takes no room there.
- **Confirmed: only a place can be such a buyer.** `Poster` has three kinds; a facility orders inputs, and a site takes the goods of its bill, and no bill names treasure.
- "On order" is what the request still holds (open and reserved). Flows under way are paid and not counted; the wish of each week is a new one.
- Left as they are: what households lay on their own shelf cannot fill their own order and still counts as offered in the scan of the place; a maker's own load is held to the room of the shelf before it meets an order, for every good.
- Detailed merchants run beside each other, so a job notes its treasure (`JobState.treasure_deliveries`) and it is laid by afterwards in the order of the jobs. One and eight workers give the same world.
- `SYS_MARKETS.md` says so in one line.

## S4. Houses and the king

### Built
- `agents/splendour/houses.rs`: `extra`, `race_extra`, `coming_extra`, `show_off`. `house_demand.rs`: one `Table` for what a house uses up and what it shows. `investing.rs` leaves the coming extra aside (S-g).

### Decisions
- The reserve is the keep plus the larger of `set_aside` and what the house has promised to sites.
- The extra buys only goods that show, without treasure (S-l), Best before High for each base good.
- The race of a week stands in a column that is not saved and is cleared at the close. `noble_outflow` starts from it, so a loud week buys no treasure on top (S-j). No new kind in the journal.

## S5. Owners

### Built
- `agents/splendour/owners.rs`: `OwnerSystem` (id `agents.splendour`, right after `agents.nobles`, a thirteenth of the groups each week), `owner_budget`, `may_show`, the costs of the last four quarters by group. Section `agents.splendour` has two more columns (`costs`, `closed`) and keeps version 1; damaged values are refused.
- Kind `OwnerConsumption` (tag 57) in `stats/journal.rs`, `stats/save.rs`, the fiscal book, the closing week's sales, the cash table (line "소유주 과시 소비") and the macro accounts. It is a sale for the seller and no cost of the buyer; the tax books themselves needed no change. `journal.rs` and `save.rs` did not grow; `aggregate.rs` became shorter.
- `stats/journal/week.rs`: `week_across`, which names the real receiver of a payment across a border.

### Decisions
- Costs count for the group with its facilities and merchants. A payment inside the group is none, also across a border. A branch abroad counts in the coins of the seat; when the seat moves, the costs of the year are converted.
- `SurplusLevy` counts as wages. `MetalPurchase` does not count: coins for metal.
- Coins laid into the firm's own order count when the goods come.
- Loans of the group's merchants and facilities count for the arrears.
- Goods from the firm's own shelf are no show: the coins would come back to it.
- A quarter in which a firm was founded counts as closed.
- Known edge: payments of the very week in which a seat moves, made before the move, are read in the new coin.

## S6. The rich of a place

### Built
- `economy/pricing/luxury.rs`: `LuxuryWeights`, `luxury_weights`. It replaces the three copies of the wealth effect in pricing, forecast and bids (S-m). `place_pace` in `agents/splendour.rs`. One `bool` a good in pricing, one choice in the loop, no second pass.
- `testing/wishes.rs`: what each of the three readers wishes of a shelf.

### Decisions
- The pace comes after the cap of the wealth effect: at the cap of 4 and pace 1900 the weight is 7.6 times.
- Treasure on a shelf shows, so it feels the pace too. `shows` is taken as it is.
- Foods of a group (fresh and preserved) take their wish from the same function before the group shares it out. So fine food feels the pace and plain food does not. This has a test of its own (`fine_food_feels_it_and_plain_food_does_not`).
- The needs come first as before: the part of need, its budget and the alms do not read the pace.
- Village markets were not touched (point 1 of the report of package A is with the lead).

## What changed against the plan's names

| Plan | Code |
|---|---|
| `luxury_weights(..)` in pricing | `economy::pricing::luxury::luxury_weights`, with the choice in `LuxuryWeights::of(shows)` |
| `NodeDemand::of`, `work_out` | the wish of a bid has its own method `NodeDemands::wish` |

## Tests

- S4: `splendour_houses` (14: the eleven of the plan and three more).
- Ordered treasure: `ordered_treasure` (7), two in `household_orders`, one each in the order tests of `custody_transit_tests` and in `detailed_freight_tests`.
- S5: `splendour_owners` (12: the ten of the plan and two more), 4 unit tests in `owners.rs`, one in `relocation/tests.rs`, one in `disclosure_tests.rs`.
- S6: `splendour_places` (7: the six of the plan and the one on food). Seen first with a pace that did nothing: 5 of 7 red. Two of these reds had a reason in the test and not in the rule: an unknown place name in `the_three_readers_agree`, and wishes too small to buy a unit in `nobody_spends_what_is_not_left`. So 9 faults followed. One of them (the forecast let every good feel the pace) was first not seen; the test now compares every good of the three places and not only the fine ones. Then each fault turned at least one test red.

| Older test touched | Reason |
|---|---|
| `houses_consume`, `splendour_hosts` | visibility of helpers only |
| `household_orders` | treasure is left out of the check of four weeks and has its own |
| `employment_tests` | a helper for the cell of a load |
| `fiscal_state`, `cash_tables_tests` | lists of kinds: the new one added |
| `disclosure_tests` | the helper is shared by two tests |
| `splendour_figure::a_damaged_show_is_refused` | four damages of the new columns |

No test was removed and no expected number of the economy was changed.

## Checks

| Task | Filter | Result |
|---|---|---|
| S4 | houses, splendour and the places touched | 339 run, 338 passed, 1 failed (an arithmetic slip of the new test); after the repair 191 run, 191 passed |
| Ordered treasure | orders, merchants, freight, transit, requests, splendour | 667 run, 667 passed; after splitting one function 27 run, 27 passed |
| S5 | splendour, tax books, stats, fiscal, cash tables, disclosure, relocation, macro accounts, banks, nobles, journal, build | 423 run, 423 passed; after a repair for clippy 117 run, 117 passed |
| S6 | `splendour_*`, `household_reach`, `fresh_first`, pricing, `demand_forecast`, `bid_pass`, `name_demand`, `metals_treasure`, `household_cash`, `wholesale*`, `ordered_treasure` | 197 run, 197 passed |

`cargo fmt` and `cargo clippy --all-targets --all-features -- -D warnings` are clean after each task.

**Switches off.** With `race_permille` 0 and `owner_permille` 0 a digest of 30 weeks of the sample world is the same: S4 as package A; S5 and S6 as the commit of ordered treasure.

**Time of the pricing step (S6), by `probe`.** The free data, 60 weeks, the first 4 left out, one worker, optimised build, three runs each in turn. Sum of `economy.pricing` in ms: before 133.0, 112.0, 112.0; after 109.3, 104.8, 108.9. Not slower. The large data set was not timed.

## Not run
- No sweep, no whole suite, no long run, no other measurement. `fes-golden check` is suspended.
- No fault injection for ordered treasure; its tests were seen red first (9 of 34).

## Older tests that may turn red
- Tests outside the filters above that count the systems of a week, list the kinds of the journal, or read how many fine goods a place or a house buys after a quarter has closed.
- Tests that read the coins of a firm more than a year into a world: an owner now spends idle coins.

## For the client's builder
- A new cash line "소유주 과시 소비" and the kind `OwnerConsumption`. The ladder still shows neither pace nor zeal.

## For the next task
- S7: the pot reads `quarters`; S4 to S6 changed nothing in it. `Splendour` now also holds `race` (not saved), `costs` and `closed`.
- S7: a new column of the section goes into `fit`, the save and `are_sound`.
- S9: `Docs/GDD/02_Data_Formats.md` lacks the two columns and the kind.
- For the balancing notes: at a faster pace a rich town buys up to twice as many fine goods, a town without spare coins none more.

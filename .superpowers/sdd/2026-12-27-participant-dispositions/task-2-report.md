# Task 2: houses as consumers (N1 to N4)

## Built

- `economy/house_demand.rs`: `buy_for_house`. `NobleSystem` calls it with 600 permille of the week's spending; the rest is wages. What it does not pay stays in the purse.
- `agents/local_rule.rs`: `LocalRule` (`income_year`, `income_last`; section `agents.local_rule`, version 1), `keep`, `needs`, `close_week` (in `finish_turn`, after `fiscal::close_week`).
- `opening_purses` takes the weeks: the opening purse passes `start.noble_purse_weeks`, `LocalRule::at_start` passes 52.

## Decisions

1. **Order of the goods.** By class; in a class by the best grade the market carries, then the lower price of that grade, then the lower id. The plan's test (600 for goods at 700 and 550) holds because the first is a luxury and the second a semi-luxury. For two goods of one class the cheaper comes first, as the text says.
2. **What goes on and what leaves a bid.** After all grades of a good, a rest under the price of its best grade goes on to the next good. A larger rest is unmet demand: it leaves a bid and stays in the purse.
3. **What it can want.** Only goods the households ask for now (`good_base_demand` above 0). Goods not yet in trade and furniture (made to order) are out.
4. **Treasure goods.** Solith, argen, jewellery and plate have the class `luxury`, so P-f makes the house want them. What it buys of them joins its treasure and is not used up, as with a household. This comes on top of the tenth.
5. **The place of N3** is the house's own node, and the capital for a royal house. A village's lord buys on the town's market, but only his village's supply is asked.
6. **Turn 0 closes no year.** The first closed year has 53 weeks, because the tax of year 1 arrives in week 52.

## For the lead to know

- `necessity_met` and `necessity_wanted` add up from the start of the year. One short week therefore bars necessities until the new year. Built as the plan says; if the lead wants the week alone, the two columns are not enough.
- Lots under an agency agreement are not bought, as in `treasure_demand::buy`. If only such lots stand on the shelf, the house leaves a bid.
- Task 7 has to add the toll part to `earner` in `local_rule.rs`.

## Checks

- 15 new tests: 13 in `houses_consume.rs`, 2 beside the code (which kinds are income; the first week belongs to the year before). They were run first against empty functions: 13 failed. The two that passed were `a_place_without_people_...`, which guards against a panic, and `coins_are_conserved_over_a_quarter`, which counted treasure purchases; it now counts other goods only.
- `the_year_closes_with_its_tax_in_it` sets the clock forward to week 52 and runs the whole week through the pipeline.
- Tests of the touched code: 604 (houses, metals, scenario, start, fiscal, requests, saves) and 466 (households, migration, settlement, credibility, accounts), all pass. The first run had one failure, in a new test's own set-up; it is repaired.
- `cargo fmt --check` and clippy with `-D warnings` clean.
- No older test was changed.

## Not checked

The whole suite, and 1 against 8 workers: after Task 3.

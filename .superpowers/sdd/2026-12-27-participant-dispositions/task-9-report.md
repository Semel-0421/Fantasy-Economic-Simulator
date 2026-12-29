# Task 9: Roads of a house (G4, G5, G7, G14)

Built on a merge of `origin/rust-port`. `agents.local_rule` stays version 1 with one more column (`set_aside`, by node), so a save made before this commit does not load.

## P-h, decided after this report

P-h compared the cost with the share of the route's *travel weeks* that the paving saves. A paving saves no travel time in this code (`Rates::tile`), so an extractor never paved. **Decision of the lead (12-29): the share of the route's *charge*** (W16 of the tile design). The commit "An extractor counts the charge that a paving saves" changes it:

- `Builder::saved` gives what the paving saves and the charge of the whole way, both **before the charge is rounded to whole silver** (`doubled_charge`, as `way_search.rs` does; decided by the session that leads this package). `repays` takes the two as they are, not as thousandths, so nothing is rounded on the way. Danger is not counted, no new number.
- `an_extractor_paves_a_road_whose_toll_repays_it` replaces `no_road_repays_an_extractor_today`: through `choose` and through the yearly review it paves with a toll part of 299,750 and does not with 299,749. With the old rule the test failed (nothing chosen).
- `an_extractor_paves_only_where_it_takes_the_toll`: the arguments of `repays`, and "nothing saved" for "no week saved". `each_type_sets_its_part_aside`: the comment only.
- Checks: `cargo nextest run -p fes-sim --all-features lord_works::an_extractor lord_works::each_type`: 3 tests run, 3 passed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean. Nothing else was run.

## Built

- **`agents/local_rule/works.rs`:** `choose`, `year`, `repays`, `builds_first`. A king builds at the city he holds, from his house's purse.
- **`WorkHolder::House(node)`**, code `-1000 - node`; the site is paid from `Account::Noble`, by what is above the keep; the road keeper finishes the work and takes the upkeep from the whole purse (G5: a duty) as wages where the road starts.
- **`set_aside`** falls by every payment of the site, not below 0.
- Map view: `MapWorkHolder::House(node)`.
- P-m: material, haul and hands of a work are not spent on living.
- A load refuses: a negative `set_aside`, a holder that is no house, a work away from the place of its house, a kind other than paving or farmland, two open works of one house, an open work of a house without a site.

## The points of the order

1. **Building race:** `open_site`, paid week by week; `world.works` stays at version 2.
2. **Readers of what is above the keep:**

| Reader | `set_aside` taken off? |
|---|---|
| `investing::step` (`desk.place`) | yes |
| `state_loans::part_for_state` | yes |
| `state_loans::fill_treasury`, royal house | yes |
| `sites::purse_left`, `works::year` | no: they spend or set that sum |
| `toll` and `relief`, `covers_keep` | no: they ask whether the house has what it lives on. The sum is above the keep, and a house that saves for a road is not poor |
| `needs` / `give_back` / `ask_back` | no: they ask what lasts until the next tax |

Readers of the whole purse are unchanged: weekly spending, aid, a town's request. They can melt the sum; the next review then lowers it to what is really there.

3. **G14:** `builders_of` in `investing::step` asks `builds_first`: an improver with an open site, or for which `choose` finds a work. `choose` is asked live in the week of the help, so it does not read `set_aside`. In a year's first week the help (finance, late + 29) runs before `year` (late + 31); `set_aside` is then still what last year's review left, less what the site paid.
4. **Coins gone in the middle:** the site waits and counts idle weeks; the sum stays set aside, so that new income goes to the work first. The next review lowers it to what is above the keep and fills it up to what the site still needs. After 52 idle weeks the site is given up; the sum is free or serves the next work from the next review on. Tests: `a_site_waits_when_the_coins_are_gone`, `a_site_given_up_leaves_the_sum_to_the_review`.
5. **A place that changes hands, a lord who is a player:** neither can happen today. `city_holder` and `lord` are worked out from the map, and every row of a house has a type. Site and `set_aside` hang on the node of the house, not on a person. If the player ever takes such a row, `year` and `builds_first` need a gate for it: the open site would go on being paid from the row's purse. The type itself is still missing for that case.
6. **Order:** `year` runs after both reviews; `agents.state_projects` plans earlier in the same phase. A tile of a planned state road or highway is left alone; a farm tile may be crossed.

## Decisions

- "A town" in P-g is a node of the city level. The first tiles follow the order of the way from the place.
- Only a tile of grade *road* is paved; a highway that lost its paving is the state's.
- A matcher looks at finished works of houses at the other end of its roads and ways over water, not of its trails; those of a state do not count. A farm there means no work until Task 10.
- With an open site `choose` is not asked; the target is what the site still needs.
- The haul of the material comes on top of the price, so a work can take a little more than was set aside. It is paid from what is above the keep.

## Older tests touched

- `royal_vote.rs`: the sample's roads are paved in `Realm::of`. One of its two nobles had a road to pave, and an improver with a work no longer lends (G14). One new test there, one in `state_loans.rs`, three kinds more in the unit test of `treasure.rs`.
- `long_run_report.rs`: the arm for the new holder.

## Checks

- `cargo nextest run -p fes-sim --all-features lord_works royal_vote what_the_royal_house_has_set_aside a_houses_outflow_is_the_weeks_alone`: 41 tests run, 41 passed.
- `cargo fmt --check`: clean. `cargo clippy --all-targets --all-features -- -D warnings`: clean. After that run only a comment was wrapped anew.
- Before the code the new file did not compile (no module, no holder, no column), so the tests were not seen failing one by one.

Not run: `works` and `roads::tile_tests` (order of the lead), the merged tree's other tests, the whole suite, the full map, any long run.

## For the next task

`choose` needs the farm for the improver and the matcher, `begin` its arm, and `finish_works` leaves a finished farmland as a road event today: Task 10 has to split that.

## After the review

"Repair of Task 9": a matcher followed a work along a trail too. The design means the roads that start at the place, for relief and works alike, so `followed` leaves trails out. `a_matcher_follows_along_roads_and_over_water_but_not_along_a_trail` failed before the change.

**Checks:** `lord_works` 20 run, 20 passed; `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` clean.

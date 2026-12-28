# Task 6: Nobles' capital, voice and the king's vote (G8, G9, G14, G15)

Built on `3b3305c6` (Task 5 with R8). Section `agents.local_rule` stays version 1.

## Built

- **G14, `help_state` in `economy/state_loans.rs`:** in their week of the quarter the nobles share what the king left lacking, each up to `lend_permille` of what it has above its keep. Improvers and matchers lend it free, a matcher only while its lord keeps the contract. An extractor keeps its share for new bonds of the state (`BondOffers.nobles_state`), on top of what it places anyway. The royal house gives through the king alone.
- **Asking back:** a noble under its needs without fund units or bonds sets `asked` on its loans, else it clears it. The royal house never asks.
- **G8 and G15, `agents/policy_system/royal_vote.rs`:** `weigh` calls `count_rulers` after groups and lobbying. First every noble with its voice, then the king with `weight_permille` of all the others together. `stance` is the table of the plan.
- **G9, `project_share` in `agents/state_projects.rs`.**
- **`LocalRule`** got `gate_income_year`, `gate_income_last`, `vote_dir`, `placed_sum` and `gifts_year`. A load refuses a negative sum and a direction that is not -1, 0 or 1.

## Decisions

| Point | Decision |
|---|---|
| `help_state` | takes all nobles of the nation whose week it is, not one house. One after the other, the first would lend all that is lacking and the order of the houses would count (C3). They share it by their parts. |
| `vote_dir` | 0 means no vote yet, so the first vote is +1 whatever the income was. It is stored at each review, also in a nation without an extractor. |
| `treasury_at_target` | measured at the review, in the year's first week, after the yearly tax of the households has come in. |
| Close of the vote's figures | the review reads them in the first week of the next year, so they close at the end of that week. That week's tolls, gifts and loans count for the new year. |
| The year's average | the sum of the weekly closes, divided by 52. |
| Gifts | a `CrownGrant` of a noble. No noble gives today, so the figure is 0 until a rule lets one give. |
| A house with both offers | is one buyer when its state sells new bonds; the coins kept for the state go first. |
| Player's tolls | `travel.rs` and `walk.rs` booked them as `Tax`; they are `RoadToll` now, or the gates' income would miss them. The state's receipts stay the same, the national accounts show them under road tolls. |
| Player's lobbying | was booked as `Fee`, the kind of the licences; it is `LobbyFee` now, as for the groups. **By V37 it is then not deductible from the company tax**; as `Fee` it was. |

No rule of the spec was changed.

## Older tests touched

| Test | Reason |
|---|---|
| `policy_commands`, `lobbying_is_done_in_the_companys_name_inside_the_nation` | asks for `LobbyFee` |
| `tile_tolls`, `a_trip_pays_each_nation_its_own_toll_and_needs_each_licence` | asks for `RoadToll` |
| `walk`, `a_toll_is_due_where_a_road_enters_another_region` | also asks how the toll is booked |
| `invest.rs`, `sell_bonds_like_row_by_row` | random `nobles_state`, which a resale must not touch |
| `write_guard_tests.rs` | the line that empties the crown's offers moved from `bond_desk.rs` to `credit.rs` (`clear_purses`) |

## Checks

- The tests ran first against empty stubs: 47 run, 18 failed for the missing rule, 29 passed.
- With the rules: `royal_vote`, `policy_commands`, `tile_tolls`, `walk`, the units of `local_rule` and `invest`, `write_guard`, the list of test files: 53 run, 52 passed. The failed one showed a house with both offers as two buyers, which could promise the same coins twice.
- After that repair in `bond_buyer.rs`: `royal_vote`, `investing_types`, the units of `invest` and `bond_desk`, `write_guard`, the list of test files: 75 run, 75 passed. fmt and clippy (`-D warnings`) clean.

## Not checked

- The whole suite: left to the `engine` check, as ordered. The full-scale data.
- How far kings and nobles move the steps over many years.

## For the join with the second builder's branch (read at `8cf42a85`)

- A trial merge of this head stops in the same eight files as one of Task 5; Task 6 adds none. `policy_system.rs`, `pipeline.rs`, `state_projects.rs` and `columns.rs` merge by themselves. For that `columns.rs` holds the same `i8` and `bool` columns as theirs, of which this branch uses `i8`.
- R8 meets their `share_buyers` in `asset_prices.rs` and `companies.rs`: `fund_buyers` takes no offers now, and `Buyer::offer` takes the world.
- **For you to decide, O1 with G8:** a calculating owner pays for lobbying from 50 permille of the nation's `last_influence`. That total now holds the votes of the nobles and the king, who adds half of all others. The owner then needs at least 75 permille of the rest. I changed nothing; my proposal is to leave it, since the king's weight is part of the review.

## For the next tasks

- **Task 9** changes `agents/state_projects.rs` too. Here it got `project_share`, one import, and in `plan` the three lines that make `budget`.
- An improver lends free whenever the treasury is short. When Task 9 gives it something to build, that comes first; the place is `part_for_state`.
- `agents.dispositions` and `agents.local_rule` are not in `Docs/GDD/02_Data_Formats.md` yet; the task for the texts can add both.

## R9: nobles help only while the treasury is still short (G14)

- `help_state` shares the smaller of `short_after_king` and what the treasury lacks at that moment. `lacking` in `state_loans.rs` works out the latter (arrears less `raw_state_excess`, never under 0) for `help_state` and `close_week` alike. `short_after_king` stays as it is.
- New test `nobles_help_only_while_the_treasury_is_still_short`: five rows for each of the three types. At its target nobody lends or keeps coins; a treasury that lacks less, by its excess or its arrears, gets only that; one that lacks more gets no more than the king left.
- `a_noble_helps_last_and_only_above_its_keep` and `the_royal_house_gives_through_the_king_alone` set the treasury short as well.
- Checks: before the repair 19 run, 18 passed, the new test failed (7,500 and 2,500 lent to a treasury at its target). After it `royal_vote` and `state_loans`: 31 run, 31 passed. fmt and clippy clean.
- On the balancing list, as you decided: the king's third in "the nation's influence" (O1 with G8), and that he abstains on the company tax and still raises its threshold by half.

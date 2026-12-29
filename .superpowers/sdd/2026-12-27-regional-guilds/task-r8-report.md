# Task R8: Open and closed guilds (CG6)

## Please look at these first

1. **`members_until` is the last week of the right, itself included.** An entry is first read in the week after it was made. With 3 weeks, only members take it in the first, second and third week after the making; everyone else from the fourth. Were the week named by the plan the first free one, the members would have had two weeks. 0 means open to all.
2. **The members' first right mostly holds outsiders back.** Makers fill from output already in the week of the making (R6). So for a closed guild the change is: merchants, flows and the player come three weeks later. An order with a short time to its deadline has less left for them.
3. **"A necessity" is a good of the class `necessity` in `goods.csv`.** Raw goods and materials have no class. An order for grain or flour is therefore no necessity, and a closed guild keeps it three weeks; bread is open at once. The sentence of the design ("no guild can hold back bread") holds for bread, not for what it is baked from.
4. **A right that runs is not taken back.** The judgement of the year counts for orders made after it. An order made before keeps what it was given.
5. **Seals: only the rule stands.** `seals_from` says High for open and Best for closed; nothing calls it yet, as seals come with R15.

## The year's order of steps

Still one place, `GuildBooks::close_year` in `regional_guilds/books.rs`:

1. `give_back`: cash above the year's spending, by the dues of a year ago
2. `collect_dues`: the dues of this year
3. `judge`: a closed guild gives its right up when `run out * 2 > ended`, else it has it again
4. the publication
5. the clearing: orders, sales and spending

R8 moves no coin.

## Built

- `regional_guilds/types.rs` (new, one file more than the plan): `OPEN`, `CLOSED`, `members_until` and `seals_from` as in the plan, `craft_style`, and the question for an order.
- `craft_style` answers for craft guilds only. The second style of a merchant guild is the cartel, and it must not be read as "closed".
- The style is drawn from the stream `agents.dispositions.craft` with shares of its own. A save in which a craft guild has "no type" keeps it: such a guild is open.
- `Request.members_until`, at the end of an entry's record. The section stays at version 6, which is new in this plan; the same holds for `right_off` in `agents.regional_guilds`, version 1.
- Refused at load: a first right that is over before the entry is read, or at an entry of no guild or of a merchant guild; `right_off` at a guild that is no craft guild, or of another length.
- `visible_from` (merchants) and the flows leave such entries out. `take_from` answers for an outsider: no way, then the members' weeks, then too far.
- The player is a member with an open workshop of the trade **and** the yearly fee paid, as `member_of` has it.
- The view shows the type of a craft guild without a change: it shows every guild's style.
- Keys in both sets: `guild.open_permille` 500, `guild.closed_permille` 500 (together 1000, checked), `guild.first_right_weeks` 3.

## Tests

New: `tests/guild_types.rs` (12): the seven of the plan, and `merchants_and_flows_wait_for_the_members`, `a_workshop_of_the_player_counts_as_a_member`, `an_order_made_in_a_year_without_the_right_is_open`, `a_right_no_guild_can_give_cannot_be_loaded`, `a_year_without_the_right_is_a_craft_guilds`. On stubs eight of the twelve were red; the other four say that an order is open, or that the view shows a style, which held already. Two of the eight were red for another reason than the missing rule: the year's judgement because a save refused a craft guild with a style, and merchants and flows because of a wrong count of weeks in the test, which I then rewrote. The next run shows both on the rule itself: with seven places of the rule broken at once (merchants, flows, half instead of more than half, a closed workshop, both checks at load, the stream), the seven tests of those places failed.

Older tests changed:

| Test | Why |
|---|---|
| `dispositions_types`: `every_kind_with_a_choice_is_drawn_within_its_types`, `the_view_hides_styles_of_firms`, `a_style_its_kind_does_not_have_is_refused_at_load` | said that a craft guild has no style |
| fes-data `dispositions`: `both_files_state_every_number_of_the_dispositions` | looks for the three new keys too |
| `one_board`: `post`, `post_again`, `taken` | the scene opens the guilds; two helpers are shared with the new tests |
| scenes of `requests_merchants`, `requests_aggregate`, `requests_player` | merchants, flows or the player take an entry there: the scene opens the guilds (`common::open_guilds`) |
| client `delivery_tests`: the scene | see below |

The client's `delivery_tests` was red. It plays half a year and then takes the first workshop that fits. With closed guilds the half year runs otherwise, the first one was another, and a maker of the place filled its order in the week it was made, as R6 wants. No fault of a rule. The scene now takes a workshop whose place has no maker of the good, and opens the guild itself.

## Checks

- The last run of the new file and all files with a changed test or scene, with `guild_dues`, `requests_reward` and `mark_on_the_shelf`, which use them: 95 run, 95 passed. fes-data `dispositions`: 4 run, 4 passed. Client `delivery_tests`: 2 run, 2 passed.
- `cargo fmt --check` (engine and client) and `cargo clippy --all-targets --all-features -- -D warnings` (engine): clean.

Not run: the whole suite, `web_fixtures`, the rest of the client.

## Older tests that may turn red

Tests that run the sample world for weeks and count what merchants or flows bring to an order, or lean on which workshop, order or price they find then: `requests_post`, `requests_town`, `household_orders`, `supply_dispatch*`, `trails_consumers`, the client's stories. About half of the craft guilds now hold orders back for three weeks.

## For R15

`seals_from(types::craft_style(world, guild))` is the lowest grade a craft guild seals.

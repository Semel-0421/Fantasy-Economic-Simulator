# Report: splendour, package A (Tasks S1 to S3)

Commits in order: `8ccf6a35` (S1), `67d80d99` (S2), "A public ladder of splendour" (S3). Base: `claude/race-b-moved` at `46be4c76`, merged first, and the repair `75ace61b`.

Nothing in the world reacts to the figure yet.

## Please look at these first

1. **In the present data the people of a village show only their treasure.** Village markets carry Low and Mid alone (`market_profiles.csv`, both data sets), and a household asks further up only for goods its own market has a cell for. High and Best luxuries therefore never reach a village's households. The ladder among the villages of a region runs on treasure, and Task S6 (the wish for fine goods) will move little there. No rule was changed. If villages should race, the profile of village markets has to carry fine grades.
2. **A household has more doors than the plan names.** Besides the shelf near and far and the names there are the orders of its place (brought by a maker, a detailed merchant, an aggregate flow or the player) and a merchant's sale of necessities at the door. All of them count, each where the sale is booked. A house and the king have one door for what they use up, `buy_for_house`; what they buy as treasure fills the treasure.
3. **An order that a flow brings counts when the flow sets off**, because the sale is booked there. Goods that land later are not counted again.
4. **Corrected after a run: treasure a place orders is not used up. It stands for sale on the place's own shelf, in the name of its households.** The first version of this point said "used up"; that was read, not run, and wrong. The run (argen, an order of a place filled by each door, then six more weeks):

   | Door | Units the households bought by the order | In their treasure | Their own on the shelf, after six weeks |
   |---|---|---|---|
   | detailed merchant | 20 | 0 | 20 |
   | aggregate flow | 20 | 0 | 20 |
   | player | 12 | 0 | 12 |
   | maker | 30 | 0 | 30 |

   In the maker's case the households also bought 8 units from the shelf in those weeks, and these 8 joined their treasure. No unit was lost or doubled. The households never take their own treasure off a shelf (`withdraw_own_lots`: "its stock falls only by sale"), so it lies there as if they had offered it, until somebody else buys it. It is not in the figure, like all treasure on offer. Nothing was changed.

## S1. The figure

### Built
- `fes-data/src/config/splendour.rs`: `SplendourRules`, the eight keys of 8.8, in both `config.csv`. Tag `lasting` (bit 10) on the goods of S-d in both `goods.csv`.
- `agents/splendour.rs`: `Host`, `Row`, `Splendour` (section `agents.splendour`, version 1), `shows`, `worth`, `faded`, `count`, `figure`, `close_week` (step `finish:splendour`). `economy/treasure.rs`: `base_worth`.

### Decisions
- `shows` is S-c exactly. Treasure is left out in `count` (S-e).
- The figure of a place is rounded once: sum of the weeks x 1000 / (13 x people).
- The rows of owners grow when one is counted and at the close of the week, not inside `sync_group_claims`. A group founded since has no row yet and reads as empty.
- A damaged save is refused: a negative figure, one over 2^56, a pace outside 1000 to 2000, more owners than groups.

## S2. Who shows

### Built
- `ConsumptionSale.named`; `names::is_named` (the mark's name is still held); `count_homes` and `record_shown_goods` for the doors where a sale is booked with its mark.
- The king: `treasure_part` of the house at a nation's node adds the treasure of the crown.
- Detailed merchants run beside each other, so a job notes what it sold to households (`JobState.home_goods`), and the system counts it afterwards in the order of the jobs.

### Decisions
- The buyer's place is `Account::canonical`, so households that keep their coins with a core count at the core.
- Nothing is walked through a second time: every count stands beside the booking of the sale.

## S3. The ladder and the pace

### Built
- `agents/splendour/ladder.rs`: `peers`, `rivals`, `pace`, `zeal`, `voiced`. The paces of the next quarter are set once, at the close of a quarter.
- `views/splendour.rs`: `ladder`, `Rung`, `PlaceShow`; `SettlementView.splendour`.

### Decisions
- Of two alike the one with the lower id stands higher; on a nation's ladder houses come before owners, owners before the player.
- `missing` is the difference plus 1, enough to pass in every case.
- Whoever leaves the ladder is calm again from the next close (pace 1000).
- `share_permille` is rounded down, so the parts never exceed 1000 together. Where nobody shines all parts are 0.
- A house, firm or city outside every nation has no peers.
- `nation` is the index of the nation in `voiced`, `ladder` and `Host::Player`; a king is `Host::House` with the node of his nation.
- A king's rival is the king of another nation, so his `rival` is not on the same ladder.
- `voiced` asks for the player's company the way `Lobby` does (`player_company`): one anywhere is enough.

## What changed against the plan's names

| Plan | Code |
|---|---|
| `count` is `pub(crate)` | `pub`: the integration tests use it |
| `settle_spending` | `settle_sales` in `purses_systems.rs` |
| "not `blocks_new_business`" | the four kinds are enough: a firm that closes gets another kind (`KIND_CLOSED_COMPANY` or an estate) |
| `row(host).quarters[0]` | `Splendour::last(host)` |
| - | `looks` (`pub(crate)`): every host with the one it looks at, read by the paces and by the ladder |

No rule and no value differs from the plan.

## Tests

- S1: `splendour_figure` (11: the ten of the plan, and one that refuses damaged saves), `fes-data` `splendour` (3), `fullscale_tags::both_sets_mark_the_same_goods_as_lasting`.
- S2: `splendour_hosts` (14: the eight of the plan, `a_house_counts_a_name_too`, and one for each of the five doors of point 2). The code of S2 was written before its tests. So each count was then switched off or changed alone, 14 faults, and each turned at least one test red.
- S3: `splendour_ladder` (15: the eight of the plan and seven more). Written first; they failed to compile for want of the module. Afterwards 11 faults were put in one by one, and each turned at least one test red. `where_nobody_shines_nobody_has_a_part` and the two shares in `a_closed_firm_leaves_the_ladder` (Review focus 1 and 2) came last and passed at once.
- `a_place_counts_what_its_people_buy_near_and_far` gives village markets the fine grades of drink by a data wrapper, because of point 1.
- Prices in tests are those of the data; the plan's round worth of 1,000 was replaced where no good has it.

| Older test touched | Reason |
|---|---|
| `requests/tax_tests.rs` | the new field `named` |
| `name_demand`, `houses_consume`, `makers_answer`, `order_tax`, `requests_aggregate` | their kits are used by `splendour_hosts`: visibility, and two set-up functions split. No check changed |

## Checks

| Task | Filter | Result |
|---|---|---|
| S1 | `fes-data`, all | 201 run, 201 passed |
| S1 | `fes-sim`: the tests of S1 and of the places touched | 44 run, 44 passed |
| S2 | `splendour`, `houses_consume`, `name_demand`, `household_reach`, `makers_answer`, `order_tax`, `requests`, `one_board`, `household_orders`, `agents::merchants`, `purses`, `economy::pricing`, `metals_treasure`, `regional_guilds::names` | 518 run, 518 passed |
| S3 | `splendour`, `settlement_view`, `regional_world`, `dispositions` | 65 run, 65 passed |
| S3 | `splendour_ladder`, `settlement_view`, after two last test cases | 20 run, 20 passed |

`cargo fmt` and `cargo clippy --all-targets --all-features -- -D warnings` are clean after each task.

## Not run
- No sweep, no whole suite, no long run, no measurement. The cost of a week on the full map was not measured.
- `fes-golden check` is suspended.

## Older tests that may turn red
- A test that lists the sections of a save or the steps of a week, if one is outside the filters above: `agents.splendour` and `finish:splendour` are new.
- A test that builds a `ConsumptionSale` or a `SettlementView` by hand would not compile; `cargo clippy --all-targets` finds none in the workspace.

## For the client's builder
- `settlement().splendour`: `per_thousand`, `rank`, `peers`. `views::ladder(world, services, nation)`: a list of `Rung`. `Host` is written as `{"House": node}`, `{"Owner": group}`, `{"Player": nation index}`.
- `Tools/v44/native/contract.md` 3.7 lists neither `discontent` and `names` nor the new field.

## For the next task
- S4 to S6 read `Splendour::row(host).pace`; it is 1000 for everybody without a rival or zeal. A king is `Host::House(nation node)`.
- S5: an owner's row may be missing until the first close, so use `row` and `row_mut`, not the column.
- S7: `voiced` is the list of those with a voice; the part of the pot reads the sum of `quarters`, as `share_permille` does.
- S9: `Docs/GDD/02_Data_Formats.md` lacks the section, the eight keys and the tag.

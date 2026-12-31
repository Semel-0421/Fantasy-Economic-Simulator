> **When:** nothing is built before stage 3 of the time-growth repair is closed: package A loads all eras at once and so moves the time and the memory that the gates of that stage measure. After that packages A and B, which change no rule of era 1 but N2, are best built before the four plans that wait (dispositions, regional guilds, splendour, building race), and packages C to H right before the balance patch, after them. The lead sets the day. Until then this is a document only. **[Review 3]**
>
> **State:** written anew on 2026-12-27 after the design with its research system was approved by the user and passed the lead's review. The lead's review of this plan (12-28) blocked it on four points; those and its repairs are worked in, each place marked **[Review 3]**, with a list at the end. The lead's second look found the four points repaired and seven more to repair; those places are marked **[Review 4]**, with a list of their own. The adversarial review of that state (12-28) found three points about money and two smaller ones; those places are marked **[Review 5]**, with a list as well. Next: the lead reads them, then the same reviewer once more. Korean copy: `2026-12-27-era-change.ko.md`.

# Era change during play: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Roles, reviews and gates: `AGENTS.md`, `Docs/superpowers/agent-rules.md`.

**Goal:** one game lives through eras 1 to 4: owners and states research trade by trade, whoever gave most holds a right for five years, each owner changes its workshop when it pays and machines are to be had, prices follow the cost of making, and those left behind close and leave their plot to the next.

**Architecture:** all eras are loaded at once. A type keeps up to four recipes, its *methods*; each workshop row says which one it runs. Two saved sections carry the rest: `agents.research` (bars, houses, rights, levels) and `agents.eras` (what is in trade, cost figures). One question, `may_use`, stands before every new method and type. The profit of a recipe at a site becomes one type that investor, yearly look, research choice and player preview share. Machines are bought like a farm's first seed.

**Tech stack:** Rust, `engine/` (fes-data for data, fes-sim for rules); the client part is `Tools/v44`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-27-era-change-design.md` (approved by the user on 2026-12-27, reviewed by the lead: PASS). Rule names such as M5 are its names. The spec holds the rule; this plan holds files, names, values left open there, and tests. Read both, sections 12 and 16 of the spec included.

## Global constraints

- Start on the then-current `rust-port`. Names and lines below were read on 2026-12-27 on `405f6406`. **Before Task 1:** look up every path and function named here, write the changed ones into the task report, and stop only where a rule no longer fits.
- `S/` stands for `engine/fes-sim/src/`, `D/` for `engine/fes-data/src/`.
- Every number is a placeholder in a data file, in `data/free` and `data/fullscale` alike. No number in code but 4 grades, 13 and 52 weeks.
- **With eras (1, 1) nothing changes**, in numbers, order of ids or results. Two exceptions: Task 6 (N2), and Task 21 (X2 sells the plot of a closed workshop in every game; at (1, 1) no rule closes one in play today, only the history before week 0 does, `WorkedOutMine`) **[Review 3]**.
- Fixed point only (`Fx`, `i64`, `i128` for sums and products), ordered maps, no float, no new random draw. Same result with 1 and with 8 workers: research, rights, doors, looks and figures run on one thread in index order.
- No rule creates or destroys a coin. Money growth, base rate, minting and the bond limit read nothing of this plan (P5, S5, D10).
- A decision, its payment and its change happen in one call. No save ever holds half a change.
- Limits of `engine/clippy.toml` (cognitive complexity 15, 80 lines a function, 7 arguments, nesting 4) and 1,000 lines a file. `S/agents/investment.rs` is over its limit: Task 5 makes room.
- Each behaviour starts with a failing test. Tests check rules, never recorded numbers of the economy. Every test here is short; no multi-year run without the user's word.
- A save made between two tasks need not load, nor does one from before the plan (another data hash; `tests/old_save.rs`). No converter is written, and the two new sections stay at version 1 to the end.
- Do not touch `S/agents/production/bankruptcy.rs`, `S/agents/share_capital/*`, `S/agents/bank_system.rs`, `S/agents/bank_seizure.rs`, `S/commands/bank.rs`, `S/economy/markets/lots*` unless their package has been joined by then. Task 22 needs a `clear` for the share tables: if they are still closed, the planner is asked first.
- Stage by path, one commit a task, the agent's own co-author trailer. One pull request a package.

**Gate of every task**, from `engine/`: the task's own tests, then `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`. **Gate of every package:** `cargo nextest run --workspace --all-features`.

**Steps of every task**, unless it says otherwise: **1** write the tests named there; **2** run them, they fail (or do not compile); **3** implement; **4** they pass, with the gate; **5** commit under the title given. The boxes stand for these steps.

**Check of "nothing changes"** (end of Tasks 1, 2, 4, 5, 7, 9, 11, 14, 18 and 22): build the sample world on the parent commit and on the task's commit, run 26 weeks, compare the bytes of every save section but those whose layout the task changes; name them in the report. Task 9 also leaves out the journal, which gets two postings where it had one **[Review 3]**. The helper is thrown away.

Integration tests go into new files under `engine/fes-sim/tests/`, each added as a `mod` line in `tests/main.rs`. Helpers: `common::{build_sample, sample_config, assert_conserved, assert_saved_and_loaded}`; new in Task 2, `tests/common/eras.rs`: `build_in((start, last), seed)`, `know(sim, nation, era)` (finishes every node of that era and of those before it), `know_one(sim, nation, trade, era)`, `shelve(sim, node, good, units)`, `fund(sim, group, coins)`.

## Packages

| Package | Tasks | Spec | Needs | Weight |
|---|---|---|---|---|
| A Loading | 1-3 | 7.1, 7.3, R1, R2 | - | data and saves: strongest reviewer |
| B Methods | 4-7 | 7.4 (M3, M8), N2, N3, C1, C2 | A | rules: strongest reviewer |
| C The change | 8-12 | 7.3-7.6, 7.9, 7.11 | A, B | money: strongest reviewer |
| D Research and rights | 13-17 | R3-R14, C4, S5 | C | as C |
| E Quality | 18 | R15, R16 | D | as C |
| F Aether, those left behind | 19-22 | 7.7, 7.8 | C, D | as C; 22 touches every table |
| G Statistics, client | 23, 24 | 7.10, 7.12 | D, E | 24 is Codex |
| H Balancing | 25 | 10 | all | runs need the user's word |

After Task 3 there is a stop: the measurement decides whether free mode holds two eras or four. A and B may be merged without C: nothing opens. C and D must each be merged whole; after C alone still nothing opens in play, since only research finishes a node. In package C nodes are finished by hand. Builder and reviewer are picked per package when the time comes; the opposite side reviews.

**Shared with the plans that wait** **[Review 3]**. Whoever builds the later of two looks up what the earlier one made of the place.

| This plan | Waiting plan | Shared |
|---|---|---|
| 9, 21, 22 | dispositions, Tasks 9 and 10 | `open_farm` takes over the middle of `open_facility`; `free_land` and `plan_on`; closing, auction and bankruptcy of a house's farm. The house's share row goes before the row is used again (Task 22, row 8) |
| 19 | building race, K2 and K7 | `plan`, `site`, `cost_of`, `start_next`, `finish` in `state_projects.rs`; the order of the state's works (Task 19) |
| 21 | building race, K1 and K2 | `world/works.rs` and its save. The race takes `world.works` from version 1 to 2 once; Task 21 takes version 3, or 2 if the race has not been joined |
| 6, 20 | regional guilds, R6 | its lift is added in `market_output`, which from Task 6 on reads the plan of the facility. It must not reach `used`: X1 asks what the market wants, not what the guild answers for |
| 1, 12 | regional guilds, R16 and Q-s | "a recipe of the loaded era" becomes "a method open to the owner" (`research::usable`) |
| 2 | building race, line 241 of its design | that a mod's switch stands in the save "as the era does" becomes true |

## New files and shared state

| File | Holds |
|---|---|
| `D/research.rs`, `data/*/research.csv` | the 41 nodes: `trade,era,points,before`, the last as `trade:era` parts joined by a bar |
| `D/config/eras.rs`, `D/config/research.rs` | the keys below as `config.eras: EraRules`, `config.research: ResearchRules` |
| `S/agents/research.rs`, folder `research/` | `Research`, `ResearchSystem`, `may_use`; `tree.rs` (R1-R3, R6, R9), `houses.rs` (R4, R5), `rights.rs` (R10-R13), `abroad.rs` (R14), `choice.rs` (R8), `state.rs` (R7), `quality.rs` (R15, R16) |
| `S/agents/eras.rs`, folder `eras/` | `TradeState`, `EraSystem`; `doors.rs` (U1), `shares.rs` (`MethodShares`), `change.rs` (`MethodChange`), `review.rs` (M1-M9), `left_behind.rs` (X1-X3) |
| `S/agents/recipe_profit.rs` | `RecipeSite`: the profit of a recipe at a place |
| `S/agents/production/machines.rs` | quote and purchase of machines |
| `S/agents/plots.rs`, `S/agents/facilities/rows.rs` | a plot changes hands (X2); rows used again (X5) |
| `S/economy/usual_prices.rs` | P1, P2 |
| `S/commands/{method,research}.rs`, `S/views/{eras,research}.rs` | C1, C4; C2, T1, T4 |
| `engine/fes-sim/examples/era_report.rs` | measurement (Task 3) and balancing (Task 25) |

| Struct | What is saved | Task |
|---|---|---|
| `TradeState`, `agents.eras` | by base good: `in_trade`, `figure` (1000 at the start of era 1); `wishes` by market cell (machines looked for in vain this quarter); `curve` and `royalties`, the yearly rows of Task 23 **[Review 5]** | 2, 11, 10, 23 |
| `Research`, `agents.research` | bars with givers and `finished`; houses with projects; rights, gifts, uses abroad; `books`, the royalties of this year and the last **[Review 5]**; the state's node; levels | 2, 13, 14, 17, 16, 18 |
| `FacilityTable`, version 6 | `method`, `method_turn`; `due`, `closed` **[Review 4]** | 4; 20 |
| `StandingCrops`, as it is | a fourth value of `Closing`, `WhenFree` **[Review 3]** | 20 |
| `LandState`, version 2; `world.works`, next version | `closed: Vec<ClosedPlot>`; `Work.facility` | 21 |
| Statistics, `stats.history`, `STATS_VERSION` (27 on 12-27): the next number in each of the two tasks **[Review 5]** | the new `TransferKind`; `PriceEvidence.baskets` for `second_year`, `StatsSeries.references` for `reference` | 14; 23 |
| `MarketStore`, not saved, set from `TradeState` | `good_in_trade`, `good_usual_price`; static `good_full_demand` (all by graded good) | 2, 11 |

New keys in `config.csv`:
- `era.changes_per_place,2` · `era.change_rest_years,3` · `era.customary_share_permille,250` · `era.thrifty_payback_years,2` · `era.figure_step_permille,300` · `era.figure_floor_permille,100` · `era.basket_years,2` · `era.left_loss_years,3` · `era.left_use_permille,300` · `era.closures_per_place,1` · `era.row_rest_years,2`
- `research.points_a_week,100` · `research.pay_a_week,20000` · `research.extra_1y_permille,0` · `research.extra_2y_permille,50` · `research.extra_4y_permille,150` · `research.extra_8y_permille,300` · `research.break_off_weeks,13` · `research.idle_years,2` · `research.houses_an_owner,2` · `research.adoption_years,15` · `research.least_return_permille,2000` · `research.right_years,5` · `research.royalty_permille,50` · `research.free_share_permille,100` · `research.gift_permille,100` · `research.entry_fee_permille,100` · `research.quality_points,25000` · `research.quality_step_permille,100` · `research.state_share_permille,100` · `research.state_houses,3`

New columns in `eras.csv`: `machine_good,machine_units`: era 1 `,0`; era 2 `mill_gear,26`; era 3 `rune_gears,26`; era 4 `precision_runetools,13`.

`research.csv` (T = all trades not named in the row; a node of era 3 or 4 also waits for the same trade one era before, power of era 3 excepted):

| Era | Node | Points | Before |
|---|---|---|---|
| 2 | tools | 80,000 | - |
| 2 | animal, crops, drink, fish, food, metal, mineral, textile, vehicle, wood | 25,000 | tools 2 |
| 2 | household | 25,000 | tools 2, wood 2, metal 2, mineral 2 |
| 2 | specialty | 25,000 | as household, and drink 2 |
| 3 | power | 37,500 | - |
| 3 | tools | 120,000 | power 3, **metal 2** |
| 3 | T | 37,500 | tools 3, power 3; household also crops 3 |
| 4 | mineral | 50,000 | - |
| 4 | metal, power | 50,000 | mineral 4 |
| 4 | tools | 160,000 | metal 4, power 4 |
| 4 | T | 50,000 | tools 4, power 4 |

## Decided in this plan

The spec left these to the builder, or they came up while reading the code. Those in bold add something a reader of the spec would not expect.

| # | Point | Decision |
|---|---|---|
| 1 | Which eras a load means | `EraSpan { start, last }`: the era in use in week 0 and the last one held. `load(source)` is (1, 1); `load_at_era(source, e)` stays and is (e, e), so today's tests of later eras keep their meaning. Hash: (1, 1) plain; else `combine(hash, last)` as today, and once more with `start` when it differs from `last` |
| 2 | What a method is | `methods` lists only the eras with an entry of their own in `facilities.csv`; an empty column goes on with the older recipe and is no new method. `method: u8` is the era of the entry. The first output of a type is the same good in every method (checked at loading), so what asks only "what does it dig, grow or sell first" reads the first method, and its category is the trade of the type |
| 3 | A node in code | `Tech` and `TechId`, since `node` is a place everywhere in this code |
| 4 | **What comes before a node** | the table above. It is the table of R2 with one node more, found by checking the recipes: tools of era 3 need copper (gear foundry, engine works), which is first smelted in era 2, so metal of era 2 comes before it. A test of Task 1 checks the whole table against the recipes |
| 5 | Which node a good belongs to | that of the first method that makes it, not that of its category: millstones come from the stoneyard (mineral, era 2), the gear cycle from the artifice works (household, era 4) |
| 6 | Goods made to order (cart, furniture, wagon) | they never stand on a shelf first, so U1 would keep them shut for ever. They are in trade the week after the first open workshop whose method makes them exists |
| 7 | Order within the week | `agents.research` at `LATE + 4`: after debt service, before the state's spending (5). In it: rights that end; at a new year gifts, holders who turn to selling, the state's pick; houses in order of owner; the state's points; full bars; the yearly look of owners. `agents.income_tax` (`LATE + 15`, as today) marks those left behind after the tax of the year and closes the free ones itself **[Review 3]**. `agents.eras` at `LATE + 13`: at a new year the figures; every week the doors and the closing of those due. `agents.method_review` at `LATE + 14`. If a number is taken by then, any free one in the same gap |
| 8 | Weeks of the yearly looks | a workshop's `(turn + f) % 52 == 0`, a group's `(turn + g) % 52 == 0` |
| 9 | Which method is picked | by gain a week, largest first; then the lower cost, then the older one. The first in that order that passes every condition is taken, so an owner without rune gears still takes mill gears |
| 10 | What gain counts on | today's prices, and no more sales than the market takes: runs of the new method are 1 when the plan of its cell is at least `investment.min_plan_permille`, else `min(1, use of the present method * old quantity / new quantity)` of the first output. The present method is measured the same way: its use is 1 from that least plan on, else its plan. Its gain counts as 0 when it is in loss, so a change needs a method that is itself in profit **[Lead 12-29, from the review of package C]**. Without the limit on sales, farms of a full market would all change for a harvest nobody buys |
| 11 | Machines that are not there | an owner who would change but finds too few adds the missing units to `input_bid` of the nearest market in reach that carries the good, and to `wishes` of that cell, which the next forecast adds to industry demand and clears. Otherwise the makers of gears never see who is waiting |
| 12 | A failed input | the reach (markets and own store) holds less than `INPUT_WEEKS_AT_HAND` (4) weeks of an input that is no aid. The present method then counts as gain 0. The way back to an older method is never refused for rest (M7) or room (M5), but it is counted at the place |
| 13 | Who pays a change and from what | works: payer to the households of the node (`Construction`); machines: payer to the facility (`Seeding`), which buys. Reserve of a group: `group_start_cash` of its kind. Without a group: the facility's cash above `credit_system::working_cash_need`. The state's ore mines: their enterprise group, no bonds, always as calculating (its habit byte says customary) |
| 14 | Machines in the books | no `PurchasedInput` row: they are built in, so GDP keeps them as final. What was paid goes to `facility_basis.add` |
| 15 | Founding and change of use | an owner takes the best method open there. A method newer than the type's first one needs machines and a free place under M5 and sets `method_turn`; the type's first method needs neither. Founding uses only a use its owner already has: a use abroad is bought at the look of a workshop or by the player's command, never by the investor |
| 16 | "Its trade" in M6, R8 and X1 | the trade of R1 in that nation. A share counts only open workshops whose type has a method of that era: a type that cannot change is neither ahead nor behind |
| 17 | Output of a workshop in shares and sums | capacity: `output_scale(level) * sum(quantity * price)` of the method; base price for the curve (T1), usual price for royalties to come (R8, R11) |
| 18 | Cost figure for several outputs (P2) | one figure for the whole run: cost over the sum of the outputs at base prices; each good made gets it, weighted by its own quantity |
| 19 | Which readers get the usual price | everything but the question "how much is wanted at this price". List in Task 11 |
| 20 | Which span a save has | the client tries the ten spans against the hash in the save, without loading any: `EraSpan::of_hash` |
| 21 | News | four kinds appended at the end of `ArticleKind`, since its byte is saved: `NodeFinished`, `PatentKept`, `RightSold`, `EraEntered`. `of_money` then needs an upper bound (`Debasement..=EmergencyEnded`) |
| 22 | `transmutation_works` (era 4, solith from reagents) | as in today's data. Whether it should make a coin metal is asked in the balancing of era 4 |
| 23 | Makers of machines (N3) | `GameDatabase::machine_output(recipe)` names the output that is a machine good of an era held; `None` for every recipe at (1, 1). Founding (`asked_plan`, `wanted`) looks at that output alone. A workshop runs by the greater of two plans, that of the machine and that of the rest (`RecipePlan`, `Use::greater`), and orders its inputs by it **[User 12-29]** "추천안대로 바꿈". A founder's `unit_margin` counts the machine whole and the rest while its cell passes today's test of `STOCK_WEEKS_ENOUGH`. In decision 10 the good it runs for counts whole, the other one at its own share of the runs and only under the same test. Where the forecast knows no maker of the machine, a method that makes it counts more than the units sold today only if the market is short of it and has room **[Sub-session 12-29]** |
| 24 | Gain of a coin-metal mine (M2) | the units of a week are capped by `rights.share / 52` of the mine as it stands; no right: no gain |
| 25 | A place outside every nation | may use what every nation has finished, and pays nothing |
| 26 | **A bar that is full before its turn** | R13 gives points to nodes that are not open yet. Such a node is finished in the week it opens. Until then nobody can work on it |
| 27 | The house | building and upkeep of the tier of bakeries and toolsmiths (`Tertiary`: 500,000 and 5,000 a week in config), at the node of the group; a company's is its capital, which has plots of its own (`land_plots`). Two houses an owner at most, which matters for the player alone: another owner chooses only when nothing of its runs (R8). Only the player raises a level (`expansion_cost`); other owners stay at level 1 |
| 28 | The term of a project | it counts paid weeks. The group pays a week whole or not at all; an unpaid week gives no points, and 13 in a row end the project |
| 29 | Points and coins | whole points first, then their price: `points = coins * points_a_week / pay_a_week`, `coins = points * pay_a_week / points_a_week` (200 coins a point with the placeholders). So no coin is paid for a part of a point. With `points_a_week` 0 there is no research: nobody chooses, the state gives nothing, nothing is divided **[Review 5]** |
| 30 | The state beside private owners (R7) | in every week in which a private owner is at work on the state's node, the state gives at most so much that it stays below the largest of them who are at work, also where it had been alone before |
| 31 | Two houses | taken out **[Review 3]**. R8 as approved is one choice a year by a group with nothing running. More houses at a time would be a new rule; it is a lever of Task 25, with the user's word |
| 32 | The gain in R8 and R11 | today's `weekly_gain` of the node's method less that of the best method the owner may use now, decision 10 included, the test of inputs at hand left out, and the usual price where a good has no market price yet. Others' royalties: `MethodShares::value` less its own, times the royalty |
| 33 | "What is made for the same market" (R11) | capacity at the market cell of the first output |
| 34 | The player's right | begins as kept; the player may sell it at any time, never back. Other owners decide at once and look again each new year |
| 35 | The royalty in the week | in `Upkeep::run`: summed where the wage on output is summed, over the same units, at the usual price; paid after `settle_wages`, before the dividend, from what cash is left; counted in the buffer; never accrued. To `Account::Group` of the holder, or to the treasury of the nation whose right it is, which for a use from abroad is the seller's and not the workshop's **[Review 5]**. New `TransferKind::Royalty`, appended at the end. Across coins the same place pays through `pay_across`, which needs no `Services` (Task 17) **[Review 3]** |
| 36 | **Tax on it** | groups pay no tax today, only workshops and merchants do. So at each new year a group pays the company tax on royalties and fees got, less what it paid for research and fees, if that is above 0, all of the calendar year just ended (weeks 0 to 51, Task 14) **[Review 5]**; the same share as dividends goes on to its owners (`pass_on_dividends`). Share price: a group issues no shares, so only the workshop that pays is worth less (Task 14) **[Review 3]** |
| 37 | A use bought abroad (R14) | belongs to the group for good and counts wherever the nation of the workshop has not finished the node. The royalty follows the right it was bought from: when that ends, nothing is owed any more |
| 38 | Quality | points are stored, the level follows. The limit asks the nation of the group's own node |
| 39 | The first aether mine (A2) | a place is "permitted" when `site_on_land`, asked for this type alone, would take it: a vein, land, room under `state_max_per_node`. "Can be paid" is `state_excess >= cost_of`, asked in `start_next` for this project only; the others keep today's `spendable` **[Review 3]** |
| 40 | A workshop that is due (X2) | two things apart **[Review 3]**. `due` is the turn of the last mark; it says that this rule has marked the row and stays there through closing, seizure and sale. X3 asks which of these rows are still leaving or have closed **[Review 4]**. Whether the workshop is leaving now stands in today's `Closing`. It takes nothing new and does not come back when times get better; a new owner, by auction or purchase, clears the state and not the turn |
| 41 | **Taking a plot** (X2) | the new workshop takes over the plot's place in `used`; a town plot raises it. `offered` counts closed plots as for sale wherever a gate or the scarcity of the land price asks; what the households own stays `free`. A closed plot has no book value (it went with the write-off); its price is a gain of that week, paid as `Purchase` |
| 42 | **The state and closed plots** | its projects open new land as today (`state_projects` 606-609) and take no closed plot, except where the farmland stands on the tile of a closed farm: then it takes tile and plot together, and in a village at `state_land_max` it may stand nowhere else **[Review 4]**. A subsidised workshop takes a free plot today (`subsidies` 390-392), so it comes under X2 **[Review 3]** |
| 43 | **A former owner that is gone** (lead's note c) | see Task 21: the plot goes where the rules send the group's goods. No new rule and no question to the user |
| 44 | Which row is used again (X5) | the one with the lowest `closed`, then the lowest number, among those closed for two years whose plot is sold and which no table refers to. Only when `last_era() > 1` |

## Review focus

Inputs the spec implies and that would hurt a player most. Each has its test in the task named.

1. A farm changes its method while a crop stands, and the game is saved in that week: crop, seed and harvest go on, and the loaded world equals the one that went on (Task 7).
2. The last toolsmith of a nation is closed or bankrupt before the first gear: a new one can be founded on the new method without gears, so the era does not stand still (Task 9).
3. A nation without people, without workshops or without companies: no division by zero, its state still researches or gives nothing, and the others are not held up (Tasks 13, 16).
4. Two owners want the last 26 gears in the same week: the first in row order gets them, the second starts nothing, pays nothing and leaves a bid (Task 10).
5. A save opened with other eras than it was made with, or from before this plan: refused with a message, never a panic or a shifted world (Task 12).

---
## Package A: Loading

### Task 1: Methods, eras and the tree in the data (L1, L2, R1, R2)

**Files:** modify `D/database.rs`, `D/defs.rs`, `D/parity_defs.rs`, `D/era_scales.rs`, `D/config/*`, `data/free` and `data/fullscale` (`eras.csv`, `config.csv`, new `research.csv`); every reader of `FacilityDef.recipe` in `S/`; create `D/config/{eras,research}.rs`, `D/research.rs`; tests `engine/fes-data/tests/{facility_eras,eras,research}.rs`.

**Interfaces, produced:**

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EraSpan { pub start: u8, pub last: u8 }          // 1 <= start <= last <= 4, else DataError
impl EraSpan { pub const FIRST: Self; pub fn of_hash(source: &dyn DataSource, hash: u64) -> Option<Self>; }
pub struct Method { pub era: u8, pub recipe: usize }
pub type TechId = u8;                                        // index into db.techs()
pub struct Tech { pub trade: i32, pub era: u8, pub points: i64, pub before: Vec<TechId> }   // trade: category of goods
impl GameDatabase {
    pub fn load_eras(source: &dyn DataSource, span: EraSpan) -> Result<Self, DataError>;
    pub fn era(&self) -> u8;                                 // span.start, as today
    pub fn last_era(&self) -> u8;
    pub fn machine_need(&self, era: u8) -> Option<(GoodId, i64)>;    // None for era 1
    pub fn techs(&self) -> &[Tech];                          // eras 2..=last, in the order of the file; none at last 1
    pub fn tech(&self, def: &FacilityDef, era: u8) -> Option<TechId>;  // None for era 1
    pub fn tech_of_good(&self, base_good: i32) -> Option<TechId>;      // decision 5
}
impl FacilityDef {                                           // `recipe` is gone, `methods: Vec<Method>` is there
    pub fn method(&self, era: u8) -> Method;                 // newest with entry <= era; the first one if era is older
    pub fn methods_to(&self, era: u8) -> &[Method];
}
```

- In this task every reader in `S/` takes `def.method(db.era())`; the compiler lists them (39 places in 27 files). Types whose `era` is above `db.era()` are left out by every loop over `db.facilities` in Task 2; until then nothing loads a span with `start < last`.
- `machine_good` must be a good of `goods.csv` with era at most the row's; the error names file, row and key. A row above `last` is read but not resolved. The same holds for `research.csv`, which is required only when `last` is above 1; its text joins the hash whenever it is there.
- `aether_mine` keeps `state_owned` 1 (A1).
- `to_parity_json` writes the recipe of `method(era())`, so its text for (1, 1) stays.
- All data edits of the whole plan are made here, so the data hash changes once.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn a_type_keeps_every_recipe_up_to_the_last_era()      // mill1,,mill3: methods [(1,mill1),(3,mill3)] at (1,4); [(1,mill1)] at (1,2)
#[test] fn the_newest_known_method_is_picked()                 // method(1)=method(2)=mill1, method(3)=method(4)=mill3
#[test] fn goods_and_types_of_later_eras_are_held()            // (1,4): `machine` is a good, `era()` == 1, `last_era()` == 4
#[test] fn one_era_loads_as_before()                           // load == load_eras(1,1): same good ids, same parity text, no techs; load_at_era(3) == load_eras(3,3)
#[test] fn every_span_has_its_own_hash_and_is_found_by_it()    // ten spans: ten different hashes, of_hash gives each back; another hash: None
#[test] fn a_span_out_of_order_is_refused()                    // (3,2), (0,1), (1,5): DataError
#[test] fn an_unknown_machine_good_names_its_row()
#[test] fn the_tree_has_41_nodes()                             // both data folders at (1,4): 13, 14, 14 by era; (1,2): 13
#[test] fn a_bad_tree_is_refused()                             // a circle; a node of a trade without a method of that era; a method without a node; an unknown trade; a node that waits for one of a later era
#[test] fn the_first_workshops_of_a_node_can_get_what_they_need() // both folders: each input (no aid) of the types new in a node, or of all its types where none is new, comes from era 1, the node itself or one before it, directly or through others; so does the machine good where none is new
#[test] fn a_goods_node_is_that_of_its_first_maker()           // millstone: mineral, era 2; gear_cycle: household, era 4
#[test] fn shipped_data_loads_in_every_span()                  // both data folders, ten spans
```

- [ ] **Step 2:** `cargo nextest run -p fes-data --all-features` fails to compile.
- [ ] **Step 3:** implement. **Step 4:** it passes; `cargo nextest run -p fes-sim --all-features` passes; the check of "nothing changes".
- [ ] **Step 5:** commit "Eras: a type keeps its methods, a load names two eras and holds the tree".

### Task 2: What is finished and what is in trade; everything else stays shut (U1 to U3, L4, C3, T3)

**Files:** create `S/agents/research.rs`, `S/agents/research/tree.rs`, `S/agents/eras.rs`, `S/agents/eras/doors.rs`, `tests/eras_shut.rs`, `tests/common/eras.rs`; modify `S/builder.rs`, `S/agents/module.rs`, `S/world/mod.rs` (`read_sections`), `S/economy/{layout,markets}.rs`, `S/economy/pricing/{reprice,consumption,fresh}.rs`, `S/agents/{demand_forecast,order_system,facilities,groups,subsidies,state_projects,investment,merchant_vehicles}.rs`, `S/agents/start/{demand,spawn,balances}.rs`, `S/agents/merchants/{mod,needs}.rs`, `S/agents/requests/town.rs`, `S/commands/facility.rs`, `S/stats/{prices,price_index}.rs`, `S/views.rs`.

**Interfaces, produced:**

```rust
// S/agents/research.rs; in code a research node is a "tech", since "node" is a place
pub struct Research { pub tree: ResearchTree /* houses: Task 13, rights: 14, state: 16, levels: 18 */ }   // section "agents.research", version 1
impl ResearchTree {
    pub fn at_start(db: &GameDatabase, nations: usize) -> Self;               // techs of eras <= db.era() finished everywhere
    pub fn finished(&self, nation: i32, tech: TechId) -> bool;                // nation -1: finished in every nation
    pub fn somewhere(&self, tech: TechId) -> bool;
    pub(crate) fn finish(&mut self, nation: i32, tech: TechId, turn: i32);
}
pub enum Use { Free, Royalty { nation: i32 } }                                // whose right is paid (Task 14)
/// The one question of review, founding, player and lists. `group` -1: an owner without one. `def`: a mine of the state is
/// never shut out, any other type of a state enterprise is (R12, N1). Until Task 14: finished => Free.
pub fn may_use(world: &WorldState, group: i32, nation: i32, def: &FacilityDef, tech: TechId) -> Option<Use>;
/// The methods of a type open to that owner in that nation, oldest first. A method of era 1 is always open.
pub fn usable(world: &WorldState, db: &GameDatabase, def: &FacilityDef, group: i32, nation: i32) -> Vec<(Method, Use)>;
// S/agents/eras.rs
pub struct TradeState { pub in_trade: Vec<u8> /* by base good */, /* figure: Task 11, wishes: 10, years: 23 */ }   // "agents.eras", version 1
impl MarketStore { pub(crate) fn apply_eras(&mut self, trade: &TradeState); }  // good_in_trade; good_base_demand = full or 0
pub(crate) fn open_doors(world: &mut WorldState, db: &GameDatabase);           // eras/doors.rs, weekly
impl SimulationBuilder { pub fn from_data_in(source: &dyn DataSource, span: EraSpan, seed: u64) -> Result<Self, SimError>; }
```

- `apply_eras` runs at build, at the end of `read_sections` (after the other `restore_*`), and after a door opens. `good_full_demand` is what `fill_goods` writes today; it is static.
- Doors: a good that is not in trade and whose node is finished somewhere opens when any cell of any grade of it has stock or owned lots; made to order: decision 6. `Ask.units` of `order_system` asks `in_trade` instead of `made`.
- Asleep: `reprice`, `consumption`, `fresh` and `demand_forecast::measure_markets` skip a cell whose good is not in trade; its price stays as filled. A preserved good not in trade is no member of its food group.
- The four direct readers of `good.base_demand` go through the store (`order_system` 545, `demand_forecast` 49, `merchants/needs` 115, `requests/town` 65).
- `price_cells` filters by `good_full_demand`, so the length of the price history is fixed (T3). A good out of trade in the base period weighs 0 and needs no quote; today one cell without a quote ends the index of its scope.
- Start and founding: every loop over `db.facilities` that places, founds or offers a type asks `def.era <= db.era()` (start) or `usable(..)` not empty (play): `start/demand`, `start/spawn`, `facilities` (`defs_by_tier`, `spawn_missing`, `spawn_exclusive`), `subsidies` (`dearest_good`, `producer_of`), `state_projects`, `investment` (`new_types`, `uses_of`), `commands/facility` ("That use is not known here."). What the state founds asks with group -1. `village_sale_goods` takes the goods of all methods.
- The era start vehicle is the best one of an era up to `db.era()` (U3). `GoodView` gets `known: bool`: in trade, or its node finished somewhere (C3).

- [ ] **Step 1: failing tests** in `eras_shut.rs`, world (1, 4):

```rust
#[test] fn nothing_of_a_later_era_stands_at_the_start()        // every facility def.era == 1; every good with stock has era 1
#[test] fn a_shut_good_keeps_its_price_and_nobody_asks_for_it() // 26 weeks: price of every shut cell == base (x specialty); demand, weekly_demand, input_bid, requests, orders 0
#[test] fn no_investor_state_or_player_founds_an_unknown_type() // fund all groups richly, 53 weeks; RepurposeFacility to paper_mill: refused
#[test] fn the_first_unit_on_any_shelf_opens_the_door_for_all() // know era 2, shelve 1 soap: this week demand 0, next week demand > 0 on another continent
#[test] fn an_unknown_good_on_a_shelf_opens_nothing()           // shelve 1 soap, its node finished nowhere: still shut
#[test] fn a_good_made_to_order_opens_with_its_first_workshop() // know era 2, one open wagon maker: wagons orderable next week
#[test] fn canned_food_does_not_weigh_on_fresh_greens_before_it_exists() // forecast of fresh greens equal to the same world at (1, 1)
#[test] fn the_price_index_lives_with_shut_goods()              // years 2 and 3 of a hand-filled price evidence: index is Some
#[test] fn a_node_opens_its_trade_in_its_nation_only()          // food, era 2, finished in one nation: usable for a bakery there, not for a toolsmith there, not for a bakery abroad
#[test] fn doors_and_nodes_come_back_from_a_save()              // in the week a door opens: assert_saved_and_loaded, next week equal
#[test] fn four_eras_start_as_soundly_as_one()                  // 13 weeks: assert_conserved each week, no facility bankrupt that is not at (1, 1) +- 2
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features eras_shut` fails to compile. **Step 3:** implement. **Step 4:** passes, with the whole `fes-sim` suite; "nothing changes".
- [ ] **Step 5:** commit "Eras: what is finished and what is in trade".

### Task 3: Measurement, and the stop (L3)

**Files:** create `engine/fes-sim/examples/era_report.rs`; report `.superpowers/sdd/2026-12-27-era-change/task-3-report.md`.

- `era_report load <data dir> <weeks> <last>` prints market cells, save bytes, milliseconds a week (mean, longest) and the process's highest memory (`VmHWM`, Linux only). One process per span.
- Run once on `data/fullscale`, 8 weeks, `last` 1, 2 and 4, seed 1. The user approved this measurement with the design; nothing longer. All three on one Linux machine; if that cannot be had, all three elsewhere with the peak working set the system reports, and the report says so **[Review 3]**.

- [ ] **Step 1:** write the example; `cargo run --release --example era_report --features testing -- load ../data/free 8 4` prints four lines.
- [ ] **Step 2:** the three large runs, one after the other; the table goes into the report.
- [ ] **Step 3:** commit "Eras: a report of size and time". **Then stop.** Proposal: four eras when a week takes at most 1.25 times and memory at most 1.3 times that of one era; else two. The planner tells the user the result; Task 12 uses the answer.

---

## Package B: Methods

### Task 4: Each workshop runs its own method (M1, M8, S1, S3)

**Files:** modify `S/agents/{columns,facilities}.rs`, `S/agents/production/{lines,lines_cache,mod,seed}.rs`, `S/agents/{input_store,demand_forecast,credit_system,asset_prices,contract_system,policy_system,groups,investment}.rs`, `S/agents/start/{crops,balances}.rs`, `S/agents/start/history/effects.rs`, `S/economy/mining_rights.rs`; create `tests/methods.rs`.

**Interfaces, produced:**

```rust
// columns.rs: native_table! takes any number of `since` blocks. Version 6: since 6 { method: u8 = 1 } since 6 { method_turn: i32 = -1 }
pub struct NewFacility { /* today's fields */ pub method: u8, pub method_turn: i32 }
impl FacilityTable {
    pub fn recipe_of<'d>(&self, db: &'d GameDatabase, f: usize) -> &'d RecipeDef;      // the one way to a workshop's recipe
    pub fn set_method(&mut self, f: usize, era: u8, turn: i32);
    pub fn change_use(&mut self, f: usize, def_index: i32, method: u8);                // as today, with the method
}
pub struct SeedSite { /* today's fields */ pub method: u8 }  // new_at takes it; standing reads the row
```

- Every reader that has a facility `f` takes `recipe_of`: lines, cache, seed, input store, forecast, cash need, worth, contracts, aid place, `site_capacity`. A reader that has only a type keeps `method(..)` with the newest era open at the place.
- The investor too, where it looks at workshops that stand **[Review 3]**: an expansion (`weigh_expansions` 491) and what a workshop earns before a new use (`weigh_new_uses` 539) read the row's recipe. A new workshop and the new use itself have only a type.
- `native_table!` (`columns.rs` 116) has room for one `since` block of one column today. It takes any number from now on, saved and read in the order they stand; the four tables that have one do not change. This task adds two columns, Task 20 two more **[Review 4]**.
- The method joins the cache key (`facility_method: Vec<u8>` in `LinesKey` and `KeyView`), the key of twins (`first_of: IntMap<(i32, i32, u8), _>`), `add_facility` and `lines_of_one`; `database_inputs` lists every method.

- [ ] **Step 1: failing tests** in `methods.rs`, world (1, 2), era 2 known, methods set by hand:

```rust
#[test] fn a_changed_bakery_bakes_by_its_new_recipe_next_week() // output units a run: bread of bakery_e2 / bakery_e1, inputs likewise
#[test] fn twins_of_two_methods_do_not_share_lines()            // two bakeries at one node, one changed: each uses its own inputs
#[test] fn a_kept_line_table_notices_the_change()               // set_method between two weeks: rebuilt; testing builds compare with a fresh build anyway
#[test] fn worth_cash_need_and_aid_follow_the_method()          // weekly_earnings, working_cash_need, aid_place differ as the recipes do
#[test] fn a_crop_stands_through_a_change()                     // grain farm in week 20: units standing unchanged, harvest comes
#[test] fn a_sold_workshop_keeps_its_method()                   // auction to another group: method, method_turn and output as before
#[test] fn an_expansion_weighs_the_method_that_runs()          // two bakeries of one group, one on bakery_e2: gain of a level by its own recipe; the same for the earnings before a new use
#[test] fn methods_come_back_from_a_save()
#[test] fn several_added_columns_come_back_in_order()          // in columns.rs, a table with three `since` blocks: written and read; from the version before: each its own default
```

- [ ] **Steps 2-4:** `cargo nextest run -p fes-sim --all-features methods`; the whole suite; "nothing changes". **Step 5:** commit "Eras: a workshop runs its own method".

### Task 5: The profit of a recipe at a place

**Files:** create `S/agents/recipe_profit.rs`; modify `S/agents/investment.rs` (`facility_gain` 623, `unit_margin` 911, `wanted` 957, `Site`), its test modules.

**Interfaces, produced:**

```rust
pub enum AidUse { Best, Never }                                // Never: the thrifty owner
pub struct Terms { pub aids: AidUse, pub royalty_permille: i64 }   // Terms::PLAIN is Best and 0; Task 14 fills the royalty
pub(crate) struct RecipeSite<'a> { pub node: i32, pub sold_at: OutputMarkets, /* world, services, db, turn */ }
impl RecipeSite<'_> {
    pub fn unit_margin(&self, recipe: &RecipeDef, terms: Terms) -> i64;
    pub fn wanted(&self, recipe: &RecipeDef, scale: Fx) -> bool;
    pub fn inputs_at_hand(&self, recipe: &RecipeDef, scale: Fx, store_of: Option<usize>) -> bool;   // INPUT_WEEKS_AT_HAND; seed 1 week
    pub fn weekly_gain(&self, def: &FacilityDef, recipe: &RecipeDef, level: i32, terms: Terms) -> i64;   // today's facility_gain
}
```

- A move, not a change: `Investor` builds a `RecipeSite` where it built a `Site`. `wanted` calls `inputs_at_hand`.

- [ ] **Step 1: failing tests** (unit tests of the new file): `thrifty_owners_count_no_aid` (margin with `Never` equals the unaided one even where the aid pays); `an_input_out_of_reach_makes_no_profit`; `the_own_store_counts_as_at_hand`; `a_royalty_comes_off_the_gain` (output worth 10,000 a week at the usual price, 50 permille: gain 500 lower).
- [ ] **Steps 2-4:** all of `investment` passes unchanged; "nothing changes". **Step 5:** commit "Investment: the profit of a recipe is a type of its own".

### Task 6: A plan for each recipe of a cell (N2), and for the makers of machines (N3)

**Files:** modify `S/agents/{demand_forecast,orders,investment}.rs`, `S/agents/recipe_profit.rs`, `S/agents/production/{job,seed,mod}.rs`; tests in `S/agents/demand_forecast` and `tests/methods.rs`.

**Interfaces, produced:**

```rust
pub struct DemandForecast { /* today's columns */ pub by_recipe: BTreeMap<(i32, u32), RecipePlan> }   // (cell, recipe); version 3
pub struct RecipePlan { pub plan: i64, pub used: i64 }        // raw Fx; `used` is target / capacity before the least plan
impl DemandForecast { pub fn plan_of(&self, cell: usize, recipe: usize) -> i64; }   // the pair's own, else plan[cell]
impl GameDatabase { pub fn machine_output(&self, recipe: usize) -> Option<usize>; } // decision 23: index into outputs
```

- `plan[cell]` stays for investors and for a recipe that is new at the cell: the largest plan among its makers, no longer the last written. The investor asks `plan_of(cell, recipe)`.
- `plan_makers` counts target and capacity of the machine output and of the rest apart where there is one (since 12-29, decision 23). A maker of machines new to its cell starts at `START_PLAN`, not at the plan of the hand tools.
- Production reads the plan per facility (`facility_plan: &[i64]` in the job instead of `cell_plan`).
- **This changes era 1**, where hunting lodge and butchery sell meat into one cell. Its own commit; the report shows both plans before and after in the sample world.

- [ ] **Step 1: failing tests:** `two_recipes_of_one_cell_keep_their_own_plans` (lodge with an unsold second good, butchery without: different plans, and each facility runs at its own); `row_order_does_not_change_a_plan`; `a_recipe_new_to_a_cell_starts_with_the_cells_plan`; `the_use_of_a_glutted_maker_is_seen_below_the_least_plan` (target 5% of capacity: `plan` 100‰, `used` 50‰); `a_toolsmith_runs_for_the_gears` (era 2 method, gears wanted in full, hand tools not at all: plan 1000‰, where the average gives 333‰); `no_recipe_of_era_one_makes_a_machine` (both data folders at (1, 1): `machine_output` is `None` everywhere).
- [ ] **Steps 2-4:** the scenario tests pass. **Step 5:** commit "Forecast: a plan for each recipe of a market".

### Task 7: Machines, the change itself, the player's command (M3, M4, M5, M8, C1, C2)

**Files:** create `S/agents/production/machines.rs`, `S/agents/eras/change.rs`, `S/commands/method.rs`, `S/views/eras.rs`, `tests/method_change.rs`; modify `S/agents/production/{first_costs,job}.rs`, `S/commands/{mod,player_command}.rs`, `S/preview.rs`; `Tools/v44/native` only where a new command must be listed to compile.

**Interfaces, produced:**

```rust
pub(crate) struct Machines { pub good: GoodId, pub units: i64 }
impl Machines {
    pub fn needed(db: &GameDatabase, def: &FacilityDef, to: Method, from: Option<u8>, level: i32) -> Option<Self>;   // None: M4
    pub fn quote(self, world: &WorldState, services: &Services, buyer: (usize, i32)) -> Result<i64, i64>;   // coins with haul, or Err(units missing)
    pub fn buy(self, world: &mut WorldState, services: &Services, f: usize) -> i64;      // coins; the goods are used up
}
pub struct MethodChange { pub facility: usize, pub to: Method, pub works: i64, pub machines: Option<(Machines, i64)>, /* entry fee: Task 17 */ }
pub enum NoChange { Closed, SameMethod, NotOpen(Shut), Resting { until: i32 }, PlaceFull, Busy, NoMachines { good: GoodId, units: i64, missing: i64 } }
pub enum Shut { NotFinished, Kept { until: i32 } }            // Kept from Task 14
impl MethodChange {
    pub fn quote(world: &WorldState, services: &Services, f: usize, to: u8) -> Result<Self, NoChange>;
    pub fn total(&self) -> i64;
    pub fn carry_out(self, ctx: &mut EraCtx, payer: Account) -> i64;   // coins paid; never fails after a quote of the same moment
}
pub(crate) fn changes_at(facilities: &FacilityTable, node: i32, turn: i32) -> i32;   // rows with method_turn in the last 52 weeks
PlayerCommand::ChangeMethod { facility: i32, method: u8 }
pub struct MethodView { pub era: u8, pub running: bool, pub gain: i64, pub royalty_permille: i64, pub cost: Option<i64>, pub blocked: Option<NoChange> }
```

- `works` = `repurpose_cost(def, config) * level`. Machines are bought like seed: `input_sources` from the node, own lots first, the road charge on top, `buy_input` for the payment; all grades count.
- `needed` is `None` when the new method makes the machine good, when `to.era` is older than `from`, or when `to` is the type's first method.
- `carry_out`: works, machines, `set_method`, `consign_unused_store`, `withdraw_facility`, `facility_basis.add`, event `MethodChanged { facility, method }`. The level stays; a standing crop stays.
- `Busy`: closing, under auction or seized (`is_closing`, `closing::has_open_commitments` and today's title check). Decision 12 for the way back.
- `FirstCosts` gets `machines: i64`; `total` holds it; `quote` gets the method and answers `None` when machines are missing. Until Task 9 callers pass the type's first method.

- [ ] **Step 1: failing tests** in `method_change.rs`, world (1, 2), era 2 known:

```rust
#[test] fn a_change_costs_half_a_building_a_level_and_its_machines()  // level 2 bakery, 60 gears on the shelf at p: works = 2 * repurpose_cost, machines = 52 * p + haul; 8 gears left
#[test] fn the_toolsmith_needs_no_gears()
#[test] fn going_back_needs_no_gears()
#[test] fn without_gears_nothing_changes_and_nothing_is_paid()        // 25 on the shelf: NoMachines { missing: 1 }
#[test] fn two_at_a_place_and_no_third()                              // third: PlaceFull; 52 weeks later: open again
#[test] fn three_years_of_rest_unless_an_input_failed()               // turn + 155: Resting; fuel off every shelf: way back open at once and counted at the place
#[test] fn what_the_new_way_does_not_use_goes_on_sale()               // input store of the old recipe: consigned; open requests withdrawn
#[test] fn a_farm_saved_in_the_week_of_its_change_goes_on_the_same()  // crop stands, assert_saved_and_loaded, 8 weeks equal (review focus 1)
#[test] fn the_player_pays_what_the_preview_said()                    // preview total == coins gone; households and sellers have them; assert_conserved
#[test] fn the_player_is_told_what_is_missing()                       // MethodView.blocked for era 2: NoMachines with good, units, missing; era 3: NotOpen(NotFinished)
```

- [ ] **Steps 2-4:** the package gate; "nothing changes". **Step 5:** commit "Eras: machines, the change of a method, the player's command".

---

## Package C: The change

### Task 8: New goods come into trade in a running world (U1, U2)

**Files:** modify `S/agents/eras.rs` (the weekly doors move into `EraSystem`, decision 7), `S/agents/recipe_profit.rs`; tests in `tests/eras_shut.rs`.

- The first maker of a good nobody makes is founded on today's rule: price at the usual price, plan of an empty cell full. Nothing is added for it; the task proves it.

- [ ] **Step 1: tests:** `a_first_paper_mill_is_founded_by_an_ordinary_investor` (era 2 known, fibre and timber on the shelves, one rich group: founded at the next new year, paper in trade the week after its first batch); `a_known_good_nobody_makes_stays_at_its_usual_price` (52 weeks); `households_begin_with_the_basic_wish` (demand of the first week equals `own_wish` at the usual price); `the_lines_are_built_once_more_when_a_door_opens` (probe counter +1).
- [ ] **Steps 2-4:** run, repair what fails. **Step 5:** commit "Eras: the first maker and the first wish".

### Task 9: New workshops take the best way open to them (N1, N3, M5)

**Files:** create `S/agents/plots.rs`; modify `S/agents/investment.rs` (638, 718, 1082), `S/agents/{subsidies,state_projects}.rs`, `S/agents/production/first_costs.rs`, `S/commands/{facility,places}.rs`; tests `tests/era_founding.rs`.

**Interfaces, produced:**

```rust
// S/agents/plots.rs: today's four ways to take a plot become one. Task 13 adds the research house, Task 21 the closed plots
pub(crate) enum Plot { Town { price: i64 } }
impl Plot { pub(crate) fn cost(&self) -> i64; }                 // all the founder needs for it: what every money check before a founding asks
pub(crate) fn plot_for(world: &WorldState, (nodes, config): (&NodeTable, &SimulationConfig), node: i32, buyer: Account) -> Option<Plot>;
pub(crate) fn take_plot(world: &mut WorldState, plot: Plot, node: i32, buyer: Account, kind: TransferKind) -> i64;   // coins paid
/// The best method open to a new workshop of `def` at the site (decisions 9 and 15).
pub(crate) fn best_founding(site: &RecipeSite, def: &FacilityDef, founder: Founder) -> Option<(Method, FirstCosts)>;
```

- `plots.rs` is a move of today's rule (free plot, day's land price, coins to the households of the place, `used + 1`), used by the investor and the subsidised producer; what the player buys goes through `plot_for` too. In `found_facility` the plot is paid apart from the building, with the same kind and the same coins in all; the journal then holds two postings instead of one, the only thing that changes. `facility_basis.found` gets today's amount (`facility_value`) when both payments are whole. `used` rises only where a plot is free, as today, so a full town keeps its count **[Review 3]**.
- `best_founding` is used by the investor (new types and new uses) and the player's change of use. `Project` and `Founding` carry the method. `wanted` asks price, plan and stock of the machine output alone where there is one (decision 23).
- What the state founds with its own money (`Founder::Nation`: subsidised producer, farmland and mine projects): the newest method its nation has finished and `may_use(.., -1, ..)` lets it use, if the machines are to be had, a place is free under M5 and the whole lies above its target. A right that is kept shuts out every type but the state's mines (R12, N1) **[Review 3]**; else the type's first method. The machines are part of the cost that the state pays. A farm of a noble house (G6, `open_farm` of the dispositions plan): `Founder::Group` of its owner, and the machines join the price the house pays.

- [ ] **Step 1: failing tests:** `a_new_bakery_buys_its_gears_or_starts_the_old_way` (26 gears: method 2, gears gone; 25: method 1, no gears bought, `method_turn` -1); `a_new_kind_needs_no_gears` (paper mill); `a_full_place_founds_the_old_way`; `where_the_node_is_open_the_old_way_is_founded` (tools finished, food not: a new bakery on method 1, a new toolsmith on 2); `a_new_toolsmith_starts_without_gears_when_all_others_are_gone` (review focus 2); `state_money_buys_the_machines_of_a_finished_node` (100 gears on the shelf: subsidised bakery and state farm on method 2, 52 gears gone, the reserve paid them; 25 gears: method 1, none bought; node not finished: method 1); `a_house_founds_as_its_owner_may` (as far as `open_farm` exists by then); `a_second_toolsmith_is_founded_while_hand_tools_lie_unsold` (hand tools for 100 weeks on the shelf, no gears: founded on method 2); coins conserved in each.
- [ ] **Steps 2-4:** `investment` passes; "nothing changes". **Step 5:** commit "Eras: new workshops take the best way open to them".

### Task 10: The yearly look at the method (M1, M2, M5 to M7, M9)

**Files:** create `S/agents/eras/{review,shares}.rs`, `tests/method_review.rs`; modify `S/agents/{module,demand_forecast,bond_desk}.rs`.

**Interfaces, produced:**

```rust
pub struct MethodReviewSystem;                                 // "agents.method_review", Finance, LATE + 14
pub(crate) enum Habit { Calculating, Customary, Thrifty }      // HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL of groups.rs
pub(crate) fn runs(plan: Fx, min_plan: Fx, old_qty: i32, new_qty: i32) -> Fx;                        // decision 10
pub(crate) fn repays(habit: Habit, gain_a_week: i64, cost: i64, rules: &EraRules, payback_years: i32) -> bool;   // M6: gain * 52 * years >= cost, in i128
pub(crate) fn customary_follows(used_permille: i64, right_over: bool, rules: &EraRules) -> bool;
pub struct MethodShares { /* by (nation, trade, era): decision 16 */ }
impl MethodShares {
    pub fn of(world: &WorldState, services: &Services) -> Self;
    pub(crate) fn of_week(ctx: &mut SimContext) -> Arc<Self>;                       // built by the first who asks in a turn, held in the services with the turn, never saved
    pub fn used_permille(&self, nation: i32, tech: TechId) -> i64;                  // 0 of 0 is 0
    pub fn newer_permille(&self, nation: i32, trade: i32, than: u8) -> i64;         // X1
    pub fn value(&self, nation: i32, tech: TechId) -> i64;                          // what the whole trade would make a week by it, at usual prices (R8, R11)
}
```

- Which rows: this week's (decision 8), open, not the player's, not `Busy`. Order: row index. Each look quotes on the shelves as the one before left them.
- Candidates: `usable` methods other than the present one, whose inputs are at hand (decision 12). Gain: decision 10 on `weekly_gain`, thrifty with `AidUse::Never`. Pick: decision 9. In this package a finished node has no right, so `right_over` is true for it.
- Money: own coins above the reserve, then company bonds as the investor raises them (`offered`, `CompanyRooms::room`, `raise`), not for the thrifty and not for the state. Not whole: nothing happens.
- Too few machines: decision 11. `demand_forecast` adds `wishes` to `industry` of the cell and clears them.
- `MethodShares` is built from the rows at most once a week, by the first that asks (`of_week`), and held among the services with its turn, never saved and never used in another week. Research (`LATE + 4`, from Task 14 on), this look (14) and the tax (15, from Task 20 on) share that one; so all of a week see the shares of its first question **[Review 3]**. Kept longer, a loaded world would hold other shares than the one that went on. A view builds its own.

- [ ] **Step 1: failing tests:**

```rust
#[test] fn every_workshop_is_looked_at_once_a_year()             // 52 weeks: each open row once, in week (turn + f) % 52 == 0
#[test] fn a_calculating_owner_changes_when_it_repays_in_eight_years() // gain 1_000 a week: cost 416_000 yes, 416_001 no
#[test] fn a_thrifty_one_wants_two_years_and_its_own_coins()     // 104_000 yes, 104_001 no; own coins one short with bonds on offer: no
#[test] fn a_customary_one_waits_for_a_quarter_or_the_end_of_the_right() // 249, right running: no; 250: yes; 0, right over: yes
#[test] fn the_share_counts_only_types_that_can_change()         // trade of 4 whose types have a method of the era and 3 without one, 1 changed: 250
#[test] fn a_full_market_gives_no_gain_from_more_of_the_same()   // plan 500, quantity 8 -> 12: runs 0.333...; plan 800: 1
#[test] fn no_gears_no_change_but_a_bid()                        // input_bid + 26, wishes + 26; next forecast: industry of the cell + 26, wishes empty
#[test] fn two_owners_and_the_last_gears()                       // review focus 4
#[test] fn an_owner_without_fuel_goes_back()                     // (3, 3) world, fuel off every shelf: method 2 within the year, no machines, inside its rest
#[test] fn a_workshop_without_group_keeps_its_working_cash()     // and counts as calculating
#[test] fn the_states_mines_pay_from_their_enterprise()          // as a calculating owner, though its habit says customary; no bond, no treasury
#[test] fn the_players_workshop_is_left_alone()
#[test] fn the_players_command_goes_first()                      // one place left under M5, command and a due review in the same week: the player changes, the owner does not
#[test] fn a_solith_mine_under_a_full_quota_sees_no_gain()       // share == today's yearly output: no change; share twice that: change
#[test] fn one_and_eight_workers_agree()                         // 60 weeks from a finished era 2, equal save bytes; assert_conserved each week
#[test] fn the_shares_are_built_once_a_week()                    // probe: 1 in a week with several looks; anew the week after. Research and tax join in Tasks 14 and 20
#[test] fn a_save_between_two_reviews_goes_on_the_same()         // at weeks 5 and 13 of a quarter
```

- [ ] **Steps 2-4:** `… method_review`. **Step 5:** commit "Eras: owners look at their method once a year".

### Task 11: Usual prices follow the cost of making (P1 to P6, S2)

**Files:** create `S/economy/usual_prices.rs`, `tests/usual_prices.rs`; modify `S/economy/markets.rs` and the readers below.

**Interfaces, produced:**

```rust
/// Permille of the base price: ((inputs + aids at usual prices) + margin of the type's first recipe at base prices) * 1000
/// / outputs at base prices. The margin may be negative. A royalty is left out.
pub fn method_figure(db: &GameDatabase, usual: &[i32], def: &FacilityDef, method: Method) -> i64;
pub fn close_year(world: &mut WorldState, db: &GameDatabase);  // every figure from the usual prices of the year before
pub fn at_start(db: &GameDatabase) -> Vec<i32>;                // figures when every workshop runs method(db.era())
```

- World average for a base good: figures of the open workshops making it, weighted by `output_scale(level) * quantity`. New figure = `old + (average - old) * step / 1000`, at least the floor. A good nobody makes keeps its figure. Goods of `METAL_KEYS` stay at 1000 for ever (P6), and count at their base price as an input. `at_start` repeats without the step until nothing moves, at most 64 rounds; (1, 1) gives 1000 for every good, exactly.
- `good_usual_price = max(LEAST_GOOD_PRICE, base * figure / 1000)`, set by `apply_eras`.

| Takes the usual price | Keeps the base price |
|---|---|
| `pricing/reprice` 402 (pull); `production/job` 816 and `job/crop` 142 (wage), `requests/post` 124 (the same wage foretold); `recipe_profit` (investor's gate and wage); `asset_prices` 203; `places::add_prices` 50, `subsidies` 247, `state_projects` 421 (dear or not); `contract_system` 393; `requests/town` 40 `anchor_price`; `merchants/system` 797 (rumours, freight); `custody/freight` 115, `relocation/assets` 95 (value without a market); start price of a cell; **[Lead 12-29]** `demand_forecast` 592 `wholesale_retail` (what a dealer expects to sell at where nobody asked) | `pricing/consumption` 320, `pricing/fresh` 210, `demand_forecast` 54 (**[Lead 12-29]** price usual, anchor base), 625, `bid_pass` 722, `merchants/needs` 116 (how much is wanted at a price); `licenses` 60, `policy_system` 501 (S2); statistics |

The plans that wait follow section 12 of the spec: what is paid or stored by a price takes the usual one (limit of BM2, poor chest of BK2), a fixed measure of worth keeps the base price (SP1, BK5, BM1).

- [ ] **Step 1: failing tests:**

```rust
#[test] fn era_one_costs_one_thousand()                          // both data folders: every type, every good, exactly 1000
#[test] fn more_from_the_same_is_cheaper()                       // in 10 at 10, out 8 at 15 (margin 20); second recipe out 12: 120 * 1000 / 180 == 666
#[test] fn two_outputs_share_one_figure()
#[test] fn cheaper_inputs_pass_on()                              // flour at 700: bread's figure falls by the flour's share
#[test] fn the_figure_moves_three_tenths_a_year_and_not_below_its_floor()  // 1000 -> 666: 900 after a year (integer division towards zero), then 830
#[test] fn the_market_is_pulled_to_the_usual_price()             // empty demand and supply: price settles at usual * index
#[test] fn wages_a_run_stay_when_a_batch_grows()                 // quantity x 1.5, figure 667: wage within 1 of before
#[test] fn households_eat_more_of_cheaper_bread()                // same coins, price at 700: units wanted above those at 1000
#[test] fn coin_metals_keep_their_price_and_their_quota()        // every mine on method 4: figure of solith and argen 1000; next year's quota is not lower than at method 1
#[test] fn money_does_not_move_the_figure()                      // price index doubled: figures equal
#[test] fn figures_come_back_from_a_save()
```

- [ ] **Steps 2-4:** package gate; "nothing changes" at (1, 1). **Step 5:** commit "Eras: usual prices follow the cost of making".

### Task 12: Starting in a later era; free mode holds the eras (B1, B2, L2)

**Files:** modify `S/agents/start/{spawn,demand,balances,crops}.rs`, `S/simulation.rs`, `Tools/v44/native/src/{trade,session}.rs`; tests `tests/era_start.rs`, native tests beside `trade.rs`.

- Start era e: every node up to e finished everywhere without a right and without givers, its goods in trade, method of every workshop `method(e)` with `method_turn` -1, figures `at_start`. So every nation has entered e and the nodes of e + 1 can open. A workshop whose method needs an input that no workshop of its continent makes starts on the newest method without it. The state's aether mines are spawned like its ore mines, on veins.
- Native: `const FREE_LAST: u8` (the answer after Task 3); `free_world(large, start)`; a save is opened with `EraSpan::of_hash`; no span fits: today's message for a save of other data. Scenarios stay at `load`.
- The start menu's choice of era is in Task 24; until then `start` is 1.

- [ ] **Step 1: failing tests:** `a_start_in_era_three_is_whole` ((3, 4): every workshop on its era 3 method or the newest below, soap in trade, canned food in its group, no node of era 4 finished, every node up to 3 finished and free of charge; aether mines stand on veins and belong to state enterprises; 13 weeks conserved); `a_continent_without_fuel_starts_without_it` (no refinery there: its workshops on method 2 or 1); the report names how many of the 47 fuel users had fuel after 13 weeks; `a_save_finds_its_own_eras` (three spans, same file name); `a_save_of_other_eras_is_refused_with_a_message` (review focus 5: a (1, 2) save in a (1, 4) world and a save without `agents.eras`: `Err`, no panic); `scenarios_hold_era_one`.
- [ ] **Steps 2-4:** package gate; `cargo test` of the native client. **Step 5:** commit "Eras: free mode holds the later eras".

---

## Package D: Research and rights

### Task 13: Bars, houses and projects (R3 to R6, R9, R13 in part, C4)

**Files:** create `S/agents/research/houses.rs`, `S/commands/research.rs`, `tests/research_houses.rs`; modify `S/agents/research.rs`, `research/tree.rs`, `S/agents/{module,plots}.rs`, `S/commands/{mod,player_command}.rs`, `S/preview.rs`, `S/stats/{news,news_hook,news_save}.rs`, `S/event_record.rs`.

**Interfaces, produced:**

```rust
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub enum Giver { Group(i32), State }                          // this order settles equal points: the lower number, the state last
pub struct Bar { pub points: i64, pub givers: BTreeMap<Giver, i64>, pub finished: i32 /* turn, -1 */ }   // points without a giver: points - sum
impl ResearchTree {
    pub fn bar(&self, nation: i32, tech: TechId) -> &Bar;
    pub fn open(&self, db: &GameDatabase, nation: i32, tech: TechId) -> bool;       // era entered, all before it finished, itself not
    pub fn entered(&self, db: &GameDatabase, nation: i32, era: u8) -> bool;         // R3: finished * 2 >= nodes of the era; era 1 always
    pub(crate) fn give(&mut self, db: &GameDatabase, nation: i32, tech: TechId, giver: Giver, points: i64);   // R9 inside
    pub(crate) fn gift(&mut self, nation: i32, tech: TechId, points: i64);          // R13: in nobody's name, without R9
    pub(crate) fn forget_giver(&mut self, giver: Giver);                            // R6: the points stay
}
pub enum Aim { Node(TechId), Quality(i32) }                    // Quality of a trade: Task 18
pub struct Project { pub aim: Aim, pub years: u8, pub paid_weeks: i32, pub given: i64, pub unpaid: u8 }
pub struct House { pub node: i32, pub level: i32, pub project: Option<Project>, pub idle_since: i32 }
pub struct ResearchHouses { pub rows: BTreeMap<(i32, u8), House> }   // (group, 0 or 1)
pub(crate) fn house_quote(world: &WorldState, services: &Services, group: i32) -> Option<i64>;    // plot and building; None: no plot, or two houses already
pub(crate) fn found_house(ctx: &mut ResearchCtx, group: i32) -> Option<u8>;
pub struct ResearchSystem;                                    // "agents.research", Finance, LATE + 4
PlayerCommand::{FoundResearchHouse, RaiseResearchHouse { slot: u8 }, StartResearch { slot: u8, aim: Aim, years: u8 }, StopResearch { slot: u8 }}
```

- A house costs `facility_value[Tertiary]` and a plot (`plot_for`), paid by the group: building to the households as `Construction`, plot as in Task 9. Weekly cost: `facility_upkeep[Tertiary] * level`, with a project also `pay_a_week * level`, both as `Wage` to `Account::Households(world.household_account_node(node))`. Upkeep the group cannot pay is lost, as with a workshop's wages.
- The extra (`extra_*`) is `given * permille / 1000`, given once in the week the term is full, in the same giver's name. `given` is what was put in the bar before R9; `give` multiplies by `1 + finished elsewhere / other nations`, in integers, for nodes only.
- A full bar: `finish`, every project on it ends, `Rights::begin` (Task 14; until then finished means free), news. `entered` turning true: news `EraEntered` and event. An idle house of an owner other than the player closes two years after `idle_since`; until Task 21 its plot stays used.
- Who may found: groups of kind company or private enterprise in a nation, with `last_era() > 1`. `Aim::Quality` is refused until Task 18.

- [ ] **Step 1: failing tests** in `research_houses.rs`, world (1, 3), projects started by hand:

```rust
#[test] fn a_week_of_a_house_costs_20_000_and_gives_100_points()  // level 2: 40_000 and 200; the households of the place have the coins
#[test] fn the_longer_term_gives_more_and_only_at_its_end()       // quality or a node of 80_000: 1 year 5_200; 8 years 41_600 * 1.3 = 54_080; stopped after 200 weeks: 20_000
#[test] fn thirteen_weeks_without_pay_end_it()                    // 12 empty weeks and a paid one: goes on, term 12 weeks longer; 13: ended, points stay
#[test] fn a_full_bar_ends_every_project_on_it()                  // three houses of two owners: all idle the same week, nothing paid after it
#[test] fn those_behind_get_more_for_their_points()               // 5 nations, 2 of the other 4 have it: 100 -> 150; all 4: 200
#[test] fn a_node_waits_for_those_before_it()                     // food, era 2, before tools, era 2: StartResearch refused; after it: accepted
#[test] fn a_bar_full_before_its_turn_is_finished_when_it_opens()
#[test] fn seven_of_thirteen_enter_the_era()                      // 6: no; 7: yes, news once, power of era 3 opens there and nowhere else
#[test] fn an_idle_house_closes_after_two_years_and_the_players_stays()
#[test] fn a_giver_that_ends_leaves_its_points()                  // forget_giver: points equal, givers without it, houses gone
#[test] fn nations_without_people_or_workshops_are_no_trouble()   // review focus 3
#[test] fn the_player_pays_what_every_owner_pays()                // four commands: quote == coins gone; a third house, a term of 3 years, a node abroad: refused
#[test] fn at_era_one_alone_there_is_no_research()                // (1, 1): commands refused, section empty
#[test] fn a_project_comes_back_from_a_save()                     // at week 5 of an unpaid stretch; 1 and 8 workers equal over 60 weeks; assert_conserved each week
```

- [ ] **Steps 2-4:** `… research_houses`. **Step 5:** commit "Research: bars, houses and projects".

### Task 14: The right (R10 to R13, M6, S5)

**Files:** create `S/agents/research/rights.rs`, `tests/research_rights.rs`; modify `S/agents/research.rs` (`may_use`), `S/agents/eras/{review,change}.rs`, `S/agents/recipe_profit.rs`, `S/agents/production/{mod,job,job/crop,upkeep,first_costs}.rs`, `S/agents/{income_tax,asset_prices}.rs`, `S/agents/intermediation/hiring/succession.rs` (`mark_closed` 951), `S/commands/research.rs`, `S/stats/{journal,save,cash_tables}.rs`, `S/stats/macro_accounts/lines.rs`, news files as in Task 13.

**Interfaces, produced:**

```rust
pub struct Right { pub holder: Giver, pub kept: bool, pub until: i32, pub free: Vec<Giver> }   // free: gave a tenth or more, the holder among them
pub struct Rights { pub rows: BTreeMap<(i32, TechId), Right>, pub gifts: Vec<bool> /* by tech, R13 */, pub books: RoyaltyBooks, /* abroad: Task 17 */ }
pub enum Purse { Group(i32), Nation(i32) }
pub struct RoyaltyYear { pub got: i64, pub paid: i64 }          // one calendar year, weeks 0 to 51. Group: royalties and fees got, research and fees paid (S5). Nation: royalties got and paid by its people (T4)
pub struct RoyaltyBooks { year: i32, this: BTreeMap<Purse, RoyaltyYear>, last: BTreeMap<Purse, RoyaltyYear> }
impl RoyaltyBooks {
    pub(crate) fn book(&mut self, year: i32, purse: Purse, entry: RoyaltyYear);   // the only writer; adds. The first entry of a new year moves `this` to `last`, or empties `last` if a year was left out
    pub fn of(&self, year: i32, purse: Purse) -> RoyaltyYear;                     // `this` or `last`, whichever is that year; else zeros
}
impl Rights {
    pub(crate) fn begin(world: &mut WorldState, services: &Services, nation: i32, tech: TechId, turn: i32);   // R10; none where nobody gave a tenth
    pub fn over(&self, tree: &ResearchTree, nation: i32, tech: TechId) -> bool;      // finished and no right runs: M6
    pub(crate) fn owed_to(&self, group: i32, nation: i32, tech: TechId) -> Option<(i32, Giver)>;   // for a workshop that runs the method, kept or not: the nation whose right it is, and its holder
    pub(crate) fn sell(&mut self, nation: i32, tech: TechId) -> bool;                // false when it is sold already
}
pub(crate) fn sells(royalties_a_week: i64, lost_alone_a_week: i64) -> bool;           // R11: the first is greater
pub(crate) fn group_ended(world: &mut WorldState, group: i32);                       // R6, R13: rights to the state, points to nobody, houses and uses away
PlayerCommand::SellRight { nation: i32, tech: TechId }
```

- `may_use` from now on: not finished: `None` (abroad: Task 17). Finished, no right or the asker in `free`: `Free`. Right of the state or sold: `Royalty`. Kept: `None`, but `Royalty` for a mine of the state (`is_mine(def)`, asked for the state or its enterprise). That is why `may_use` takes the type: the other workshops of a state enterprise are shut out like everybody's (N1) **[Review 3]**. A workshop that runs the method is never asked again; it owes by `owed_to`.
- Royalty of a week: decision 35. What `Upkeep` needs for it is a new field, filled where `production/mod.rs` builds it (638-652) **[Review 4]**. A workshop owes only for the node of the method it runs. `RecipeSite` gets it through `Terms`, so review, founding and preview count it. `ResearchSystem` takes `MethodShares::of_week` before the choice of R11 **[Review 3]**.
- R11 for owners other than the player: at the beginning of the right and at each new year while kept. Royalties: decision 32 over the whole trade; what it loses: for each own workshop its gain by the node times (1 - own share of capacity at the cell of its first output).
- End: `until <= turn` at the start of `ResearchSystem`; the row goes, `gifts[tech]` is set, the givers of that bar are dropped. A node finished without a right sets `gifts` and drops its givers at once, since it has no right that could end **[Review 3]**. Two kinds of node have none **[Review 4]**: one whose bar filled while nobody gave a tenth, by the gift of R13 (`gifts` is set already then) or by more than ten small givers; and those of the eras before the start (Task 12), which every nation has, so no gift is ever due for them. Gift at each new year: `points * gift / 1000` to every nation that has not finished it, by `ResearchTree::gift`: in nobody's name and without R9, so a tenth is a tenth **[Review 3]**.
- `group_ended` is called in `mark_closed`. No group that may research ends today; the test ends one by hand.
- The books hold calendar years **[Review 5]**. Everything is booked under `clock.year()` of its week: royalties in `Upkeep::run`, research at `LATE + 4`, fees in the look or by the command. No step sets them back, so the order within the first week of a year does not matter: whoever books first turns the page. The tax of that week (`LATE + 15`) and `ResearchYear` (Task 23) read `of(year - 1)`, the year today's tax names (`income_tax` 161). A workshop's own book still runs from tax to tax: what it pays in week 0 lowers its old year, while its holder counts it in the new one. Each side counts it once.
- Tax: decision 36, in `collect` after the workshops, by today's `pay`, on `of(year - 1)`. The bond limit reads tax only, so a royalty to the treasury does not move it.
- Worth (S5) **[Review 3]**: `asset_prices::weekly_earnings` takes off the royalty that the workshop owes a week, so its asking price and share price fall with it and rise again when the right ends. What a group gets reaches its owners through the payout of decision 36 alone, since a group issues no shares.

- [ ] **Step 1: failing tests** in `research_rights.rs`:

```rust
#[test] fn the_largest_giver_holds_it_for_five_years()            // A 15_000, B 7_500, C 2_499, state 1: holder A, free [A, B]; week 259: runs; week 260: over
#[test] fn equal_points_go_to_the_lower_number_and_the_state_is_last()
#[test] fn a_node_filled_by_the_gift_alone_is_free_at_once()      // no right, no royalty, over() is true, its list of givers is empty
#[test] fn the_choice_of_the_holder_takes_the_shares_of_the_week() // probe of Task 10: a week with the choice of R11 and looks: 1
#[test] fn a_kept_patent_stops_the_new_way_and_not_the_old()      // neighbour: NotOpen(Kept), no new type founded; its old method and bread go on; its workshop already on the method goes on and pays
#[test] fn a_sold_right_and_the_states_let_everybody_in()
#[test] fn the_royalty_is_a_twentieth_at_the_usual_price()        // 100 units at 40: 200 coins, after the wages, before the dividend; B pays nothing
#[test] fn an_unpaid_royalty_leaves_no_debt()                     // 150 coins left: 150 paid, nothing accrued, next week 200 due again
#[test] fn the_states_mines_are_never_shut_out_and_pay()
#[test] fn a_state_enterprises_bakery_is_shut_out_like_any_other() // one enterprise, a kept right on food and one on mineral: may_use None for its bakery, Royalty for its mine
#[test] fn twelve_bakeries_in_six_towns_sell_and_three_of_five_keep() // 64_700 against 28_800 a week: sells; 11_800 against 67_300: keeps (the two examples of R11)
#[test] fn selling_is_for_good()                                  // a kept right of an owner sold at the next new year; SellRight twice: refused
#[test] fn a_right_whose_holder_ends_goes_to_the_state()          // until stays, kept becomes false
#[test] fn after_the_end_the_others_get_a_tenth_a_year()          // another nation, all others have it: 2_500 a new year in nobody's name, not 5_000; finished free after ten
#[test] fn a_royalty_is_income_and_no_tax()                       // the state's bond limit unchanged; the group's net of the year taxed once; its payout counts it
#[test] fn a_royalty_lowers_the_worth_of_the_workshop_that_pays()  // weekly_earnings less the week's royalty, share_fundamental with it; the holder's workshops as before; the right ends: as before for both
#[test] fn the_first_week_of_a_year_is_not_in_the_old_tax()        // a holder with 100_000 got in year 2; in week 0 of year 3 it pays 20_000 for research and gets 5_000: of(3) holds both, the tax of that week is the one on 100_000; the same tax if nothing is booked that week
#[test] fn a_year_without_an_entry_is_not_taxed_twice()           // got in year 2, nothing in year 3: no tax in week 0 of year 4, with and without an entry in that week
#[test] fn a_right_comes_back_from_a_save()                       // in the week before it ends; 1 and 8 workers equal
```

- [ ] **Steps 2-4:** `… research_rights`; "nothing changes". **Step 5:** commit "Research: who holds the right, and what it brings".

### Task 15: What owners research (R8)

**Files:** create `S/agents/research/choice.rs`, `tests/research_choice.rs`; modify `S/agents/research.rs`.

**Interfaces, produced:**

```rust
pub(crate) struct Prospect { pub aim: Aim, pub a_year: i64, pub cost: i64 }   // a_year: what it brings a year of the right, cost: pay for the missing points, and a house
impl Prospect { pub fn pays(&self, rules: &ResearchRules) -> bool; pub fn better_than(&self, other: &Self) -> bool; }   // i128, cross multiplied; ties: lower tech, node before quality
pub(crate) fn from_others(value_of_others_a_year: i64, rules: &ResearchRules) -> i64;   // royalty * right_years / (2 * adoption_years)
pub(crate) fn prospects(world: &WorldState, services: &Services, shares: &MethodShares, group: i32) -> Vec<Prospect>;
pub(crate) fn term(spare_coins: i64, weeks_missing: i64, rules: &ResearchRules) -> u8;   // 8, 4, 2 or 1: the longest it can pay whole; else 1
```

- A node: `a_year = 52 * own gain (decision 32) + from_others(..)`, times `right_years`, against `cost`. Pays when that is at least `least_return_permille / 1000` times the cost. Cost: missing points after R9 at the price of decision 29 **[Review 5]**, and `house_quote` if it has no idle house. Better: more a coin.
- Only open nodes, and only where own points and all that is missing are more than the largest other giver has.
- Money: what the group holds above `group_start_cash` of its kind, never bonds. First year: `min(52, weeks missing) * pay_a_week`, and the house.
- Habits: `HABIT_CALCULATING` every trade, `HABIT_CUSTOMARY` trades in which it has an open workshop, `HABIT_FRUGAL` quality only (nothing until Task 18). One project a year, only where nothing of the group runs (R8) **[Review 3]**.

- [ ] **Step 1: failing tests** in `research_choice.rs` (the first seven on `Prospect`, `from_others` and `term` with plain numbers):

```rust
#[test] fn one_workshop_of_its_own_can_be_enough()                // node 25_000, house there: gain 2_000_000 a year: starts; 1_999_999: does not
#[test] fn of_the_others_a_sixth_counts()                         // royalties of all others 6_000_000 a year: a_year 1_000_000
#[test] fn points_already_given_make_it_cheaper()                 // 10_000 of 25_000 there, a third of the others have it: pay for 11_250 points
#[test] fn the_habits_look_at_different_trades()                  // calculating: all; customary: its own trades; thrifty: quality only
#[test] fn it_must_still_be_able_to_lead()                        // rival 13_000 of 25_000, own 0: no; rival 12_000, 13_000 missing: yes
#[test] fn it_pays_the_first_year_from_what_it_can_spare()        // 1_040_000 and the house above its reserve: starts; one coin less: does not
#[test] fn the_longest_term_it_can_pay()                          // spare 4_160_000: 4 years; 1_040_000: 1 year
#[test] fn one_choice_a_year_and_none_while_a_project_runs()      // rich, two nodes that pay: one project and one house; the next look, project still running: nothing
#[test] fn a_node_whose_fuel_nobody_sells_yet_still_draws()       // gain at usual prices where there is no market price
#[test] fn owners_look_once_a_year_in_their_own_week()            // (turn + g) % 52 == 0; the player's company never
#[test] fn a_small_world_researches_by_itself()                   // (1, 2), 60 weeks, all groups funded: some house works, assert_conserved, 1 and 8 workers equal
```

- [ ] **Steps 2-4:** `… research_choice`. **Step 5:** commit "Research: owners choose what pays".

### Task 16: The state's part (R7)

**Files:** create `S/agents/research/state.rs`, `tests/research_state.rs`; modify `S/agents/research.rs`.

**Interfaces, produced:**

```rust
pub struct StateResearch { pub aim: Vec<i32> /* by nation: TechId or -1 */ }
impl StateResearch { pub(crate) fn pick(world: &WorldState, db: &GameDatabase, nation: i32) -> Option<TechId>; }   // new year
pub(crate) fn state_points(excess: i64, private_lead: Option<(i64, i64)>, rules: &ResearchRules) -> i64;   // (largest private giver at work, the state's own): decision 30
```

- `pick`: among open nodes without a private project, the one with the most unfinished nodes behind it (directly or through others) in that nation, then the lower tech. If private owners are at work on all: the least missing points, then the lower tech. Kept until the next new year; a node finished before leaves it idle until then.
- A week: `min(excess * state_share / 1000 / 52, state_houses * pay_a_week)` by decision 29, from `state_excess`, as `Wage` from `BankReserve` to the households of `banks.nation_node`. The cap of decision 30 counts in points of the bar, so after R9.

- [ ] **Step 1: failing tests** in `research_state.rs`:

```rust
#[test] fn the_state_opens_the_trunk_first()                      // no private owner at work: tools of era 2, for which all twelve others wait
#[test] fn it_gives_a_fifty_second_of_a_tenth_of_its_excess()     // excess 5_200_000: 10_000 coins, 50 points; 52_000_000: 60_000 coins, 300 points
#[test] fn it_pays_for_whole_points_only()                        // excess 5_250_000: 10_000 coins, not 10_096
#[test] fn it_takes_what_nobody_works_on()                        // private owners on tools: another open node; none open: tools
#[test] fn it_never_passes_an_owner_at_work()                     // private 1_000, state 990: 9 points and 1_800 coins, next week nothing; the owner stops: it goes on
#[test] fn behind_on_its_bonds_it_gives_nothing()                 // and what comes after it in the week (spending, projects) sees what is left
#[test] fn the_scholars_live_in_its_capital()
#[test] fn a_nation_without_people_workshops_or_companies_holds_nobody_up()   // review focus 3, each case alone and all three: a pick or none, no panic, the other nations give as before
```

- [ ] **Steps 2-4:** `… research_state`. **Step 5:** commit "Research: the state helps the trunk along".

### Task 17: The use from abroad (R14)

**Files:** create `S/agents/research/abroad.rs`, `tests/research_abroad.rs`; modify `S/agents/research.rs` (`may_use`), `S/agents/eras/{review,change}.rs`, `S/agents/production/{mod,upkeep}.rs`, `S/commands/research.rs`.

**Interfaces, produced:**

```rust
pub struct Offer { pub nation: i32, pub tech: TechId, pub fee: i64 /* seller's coin, what the seller gets */, pub cost: i64 /* buyer's coin: the fee changed, and the exchange's fee */, pub royalties: i64 /* buyer's coin */ }
pub(crate) fn best_offer(world: &WorldState, services: &Services, group: i32, tech: TechId, value_a_week: i64) -> Option<Offer>;   // R14: least cost + royalties, same coin, lower nation; only sellers whose whole fee can be changed this week
pub(crate) fn buy_use(ctx: &mut ResearchCtx, group: i32, offer: &Offer) -> bool;     // the whole fee or nothing
/// Pays across coins as far as the exchange can this week. `Whole`: all or nothing. Returns the coins that left the payer.
pub(crate) fn pay_across(world: &mut WorldState, (nodes, config): (&NodeTable, &SimulationConfig), payment: (Account, Account, i64, TransferKind), how: Exact) -> i64;
Rights.abroad: BTreeMap<(i32, TechId), i32>                                          // group, tech: the nation whose right it bought
PlayerCommand::BuyUse { nation: i32, tech: TechId }
```

- In the look (Task 10) a method whose node is not finished in the workshop's nation joins the candidates when `best_offer` has one; `carry_out` pays the fee first. `MethodChange` gets `entry: Option<Offer>`, and `total()` counts `entry.cost`, so payback, money check and bonds all see it in the buyer's coin. Without a group: no offer.
- The money check covers the exchange as with `Plot::cost()` **[Review 5]**: `best_offer` passes over a seller whose whole fee is more than `ExchangeBudget::available_in_world` or than the reserve of the seller's coin holds, moving nothing; none left: `None`. So no bond is raised for a use that cannot be paid, and `carry_out` still never fails after a quote of the same moment: bonds are sold within the nation (`bond_desk::raise`) and take nothing from the exchange.
- Fee: `points of the node * pay_a_week / points_a_week * entry_fee / 1000`, multiplied before it is divided **[Review 5]**. `royalties`: royalty of the workshop a week times the weeks the right has left. `cost` and `royalties` are compared in the buyer's coin at the week's rate.
- Who gets it **[Review 5]**: `owed_to` names the nation whose right it is, at home the workshop's, for a use from abroad the seller's (`Rights.abroad`). `Giver::Group` is paid at its own account, `Giver::State` at the treasury of that nation (`Account::BankReserve`), never by `state_account` of the workshop's node. `buy_use` pays the fee to the same account.
- `pay_across` takes the world, `NodeTable` and the config, no `Services`: budget (`ExchangeBudget::take`, `put_back`) and rate stand in the world, the fee in the config, and `Upkeep` holds the other two. So a royalty across coins is paid in `Upkeep::run` where decision 35 puts it, before the dividend **[Review 3]**. It uses `pay_exactly` or `convert_and_pay` as they are; within one coin it is `transfer`. The buyer pays the exchange's fee.
- `may_use` where the nation has not finished the node: bought and that right still runs: `Royalty { nation }`; bought and it has ended: `Free`; else `None`. Where the nation has finished it, what was bought no longer counts there. That is the last sentence of R14 ("When the buyer's own nation finishes the node, the royalty abroad ends and the right of the place counts from that day"), and it speaks of the buyer's workshops in its own nation: a workshop of the same owner in a third nation keeps the use and pays until the seller's right ends (decision 37) **[Review 4]**.
- `abroad` does not grow for ever **[Review 3]**: an entry goes when its group ends, and at the new year after every nation has finished the node (`finished(-1, tech)`), when nobody can ask for it any more. The buyer's own nation finishing it is not enough: by decision 37 the use still serves a workshop in a third nation.

- [ ] **Step 1: failing tests** in `research_abroad.rs`:

```rust
#[test] fn an_owner_buys_the_use_from_abroad()                    // same coin: fee 500_000 in the week of the change, then the royalty to the holder abroad
#[test] fn the_fee_counts_in_the_payback()                        // cost with fee one coin above the habit's limit: no change, no fee
#[test] fn the_cheapest_seller_wins()                             // right with 1 year left before one with 4; equal: same coin; equal: lower nation
#[test] fn a_kept_right_is_not_for_sale_abroad()
#[test] fn between_two_coins_the_exchange_pays()                  // fee + the exchange's fee left the buyer; assert_conserved per coin
#[test] fn no_exchange_no_use()                                   // the exchange can change one coin less than the fee: nothing paid, no change; its next look asks again
#[test] fn no_bond_is_raised_for_a_use_that_cannot_be_paid()       // own coins short, room for bonds, the exchange one coin short: no bond, no offer, coins as before; the exchange whole: bonds for total() less its own coins, fee paid, method changed
#[test] fn the_treasury_of_the_seller_gets_the_royalty()          // a bakery in A on a use bought from the state of B: B's treasury has fee and royalty, A's has none
#[test] fn a_royalty_the_exchange_cannot_carry_is_not_owed()      // 200 due, 120 can be changed: 120
#[test] fn the_use_outlives_the_right()                           // after the end: no royalty, a second bakery of the owner may change too
#[test] fn at_home_the_right_of_the_place_counts()                // own nation finishes the node, a rival holds and sells: royalty to the rival, none abroad; the rival keeps: the owner's bakery on the method goes on; its bakery in a third nation without the node pays the seller abroad as before
#[test] fn a_use_is_forgotten_when_nobody_can_ask_for_it()        // buyer's nation finished, a third not: stays, and serves a bakery there; all finished: gone at the new year; group ended: gone
#[test] fn a_use_comes_back_from_a_save()
```

- [ ] **Steps 2-4:** `… research_abroad`; the package gate. **Step 5:** commit "Research: the use of a right abroad".

---

## Package E: Quality

### Task 18: The level of an owner (R15, R16)

**Files:** create `S/agents/research/quality.rs`, `tests/research_quality.rs`; modify `S/agents/research/{houses,choice}.rs`, `S/agents/production/{lines,lines_cache,job}.rs`, `job/output.rs` (`plan_output` 243), `S/agents/facilities/remote_sale/opening.rs` (594).

**Interfaces, produced:**

```rust
pub struct QualityLevels { pub points: BTreeMap<(i32, i32), i64>, pub best: Vec<i32> /* permille by trade */ }   // (group, trade)
impl QualityLevels {
    pub fn permille(&self, group: i32, trade: i32) -> i64;                            // points * 100 / quality_points
    pub fn limit(db: &GameDatabase, tree: &ResearchTree, nation: i32, trade: i32) -> i64;   // 100 + 100 per finished node of the trade at home
    pub(crate) fn learn(&mut self, db: &GameDatabase, tree: &ResearchTree, group: (i32, i32), trade: i32, points: i64) -> bool;   // R16 inside; true: at the limit
}
```

- With `last_era() > 1` every output line gets its next higher grade (`up_good` and its three columns), pieces of `METAL_KEYS` and the best grade excepted; at (1, 1) only those that have it today. Where `up_good` was the sign for "has a specialty or an aid for quality", ask those two instead.
- `plan_output`: `upgraded = (specialty + aid + quantity * level / 1000).min(quantity)`; `capped` stays the last word. The remote sale computes the same sum.
- Without a group: level 0. The level is read by owner each week, so no cache key changes.
- `Aim::Quality` is open now, for player and owners. A project gives `learn` its points each week and its extra at the end; at the limit it ends, and points above the limit are not kept.
- Choice: Δ is the way from the level to the limit; brings `Δ * (price of the next grade - price) * units a week` over the own workshops of the trade, at each one's best market, nothing where the next grade is not dearer.

- [ ] **Step 1: failing tests** in `research_quality.rs`:

```rust
#[test] fn points_become_a_level()                                // 12_500: 50; 25_000: 100
#[test] fn the_limit_grows_with_the_trades_nodes()                // era 1: 100; food of era 2 finished at home: 200 in food, 100 elsewhere; the project ends at the limit
#[test] fn whoever_is_behind_learns_faster()                      // best 200, own 0: twice; own 100: one and a half; best 0: once
#[test] fn the_level_joins_specialty_and_aid()                    // 1_000 units, specialty 200, aid 200, level 100: 500 a grade higher
#[test] fn poor_material_still_sets_the_limit()                   // lowest input one grade below: not one unit above it
#[test] fn coin_metals_have_no_level()
#[test] fn a_sold_workshop_takes_the_level_of_its_new_owner()     // and one without a group has none
#[test] fn no_level_no_change()                                   // (1, 4), no level anywhere: the week's output equals that of the parent commit; (1, 1): up_good as today
#[test] fn quality_draws_an_owner()                               // prospects: units a week * 100 permille * (next grade - this grade) * 52 at its best market
#[test] fn levels_come_back_from_a_save()
```

- [ ] **Steps 2-4:** `… research_quality`; package gate; "nothing changes". **Step 5:** commit "Research: quality per owner and trade".

---

## Package F: Aether, and those left behind

### Task 19: The first aether (A1 to A4)

**Files:** modify `S/agents/state_projects.rs` (`plan` 198, `next_to_start` 181, `start_next` 149, `site_on_land` 332, `some_type_fits` 370, `neediest_land` 381); tests `tests/aether_start.rs`.

**Interfaces, produced:** `fn first_aether(&self, nation: i32) -> Option<StateProject>` of `Planner`: kind `MINE`, `def_index` of the aether mine, at the site of decision 39. `None` when `last_era() < 3`, power of era 3 is not finished there (`ResearchTree::finished`: a kept right does not stop the state's mines, R12), one stands or is under way in that nation, or no site is permitted.

- `plan` asks it first. If there is one: farmland goes before it when `necessity_gap_permille > 0`, and nothing else is planned that year. It is planned without a look at the year's budget and starts once decision 39 says it can be paid; until then `next_to_start` returns it and so holds the others back.
- The place **[Review 3]**: `site_on_land`, `neediest_land` and `some_type_fits` get `only: Option<i32>`, a type. With it the hungriest place is looked for only among those where that type fits. Today the place comes first and the type after, so a hungrier ore village would hide the vein and the rule would rest for ever. Today's callers pass `None`.
- "Can be paid" **[Review 3]**: `start_next` asks `state_excess >= cost_of` for this project alone, so the state's target stays whole; every other project keeps `spendable(n) < cost`.
- With the building race joined **[Review 3]** (section 12 of the spec): temple, wall and checkpoint (BC5) come after farmland and this mine. A site that has begun and waits for wood or tools keeps its turn, since `next_to_start` gives nothing while one is under way, until BM4 gives it up after `site.idle_weeks`; at the next new year `plan` asks for the mine again.
- `is_mine` stays `Primary && state_owned`: both mines. Later aether mines come by today's rule for dear ore (A3); a mine of a good not in trade yet is not weighed there. `METAL_KEYS` and all of `mining_rights.rs` stay as they are: the aether mine needs no right and has no quota.

- [ ] **Step 1: failing tests:** `the_first_aether_mine_goes_before_roads_and_harbours` ((2, 3) world, power finished, a vein, a rich state: at the new year only the mine is planned; next year the others again); `farmland_goes_before_it_only_in_need`; `nothing_else_starts_while_it_waits_for_money` (one coin short of the target and the cost: no other project of that year starts; the coin comes: it starts); `without_a_vein_or_a_site_the_rule_rests`; `a_kept_power_right_does_not_stop_the_state` (R12: its mine pays the royalty); `it_needs_no_gears`; `then_a_refinery_then_a_workshop_on_fuel` (stone on the shelf, then fuel: each founded or changed without help); `the_state_sells_its_stone_at_home_and_abroad`; `a_later_mine_follows_a_dear_stone`; `no_private_owner_digs_aether`; `a_hungrier_ore_village_does_not_hide_the_vein` **[Review 3]**; `the_other_projects_start_on_what_can_be_spent` (coins under the target: a road starts, the mine does not); as far as the race is joined: `the_kings_buildings_come_after_the_mine`, `a_site_that_waits_for_wood_keeps_its_turn` (given up in its 52nd idle week, the mine planned again at the new year).
- [ ] **Steps 2-4:** with all `metals_*` and `state_projects`. **Step 5:** commit "Eras: the state opens the first aether mine".

### Task 20: Those left behind close (X1 to X4)

**Files:** create `S/agents/eras/left_behind.rs`, `tests/left_behind.rs`; modify `S/agents/facilities.rs`, `S/agents/facilities/closing.rs`, `S/agents/income_tax.rs` (`close_after_losses` 468), `S/agents/{bank_npc,credit_system,contract_system,investment,subsidies}.rs`, `S/seasons/crops.rs` (`Closing` 101, `is_closing` 152), `S/stats/journal.rs` (`set_facility_title` 681), `S/agents/requests/post.rs` (326), `S/agents/facilities/{remote_sale,remote_sale/opening}.rs`, carriage hiring.

**Interfaces, produced:**

```rust
// native_table!: since 6 { due: i32 = -1 } since 6 { closed: i32 = -1 }       turns
pub enum Closing { NotDue, AfterHarvest, AtYearEnd, WhenFree } // seasons/crops.rs; the new one last, its place in ALL is saved
pub(crate) fn left_behind(world: &WorldState, r: Refs, shares: &MethodShares, f: usize) -> bool;   // X1
/// X3: the greatest loss of a place first, then the lower row. Writes `due` and the state; returns the rows it marked.
pub(crate) fn mark_due((world, events): (&mut WorldState, &mut EventBus), r: Refs, shares: &MethodShares, losses: &[(usize, i64)], turn: i32) -> Vec<usize>;
pub(crate) fn close_due(ctx: &mut SimContext);                 // weekly, in agents.eras: rows at WhenFree, and at AtYearEnd with a `due`
pub(crate) fn close_if_free(ctx: &mut SimContext, f: usize) -> bool;   // closing.rs: can_close, tax window, close_facility; close_harvested uses it too
pub(crate) fn is_leaving(world: &WorldState, f: usize) -> bool;   // closing.rs: any state but NotDue
```

- Marking: `close_after_losses` hands on the workshops it counted with this year's loss. When the last workshop has paid its tax, `mark_due` takes them: `loss_years >= left_loss_years`, private, not the player's, not leaving already, `last_era() > 1`, and `left_behind`. The second reason of X1 is `used` of Task 6 under `left_use_permille`.
- The same week **[Review 3]**: `agents.eras` has run before the tax, so `income_tax` itself closes, right after marking and before the books of the new year open, every marked one that `can_close`. The end of `close_after_losses` becomes a function of the `Taxer` for both. `MethodShares::of_week` is taken before the `Taxer` is made.
- X3 speaks of closings, not of marks **[Review 4]**: a place is open for a new mark only if, of its rows with a `due`, fewer than `era.closures_per_place` are still leaving or were closed within the last 52 weeks (`turn - closed < 52`). So one that waits for its loan holds the place, and the 52 weeks run from the day it closes. One that was seized or sold works on under its new owner: it has not closed and does not count.
- What the mark does to one that cannot close yet stands in today's `Closing`, which gets a fourth value, `WhenFree` **[Review 3]**:

| The due workshop | `Closing` | Until it closes |
|---|---|---|
| its type has a crop, standing or not | `AfterHarvest`, by `close_after_harvest` | sows and orders nothing, brings in what stands; in the week the crop is in, `close_harvested` closes it, or sets the next state if something still ties it |
| the same, crop in, still tied | `AtYearEnd` | sows nothing; `close_due` asks every week |
| its type has no crop | `WhenFree` | works on, takes nothing new; `close_due` asks every week |

- An empty field takes the same way **[Review 5]**: in the week after the mark `harvested()` lists it, since nothing stands, and `close_harvested` closes it or, if a loan ties it, sets `AtYearEnd`. It never stays at `AfterHarvest`.
- So "a due workshop works on" holds for those without a crop only (the lead's ruling, DEC-120). One thing differs from today's farm at `AtYearEnd`: it is asked every week and not at the year's end alone, because X2 says the first week it is free. A farm that is not due (`due` -1) keeps today's yearly question.
- `StandingCrops::is_closing` then means `AfterHarvest` or `AtYearEnd`: nothing is made. It stays in `production/job` 524, `demand_forecast` 319 and `close_after_losses`. `is_leaving` means any state but `NotDue`.
- Who clears the state **[Review 3]**: `hand_over` when the group changes, the seizure and `close_facility` do so today; `set_facility_title` adds the case in which only the kind of owner changes. So no closed file is touched, and the turn in `due` stays.
- `close_if_free` **[Review 3]** is one function for `close_harvested` and `close_due`: `can_close`; the tax window of the year (`close_annual_tax_window`) unless it is a quarterly taxpayer; `close_facility`. Without the second step the profit since the new year would go out untaxed.
- `close_due` looks only at rows that are leaving, and `can_close` already asks owner, claim, crop and loan before it scans contracts and lots. `close_facility` sets `closed = turn` for every way of closing.
- `is_leaving` instead of `is_closing` where something new would begin: `investment` 507, 566, 747, `requests/post` 326; and as a new question in `bank_npc::lend_to_npcs`, `credit_system` (`tops_up` 719), `contract_system` (`seller_in` 710, `buyer_at` 735, `richest_group` 759), remote sale (`eligible_output`, `opening`), carriage hiring, and `Busy` of Task 7. `existing_producer` (`subsidies` 442) also asks `level > 0`, now that rows close in play **[Review 3]**.
- `facility.close_loss_years` stays 999, `repurposable` and DEC-125 stay.

- [ ] **Step 1: failing tests** in `left_behind.rs`:

```rust
#[test] fn three_bad_years_alone_close_nobody()                   // newest method, plan full, 10 years of loss: open
#[test] fn an_older_way_than_half_of_its_trade_closes_it()        // third year of loss, 501 permille of its trade newer: closed at the new year; 500: open
#[test] fn a_farm_nobody_needs_closes()                           // `used` 299 permille: closed; 300: open
#[test] fn a_type_without_a_newer_way_is_not_behind()             // its trade is newer, the type has no method of that era
#[test] fn one_a_place_and_the_greatest_loss_first()              // three due at a village, all free to close: one now, one 52 weeks later, one 52 weeks after that
#[test] fn a_long_wait_counts_from_its_closing()                  // marked in week 0, held by a loan, closed in week 30: nobody marked in week 52, the next in week 104; still held in week 52: nobody either
#[test] fn it_does_not_turn_into_another_trade()                  // repurposable stays 0; its goods go to its owner, its cash to its shareholders
#[test] fn a_loan_makes_it_wait_and_it_takes_no_new_one()         // a bakery, due with 10 weeks of loan left: no new loan, contract, request, carriage or expansion; it works on; closed in the week the loan is paid
#[test] fn an_unpaid_loan_leads_to_the_auction()                  // four weeks over: seized as today; the buyer's workshop is not leaving, `due` stays; it has not closed, so another may be marked there at the next new year
#[test] fn a_new_kind_of_owner_clears_the_state_too()             // a workshop without group, bought: not leaving, `due` stays
#[test] fn it_closes_in_the_week_of_the_tax()                     // free at the new year: marked and closed that week, the tax of the year paid first
#[test] fn the_tax_takes_the_shares_of_the_week()                 // probe of Task 10: a new year with research, looks and marking: 1
#[test] fn what_it_earned_since_the_new_year_is_taxed()           // due with a loan, profit 100_000, free in week 20: closed that week, company tax on 100_000 paid, the rest to its holders
#[test] fn a_farm_brings_its_crop_in_first()
#[test] fn a_farm_with_crop_and_loan_sows_no_more()               // crop in: AtYearEnd, nothing sown; the loan gone in week 30: closed that week, not at the year's end
#[test] fn a_farm_between_two_crops_with_a_loan_does_not_sow()    // marked with an empty field in week 0: AtYearEnd in week 1, planned output 0 through the sowing season; the loan paid in week 30: closed that week
#[test] fn a_closed_workshop_is_no_producer_to_subsidise()
#[test] fn the_states_and_the_players_stay()                      // both count in the shares
#[test] fn at_era_one_alone_nobody_is_left_behind()
#[test] fn a_due_workshop_comes_back_from_a_save()
```

- [ ] **Steps 2-4:** `… left_behind`, all of `closing` and `income_tax`. **Step 5:** commit "Eras: those left behind close".

### Task 21: The plot is sold for its former owner (X2)

**Files:** modify `S/agents/{plots,land,asset_prices,investment,subsidies,state_projects,asset_markets}.rs`, `S/agents/state_projects/on_tiles.rs`, `S/agents/facilities/closing.rs`, `S/agents/research/houses.rs`, `S/world/works.rs`, `S/world/works/save.rs`, `S/commands/places.rs` (212), `S/agents/intermediation/hiring/{valuation,succession}.rs`, `S/agents/merchants/exits/estate.rs`; tests `tests/plots.rs`.

**Interfaces, produced:**

```rust
pub struct ClosedPlot { pub node: i32, pub since: i32, pub owner: Account, pub facility: i32 /* -1: a research house */ }
LandState.closed: Vec<ClosedPlot>                              // in the order of closing; "agents.land", version 2
impl LandState { pub fn offered(&self, n: usize) -> i32; }     // free(n) + closed plots there
pub(crate) enum Plot { Own { at: usize }, Former { at: usize, price: i64, fee: i64 }, Town { price: i64 } }   // plot_for picks in this order; cost() of Former: price + the exchange's fee
pub(crate) fn plot_closed(world: &mut WorldState, node: i32, owner: Account, facility: i32);
pub(crate) fn pass_on(world: &mut WorldState, from: Account, to: Account);              // decision 43
Work.facility: i32                                             // "world.works": the workshop that stands on it, -1 none
Sold::{Lot { cell: i32, sequence: u64 }, Plot { facility: i32 }}   // merchants/exits/estate.rs: what a Receipt is for; EstateBatch.plots: Vec<i32>
```

- `close_facility` ends with `plot_closed(.., heir_of(f), f)`; a research house that closes does the same with -1. The owner of a workshop without a group is `Account::Households` of the place, as `heir_of` says.
- `offered` instead of `free` in the gates (`investment` 638, 718; `subsidies` 438; `places` 212; `house_quote`) and as the scarcity in `fundamental`. `free` stays in the wealth of households (`asset_markets` 377-387).
- `world.works` takes version 3 for `Work.facility`, or 2 if the race has not been joined **[Review 3]**. A house's share row on a farm of its own (dispositions, Task 10) goes at closing and at auction as that plan has it; its plot goes by `heir_of` like every other.
- `take_plot`: `Own` pays nothing; `Former` pays the day's `land_price` to the owner; both take the entry off the list and leave `used`. `BuyPlot` moves it to `player_plots` and lowers `used`.
- Tile: `open_facility` writes `Work.facility`. While the plot of a farm is on the list, `free_land` counts its tile as free, but for farmland alone (`fits`); any other tile is free once its plot is taken **[Review 4]**. Whoever takes the plot, the work goes (`TileWorks`). A farmland project on it: decision 42; `opening_costs` then holds the plot, and `open_facility` leaves `land_level`, `plots` and `used` as they are, since the closed farm is in all three; otherwise a village would reach `state_land_max` by replacing its farms **[Review 3]**.
- A village at `state_land_max` **[Review 4]**: today `neediest_land` (389) skips it before a tile is looked at. From now on `free_land` lists at such a place the tiles of closed farms alone, so `some_type_fits` and the choice of the tile in `site_on_land` see no other; the question of the level in `neediest_land` stays for sets without tiles only. No level is added.
- `land_level` is how far the land of a village is developed (DEC-072: it raises what every primary workshop there makes), not a count of its farms **[Review 4]**. So it does not fall when a farm closes, nor when a workshop that is no farm takes the plot; at the cap that plot then carries no farm again.
- A farm that is planned on such a tile keeps the plot **[Review 4]**: until it opens or is given up, `plot_for` passes the plot over and `offered` leaves it out. Otherwise somebody else could take it meanwhile, and the farm would open on new land and add a level.

**A former owner that is gone (decision 43).** Today no group that can own a workshop ever ends: only carriers and trading companies do, and neither founds or buys one. So this is a rule for the day one does, taken from what already governs such an estate: *what it holds is sold for its creditors or passes on with its title.* A plot is property like its goods and goes the same way, by one call beside each place where the goods go:

| What became of the owner | Rule in force | The plot |
|---|---|---|
| a closed company that keeps an estate (`KIND_COMPANY_ESTATE`) | the group lives on and pays by rank (`pay_retained`, `partnership/closing.rs:153`) | stays in its name; the price falls into its cash and so to its creditors |
| a company whose title goes to its last member | `transfer_company_title` (`hiring/valuation.rs:110`) | `pass_on(Group(company), Merchant(row))` |
| that member is bankrupt | `inherit_goods` (`exits/estate.rs:589`) puts the goods into the open batch | `pass_on(Group(company), Group(estate.group))`, noted in `EstateBatch.plots` |
| a merchant goes bankrupt while it holds one | `open_batch` 485, `fill_batch` 554 | `pass_on(Merchant(row), Group(estate.group))`, noted in the batch |
| the estate itself | it does not end while it holds goods (`holds_goods` 316, `end_idle` 815) | a plot counts as goods there; its sale is a receipt of its batch (`note_receipt` 706, `Sold::Plot`) and pays the claims by rank |

`mark_closed` asserts in testing builds that no plot is left in the name of a closed group. If a plot came to somebody of another coin, the founder pays through `pay_across` (Task 17), whole, and the exchange's fee on top (`FeePayer::Payer`, as in every exact payment today and in R14): the former owner gets the day's price in full **[Review 3]**. If the exchange cannot this week, that plot is passed over for the week.

The money check before a choice counts that fee too **[Review 4]**: `plot_for` puts it into `Plot::Former`, and the investor (638, 718), the subsidy (358, 479), `opening_costs`, `house_quote` and `places` ask `Plot::cost()`, price and fee together. What the exchange can change this week it reads without moving anything (`ExchangeBudget::available_in_world`). The plot is paid before the building; if others have used the exchange up in between, nothing is paid and nothing founded that week.

- [ ] **Step 1: failing tests** in `plots.rs`:

```rust
#[test] fn the_next_founder_pays_the_former_owner()               // price of the day to its group, building to the households; `used` unchanged; land in all equal
#[test] fn the_former_owner_pays_the_building_only()
#[test] fn the_one_closed_longest_goes_first_and_before_a_free_plot()
#[test] fn a_full_town_can_be_built_on_again()                    // free 0, one closed: `offered` 1, investor, subsidy and research house may found; the price is that of one plot for sale
#[test] fn the_players_purchase_takes_it_too()                    // BuyPlot: former owner paid, player_plots + 1, used - 1
#[test] fn a_workshop_without_group_leaves_it_to_the_households()
#[test] fn a_closed_farms_tile_is_free_again()                    // the state's next farmland may stand there: it pays the plot; land_level, plots and used as before
#[test] fn a_village_at_the_cap_renews_a_farm_and_opens_none()    // land_level == state_land_max: a closed farm on the list: farmland on its tile, level as before; none closed, or its plot gone to a bakery: no project, level as before
#[test] fn no_mine_stands_on_the_tile_of_a_closed_farm()          // nor anything on that of a closed mine while its plot is on the list
#[test] fn a_planned_farm_keeps_its_plot()                        // from the plan to the opening `offered` is 0 and a founder gets no plot; given up: 1 again
#[test] fn a_closed_house_leaves_its_plot_the_same_way()
#[test] fn every_way_of_closing_leaves_it()                       // left behind, after its crop, a worked-out mine in the history before week 0
#[test] fn an_estate_of_a_company_sells_and_pays_its_debts()      // KIND_COMPANY_ESTATE: the price is in `pay_retained` by rank
#[test] fn a_plot_passes_to_the_heir_with_the_goods()             // transfer_company_title: Merchant(row) is paid at the sale
#[test] fn a_bankrupt_merchants_estate_waits_for_its_plot()       // inherit_goods: end_idle leaves the estate; sale: receipt to its batch, creditors paid, then it ends
#[test] fn between_two_coins_the_exchange_pays_the_former_owner() // the day's price in full to the owner, the exchange's fee from the founder; one coin short of price and fee: not chosen; the exchange cannot this week: the next plot
#[test] fn no_closed_company_owns_a_plot()                        // after mark_closed
#[test] fn plots_come_back_from_a_save()
```

- [ ] **Steps 2-4:** `… plots`, all of `land`, `exits` and `partnership`. **Step 5:** commit "Land: the plot of a closed workshop is sold for its former owner".

### Task 22: A closed row is used again (X5)

**Files:** create `S/agents/facilities/rows.rs`, `S/agents/facilities/rows_tests.rs`, `tests/rows_again.rs`; modify `D/config/eras.rs`, `S/agents/{investment,subsidies,state_projects}.rs` (1094, 402, 638, and `open_farm` of the dispositions plan), and the functions of each table below beside its struct, whose fields are private.

**Interfaces, produced:**

```rust
pub(crate) struct RowTable {
    pub name: &'static str,
    pub referred: fn(&WorldState, &mut [bool]),                // marks every row on which something open hangs; one pass over the table
    pub clear: fn(&mut WorldState, usize),                     // as for a row that never was; asserts for the first group
    #[cfg(any(test, feature = "testing"))] pub dump: fn(&WorldState, usize) -> String,   // all it holds of the row, the row number itself written as "f"
}
pub(crate) const ROW_TABLES: &[RowTable];
pub(crate) enum NoRow { Fields(fn(&WorldState)), Reason(&'static str) }   // names every field of the section and does nothing else; or why that is not needed
pub(crate) const NOT_BY_ROW: &[(&str, NoRow)];                 // all other save sections by key
pub(crate) fn reusable_row(world: &WorldState, turn: i32) -> Option<usize>;             // the longest closed that qualifies
/// Every founding in play goes through here: a row to use again, else a new one.
pub(crate) fn open_row(world: &mut WorldState, services: &Services, new: NewFacility, title: (i32, i32)) -> usize;
```

- `open_row` for a used row: `clear` of every table, then the columns by the same code as `FacilityTable::add`, then `set_facility_title` (so `TitleChange` and `OwnerChange` part old and new postings) and `restart_facility`. A new row goes the way of today. The start (`start/spawn.rs`, `facilities.rs` 185, 248, 287) keeps `add`.
- `reusable_row` **[Review 3]** first looks for closed rows whose rest is over and whose plot is sold. Only if there is one, each table of the first group is gone through once (`referred` marks every row it names), not once a row. The config refuses `era.row_rest_years` under 2.
- A receipt of the player names the row in its legs for good, but nothing looks receipts up by workshop: `views/receipt` takes one by its id and shows the player's own amounts alone. So nothing has to part the two lives, and the column `opened` that stood here is gone **[Review 4]**.
- A section with many maps could still hide one **[Review 3]**: `referred`, `clear` and `dump` take their section apart by the name of every field, without `..`, and every struct in it likewise down to the maps, as `ContractTable.intermediation` and what that holds **[Review 4]**. So a field added later does not compile until somebody has decided where it belongs. The sections in `NOT_BY_ROW` are taken apart in the same way (`NoRow::Fields`) or carry the reason why not (`NoRow::Reason`), such as "one number a nation" **[Review 4]**.
- The list below was made on 12-27 from the tables of the engine; the lead's review found nine places it had missed, now in it. So whoever builds this reads all tables again on the then-current tree; `every_save_section_is_listed` stops a section that was forgotten or came later.

**Something open hangs on the row: it waits (`referred`).** `clear` asserts that nothing is left, except where the table says that it removes a rest.

| # | Table | What it holds of a row |
|---|---|---|
| 1 | `NpcLoanTable` | the borrower |
| 2 | `AuctionTable` | the workshop for sale |
| 3 | `RequestBoard` | posts and escrow (`Poster::Facility`); `opted_in`, which `leave_board` empties at closing **[Review 3]** |
| 4 | `CargoTable` | holder `warehouse_holder(f)`, title `Account::Facility(f)` |
| 5 | `MarketStore` | owned lots, reservations and pledges, storage book, `foreign_sales` |
| 6 | `ContractTable` | contracts, bindings, claims and debts of `intermediation`; `carriage_progress.intake`; `facility_title` of shipments, `title_events`; custody claims; claims and client goods in estates |
| 7 | its `company_tax` ledger | open accruals, windows and evidence by `Account` |
| 8 | `ShareTable`, `ShortTable`, `ShareIncome` | shares, short sales, income due; the holdings of funds and of a noble house are rows of the first |
| 9 | `MiningRights` | a right that is valid (`is_valid`). A lapsed row holds nothing up: `drop_gone_mines` takes it away the week after the mine closes, `clear` removes a rest **[Review 3]** |
| 10 | `StandingCrops` | a crop that stands, a closing that waits |
| 11 | `LandState.closed`, `TileWorks` | the plot not yet sold, `Work.facility` |
| 12 | `BillRoom.secured` **[Review 3]** | `SecuredBill.borrower` as `Account::Facility`; `lender` is always a group, the save takes no other **[Review 4]** |
| 13 | `TermFunding`, `TermDeposits` **[Review 3]** | the borrower; it lives with the loan. `TermDeposits.holder` is an `Account` too: no workshop deposits today, but the save would take one, so it is asked **[Review 4]** |
| 14 | `BillTable.holder` **[Review 3]** | `bill_holder_facility(f)`, read in `stats/disclosure` 434. Nothing outside tests adds one today |
| 15 | `MoneyOrders.from` **[Review 3]** | `Account::Facility`; only the player sends one today |

**The row's own data: set as for a new one (`clear`).**

| # | Table | What it holds of a row |
|---|---|---|
| 16 | `FacilityTable` | every column, `method`, `method_turn`, `due`, `closed`, `loss_years`, `repurposable`, `warehouse_claim_until` and `negative_cash_weeks` among them |
| 17 | `StandingCrops.fields` | the state of the field |
| 18 | `InputStore.rows` | slots |
| 19 | `IncomeTaxState` | `facility_start`, `facility_dividends` |
| 20 | `ShareCapital` | `facility_shares`, `facility_reference`, `facility_change`, `bankruptcy_price`, `rights`; `records` too: they are the filings of five quarters, and after two years of rest none of the former workshop is inside that span **[Review 3]** |
| 21 | `MarketStore.commission_carry` | parts of a coin by `Account` |
| 22 | relocation `history` | by `Account` |
| 23 | `facility_basis.vintages` (`stats.facility_vintages`) | what was built when |

**The past: it stays with the old owner, the new life starts beside it.**

| # | Table | How the two are kept apart |
|---|---|---|
| 24 | `journal` and its archives (`facility_groups`), statements | by `TitleChange` and `OwnerChange`; `open_facility_book` opens a new book |
| 25 | `ShareHistory` | price and shares of the row begin again; the old years are dropped |
| 26 | `HistoryLog.applied` | a record of the time before week 0, never read for a living workshop: left alone, its test says so |
| 27 | carrying losses in `stats.history` (`CarryingLossKey.owner`) **[Review 3]** | the key names the group as well, so the figures stay with the former owner |
| 28 | `ReceiptBook` **[Review 3]** | found by its id alone, never by the row: left as it was, with this as its reason in `NOT_BY_ROW` **[Review 4]** |

Not on the list: `metal_year.preempted` (by nation), and what is built anew each week or load (`LinesKey`, `IdleWeek`, `InvestmentSystem`, the makers of the forecast, `AidWeek`, `EconomicsMemo`).

- [ ] **Step 1: failing tests**, the first in `rows_tests.rs`, the others in `rows_again.rs`:

```rust
row_table_tests!(ROW_TABLES);                                     // one test a line of the table above: fill the table for a row, close it, wait two years, found: dump equals that of the same workshop in an appended row
#[test] fn a_reference_keeps_the_row()                            // one case a table of the first group: with it None, without it Some(f); a lapsed mining right does not keep it
#[test] fn every_save_section_is_listed()                         // names of ROW_TABLES and NOT_BY_ROW == keys of the save, no more, no less; no reason is empty
#[test] fn the_row_closed_longest_after_two_years()               // week 103: None; 104: Some; plot unsold: None
#[test] fn old_payments_stay_with_the_old_owner()                 // statements of the former group for the year before: equal before and after
#[test] fn an_old_receipt_stays_as_it_was()                       // the player bought from the workshop in week 10, row used again in week 200: views::receipt by its id gives the same before and after
#[test] fn the_tables_are_asked_only_when_a_row_has_rested()      // probe: no closed row, or none two years old: 0 passes; 50 such rows: one pass a table
#[test] fn a_share_price_starts_anew()                            // history of the row: no year before the founding
#[test] fn the_table_does_not_grow()                              // 30 closings and foundings by hand, two years apart: count() as at the start
#[test] fn at_era_one_alone_no_row_is_used_again()
#[test] fn a_used_row_saves_and_goes_on_the_same()                // 26 weeks, 1 and 8 workers
```

- [ ] **Steps 2-4:** both files, the whole suite, package gate; "nothing changes". **Step 5:** commit "Workshops: a closed row is used again".

---

## Package G: Statistics and client

### Task 23: The curve, a new basket, research in the books (T1, T2, T4)

**Files:** create `S/views/research.rs`; modify `S/agents/eras.rs`, `S/views/{eras,statistics}.rs`, `S/stats/{prices,price_index,price_save,series}.rs`, `S/stats/macro_accounts/{real,close}.rs`, `S/stats/save/{series,rollback}.rs`; tests beside `price_index.rs` and `real.rs`, `tests/era_statistics.rs`.

**Interfaces, produced:**

```rust
pub struct EraYear { pub year: i32, pub nation: i32, pub method: u8, pub workshops_permille: i32, pub output_permille: i32 }
pub struct ResearchYear { pub year: i32, pub nation: i32, pub royalties_got: i64, pub royalties_paid: i64 }
TradeState { /* + */ pub curve: Vec<EraYear>, pub royalties: Vec<ResearchYear> }                      // kept for the whole game
pub struct BasketYear { pub year: i32, pub period: PricePeriod, pub link: BTreeMap<Scope, i64> }     // the old index of that year, base 10,000
PriceEvidence.baskets: Vec<BasketYear>                                                              // instead of second_year; year 2 is the first
pub struct ReferencePrices { pub year: i32, /* today's */ pub link: BTreeMap<Scope, (i64, i64)> }    // old over new real output of that year
StatsSeries.references: Vec<ReferencePrices>                                                        // instead of reference; year 2 is the first
pub struct ResearchView { pub techs: Vec<TechLine>, pub levels: Vec<LevelLine>, pub houses: Vec<HouseLine>, pub nations: Vec<NationQuality> }   // S/views/research.rs
pub struct TechLine { pub tech: TechId, pub open: bool, pub points: i64, pub of: i64, pub givers: Vec<(Giver, i64)>, pub right: Option<Right>, pub opens: Vec<i32>, pub worth_a_year: i64 }
```

- A new basket and new reference prices are taken at the close of the year that is `era.basket_years` after the first nation entered an era. A year up to the link year uses the older one, a later year the newest; index = own index * link / 10,000. A scope without an old value in the link year starts again at 10,000.
- `EraYear` and `ResearchYear` rows are added each new year, only when `last_era() > 1`; `ResearchYear` takes `RoyaltyBooks::of(year - 1)` of its nation (Task 14) **[Review 5]**.
- Where it is saved **[Review 5]**: both rows in `TradeState` (`agents.eras`, version 1, as everything there), one row a nation, a year and, for the curve, a method. Baskets and reference prices in the statistics section (`stats.history`), where `second_year` and `reference` are today; `STATS_VERSION` gets the next number, `valid_for` of `PriceEvidence` and `StatsSeries` checks the new lists (years rising, year 2 first), and `rollback.rs` fills them in its test. An older save gets no conversion: it is refused by its data hash, and a section of another version by today's message (`read_section`).
- `NationQuality`: average level by trade, weighted by decision 17 at base prices. `worth_a_year` and `opens` are for the player's group, from `prospects`.

- [ ] **Step 1: failing tests:** `the_curve_counts_workshops_and_output` (3 of 4 bakeries on method 2: 750); `a_new_basket_joins_without_a_step` (index of the link year equal from both sides); `a_new_good_counts_after_the_link` (soap falls by half: index moves after, not before); `real_output_joins_too`; `without_an_era_entered_year_two_stays` (index equal to today's formula); `royalties_got_equal_royalties_paid` (over all nations of one coin; across coins: got = paid less what the exchange took, at its rate); `the_view_shows_bar_givers_and_right`; `average_quality_is_weighted_by_output`.
- [ ] **Steps 2-4:** `… era_statistics`. **Step 5:** commit "Statistics: the curve of the eras, a new basket, research".

### Task 24: The client (C2 to C6) — Codex

**Files:** `Tools/v44/native/src/{business,session,trade}.rs`, `commands.csv`, `locale/data/name-data/ko.ts`, the screens that show a workshop, a new research screen, the start menu, the papers and the statistics; art: picture of the research house, icons of the tree (`Docs/assets/asset-worklist.md`, D-7).

- Workshop page: running method; for each other one gain a year, royalty, cost, and what is missing, from `MethodView` ("방아 톱니 26개가 필요합니다. 이곳에서 살 수 있는 것은 9개입니다."; kept: "이 방식은 다른 회사가 특허로 막고 있습니다. 4년 2개월 남았습니다."); the command `ChangeMethod` with the preview of Task 7.
- Research screen from `ResearchView`: the tree by eras, each node with bar, givers, holder and the year the right ends, what it opens and what it would bring; the own level by trade against the best; the houses with project and time. Commands: found, raise, start with one of four terms, stop, sell the right, buy a use abroad; each with cost and result before it is given.
- Words: "로열티" is for research only; the fee for a name of origin (guild plan) has another word.
- Lists take goods with `known`. Papers: a text for each of the four new kinds, at home and abroad. Statistics: the curve, royalties. Start menu: era of the start, 1 to `FREE_LAST`, only for a free game.
- `transmutation_works` gets its Korean name from `web/src/data/name-data/ko.ts:47`.

- [ ] **Step 1:** native tests: every new command goes through quote and queue; `commands.csv` lists it; every good and type up to era 4 has a Korean name. **Step 2:** screens. **Step 3:** screenshots of the workshop page (open, kept, missing gears), the research screen and the curve in the report. **Step 4:** commit "Client: eras and research".

---

## Package H: Balancing

### Task 25: Runs and levers

**Files:** `engine/fes-sim/examples/era_report.rs` (mode `era <data dir> <years> <start> <last> <seed>`: per year and nation the curve, nodes finished with holder and kept or sold, points by giver, royalties, what a right brought against what it cost, gears made, bought and wished for, consumer price index, supply of necessities, closed, bankrupt and founded workshops, rows of the table, aether stock, coins of the holders), `data/*/{eras,research,config,recipes}.csv`.

**Every run here is over years and needs the user's word first.** The table of section 10 of the spec says what is wanted.

| Order | Run | Decides |
|---|---|---|
| 1 | small, (1, 4), no research (`points_a_week` 0), 5 years, one seed | sound with shut goods |
| 2 | small, (1, 2), 40 years, seeds 1 to 3 | pace, prices, food, research (spec 10) |
| 3 | small, (3, 4) and (1, 4) by play | aether, era 4 (its cell costs twice the fuel), `transmutation_works` |
| 4 | large, a few weeks around a node finished by hand | time of a week with looks and research |

- Levers for prices that fall too fast, in this order: `era.changes_per_place`, `machine_units`, points of the nodes. For too few researchers: `pay_a_week`, points, `least_return_permille`, `state_share_permille`; last, how many projects an owner may run at once, as a new value in the data and only with the user's word (decision 31) **[Review 3]**. Not money.
- Questions to answer in the report: are there enough gears, at which price do they go into changes instead of daily use, and how many hand tools pile up (lever: the outputs of `toolsmith_e2`); is the trunk ever kept so that a nation stands still (if so: only the user decides whether trunk nodes may be sold but never kept, spec 13); do owners take all quality first; do coins lie still at the holders; what happens to the value of jewellery and plate kept as treasure; where do people of farm villages go; does the same nation finish everything first.

- [ ] **Step 1:** the mode, with a test that a 2-year run prints 2 rows a nation. **Step 2:** run 1 and 2 after the user's word; report in Korean. **Step 3:** one lever at a time, one commit each with before and after. **Step 4:** runs 3 and 4 likewise. **Step 5:** GDD (`Docs/GDD/03_Decisions.md`): DEC-137 superseded for free mode, DEC-128 amended by X2, DEC-055, DEC-120 and DEC-125 stand; the built rules with the decisions above go into the decision log.

## Where each rule is built

| Rule | Task | Rule | Task |
|---|---|---|---|
| L1, L2 / L3 / L4 | 1, 12 / 3 / 2 | N1 / N2 / N3 | 9 / 6 / 6, 9 |
| R1, R2 | 1 (data), 2 | P1-P6 | 11 |
| R3-R6, R9 | 13 | A1 / A2-A4 | 1, 12 / 19 |
| R7 / R8 | 16 / 15 (quality 18) | X1, X3, X4 | 20 |
| R10-R13 | 14 (gifts to closed nodes 13) | X2 | 20 (waiting), 21 (plot) |
| R14 | 17 | X5 | 22 |
| R15, R16 | 18 | S1, S3 / S2 / S4 / S5 | 4 / 11 / nothing to build / 14 (tax, payout, worth) |
| U1-U3 | 2, 8 | T1, T2, T4 / T3 | 23 / 2 |
| M1, M2, M6, M7, M9 | 10 (royalty 14, fee 17) | B1, B2 | 12 (R: 13) |
| M3, M4, M8 | 7 (M8 also 4) | C1 / C2 / C3 | 7 / 7, 24 / 2, 24 |
| M5 | 7, 9, 10 | C4 / C5 / C6 | 13, 14, 17, 18 / 23, 24 / 24 |

## Changes after the lead's review

The review: `.superpowers/sdd/2026-12-27-era-change/plan-review.md` on `rust-port`. Every point was looked up in the code first; all four blockers and all repairs hold.

| Point | Where | What was done |
|---|---|---|
| B1 | Task 19, decision 39 | the search for a place can be bound to one type |
| B2 | Tasks 2, 9, 14 | `may_use` takes the type; of a state enterprise only the mines get past a kept right |
| B3 | Task 20, decision 40 | the states written down; a due farm gets today's mark at once, a workshop without a crop the new `WhenFree` |
| B4 | Task 20 | `close_if_free` for both ways, with the tax window |
| R1, R2, R3 | Task 20, decisions 7, 40 | the tax closes what it marked; `due` stays, the state goes with the owner; no closed file |
| R4 | Task 4 | `investment.rs` |
| R5 | Task 17, decision 35 | `pay_across` without `Services` |
| R6, line 894 | Task 21 | `land_level` stays too; the founder pays the exchange |
| R7, R8, R9 | Tasks 13, 14, decision 36, S5 of the spec | givers dropped in both cases; `gift`; the royalty lowers the worth of the workshop that pays |
| R10, R11 | Task 19 | order with the race's buildings; `start_next` asks more of this project alone |
| R12 | Task 16 | the test for review focus 3 |
| R13 | Task 9, check of "nothing changes" | the journal excepted; when the vintage and `used` are written |
| R14 | Task 21, global constraints | the auction without a winner is out, the history before week 0 is in |
| R15 | Tasks 10, 17, 20, 22 | one `MethodShares` a week; one pass a table; cheap conditions first; `abroad` pruned |
| R16 | "Shared with the plans that wait" | the table, and the version of `world.works` |
| N1, N2, N3 | Tasks 3, 20, 9 | Linux for the memory; `level > 0`; M5 for state foundings |
| Nine tables, the check by field | Task 22 | rows 3, 9, 12 to 15, 20, 27, 28 |
| Decision 31 | decisions 27, 31, Tasks 15, 25 | taken out |

**Where this differs from the review:** (a) R15 would drop a use bought abroad when the buyer's nation finishes the node. By decision 37 it also serves workshops in a third nation, so it goes when every nation has finished it, or with the group. (b) The ruling on B3 lets a due farm wait as today's farm at `AtYearEnd`, which is asked once a year. X2 says the first week it is free, so a due one is asked every week.

## Changes after the lead's second look

The file: `.superpowers/sdd/2026-12-27-era-change/plan-review-2.md` on `rust-port`, on the plan at `d5a277f8`. The seven points were looked up in the code first; all hold.

| Point | Where | What was done |
|---|---|---|
| F1 | Task 21, decision 42 | a village at the cap renews a closed farm on its tile and nothing else; what `land_level` is |
| F2 | Task 20, decision 40 | X3 counts closings: a place waits for the one that is leaving, then 52 weeks |
| F3 | Tasks 10, 14, 20 | the count of `MethodShares` is tested with looks, then research, then tax |
| F4 | Tasks 4, 14, 17 | `native_table!` takes several added columns; `columns.rs` and `production/mod.rs` in the file lists |
| F5 | Task 22 | the check by field goes down to the maps and covers `NOT_BY_ROW`; the lender of a bill and the holder of a term deposit settled (rows 12, 13) |
| F6 | Task 22 | no reader by workshop exists: the test asks that the receipt stays as it was |
| F7 | Tasks 9, 21 | `Plot::cost()` with the exchange's fee stands in every money check |
| R14, last sentence | Task 17 | named, and whom it speaks of |
| Nodes without a right | Task 14 | named |

**Three things came along that the lead did not ask for:** (a) F1: a planned farm keeps its plot until it opens, and only farmland may stand on the tile of a closed farm; without this a level would be added after all, or a plot counted twice. (b) F2: a workshop that is seized and sold no longer holds its place, since it has not closed. That follows from the ruling and turns the earlier test round. (c) F6: the column `opened` had no other reader, so it is gone.

## Changes after the adversarial review

The reviewer read the plan at `a101835a` and blocked it on three points; two smaller ones came with them. The lead checked each in the plan and the code, and so did this session: all five hold.

| Point | Where | What was done |
|---|---|---|
| A1 | Task 14, decision 36, Task 23 | `RoyaltyBooks` holds two calendar years; the first entry of a year turns the page, the tax and `ResearchYear` read the year before |
| A2 | Task 17 | `Offer.cost` in the buyer's coin with the exchange's fee, in `total()`; no offer the exchange cannot carry whole, so no bond for it |
| A3 | Tasks 14, 17, decision 35 | `owed_to` names the nation with the holder; the seller's treasury gets royalty and fee |
| A4 | Tasks 15, 17, decision 29 | the price of a point from the two values in the data; what 0 points a week means |
| A5 | Task 23, table of what is saved | section, version and what becomes of an older save |

**Does not hold, but is now written down:** a due farm with an empty field and a loan would be stuck at `AfterHarvest`. `harvested()` lists every row at `AfterHarvest` on which nothing stands (`crops.rs` 162-166), and `close_harvested` runs in every week that is no new year (`income_tax` 157-160). Task 20 says so, and its test asks for the week of the closing.

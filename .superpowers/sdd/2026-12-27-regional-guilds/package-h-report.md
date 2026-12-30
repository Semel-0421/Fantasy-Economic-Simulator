# Report of package H: views, one world with the rules of both plans, texts (Tasks 14 and R17)

| Part | Commit |
|---|---|
| Views | `4ca69944` |
| Tests | `c0a94bed`, `5dcb2485` (a comment) |
| Web: two fields of a trip's quote | `b778522c` |
| Decisions, designs, data formats | `b6d06fe1` |

No rule had to be repaired, and no two rules clashed in these tests.

## Please look at these first

1. **A week on the full map is 10 to 15 percent slower than at `1072895f`,** so at or over your tenth. The board costs it; the steps are under "Time of a week".
2. **On the sample map names are hardly earned by export in a natural year:** its merchants carry no High goods over a border of regions. The tests set names themselves. The full map was not measured. It belongs on the balancing list.
3. **The web's schema of a trip's quote lacked `makers` and `insurer`**, two fields of earlier packages. I added them there and in the recorded event.
4. **Two texts of the log are yours:** the kinds of company (12-23) get one sentence, given at the end of the first log entry below.

## Built

**Views.** Whatever both lists name and was missing:

- `dispositions`: per place the ways of investing and ruling, toll step, relief step and the open work of the house; per group its type, the partner's step, record and guild; per nation what the state owes king and nobles. The player's own groups show no type.
- `guilds` (new): region, trade, type, members, orders open and filled, units open, names held, and whether a closed guild has lost its first right.
- `discontent`: `pace_permille`, the pace of freeing, only where people are bound.

What was there already: the board, the figure with its three causes and the part collected, the named goods of a market with stock and premium.

**Tests.** Eight, on the sample map and on a small tile map; the world starts in the midst of the rules (names, steps, saved sums, an extractor king with an empty treasury), since a year alone would seldom reach some of them.

| Test | What it holds |
|---|---|
| `a_year_with_all_rules_conserves_every_coin` | 53 weeks, with the first of the second year, both maps |
| `one_and_eight_workers_give_the_same_world` | the same save after 26 weeks |
| `save_load_and_go_on_gives_the_same_week` | the same after a load in weeks 6, 13 and 51, the last over the turn of the year |
| `swapping_the_kings_type_moves_no_money_rule` | the figures of the money rules are the same for a giving and a lending king, at once and after 27 weeks in which only the money rules run |
| `every_type_is_shown_and_no_hidden_one` | every place, group and nation has its line; the player's groups have no type |
| `every_entry_pays_more_than_every_price_around_it` | each week: the reward is over the best price around, for every open entry that nobody has taken a part of. The size of the premium is held by the tests of R3 |
| `every_account_holds_reward_times_units` | each week, on the worlds in the midst of the rules too |
| `the_views_show_all_that_v3_lists_and_no_hidden_type` | the list of V3 against the state |

None takes over a minute (0.2 to 6.7 s each), so none got fewer weeks.

**Does each test see its fault?** I put four in, one at a time, and took them out again: relief steps lost at a load, half of a king's gift, a start premium of 0, and one coin kept at a delivery. The test of each rule failed, the others passed. The coin count, the workers test and the two view tests have not been seen failing. A fifth fault, in goods that flow between places without detail, was *not* seen by the account test: such flows do not occur in these two worlds.

**What acts in the year** (counted once): loans of the crown, makers' parts, toll parts and distributions of partners on both maps. A house begins a work on the sample map only; on the small one it saves for it all year.

## Older tests changed

| Test | Why |
|---|---|
| `discontent.rs` | builds the view by hand: new field |
| `dispositions_types.rs` | two comparisons of a whole line now read the type only |
| `guild_types.rs`, `state_loans.rs`, `tax_collection.rs`, `protected_names.rs` | helpers made public or taken out of a function, used by the new tests; no assertion changed |

## Time of a week

One week, the first after the start of the full map (seed 1, one worker), the same save again and again, each tree with its own data; both in turn, 48 times each. The machine is uneven, so I compare the best of 48. As a second reading, the best of each of the six runs, averaged: 761 before, 834 after (10 percent).

| Milliseconds, best of 48 | Before (`1072895f`) | After (engine code of `4ca69944`, unchanged since) | Difference |
|---|---|---|---|
| **the week** | **683** | **788** | **+105 (15 percent)** |
| merchants, `agents.merchants` | 249 | 294 | +46 |
| of it the trips, `merchants/execute` | 145 | 186 | +41 |
| orders, `agents.requests` | 18 | 62 | +44 |
| of it the orders of places, `post_towns` | 7 | 31 | +24 |
| of it the orders of workshops, `post_requests` | 7 | 19 | +12 |
| of it raising rewards and closing entries | 3 | 11 | +8 |
| makers answer, `agents.makers` | - | 8 | +8 |
| prices, `economy.pricing` | 125 | 132 | +8 |
| production | 58 | 65 | +7 |
| houses buy, `agents.household_spending` | 0 | 4 | +4 |
| rulers, `finish:local_rule` | - | 3 | +3 |
| labour, `agents.labor` | 28 | 13 | -16 |

The medians (974 and 986) hardly differ, but they swing by a third from run to run and say little.

- **The step that costs it is the board:** posting for every good that households buy, a look at the markets around for each entry, and, as I read the rows, merchants who weigh more orders. In a first week the board starts empty and fills at once; how a later week compares I did not measure.
- **Era package C has no share that shows.** I measured the commits around its join in the same way, 40 times each: 732 before (`a2ee1a6d`), 715 after (`3f3c9203`), and no step moved by more than the noise. These two were run later than the table, so 732 and 683 are not to be compared finely.
- Why labour got cheaper I did not look into.

## Checks

- `view`, `web_fixtures`, `serde`, `discontent`, `dispositions_*`, `regional_world`, `guild_types`, `lord_*`, `js_safe`, `state_loans`, `tax_collection`, `protected_names`: 347 run, 347 passed.
- After the last changes in the tests, `dispositions_world`, `regional_world`, `protected_names`: 24 run, 24 passed.
- `cargo fmt --check` clean; `cargo clippy --all-targets --all-features -- -D warnings` clean (a comment changed after it).
- `web/`: `npm ci`, `lint`, `typecheck` clean; `npm test` 37 files, 377 of 377 passed, with the two new fields.

**Not run:** the whole suite, the sweeps, the client, anything longer than one week on the full map.

**Older tests that may turn red in the full run:** those that compare a whole view of `dispositions`, `guilds` or `discontent`; I found none left.

## For the client's builder

- No field of `dispositions`, `guilds`, `discontent`, `names` or of the board's guild and members' weeks has a screen, but for what `views::settlement` shows in the client.
- `contract.md` 3.7 names neither `discontent` nor `names`; both are in the view of a settlement.
- `TripQuote` has `makers` and `insurer` (none means the people of the place left, or no insurance).
- The type of the player's own groups never comes: the field is empty, not 255.
- The system documents (`Docs/GDD/systems`) are not in the two lists of texts and are unchanged.

## For the decision log

### Participant dispositions (P-a to P-r, DEC-158)

- **[Decision 12-30] The planner's decisions P-a to P-r stand as the plan has them, but for those named here.** (a, b, e) A house and a crown purse hold bonds and shares under ids of their own; a loan of the king is `CrownLoan`; what is income of a house is a fixed list. (c, d, p) A territory's toll is counted by place, the player's too, and the noble's part goes in one weekly transfer. (f, q, r) A house buys luxuries, then semi-luxuries, then necessities, with an equal part of its budget for each good; it is short below what must last until the next tax; its first keep comes from the tax shares. (g, h) It paves the first road to a town, an extractor only if eight years pay for it. (i) A bank's policy column holds its type's policy. (j, k, l) A trip passes its insurer on, a firm has its founder's character, its record raises its least freight. (m) Investments buy no treasure. (n, o) A house's year closes after the first week.
- **Differs from the plan:**
  - Investing: the flow is weighed against direct shares and the funds together. What a bond costs another holder is `BondSale`. The week's flow is saved.
  - Houses: needs are 0 in the first week of a year, before the tax. All nobles of a nation whose week it is share a gap of the treasury, so that their order does not count.
  - Wholesaler: `Dividend`, not `ProfitShare`. One that bought nothing pays nothing. The stock target limits only what it bids to households. A margin is halved at most twice (`wholesale.margin_max_steps`, not in the plan).
  - Tolls: the noble's part is paid before the state reads its treasury. Territories without people or road stand still. Trails count as no road.
  - Relief: it holds for the tax of the coming year; last year's supply is stored for it. A king's house rules only at its own city.
  - Works: only tiles with a road are paved. Shares of a farm are not traded, not regrouped, and written off if the player buys it. No town has fields in the data, so a house in a town founds no farm. The company tax deducts the luxury tax a shop withholds.
  - Lobbying: at the first review every calculating owner pays, since nobody has influence yet. The player's is `LobbyFee` and lowers no company tax.
  - Insurance: a cartel follows only an undercutter. A guild that keeps another coin is paid through the exchange. What a guild cannot pay is a debt.
  - Firms: the firm with the lowest least freight comes down, a load under contract is never dropped. A fault is lateness by its own weeks, a replacement not caused by a raid, or missing units.
- **[Placeholders] For the balancing:** all keys `invest.*`, `house.*`, `rule.*`, `lord.*`, `king.*`, `crown.*`, `wholesale.*`, `bank.*` of the types, `guild.undercut/cartel/premium_*`, `policy.free_ride_permille`, `partner.markup_*`; values in `02_Data_Formats.md`. Firm types at the start are thirds, a constant in the code.
- **For the entry on kinds of company (12-23):** "The first limited partnership is the farm of a noble house (DEC-158, G6), earlier than planned; the rest of that kind stays with the manor and patronage design."

### Regional guilds (Q-a to Q-t, DEC-159)

- **[Decision 12-30] The planner's decisions Q-a to Q-t stand as the plan has them, but for those named here.** (a, b, d) Craft and merchant guild are one kind of group, told apart by the category; the opening coins are split by region; a hall is known by its city. (c) Old saves stay refused. (e to h, j) Goods on order are matched by the base good; the least reward goes before the ceiling; two payers of an order are paid back in proportion; the last of four orders is for a necessity; an order lifts the plan by what is open. (i, k, l) Output of the week goes to orders first; a load of a member that arrives fills an open order first. (m, n, o) Discontent is read in the last week of a quarter; "work" in a village is the pay of the best town. (p, q) Coins stay at a branch before a laden trip. (r, s, t) A seal names good and maker; an ingredient is regional when bought from a maker of the region; the charter fee is 0.
- **Differs from the plan:**
  - Guilds: discounts, licences and halls count in the whole region. State enterprises give a guild no voice. A due does not lower the company tax. Deposits and bonds do not count as held.
  - Board: merchants and flows take an order one week later than it is seen. The player takes nothing across the sea. The households' order counts as their year's spending. An order for an aid ends when its least reward passes what the aid is worth. Makers answer in a step of their own, `agents.makers`, before the building sites, not first in the request step.
  - Makers: a member fills an order straight from its week's output only at the market of the wanting place itself. A place without a market gets nothing from output; carriers still serve it.
  - Taxes: luxury tax is due on orders, taken from the households' part. The company tax fixes the collected part once a quarter. Severance and share income are collected whole. Forecasts use the full rate.
  - Closed guilds: members have three full weeks, others come from the fourth. The order of a maker of a necessity is open for inputs and aids.
  - Discontent: the first week of a year belongs to no quarter. The pace also holds for those who run away after the law. The extractors' vote reads this week's tax of the king's house with it.
  - Bank: the vault serves every laden trip inside the nation that starts at a branch. A money order needs a post office at both ends. A due draws on what lies at the bank. Nobody moves to another nation with coins there.
  - Swing: a market's change is divided by the weeks of its price step; the nation is that of the destination; the chance is rounded.
  - Names: the maker's part is paid from coins at hand and never owed. The premium is part of the price. A wish of under one unit a week is none. No merchant plans with premium or maker's part.
- **[Placeholders] For the balancing:** all keys `guild.merchant_start/dues/open/closed/first_right_*`, `name.*`, `discontent.*`, `migration.pace_*`, `board.sea_weeks`, `order.*`, `merchants.hedge_swing_factor`, `merchants.hedge_chance_max_permille`; values in `02_Data_Formats.md`.

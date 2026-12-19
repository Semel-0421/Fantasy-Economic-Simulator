# Package B2, mine-and-mint half (Plan 4m Tasks 0, 1 and 3)

- Branch `claude/gifted-meninsky-5a9f3c`, base `0165c322` (lane B with M1 merged).
- Commits: `40389ada` Task 0, `f6a8dd77` Task 1, `405c091f` Task 3, then the fixes of the lead's review
  (last section).
- The worktree first stood on `3278c87d`; before any work it was moved to the base with
  `git reset --keep 0165c322`. Nothing was pushed or merged and no PR was opened.
- Task 3A (lots of nobles and nations) is built on `claude/plan4b-b2-lots` and is not in this tree.

## Seam differences

`baseline.md` has the full list. The ones that shaped the code:

- The mines' recipes are `recipes.csv` 964-979, one aid line and one output, no input: the batch of the
  week is known before anything is used up.
- A function given the world alone cannot read the node table or the config, so several signatures of the
  plan take `(world, services)`.
- `note_external_inventory` gives a cost to the goods row that follows it: the cost of a sale to the crown
  is noted before its goods row.
- The base has two more `Output` fields than the plan names (`kept`, `seed_line`).

## What changed

Task 1
- `economy/mining_rights.rs`: the `MiningRights` component (`economy.mining_rights` v1), set up in
  `agents/module.rs`; `MiningRightsSystem` (Production, EARLY, weekly). `commands/mining.rs`:
  `BuyMiningRight`. Events `MiningRightGranted` and `MiningRightLapsed`. `TransferKind::MiningRight`.
- The production job cuts a mine's finished outputs to the week's allowance, lowest grade first; a mine
  without a right or allowance stands idle.

Task 3
- `economy/metal_purchases.rs`: the week's budgets, the booking of what the crown took, and
  `MintBidSystem` (`economy.mint_bids`, Finance DEFAULT+2: after the yearly mint and before the state's
  spending at LATE+5). `TransferKind::MetalPurchase`.
- The production job plans a mine's batch once, before the room check, and works from that plan: the cap,
  the seed, the pre-emption, the player's storage. The crown pays inside the job, facility by facility in
  index order on one thread. Only what is sent to a market needs room.
- `Coinage` section version 2: `carry`, `bought`, `melted`, `cost`, `spent_on_metal`, `mint_gain`.
  `add_bullion` became `add_fine`, `received` became `bought` and `melted`. `strike` takes the metal's
  average cost and books the gain. No save migration.
- The defence purchase leaves solith, argen, solith_jewellery and argen_plate alone.
- `examples/metals_report.rs`: columns for the quotas, the metal bought by grade, its price and the gain.

## Choices where the plan leaves room

- Rights are granted before the quotas are set: start rights end at turn 260, which is a new year.
- A start right costs nothing. A fee is on the full year's share at the year's opening par ratio. A
  renewal is open in the last 52 weeks and adds its years to the old end. A right granted during a year
  gets a part-year share and raises the nation's quota.
- A nation whose last year opened without capacity takes its capacity as its first quota.
- The player must stand at the mine to buy its right. The fee is not deducted from any tax; the spec is
  silent on it.
- `PreemptBudget` holds `floor`, not the plan's `spendable` (review, 1). `preempt_budget(world, services)` in place of `(world, config)`: `state_excess` needs the node tables.
  `book_preempted` also takes the map of metal goods.
- `spent_on_metal` and `mint_gain` are zeroed as production opens in the first week of a year. Pre-emption
  runs before the mint, so zeroing in the mint would lose that week's purchases.
- The week's suspension flag is `Coinage.suspended`, not saved, read once before production.
- The grade factors stay `grade_price_multiplier`; `metal_goods` rounds each back to its whole permille.
  No second config field.
- `cash_sale_as`, `settle_metal_purchase` and `distribute_proceeds_as` give the existing sale path a
  payment kind. The earlier functions call them with `Purchase`.
- Company sales in the disclosure count `MetalPurchase` as sales.
- `price <= 0` gives 0 units in `preempt_units`.

## Shared files, lines changed

- `agents/module.rs`: one line, `set_up_rights`.
- `commands/mod.rs`: `pub mod mining;`. `commands/player_command.rs`: the import, the variant, its build arm
  and its line in the preview match.
- `event_record.rs`: two event lines. `lib.rs`: `economy.mining_rights` in the turn-0 keys.
- `stats/journal.rs`: two `TransferKind` variants, `distribute_proceeds_as`. `stats/mod.rs`: its re-export.
  `stats/save.rs`: wire codes 45 and 46. `stats/cash_tables.rs`: two rows. `stats/disclosure.rs`: `sales`.
- `economy/mod.rs`: two modules, their re-exports and two systems.
- `economy/settlement.rs`, `economy/settlement/charges.rs`: the payment kind (above).
- Config `defaults.rs`, `fields.rs`, `prices_and_currency.rs`: eight fields with the plan's values. No row in
  either `config.csv` (B1's precedent).
- `agents/production/job.rs`: `run_facility` from the room check on, `make_goods`, the struct's fields. The
  input purchase (`eligible_owner`, its payment, the noble purses) is untouched.
- `fes-golden/src/steps.rs`: two system ids. `.config/nextest.toml`: one test renamed.
- `web/src/sim/types.ts`: one command, two events. `tests/web_fixtures.rs`, `tests/main.rs`,
  `tests/input_reach.rs`: their lines for these.
- Not touched: `agents/seeding.rs`, `agents/mod.rs`, `views.rs`, both `config.csv`,
  `tests/serde_roundtrip.rs`, `tests/common/mod.rs`.

## Waits for the join with Task 3A

- `quote_open_where` in `MintBidSystem` (`buy` in `metal_purchases.rs`), which lets a mint buy a noble's lot.
  It uses `quote_owned_where` today.
- `mint_does_not_buy_its_own_lots`: a nation cannot own a lot before 3A (`owner_key` refuses it).
- `offer_bullion_lots`, `withdraw_bullion_lots` and the counters `offered`, `sold` and `sale_proceeds`. The
  `Coinage` section needs its next version then.
- `melted` has no source yet. `purchases_suspended` is false until Plan 4c.

## Tests

- New: `tests/metals_rights.rs` (20), `tests/metals_purchases.rs` (23), Task 1's and Task 3's pure tests in
  `tests/metals_math.rs`.
- The world tests of Task 3 were written before its code was put into the tree, but were first run with the
  code in place. To show that they bite, pre-emption and the bids were then switched off: 16 of the 23
  failed. The other 7 check that nothing is bought, the cost arithmetic, or the defence purchase. With the
  rules of Task 1 switched off, 11 of its 20 failed.
- Plan tests held by another test:
  - `released_metal_reaches_the_market`: the 10 units left in
    `metals_purchases::crown_takes_metal_at_the_pre_emption_price`.
  - `payments_match_the_journal` and `metal_purchases_conserve_coins_and_are_saved`:
    `coinage_policy::ten_years_bring_no_minting_policy_and_account_for_every_metal_unit`, with purchases each
    year, the journal's sum per nation and year, coins each turn, and a save and load at the end.
  - `metal_identity_holds_with_purchases` and `supply_stays_on_or_under_the_path_with_mines`: assertions of
    `thirty_years` in the long file (`money_long::money_long_seed_1` to `_3`), which was not run.
  - `mint_does_not_buy_its_own_lots`: nowhere yet, it waits for Task 3A.
- 4b tests rewritten: `every_nation_starts_with_its_bullion_target`, `added_bullion_is_minted_at_the_next_mint`,
  the component tests of `coinage_mint.rs` that set bullion, `spoiled_amounts_are_refused_at_load`,
  `assert_metal_identity`. `ten_years_bring_no_minting_policy_and_no_dug_metal` is now
  `ten_years_bring_no_minting_policy_and_account_for_every_metal_unit`.
  `added_bullion_is_minted_at_the_next_mint` and `exhausted_metal_mints_nothing_and_does_not_panic` run with
  a wallet floor no wallet reaches, so that the first year's mines do not fill the bullion they empty.
- `step_without_state_changing_systems_only_advances_the_clock` also removes `economy.mining_rights`, which
  takes a price sample each week.

## Changed byte-pinned expectations

- `fixtures/build/systems.json`; `start.save` and `turn0.json` of Default_Seed1_ThirtyYears, Default_Seed2,
  Default_Seed3 and NoBills: in both commits (a new section, then `Coinage` v2).
- `web/tests/fixtures/commands.json` (+5 lines) and `events.json` (+16 lines), Task 1.

## A normal run before and after

One seed on `data/free`. The three-seed, 30-year baseline was not run. The base's year 0 is in `baseline.md`.

Year 0 hardly changes: bullion starts at its target, so the crown takes one unit. Solith dug was 2104 mid and
744 high on the base, 2106 and 737 after Task 1, 2075 and 730 after Task 3; argen 1639 and 557, then 1625 and
560, then 1595 and 542. The quotas (5200) do not bind.

Five years show the change. "Purchases off" is the Task 3 tree with `mint.wallet_floor_permille` out of reach
in a scratch copy of the data.

- Purchases off: both nations have no bullion after the mint of year 2 and the coin supply stands still from then on.
- Purchases on: each nation buys 500 to 1000 units a year and mints every year.

### Purchases on

#### seed 1, continent 0 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4362419 | 4362419 | 1000 | 114 | 112 | 0/2075/730/0 | 0/0/0/0 | 884 | 0 | 48 | 101 |
| 1 | 4493259 | 4493291 | 1000 | 113 | 101 | 0/405/115/0 | 0/0/0/0 | 104 | 0 | 0 | 0 |
| 2 | 4628019 | 4628089 | 1000 | 107 | 91 | 0/370/150/0 | 0/0/0/0 | 59 | 0 | 0 | 0 |
| 3 | 4759399 | 4766931 | 1029 | 106 | 90 | 0/400/120/0 | 0/0/0/0 | 1 | 0 | 0 | 0 |
| 4 | 4820999 | 4909938 | 1060 | 107 | 91 | 0/415/105/0 | 0/0/0/0 | 0 | 0 | 0 | 0 |

#### seed 1, continent 1 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4416023 | 4416023 | 1000 | 168 | 99 | 0/0/0/0 | 0/1595/542/0 | 0 | 368 | 42 | 129 |
| 1 | 4548463 | 4548503 | 1000 | 148 | 96 | 0/0/0/0 | 0/415/105/0 | 0 | 157 | 0 | 0 |
| 2 | 4663643 | 4684958 | 1000 | 118 | 84 | 0/0/0/0 | 0/415/105/0 | 0 | 124 | 0 | 0 |
| 3 | 4711643 | 4825506 | 1029 | 114 | 84 | 0/0/0/0 | 0/390/130/0 | 0 | 59 | 0 | 0 |
| 4 | 4765883 | 4970271 | 1056 | 112 | 84 | 0/0/0/0 | 0/420/100/0 | 0 | 52 | 0 | 0 |

#### seed 1, nations at the year's end
| year | nation | bullion value | wallet | solith quota | argen quota | solith bought (low/mid/high/best) | argen bought | spent on metal | mint gain |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 0 | 196280 | 443679 | 5200 | 0 | 0/1/0/0 | 0/0/0/0 | 80 | 0 |
| 0 | 1 | 198660 | 406881 | 0 | 5200 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 1 | 0 | 202140 | 657399 | 4680 | 0 | 0/521/470/0 | 0/0/0/0 | 45850 | 14 |
| 1 | 1 | 113740 | 631793 | 0 | 5200 | 0/0/0/0 | 0/405/105/0 | 37995 | 0 |
| 2 | 0 | 130380 | 766172 | 5148 | 0 | 0/360/150/0 | 0/0/0/0 | 50400 | 60571 |
| 2 | 1 | 46880 | 801316 | 0 | 5200 | 0/0/0/0 | 0/415/105/0 | 38635 | 9815 |
| 3 | 0 | 60600 | 877064 | 5200 | 0 | 0/400/120/0 | 0/0/0/0 | 49280 | 43085 |
| 3 | 1 | 53120 | 848109 | 0 | 5200 | 0/0/0/0 | 0/390/160/0 | 43930 | 9620 |
| 4 | 0 | 59400 | 894878 | 5200 | 0 | 0/415/105/0 | 0/0/0/0 | 48320 | 12320 |
| 4 | 1 | 46880 | 899783 | 0 | 5200 | 0/0/0/0 | 0/420/100/0 | 38380 | 10310 |

### Purchases off

#### seed 1, continent 0 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4362419 | 4362419 | 1000 | 114 | 112 | 0/2075/730/0 | 0/0/0/0 | 884 | 0 | 48 | 101 |
| 1 | 4493259 | 4493291 | 1000 | 105 | 101 | 0/405/115/0 | 0/0/0/0 | 640 | 0 | 0 | 0 |
| 2 | 4558599 | 4628089 | 1000 | 107 | 91 | 0/370/150/0 | 0/0/0/0 | 272 | 0 | 0 | 0 |
| 3 | 4558599 | 4766931 | 1029 | 104 | 90 | 0/400/120/0 | 0/0/0/0 | 158 | 0 | 0 | 0 |
| 4 | 4558599 | 4909938 | 1044 | 102 | 88 | 0/415/105/0 | 0/0/0/0 | 105 | 0 | 0 | 0 |

#### seed 1, continent 1 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4416023 | 4416023 | 1000 | 168 | 99 | 0/0/0/0 | 0/1595/542/0 | 0 | 368 | 42 | 129 |
| 1 | 4548463 | 4548503 | 1000 | 148 | 96 | 0/0/0/0 | 0/415/105/0 | 0 | 157 | 0 | 0 |
| 2 | 4614683 | 4684958 | 1000 | 117 | 86 | 0/0/0/0 | 0/415/105/0 | 0 | 118 | 0 | 0 |
| 3 | 4614683 | 4825506 | 1029 | 112 | 85 | 0/0/0/0 | 0/390/130/0 | 0 | 56 | 0 | 0 |
| 4 | 4614683 | 4970271 | 1044 | 109 | 83 | 0/0/0/0 | 0/420/100/0 | 0 | 52 | 0 | 0 |

#### seed 1, nations at the year's end
| year | nation | bullion value | wallet | solith quota | argen quota | solith bought (low/mid/high/best) | argen bought | spent on metal | mint gain |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 0 | 196180 | 443751 | 5200 | 0 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 0 | 1 | 198660 | 406881 | 0 | 5200 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 1 | 0 | 65340 | 698054 | 4680 | 0 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 1 | 1 | 66220 | 664994 | 0 | 5200 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 2 | 0 | 0 | 780686 | 4212 | 0 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 2 | 1 | 0 | 802321 | 0 | 5200 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 3 | 0 | 0 | 801061 | 4633 | 0 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 3 | 1 | 0 | 838353 | 0 | 5200 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 4 | 0 | 0 | 816435 | 5096 | 0 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |
| 4 | 1 | 0 | 843805 | 0 | 5200 | 0/0/0/0 | 0/0/0/0 | 0 | 0 |

## For the lead: the mines dig too little for the path

From year 1 on the two mines of a metal dig 520 units a year against a quota of about 5200, with purchases on
or off. A mine's output follows the market's demand forecast (`cell_plan`, code from before this package), and
the crown's need is not part of that demand. The metal dug in a year is worth about 48,000 (argen) to
60,000 (solith) coins at par, less than half of the path's yearly step of about 140,000. The coin supply falls behind the path from year 2
in the argen nation and from year 3 in the solith nation, and after five years it is 1.8% and 4.1% short.
In the solith nation the crown then takes all that is dug, and households buy almost none from year 3.

No test of this package asks for more, and no rule of the plan was changed. Whether a nation's shortfall
should raise its mines' planned output is a rule the plan does not state. Recommendation: decide it before
the 30-year run of the join, since that run will show the same shortfall.

## Gate

- Task 0: fmt and Clippy clean; 996 tests run, 981 passed, 15 known failures.
- Task 1: fmt and Clippy clean; 1026 run, 1010 passed, 16 failed: the 15 known ones and `build`'s
  `step_without_state_changing_systems_only_advances_the_clock`. That test, and two functions Clippy found too
  long, were then fixed; 91 tests of the changed modules and the 23 of the job passed. The whole gate was not
  repeated for that commit.
- Task 3: fmt and Clippy clean; 1064 run, 1048 passed, 16 failed: the 15 known ones and the ten-year
  `coinage_policy` test. Its sum read the journal after the quarter's close had cleared it; it now reads the
  closed quarter. After that change (tests and the example only) fmt and Clippy were clean again and all 26
  tests of `metals_purchases` and `coinage_policy` passed.
- The 15 known failures are the four config, three database and eight replay tests expected until M2. The
  other two of the expected 17 (`recorded_step_files_equal_the_committed_ones` and
  `all_systems_match_on_every_sampled_turn`) are outside the gate's filter and were not run.

## Not run

The full suite, the long tests, the bench, the web client's own tests, the full-scale report after Tasks 1
and 3, and the three-seed, 30-year baseline.

## Review fixes

Each fix had a failing test first, except the two tests that were only made stricter.

1. Wallet under its floor: fixed. The budget keeps each nation's floor, and a taking may spend the wallet of
   that moment above it. The mint's bid reads the wallet when it bids, so it needed no change.
   `metals_purchases::subsidies_paid_first_do_not_push_the_crown_below_its_floor`.
2. Cap on finished output only: fixed. `planned_output` stops at the output that makes the week's allowance with
   the aid, so inputs, aid, their cost and the bids follow it. `cap_metal` stays the exact cut.
   `job::tests::a_capped_mine_uses_the_inputs_of_what_it_digs`. Choices: the cap holds for the player's mines
   too; a capped mine that gets no aid digs the unaided share of its allowance (700 permille), as any planned
   output does.
3. Two sales figures: fixed. `closing_sales` counts `MetalPurchase`. The statement history uses the figure only
   as the last week's revenue in the flag `quarter_end_spike`, which compares it with the quarter's `sales`; a
   sale to the crown in the last week could not raise the flag before.
   `disclosure::tests::sale_to_the_crown_counts_in_the_closing_weeks_sales`. The other `Purchase`-only paths
   of `aggregate.rs` and `reconciliation.rs` are about payments between currencies; metal is paid in one.

Small ones:

- Short payment: fixed. The units stay with the mine and nothing is paid.
  `job::tests::metal_the_crown_cannot_pay_for_stays_with_the_mine`.
- `pre_emption_is_paid_before_ordinary_state_spending`: now replays the wallet. It stands exactly at its floor
  after the purchase, and everything else the state spends that week comes after it.
  `defence_purchase_never_buys_metal_or_pieces`: now 52 weeks.
- `capital_cell`: fixed. A cell outside the markets is refused at load.
  `metals_rights::saved_capital_cell_outside_the_markets_is_refused`.
- The eight config values: fixed. The six shares are 0 to 1000 permille, the wallet floor is at least 0,
  the years of a right are 1 to 1000.
  `config::mint_and_mining_values_outside_their_range_are_refused` (fes-data).
- A right bought again in the same year: fixed. The old share leaves the quota first.
  `metals_rights::right_bought_mid_year_digs_its_part_of_the_year`.
- Plan tests that live elsewhere: named under "Tests".

Shared files: `stats/aggregate.rs` (one condition), `world/mod.rs` (`validate_mining_cells` and its call).
Not changed: how much a mine plans to dig below its cap.

Five-year run again (`data/free`, seed 1): one figure of the tables above changed. The solith mines dig 2063
mid units in year 0, not 2075: in a week whose draw is above the cap, a mine without tools now plans the cap and
makes 700 permille of it.

Gate: fmt and Clippy clean; 1074 run, 1058 passed, 16 failed: the 15 known ones and
`cash_fields_have_no_direct_runtime_writes`, which found a direct write to a wallet in the new job test. That
test now gets the wallet with its case. After that change fmt and Clippy were clean again and all 543 library
tests passed, the guard included; the rest of the gate was not repeated. The full suite, the long tests, the
bench and the 30-year run were not run.

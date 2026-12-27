# Plan 4c package C2: report

Plan: `Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md`, Tasks 2A and 3, amended by package C1b (`2026-12-22-state-bond-tax-anticipation.md`). Branch `claude/plan4c-c2`, cut from `claude/plan4a-impl` at `742ff2fc`.

## C1's four low points

Source: `fable5-review.md`, "Low" 1 to 4; decision log, "Plan 4c C1".

| # | Point | Where now | Built in |
|---|---|---|---|
| L1 | `finish_turn` dispatches with a bare `ctx.dispatch_events()`, not `dispatch_phase` | `src/pipeline.rs:331` | Task 2A |
| L2 | `a_turn_that_adds_a_group_beside_a_claim_replays` replays with no ported system, so `run_system` is never run | `tests/credibility_custody.rs:849`, `src/replay.rs:365` | Task 2A |
| L3 | the `is_err()` of `a_claim_past_the_group_table_is_kept_and_refused` does not say why the load is refused | `tests/credibility_custody.rs:832` | Task 2A |
| L4 | test helpers call `System::execute` and `dispatch_events` directly and so bypass `run_step` | `tests/common/credibility.rs` `served_interest`, `tests/systems_banks.rs` `run` | Task 2A |

## Anchors of Tasks 2A and 3 on the present tree

The two tasks name files and functions, almost no line numbers. Paths are under `engine/fes-sim/src/`.

| The plan names | Now |
|---|---|
| `economy/emergency.rs`, `economy/debasement.rs` | do not exist |
| yearly order of D0 | `economy/coinage_system.rs:69` `execute`; the place of the draw is the comment at `:81` |
| `purchases_suspended` (stub, false) | `economy/metal_purchases.rs:63`, read in `open_metal_week` `:207` |
| `offer_bullion_lots`, `withdraw_bullion_lots` | `economy/metal_purchases.rs:289`, `:312` |
| `treasure::offer`, `take_back` | `economy/treasure.rs:187` (returns 0 for `Holder::Crown`), `:250` |
| `sell_state_bonds` | `agents/credit_system.rs:600`; the room is `desk_room` `:180` and `state_room` `:159`; the switch `state_bonds_on` `:72` |
| `raise` | `agents/bond_desk.rs:469` |
| `transfer_to_nation_town_wages` | `agents/money_ledger/households.rs:42` (was in `money_ledger.rs`) |
| `agents/state_spending.rs` order | `ORDER` `:12`, `LATE + 5`: already after the coinage system, no change needed |
| credit system `LATE + 28` | `agents/credit_system.rs:32`; it no longer serves state bonds (see 1 below) |
| mint's bids | `economy/metal_purchases.rs:341`, `DEFAULT + 2` |
| `plan_mint`, `strike`, `book`, `circulating` | `economy/coinage.rs:293`, `:326`, `:205`, `:231` |
| `metal_for` | `economy/coinage_split.rs:55` |
| `step_coin_base` | `economy/credibility_math.rs:21`, falling branch without a production caller until Task 3 |
| year-end snapshot | `economy/fiscal_year.rs`, called at `pipeline.rs:340` |
| `nothing_is_offered_in_this_plan` | never written; its assertion is in `tests/money_long.rs` |
| config keys | none of the eleven exists; `fes-data/src/config/credibility.rs` reads the group |

## Where C1b changes what the tasks say

1. **Order of the week (A5, SC5).** State bonds are served in the Commands phase before everything else, not in the credit system. `behind_now` is this week's flag. The bill's bond part reads this week's flag, so `arrears_block_the_bond_part_from_the_next_week` becomes "from the same week", and `blocked_sale_sends_the_bill_to_the_wallet` cannot hold for arrears (point 2); it is tested with a credit crunch.
2. **The hold (A6, SC4).** A nation behind spends nothing. X4 says its bill goes "straight to the wallet below its target". The amendment wins: a held nation's bill is dropped whole, and the purse gives nothing to it.
3. **Room (A3, A8).** "Room under the debt limit" is `desk_room`: service due against the pledged part of expected tax, 0 in the first 13 weeks and 0 while behind. C2 carries A8's test, that a bill sells no bond beyond the room.
4. **Debt ratio (A7).** Year-end ratio = service due over the pledge. "Debt at 600‰ of the limit" in fixtures is made through expected tax.
5. **"A debt limit of 0" (SC6)** in D1 is the switch `credit.state_debt_permille` at 0.
6. **The purse (8a).** `close_week` fills a wallet under its target from the crown purse before the snapshot. A deficit year needs an empty purse too, so fixtures drain it.
7. **The seller's account is paid (8b).** The crown's pieces are sold for `CrownPurse`, the state's metal and pieces for the wallet. C2 adds the `CrownPurse` lot. `crown_pieces_sold_reach_the_wallet_once` becomes "reach the purse once"; the coins are crown income and not tax.
8. **SC11.** In an emergency the purse gives the bill what the wallet's excess does not cover, as a `CrownGrant`, before bonds are sold.
9. **The mint's gain (8a, SC10)** goes to the purse. The extra pieces of a remint stay wallet money (C1b plan, Task 7a, rule 1).
10. **The pledge (A4).** Tax pledged to the debt fund is no source of a bill.
11. **After the offer** only the week's ordinary spending can take the coins it counted on; debt service comes first in the next week, before the bill.

## Open questions for the lead

None stops the build; each is built as said here.

- **Q1.** Point 2: a held nation's bill is dropped and not paid from the wallet below its target. It still makes its weekly offer.
- **Q2.** The offer is measured on the wallet's excess alone, as X3a says. A purse that could cover the bill (SC11) does not reduce it, so metal is sold although the purse has coins.
- **Q3.** At a debased mint the gain (coins less the metal's cost) includes what the lower fineness adds. By 8a all of it goes to the purse, while the extra pieces of a remint go to the wallet.
- **Q4.** When pieces are needed, the state's own stock is offered before the crown's. The documents do not give the order; the state's stock is empty today.

## Task 2A: emergency spending

Built:

- `economy/emergency.rs`: the draw (X1) as the first step of D0, the weekly bill (X2), its sources (X3 with SC11), the offers (X3a), both events (X5). `economy.emergency` runs in Finance at `DEFAULT + 1`, by its id right after `economy.coinage`. `open_week` latches `in_emergency_this_week` in `begin_turn`; `purchases_suspended` returns it.
- Order of a bill: the wallet's excess, the crown's grant, bonds within `desk_room`, the wallet under its target, dropped. Every part is booked from what the journal really moved; the parts sum to the bill.
- `state_sale_room` and `issue_state_bonds` (joined into `sell_for_state` in the review round) in `agents/credit_system.rs`: one path for the state's own sales, used by the bill and by `sell_state_bonds`. The credit system's own copy of `behind_now` is gone; it reads the column.
- 8b: `Account::CrownPurse` may own a lot of pieces (never raw coin metal). All paying routes credit the purse; the sale is reported once and is no tax. The mint does not buy its own crown's pieces, nor the court what its nation or its own purse offers.
- Statistics (cumulative, per nation) in `economy.credibility`: `bill_excess`, `bill_granted`, `bill_bonds`, `bill_wallet`, `bill_dropped`, `pieces_sold`, `crown_sales`. Coins for metal are `Coinage::sale_proceeds`, metal sold is `Coinage::sold`.
- Save: section `economy.credibility` version 2 (3 since the review round); older versions are refused. The validator refuses a kind without weeks, weeks without a kind, and a negative figure. Lot owner code 7 is the crown purse.
- Config: `emergency.chance_permille` 50, `emergency.years` 3, `emergency.cost_permille` 300, `emergency.bullion_sale_permille` 100, range-checked.
- L1: `finish:dispatch` uses `dispatch_phase`. L2: `a_system_that_adds_a_group_replays_alone` and `a_group_an_event_handler_adds_has_a_claim_row_in_the_next_phase`. L3: the error is matched. L4: `testing::run_alone` and `dispatch_alone` go through the pipeline's own step; `served_interest`, `serve` and `systems_banks::run` use them.

Tests first: with a stub module `34 tests run: 2 passed, 32 failed` in `credibility_emergency`; the two that passed (the crown's lot in a save, the mint and the court) rest on code that was already in.

| Command (from `engine/`) | Result |
|---|---|
| `cargo nextest run -p fes-sim --all-features -E '<package filter>'` | `1077 tests run: 1075 passed, 2 failed, 1080 skipped` |
| the three files of the 2 failures, after correcting the tests | `75 tests run: 75 passed, 1418 skipped` |
| `cargo nextest run -p fes-data --all-features` | `74 tests run: 74 passed, 7 skipped` |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-features --all-targets -- -D warnings` | clean |

The 2 failures were in new test code: a purse read that nobles do not support, and `agents.credit` in the list of replayed systems. That system cannot be replayed alone: its `BondOffers` service is spent by earlier systems of the turn and is not in a step record.

Departures and notes:

- The draw honours the scenario rule `random_events_off`, as the financial and world events do. The plan does not mention it.
- A nation without a town that can be paid drops the bill before a grant or a bond, so no coin is raised for nobody.
- Renamed or changed by C1b: `crown_pieces_sold_reach_the_purse_once`; arrears block the bill in the same week and drop it whole (`a_nation_behind_drops_its_bill_the_same_week`); a blocked sale is tested with a credit crunch.
- `crown_pieces_are_offered_when_bullion_is_short` and `unsold_lots_return_when_the_emergency_ends` are covered by `pieces_cover_only_what_bullion_lacks` and `unsold_metal_returns_to_the_reserve`.
- How often: read from the random stream alone, without a 30-year run, one emergency in 30 years on each of the seeds 1 (year 22), 2 (year 5) and 3 (year 28), with 2 nations.
- The bench was not run (standing rule).

## Task 3: debasement and reminting

Built:

- `economy/debasement.rs`: `decide` (D1, D1a, D7, with V2 and V4 at once) and `remint` (D3, D6). Both run in `CoinageSystem` at a new year: sovereign sales settled, emergencies drawn, credibility updated, debasement, standard minting, remint, standard coin refreshed.
- `credibility_math.rs`: `should_debase`, `should_debase_in_emergency`, `extra_pieces`, `metal_budget`, `coins_for_metal`; all through i128, divided once and rounded down.
- D2: `plan_mint` takes each nation with the fineness it strikes at and spends no more metal than its share's coins hold; `strike` mints what the chosen metal backs and books the row at that fineness.
- D4: standard coins are counted in `standard_minted`, remint coins in `extra_pieces` (continent) and `remint_gain` (nation). The extra pieces are a `Mint` transfer from `Genesis` to the wallet: no tax, no crown income.
- Load check: a save whose supply is not start supply + standard coins + extra pieces, or whose nation strikes finer than the standard, is refused. No new column, so no new save version.
- Config, range-checked: `coinage.debase_step_permille` 100, `coinage.min_fineness_permille` 400, `coinage.debase_deficit_years` 2, `coinage.debase_emergency_debt_permille` 500, `coinage.deep_deficit_permille` 500, `coinage.remint_first_permille` 500, `coinage.remint_share_permille` 200.
- `tests/money_long.rs` has the two set-ups of the execution plan (three seeds each); **written, compiled, not run**. The `long` filter in `engine/.config/nextest.toml` now names the sound ones too.

Tests first: with the rules stubbed (`decide` and `remint` returning at once, the arithmetic and conditions wrong), `38 tests run: 24 passed, 14 failed, 1472 skipped` over `credibility_debasement` and `credibility_state`; all 14 failures are in `credibility_debasement`. Two of them, `remint_pays_the_extra_into_the_wallet` and `remint_skips_hoarded_coins`, failed on a wrong assumption of the test (a second nation on nation 0's continent), not on the stub. Corrected, and run again with `remint` alone stubbed: `3 tests run: 1 passed, 2 failed, 1511 skipped`; `remint_pays...` and `debasement_drops...` fail for the missing remint, `remint_skips_hoarded_coins` passes, a guard. `nation_with_metal_to_sell_does_not_debase`, `nobody_mints_standard_coin_over_the_path` and `sound_nation_never_debases` passed with the stubs: they are guards that something does not happen. `pressing_sells_what_is_on_offer_and_what_is_held` was written after the code and tests the fixture.

| Command (from `engine/`) | Result |
|---|---|
| `cargo nextest run -p fes-sim --all-features --no-fail-fast -E '<package filter>'` | `1144 tests run: 1142 passed (5 slow), 2 failed, 1033 skipped` |
| the four files touched after it: `credibility_debasement`, `stock_market`, `systems_banks`, `systems_securities` | `85 tests run: 85 passed (4 slow), 1429 skipped` |
| `cargo nextest run -p fes-data --all-features` | `74 tests run: 74 passed, 7 skipped` |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-features --all-targets -- -D warnings` | clean |

The 2 failures, both in `stock_market`, were test helpers that added coins past the mints (see `add_supply` below); a first run of the same filter had stopped on 13 of that kind and was ended early.

Departures and notes:

- `decide` returns the `Debased` events and the system publishes them; `remint` has no year parameter, which nothing would read.
- `press_nation` is in `tests/common/pressed.rs`, not in `tests/common/credibility.rs`. As C1b requires, it sets the debt ratio of 600 through expected tax and drains the crown purse as well.
- `no_debasement_below_the_floor` and `supply_passes_the_path_only_by_extra_pieces` are one test over 8 pressed years (planned: 8 and 10 years), because no 10-year run is allowed here. `sound_nation_never_debases` runs 3 years, not 30: the shortest run in which the two-year rule could act.
- `remint_leaves_other_nations_rows_alone` is asserted inside `remint_pays_the_extra_into_the_wallet`.
- Test helpers that added coins to the supply past the mints broke D4 at load. They now use `common::credibility::add_supply`, which counts them in the start supply (`common/banks.rs`, `common/bank_kit.rs`, `private_banks_lending`, `private_banks_term`, `stock_market`, `systems_banks`, `systems_securities`, `credibility_state`).
- `NationMinted`, `CurrencyMinted` and `minted_last_year` count standard coins only; a remint's extra pieces are in the two columns above.
- Q3 stands as built: at a debased mint the whole gain goes to the purse.

## Merged tree

`origin/claude/plan4a-impl` at `476781b` (bond desk rounding) merged in as `4b86fb2`. One conflict, in `tests/stock_market.rs`, `funds_sell_short_while_heated_and_cover_after`: the rounding fix dropped the fund's extra coins, and its version is kept.

| Command (from `engine/`), on the merged tree | Result |
|---|---|
| `cargo nextest run -p fes-sim --all-features --no-fail-fast -E '<package filter>'` | `1153 tests run: 1153 passed (5 slow), 1042 skipped` |
| `cargo nextest run -p fes-data --all-features` | `74 tests run: 74 passed, 7 skipped` |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-features --all-targets -- -D warnings` | clean |

The package filter:

```text
(binary_id(=fes-sim::integration) & test(/^(private_banks\w*|share_capital\w*|unpriced_inventory\w*|coinage\w*|metals\w*|credibility\w*|fiscal\w*|scenario_money|output_market|stock_market|household_reach|consignment_bills|policy_commands|systems_finance\w*|systems_merchants|merchant\w*|coin_conservation|serde_roundtrip|build|start_money|systems_banks|systems_credit|systems_securities|bank_commands|money_commands|player_commands|player_commands_b|preview_equals_applied|input_store|web_fixtures|agents_society|world_module|world_state|old_save|save_load_run|deferred_settlement|immediate_trade|purchase_cancel|trade_receipts|trade_board)::/)) | test(/identity_tests/) | test(/receipts::/) | (kind(lib) & test(/economy::|write_guard|credit|event_record|lots|pipeline|money_ledger/))
```

## Review 1 (Gemini)

One round for both reviews and the user's decision. "Before" is what the test did on the code of `6512395`, run with stubs that kept its behaviour: `116 tests run: 104 passed, 12 failed`.

| No. | What changed | Test, and what it did before |
|---|---|---|
| 1 | A ledger row's fineness is above 0 (`Coinage` read) and at most the standard, and a continent's rows sum to its supply (`validate_supply`) | `ledger_rows_the_mints_could_not_strike_are_refused` (0, -900, 1001, 2,000,000,000, one coin too many, path over the ceiling): the first spoiled save loaded |
| 2 | `COIN_LIMIT` = 2^50. The path stops there (i128 step), a remint row that would pass it stays as it is, world start asserts it, `book` adds with `checked_add`, and a save above it is refused | `the_supply_stops_at_its_ceiling`: the path stepped past the ceiling |
| 3 | D1a: with no debt limit, a deep deficit stands in for the debt ratio | `emergency_rule_examples`, `without_a_debt_limit_a_deep_deficit_decides`: no debasement in an emergency |
| 4 | `year_end_target` is refused below 0. The two config shares it is made of (`bank.initial_reserve_permille`, `bank.state_reserve_target_permille`) are refused below 0 at config read | `a_save_with_bad_credibility_is_refused`, `credibility_config_out_of_range_is_refused`: loaded and accepted |
| 5 | `pay_bill` makes one payout of the whole bill. The parts are booked from what moved, in the order excess, grant, bonds, wallet; the rest is dropped | `the_towns_shares_do_not_depend_on_the_bills_sources` (bill of 307, 101 of it from excess): some towns were 1 to 2 coins off |
| 6 | `decide` skips a nation in recoinage (R6) | `a_nation_in_recoinage_does_not_debase`: it debased |
| 7 | Nothing, as ruled. By D0 the emergency draw sizes its first offer before `plan_mint` steps the path, so that offer is measured on the old target | none |
| 8 | `mint` pays everything to the wallet in a world without `Fiscal` | `without_a_fiscal_state_the_whole_mint_is_the_wallets`: panicked on the missing component |
| 9a | Test only | `a_debased_mint_books_its_coins_once_everywhere`: passed before |
| 9b | Test only | `a_remint_too_small_for_an_extra_piece_moves_the_coins`: passed before |
| 9c | See D below | |

**The ceiling's arithmetic.** 2^50 is about 1.13e15 coins. Times 1000 it is 1.13e18, an eighth of what i64 holds. A supply of 1e7 growing 3 % a year reaches it after about 630 years, and money then stops growing. Wallets are still not bounded at load, as before.

**No. 3 and the design text.** No sentence forbids the reading. D1 says: "Under a configuration with a debt limit of 0, the last deficit year must be deep (V0) instead." D1a does not mention that case, so this fills a gap and changes no rule. One deficit year stays enough in an emergency.

**Can the running engine write a state that breaks the rule?**

| Load rule | Answer |
|---|---|
| Row fineness in 1..=standard | No. Rows are booked at the standard (world start) or at the nation's fineness (`mint`, `remint`), which starts at the standard and only falls, to a configured minimum above 0 |
| Rows sum to the supply | No. World start books the whole supply; `mint` and `remint` are the only later writers of either figure and add the same coins to both |
| Supply and path at most `COIN_LIMIT` | No. The path is capped, standard minting never passes the path, a remint never passes the ceiling, and world start asserts it |
| `remint_gain` at most `COIN_LIMIT` | No. It is part of the continent's extra pieces, which are part of its supply |
| `year_end_target` not negative | No, now that both shares are checked. It is a product of the shares and the path, none of them negative |
| `unsold_bonds` not negative | No. It is a maximum of amounts that are 0 or more |

No rule was added for `mint_gain`, wallets, or a fineness below the configured minimum.

`add_supply`, the test helper, now books its coins in the ledger too; `bank_kit` and `stock_market` no longer do it themselves.

## Review 2 (Opus)

- **A.** `need()` counts metal on offer. `a_draws_offer_is_not_bought_back_the_same_week`: the nation bought 1,050 coins of metal in the week of the draw; now none.
- **B.** The case of 2,000,000,000 is in the test of No. 1. No minimum-fineness rule was added.
- **C.** An expected tax whose pledged part is 0 at the year's end counts as no limit, in and out of an emergency. The form kept is `years >= 1 && (ratio >= need || (no limit && deep)) && metal < bill`. The form that reuses the whole of D1 would ask for two deficit years, against D1a. `without_a_debt_limit_a_deep_deficit_decides` covers both causes, both states, and a nation with a limit.
- **D.** `pay_emergency_bills` acts only with weeks left. No load rule. `the_last_bills_flag_is_saved_and_bills_nothing_more`: a second call billed again and left -1 weeks. In normal play the week's opening clears the flag first, so only a direct call showed it.
- **E.** Both `coinage.coins_per_*` must be at least 1. Before, 0 was accepted.
- **F.** The debt ratio of the second snapshot is now asserted to be above the one at the start, as the plan says. It is **not** full debt: 20, then 31 permille. The test is renamed `poor_nation_reaches_deficit_years_and_a_rising_debt`; the plan still has the old name.
- **G.** Is 9a, with the save and load.

## User decisions

- **2026-12-23, "악화 허용"** (relayed by the lead): room to borrow but no buyer for the bonds counts as unable to borrow further.

What was built:

- `Credibility::unsold_bonds`, per nation: the most coins one sale of its bonds this year lacked for want of buyers, within the pledge (a sum until Review 3). `decide` reads it and sets it to 0. Saved; section version 3, and version 2 is refused, as version 1 was. It is no tax and no income, and no other rule reads it.
- One function, `sell_for_state`, makes both of the state's own sales (the emergency bill and the weekly sale for the towns) and counts there.
- With the figure above 0, and the nation not behind at the year's end, it stands in for the debt ratio in D1 and D1a.

**What is measured.** `state_sale_room` cannot tell "no buyers" from "no room": it is the smaller of the pledge's room and the offers, so it is 0 with no buyers. So:

- where the offers end the sale, the room is taken as the pledge alone gives it to one new holder, and the unsold part is counted;
- where the pledge ends the sale, nothing is counted;
- nothing is counted in a credit crunch, with state bonds off, in arrears, or behind;
- a gap smaller than one coin per buyer is the desk's rounding and is not counted.

Tests: `only_a_lack_of_buyers_counts_as_unsold` (7 cases, each saved and loaded), `a_year_without_buyers_debases_in_an_emergency` (no buyers, buyers, behind), `unsold_bonds_stand_in_for_the_debt_limit` (outside an emergency), `a_town_sale_without_buyers_counts_as_unsold`. They were written after the code. To show that they can fail, they were run with the count and its use switched off: all four failed.

## Open for the user or the lead

- **In an emergency, must the deficit also be deep for this rule?** The order says "exactly as `limit_is_zero` does", which needs a deep deficit there. It also lists the conditions that still hold, and for an emergency names only metal below the bill. The list was followed: **not** required. Requiring it is a change of one line in `in_trouble`.
- **Any amount above 0 counts, as ordered** (since Review 3: the largest lack of one sale). The towns' weekly sale counts too, and its buyers' coins may already be spent on company bonds that week. One bad week can so set the figure for the year; the deficit conditions are what hold it back. How often this happens over long runs was not measured.
- **A credit crunch is not counted**, because the state makes no sale in one.
- A save with a negative wallet loaded until the closing order; now refused (see "Closing").

### Checks of the round

| Command (from `engine/`) | Result |
|---|---|
| `cargo nextest run -p fes-sim --all-features --no-fail-fast -E '<package filter>'` | `1166 tests run: 1166 passed (5 slow), 1042 skipped` |
| `cargo nextest run -p fes-data --all-features` | `74 tests run: 74 passed, 7 skipped` |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-features --all-targets -- -D warnings` | clean |

## Second merge of the base

`origin/claude/plan4a-impl` at `2a1840d` (statistics history and GDP) merged in, because it made the pull request conflict. One conflict, in `sell_state_bonds`: the base's mark for the wage source is kept around the payout, and its pledge check stays in `issue_state_bonds`.

**For the lead: emergency bills have no wage source in the statistics.** The base splits public wages into four source lines (excess, towns, bonds, roads), and its test expects them to sum to all public wages. An emergency bill is a public wage and is counted in GDP, but one payout covers excess, grant, bonds and wallet, so none of the four fits and it is left unmarked. In a quarter with an emergency the four lines therefore sum to less than the total. The base's test does not reach an emergency. A fifth line would close it; that changes the statistics' saved lines and views, so it was not added here.

On the merged tree: `1524 tests run: 1524 passed (5 slow), 946 skipped`; fmt and clippy clean. The filter was the package filter plus the statistics tests and `fes-data`.

## Review 3 (Gemini)

Read at `279e0cc`, verdict REVISE; fixed on the merged tree. Tests first.

| # | Point | Done |
|---|---|---|
| 1 | A small lack of buyers was dropped | `sell_for_state`: what the offers cut off counts whatever its size; the tolerance is only for the desk's gap between the amount and what it raised. `state_buyers` counts who can pay. |
| 2 | Two sales of a week counted the same room twice | `unsold_bonds` is the largest lack of one sale in the year. Name and section version 3 kept, comment changed. |
| 3 | `remint_gain` had no tie to `extra_pieces` | The equality holds and is checked on load (below). It replaces the bound by `COIN_LIMIT`. |
| 4 | Config read | Refused: standard fineness under 1, coin supply outside 0 to 2^50, `coins_per_*` at or over 2^22. The limits are `COIN_LIMIT` and `PAR_LIMIT` in `fes-data`. |
| 5 | A load lifted the mint's suspension | `Coinage::suspended` is gone. Everything that read it (pre-emption budget, crown shares, mint bids, the crown's piece purchases) asks `purchases_suspended`, which reads the saved flag of the week. |
| 6 | A row skipped at the ceiling | Comment at the `continue`. |
| 7 | Tests | Below. |
| 8 | Metal held by an open receipt still counts as the nation's in `need()` | No fault: `validate_offers` counts it the same way. |

**Load rule for 3.** `remint` is the only writer of either figure and adds the same `extra` to the nation and to its continent. A debased mint writes `standard_minted` only. Both start at 0 and a nation's continent does not change. So the gains of a continent's nations sum to its `extra_pieces`, always.

**Is `available > 0` what the desk splits by (1)? No.** The desk splits by the offers and then stops each part at the buyer's coins. `available > 0` is still the right count: only a buyer who can pay loses under a coin by rounding, and the share of one without coins is a real lack. What stays under the tolerance: a lack from offers without coins, when it is smaller than the number of buyers who can pay.

**Can the engine save between the week's opening and the mint's bids (5)?** Between the opening (`open_week`) and the step, yes, and that was never wrong: production set the suspension again. Between production and the bids, never: both run inside one `step`, and a save needs the simulation between steps. The hiring checkpoint is a rollback inside one system and writes no save. So the fault could not be reached in play; the test makes that save by hand.

**Can `BankState::reserve` be negative in a save that loads (9)? Yes**, at `4bbd792`; refused since "Closing".

Tests:

| Test | Shown failing |
|---|---|
| `a_small_lack_of_buyers_counts_and_the_desks_rounding_does_not` (three cases: the offers end the sale, rounding, offers without coins) | on the old code; the third case with `state_buyers` counting offers again |
| `a_town_sale_without_buyers_counts_as_unsold` (a bill after the towns' sale) | on the old code: 500 for 300 |
| `a_year_without_buyers_debases_in_an_emergency` (behind only in the last week added) | on the old code: 15600 for 300; the new case with the "behind" rule off |
| `remint_gains_that_are_not_the_extra_pieces_are_refused` | on the old code |
| `coin_settings_the_ledger_cannot_hold_are_refused` (`fes-data`) | on the old code |
| `a_suspension_outlives_a_load_before_the_mint_bids` | on the old code |
| `unsold_bonds_debase_in_a_shallow_deficit_of_an_emergency` | passed on the old code, as expected; its "behind" case with that rule off |
| `a_fineness_under_the_minimum_loads` | passes on the old code; no fault, coverage only |

Checks, on the tree merged with the base at `6e22375`: `1247 tests run: 1247 passed (5 slow), 1229 skipped` (package filter and `fes-data`, one run); fmt and clippy clean. The full suite was not run.

## Skipped and not checked

- Web: the schemas and fixtures for the new events (`Debased`, the two emergency events), the new config keys and the `CrownPurse` lot owner. The client is refitted after M3.
- `money_long.rs` and every 10- or 30-year run. So how often a nation debases unaided over 30 years, and whether seed 1 stays sound for 30 years, is not known.
- The benches, and `coinage_report` on a pressed nation (Task 3, step 2-4).
- Golden fixtures: not recorded. The new yearly steps change world hashes, so the recorded ones are expected to differ until M3.
- The changes of the closing order have not been reviewed.

## Closing

Third review (Gemini) at `4bbd792`: PASS, two minor points.

1. **Negative `remint_gain`.** `Credibility::valid` already refused every negative one, so -1 against +1 on a neighbour did not load. No code change. `a_negative_remint_gain_offset_by_a_neighbour_is_refused` pins it on two nations of one continent; it fails with that check taken out.
2. **Offers without coins under the tolerance.** Kept, with a comment at the tolerance. Two boundary cases in `a_small_lack_of_buyers_counts_and_the_desks_rounding_does_not`: a lack as large as the number of buyers who can pay counts, a smaller one does not.
3. **A negative national wallet is refused on load** (`BankState::validate_custody`). `a_negative_wallet_is_refused` failed before the check; 0 still loads. No step of the engine writes one:

| Writer of `BankState::reserve` | Why it stays at 0 or more |
|---|---|
| `transfer` and the buffered transfers of the journal | They pay `min(want, max(cash, 0))`; a credit that overflows panics |
| Production job (pre-emption, subsidies, aid grants, sales) and merchant jobs (trips, tolls, taxes, flows) | They hold the column for the job and change it only by buffered transfers |
| Exchange settlement | Posts through the two above |
| `reserve_order_cash`, the opening bid | They take coins directly, after checking that the account holds them |
| `pay_from_proceeds` | Takes back only what the seller has just received, then credits the rest |
| World start | Shares of a supply that config now keeps at 0 or more, less the postal bank's part, cut at 0, then seeded by `transfer` |
| Prehistory | Runs the same weekly steps |
| Scenarios | Move the wallet only by the paths above; a scenario save is refused on load anyway |

4. **Full default suite.** The base had moved to `66f384a` (`CLAUDE.md` only) and was merged first.

`cargo nextest run --workspace --all-features --no-fail-fast`, one run, 686 s:

`2419 tests run: 2418 passed (5 slow), 1 failed, 116 skipped`

The one failure: `fes-sim::integration owned_lots::rejects_corrupt_lots_and_loads_old_stock_without_inventing_owners`. **It is this package's**, not the base's. The test writes owner tag 7 into a lot as one that does not exist; since Task 2A, 7 is the crown purse. The reader is right and still refuses unknown tags, so the test now writes 8, the first unused one. The package filter leaves `owned_lots` out, so earlier rounds missed it. After the repair `owned_lots` was run alone: `8 tests run: 8 passed`. **The full suite was not run again**; only that byte in the test changed after it.

The four C# parity tests in `fes-data --test config` (`effective_values_match_csharp`, `fields_match_csharp`, `hash_matches_csharp`, `missing_key_takes_default`) are outside the default profile, so they are not in the figures above. Run with `cargo test -p fes-data --all-features --test config` they fail here, and the same four fail on the base at `66f384a`.

`cargo fmt --all --check` and `cargo clippy --workspace --all-features --all-targets -- -D warnings`: clean, after the repair.

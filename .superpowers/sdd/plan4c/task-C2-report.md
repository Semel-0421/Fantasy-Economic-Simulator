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
- `state_sale_room` and `issue_state_bonds` in `agents/credit_system.rs`: one path for the state's own sales, used by the bill and by `sell_state_bonds`. The credit system's own copy of `behind_now` is gone; it reads the column.
- 8b: `Account::CrownPurse` may own a lot of pieces (never raw coin metal). All paying routes credit the purse; the sale is reported once and is no tax. The mint does not buy its own crown's pieces, nor the court what its nation or its own purse offers.
- Statistics (cumulative, per nation) in `economy.credibility`: `bill_excess`, `bill_granted`, `bill_bonds`, `bill_wallet`, `bill_dropped`, `pieces_sold`, `crown_sales`. Coins for metal are `Coinage::sale_proceeds`, metal sold is `Coinage::sold`.
- Save: section `economy.credibility` version 2; version 1 is refused. The validator refuses a kind without weeks, weeks without a kind, and a negative figure. Lot owner code 7 is the crown purse.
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

## Skipped and not checked

- Web: the schemas and fixtures for the new events (`Debased`, the two emergency events), the new config keys and the `CrownPurse` lot owner. The client is refitted after M3.
- `money_long.rs` and every 10- or 30-year run. So how often a nation debases unaided over 30 years, and whether seed 1 stays sound for 30 years, is not known.
- The benches, and `coinage_report` on a pressed nation (Task 3, step 2-4).
- Golden fixtures: not recorded. The new yearly steps change world hashes, so the recorded ones are expected to differ until M3.
- The full default suite: waits for the lead's order. The package filter leaves out 1042 tests of `fes-sim`.
- No independent review of the code has been made.

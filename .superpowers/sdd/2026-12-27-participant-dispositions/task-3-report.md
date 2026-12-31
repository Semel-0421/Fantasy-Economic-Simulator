# Task 3: households, houses and the crown invest by type (I1 to I7)

## Built

- `agents/investing.rs`: `FundMove`, `fund_move`, the holder ids (`house_holder`, `crown_holder`, `holder_house`, `holder_purse`), the week of households, houses and crown purses, and `holders_are_sound` for the load. `fund::step` calls `households`; `PrivateBankSystem` calls `investing::step` right after it.
- `agents/bond_buyer.rs`: `Buyer`, moved out of `bond_desk.rs` (now 1,404 lines), with `House` and `Crown`.
- `FundUnits` finds a holding through an index. The index is rebuilt on load and checked by `funds_are_sound`.
- `AssetMarkets.invest_flow`: filled and used up in the same week, so it is not saved. Its divisor: next section.
- Transfer kind `BondSale` (tag 52).

## I4: the flow is weighed against the funds too

As first built, I4 divided the flow by `market_value`, which counts what households hold **directly** (shares, ventures) and leaves out the funds. In the sample world that was 7,000 to 10,000 coins against a weighed flow of 3,000 to 13,000 a week, and the premium rose by its weekly bound of 3% almost every week.

The lead decided on 12-29 to divide `invest_flow` by `market_value` plus the value of the continent's funds. It is built in a commit of its own:

- `AssetMarkets.fund_worth`: units times unit price of the continent's funds, noted at the start of `investing::households`, so after the week's pricing and fee and before any buying. It is used up with `invest_flow` in the same week and not saved.
- `reprice` gets the two flows with their own divisors. Short sales and margin credit keep `market_value` alone.
- A market without direct holdings is repriced when its funds hold something.

Premium of the sample world, by week. Both columns come from the same tree, with only the divisor switched:

| Week | Continent 1, old | Continent 1, new | Continent 2, old | Continent 2, new |
|---|---|---|---|---|
| 0 | 1.001 | 1.001 | 1.030 | 1.030 |
| 1 | 1.001 | 1.001 | 1.061 | 1.061 |
| 2 | 1.002 | 1.002 | 1.093 | 1.084 |
| 3 | 1.002 | 1.002 | 1.125 | 1.098 |
| 4 | 1.003 | 1.003 | 1.159 | 1.110 |
| 5 | 1.004 | 1.004 | 1.194 | 1.122 |
| 6 | 1.004 | 1.004 | 1.230 | 1.132 |
| 7 | 1.005 | 1.005 | 1.267 | 1.141 |
| 8 | 1.005 | 1.005 | 1.305 | 1.149 |
| 9 | 1.006 | 1.006 | 1.344 | 1.156 |
| 10 | 1.007 | 1.007 | 1.384 | 1.163 |
| 11 | 1.009 | 1.009 | 1.426 | 1.168 |
| 12 | 1.040 | 0.979 | 1.468 | 1.173 |
| 29 | 1.040 | 1.192 | 2.353 | 1.593 |

The first version of this report gave about 2.0 for week 29; that was measured on the tree of Task 3 as first committed. With the flow's weight at 0 the premium stood at 1.01 and 1.11 in weeks 12 and 29.

For the balancing:

- While the funds are small the price still rises fast: at the 3% bound in the first two weeks on continent 2, and in weeks 13 to 15 on continent 1, whose funds start to fill in week 11.
- One premium now has two divisors: the same coin weighs less when it is placed in units than when it is sold short.

Continent 1 has no direct holdings from week 13 on. The old rule left its price standing at 1.040; now it moves with the funds alone.

## Decisions

1. **`BondSale`.** A house that buys a bond second-hand pays with this kind. A `Transfer` would count as spending and buy treasure (against P-m), and would be income of a house that sells (against P-e).
2. **The crown purse stays closed to `Account::spendable`**; an older test holds that. `fund::coins_of` opens it for the investing code only.
3. **The flow counts every coin** these three put in or take out of units, also when they are short. Bonds do not count.
4. **A short house** gives back units first, then sells bonds for the rest. This holds for every type, since a house may change its type.
5. **No event** when a fund cannot pay a house in full. For the client that event means the player or the households.
6. **The crown sells nothing yet.** Task 5 brings the sale for the treasury.
7. **`investing::step` is `pub`**, not `pub(crate)`: the integration tests call it.
8. **The load refuses** a house or crown id, on either table or in the units, that has no purse.

## Readers of a holder id

- Changed, they ask for a house and a crown first: `pay_bond_holder`, `pay_share_holder`, `fundamentals`, `add_bond_balances`.
- Read and left, they compare ids or look them up: `write_off.rs`, `upkeep.rs`, `shares.rs` (books), `fund_values`, `StateSchedule`, `companies.rs` (`holders`, `set_venture_holding`), `commands/bonds.rs`, the views, `balance_sheet.rs`, `bank_seizure.rs`, `invest.rs`. `shares.rs` line 434 reads the banks' own share table, which these ids do not enter.
- `a_quarter_runs_with_a_house_and_the_crown_among_the_holders` takes both through a quarter, disclosure, statements, save and load.

## Older tests touched

Set-up repaired, checks unchanged. I found the causes by switching off the parts of the rule one at a time, and for the two of Task 2 by running them on the commit before it.

| Test | Cause | Repair |
|---|---|---|
| `right_not_taken_up_goes_to_the_funds_next_week` | households no longer all buy units, so the fund had no coins left for the last share | funds filled again before the second week |
| `a_week_without_a_clearing_has_no_shortage` | **Task 2**: houses pay less in wages, so the towns had too little to wish for anything | towns given coins |
| `a_full_fund_stops_with_the_same_sales` | **Task 2**: same, no household could buy a borrowed share | households given coins |

Taken back with the new divisor, because the old set-up brings the case about again: `share_income_is_taxed_at_the_year_end`, `forced_buy_back_is_lent_by_the_margin_bank`, `the_lender_is_paid_a_fee_each_week`, and the added shares in the new test `buying_lifts_and_selling_presses_the_next_price`.

Not a set-up: `cash_fields_have_no_direct_runtime_writes` (its list of lines that are no coins: the bond offers of the crown, and a moved line), `the_merchant_exit_kinds_survive_a_save` (new kind), `a_nation_with_no_buyer_left_is_passed_over` (now also with houses and crowns on offer), `a_house_lives_on_its_tax_aid_and_capital` (`BondSale` is no income). `BondOffers` literals and one import follow the new fields.

**Correction to report 2:** Task 2 left two tests red, the two marked above. My filter for that task did not include them, so its "all pass" covered only what I ran.

## Checks

- 19 new tests in `investing_types.rs`, run first against stubs: all 19 failed, 15 for the missing feature and 4 on a test helper that could not read the crown purse. In the first run with the code 4 failed on their own set-up; repaired.
- Whole suite, run once: 3,712 run, 3,709 passed, 3 failed, 97 skipped. The three: the write guard and the lender's fee (both in the table and list above), and `every_test_file_is_listed`, which saw a scratch file of mine that is gone.
- After the repairs, the task's tests and those of the touched code, the three among them: 1,261 run, all passed.
- With the new divisor of I4: three new tests in `investing_types.rs`. All three failed before the code, two of them partly on their own set-up, which I repaired. The tests of the touched code: 724 run, all passed. fmt and clippy clean.
- 1 against 8 workers: sample world, 26 weeks, all 80 save sections compared each week, no difference.
- `cargo fmt --check` and clippy with `-D warnings` clean.

## Not checked

- The whole suite was not run a second time after the repairs.
- The full-scale data, and the cost of a week there. `purse_buyers` looks through a nation's nodes for each bond sale.

## For the next tasks

- **Task 5:** `Fiscal.crown_received` leaves out what only comes back (`only_comes_back` in `fiscal.rs`): units given back, bonds sold, bond principal. A new kind of that sort has to join it.
- **Task 5:** the crown's sale can use `UnitDesk::redeem_for`, then `invest::sell_bonds` with `crown_holder`.
- **Task 10:** the share table already pays and values a house as a holder; no code puts one there yet.
- In week 1 of the sample world the towns hold about half the coins they held before Task 2, because houses spend 600 permille of their spending on goods.
- In `a_yearly_tax_is_placed_once_...` a house buys once in the first year and up to twice in later ones: the second purchase places what the year before left over. It never sells.

## After the review

Six points, built on `148f7a44`. For each a test that failed first, for the reason given.

| Point | What the test showed before | Now |
|---|---|---|
| **R1** tax week | In the real order of the week (`agents.private_banks`, then `agents.income_tax`) a house of node 13 with 1,000 units and bonds of 100,000 went into turn 52 and had 1 unit and no bond left before its tax came. | `needs_before_tax` in `investing.rs` is 0 when `turn > 0` in a new year. `needs` is unchanged. Same test at turns 52 and 104: nothing sold, tax in the purse. |
| **R2** order of the houses | Short house with bonds, safe house with coins: 29,250 sold when the safe one had the lower node, 0 the other way. Buyer and seller of units at a fund without coins: 25,000 paid or 0. The fund offered 50,000 or 0 for bonds. | `step` asks `offers_of` once at its start. First pass: houses, then crowns, place. Second pass: houses give back. Both orders give the same figures. |
| **R3** escrow | A house that laid by for a town's request showed an outflow of 2,760; it had spent 799,300. | `is_saved` takes a `Deposit` for savings only when a fund is the payee. |
| **R4** budget | A budget of 400 with 120 in the purse ended in the assertion of `charges.rs`. | `buy_for_house` bounds the budget by the purse. |
| **R5** units | `units_for(i64::MAX, 1)` gave -65,536. | Bounded by `i64::MAX`. |
| **R6** village without a city | `buy_for_house` indexed with -1. | Such a village keeps its own market as its seat (`nodes.core`, as every other place). No other code of the engine gives it a market: `nobles.rs` only names the nation as its lord. |

- `a_yearly_tax_is_placed_once_and_not_sold_back` now pays the tax after the investing and runs for a house of week 0 and one of week 1. The house of week 0 places its first tax in week 13, when a quarter of spending has gone: 49 units instead of 598.
- **What changes with the two passes:** a safe house that still holds units offers for bonds what it had before it gave units back. The coins it gets that week it offers in its next one, 13 weeks later.
- `offers_of` now runs every week at `LATE + 1`, also when no house trades. Before, the first buyer or seller of the week called it.
- Older tests touched: `a_yearly_tax_is_placed_once_...` alone, as said above; its old set-up credited the tax before the investing, which the engine never does.

**Checks:** the nine tests of the six points failed before the code and pass now. Tests of the touched code: 1,142 run, 1,142 passed. fmt and clippy (`-D warnings`) clean. The whole suite is left to the `engine` check, as ordered.

## R7 and the red test of the `engine` check

**R7, a fund offers what it holds.** `offers_of` fixed the funds' offers before the houses traded, and units given back or a right sold to a fund took the coins without the offer. `offer_fund_coins` in `bond_buyer.rs` sets the offers of the funds to their coins if this week's offers are built. `offers_of` uses it, and it runs at the end of `investing::step` and of `PrivateBankSystem`.

| Test, failed first | Before | Now |
|---|---|---|
| `a_state_sells_its_whole_issue_after_a_fund_was_emptied` | 50,000 of 100,000 sold, 50,000 booked as unsold | 100,000 and 0 |
| `a_company_raises_all_it_needs_after_a_fund_was_emptied` | 50,000 of 100,000 | 100,000 |
| `the_funds_offer_what_they_hold_after_the_houses_traded` (was `..._had_before_...`) | offer 50,000, coins 25,000 | 25,000 in both orders of the houses |
| `a_fund_that_took_a_lapsed_right_offers_what_is_left` | offer 1,052,077, coins 702,075 | equal |

For the balancing: what groups, banks and households offer is fixed at `LATE + 1` each week, before the rest of the week's payments. They offer 0.5 % and 2 % of what they can spare, and each part stops at the coins.

**`on_a_dear_exchange_groups_list_their_shares`: the set-up, not the rule.** Measured in the sample world over the first quarter, market 0 held at 1.6 (the second market is the "continent 2" of the order):

| At the quarter's end | Market 0 | Market 1 |
|---|---|---|
| Premium before the last week, divisor before I4 | 1.600 (held) | 1.426, closed at 1.468 |
| Premium before the last week, divisor of I4 | 1.600 (held) | 1.168, closed at 1.173 |
| On offer by the groups | 5,470 shares of 130 facilities, 196 million coins | 5,703 shares of 132 facilities, 170 million (208 before I4) |
| Coins of the funds before the last week | 40 (0 in each of the first eleven weeks) | about 1,250 |
| Sold by groups, divisor before I4 | 0 | **1 share**, 6,740 coins, by one fund |
| Sold by groups, divisor of I4 | 0 | 0, under the line of 1.3 |

- So the test was green for one share sold on the market it does not hold.
- Groups list as the rule says. On market 0 nobody bought units: the expectation is 0 and the premium is not low. In the last week 3,848 coins came in, and the venture took 3,648 of them.
- With 4 million coins in the funds of nation 0 before the last week the groups sell 145 shares for 2.0 million. With the rule off (`share.group_list_premium_permille,0`) they sell none.
- **For the balancing, not a fault I would repair:** a venture (`LATE + 8`) fills up its capital of 2 million before the exchange opens (`LATE + 9`). With 200,000 or 2 million in the funds it took all of it, and the groups sold nothing.
- **Repair:** the test counts market 0 alone, and its funds get their coins in the quarter's last week. With coins all quarter long, facilities short of cash would sell new shares and the count would rise without the rule. For the same reason the test now also asks that a group was paid for shares.
- **Other tests looked through**, by where they set or read a premium, step weeks or count shares: `systems_securities`, `stock_market`, `share_capital`, `player_commands_b`, `private_banks_margin`, `private_banks_ownership`, `systems_credit`. No other one holds one market and reads another; those that need buyers fill the funds themselves. `a_group_short_of_cash_lists_shares_to_households` and the worlds of `listed()` and `short_world()` take the shares there are after 30 weeks: these come from facilities short of cash. With the groups' listing switched off the count is the same in each of the 30 weeks.

**Checks:** the four tests of R7 failed before the code and pass now. `systems_securities`, `stock_market`, `share_capital`, `player_commands_*`, the funds' tests and those of the touched code: 997 run, 997 passed. fmt and clippy (`-D warnings`) clean. The whole suite is left to the `engine` check.

## R8: the funds' offers are no longer stored

R7 set the stored offer again at two places. A fund also pays past the desk when it has sold short (income tax, credit), when a right is sold to it before other rights and when the player redeems units; there the stored offer stayed.

- `Buyer::offer` reads the world: for a fund it is its coins, so `BondOffers.funds` and `offer_fund_coins` are gone with all calls, and paying draws down nothing. `fund_buyers` sorts by the coins. The row in `Buyer::Fund` stays: a sale of shares names the fund's holder by it.
- New test, failed first: `a_fund_offers_no_coins_it_has_paid_out`. A fund pays 50,000 of its coins to households after the week's offers are built. Before, `offered` stayed at 100,000; now it is 50,000, and an issue of 50,000 is sold whole.
- Tests that emptied `offers.funds` empty the funds' coins (`drain_funds` in `tests/common/fiscal.rs`, a part of `drain_buyers`): `fiscal_state` (4), `investing_types`, `player_commands_b`, `invest.rs`. `sell_bonds_like_row_by_row` draws random coins for the funds. `private_banks_ownership`, `investing_types` and `private_banks_fund` ask `offered` or read the coins. `credibility_emergency` and the unit tests of `bond_desk.rs` drop the field.

**Checks** on this head: these tests, 130 run, 130 passed. fmt and clippy (`-D warnings`) clean.

## R11: tests that lean on the coins of a fund

`a_fund_pays_the_households_for_the_shares_it_sold_short` paid 0 instead of 100. **The rule holds, the test leaned on the sample world.** Measured right before the closing (week 52, nation 1):

| | Trade bank's fund | Postal bank's fund |
|---|---|---|
| Coins | 0 | 0 |
| Units, value | 6,075, 1,209,054 coins | 320, 60,028 coins |
| Bonds (face) | 130,350 in 7 rows, all of companies | 100 |
| Shares of facilities | 0 | 0 |
| Shares of ventures (nothing sells these for a fund) | 72 | 4 |

- **Room of the buyers for a resale:** the other fund 0, one company 91, houses of nobles and the crown 0. The least part is 100, so `resale_has_room` is false for each of the seven issuers. Banks have 188,907 on offer, for new issues only. The households hold 24.8 million coins and have 183,786 on offer, but buy shares, not bonds, and the fund has no share they could buy.
- **The fund is not empty for good.** It takes in 500 to 700 coins a week from redeemed bonds and about 170 interest and places them the same week: from week 39 on it closed each week with 0 to 104 coins. Households put 30,000 to 44,000 a week into it from week 13 to 37. In weeks 39 to 41 they took out 83,852, for which it sold bonds to companies for 86,724, and they have put in nothing since.
- **Repair:** the owner of the workshop gives the fund the 100 coins by a transfer, before the money is counted.

**Other tests that rested on a fund's coins or holdings, repaired the same way:**
- `listed_with` (`player_commands_b`, 11 tests): a facility has outside shares only if a fund had coins for a new issue in the first 30 weeks. Where there are none, the households get 20.
- `the_lender_is_paid_a_fee_each_week`: took the facility of which the funds held the most. Now the one with the dearest share; what is lent does not depend on who holds shares.
- `bank_groups_take_no_part_in_ordinary_group_rules`: asks that funds bought a new issue within two years. Now the funds get coins and a company sells a bond first.
- `customer_accounts_are_never_invested`: asks for coins in a fund at a week's end. Now savers put 10,000 into each fund before the check.

Read and left, since they set the coins or holdings themselves or use the world as founded: `share_capital`, `stock_market`, `systems_securities`, `private_banks_events`, `_fund`, `_ownership`, `_term`, `_views`, `credibility_emergency`, `fiscal_state`, `investing_types`, `web_fixtures`, `requests_town`, the unit tests of auctions and regional sales.

**Checks:** the 14 touched tests on `93888710`: 14 run, 14 passed. fmt and clippy (`-D warnings`) clean.

## R12: two blind spots of these tests

- **`listed_facilities`** (`player_commands_b`) leaves out a facility whose shares were consolidated (`outstanding` under `config.facility_shares`). K6 can have made 10 shares of 100 by week 30, and the 20 household shares of `listed_with` would then be more than there are.
- **`customer_accounts_are_never_invested`** and **`bank_groups_take_no_part_in_ordinary_group_rules`** read the week with `turn_records`. The live journal is empty after a quarter's last week, so those weeks were not looked at, and in the others earlier weeks were counted again. The bond sold before the first step is looked at by its own records.

**Checks:** the tests that use `listed` or `listed_with` and the two of the private banks: 14 run, 14 passed, so no quarter's last week breaks a rule. fmt and clippy (`-D warnings`) clean.

## R10: funds that raise a consolidation's costs do not buy from each other

`Desk::consolidate` asks the funds that sold the share short to raise their costs one after the other. Since R8 the coins the first raised were on offer when the second sold.

- `BondOffers.raising` holds the banks of those funds from the first sale to the last; `Buyer::offer` is 0 for a fund in it. It holds no amount, is empty at every other time and is not saved. The other funds of the nation still buy.
- **Shares:** a fund's shares go to groups and households only, never to a fund, so nothing is needed there. `consolidate_shares` of the banks raises nothing from funds.
- New test, failed first: `both_funds_raise_their_costs_in_one_consolidation` in `share_capital.rs`. Both funds of a nation are five shares short, without coins, each with a state bond over twice its cost; one group has a little more on offer than both need. Before, the consolidation returned false; now it goes through in one call, each fund paid the households its cost, and none paid the other.

**Checks:** this test, `a_fund_long_and_short_in_one_facility_consolidates_whole` and the unit tests of `private_banks/invest.rs`: 4 run, 4 passed. fmt and clippy (`-D warnings`) clean.

# Task 3: households, houses and the crown invest by type (I1 to I7)

## Built

- `agents/investing.rs`: `FundMove`, `fund_move`, the holder ids (`house_holder`, `crown_holder`, `holder_house`, `holder_purse`), the week of households, houses and crown purses, and `holders_are_sound` for the load. `fund::step` calls `households`; `PrivateBankSystem` calls `investing::step` right after it.
- `agents/bond_buyer.rs`: `Buyer`, moved out of `bond_desk.rs` (now 1,404 lines), with `House` and `Crown`.
- `FundUnits` finds a holding through an index. The index is rebuilt on load and checked by `funds_are_sound`.
- `AssetMarkets.invest_flow`: filled and used up in the same week, so it is not saved.
- Transfer kind `BondSale` (tag 52).

## Rule to look at: I4 meets a small market value

I4 is built as written, and in the sample world it drives the stock markets hard. From week 0 the premium rises by its weekly bound of 3% almost every week: 1.00 to 1.47 in the first quarter, about 2.0 in week 29. With the flow's weight at 0 it stands at 1.01 and 1.11 in the same weeks.

The cause is the base. `reprice` divides the flow by `market_value`, which counts what households hold **directly** (shares, ventures). It leaves out what they hold through funds. In the sample world that is about 7,000 to 10,000 coins against a weighed flow of 3,000 to 13,000 a week.

Proposal: divide `invest_flow` by the market value plus the value of the continent's funds. A lower `invest.flow_weight_permille` also works, but only for one size of world. I changed neither. The full-scale data were not looked at.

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
| `share_income_is_taxed_at_the_year_end` | the premium is already 2.0 in week 30, so setting it to 2 made no gain | set to 4 |
| `forced_buy_back_is_lent_by_the_margin_bank` | same: 4 was no longer far enough above the sale price | premium set to 1 before the sale |
| `a_week_without_a_clearing_has_no_shortage` | **Task 2**: houses pay less in wages, so the towns had too little to wish for anything | towns given coins |
| `a_full_fund_stops_with_the_same_sales` | **Task 2**: same, no household could buy a borrowed share | households given coins |
| `the_lender_is_paid_a_fee_each_week` | share price 1,242,698 at a premium of 1.9; the deposit did not cover the margin | larger deposit |

Not a set-up: `cash_fields_have_no_direct_runtime_writes` (its list of lines that are no coins: the bond offers of the crown, and a moved line), `the_merchant_exit_kinds_survive_a_save` (new kind), `a_nation_with_no_buyer_left_is_passed_over` (now also with houses and crowns on offer), `a_house_lives_on_its_tax_aid_and_capital` (`BondSale` is no income). `BondOffers` literals and one import follow the new fields.

**Correction to report 2:** Task 2 left two tests red, the two marked above. My filter for that task did not include them, so its "all pass" covered only what I ran.

## Checks

- 19 new tests in `investing_types.rs`, run first against stubs: all 19 failed, 15 for the missing feature and 4 on a test helper that could not read the crown purse. In the first run with the code 4 failed on their own set-up; repaired.
- Whole suite, run once: 3,712 run, 3,709 passed, 3 failed, 97 skipped. The three: the write guard and the lender's fee (both in the table and list above), and `every_test_file_is_listed`, which saw a scratch file of mine that is gone.
- After the repairs, the task's tests and those of the touched code, the three among them: 1,261 run, all passed.
- 1 against 8 workers: sample world, 26 weeks, all 80 save sections compared each week, no difference.
- `cargo fmt --check` and clippy with `-D warnings` clean.

## Not checked

- The whole suite was not run a second time after the repairs.
- The full-scale data, and the cost of a week there. `purse_buyers` looks through a nation's nodes for each bond sale.

## For the next tasks

- **Task 5:** `Fiscal.crown_received` counts every payment into the crown purse. Units given back and bond principal would count as income there unless their kinds are left out.
- **Task 5:** the crown's sale can use `UnitDesk::redeem_for`, then `invest::sell_bonds` with `crown_holder`.
- **Task 10:** the share table already pays and values a house as a holder; no code puts one there yet.
- In week 1 of the sample world the towns hold about half the coins they held before Task 2, because houses spend 600 permille of their spending on goods.
- In `a_yearly_tax_is_placed_once_...` a house buys once in the first year and up to twice in later ones: the second purchase places what the year before left over. It never sells.

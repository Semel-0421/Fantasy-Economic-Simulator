# Task R10: Collection (DC3 to DC5, DC8)

## Please look at these first

1. **Where the cut stands.** First the due, bounded by the purse as before; then the cut; then the shares of the king, the city, the village and the state; then the relief of the house (Task 8), on its cut share. A due of 1,000 at a figure of 1,000: 500, split 50 / 100 / 350; with two steps of relief the city takes 50, and the payer pays 450.
2. **The company tax fixes its part once a quarter, and saves it.** A live reading could not agree: the settlement runs at the opening of the next quarter, after the figure has moved, and headquarters can move in any week. So the ledger keeps the part by quarter and tax period, taken in the first week with books, of the city where the headquarters stand then. The advances, the settlement and the forecast of what is owed (`pending_assessment`) read it through one function. A company that moves to another nation opens a new period and gets a new part.
   This adds a list at the end of the section `agents.contracts`: **version 17; 15 and 16 are still read**. An open quarter of an older save has no part and pays whole.
3. **Forecasts still use the full rate**: the demand in the markets (`economy/markets.rs`), the offers of agencies (`agency/offer.rs`), the opening (`opportunities.rs`) and the expected profit of a company. They are not in the plan's files. In a discontent city they expect more tax than is taken. Proposal: leave it for balancing, or one task that puts them on `collected_at`.
4. **Left whole, since DC4 does not name them:** the tax on severance awards (new ones and debts) and the player's yearly tax on share income, which is taken by nation and has no city.

## Built

- `discontent.rs`: `TaxPart`, the part of a tax that is collected, in millionths. `collected` and `collected_at` go through it, so the formula stands once. A world without the figures collects whole.
- `nobles.rs`: `collect_tax(world, services, node, payer, due)` and `collect_allotted_tax(…, state_permille)` cut at their start. That covers households, facilities, merchants and the wholesalers' company tax; what a wholesaler keeps goes to the households of its market with the rest of its gain.
- `purses_systems.rs`: `luxury_tax` takes the world and cuts the due, before `apportion_tax`. Shop and order share it.
- `tax/weekly.rs`: `fix_parts`, `CompanyTaxLedger::collected`. What is not collected counts as profit after tax. `settle_weekly_company_tax` takes the regional rules.
- Nothing uncollected leaves a debt, interest or a note.

## Tests

New: `tests/tax_collection.rs` (5), `tax/weekly/collection_tests.rs` (4), one in `requests/tax_tests.rs`: the seven of the plan, and `a_company_that_moves_pays_the_quarter_by_its_old_city`, `a_company_in_a_village_that_is_not_free_pays_whole`, `an_older_save_pays_its_open_quarter_whole`. With the cuts switched off seven failed; the two that pay whole and the one of the money rules are green either way by their nature.
`money_rules_do_not_read_the_figure` plays the first quarter of a year in which a nation debases, mints and pays interest, with the money systems alone, and compares the saves.

| Older test | Change |
|---|---|
| `lord_relief`, `start_money`, `systems_finance_b` | new arguments of `collect_tax` |
| `systems_finance_b::income_tax_takes_ten_percent_…` | sets the figures to 0: it leaned on the sample's year |
| `contracts_tests::the_section_round_trips_both_books`, helper `before_late_weeks` | version 17 and its list |
| `claim_tests`, `facility_regime_tests`, `weekly/tests.rs` | new argument of the weekly settlement |

## Checks

- The new and changed tests with the suites of the files they stand in, last run: 130 run, 130 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the whole suite, `web_fixtures`, the client.

## Older tests that may turn red

Tests that state an exact tax after the first quarter, or that pin the version or the bytes of the contracts: `houses_consume`, `wholesaler_types`, `systems_purses`, `fiscal_service`, `save_continuation`, `web_fixtures`.

## For R11

A house now gets less tax from a discontent place; what it got is in the journal as `Tax` and `CompanyTax` to its purse.

# Repair of R10: what a flow weighs a unit by

**The fault.** `flow_requests.rs::source_at` took the tax of one unit, rounded for itself; `take_goods` pays the tax of the lot. The example of the lead (rate 100 permille, figure 410, reward 1,034, price 952, a hundred units) ended the program with `min > max` in `freight_margin`: one unit 81, the lot 8,221. It is 8,221 and not 8,220, since the due is rounded to the nearest coin and not down.

**The rule now.** `Request::tax_of_unit` asks the same `luxury_tax` for eight times the open units and rounds the part of a unit up. The three roundings of a tax take less than three coins off a lot, and one of them adds at most half a coin, so no lot of the open units bears more a unit than that. No second formula; the payment is unchanged. In the example a unit is weighed at 83, so the source at 952 is left and one at 950 is taken.

A flow now counts up to two coins a unit more than before for a luxury of households. Necessities and orders of workshops pay no tax and are weighed as before.

**Tests.** `order_tax::a_flow_weighs_a_unit_by_the_tax_of_a_lot`: the example, red with the panic before; at 950 the lot pays 95,000 to the source, 8,221 tax, 179 to wage and carrier, and the coins stay. `tax_tests::no_lot_bears_more_than_a_unit_is_weighed_by`: six figures, 119 rewards, every lot from 1 to 150 units. `order_tax`, `tax_tests`, `requests_aggregate`: 23 run, 23 passed; fmt and clippy clean.

**Other places looked at.** None weighs a unit and pays a lot in a way that can fall below nothing:

| Place | Why not |
|---|---|
| `settle::pay_seller` (makers, player), `DetailedJob::pay_seller` (merchants, loads that arrive) | the seller gets the coins less the tax of the same lot; nothing else is owed out of them |
| `job_requests.rs::weigh_source` | weighs a lot by the reward before tax, as decided; the merchant buys with its own cash |
| `purses_systems.rs::settle_spending`, `apportion_tax` | the tax is bounded by what was paid and taken out of the seller's price |
| `economy/markets.rs`, `agency/offer.rs`, `opening/opportunities.rs` | forecasts at the full rate; no payment follows their sum |
| `flow_job.rs` (the ordinary flow) | pays no luxury tax |

**A limit.** The bound holds for the account as it stands when the source is weighed. Were a house to pay into an order for a luxury, every lot taken in the same week would round the two parts anew, and after about ten small carriers a lot could bear a coin more. A house adds only for necessities, which pay no tax, so this cannot happen today.

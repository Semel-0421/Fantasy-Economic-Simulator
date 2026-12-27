# M3 step 2.2: the silver unit move

Sections 1 to 6 are the inventory, written before the move; sections 7 to 15 are the result. The lead's answers of 12-24 settle section 6: this step changes the unit, not the behaviour, so every floor of one coin is 100 silver now.

**Result in short:** the full suite has no timeout any more; only the known grain bound fails (section 14). All amounts of data, defaults and constants are ×100, every floor that acts as a rule is 100 behind its own name, `mul_int_raw` no longer carries money. Two rules of one coin were missing in the inventory (section 7). One thing does differ from before and cannot be avoided: amounts under one gold are no longer rounded away, above all in the weekly price step (section 11).

Rule texts: decision log 2026-12-23 ("The engine counts in silver pieces, 1 gold = 100 silver"), join checklist 2026-12-24 section 2, and the document both rest on, `Docs/superpowers/specs/2026-12-22-statistics-and-forecast-formulas-design.md` rule 3 of section 1, Q1, and section 12 (marked there as the lead's proposal).

**Unit today, everywhere:** one coin (= 1 gold). The engine has no conversion from gold to silver: no constant, no reader and no view divides or multiplies by 100 for the unit. "The engine already counts in silver" (checklist) is therefore true only as a rule, not in code: its amounts are bare whole coins, and the data decides what a coin is. So there is no conversion to remove, and nothing can be scaled twice; the move is the data, the config defaults and the money constants below. **Unit after:** one silver piece.

## 1. Data files

`data/free` and `data/fullscale`; the two hold the same `goods`, `facilities`, `recipes`, `eras`, `market_profiles`, `specialties`, `harvest`, `history_events` and `food_groups`.

| File, column | What it is | Verdict |
|---|---|---|
| `goods.csv` `base_price` | coins a unit, mid grade | moves ×100 |
| `goods.csv` `base_demand`, `weight`, `size`, `home_output`, `spoil_permille`, `era` | quantities, ratios | stays |
| `map_routes.csv` `cost_per_unit`, `base_fee` (free only; fullscale has no such column, so 0) | coins a unit, coins a trip | moves ×100 |
| `map_routes.csv` `travel_turns` | weeks | stays |
| `map_nodes.csv` `tariff_permille`, `specialty_surcharge_permille`, `danger_permille`, population | ratios, people | stays |
| `eras.csv` `income_permille`, `population_permille` | multipliers of the config's income and population, not coins | stays |
| `events.csv` `mul_permille`, `history_events.csv` `multiplier_permille` | multipliers | stays |
| `recipes.csv`, `facilities.csv`, `market_profiles.csv`, `specialties.csv`, `harvest.csv`, `food_groups.csv`, `map_tiles.csv` | no money | stays |
| `Assets/StreamingAssets/Data/*` | Unity's frozen copy, read by nothing (`data/README.md`) | stays |

### Scenarios (`data/scenarios/*.ron`)

| Field | Verdict |
|---|---|
| `start_coins` (500, 10000, 30000), `opening_buyer_hold.coins` (160) | moves ×100 |
| `NetProfit(n)` goals (1, 1000; 500, 1000; 1, 3000) | moves ×100 |
| `OfferContract.reward` (1600), `CompanyOrders.coins` (6000), `Dividend.per_share` (10) | moves ×100 |
| `quantity`, `percent`, `loss_permille`, weeks, `starting_stock.units` | stays |
| `intro` and `text` strings that name amounts ("500 coins", "about 130 coins each", "300 coins") | not touched (text shown to a player); see section 5 |

## 2. Config keys

"File" is the value in `config.csv`, "default" the value in `fes-data/src/config/defaults.rs` or the group's own file. Both move.

| Key | File | Default | Verdict |
|---|---|---|---|
| `player.start_cash` | 500 | 500 | moves ×100 |
| `households.{level}.income_permille` | 300, 300, 300, 500, 2000 | same | moves ×100: thousandths of a coin a head and week, an amount in spite of its name |
| `labor.weekly_wage` | 2 | 2 | moves ×100 |
| `merchants.{level}.upkeep` | – | 50, 40, 30, 20, 10 | moves ×100 |
| `merchants.class{k}.start_cash` | – | 9500, 1800, 100 | moves ×100 |
| `facility.{tier}.start_cash` / `.upkeep` / `.value` | – | 500, 2000, 1000 / 50, 100, 50 / 3000, 8000, 5000 | moves ×100 |
| `land.{level}.value` | 1500, 500 | 2000 ×3, 1500, 500 | moves ×100 |
| `groups.{kind}.start_cash` | – | 20000, 2000, 50000, 1000 | moves ×100 |
| `groups.relocation.fixed_cost`, `.band_{n}_weekly_cap` | 50; 1500, 3000, 6000 | same | moves ×100 |
| `state.farmland_cost`, `.mine_cost`, `.harbor_cost`, `.highway_cost_per_turn` | – | 5000, 8000, 10000, 1000 | moves ×100 |
| `state.defense_safety_cost_per_route` | – | 15000 | moves ×100 |
| `policy.influence_per_job` | – | 50 | moves ×100: added to a group's assets in coins (`policy_system.rs:361`), so a job must keep its weight against them |
| `danger.value_scale` | – | 2000 | moves ×100: the cargo value that doubles the danger |
| `guard.base_cost` | – | 10 | moves ×100 |
| `passage.base_fee`, `passage.per_unit` | – | 20, 2 | moves ×100 |
| `ship.price` | – | 5000 | moves ×100 |
| `road.upkeep`, `road.build_cost_per_turn` | – | 5, 300 | moves ×100 |
| `trail.charge.{terrain}` | – | 1, 1, 2, 2, 4, 1, 0 | moves ×100: coins a unit |
| `guild.fee` | – | 200 | moves ×100 |
| `license.international_price`, `.intercontinental_price` | 300, 1500 | same | moves ×100 |
| `venture.capital` | 20000 | 20000 | moves ×100 |
| `short.licence_fee`, `short.licence_deposit` | 1000, 5000 | same | moves ×100 |
| `bills.guarantee_required_face` | 1000 | 1000 | moves ×100 |
| `post.postage_per_1000_people`, `post.postage_per_unit` | 2, 1 | same | moves ×100 |
| `currency.coin_supply` | 50000000 (fullscale) | 5000000 | moves ×100: 5·10⁹ a continent, far under `COIN_LIMIT` 2⁵⁰ |
| `coinage.coins_per_solith`, `coinage.coins_per_argen` | – | 100, 80 | moves ×100 (named in section 12): 10000 and 8000, under `PAR_LIMIT` 2²² |
| `price.min` | – | 1 | **unclear: question 1** |

Keys that look like money and are not; all stay:

| Key | Why |
|---|---|
| every other `*_permille`, `land.rent_ppm`, `license.price_permille` (a multiple of a good's base price), `trail.min_cost_per_unit` (a share of the cheapest road's charge) | ratios |
| `merchants.judge_coin_units` (5, 20) | goods units: "traders cannot pay for 20 units" |
| `merchants.vehicle{k}.cash_times`, `credit.bond_group_keep_times`, `merchants.capital_ceiling`, `merchants.loss_limit` | multiples of a price or of working cash |
| `state.trade_score_permille`, `state.road_score_permille` | scores against permille shares |
| `facility.shares`, `venture.shares`, `bank.shares`, `short.max_lent_shares`, `share.regroup_ratio` | counts, a ratio |
| `contract.min_stock`, `investment.min_plan_permille` | units, a share |
| `migration.jobs_per_facility_level`, `policy.jobs_per_*` | people |
| `currency.k_permille`, `currency.standard_fineness_permille`, `mint.*`, `mining.*`, `treasure.*` | growth, fineness, shares |
| every `*_weeks`, `*_years` | time |
| `statistics.*`, `news.*`, `seasons.*`, `request.*`, `aid.*`, `credibility.*`, `emergency.*`, `debasement.*`, `hoard.*`, `recoin.*`, `fiscal.*` | ratios and time |

## 3. Constants in code

| Where | Value | Verdict |
|---|---|---|
| `agents/private_banks/fund.rs:57`, `:58`, `:249` last year's value, first price and worth with no units out, of a fund unit | 1 coin (`Fx::ONE_RAW`) | moves ×100: a price; left at 1 a buyer would get a hundred times the units |
| `fes-data/config/mod.rs` `COIN_LIMIT` 2⁵⁰, `PAR_LIMIT` 2²²; `economy/coinage.rs` `METAL_LIMIT` 2⁴⁰ | overflow limits | stays: they protect `i64` products, whatever the unit. Room left: a continent holds up to 1.1·10¹³ gold |
| `fes-data/map.rs` `MOST_ROUTE_CHARGE` 1,000,000 | overflow limit of a raw `Fx` charge | stays, for the same reason. It is now 10,000 gold a unit; the data's highest charge after the move is 2,000 (base fee, free) |
| `carriage/quote/prospect.rs:20` `PROSPECT_CASH_CAP` 2⁴⁰ | stands for "enough cash" | stays |
| `stats/price_index.rs`, `stats/series/shares.rs`, `stats/macro_accounts/money.rs` base 10,000 | price index base | stays |
| coin ledger rows (`Coinage.ledger_coins`, hoards) | coins in the unit of account; they follow the supply and the pars | no constant; move with them |
| fine metal (`Coinage.bullion`, `carry`), fineness | metal quantity, ratio | stays |

### `Fx::mul_int_raw` saturates: must be handled with the move

`Fx::mul_int_raw(value, raw)` returns the largest value (1.4·10¹⁴) when either factor is above 2³¹. Many callers pass a **money amount a unit as raw `Fx`** (a margin, a carriage charge). 2³¹ raw is 32,767 of the unit of account:

- today 32,767 gold a unit, never reached;
- after the move 327 gold a unit, which today's goods reach: mid solith jewellery has the base price 860, its best grade 3,010.

A trip with a margin over 327 gold a unit would read as a profit of 1.4·10¹⁴ and beat every other. Money totals pass the same function; there the bound becomes 21.5 million gold. So the money callers take the exact product. `Fx::mul_int_raw` itself keeps its behaviour, which the recorded C# vectors pin (`fes-core/tests/fx_vectors.rs`).

## 4. Rounding rules in the old unit

Verdicts follow in the final report (section 12: "a floor of one coin becomes a floor of one silver piece and is 100 times weaker, so each is decided one by one"). Until the lead decides otherwise the code of each stays, and it is named here.

| Rule | Where |
|---|---|
| the weekly pull of a price to its anchor is at least 1 | `economy/pricing/reprice.rs:82` |
| the lowest price (`price.min`) | `economy/pricing/reprice.rs:92` |
| a price of 1 or less gets no wholesale bid | `economy/markets.rs:210`, `markets/bid_pass.rs:148`, `agents/merchants/system.rs:611`, `demand_forecast/bid_pass.rs:474` |
| a good's grade price, a cell's first price, an anchor: at least 1 | `fes-data/database.rs:330`, `economy/layout.rs:162`, `pricing/demand.rs:196`, `pricing/fresh.rs:212` |
| a request's start premium and weekly rise: at least 1 | `agents/requests/post.rs:189`, `:288`, `requests/town.rs:309` |
| an aid's reward stays 1 under its gain | `agents/requests/post.rs:233`, `production/job/lack.rs:26` |
| a charge is never free: at least 1 | `world/routes.rs:71`, `world/trails.rs:93-102` |
| weekly principal of a bond: at least 1 | `agents/credit_system.rs:513`, `agents/debt_service.rs:163`, `economy/fiscal_math.rs:38` |
| a gap in a bond sale under one coin a buyer is no lack of buyers | `agents/credit_system.rs:240` |
| a debt or an exchange never costs 0 | `intermediation/creditor_payment.rs:126`, `agents/trade_place.rs:85` |
| plot, share, venture and fund prices: at least 1 | `agents/asset_prices.rs:128`, `:230`, `:242`, `:253`, `agents/ventures.rs:47` |
| the hoard fee and the money changer's price round up | `economy/credibility_math.rs:161` |
| postage in whole coins, the rest carried to the next place | `agents/private_banks/postal.rs:139` |
| land rent divides the yearly income by 1,000,000 before it multiplies | `agents/asset_prices.rs:98` |

## 5. Shown to a player, not touched (web fit after M3)

- Scenario texts name gold amounts, and `{reward}` and `{paid}` are filled with the engine's number.
- `web/src/ui/finance.ts:31` rounds bonds to whole hundreds of coins, with the start value 100.
- Every view field that holds coins, and prices as raw `Fx`, need the gold and silver form.

## 6. Questions for the lead

1. **`price.min` = 1.** Section 12 gives two answers: "thresholds in coins" move ×100, and a "rounding floor" of one coin becomes one silver piece unless decided otherwise. At 100 a price stops at 1 gold as today; at 1 the cheapest good (`produce`, base 6 gold) may fall to a six-hundredth of its base. It stays 1 until decided.

---

# Result

Base `974f2e6e`.

## 7. Floors: 100 now, each behind its own name

`price.min` is the config key (default 100). The others are constants of the new file `fes-data/src/money.rs`, so that balancing can move each alone.

| Name | Rule | Used in |
|---|---|---|
| `price.min` | the lowest market price | `economy/pricing/reprice.rs` |
| `LEAST_PRICE_PULL` | the weekly pull of a price to its anchor | `economy/pricing/reprice.rs` |
| `MOST_PRICE_WITHOUT_BID` | a price of this or less gets no wholesale bid | `economy/markets.rs`, `markets/bid_pass.rs`, `merchants/system.rs`, `demand_forecast/bid_pass.rs` |
| **`LEAST_DEALER_MARGIN`** | a dealer bids at least this much under the resale price | `economy/markets.rs` (`dealer_offer`, both band searches) |
| `LEAST_GOOD_PRICE` | a grade's price, a cell's first price | `fes-data/database.rs`, `economy/layout.rs` |
| `LEAST_ANCHOR` | the anchor a demand curve is read at | `pricing/demand.rs`, `pricing/fresh.rs` |
| `LEAST_SUPPLY_MARKUP` | what a supply contract pays over the price at its source | `contract_system/signing.rs` |
| `LEAST_REQUEST_PREMIUM`, `LEAST_REQUEST_RISE` | a request's start premium and weekly rise | `requests/post.rs`, `requests/town.rs` |
| `LEAST_AID_GAIN` | an aid's reward stays this much under its gain | `requests/post.rs` |
| `LEAST_ROUTE_CHARGE`, `LEAST_TRAIL_CHARGE` | a charge is never free | `world/routes.rs`, `world/trails.rs` |
| `LEAST_COMPANY_PRINCIPAL`, `LEAST_STATE_PRINCIPAL` | the weekly principal of a bond | `credit_system.rs`, `debt_service.rs`, `economy/fiscal_math.rs` |
| `LEAST_BOND_GAP` | a smaller gap a buyer is no lack of buyers | `credit_system.rs` |
| `LEAST_DEBT_COST`, `LEAST_EXCHANGE_COST` | a debt or an exchange never costs 0. A debt of fewer than 100 silver costs at most as many coins as it has units | `intermediation/creditor_payment.rs`, `trade_place.rs` |
| `LEAST_LAND_PRICE`, `LEAST_SHARE_PRICE`, `LEAST_VENTURE_PRICE` | the lowest price of a plot, a share, a venture's share | `asset_prices.rs`, `ventures.rs` |
| `FIRST_FUND_UNIT_PRICE` | the first price of a fund unit | `private_banks/fund.rs` |
| **`LEAST_CUSTODY_FLIGHT`** | what a group takes a week out of the custody of a nation behind on its bill | `economy/credibility_math.rs` |

**`price.min`:** neither `config.csv` lists the key, so both worlds take the default, 100 (`fes-data/src/config/defaults.rs:475`). **No gold value is left in the data:** every money key of the table in section 2 was compared line by line with `519bb1f2` (`comm -12` of the old lines and the new file, both worlds: no line in common), and every changed cell of `config.csv`, `goods.csv` and `map_routes.csv` is exactly ×100 (a script over all rows). The search did find gold amounts in the example of `data/scenarios/README.md`; they are silver now.

The two in bold were **not in the inventory**; the tests found them. Left at one coin, a dealer's least margin would have fallen from 1 gold to 1 silver, and a group would have drawn 1 silver a week instead of 1 gold.

## 8. Rounding rules that stay as code

**Finer by itself** (a guard or a rounding direction; the only change is that the step is 1 silver in place of 1 gold):

| Rule | Where |
|---|---|
| the weekly price step rounds to whole coins | `pricing/reprice.rs`. The largest effect of the move, see section 11 |
| a grade's price and a cell's first price round to whole coins | `fes-data/database.rs`, `economy/layout.rs` |
| the hoard fee rounds up | `credibility_math.rs` `hoard_fee` |
| postage in whole coins, the rest carried on | `private_banks/postal.rs` |
| land rent divides the yearly income by 1,000,000 before it multiplies | `asset_prices.rs:98`: the income lost to the division is 100 times smaller |
| a request's bond, premium and rise, and the sales commission, round up | `requests/lots.rs` `bond_for`, `requests/post.rs`, `markets.rs` |
| weekly instalments round up | `bank_npc.rs:104`, `commands/bank.rs:279`, `shorts.rs:438` |
| overdue interest a held bond, rounded up | `bond_desk.rs:370` |
| the last step of a search for a price or an offer | `expected_profit.rs`, `intermediation/agency/offer.rs:664` |
| a facility's input bid stays under the value of its output | `production/job/lack.rs` `guard_cap`: the `- 1` is the whole-number form of "less than", not a margin |

**Stays 1, no effect** (a guard against a division by 0; the amount is never that small): `state_projects.rs:401`, `job_search.rs:462`, `job_requests.rs:202`, `contract_system/supply_week.rs:211` and `:227`, `defense.rs:79`, `stats/fraud.rs:144`, `share_capital/companies.rs:364` and `:776`, `private_banks/fund.rs:386`, `:423` and `:558`, `fund_shorts.rs:136`.

No floor had to be left as "stays 1, differs from before".

## 9. Products that saturated

`Fx::mul_int_raw` keeps its behaviour. The new `Fx::mul_int_clamped` takes the exact product and holds it within the range of an amount. Every caller that passes money takes it now, 84 of them:

`merchants/`: `job_trip`, `job_search`, `job_requests`, `flow_job`, `flow_job/imports`, `job_carry`, `job_sales`, `job_coins`, `job_bids`, `job_beyond`, `flow_requests`, `job_facility`, `job_freight/payments`, `aggregate/carriage`. `intermediation/`: `carriage`, `carriage/quote`. `production/`: `job`, `job/output`, `job/crop`, `upkeep`. `demand_forecast`, `demand_forecast/bid_pass`, `asset_prices`, `requests/post`, `purses_systems`, `nobles`, `stats/aggregate`, `economy/household_cash`, `economy/pricing/mod`.

The other callers in production code pass quantities, capacities or shares and keep `mul_int_raw`.

Test: `trail_search_tests::a_dear_load_is_worth_its_whole_margin` (best solith jewellery). With `mul_int_raw` the trip reads as a profit of 140,737,488,348,065; with the exact product the profit is the margin less the way.

**Other paths 100 times closer to a bound**

| Path | Room after the move |
|---|---|
| three products of units and price in `i32` that wrapped (`production/job/output.rs`, `production/job.rs`, `investment.rs`) | **were too near; widened to `i64`** |
| a price in `i32` | 21.47 million gold a unit |
| raw `Fx` of a price (2³¹ raw) | 327 gold a unit: only `mul_int_raw` read it so |
| quantity times price in `i64` | wide where the product is itself an amount. **This row said "wide" for all and was wrong**: a product of two amounts, or of an amount and a raw, is not. See "Review of step 2" |
| `COIN_LIMIT` 2⁵⁰ | 1.1·10¹³ gold a continent; the fullscale start holds 5·10⁷ |
| `PAR_LIMIT` 2²² | the pars are 10,000 and 8,000 |
| `MOST_ROUTE_CHARGE` 1,000,000 | 10,000 gold; the dearest charge of the data is 20 gold |
| `bond_desk.rs:566`, a share of a nation's bond offers in `i64` | was the nearest bound (30 million gold offered in one nation); **widened to `i128`** (`3ff638c0`). Test: `bond_desk::tests::a_wide_bond_issue_is_split_by_the_offers`, 50 million gold sold over offers of 100 million; before the change it stopped with an overflow |

## 10. Saves

A save from before the move is refused, not read wrongly: `Simulation::load` compares the hash of the data and the config, and both changed (test `old_save::current_save_with_a_different_data_hash_is_refused`). No section version had to rise.

## 11. Before and after

A temporary example (not committed) wrote every figure of a run on the free data: 27 weeks, six seeds, `519bb1f2` against this tree. Money after the move is divided by 100; the columns after the first are ratios to the value before.

**Not every figure is ×100 within rounding.** In week 0 of seed 1, 217 of 223 money figures differ and 3 of 857 quantities; the runs then take different paths. The cause is the old rounding, not a floor or a missed amount:

- **The weekly price step.** Before, a move of less than half a gold a week was rounded to 0, so the price of a cheap good stuck where it was. After the 20 weeks of prehistory the cheapest goods read 0.42 to 0.76 of their old price sum (good 16: 3.2 gold a cell before, 1.36 now), others up to 1.21; all prices together 1.003.
- **Proof:** with grade prices, first prices and the weekly step rounded to whole gold again, and nothing else changed, the price sums of the five goods that moved most are the old ones exactly. The third column of the table holds that run (taken before the two late constants of section 7 were added; the second column is the final code).
- **Payments under one gold** used to round to 0 and are made now: interest ×5.0 in number, bond issues ×6.6, exchange fees ×2.6, redemptions ×2.3, wages ×1.6, repayments ×1.5, transfers ×1.3. The sums hardly move (next table). Company tax is paid less often (×0.70), which the old price rounding explains.

The large stocks hold: coins, money total, population, facilities and prices within 1 percent, merchants' cash within 1, facilities' cash within 3. Money paid for goods is 7 percent lower with 3 percent more units sold, from the cheaper cheap goods. Figures with a wide spread (bonds, loans, seizures, claims) rest on a few payments and say little.

**Count and sum.** "Payments so far, X" is the **number** of payments of kind X, "paid so far, X" the **sum** paid, both over the 27 weeks, mean of six seeds. The journal of the two weeks that close a quarter is archived before it can be read, so 25 weeks are counted, in both builds:

| Kind | Number before → after | | Sum before → after, gold | |
|---|---|---|---|---|
| Wage | 37,156 → 58,173 | ×1.566 | 795,434 → 806,895 | ×1.014 |
| Repay | 928 → 1,402 | ×1.511 | 10,232 → 11,604 | ×1.134 |
| Interest | 61 → 304 | ×4.995 | 123 → 194 | ×1.578 |
| FxFee | 63 → 164 | ×2.620 | 87 → 103 | ×1.187 |
| Transfer | 470 → 629 | ×1.337 | 273,763 → 255,320 | ×0.933 |

**Wage: the number of rows moved, not the wage bill.** Half of the wages of a village's facilities go to all places of the nation, each by its weight (`labor.village_wage_away_permille`, `production/upkeep.rs` `settle_wages`). A share under one gold rounded to 0 and made no payment, and the whole remainder went to the first place in the nation's list. Now every place gets its share.

| Payer → households of | Payments before → after | Sum before → after, gold | A head and week before → after, silver |
|---|---|---|---|
| facility → its own place | 7,932 → 9,770 | 357,200 → 368,146 | 2.00 → 2.06 |
| facility → first place of the nation | 6,085 → 6,667 | 32,080 → 12,858 (×0.40) | 1.70 → 0.68 |
| facility → other cities of the nation | 7,592 → 10,000 | 21,563 → 26,619 (×1.23) | 0.49 → 0.60 |
| facility → other villages of the nation | 13,808 → 30,000 | 14,709 → 28,181 (×1.92) | 0.13 → 0.24 |
| nobles → households | 1,400 → 1,400 | 367,850 → 369,171 | 2.06 → 2.07 |
| state, merchants → households | 339 → 336 | 2,027 → 1,919 | 0.02 → 0.02 |

- No household account is newly paid: the same 28 places receive wages in the same weeks before and after. New is that each village facility pays every one of them, where before only the shares of a gold or more arrived. The other villages and cities gain what the first place had too much.
- The wage bill of the facilities: 425,552 → 435,804 gold (×1.024). Wages owed and not paid: 1,436 → 1,257 gold. The weekly wages of the companies (`WeeklyWage`): 5,361 → 5,403 gold (×1.008).
- Households together get 4.12 → 4.18 silver a head and week from `Wage`.

Week 27, mean of six seeds, money in gold:

| Figure | Before | After | After, old price rounding put back | Spread of the seeds before |
|---|---|---|---|---|
| bonds face | 10,585 | 0.860 | 0.748 | ±1.20 |
| coin supply | 9,236,821 | 1.000 | 1.000 | ±0.01 |
| facility cash | 1,708,017 | 0.977 | 0.991 | ±0.12 |
| income per head raw, sum | 1,669,343 | 1.000 | 1.000 | ±0.00 |
| loans owed | 2,254 | 1.414 | 1.391 | ±0.35 |
| merchant cash | 504,624 | 1.003 | 0.968 | ±0.04 |
| money total | 8,967,885 | 1.000 | 1.000 | ±0.01 |
| national bank reserve | 1,524,737 | 0.996 | 0.996 | ±0.01 |
| paid so far, BondIssue | 7,978 | 0.769 | 0.709 | ±1.55 |
| paid so far, BondRedeem | 272 | 1.513 | 1.226 | ±1.33 |
| paid so far, Claim | 2,735 | 0.804 | 0.583 | ±1.00 |
| paid so far, CollateralSeizure | 176 | 1.173 | 1.083 | ±0.82 |
| paid so far, CompanyTax | 64,241 | 0.951 | 0.955 | ±0.07 |
| paid so far, CompanyTaxRefund | 10,981 | 1.038 | 1.022 | ±0.28 |
| paid so far, Construction | 253,043 | 1.082 | 1.082 | ±0.13 |
| paid so far, CrownGrant | 19,379 | 0.994 | 0.992 | ±0.03 |
| paid so far, Deposit | 1,908,774 | 1.002 | 1.000 | ±0.13 |
| paid so far, Dividend | 444,952 | 1.015 | 0.970 | ±0.16 |
| paid so far, EscortFee | 21,208 | 0.989 | 0.970 | ±0.05 |
| paid so far, EstateRecovery | 4,780 | 0.806 | 0.819 | ±0.99 |
| paid so far, Fee | 155,463 | 1.007 | 1.012 | ±0.03 |
| paid so far, FxFee | 87 | 1.187 | 1.296 | ±1.16 |
| paid so far, Interest | 123 | 1.578 | 1.233 | ±1.34 |
| paid so far, InternalFunding | 59,891 | 0.985 | 0.852 | ±0.23 |
| paid so far, Loan | 42,653 | 1.025 | 1.030 | ±0.05 |
| paid so far, LobbyFee | 27,319 | 1.045 | 1.039 | ±0.17 |
| paid so far, MetalPurchase | 4,582 | 0.968 | 0.901 | ±1.44 |
| paid so far, Mint | 268,937 | 1.000 | 1.000 | ±0.01 |
| paid so far, PartnerDistribution | 324,750 | 0.960 | 0.961 | ±0.08 |
| paid so far, Premium | 11,029 | 0.855 | 0.910 | ±0.30 |
| paid so far, ProfitShare | 417,844 | 0.964 | 0.966 | ±0.10 |
| paid so far, Purchase | 2,081,798 | 0.933 | 0.992 | ±0.05 |
| paid so far, Repay | 10,232 | 1.134 | 1.117 | ±0.16 |
| paid so far, RoadToll | 3,222 | 1.160 | 1.322 | ±0.72 |
| paid so far, RouteFee | 26,436 | 1.053 | 0.983 | ±0.11 |
| paid so far, Seeding | 36,250 | 1.120 | 1.090 | ±0.13 |
| paid so far, Seizure | 470 | 2.906 | 1.678 | ±1.55 |
| paid so far, ShareIssue | 39,010 | 0.928 | 0.632 | ±0.93 |
| paid so far, ShipperToll | 34,864 | 0.931 | 0.968 | ±0.07 |
| paid so far, StolenCash | 74,043 | 1.143 | 1.052 | ±0.36 |
| paid so far, Subsidy | 1,333 | 0.822 | 0.751 | ±1.04 |
| paid so far, SurplusLevy | 368,603 | 0.931 | 0.938 | ±0.15 |
| paid so far, Tax | 368,912 | 0.998 | 0.993 | ±0.01 |
| paid so far, Transfer | 273,763 | 0.933 | 0.898 | ±0.16 |
| paid so far, Upkeep | 46,719 | 1.011 | 0.999 | ±0.07 |
| paid so far, Wage | 795,434 | 1.014 | 1.013 | ±0.03 |
| paid so far, WeeklyWage | 5,361 | 1.008 | 1.004 | ±0.02 |
| paid so far, Withdraw | 1,045,674 | 1.000 | 1.002 | ±0.22 |
| price sum | 408,106 | 0.993 | 0.995 | ±0.02 |
| sold so far, value | 2,097,266 | 0.933 | 0.992 | ±0.05 |

Quantities:

| Figure | Before | After | After, old price rounding put back | Spread of the seeds before |
|---|---|---|---|---|
| cells | 3,284 | 1.000 | 1.000 | ±0.00 |
| facilities | 380 | 1.005 | 1.007 | ±0.03 |
| facility levels | 431 | 1.004 | 1.005 | ±0.02 |
| loans | 8 | 1.234 | 1.340 | ±0.19 |
| merchant rows | 128 | 1.000 | 1.000 | ±0.00 |
| payments so far, BondIssue | 97 | 6.552 | 3.480 | ±0.69 |
| payments so far, BondRedeem | 194 | 2.252 | 1.744 | ±0.78 |
| payments so far, Claim | 4 | 1.154 | 1.077 | ±0.92 |
| payments so far, CollateralSeizure | 3 | 0.722 | 0.889 | ±0.67 |
| payments so far, CompanyTax | 313 | 0.698 | 0.989 | ±0.03 |
| payments so far, CompanyTaxRefund | 63 | 0.968 | 1.050 | ±0.12 |
| payments so far, Construction | 36 | 1.051 | 1.060 | ±0.12 |
| payments so far, CrownGrant | 22 | 0.654 | 0.838 | ±0.48 |
| payments so far, Deposit | 4,778 | 1.005 | 1.025 | ±0.03 |
| payments so far, Dividend | 3,133 | 1.009 | 0.992 | ±0.08 |
| payments so far, EscortFee | 426 | 1.011 | 0.993 | ±0.19 |
| payments so far, EstateRecovery | 221 | 1.566 | 1.167 | ±0.73 |
| payments so far, Fee | 6,674 | 1.016 | 1.025 | ±0.09 |
| payments so far, FxFee | 63 | 2.620 | 2.840 | ±1.20 |
| payments so far, Interest | 61 | 4.995 | 4.605 | ±0.84 |
| payments so far, InternalFunding | 1,540 | 1.022 | 1.002 | ±0.07 |
| payments so far, Loan | 1,384 | 1.063 | 1.044 | ±0.03 |
| payments so far, LobbyFee | 114 | 1.004 | 1.007 | ±0.01 |
| payments so far, MetalPurchase | 20 | 1.068 | 0.889 | ±1.03 |
| payments so far, Mint | 3 | 1.059 | 1.000 | ±0.35 |
| payments so far, PartnerDistribution | 71 | 1.009 | 0.998 | ±0.16 |
| payments so far, Premium | 78 | 1.002 | 1.090 | ±0.43 |
| payments so far, ProfitShare | 68 | 1.000 | 0.985 | ±0.16 |
| payments so far, Purchase | 20,051 | 1.017 | 1.013 | ±0.06 |
| payments so far, Repay | 928 | 1.511 | 1.469 | ±0.10 |
| payments so far, RoadToll | 86 | 0.824 | 0.996 | ±0.47 |
| payments so far, RouteFee | 422 | 1.009 | 1.030 | ±0.19 |
| payments so far, Seeding | 34 | 1.054 | 1.079 | ±0.13 |
| payments so far, Seizure | 6 | 1.167 | 1.194 | ±0.92 |
| payments so far, ShareIssue | 63 | 1.198 | 0.860 | ±0.79 |
| payments so far, ShipperToll | 249 | 1.021 | 0.999 | ±0.23 |
| payments so far, StolenCash | 13 | 1.087 | 0.963 | ±0.26 |
| payments so far, Subsidy | 47 | 0.947 | 0.866 | ±1.01 |
| payments so far, SurplusLevy | 1,232 | 1.005 | 1.006 | ±0.07 |
| payments so far, Tax | 709 | 1.020 | 1.023 | ±0.01 |
| payments so far, Transfer | 470 | 1.337 | 1.006 | ±0.26 |
| payments so far, Upkeep | 2,797 | 1.012 | 1.004 | ±0.02 |
| payments so far, Wage | 37,156 | 1.566 | 1.566 | ±0.06 |
| payments so far, WeeklyWage | 2,680 | 1.008 | 1.004 | ±0.02 |
| payments so far, Withdraw | 825 | 0.991 | 1.007 | ±0.05 |
| population | 715,087 | 1.000 | 1.000 | ±0.00 |
| price index raw, continent 0 | 65,536 | 1.000 | 1.000 | ±0.00 |
| price index raw, continent 1 | 65,536 | 1.000 | 1.000 | ±0.00 |
| sold so far, units | 148,815 | 1.030 | 1.013 | ±0.05 |

## 12. Tests

Every moved amount, old → new, is listed by test in `step-2-2-silver-tests.md`. All others are plain ×100.

**Not exactly ×100**, because the old amount was itself rounded to a gold:

| Test | Old → new |
|---|---|
| `bank_commands::loans_are_limited…` | 2,200 → 220,001 |
| `private_banks_guarantee::guarantee_moves…` | 30 → 3,001 |
| `fiscal_service::service_draws…` | 25 → 2,519 |
| `metals_pieces::mint_buys_and_melts_a_cheap_piece` | bids 115 → 11,520 and 136 → 13,680 |
| `buyer_carried_price` | 12 → 1,110 |
| `trails_routes`, `world_module` (terrain factors) | 266 → 267, 200 → 201 |
| `credibility_hoards::hoarding_runs…` | now less the week's postage of 11,200, which rounded to 0 |
| `consignment_bills::live_collateral_sale…` | goods 13 → 1,300 a unit against an unchanged bill of 100; its charges 2 and 3 → 240 and 300 |

**Changed for another reason than the unit: findings**

1. `kept_tests::a_market_with_a_years_grain_sits_at_its_anchor`: the lower bound goes from 950 to 890 permille. The price now drifts from 996 to 893 over the weeks where it used to stand still. The old build gives the same series when its prices are multiplied by 100, so the rule always drifted and only the rounding to whole gold held the price. Whether the drift is wanted is a question for balancing.
2. `systems_merchants::rumors_conserve…`: the hand-made extra merchant step is left out in the week before a quarter starts. It marks freight of the next quarter, and a hire rolled back there refuses. The run took another path; the engine never makes that extra step.
3. `private_banks_guarantee::reserve_is_never_below_guaranteed_face`: seed 7 → 4. The test needs a run in which a bill is guaranteed within two years, and seed 7 no longer has one. Over seeds 1 to 12 it is 9 before and 8 after, so the rule still acts as often.
4. `metals_purchases::mint_limits_plate_by_the_value_of_the_whole_melt`: new set-up (`treasure.melt_permille,904`, 398 plates), because the old one rested on rounding to whole gold.
5. `fiscal_state::one_more_coin_would_not_fit_with_the_desks_split`: 800 → 160,000, not 80,000, because the interest of a small row no longer rounds to 0.
6. `supply_dispatch_fx::check_foreign_supply`: a second, smaller exchange fee (on the carriage outlay) is no longer rounded to 0; the test picks its own fee by amount.
7. `world_module::routes_match_csharp`: the recorded table counts in whole gold, so the charge is compared after rounding to gold.

New: `fx_vectors::the_clamped_product_is_exact_where_the_raw_one_saturates`, `trail_search_tests::a_dear_load_is_worth_its_whole_margin`.

`supply_dispatch_overflow::a_partial_dispatch_rounds…` and the other users of `consignment_bills::scene()` keep their small amounts: they test the rounding of single coins or are not about an amount.

## 13. What client and web will need

- Every view field that holds coins, and prices as raw `Fx`, are 100 times larger: a gold and silver form (`market.ts` `coinsOf`, `growth.ts`, `purse.ts`).
- `web/src/ui/finance.ts:31` rounds bonds to whole hundreds, which is now one gold; its start value 100 likewise.
- The scenario texts name gold amounts and stay right as text, but `{reward}` and `{paid}` are filled with silver.
- Amounts a player types in are silver.

## 14. Suite

`cargo nextest run --workspace --all-features --no-fail-fast` on the final tree, alone on the machine: 3,044 run, 3,043 passed, **1 failed, none timed out**, 121 skipped; 1,007 s (before: 1,508 s, 8 timed out). fmt and clippy are clean.

- The failure is the known one, `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`: 1,739 permille (1,700 before the move).

### Why the fullscale start takes longer

Counted once in each build over the whole start (seed 1); the times are of a second pair of runs with the engine's own timers, both builds side by side, so they are longer than the 165 s and 214 s taken alone.

| Start, before → after | | |
|---|---|---|
| transfers in the journal | 2,359,474 → 8,143,286 | ×3.45 |
| – of these wages of facilities to households | 918,205 → 6,611,915 | ×7.20 (their sum ×1.010) |
| – all others | 1,441,269 → 1,531,371 | ×1.06 |
| cargo lots, most in one week | 2,399 → 2,457 | ×1.02 |
| lots on the shelves, read at the weekly exchange | 3,123,781 → 3,097,650 | ×0.99 |
| wholesale bids (schedules) | 813,019 → 847,992 | ×1.04 |
| purchases tried at the exchange | 1,280,303 → 1,364,557 | ×1.07 |
| **time of the weeks of the start** | 234 s → 348 s | +114 s |
| – pay-out of the merchant companies at a quarter's opening (`open_quarter/pay_out`) | 18 s → 113 s | **+94 s** |
| – settling the companies at the same opening | 4 s → 15 s | +11 s |
| – statistics and company tax, which read every transfer | 12 s → 25 s | +13 s |
| – all else | | about 0 |

Lots and bids are not the cause. Two places are, and both do work that small amounts now cause:

1. **`partnership/quarter.rs` `pay_profit`: plain waste, and most of the added time.** The loop pays a company's profit to its partners "until rounding leaves nothing that can be paid". In week 13 one company (`Group(5902)`, two partners with equal stakes) pays 6,923 silver, then **6,538 times one silver**, each pass with a full valuation of the company. One silver cannot be split, so it goes to the first partner, who is short of working cash; that shortage was already set aside, so the next silver is free again, and so on until the shortage is filled. The first partner ends with 100 gold, the second with 34.6, at equal stakes. All other 143 pay-outs of the start need 293 payments together. The hole in the rule is old; with passes of one gold it was 100 times shorter.
2. **`production/upkeep.rs` `settle_wages`:** the away half of every village facility's wages is paid to every place of the nation every week, 33 payments a facility and week where there were 4.6; most (5.3 of 6.6 million) are 10 to 99 silver. It costs little itself; the readers of the journal pay for it.

No rule was changed. Both are in the balancing list (section 15).

### The eight tests on that start

The suite already had the shared start: `common/shared_world.rs` saves it once a Nextest run, under the run's own id, so it can never be stale, and the others load it. It did not help because the eight tests started together: one built, the others waited on its lock, and **the wait counted against their 300 s**. When the builder was itself stopped at 300 s, nothing had been saved and the next one began again.

`.config/nextest.toml` now starts `stock_burst…` first, whose limit was 600 s already, and runs the eight one at a time (test group `fullscale-start`, `55b4888e`). No limit changed and no test code. The file alone: 27 of 27 pass; the burst test takes 406 s, the build included, and each of the other seven 1.4 s.

**The margin is thin.** In the first full suite the burst test took 592 s of its 600, because three other tests ran beside it and the engine itself uses several threads. It now takes two of the four slots (`threads-required = 2`): 525 s in the final suite. A slower machine, such as a CI runner, can still pass 600 s. The lasting cure is the pay-out loop above, which is about a quarter of the time of the start's weeks.


## 15. Open points for the lead

No question is open. **For balancing** (nothing repaired, no rule changed):

1. **The pay-out of one silver at a time** (`pay_profit`, section 14): stop below a least pay-out of 1 gold, or hand out the partner's shortage at once. It costs about a quarter of the time of the start's weeks and favours the first partner.
2. **Wages of a few silver to every place of the nation** (`settle_wages`, section 14): a least share, or one payment a nation and week in place of one a facility.
3. **The drift of a kept good's price** (section 12, finding 1), stays as built. Price of a market with a year's grain, in permille of its anchor, over eight price steps: a step every week 996, 993, 990, 986, 983, 980, 976, 973; a step every four weeks 985, 971, 958, 948, 933, 920, 908, 893. Whole gold used to hold it still.
4. `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`: 1,739 permille (known).

**Found on the way, not part of the order:** the unit move had missed the amounts of seven tests that only the `long` profile runs (`scenario_s1`, `s2`, `s3`, `scenario_restore`, `policy_commands::heavy_lobbying…`). They are silver now, in their own commit. With two other tests of the profile (`outside_fault_damages…`, `predeadline_carrier_fault…`, both pass) that is all that was run of it. Of the seven, five pass (`s1` golden path, `s2` golden path and `holding_through_the_losses…`, `dropping_the_buyers_hold…`, `heavy_lobbying…`), and two fail **with the same message on `519bb1f2`, so before the move**:

- `scenario_s2::workshop_row_is_the_toolsmith_in_its_town`: facility row 427 is a potter now, not the toolsmith. The shipped scenario S2 names that row in its orders and its dividend, so its text talks about another company. The test stops there, so its share price, moved to silver, was not checked.
- `scenario_s3::golden_path_sells_abroad_under_licence`: the scenario does not build: `Facility(285)` has 0 of the 3 pieces of solith jewellery the player's start stock asks for. **S3 cannot be played.**

Both rows were fixed to an older world. They need new rows or a rule that finds them; not repaired here.

## Review of step 2

The review (pull request 56, head `9021eb8e`) found three products of two amounts in `i64`, 10,000 times larger after the move. All three are repaired, and the sweep for their class found five more. Each has a test that was seen to fail first, in its own commit.

| Place | Commit |
|---|---|
| 1. `economy/household_cash.rs` `take_from_holders` | `61204e90` |
| 2. `merchants/flow_job.rs` `flow_quantity` | `027adf3a` |
| 3. `agents/investment.rs` `better` | `3e7d89c5` |
| 4. `agents/migration_system.rs`, the savings that move, and the wage per head | `c194ada2` |
| 5. `private_banks/shares.rs` `share_price` | `65074087` |
| 6. `agents/defense.rs`, a cell's share of the purchase | `e103618f` |
| 7. `economy/household_cash.rs` `luxury_wealth_mul` | `44f69ec3` |

`Fx * Fx` keeps the wrap it has from C# (the vectors of `fx_vectors.rs` fix it). `Fx::mul_wide` is new: the same product and the same floor, exact. Two callers use it (4 and 5). Results below the old bound are the same to the bit in all seven places.

### How the sweep was made

- `python3 .superpowers/sdd/m3/products.py fes-sim/src fes-data/src` (from `engine/`) drops comments, strings and `#[cfg(test)]` items and lists every statement with a binary `*`, `*=`, `wrapping_`, `saturating_`, `checked_` or `overflowing_mul`, `.product` or `pow`: **1,346 operators in 526 files, 1,185 statements**. 246 name `i128` already. The other **939 were all read**; those with an amount on either side were followed to the types and the bound of their factors.
- The product hidden in `Fx * Fx` and `Fx / Fx` does not show its type in the text. In a scratch copy the two operators were removed from `fes-core`, so the compiler listed every use: **73** (`cargo check -p fes-data`, `-p fes-sim`), none in `fes-data`.
- Shifts (`<< FRACTION_BITS`), `Fx::from_int` and `ONE_RAW *` by grep.
- Test-only code and `fes-core` itself were not swept.

### How the factors are bounded

- **Cash of anybody, a debt, a cost, a gain:** a continent's supply, 5·10⁹ silver.
- **Price:** the dearest good is best mythar alloy, 210,300 × 3.5 = 736,050; five times that as the anchor's reach: 3.7·10⁶ (raw 2.4·10¹¹). The type holds it under 2³¹.
- **Units in one cell:** 2·10⁶, a year of the largest recipe (480 a week) on 12 plots with five levels. The type holds them under 2³¹.
- **A load:** 1.5·10⁴ units at most (`merchant_max_weight` 4,000 × the largest vehicle 3.0, a unit weighs 1 or more).
- **People:** 12,500 in the smallest kind of place that has a wage of its own; the premium of an exchange is 10 at most; rates are 1.0 (raw 65,536) at most.
- No simulation was run for this: the figures are those of the data files, the config and the start counted in section 14.

2⁶³ is 9.2·10¹⁸. "Room" is 2⁶³ over the product; the bar is 10⁴.

### Widened

| Place | Largest factors | Product | Room |
|---|---|---|---|
| `household_cash.rs` `take_from_holders` | 5·10⁹ taken × 5·10⁹ held | 2.5·10¹⁹ | 0.4 |
| `investment.rs` `better` | gain 5·10⁹ × cost 5·10⁹ | 2.5·10¹⁹ | 0.4 |
| `migration_system.rs` `send_to_towns` | savings 5·10⁹ × pull 1.4·10¹⁰ (a raw income per head / 64 × thousands of open jobs) | 7·10¹⁹ | 0.1 |
| `household_cash.rs` `luxury_wealth_mul` | holdings over an income of nothing, raw 3.3·10¹⁴ × rate 65,536 | 2.1·10¹⁹ | 0.4 |
| `flow_job.rs` `flow_quantity` | units 2·10⁶ × margin raw 2.4·10¹¹ | 4.8·10¹⁷ | 19 |
| `private_banks/shares.rs` `share_price` | 5·10⁹ over 10,000 shares, raw 3.3·10¹⁰ × premium raw 655,360 | 2.1·10¹⁶ | 430 (less with fewer shares) |
| `defense.rs` `units_at` | units 2·10⁶ × purse 5·10⁹ | 1·10¹⁶ | 920 |
| `migration_system.rs` `expected` | a year's income per head, raw 2.6·10¹⁰ × 65,536 | 1.7·10¹⁵ | 5,400 |

None is known to have gone wrong in a run. They need a purse near a whole continent's coins, a node without income that holds more than 21 million gold, or the dearest good in a very large stock.

### Safe, left as they are

| Kind | Places | Largest product | Room |
|---|---|---|---|
| amount × 2¹⁶ | `household_cash.rs` `share`; `bank_seizure.rs` `need`; `job_search.rs` `trip_score`; `merchant_generation.rs` `fitness`, `set_weights`; `carriage.rs` `encounter_chance_at`; `Fx::from_int` of an amount | 5·10⁹ × 65,536 = 3.3·10¹⁴ | 2.8·10⁴ |
| amount × permille (and × weeks) | fees, taxes, shares, commissions, `requests/lots.rs` `bond_for`, `markets.rs` storage, buy-backs | 5·10⁹ × 1,000 × 52 = 2.6·10¹⁴ | 3.5·10⁴ |
| amount × shares held | `upkeep.rs` `pay_facility_holders` (100 shares), `ventures.rs` `pay_out_venture` (100), bank shares (10,000), `share_capital.rs` `scale_rights` (× 10) | 5·10⁹ × 10⁴ = 5·10¹³ | 1.8·10⁵ |
| amount × units of one load | `job_sales.rs` `book_sale`, `claim_cover`, the unload; `job_requests.rs`; `requests/lots.rs` `shrink_lot`, `end_lot`; `opportunities.rs` market tax | 5·10⁹ × 1.5·10⁴ = 7.5·10¹³ | 1.2·10⁵ |
| `budget % total * level / total` | `strategic_subsidy.rs` `grant` | the rest is below the count of levels | > 10¹⁰ |
| `held % people * moving / people` | `migration_system.rs` `move_from` | people of a whole continent, squared: 4.9·10¹³ | 1.9·10⁵ |
| spending per head over a price index (`Fx / Fx`) | `labor_market.rs` | raw 3.3·10⁹ × 65,536 | 4.3·10⁴ |
| income per head × rate (`Fx * Fx`) | `household_growth.rs` `income` | raw 5·10⁸ × 65,536 | 2.8·10⁵ |
| charge a unit × vehicle factor, raw × raw | `carriage.rs` `route_fee`; `flow_job.rs`, `job_search.rs` | raw 2·10⁷ × 2.4·10⁵ | 2·10⁶ |
| units × price, wage × weeks, plots × value | everywhere | the product is itself an amount | > 10⁸ |
| rates, indices, premiums, danger, ratios of two amounts (`Fx * Fx`, `Fx / Fx`) | the other uses of the 73 | no unit: the move did not change them | – |
| already `i128` | `valuation.rs`, `succession.rs`, `bond_desk.rs`, `flow_requests.rs`, `ProductionCost::allocate`, `LotTax::share`, `exchange.rs`, `income_tax.rs`, `intermediation/tax.rs`, the books of `stats/` | – | – |

**One place is under the bar and was not widened:** `flow_job.rs` `wage_per_unit`, a margin's raw × the wage share's raw: 1.6·10¹⁶, room 580. It cannot wrap at all: a price is an `i32` and the share is 1.0, so the product stays under 2³¹ · 2¹⁶ · 2¹⁶ = 2⁶³. It would need a second look if `merchants.flow_wage_permille` were ever set above 1,000.

### Noticed, not changed

`take_from_holders` puts what rounding leaves (at most 4 silver) on the top quintile. When nearly everything is taken from a node, the top can so go up to 4 silver below zero (999 of 1,000: 478 taken of 475). The sum is right, the next income fills it, and it was so in gold. The test therefore leaves this case out.

### Suite

`cargo nextest run --workspace --all-features --no-fail-fast` on the final tree (`7bb26a21`): 3,053 run, 3,051 passed, **1 failed, 1 timed out**, 121 skipped; 1,069 s. fmt and clippy are clean.

- Failed: the known grain bound, `seasons_offer::kept_grain_stays_below_one_and_a_half_times_its_base_price`.
- **Timed out, not expected:** `stock_market::stock_burst_stops_credit_in_every_nation_of_the_continent`, at its limit of 600 s. It is the machine, not the change. The container is a new one since the last suite. Run without a limit, alone, one after the other on this machine, the test **passes in 552 s on this tree and in 555 s on `9021eb8e`** (alone before: 406 s, the machine of section 14).
- The fullscale start is the same in both trees: all 509 figures of its journal (number, sum and size of the transfers by kind and parties) are equal. So none of the seven places had wrapped in it.

The limit is not raised. Section 14 already called it thin; the one-silver pay-outs of `pay_profit` are the part that can be taken out of it, and that waits for a decision (`pay-profit.md`).

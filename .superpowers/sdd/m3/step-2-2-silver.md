# M3 step 2.2: the silver unit move — inventory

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

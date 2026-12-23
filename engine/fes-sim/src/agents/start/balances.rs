//! Opening goods and cash for a sized start, before the ledger splits the remaining coins.
use super::crops::weeks_to_season_end;
use super::demand::{regions, solve};
use crate::agents::investment::output_scale;
use crate::agents::private_banks::start_capital;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::production::seasonal_output;
use crate::agents::seeding::seed_column;
use crate::agents::{FacilityTable, GroupTable, NobleState};
use crate::economy::{CurrencyState, HouseholdState, MarketStore};
use crate::error::SimError;
use crate::seasons::{calendar::Calendar, crops::StandingCrops};
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;

pub(crate) fn seed(
    world: &mut WorldState,
    nodes: &NodeTable,
    banks: &NodeBanks,
    calendar: &Calendar,
    db: &GameDatabase,
) -> Result<(), SimError> {
    if !db.config.world_sized_start {
        return check_supply(world, nodes, banks, db);
    }
    let facilities = world.get::<FacilityTable>();
    let markets = world.get::<MarketStore>();
    let cash = (0..facilities.count())
        .map(|f| {
            let def = &db.facilities[facilities.def_index[f] as usize];
            let recipe = &db.recipes[def.recipe];
            let scale = output_scale(facilities.level[f], &db.config);
            let inputs: i64 = recipe
                .inputs
                .iter()
                .chain(&recipe.aids)
                .map(|line| {
                    let anchor =
                        find_nearest_market(nodes, markets, facilities.node[f], line.good.0)
                            .map_or(
                                i64::from(db.goods[line.good.0 as usize].base_price),
                                |(_, c)| i64::from(markets.price[c]),
                            );
                    scale.mul_int(i64::from(line.quantity)) * anchor
                })
                .sum();
            let upkeep =
                db.config.facility_upkeep[def.tier as usize] * i64::from(facilities.level[f]);
            let season = seasonal_output(db, facilities.def_index[f]).map_or(0, |good| {
                let weeks = weeks_to_season_end(calendar, facilities.node[f], good);
                let worth: i64 = recipe
                    .outputs
                    .iter()
                    .map(|o| {
                        let price = db.goods[o.good.0 as usize].base_price;
                        scale.mul_int(i64::from(o.quantity)) * i64::from(price)
                    })
                    .sum();
                let wages = db.config.facility_output_wage.mul_int(worth);
                i64::from(weeks) * (upkeep + inputs + wages)
            });
            i64::from(db.config.start_facility_cash_weeks) * (upkeep + inputs) + season
        })
        .collect();
    seed_column(world, Account::Facility, cash);
    let nobles =
        world
            .get::<NobleState>()
            .opening_purses(nodes, world.get::<HouseholdState>(), &db.config);
    seed_column(world, Account::Noble, nobles);

    let (demand, _) = solve(db, nodes, world, db.era());
    let due = still_due(world, nodes, db);
    let (markets, groups) = world.get2_mut::<MarketStore, GroupTable>();
    let mut wholesalers = vec![None; nodes.count()];
    for ((r, region), due) in regions(nodes).iter().enumerate().zip(&due) {
        for (base, due) in due.iter().enumerate() {
            // Equal shares over carried grades/cells; node order, then good id; first gets rounding.
            let cells: Vec<_> = region
                .nodes
                .iter()
                .flat_map(|&n| {
                    let first = markets.market_cell_start[n as usize] as usize;
                    (first..first + markets.market_cell_count[n as usize] as usize)
                        .map(move |c| (n, c))
                })
                .filter(|&(_, c)| GoodId(markets.cell_good[c]).base_index() as usize == base)
                .collect();
            let supply = demand.supply(r, base as i32);
            let total = (i64::from(db.config.start_stock_weeks) * supply)
                .max(to_next_harvest(db, calendar, region.city, base as i32, supply) - due);
            distribute_opening_stock(markets, groups, &mut wholesalers, &cells, total)?;
        }
    }
    check_supply(world, nodes, banks, db)
}

/// Units the shelves must hold of a kept seasonal good until its next season starts.
fn to_next_harvest(
    db: &GameDatabase,
    calendar: &Calendar,
    city: i32,
    base: i32,
    weekly: i64,
) -> i64 {
    let good = &db.goods[GoodId::from(base, QualityGrade::Mid).0 as usize];
    if !db.is_seasonal(base) || good.traits.spoil_permille > db.config.seasons_keep_spoil_permille {
        return 0;
    }
    weekly * i64::from(calendar.weeks_to_next_start(city, base, 0).unwrap_or(0))
}

/// Per region and base good, what a harvest in progress has still to bring in.
fn still_due(world: &WorldState, nodes: &NodeTable, db: &GameDatabase) -> Vec<Vec<i64>> {
    let (facilities, crops) = (world.get::<FacilityTable>(), world.get::<StandingCrops>());
    let bases = db.good_count() / QualityGrade::COUNT;
    let of_region = |region: &super::demand::Region| {
        let mut due = vec![0; bases];
        for f in (0..facilities.count()).filter(|&f| region.nodes.contains(&facilities.node[f])) {
            for line in crops.lines(f) {
                due[GoodId(line.good).base_index() as usize] += line.target - line.taken;
            }
        }
        due
    };
    regions(nodes).iter().map(of_region).collect()
}

fn distribute_opening_stock(
    markets: &mut MarketStore,
    groups: &mut GroupTable,
    wholesalers: &mut [Option<i32>],
    cells: &[(i32, usize)],
    total: i64,
) -> Result<(), SimError> {
    let count = cells.len() as i64;
    for (i, &(node, cell)) in cells.iter().enumerate() {
        let share = total / count + i64::from(i == 0) * (total % count);
        let units = MarketStore::clamp_to_non_negative_int(share);
        if units == 0 {
            continue;
        }
        let owner = *wholesalers[node as usize].get_or_insert_with(|| groups.add_wholesaler(node));
        // Opening property carries title without registering a deposit or sale this week.
        if !markets
            .lots
            .consign_at(cell, Account::Group(owner), units, markets.price[cell])
        {
            return Err(SimError::Invalid(format!(
                "invalid opening stock at cell {cell}"
            )));
        }
    }
    Ok(())
}

fn check_supply(
    world: &WorldState,
    nodes: &NodeTable,
    banks: &NodeBanks,
    db: &GameDatabase,
) -> Result<(), SimError> {
    let markets = world.get::<MarketStore>();
    let currency = world.get::<CurrencyState>();
    for (continent, &supply) in currency.coin_supply.iter().enumerate() {
        let stock: i128 = (0..nodes.count())
            .filter(|&n| nodes.continent[n] as usize == continent)
            .flat_map(|n| {
                let first = markets.market_cell_start[n] as usize;
                first..first + markets.market_cell_count[n] as usize
            })
            .map(|c| {
                (i128::from(markets.stock[c]) + i128::from(markets.lots.physical_units(c)))
                    * i128::from(markets.price[c])
            })
            .sum();
        // Include all existing coin holders and the reserve the ledger is about to seed.
        let coins = i128::from(crate::agents::seeding::continent_money(
            world, nodes, continent,
        )) + i128::from(db.config.international_bank_reserve_share.mul_int(supply));
        if coins + stock > i128::from(supply) {
            return Err(SimError::Invalid(format!(
                "start balances exceed coin supply on continent {continent}: coins {coins} + stock value {stock} > supply {supply}"
            )));
        }
        // The private banks' capital comes out of the coins the holders above leave. The wallets
        // have paid their part of it by now.
        let (each, remainder) = start_capital(nodes, banks, &db.config, continent as i32);
        let wallets: i64 = (0..banks.nation_count(nodes))
            .filter(|&n| nodes.continent[banks.nation_node(nodes, n) as usize] == continent as i32)
            .map(|_| 2 * each)
            .sum();
        if coins + i128::from(wallets + remainder) > i128::from(supply) {
            return Err(SimError::Invalid(format!(
                "start capital of the private banks exceeds coin supply on continent {continent}"
            )));
        }
    }
    Ok(())
}

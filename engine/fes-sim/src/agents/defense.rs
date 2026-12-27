//! `agents.defense` (C# `DefenseSystem` and `DefensePurchaseJob`, `Agents/DefenseSystem.cs`): a
//! nation's defense costs a share of its yearly budget plus maintenance, bought every few weeks from
//! the stock of its markets; the army makes its routes safer. As in C#, the new-year branch has no
//! turn guard, so turn 0 sets the budget and security too.
use super::banks::BankState;
use super::development::DevelopmentState;
use super::purses::PurseState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::settlement::{settle_market_purchase, take_purchase};
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{Account, GoodsRecord};
use crate::world::{RoadDistances, RouteTable};
use fes_core::{Fx, GoodId, QualityGrade};

/// C# `FinanceOrder.Defense`.
pub const ORDER: i32 = sim_order::LATE + 7;

/// `agents.defense`. Per nation: `spend` is recomputed every run; `paid`, `value` and `carry` are
/// job scratch reset by each purchase.
#[derive(Default)]
pub struct DefenseSystem {
    spend: Vec<i64>,
    paid: Vec<i64>,
    value: Vec<i64>,
    carry: Vec<i64>,
    nation_routes: Vec<i64>,
    /// The build of the distances, and so of the routes, that `nation_routes` counts.
    routes_build: u64,
    purchases: Vec<(usize, GoodsRecord, crate::economy::markets::LotFill)>,
    /// By market cell, the units the value pass counted for the buyer's reserve; the buy pass
    /// reads them back instead of walking the lots again (a cell's lots change only by its own
    /// purchase, which comes after the read).
    cell_units: Vec<i32>,
    /// Base goods the army leaves alone: coin metal and the pieces made of it (Plan 4m P3).
    precious: Vec<i32>,
}

/// The goods of `precious`.
const PRECIOUS: [&str; 4] = ["solith", "argen", "solith_jewellery", "argen_plate"];

impl System for DefenseSystem {
    fn id(&self) -> &'static str {
        "agents.defense"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn initialize(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        self.prepare(ctx);
        Ok(())
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let build = ctx.services.get::<RoadDistances>().generation();
        if self.spend.is_empty() || self.routes_build != build {
            self.prepare(ctx);
        }
        let config = &ctx.services.database.config;
        let new_year = ctx.clock().is_new_year();
        let turn = ctx.turn();
        let (bank, development) = ctx.world.get2_mut::<BankState, DevelopmentState>();
        for n in 0..self.spend.len() {
            if new_year {
                development.year_budget[n] = bank.spendable(n);
                development.defense_spent[n] = 0;
            }
            let mut yearly = config.defense_share.mul_int(development.year_budget[n]);
            yearly += config.defense_maintenance.mul_int(yearly);
            if new_year {
                let cost = self.nation_routes[n] * i64::from(config.defense_safety_cost_per_route);
                development.security[n] = Fx::min(
                    config.defense_max_safety,
                    Fx::from_ratio(yearly, cost.max(1)),
                )
                .raw();
            }
            let interval = i64::from(config.defense_interval_weeks);
            self.spend[n] = (yearly * interval / i64::from(WEEKS_PER_YEAR)).min(bank.spendable(n));
        }
        if turn % config.defense_interval_weeks != 0 {
            return Ok(());
        }
        let mark = ctx.world.probe().timer();
        let (purses, markets) = ctx.world.get2_mut::<PurseState, MarketStore>();
        self.purchase(&purses.node_float, markets, turn);
        ctx.world.probe().stop("defense/purchase", mark);
        for n in 0..self.paid.len() {
            ctx.world.get_mut::<DevelopmentState>().defense_spent[n] += self.paid[n];
        }
        let mark = ctx.world.probe().timer();
        for (cell, purchase, lot) in self.purchases.drain(..) {
            settle_market_purchase(&mut ctx.world, cell, purchase, lot);
        }
        ctx.world.probe().stop("defense/settle", mark);
        Ok(())
    }

    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        use crate::testing::{LiveValue, Written};
        assert!(self.purchases.is_empty(), "pending defense purchases");
        vec![
            LiveValue::new(
                "DefenseSystem.spend",
                Written::EveryTurn,
                self.spend.clone(),
            ),
            LiveValue::new(
                "DefenseSystem.paid",
                Written::DefensePurchase,
                self.paid.clone(),
            ),
            LiveValue::new(
                "DefenseSystem.value",
                Written::DefensePurchase,
                self.value.clone(),
            ),
            LiveValue::new(
                "DefenseSystem.carry",
                Written::DefensePurchase,
                self.carry.clone(),
            ),
            LiveValue::new(
                "DefenseSystem.nation_routes",
                Written::EveryTurn,
                self.nation_routes.clone(),
            ),
        ]
    }
}

impl DefenseSystem {
    /// C# `Initialize`: the scratch per nation and each nation's routes (by their start node).
    fn prepare(&mut self, ctx: &SimContext) {
        let nations = ctx.world.get::<DevelopmentState>().year_budget.len();
        self.spend = vec![0; nations];
        self.paid = vec![0; nations];
        self.value = vec![0; nations];
        self.carry = vec![0; nations];
        self.nation_routes = vec![0; nations];
        let db = &ctx.services.database;
        self.precious = PRECIOUS
            .iter()
            .filter_map(|key| db.try_get_good(key, QualityGrade::Mid))
            .map(GoodId::base_index)
            .collect();
        self.routes_build = ctx.services.get::<RoadDistances>().generation();
        let purses = ctx.world.get::<PurseState>();
        let routes = ctx.services.get::<RouteTable>();
        for r in (0..routes.count()).filter(|&r| !routes.is_trail(r)) {
            let float = purses.node_float[routes.from[r] as usize] as usize;
            if float < nations {
                self.nation_routes[float] += 1;
            }
        }
    }

    /// C# `DefensePurchaseJob.Execute`.
    fn purchase(&mut self, node_float: &[i32], m: &mut MarketStore, turn: i32) {
        self.value.fill(0);
        self.paid.fill(0);
        self.carry.fill(0);
        let nations = self.value.len();
        if self.cell_units.len() < m.price.len() {
            self.cell_units.resize(m.price.len(), 0);
        }
        for (node, &float) in node_float.iter().enumerate() {
            let nation = float as usize;
            if nation >= nations || self.spend[nation] <= 0 {
                continue;
            }
            for c in self.cells(m, node) {
                let units =
                    m.eligible_owned_units(c, Account::BankReserve(nation as i32), |_| true);
                self.cell_units[c] = units;
                self.value[nation] = self.value[nation]
                    .wrapping_add(i64::from(units).wrapping_mul(i64::from(m.price[c])));
            }
        }
        for (node, &float) in node_float.iter().enumerate() {
            let nation = float as usize;
            if nation < nations && self.spend[nation] > 0 && self.value[nation] > 0 {
                self.buy(m, node, nation, turn);
            }
        }
    }

    /// The market's cells with goods the army buys.
    fn cells(&self, m: &MarketStore, node: usize) -> Vec<usize> {
        let start = m.market_cell_start[node] as usize;
        (start..start + m.market_cell_count[node] as usize)
            .filter(|&c| !self.precious.contains(&GoodId(m.cell_good[c]).base_index()))
            .collect()
    }

    fn buy(&mut self, m: &mut MarketStore, node: usize, nation: usize, turn: i32) {
        for c in self.cells(m, node) {
            let units = self.units_at(m, c, nation);
            if units <= 0 {
                continue;
            }
            let buyer = Account::BankReserve(nation as i32);
            let sales = take_purchase(m, c, buyer, units as i32);
            for lot in sales {
                let value = i64::from(lot.units) * i64::from(m.price[c]);
                self.paid[nation] += value;
                self.purchases.push((
                    c,
                    GoodsRecord {
                        seller: lot.owner,
                        buyer,
                        good: m.cell_good[c],
                        qty: i64::from(lot.units),
                        value,
                        turn,
                    },
                    lot,
                ));
            }
        }
    }

    /// A cell's share of the nation's purchase; the part short of a unit carries to the next cell.
    fn units_at(&mut self, m: &MarketStore, c: usize, nation: usize) -> i64 {
        let (spend, value) = (self.spend[nation], self.value[nation]);
        let owned = self.cell_units[c];
        #[cfg(feature = "testing")]
        assert_eq!(
            owned,
            m.eligible_owned_units(c, Account::BankReserve(nation as i32), |_| true),
            "defense cell {c} units changed between the value and buy passes"
        );
        if value <= spend {
            return i64::from(owned);
        }
        let (mut units, rest) = share_of(owned, spend, value);
        self.carry[nation] += rest;
        if self.carry[nation] >= value {
            self.carry[nation] -= value;
            units += 1;
        }
        let price = if m.price[c] > 0 { m.price[c] } else { 1 };
        let left = (spend - self.paid[nation]) / i64::from(price);
        units.min(left)
    }
}

/// `owned * spend / value` in whole units, and the rest in parts of `value`.
fn share_of(owned: i32, spend: i64, value: i64) -> (i64, i64) {
    let (share, value) = (i128::from(owned) * i128::from(spend), i128::from(value));
    ((share / value) as i64, (share % value) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A nation guards the routes of the map data that leave its places, and no trail.
    #[test]
    fn guarded_routes_skip_trails() {
        let sim = crate::SimulationBuilder::from_data(
            &fes_data::FileDataSource::new(fes_core::testing::written_roads_data_dir()),
            42,
        )
        .unwrap()
        .build()
        .unwrap();
        let ctx = sim.context();
        let data = ctx.services.map.routes.len();
        assert!(ctx.services.get::<RouteTable>().count() > data);
        let mut system = DefenseSystem::default();
        system.prepare(ctx);
        assert_eq!(system.nation_routes.iter().sum::<i64>(), data as i64);
    }

    #[test]
    fn a_cells_share_is_exact_for_any_purse() {
        for spend in [30, 5_000_000_000, 1 << 50] {
            assert_eq!(
                share_of(2_000_000_000, spend, 2 * spend),
                (1_000_000_000, 0)
            );
            assert_eq!(share_of(3, spend, 2 * spend), (1, spend));
        }
    }
}

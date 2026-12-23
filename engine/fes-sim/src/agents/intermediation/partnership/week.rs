//! What a company can give its members each week (design 5.5).
use super::assets::AssetReader;
use crate::agents::intermediation::hiring::payroll_rows;
use crate::agents::{AgentTable, GroupTable};
use crate::economy::CurrencyState;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::Services;

/// Coins of a company, in its currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CompanyCoins {
    /// Above the next payroll and its debts, capital debts and the spin-off claim apart.
    pub free: i64,
    /// Free, and neither a deposit nor tax to come: what may leave for good.
    pub payable: i64,
}

pub(crate) fn company_coins(world: &WorldState, services: &Services, company: i32) -> CompanyCoins {
    let nodes = services.get::<NodeTable>();
    let senior = AssetReader::without_goods(world, nodes).senior(company);
    let coins = world.get::<GroupTable>().cash[company as usize];
    let free = (coins - weekly_wages(world, services, company) - senior.debts).max(0);
    let payable = (free - senior.deposits - senior.tax_due.max(0)).max(0);
    CompanyCoins { free, payable }
}

/// One week of wages for all rows of the company.
pub(crate) fn weekly_wages(world: &WorldState, services: &Services, company: i32) -> i64 {
    let nodes = services.get::<NodeTable>();
    let wage = services.database.config.labor_weekly_wage;
    let homes = &world.get::<AgentTable>().home;
    let currency = node_currency(nodes, world.get::<GroupTable>().node[company as usize]);
    let rates = world.get::<CurrencyState>();
    let rows = payroll_rows(world, company).into_iter();
    let wages = rows.map(|row| {
        let paid_in = node_currency(nodes, homes[row as usize]);
        rates.convert(wage, paid_in as usize, currency as usize)
    });
    wages.sum()
}

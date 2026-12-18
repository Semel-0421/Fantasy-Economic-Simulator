//! Use the same funded demand and available transport when opening or reviewing a company.
use crate::agents::balance_sheet::merchant_loan;
use crate::agents::demand_forecast::{RetailPrice, RetailProjection};
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::role::{
    carrier_opportunity, role_mode, role_vehicle_room, trading_trip, RolePosition,
};
use crate::agents::intermediation::carriage::utilisation::{
    entrant_utilisation, group_utilisation_at,
};
use crate::agents::intermediation::carriage::{
    company_rate, facility_market_holder, CarriageLoad, CarriageQuoteInputs,
};
use crate::agents::intermediation::expected_profit::{
    expected_profit, CarrierRoleForecast, ExpectedProfit, ProfitForecast, QuarterlyRoleForecasts,
    RoleForecast, SpecialistRole,
};
use crate::agents::intermediation::hiring::{
    lifecycle::{Formation, QuarterlyRoleCandidate},
    payroll_employer,
};
use crate::agents::intermediation::tax::TaxAmount;
use crate::agents::intermediation::CarriageIntake;
use crate::agents::{AgentTable, ContractTable, GroupTable, NpcLoanTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeBanks, NodeTable, RouteTable};
use crate::SimContext;
use std::collections::{BTreeMap, BTreeSet};

mod relocation;
mod survey;
pub(crate) use relocation::{OperatingRow, RelocationOpportunities};

#[cfg(test)]
mod tests;

pub(super) struct OpeningRole {
    pub row: i32,
    pub role: SpecialistRole,
    pub working_cash: i64,
}

pub(super) fn opening_roles(
    ctx: &SimContext,
    loads: impl IntoIterator<Item = (CarriageLoad, i64)>,
) -> Vec<OpeningRole> {
    let mut market = Opportunities::new(
        ctx,
        loads
            .into_iter()
            .enumerate()
            .map(|(index, load)| ((load.0.shipper, index as u64), load)),
        RoleReservations::default(),
    );
    let agents = ctx.world.get::<AgentTable>();
    let mut result = Vec::new();
    for row in 0..agents.count() as i32 {
        if !eligible_row(ctx, row) || payroll_employer(&ctx.world, row).is_some() {
            continue;
        }
        let opportunity = market.for_row(row, None, 0);
        let Some(role) = opportunity.forecast().choose(ctx, &[row], None) else {
            continue;
        };
        let working_cash = opportunity.retain_and_allocate(&mut market, role);
        result.push(OpeningRole {
            row,
            role,
            working_cash,
        });
    }
    result
}

pub(crate) fn quarterly_role_candidates(
    ctx: &SimContext,
    entrants: bool,
    supplied: &BTreeSet<(i32, i32)>,
    reservations: &mut RoleReservations,
) -> Vec<QuarterlyRoleCandidate> {
    let Some(agents) = ctx.world.try_get::<AgentTable>() else {
        return Vec::new();
    };
    let groups = ctx.world.get::<GroupTable>();
    #[cfg(feature = "testing")]
    let mut reference = reservations.clone();
    let mut market = Opportunities::new(ctx, [], std::mem::take(reservations));
    ctx.world
        .probe()
        .time("open_quarter/candidates/loads_wall", || {
            survey::loads(&mut market)
        });
    let mut by_group = BTreeMap::<i32, Vec<i32>>::new();
    let travelling_groups: BTreeSet<_> = agents
        .group
        .iter()
        .enumerate()
        .filter_map(|(row, &group)| {
            (agents.destination[row] >= 0 || agents.node[row] != agents.home[row]).then_some(group)
        })
        .collect();
    let mut items = Vec::new();
    for row in 0..agents.count() as i32 {
        if !eligible_row(ctx, row) {
            continue;
        }
        let owner = agents.group[row as usize];
        if groups.blocks_new_business(owner) || groups.is_player.get(owner as usize) != Some(&0) {
            continue;
        }
        match (entrants, groups.kind.get(owner as usize)) {
            (false, Some(&(KIND_CARRIER | KIND_TRADING_COMPANY))) => {
                by_group.entry(owner).or_default().push(row);
            }
            (true, Some(&kind))
                if !matches!(kind, KIND_CARRIER | KIND_TRADING_COMPANY)
                    && payroll_employer(&ctx.world, row).is_none()
                    && !supplied.contains(&(owner, row)) =>
            {
                items.push(survey::Candidate::Entrant(row));
            }
            _ => {}
        }
    }
    for (group, rows) in by_group {
        if supplied
            .range((group, i32::MIN)..=(group, i32::MAX))
            .next()
            .is_some()
        {
            continue;
        }
        if travelling_groups.contains(&group) {
            continue;
        }
        items.push(survey::Candidate::Company(group, rows));
    }
    let result = survey::candidates(&mut market, &items);
    #[cfg(feature = "testing")]
    {
        let expected = survey::serial(ctx, entrants, supplied, &mut reference);
        survey::check(&result, &expected);
        assert_eq!(market.reservations, reference);
    }
    *reservations = market.reservations;
    result
}

fn eligible_row(ctx: &SimContext, row: i32) -> bool {
    let agents = ctx.world.get::<AgentTable>();
    let row = row as usize;
    agents.owner[row] == OWNER_NPC
        && agents.mode[row] == MODE_AUTOMATED
        && agents.cash[row] >= 0
        && agents.destination[row] < 0
        && agents.node[row] == agents.home[row]
}

struct Trade {
    forecast: RoleForecast,
    working: i64,
    source: usize,
    destination: usize,
    units: i32,
}

struct Freight {
    forecast: CarrierRoleForecast,
    utilisation: (i64, i64),
    working: i64,
    load: LoadKey,
    payment: i64,
}

type LoadKey = (Account, u64);
type RoleLoad = (LoadKey, (CarriageLoad, i64));

/// Funded demand and available titles shared across the role choices of one opening.
#[derive(Clone, Default)]
#[cfg_attr(feature = "testing", derive(Debug, PartialEq, Eq))]
pub(crate) struct RoleReservations {
    used_loads: BTreeSet<LoadKey>,
    shipper_cash: BTreeMap<Account, i64>,
    purchases: BTreeMap<usize, i64>,
    sales: BTreeMap<usize, i64>,
}

#[derive(Clone, Copy)]
struct TradeBuyer {
    row: i32,
    company: Option<i32>,
    cash: i64,
    rate: i32,
    position: Option<RolePosition>,
}

struct RowOpportunity {
    debt: i64,
    trade: Option<Trade>,
    freight: Option<Freight>,
}

impl RowOpportunity {
    fn forecast(&self) -> QuarterlyRoleForecasts {
        QuarterlyRoleForecasts {
            trading_company: self.trade.as_ref().map(|t| t.forecast),
            carrier: self.freight.as_ref().map(|f| f.forecast.clone()),
        }
    }

    fn retain_and_allocate(&self, market: &mut Opportunities<'_>, role: SpecialistRole) -> i64 {
        let working = match role {
            SpecialistRole::TradingCompany => {
                let trade = self.trade.as_ref().expect("chosen feasible trade");
                market.reserve_trade(trade, 1);
                trade.working
            }
            SpecialistRole::Carrier => {
                let freight = self.freight.as_ref().expect("chosen feasible freight");
                market.reserve_freight(freight);
                freight.working
            }
        };
        self.debt.saturating_add(working)
    }
}

struct Opportunities<'a> {
    ctx: &'a SimContext,
    carriage: CarriageQuoteInputs,
    retail: BTreeMap<usize, RetailProjection>,
    owned_stock: BTreeMap<(usize, i32, Option<i32>), i32>,
    loads: BTreeMap<i32, Vec<RoleLoad>>,
    reservations: RoleReservations,
    reads: Option<survey::Reads>,
}

impl<'a> Opportunities<'a> {
    fn new(
        ctx: &'a SimContext,
        loads: impl IntoIterator<Item = RoleLoad>,
        reservations: RoleReservations,
    ) -> Self {
        let mut by_origin = BTreeMap::<_, Vec<_>>::new();
        for (key, load) in loads {
            by_origin
                .entry(load.0.origin)
                .or_default()
                .push((key, load));
        }
        Self {
            ctx,
            carriage: CarriageQuoteInputs::new(ctx),
            retail: BTreeMap::new(),
            owned_stock: BTreeMap::new(),
            loads: by_origin,
            reservations,
            reads: None,
        }
    }

    fn projection(&mut self, node: i32, cell: usize) -> RetailProjection {
        *self
            .retail
            .entry(cell)
            .or_insert_with(|| RetailProjection::at(self.ctx, node, cell))
    }

    fn for_row(&mut self, row: i32, company: Option<i32>, group_cash: i64) -> RowOpportunity {
        let ctx = self.ctx;
        let agents = ctx.world.get::<AgentTable>();
        let home = agents.home[row as usize];
        let debt = reserved_debt(ctx, row);
        let cash = agents.cash[row as usize]
            .saturating_add(group_cash)
            .saturating_sub(debt);
        let rate = forecast_rate(ctx, company, home);
        let freight = self.best_freight(row, home, company, cash, rate, None);
        let trade = self.best_trade(
            home,
            TradeBuyer {
                row,
                company,
                cash,
                rate,
                position: None,
            },
        );
        RowOpportunity {
            debt,
            trade,
            freight,
        }
    }

    fn best_freight(
        &mut self,
        row: i32,
        home: i32,
        company: Option<i32>,
        cash: i64,
        rate: i32,
        position: Option<RolePosition>,
    ) -> Option<Freight> {
        let loads = self.loads.get(&home)?;
        let utilisation = company.map_or_else(
            || entrant_utilisation(self.ctx, home, &[row]),
            |group| group_utilisation_at(self.ctx, group, position.map(|at| at.headquarters)),
        );
        loads
            .iter()
            .filter_map(|&(index, load)| {
                if self.reservations.used_loads.contains(&index) {
                    return None;
                }
                // Already used loads stay used and never read shipper cash.
                if let Some(reads) = &mut self.reads {
                    reads.freight.push(index);
                }
                let spent = self
                    .reservations
                    .shipper_cash
                    .get(&index.0)
                    .copied()
                    .unwrap_or(0);
                let cap = load.1.saturating_sub(spent);
                let (forecast, working, payment) = carrier_opportunity(
                    self.ctx,
                    &self.carriage,
                    (row, company, utilisation),
                    (load.0, cap),
                    cash,
                    rate,
                    position,
                )?;
                let profit = if let Some(at) = position {
                    expected_profit(
                        forecast
                            .priced_at(self.ctx, row, at, utilisation)?
                            .economics,
                        rate,
                        ExpectedProfit::ZERO,
                    )
                } else {
                    forecast.profit(self.ctx, &[row], company, utilisation)?
                };
                Some((
                    profit,
                    Freight {
                        forecast,
                        utilisation,
                        working,
                        load: index,
                        payment,
                    },
                ))
            })
            .max_by_key(|(profit, f)| {
                (
                    *profit,
                    std::cmp::Reverse(f.forecast.base.loss_risk),
                    std::cmp::Reverse(f.load),
                )
            })
            .map(|(_, freight)| freight)
    }

    #[cfg(feature = "testing")]
    fn for_group(&mut self, group: i32, rows: &[i32]) -> Option<QuarterlyRoleCandidate> {
        let row = *rows.first()?;
        let rate = company_rate(self.ctx, group, self.ctx.turn());
        let working_cash = group_working_cash(self.ctx, group);
        let (trade, trades) = self.group_trade(group, rows, working_cash, rate);
        let (carrier, trips) = self.group_freight(group, rows, working_cash, rate);
        let forecasts = QuarterlyRoleForecasts {
            trading_company: trade,
            carrier,
        };
        match forecasts.choose(self.ctx, rows, Some(group))? {
            SpecialistRole::TradingCompany => {
                for trade in trades {
                    self.reserve_trade(&trade, 1);
                }
            }
            SpecialistRole::Carrier => {
                for freight in &trips {
                    self.reserve_freight(freight);
                }
            }
        }
        Some(QuarterlyRoleCandidate {
            turn: self.ctx.turn(),
            row,
            forecasts,
            formation: None,
        })
    }

    fn group_trade(
        &mut self,
        group: i32,
        rows: &[i32],
        mut cash: i64,
        rate: i32,
    ) -> (Option<RoleForecast>, Vec<Trade>) {
        let agents = self.ctx.world.get::<AgentTable>();
        let mut sum = empty_forecast(rate);
        let mut trades = Vec::new();
        for &row in rows {
            let home = agents.home[row as usize];
            let reserve = reserved_debt(self.ctx, row);
            let working = agents.cash[row as usize].saturating_sub(reserve);
            let funded = group_funds(self.ctx, group, home, cash);
            let buyer = TradeBuyer {
                row,
                company: Some(group),
                cash: working.saturating_add(funded),
                rate,
                position: None,
            };
            let Some(trade) = self.best_trade(home, buyer) else {
                continue;
            };
            cash -= (trade.working - working).max(0);
            add_forecast(&mut sum, trade.forecast);
            self.reserve_trade(&trade, 1);
            trades.push(trade);
        }
        for trade in &trades {
            self.reserve_trade(trade, -1);
        }
        ((!trades.is_empty()).then_some(sum), trades)
    }

    fn group_freight(
        &mut self,
        group: i32,
        rows: &[i32],
        mut cash: i64,
        rate: i32,
    ) -> (Option<CarrierRoleForecast>, Vec<Freight>) {
        let agents = self.ctx.world.get::<AgentTable>();
        let mut base = empty_forecast(rate);
        let mut trips = Vec::new();
        let mut loads = Vec::new();
        for &row in rows {
            let home = agents.home[row as usize];
            let working = agents.cash[row as usize].saturating_sub(reserved_debt(self.ctx, row));
            let funded = group_funds(self.ctx, group, home, cash);
            let Some(freight) = self.best_freight(
                row,
                home,
                Some(group),
                working.saturating_add(funded),
                rate,
                None,
            ) else {
                continue;
            };
            cash -= (freight.working - working).max(0);
            add_forecast(&mut base, freight.forecast.base);
            trips.extend(&freight.forecast.trips);
            self.reserve_freight(&freight);
            loads.push(freight);
        }
        for freight in &loads {
            self.reservations.used_loads.remove(&freight.load);
            *self
                .reservations
                .shipper_cash
                .entry(freight.load.0)
                .or_default() -= freight.payment;
        }
        (
            (!loads.is_empty()).then_some(CarrierRoleForecast { base, trips }),
            loads,
        )
    }

    fn reserve_trade(&mut self, trade: &Trade, sign: i64) {
        let units = sign * i64::from(trade.units);
        *self.reservations.purchases.entry(trade.source).or_default() += units;
        *self
            .reservations
            .sales
            .entry(trade.destination)
            .or_default() += units;
    }

    fn reserve_freight(&mut self, freight: &Freight) {
        self.reservations.used_loads.insert(freight.load);
        *self
            .reservations
            .shipper_cash
            .entry(freight.load.0)
            .or_default() += freight.payment;
    }

    fn best_trade(&mut self, origin: i32, buyer: TradeBuyer) -> Option<Trade> {
        let routes = self.ctx.services.get::<RouteTable>();
        let start = routes.out_start[origin as usize] as usize;
        let mut best = None;
        for &road in &routes.route_index[start..start + routes.out_count[origin as usize] as usize]
        {
            let destination = routes.to[road as usize];
            if !retail_route(self.ctx, buyer, origin, destination) {
                continue;
            }
            self.compare_route((origin, destination), buyer, &mut best);
        }
        best.map(|(_, trade)| trade)
    }

    fn compare_route(
        &mut self,
        (origin, destination): (i32, i32),
        buyer: TradeBuyer,
        best: &mut Option<(ExpectedProfit, Trade)>,
    ) {
        let market = self.ctx.world.get::<MarketStore>();
        let first = market.market_cell_start[origin as usize] as usize;
        let count = market.market_cell_count[origin as usize] as usize;
        for cell in first..first + count {
            let Some(target) = market.try_find_cell(destination as usize, market.cell_good[cell])
            else {
                continue;
            };
            let Some(trade) = self.trade((origin, destination), (cell, target), buyer) else {
                continue;
            };
            let profit =
                expected_profit(trade.forecast.economics, buyer.rate, ExpectedProfit::ZERO);
            if profit > ExpectedProfit::ZERO && best.as_ref().is_none_or(|(old, _)| profit > *old) {
                *best = Some((profit, trade));
            }
        }
    }

    fn trade(
        &mut self,
        (origin, destination): (i32, i32),
        (source, target): (usize, usize),
        buyer: TradeBuyer,
    ) -> Option<Trade> {
        let ctx = self.ctx;
        let market = ctx.world.get::<MarketStore>();
        let good = market.cell_good[source];
        let price = i64::from(market.price[source]);
        if buyer.cash <= 0 || price <= 0 {
            return None;
        }
        let stock = *self
            .owned_stock
            .entry((source, buyer.row, buyer.company))
            .or_insert_with(|| {
                market.eligible_owned_units(source, Account::Merchant(buyer.row), |seller| {
                    buyer
                        .company
                        .is_none_or(|group| seller != Account::Group(group))
                })
            });
        if let Some(reads) = &mut self.reads {
            reads.purchases.push(source);
        }
        let stock = i64::from(stock)
            - self
                .reservations
                .purchases
                .get(&source)
                .copied()
                .unwrap_or(0);
        if stock <= 0 {
            return None;
        }
        let retail = self.projection(destination, target);
        let distances = ctx.services.get::<crate::world::RoadDistances>();
        let weeks = distances.turns(origin, destination)?;
        let cycle = weeks + distances.turns(destination, origin)?;
        let clearings = (WEEKS_PER_QUARTER - weeks - retail.next_clearance).max(0) / retail.period;
        if let Some(reads) = &mut self.reads {
            reads.sales.push(target);
        }
        let demand = retail.funded_sales * i64::from(clearings)
            - retail.queue.ahead
            - self.reservations.sales.get(&target).copied().unwrap_or(0);
        if demand <= 0 {
            return None;
        }
        let capacity = role_vehicle_room(
            ctx,
            &self.carriage,
            buyer.row,
            (origin, destination, good),
            buyer.projected_home(),
        );
        let cycles = WEEKS_PER_QUARTER / cycle.max(1);
        let units = stock
            .min(demand)
            .min(buyer.cash / price)
            .min(i64::from(market.consign_room(target)))
            .min(i64::from(capacity) * i64::from(cycles))
            .min(i64::from(i32::MAX));
        if units <= 0 {
            return None;
        }
        let quote = |units| {
            self.price_trade(
                (origin, destination),
                (source, target),
                (price, units, capacity),
                retail,
                buyer,
            )
        };
        affordable_trade(units as i32, buyer.cash, quote)
    }

    fn price_trade(
        &self,
        (origin, destination): (i32, i32),
        (source, target): (usize, usize),
        (price, units, capacity): (i64, i32, i32),
        retail: RetailProjection,
        buyer: TradeBuyer,
    ) -> Option<Trade> {
        let ctx = self.ctx;
        let market = ctx.world.get::<MarketStore>();
        let config = &ctx.services.database.config;
        let nodes = ctx.services.get::<NodeTable>();
        let from = node_currency(nodes, origin) as usize;
        let to = node_currency(nodes, destination) as usize;
        let fx = ctx.world.get::<CurrencyState>();
        let sell = match retail.price {
            RetailPrice::Anchor(n) | RetailPrice::Observed(n) => n,
        };
        let unit_value = fx.convert(sell, to, from);
        if unit_value <= 0 {
            return None;
        }
        let load = CarriageLoad {
            shipper: Account::Merchant(buyer.row),
            source_holder: facility_market_holder(origin),
            origin,
            destination,
            intake: CarriageIntake::MarketShelf,
            good: market.cell_good[source],
            units,
            unit_value,
            latest_deadline: ctx.turn() + WEEKS_PER_QUARTER,
        };
        let (trip_cost, loss_risk) = trading_trip(
            ctx,
            &self.carriage,
            buyer.row,
            load,
            capacity,
            buyer.projected_home(),
        )?;
        let purchase = price.checked_mul(i64::from(units))?;
        let operating = trip_cost;
        let working = purchase.checked_add(operating)?;
        let (gross, storage) = shelf_return(ctx, retail, load, price);
        let taxable = i64::from(units).min(retail.queue.taxed);
        let market_tax = config
            .luxury_tax
            .mul_int(gross * taxable / i64::from(units));
        let hq = buyer.position.map_or_else(
            || {
                buyer.company.map_or(origin, |group| {
                    ctx.world.get::<GroupTable>().node[group as usize]
                })
            },
            |at| at.headquarters,
        );
        let to_hq = fx.rate(from, node_currency(nodes, hq) as usize);
        let money = |coins| TaxAmount::from_raw(i128::from(coins) * i128::from(to_hq.raw()));
        Some(Trade {
            forecast: RoleForecast {
                economics: ProfitForecast {
                    revenue: money(gross),
                    purchase_cost: money(purchase),
                    operating_costs: money(operating + market_tax + storage),
                    ..ProfitForecast::default()
                },
                rate_permille: buyer.rate,
                loss_risk,
            },
            working,
            source,
            destination: target,
            units,
        })
    }
}

fn affordable_trade(units: i32, cash: i64, quote: impl Fn(i32) -> Option<Trade>) -> Option<Trade> {
    let full = quote(units)?;
    if full.working <= cash {
        return Some(full);
    }
    let mut low = 0;
    let mut high = units - 1;
    let mut affordable = None;
    while low < high {
        let middle = high - (high - low) / 2;
        let trade = quote(middle)?;
        if trade.working <= cash {
            low = middle;
            affordable = Some(trade);
        } else {
            high = middle - 1;
        }
    }
    affordable
}

fn shelf_return(
    ctx: &SimContext,
    retail: RetailProjection,
    load: CarriageLoad,
    intake: i64,
) -> (i64, i64) {
    let config = &ctx.services.database.config;
    let stock = retail.queue.ahead + i64::from(load.units);
    let weeks = (i64::from(retail.next_clearance)
        + stock / retail.funded_sales.max(1) * i64::from(retail.period))
    .min(i64::from(WEEKS_PER_QUARTER));
    let cover = (retail.funded_sales / i64::from(retail.period)).max(1)
        * i64::from(config.market_decay_cover_weeks);
    let raw = ctx.world.get::<MarketStore>().good_raw[load.good as usize] != 0;
    let loss = if raw && stock >= cover {
        (i64::from(config.market_decay_permille) * weeks).min(1_000)
    } else {
        0
    };
    let units = i64::from(load.units);
    let gross = (i128::from(load.unit_value) * i128::from(units) * i128::from(1_000 - loss) / 1_000)
        .min(i128::from(i64::MAX)) as i64;
    let storage = (i128::from(intake)
        * i128::from(units)
        * i128::from(weeks)
        * i128::from(config.market_storage_permille_per_week)
        / 1_000)
        .min(i128::from(i64::MAX)) as i64;
    (gross, storage)
}

impl TradeBuyer {
    fn projected_home(self) -> bool {
        self.position.is_some_and(|at| at.projected_home)
    }
}

fn retail_route(ctx: &SimContext, buyer: TradeBuyer, home: i32, destination: i32) -> bool {
    use fes_core::{det::det_hash, DetRandom};
    let nodes = ctx.services.get::<NodeTable>();
    // The funded household projection is executable in the row's own currency.
    if node_currency(nodes, home) != node_currency(nodes, destination) {
        return false;
    }
    let row = buyer.row;
    if role_mode(ctx, row, buyer.projected_home().then_some(home))
        != Some(crate::agents::intermediation::carriage::CarriageMode::Detailed)
    {
        return true;
    }
    let banks = ctx.services.get::<NodeBanks>();
    let config = &ctx.services.database.config;
    if banks.nation_of(nodes, home) != banks.nation_of(nodes, destination)
        && !DetRandom::for_key(
            ctx.seed(),
            0,
            det_hash::of("agents.licenses.international"),
            row,
            0,
        )
        .chance_permille(config.international_merchant_permille)
    {
        return false;
    }
    let agents = ctx.world.get::<AgentTable>();
    let traits = crate::agents::MerchantTraitTable::new(config);
    let level = traits.range_level[agents.trait_id[row as usize] as usize];
    let mut ancestor = home;
    while nodes.level_of(ancestor) as i32 > level && nodes.parent[ancestor as usize] >= 0 {
        ancestor = nodes.parent[ancestor as usize];
    }
    let mut at = destination;
    while at >= 0 {
        if at == ancestor {
            return true;
        }
        at = nodes.parent[at as usize];
    }
    false
}

fn forecast_rate(ctx: &SimContext, company: Option<i32>, home: i32) -> i32 {
    let week = ctx.turn();
    if let Some(group) = company {
        return company_rate(ctx, group, week);
    }
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), home);
    if nation < 0 {
        return 0;
    }
    let initial = ctx.services.database.config.tax_company.mul_int(1_000) as i32;
    ctx.world
        .get::<ContractTable>()
        .company_tax
        .rate_at(nation, week, initial)
}

fn reserved_debt(ctx: &SimContext, row: i32) -> i64 {
    let world = &ctx.world;
    let home = world.get::<AgentTable>().home[row as usize];
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let Some((currency, balance)) = merchant_loan(world, nodes, banks, row) else {
        return 0;
    };
    let loans = world.get::<NpcLoanTable>();
    let index = loans
        .find(crate::agents::bank_npc::merchant_borrower(row))
        .expect("existing merchant loan");
    let due = loans.due[index]
        .saturating_add(loans.weekly_payment[index].saturating_mul(i64::from(WEEKS_PER_QUARTER)))
        .min(balance)
        .max(0);
    world.get::<CurrencyState>().convert(
        due,
        currency as usize,
        node_currency(nodes, home) as usize,
    )
}

fn empty_forecast(rate_permille: i32) -> RoleForecast {
    RoleForecast {
        economics: ProfitForecast::default(),
        rate_permille,
        loss_risk: fes_core::Fx::ZERO,
    }
}

fn add_forecast(sum: &mut RoleForecast, forecast: RoleForecast) {
    let a = &mut sum.economics;
    let b = forecast.economics;
    a.revenue = TaxAmount::from_raw(a.revenue.raw() + b.revenue.raw());
    a.purchase_cost = TaxAmount::from_raw(a.purchase_cost.raw() + b.purchase_cost.raw());
    a.operating_costs = TaxAmount::from_raw(a.operating_costs.raw() + b.operating_costs.raw());
    sum.loss_risk = sum.loss_risk.max(forecast.loss_risk);
}

fn group_funds(ctx: &SimContext, group: i32, home: i32, cash: i64) -> i64 {
    let headquarters = ctx.world.get::<GroupTable>().node[group as usize];
    let nodes = ctx.services.get::<NodeTable>();
    if node_currency(nodes, headquarters) == node_currency(nodes, home) {
        cash
    } else {
        0
    }
}

fn group_working_cash(ctx: &SimContext, group: i32) -> i64 {
    let account = Account::Group(group);
    group_working_cash_at(
        ctx,
        group,
        account.node(&ctx.world),
        ctx.world.get::<GroupTable>().cash[group as usize],
    )
}

fn group_working_cash_at(ctx: &SimContext, group: i32, headquarters: i32, balance: i64) -> i64 {
    let table = ctx.world.get::<ContractTable>();
    let account = Account::Group(group);
    let currency = node_currency(ctx.services.get::<NodeTable>(), headquarters);
    let fx = ctx.world.get::<CurrencyState>();
    let due: i64 = table
        .intermediation
        .debts
        .iter()
        .filter(|debt| debt.debtor == account)
        .map(|debt| fx.convert(debt.outstanding, debt.currency as usize, currency as usize))
        .sum();
    balance.saturating_sub(due).max(0)
}

fn live_loads(market: &mut Opportunities<'_>, origins: Option<&BTreeSet<i32>>) {
    scan_loads(
        market,
        origins,
        market.ctx.world.get::<MarketStore>().titled_lots(),
    );
}
fn scan_loads(
    market: &mut Opportunities<'_>,
    origins: Option<&BTreeSet<i32>>,
    lots: impl Iterator<Item = (usize, crate::economy::markets::LotFill)>,
) {
    let ctx = market.ctx;
    let store = ctx.world.get::<MarketStore>();
    let routes = ctx.services.get::<RouteTable>();
    for (cell, lot) in lots {
        if !matches!(lot.owner, Account::Facility(_)) || lot.agency.is_some() {
            continue;
        }
        let origin = store.market_for_cell(cell);
        if origins.is_some_and(|origins| !origins.contains(&origin)) {
            continue;
        }
        let Some(fill) = store.quote_named_lot(cell, lot.owner, lot.sequence, lot.units) else {
            continue;
        };
        let Some(cash) = lot.owner.spendable(&ctx.world).filter(|&cash| cash > 0) else {
            continue;
        };
        let good = store.cell_good[cell];
        let start = routes.out_start[origin as usize] as usize;
        let mut best = None;
        for &road in &routes.route_index[start..start + routes.out_count[origin as usize] as usize]
        {
            let destination = routes.to[road as usize];
            let Some(target) = store.try_find_cell(destination as usize, good) else {
                continue;
            };
            let retail = market.projection(destination, target);
            let surplus =
                (retail.funded_sales - retail.queue.ahead).clamp(0, i64::from(i32::MAX)) as i32;
            let units = fill.units.min(surplus).min(retail.queue.room);
            let sell = match retail.price {
                RetailPrice::Anchor(n) | RetailPrice::Observed(n) => n,
            };
            let nodes = ctx.services.get::<NodeTable>();
            let fx = ctx.world.get::<CurrencyState>();
            let from = node_currency(nodes, destination) as usize;
            let to = node_currency(nodes, lot.owner.node(&ctx.world)) as usize;
            if units <= 0 || sell <= 0 {
                continue;
            }
            let load = CarriageLoad {
                shipper: lot.owner,
                source_holder: facility_market_holder(origin),
                origin,
                destination,
                intake: CarriageIntake::MarketShelf,
                good,
                units,
                unit_value: fx.convert(sell, from, to),
                latest_deadline: ctx.turn() + WEEKS_PER_QUARTER,
            };
            let amount = i128::from(load.unit_value) * i128::from(load.units);
            if best.as_ref().is_none_or(|(old, _)| amount > *old) {
                best = Some((amount, load));
            }
        }
        if let Some((_, load)) = best {
            market
                .loads
                .entry(origin)
                .or_default()
                .push(((lot.owner, lot.sequence), (load, cash)));
        }
    }
}

#[cfg(feature = "testing")]
impl RoleReservations {
    pub(crate) fn is_empty(&self) -> bool {
        self.used_loads.is_empty()
            && self.shipper_cash.is_empty()
            && self.purchases.is_empty()
            && self.sales.is_empty()
    }
}

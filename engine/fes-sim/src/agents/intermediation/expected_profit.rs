//! Shared economic forecasts. All inputs in a comparison use the same currency
//! and horizon. Forecasts do not post transactions or create tax accruals.

use super::carriage::role::{role_mode, RolePosition};
use super::carriage::utilisation::{entrant_utilisation, group_headquarters, group_utilisation};
use super::carriage::{hire_row_upkeep, projected_cost};
use super::tax::TaxAmount;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::{AgentTable, GroupTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::CurrencyState;
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use fes_core::Fx;
use std::cmp::Reverse;

/// A venture's stand-alone earnings and deductible costs. Include a projected
/// loss of sales from spoilage only once, in revenue or in costs.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfitForecast {
    pub revenue: TaxAmount,
    pub purchase_cost: TaxAmount,
    /// Retail luxury tax for wholesale resale, freight, storage and other
    /// deductible operating costs. A foregone return is separate.
    pub operating_costs: TaxAmount,
    pub purchase_borrowing: i64,
    pub incremental_interest: TaxAmount,
}

/// An expected gain in Q16 coins multiplied by 1,000. The extra precision
/// preserves fractional tax without rounding to the cash settlement unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExpectedProfit(i128);

impl ExpectedProfit {
    pub const ZERO: Self = Self(0);

    pub(crate) fn net_of(self, baseline: Self) -> Self {
        Self(self.0 - baseline.0)
    }

    pub(crate) fn plus(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }

    pub(crate) fn in_currency(self, rate: Fx) -> Self {
        Self(self.0 * i128::from(rate.raw()) / i128::from(Fx::ONE_RAW))
    }
}

/// A retail intake forecast in the stock owner's currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RetailDelivery {
    pub market: i32,
    pub weeks: i32,
    pub surviving_share: i128,
    pub freight: TaxAmount,
}

/// Apply the company's announced rate at the forecast's taxable date. Use
/// rate zero for an actor outside company tax. First call this with a zero
/// alternative for each feasible competing use of the same own cash. Then
/// compare the venture against the best after-tax result, including idle cash.
pub fn expected_profit(
    venture: ProfitForecast,
    company_rate_permille: i32,
    alternative_after_tax: ExpectedProfit,
) -> ExpectedProfit {
    assert_eq!(venture.purchase_borrowing, 0);
    assert_eq!(venture.incremental_interest, TaxAmount::default());
    assert!((0..=1_000).contains(&company_rate_permille));
    let taxable_profit = venture.revenue.raw()
        - venture.purchase_cost.raw()
        - venture.operating_costs.raw()
        - venture.incremental_interest.raw();
    let tax = taxable_profit.max(0) * i128::from(company_rate_permille);
    ExpectedProfit(taxable_profit * 1_000 - tax - alternative_after_tax.0.max(0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialistRole {
    TradingCompany,
    Carrier,
}

/// One feasible quarterly opportunity, priced in the entrant's home or company's HQ currency.
#[derive(Clone, Copy, Debug)]
pub struct RoleForecast {
    pub economics: ProfitForecast,
    pub rate_permille: i32,
    pub loss_risk: Fx,
}

/// A feasible entrusted trip. The given cost covers route fees in the row's home currency.
#[derive(Clone, Copy, Debug)]
pub struct RoleCarriage {
    pub row: i32,
    pub travel_weeks: i32,
    pub route_cost: i64,
}

/// Quarterly freight revenue after expected loss, and the operating costs and liabilities.
/// The costs for the listed trips are calculated separately from the base economics.
#[derive(Clone, Debug)]
pub struct CarrierRoleForecast {
    pub base: RoleForecast,
    pub trips: Vec<RoleCarriage>,
}

/// Same-quarter alternatives already screened by the caller for cash, debt and capacity.
#[derive(Clone, Debug, Default)]
pub struct QuarterlyRoleForecasts {
    pub trading_company: Option<RoleForecast>,
    pub carrier: Option<CarrierRoleForecast>,
}

impl QuarterlyRoleForecasts {
    /// Compare stand-alone after-tax returns, then risk. On a full tie keep the current role
    /// when applicable. An entrant breaks a full tie in favor of trade.
    pub fn choose(
        &self,
        ctx: &SimContext,
        rows: &[i32],
        group: Option<i32>,
    ) -> Option<SpecialistRole> {
        let current = match group.and_then(|id| ctx.world.get::<GroupTable>().kind.get(id as usize))
        {
            Some(&KIND_TRADING_COMPANY) => Some(SpecialistRole::TradingCompany),
            Some(&KIND_CARRIER) => Some(SpecialistRole::Carrier),
            _ => None,
        };
        let carrier = self
            .carrier
            .as_ref()
            .and_then(|forecast| forecast.priced(ctx, rows, group, None));
        [
            (SpecialistRole::TradingCompany, self.trading_company),
            (SpecialistRole::Carrier, carrier),
        ]
        .into_iter()
        .filter_map(|(role, forecast)| {
            let forecast = forecast?;
            let profit = expected_profit(
                forecast.economics,
                forecast.rate_permille,
                ExpectedProfit::ZERO,
            );
            let rank = (
                profit,
                Reverse(forecast.loss_risk),
                current == Some(role),
                role == SpecialistRole::TradingCompany,
            );
            (profit > ExpectedProfit::ZERO).then_some((role, rank))
        })
        .max_by_key(|&(_, rank)| rank)
        .map(|(role, _)| role)
    }
}

impl CarrierRoleForecast {
    pub(crate) fn profit(
        &self,
        ctx: &SimContext,
        rows: &[i32],
        group: Option<i32>,
        utilisation: (i64, i64),
    ) -> Option<ExpectedProfit> {
        let forecast = self.priced(ctx, rows, group, Some(utilisation))?;
        Some(expected_profit(
            forecast.economics,
            forecast.rate_permille,
            ExpectedProfit::ZERO,
        ))
    }

    pub(crate) fn priced_at(
        &self,
        ctx: &SimContext,
        row: i32,
        position: RolePosition,
        utilisation: (i64, i64),
    ) -> Option<RoleForecast> {
        self.price_trips(
            ctx,
            &[row],
            position.headquarters,
            utilisation,
            Some(position),
        )
    }

    fn priced(
        &self,
        ctx: &SimContext,
        rows: &[i32],
        group: Option<i32>,
        utilisation: Option<(i64, i64)>,
    ) -> Option<RoleForecast> {
        let agents = ctx.world.get::<AgentTable>();
        let (headquarters, utilisation) = match group {
            Some(group) => (
                group_headquarters(ctx, group)?,
                utilisation.unwrap_or_else(|| group_utilisation(ctx, group)),
            ),
            None => {
                let home = *agents.home.get(*rows.first()? as usize)?;
                (
                    home,
                    utilisation.unwrap_or_else(|| entrant_utilisation(ctx, home, rows)),
                )
            }
        };
        self.price_trips(ctx, rows, headquarters, utilisation, None)
    }

    fn price_trips(
        &self,
        ctx: &SimContext,
        rows: &[i32],
        headquarters: i32,
        utilisation: (i64, i64),
        position: Option<RolePosition>,
    ) -> Option<RoleForecast> {
        let agents = ctx.world.get::<AgentTable>();
        let nodes = ctx.services.get::<NodeTable>();
        let currency = node_currency(nodes, headquarters) as usize;
        let rates = ctx.world.get::<CurrencyState>();
        let wage = ctx.services.database.config.labor_weekly_wage;
        let mut forecast = self.base;
        let mut costs = forecast.economics.operating_costs.raw();
        for trip in &self.trips {
            if !rows.contains(&trip.row)
                || !(1..=WEEKS_PER_QUARTER).contains(&trip.travel_weeks)
                || trip.route_cost < 0
            {
                return None;
            }
            let home = position.map_or(agents.home[trip.row as usize], |at| at.home);
            let mode = role_mode(
                ctx,
                trip.row,
                position.filter(|at| at.projected_home).map(|at| at.home),
            )?;
            let home = node_currency(nodes, home) as usize;
            let raw = projected_cost(
                mode,
                wage,
                hire_row_upkeep(ctx, trip.row as usize),
                trip.travel_weeks,
                utilisation,
                trip.route_cost,
            );
            costs += raw * i128::from(rates.rate(home, currency).raw()) / i128::from(Fx::ONE_RAW);
        }
        forecast.economics.operating_costs = TaxAmount::from_raw(costs);
        Some(forecast)
    }
}

pub(crate) struct WholesaleMargin {
    pub revenue: TaxAmount,
    pub operating_costs: TaxAmount,
    pub rate_permille: i32,
}

/// The caller screens access and other feasibility requirements before quoting.
pub(crate) struct FeasibleAlternative {
    pub forecast: ProfitForecast,
    pub own_cash: i64,
    pub rate_permille: i32,
    pub sale_weeks: i32,
}

/// Highest profitable whole-coin bid using only the buyer's own cash.
pub(crate) fn marginal_bid(
    margin: WholesaleMargin,
    cash: i64,
    sale_weeks: i32,
    alternatives: &[FeasibleAlternative],
) -> i64 {
    let mut lower = 0;
    let mut upper = cash.max(0);
    // As the bid rises, the wholesale return falls and the set of eligible
    // alternatives can only grow. Zero represents the absence of a bid.
    while lower < upper {
        let bid = upper - (upper - lower) / 2;
        let alternative_after_tax = alternatives
            .iter()
            .filter(|alternative| {
                alternative.own_cash <= bid && alternative.sale_weeks <= sale_weeks
            })
            .map(|alternative| {
                expected_profit(
                    alternative.forecast,
                    alternative.rate_permille,
                    ExpectedProfit::ZERO,
                )
            })
            .max()
            .unwrap_or_default()
            .max(ExpectedProfit::ZERO);
        let forecast = ProfitForecast {
            revenue: margin.revenue,
            purchase_cost: TaxAmount::from_coins(bid),
            operating_costs: margin.operating_costs,
            ..ProfitForecast::default()
        };
        if expected_profit(forecast, margin.rate_permille, alternative_after_tax)
            > ExpectedProfit::ZERO
        {
            lower = bid;
        } else {
            upper = bid - 1;
        }
    }
    lower
}

/// Detailed mode uses the encounter chance at the quoted cargo value.
/// Aggregate mode uses the combined expected loss on the route.
#[derive(Clone, Copy, Debug)]
pub enum FreightRisk {
    Detailed {
        encounter_chance: Fx,
        cargo_loss_share: Fx,
    },
    Aggregate {
        route_loss: Fx,
    },
}

/// Expected earnings on the original freight quote, before operating costs.
pub fn freight_revenue(whole_coin_quote: i64, risk: FreightRisk) -> TaxAmount {
    let loss = match risk {
        FreightRisk::Detailed {
            encounter_chance,
            cargo_loss_share,
        } => Fx::from_raw((encounter_chance * cargo_loss_share).raw() / 2),
        FreightRisk::Aggregate { route_loss } => route_loss,
    };
    let delivered = (Fx::ONE - loss).clamp(Fx::ZERO, Fx::ONE);
    TaxAmount::from_raw(i128::from(whole_coin_quote) * i128::from(delivered.raw()))
}

/// Route costs and fault exposure in the principal's currency. Fault weeks
/// exclude raids and time waiting for a valid intake to accept goods.
pub(crate) struct FreightForecast {
    pub risk: FreightRisk,
    pub costs: TaxAmount,
    pub fault_damages: TaxAmount,
    pub fault_weeks: i32,
    pub weekly_penalty_permille: i32,
    pub receipt_fee: Fx,
    pub tax_permille: i32,
}

impl FreightForecast {
    pub(crate) fn profit_at(&self, freight: i64) -> ExpectedProfit {
        let revenue = freight_revenue(freight, self.risk);
        let unit = freight_revenue(1, self.risk).raw();
        let scale = i128::from(Fx::ONE_RAW);
        let receipt_fee = unit * i128::from(self.receipt_fee.raw()) / scale;
        let penalty =
            (i64::from(self.fault_weeks) * i64::from(self.weekly_penalty_permille)).clamp(0, 1_000);
        // Retain expected fractional liability in the forecast. Settlement floors
        // the actual penalty only after the incurred fault weeks are known.
        let unit_cost = receipt_fee + i128::from(penalty) * scale / 1_000;
        expected_profit(
            ProfitForecast {
                revenue,
                operating_costs: TaxAmount::from_raw(
                    self.costs.raw() + self.fault_damages.raw() + i128::from(freight) * unit_cost,
                ),
                ..ProfitForecast::default()
            },
            self.tax_permille,
            ExpectedProfit::ZERO,
        )
    }

    /// Minimum affordable whole-coin freight giving strictly positive after-tax profit.
    pub(crate) fn minimum_freight(&self, cash: i64) -> Option<i64> {
        if cash <= 0 || self.profit_at(cash) <= ExpectedProfit::ZERO {
            return None;
        }
        let mut lower = 1;
        let mut upper = cash;
        while lower < upper {
            let freight = lower + (upper - lower) / 2;
            if self.profit_at(freight) > ExpectedProfit::ZERO {
                upper = freight;
            } else {
                lower = freight + 1;
            }
        }
        Some(lower)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
    use crate::agents::intermediation::{GroupMetadata, TaxRegime};
    use crate::agents::{ContractTable, LodState};
    use crate::world::NodeBanks;
    use crate::{SimClock, Simulation, SimulationBuilder};
    use fes_core::{testing::free_data_dir, SimDetail};
    use fes_data::{database::GameDatabase, FileDataSource, MapDef};

    #[test]
    fn wholesale_bid_stops_at_the_last_profitable_or_affordable_coin() {
        let quote = |cash, operating_costs| {
            marginal_bid(
                WholesaleMargin {
                    revenue: TaxAmount::from_coins(10),
                    operating_costs: TaxAmount::from_coins(operating_costs),
                    rate_permille: 200,
                },
                cash,
                1,
                &[],
            )
        };
        assert_eq!(quote(10, 0), 9);
        assert_eq!(quote(5, 0), 5);
        assert_eq!(quote(10, 2), 7);
        assert_eq!(quote(10, 10), 0);
        assert_eq!(quote(0, 0), 0);
    }

    #[test]
    fn wholesale_bid_compares_eligible_after_tax_returns() {
        let alternative = |revenue, own_cash, sale_weeks| FeasibleAlternative {
            forecast: ProfitForecast {
                revenue: TaxAmount::from_coins(revenue),
                purchase_cost: TaxAmount::from_coins(own_cash),
                ..ProfitForecast::default()
            },
            own_cash,
            rate_permille: 200,
            sale_weeks,
        };
        let alternatives = [
            alternative(10, 1, 1),
            alternative(100, 3, 1),
            alternative(100, 1, 2),
        ];
        let quote = |alternatives: &[FeasibleAlternative]| {
            marginal_bid(
                WholesaleMargin {
                    revenue: TaxAmount::from_coins(11),
                    operating_costs: TaxAmount::default(),
                    rate_permille: 200,
                },
                10,
                1,
                alternatives,
            )
        };
        assert_eq!(quote(&alternatives[..1]), 1);
        assert_eq!(quote(&alternatives[1..]), 2);
        assert_eq!(quote(&alternatives), 1);
    }

    #[test]
    fn compares_both_feasible_returns_after_tax() {
        let venture = ProfitForecast {
            revenue: TaxAmount::from_coins(10),
            ..ProfitForecast::default()
        };
        let alternative = ProfitForecast {
            revenue: TaxAmount::from_coins(9),
            ..ProfitForecast::default()
        };
        let coins = i128::from(Fx::ONE_RAW);
        let alternative_after_tax = expected_profit(alternative, 200, ExpectedProfit::ZERO);
        assert_eq!(alternative_after_tax, ExpectedProfit(7_200 * coins));
        assert_eq!(
            expected_profit(venture, 200, ExpectedProfit::ZERO),
            ExpectedProfit(8_000 * coins)
        );
        assert_eq!(
            expected_profit(venture, 200, alternative_after_tax),
            ExpectedProfit(800 * coins)
        );
    }

    #[test]
    fn losses_neither_earn_a_tax_credit_nor_outperform_idle_cash() {
        let loss = ProfitForecast {
            revenue: TaxAmount::from_coins(4),
            purchase_cost: TaxAmount::from_coins(6),
            ..ProfitForecast::default()
        };
        let standalone = expected_profit(loss, 200, ExpectedProfit::ZERO);
        assert_eq!(standalone, ExpectedProfit(-2_000 * i128::from(Fx::ONE_RAW)));
        assert_eq!(expected_profit(loss, 200, standalone), standalone);
    }

    #[test]
    fn expected_freight_applies_each_modes_delivery_ratio() {
        let detailed = FreightRisk::Detailed {
            encounter_chance: Fx::from_permille(500),
            cargo_loss_share: Fx::from_permille(500),
        };
        let aggregate = FreightRisk::Aggregate {
            route_loss: Fx::from_permille(250),
        };
        assert_eq!(freight_revenue(80, detailed), TaxAmount::from_coins(70));
        assert_eq!(freight_revenue(80, aggregate), TaxAmount::from_coins(60));
    }

    #[test]
    fn freight_search_finds_the_first_profitable_coin_after_fees_and_liability() {
        let forecast = FreightForecast {
            risk: FreightRisk::Aggregate {
                route_loss: Fx::from_permille(250),
            },
            costs: TaxAmount::from_coins(30),
            fault_damages: TaxAmount::from_coins(10),
            fault_weeks: 2,
            weekly_penalty_permille: 15,
            receipt_fee: Fx::from_permille(50),
            tax_permille: 200,
        };
        let freight = forecast.minimum_freight(100).unwrap();
        assert_eq!(freight, 59);
        assert!(forecast.profit_at(freight) > ExpectedProfit::ZERO);
        assert!(forecast.profit_at(freight - 1) <= ExpectedProfit::ZERO);
        assert_eq!(forecast.minimum_freight(freight - 1), None);
    }

    #[test]
    fn quarterly_role_choice_prices_the_entrants_home_and_first_carrier_quarter_in_both_modes() {
        for (mode, detail, carrier_cost, expected) in [
            (1, SimDetail::Detailed, 54, SpecialistRole::TradingCompany),
            (2, SimDetail::Aggregate, 50, SpecialistRole::Carrier),
        ] {
            let mut sim = role_fixture(mode);
            let ctx = sim.context_mut();
            ctx.services.get_mut::<LodState>().detail.fill(detail as u8);
            let (rows, home, foreign) = prospective_entrants(ctx);
            let [first, second] = rows;
            let duplicate_rows = [first, second, first];
            let mut roles = QuarterlyRoleForecasts {
                trading_company: Some(role_forecast(58, 0, 100)),
                carrier: Some(CarrierRoleForecast {
                    base: role_forecast(110, 0, 200),
                    trips: vec![RoleCarriage {
                        row: first,
                        travel_weeks: 2,
                        route_cost: 6,
                    }],
                }),
            };
            assert_eq!(entrant_utilisation(ctx, home, &duplicate_rows), (13, 26));
            assert_eq!(roles.choose(ctx, &duplicate_rows, None), Some(expected));

            let carrier = new_carrier(ctx, rows, home, foreign);
            assert_eq!(group_utilisation(ctx, carrier), (13, 26));
            assert_eq!(roles.choose(ctx, &rows, Some(carrier)), Some(expected));

            roles.trading_company = Some(role_forecast(10, 100, 200));
            roles.carrier.as_mut().unwrap().base = role_forecast(carrier_cost + 12, 250, 100);
            assert_eq!(
                roles.choose(ctx, &rows, Some(carrier)),
                Some(SpecialistRole::Carrier)
            );
            roles.carrier.as_mut().unwrap().base.loss_risk = Fx::from_permille(300);
            assert_eq!(
                roles.choose(ctx, &rows, Some(carrier)),
                Some(SpecialistRole::TradingCompany)
            );
            roles.trading_company = Some(role_forecast(0, 0, 0));
            assert_eq!(
                roles.choose(ctx, &rows, Some(carrier)),
                Some(SpecialistRole::Carrier)
            );
            roles.carrier.as_mut().unwrap().base = role_forecast(carrier_cost, 0, 0);
            assert_eq!(roles.choose(ctx, &rows, Some(carrier)), None);
        }
    }

    #[test]
    fn quarterly_carrier_entry_uses_observed_carrier_weeks_when_available() {
        let mut sim = role_fixture(1);
        let ctx = sim.context_mut();
        let (rows, home, foreign) = prospective_entrants(ctx);
        let incumbent = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_CARRIER, home, -1, 0, false);
        for previous in [6, 4, 8] {
            let agents = ctx.world.get_mut::<AgentTable>();
            let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
            agents.group[row] = incumbent;
            let record = ctx
                .world
                .get_mut::<ContractTable>()
                .intermediation
                .row_trip_weeks
                .entry(row as i32)
                .or_default();
            record.observed = true;
            record.previous = previous;
        }
        assert_eq!(entrant_utilisation(ctx, home, &rows), (18, 39));
        let carrier = new_carrier(ctx, rows, home, foreign);
        assert_eq!(group_utilisation(ctx, carrier), (18, 65));
    }

    fn role_fixture(mode: i32) -> Simulation {
        let source = FileDataSource::new(free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        db.config.lod_mode = mode;
        db.config.labor_weekly_wage = 10;
        db.config.merchant_upkeep.fill(2);
        db.config.merchant_vehicle_cost.fill(Fx::ONE);
        db.config.merchant_traits_enabled = false;
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build_seeded_fixture()
            .unwrap();
        sim.context_mut().world.get_mut::<SimClock>().turn = 26;
        sim
    }

    fn prospective_entrants(ctx: &mut SimContext) -> ([i32; 2], i32, i32) {
        let agents = ctx.world.get::<AgentTable>();
        let home = agents.home[0];
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let nation = banks.nation_of(nodes, home);
        let foreign = *agents
            .home
            .iter()
            .find(|&&node| banks.nation_of(nodes, node) != nation)
            .unwrap();
        let foreign_nation = banks.nation_of(nodes, foreign);
        let previous =
            ctx.world
                .get_mut::<GroupTable>()
                .add(KIND_PRIVATE_ENTERPRISE, foreign, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let rows = std::array::from_fn(|_| {
            let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0);
            agents.node[row] = foreign;
            agents.group[row] = previous;
            row as i32
        });
        let compared = &mut ctx
            .world
            .get_mut::<ContractTable>()
            .intermediation
            .jurisdiction_compared_trip_weeks;
        compared.entry(nation).or_default().previous = 13;
        compared.entry(foreign_nation).or_default().previous = 26;
        (rows, home, foreign)
    }

    fn new_carrier(ctx: &mut SimContext, rows: [i32; 2], home: i32, foreign: i32) -> i32 {
        let carrier = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_CARRIER, foreign, -1, 0, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        for row in rows {
            agents.group[row as usize] = carrier;
        }
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .groups
            .insert(
                carrier,
                GroupMetadata {
                    headquarters: home,
                    tax_regime: TaxRegime::Quarterly,
                    regime_effective_quarter: 2,
                },
            );
        carrier
    }

    fn role_forecast(revenue: i64, rate_permille: i32, risk: i64) -> RoleForecast {
        RoleForecast {
            economics: ProfitForecast {
                revenue: TaxAmount::from_coins(revenue),
                ..ProfitForecast::default()
            },
            rate_permille,
            loss_risk: Fx::from_permille(risk),
        }
    }
}

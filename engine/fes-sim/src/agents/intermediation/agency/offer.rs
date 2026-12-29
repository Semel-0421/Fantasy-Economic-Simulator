//! Quote and accept one trading-company sales agency on live titled stock.

use super::{amount_in, sign, ShelfAgreement};
use crate::agents::demand_forecast::{RetailPrice, RetailProjection};
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::dispatch::{
    agency_leg_room, has_agency_room, holder_node, screen_agency_leg, sign_agency_leg,
    DetailedOrder,
};
use crate::agents::intermediation::carriage::CarriageQuoteInputs;
use crate::agents::intermediation::carriage::{
    agency_leg, approved_terms, company_rate, facility_market_holder, licensed_for_load,
    AgencyLegEconomics, CarriageLoad, CarriageMode,
};
use crate::agents::intermediation::expected_profit::{
    expected_profit, ExpectedProfit, ProfitForecast, RetailDelivery,
};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::tax::{quarterly_taxpayer, TaxAmount};
use crate::agents::intermediation::{CarriageIntake, RiskTerms};
use crate::agents::merchants::exits::dormancy::rests;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::markets::{lot_owner_currency, LotFill};
use crate::economy::settlement::{charges_seller, market_operator};
use crate::economy::{CurrencyState, MarketStore};
use crate::seasons::spoilage::survival_permille;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, RoadDistances};
use crate::{SimContext, SimError};
use fes_core::Fx;
use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BTreeMap;

const SCALE: i128 = Fx::ONE_RAW as i128;

/// Titled goods available from a particular physical holder. The accepted
/// quantity may be smaller than requested when the carrying row has less room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgencyLoad {
    pub consignor: Account,
    pub source_holder: i32,
    pub origin: i32,
    pub good: i32,
    pub units: i32,
}

/// A one-round V46 offer with a fixed sale destination and carrying row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgencyQuote {
    load: AgencyLoad,
    agent_row: i32,
    issued: i32,
    agreement: ShelfAgreement,
    order: DetailedOrder,
    mode: CarriageMode,
    own_vehicle: bool,
    owner_gain: ExpectedProfit,
    agent_gain: ExpectedProfit,
    facility_return: ExpectedProfit,
    carry_cost: TaxAmount,
}

impl AgencyQuote {
    pub fn agreement(&self) -> &ShelfAgreement {
        &self.agreement
    }

    pub fn order(&self) -> &DetailedOrder {
        &self.order
    }

    pub fn is_own_vehicle(&self) -> bool {
        self.own_vehicle
    }

    pub(crate) fn facility_return(&self) -> ExpectedProfit {
        self.facility_return
    }

    /// Accept exactly the quoted terms after checking current stock, demand,
    /// price, licences, capacity and agent cash. Returns the agency contract ID.
    pub fn accept(self, ctx: &mut SimContext) -> Result<i32, SimError> {
        self.accept_order(ctx, None, None)
    }

    pub(crate) fn accept_market_fill(
        self,
        ctx: &mut SimContext,
        fill: LotFill,
        inputs: Option<&CarriageQuoteInputs>,
    ) -> Result<i32, SimError> {
        self.accept_order(ctx, Some(fill), inputs)
    }

    fn accept_order(
        self,
        ctx: &mut SimContext,
        fill: Option<LotFill>,
        inputs: Option<&CarriageQuoteInputs>,
    ) -> Result<i32, SimError> {
        if self.issued != ctx.turn()
            || quote_agency_with_inputs(ctx, self.load, self.agent_row, inputs, None, None).as_ref()
                != Some(&self)
        {
            return Err(SimError::Invalid(
                "The agency offer is no longer feasible.".into(),
            ));
        }
        let id = sign(ctx, self.agreement, self.owner_gain, self.agent_gain)?;
        let carriage = sign_agency_leg(
            ctx,
            self.order,
            self.mode.aggregate(),
            id,
            self.load.consignor,
            self.own_vehicle,
            fill,
        );
        if let Err(error) = carriage {
            // A rejected transport signature has not staged stock or deposited freight.
            let table = ctx.world.get_mut::<ContractTable>();
            table.agency_shelf.remove(&id);
            table.intermediation.agencies.remove(&id);
            table.intermediation.next_contract_id = id;
            return Err(error);
        }
        Ok(id)
    }
}

/// Choose a reachable licensed market for the named trading-company row.
/// A quote does not post money, move stock or reserve capacity.
pub fn quote_agency(ctx: &SimContext, load: AgencyLoad, agent_row: i32) -> Option<AgencyQuote> {
    quote_agency_with_inputs(ctx, load, agent_row, None, None, None)
}

/// What the caller's pass has already listed for the load's origin, in ascending order.
#[derive(Clone, Copy)]
pub(crate) struct OriginLists<'a> {
    pub automated: &'a [i32],
    /// Markets that take the good, 1 to `weeks` - 1 weeks away.
    pub destinations: &'a [i32],
    pub weeks: i32,
}

pub(crate) fn quote_agency_with_inputs(
    ctx: &SimContext,
    load: AgencyLoad,
    agent_row: i32,
    inputs: Option<&CarriageQuoteInputs>,
    retail: Option<&FacilityRetailQuotes>,
    lists: Option<OriginLists<'_>>,
) -> Option<AgencyQuote> {
    ctx.world
        .probe()
        .count(crate::probe::Counter::NegotiationNew, 1);
    let run = Negotiation::new(ctx, load, agent_row, inputs, retail, lists)?;
    run.destinations()
        .filter_map(|destination| run.at_market(destination))
        .max_by_key(|offer| {
            (
                offer.agent_gain,
                offer.owner_gain,
                Reverse(offer.agreement.destination),
            )
        })
}

/// The offer at each market that gives one.
#[cfg(test)]
pub(crate) fn agency_candidate_quotes(
    ctx: &SimContext,
    load: AgencyLoad,
    agent_row: i32,
    inputs: Option<&CarriageQuoteInputs>,
    retail: Option<&FacilityRetailQuotes>,
    lists: Option<OriginLists<'_>>,
) -> Vec<(i32, AgencyQuote)> {
    let Some(run) = Negotiation::new(ctx, load, agent_row, inputs, retail, lists) else {
        return Vec::new();
    };
    run.destinations()
        .filter_map(|destination| Some((destination, run.at_market(destination)?)))
        .collect()
}

/// A carrying row, its group and the mode it would carry in.
type Carrier = (i32, i32, CarriageMode);

struct Negotiation<'a> {
    ctx: &'a SimContext,
    inputs: Option<&'a CarriageQuoteInputs>,
    retail: Option<&'a FacilityRetailQuotes>,
    load: AgencyLoad,
    agent_row: i32,
    agent: Account,
    origin: Option<MarketTerms>,
    end: i32,
    weeks: i32,
    penalty: i32,
    owner_currency: i32,
    agent_currency: i32,
    owner_group: Option<i32>,
    owner_rate: i32,
    agent_rate: i32,
    /// The agent's own row, while it has room for the good.
    own: Option<Carrier>,
    outside: Vec<Carrier>,
    markets: Cow<'a, [i32]>,
}

struct AgencyCounter {
    agreement: ShelfAgreement,
    owner_gain: ExpectedProfit,
    agent_gain: ExpectedProfit,
    facility_return: ExpectedProfit,
}

/// The automated rows at the load's origin, and markets that hold every one within `weeks`: from
/// the caller's lists, or by a walk over all rows and markets.
fn origin_rows_and_markets<'a>(
    ctx: &SimContext,
    load: &AgencyLoad,
    weeks: i32,
    lists: Option<OriginLists<'a>>,
) -> (Cow<'a, [i32]>, Cow<'a, [i32]>) {
    if let Some(lists) = lists.filter(|lists| weeks <= lists.weeks) {
        return (lists.automated.into(), lists.destinations.into());
    }
    let agents = ctx.world.get::<AgentTable>();
    let automated = (0..agents.count())
        .filter(|&row| agents.node[row] == load.origin && agents.mode[row] == MODE_AUTOMATED)
        .map(|row| row as i32)
        .collect();
    let markets = ctx.world.get::<MarketStore>().market_count() as i32;
    (automated, (0..markets).collect())
}

/// Of the automated rows at the load's origin, the other carriers with room for the good, with
/// the mode each would carry in.
fn outside_carriers(
    ctx: &SimContext,
    load: &AgencyLoad,
    group: i32,
    automated: &[i32],
    inputs: Option<&CarriageQuoteInputs>,
) -> Vec<Carrier> {
    let groups = ctx.world.get::<GroupTable>();
    automated
        .iter()
        .filter_map(|&row| {
            let carrier = payroll_employer(&ctx.world, row)?;
            if carrier == group
                || Account::Group(carrier) == load.consignor.canonical(&ctx.world)
                || !matches!(
                    groups.kind.get(carrier as usize),
                    Some(&(KIND_CARRIER | KIND_TRADING_COMPANY))
                )
            {
                return None;
            }
            Some((row, carrier, CarriageMode::for_row(ctx, row)?))
        })
        .filter(|&carrier| has_room(ctx, load, carrier, inputs))
        .collect()
}

fn has_room(
    ctx: &SimContext,
    load: &AgencyLoad,
    (row, _, mode): Carrier,
    inputs: Option<&CarriageQuoteInputs>,
) -> bool {
    has_agency_room(ctx, (row, load.good), load.origin, mode.aggregate(), inputs)
}

impl<'a> Negotiation<'a> {
    fn destinations(&self) -> impl Iterator<Item = i32> + '_ {
        let roads = self.ctx.services.get::<RoadDistances>();
        self.markets.iter().copied().filter(move |&destination| {
            destination != self.load.origin
                && roads
                    .turns(self.load.origin, destination)
                    .is_some_and(|travel| (1..self.weeks).contains(&travel))
        })
    }

    fn sells_facility_shelf(&self) -> bool {
        self.load.source_holder == facility_market_holder(self.load.origin)
    }

    fn new(
        ctx: &'a SimContext,
        load: AgencyLoad,
        agent_row: i32,
        inputs: Option<&'a CarriageQuoteInputs>,
        retail: Option<&'a FacilityRetailQuotes>,
        lists: Option<OriginLists<'a>>,
    ) -> Option<Self> {
        let nodes = ctx.services.get::<NodeTable>();
        let contracts = ctx.world.get::<ContractTable>();
        let agents = ctx.world.get::<AgentTable>();
        let groups = ctx.world.get::<GroupTable>();
        let markets = ctx.world.get::<MarketStore>();
        let config = &ctx.services.database.config;
        let weeks = config.agency_contract_weeks;
        let end = ctx.turn().checked_add(weeks)?;
        let group = payroll_employer(&ctx.world, agent_row)?;
        let agent = Account::Group(group);
        if weeks <= 1
            || load.units <= 0
            || !(0..markets.market_count() as i32).contains(&load.origin)
            || !(0..markets.good_base_price.len() as i32).contains(&load.good)
            || groups.kind.get(group as usize) != Some(&KIND_TRADING_COMPANY)
            || agents.mode.get(agent_row as usize) != Some(&MODE_AUTOMATED)
            || row_is_committed(&ctx.world, agent_row)
            || rests(&ctx.world, agent_row)
            || agents.node[agent_row as usize] != load.origin
            || load.consignor.canonical(&ctx.world) == agent
            || holder_node(&ctx.world, load.source_holder) != Some(load.origin)
            || !(0..=i32::MAX - 3).contains(&contracts.intermediation.next_contract_id)
        {
            return None;
        }
        let owner_currency = lot_owner_currency(&ctx.world, nodes, load.consignor)?;
        let agent_currency = lot_owner_currency(&ctx.world, nodes, agent)?;
        let available = CarriageQuoteInputs::available_title(
            inputs,
            ctx,
            load.source_holder,
            load.good,
            load.consignor,
        );
        if available < load.units {
            return None;
        }
        let owner_group = match quarterly_taxpayer(&ctx.world, load.consignor, end - 1) {
            Some(Account::Group(owner)) => Some(owner),
            _ => None,
        };
        let (automated, markets) = origin_rows_and_markets(ctx, &load, weeks, lists);
        let own = (agent_row, group, CarriageMode::for_row(ctx, agent_row)?);
        let own = has_room(ctx, &load, own, inputs).then_some(own);
        let outside = outside_carriers(ctx, &load, group, &automated, inputs);
        if own.is_none() && outside.is_empty() {
            return None;
        }
        Some(Self {
            ctx,
            inputs,
            retail,
            load,
            agent_row,
            agent,
            origin: retail.map_or_else(
                || MarketTerms::at(ctx, load.origin, load.good),
                |retail| retail.terms(ctx, load.origin, load.good),
            ),
            end,
            weeks,
            penalty: config.agency_penalty_permille,
            owner_currency,
            agent_currency,
            owner_group,
            owner_rate: owner_group.map_or(0, |owner| company_rate(ctx, owner, end - 1)),
            agent_rate: company_rate(ctx, group, end - 1),
            own,
            outside,
            markets,
        })
    }

    fn at_market(&self, destination: i32) -> Option<AgencyQuote> {
        let market = self.retail.map_or_else(
            || MarketTerms::at(self.ctx, destination, self.load.good),
            |retail| retail.terms(self.ctx, destination, self.load.good),
        )?;
        let mut load = CarriageLoad {
            shipper: self.agent,
            source_holder: self.load.source_holder,
            origin: self.load.origin,
            destination,
            intake: CarriageIntake::MarketShelf,
            good: self.load.good,
            units: self.load.units,
            unit_value: amount_in(
                &self.ctx.world,
                market.price,
                market.currency,
                self.agent_currency,
            ),
            latest_deadline: self.end.saturating_add(
                self.ctx
                    .services
                    .database
                    .config
                    .carriage_deadline_margin_weeks,
            ) - 1,
        };
        if market.price <= 0
            || market.retail.funded_sales <= 0
            || !licensed_for_load(self.ctx, self.agent_row, load)
        {
            return None;
        }
        let own = self
            .own
            .and_then(|own| self.consider(&market, &mut load, own, true));
        let outside = self
            .outside
            .iter()
            .filter_map(|&carrier| {
                load.units = self.load.units;
                self.consider(&market, &mut load, carrier, false)
            })
            .min_by_key(|offer| {
                (
                    Reverse(offer.agreement.units),
                    offer.order.freight,
                    offer.order.carrier,
                    offer.order.row,
                )
            });
        match (own, outside) {
            (Some(own), Some(outside))
                if own.agreement.units < outside.agreement.units
                    || (own.agreement.units == outside.agreement.units
                        && own.carry_cost > outside.carry_cost) =>
            {
                Some(outside)
            }
            (Some(own), _) => Some(own),
            (None, outside) => outside,
        }
    }

    fn consider(
        &self,
        market: &MarketTerms,
        load: &mut CarriageLoad,
        (row, carrier, mode): Carrier,
        own_vehicle: bool,
    ) -> Option<AgencyQuote> {
        let ctx = self.ctx;
        let mut order = DetailedOrder {
            shipper: load.shipper,
            carrier,
            row,
            source_holder: load.source_holder,
            destination: load.destination,
            intake: load.intake,
            good: load.good,
            units: load.units,
            unit_price: load.unit_value,
            freight: 0,
            risk: if own_vehicle {
                RiskTerms::default()
            } else {
                approved_terms(&ctx.services.database.config)
            },
        };
        order.units = order
            .units
            .min(agency_leg_room(ctx, &order, mode.aggregate(), self.inputs));
        load.units = order.units;
        if order.units <= 0 {
            return None;
        }
        let (deadline, currency) = screen_agency_leg(
            ctx,
            &order,
            mode.aggregate(),
            self.load.consignor,
            own_vehicle,
            self.inputs,
        )
        .ok()?;
        let eta = deadline
            .checked_sub(order.risk.deadline_margin)?
            .checked_add(i32::from(self.sells_facility_shelf()))?;
        if eta >= self.end || currency != self.agent_currency || deadline > load.latest_deadline {
            return None;
        }
        let terms = (deadline, currency);
        let leg = agency_leg(ctx, &order, mode, *load, terms, own_vehicle, self.inputs)?;
        let (freight, economics, counter) =
            leg.agree(|leg| self.counter(market, &order, eta, leg))?;
        order.freight = freight;
        // The leg settles only the freight, and that at what the shipper can pay.
        debug_assert!(screen_agency_leg(
            ctx,
            &order,
            mode.aggregate(),
            self.load.consignor,
            own_vehicle,
            self.inputs,
        )
        .is_ok());
        let AgencyCounter {
            agreement,
            owner_gain,
            agent_gain,
            facility_return,
        } = counter;
        Some(AgencyQuote {
            load: self.load,
            agent_row: self.agent_row,
            issued: ctx.turn(),
            agreement,
            order,
            mode,
            own_vehicle,
            owner_gain,
            agent_gain,
            facility_return,
            carry_cost: economics.cost,
        })
    }

    fn counter(
        &self,
        market: &MarketTerms,
        order: &DetailedOrder,
        eta: i32,
        leg: &AgencyLegEconomics,
    ) -> Option<AgencyCounter> {
        let now = self.ctx.turn();
        let units = i128::from(order.units);
        let basis = self.basis(order.units);
        let value = market.valuation(self, self.agent);
        let (sold_at_home, floor, alternative) = self.minimum_sale(market, &value, units, basis)?;
        let minimum_revenue = floor.checked_mul(sold_at_home as i64)?;
        let sales = market.sales(eta - now, self.weeks, units * leg.delivery_ratio);
        let gross = sales.gross(value.price);
        if gross <= 0 {
            return None;
        }
        let adjusted = i128::from(minimum_revenue) * leg.delivery_ratio;
        let penalty = (adjusted - gross).max(0) * i128::from(self.penalty) / 1_000;
        let transfer_ratio = value.transfer_ratio(self.agent_currency);
        let haul = value.in_owner_currency(leg.cost.raw(), self.agent_currency);
        let agent_cost = haul + value.rent(&sales) + penalty;
        let rate = minimum_commission(|rate| {
            profit(
                sales.commission(value.price, rate) * transfer_ratio / SCALE,
                0,
                agent_cost,
                self.agent_rate,
                ExpectedProfit::ZERO,
            )
        })?;
        let commission = sales.commission(value.price, rate);
        let proceeds = value.proceeds(gross - value.market_cost(gross));
        let owner_gain = profit(
            proceeds + penalty * transfer_ratio / SCALE,
            basis * (sales.planned_units + units * (SCALE - leg.delivery_ratio)) / (units * SCALE),
            commission,
            self.owner_rate,
            alternative,
        );
        if owner_gain <= ExpectedProfit::ZERO {
            return None;
        }
        let agent_gain = profit(
            commission * transfer_ratio / SCALE,
            0,
            agent_cost,
            self.agent_rate,
            ExpectedProfit::ZERO,
        );
        let facility_return = profit(
            proceeds,
            0,
            commission,
            self.owner_rate,
            ExpectedProfit::ZERO,
        );
        Some(AgencyCounter {
            agreement: ShelfAgreement {
                consignor: self.load.consignor,
                custodian: self.agent,
                agent_row: self.agent_row,
                destination: order.destination,
                good: order.good,
                units: order.units,
                eta,
                weeks: self.weeks,
                unit_floor: floor,
                minimum_units: sold_at_home as i32,
                minimum_revenue,
                commission_permille: rate,
                penalty_permille: self.penalty,
                waive_penalty: false,
            },
            owner_gain,
            agent_gain,
            facility_return,
        })
    }

    fn minimum_sale(
        &self,
        market: &MarketTerms,
        value: &Valuation<'_>,
        units: i128,
        basis: i128,
    ) -> Option<(i128, i64, ExpectedProfit)> {
        let (sold_at_home, alternative) = self.local_return(units, basis);
        let ceiling = value.price.min(amount_in(
            &self.ctx.world,
            market.list_price,
            market.currency,
            self.owner_currency,
        ));
        let floor = minimum_floor(ceiling, |price| {
            let gross = i128::from(price) * sold_at_home * SCALE;
            profit(
                value.proceeds(gross - value.market_cost(gross)),
                basis * sold_at_home / units,
                0,
                self.owner_rate,
                ExpectedProfit::ZERO,
            ) >= alternative
        })?;
        Some((sold_at_home, floor, alternative))
    }

    fn local_return(&self, units: i128, basis: i128) -> (i128, ExpectedProfit) {
        let Some(origin) = &self.origin else {
            return (0, ExpectedProfit::ZERO);
        };
        let value = origin.valuation(self, self.load.consignor);
        let mut market = *origin;
        let facility = self.sells_facility_shelf();
        if facility {
            market.retail.queue.ahead =
                (market.retail.queue.ahead - i64::from(self.load.units)).max(0);
        }
        let sales = market.sales(i32::from(facility), self.weeks, units * SCALE);
        let gross = sales.gross(value.price);
        let expense = value.market_cost(gross) + value.rent(&sales);
        let gain = profit(
            value.proceeds(gross - expense),
            basis * sales.planned_units / (units * SCALE),
            0,
            self.owner_rate,
            ExpectedProfit::ZERO,
        );
        (sales.planned_units / SCALE, gain)
    }

    fn basis(&self, mut units: i32) -> i128 {
        let world = &self.ctx.world;
        let origin_currency = node_currency(self.ctx.services.get(), self.load.origin);
        let fx = world.get::<CurrencyState>();
        let lots = CarriageQuoteInputs::available_title_lots(
            self.inputs,
            self.ctx,
            self.load.source_holder,
            self.load.good,
            self.load.consignor,
        );
        let mut total = 0i128;
        for lot in lots {
            let held = units.min(lot.units);
            if let Some(basis) = lot.basis {
                let raw = self.owner_group.map_or_else(
                    || i128::from(basis.book_cost().unwrap_or(0)) * SCALE,
                    |owner| basis.tax_cost_raw(owner),
                );
                let from = lot.basis_currency.unwrap_or(origin_currency);
                let exchange = fx.rate(from as usize, self.owner_currency as usize).raw();
                let share = raw * i128::from(held) / i128::from(lot.units);
                total += share * i128::from(exchange) / SCALE;
            }
            units -= held;
            if units == 0 {
                break;
            }
        }
        total
    }
}

fn profit(
    revenue: i128,
    basis: i128,
    cost: i128,
    rate: i32,
    alternative: ExpectedProfit,
) -> ExpectedProfit {
    expected_profit(
        ProfitForecast {
            revenue: TaxAmount::from_raw(revenue),
            purchase_cost: TaxAmount::from_raw(basis),
            operating_costs: TaxAmount::from_raw(cost),
            ..ProfitForecast::default()
        },
        rate,
        alternative,
    )
}

fn minimum_floor(ceiling: i64, covers_local: impl Fn(i64) -> bool) -> Option<i64> {
    if ceiling < 0 || !covers_local(ceiling) {
        return None;
    }
    let (mut lower, mut upper) = (0, ceiling);
    while lower < upper {
        let price = lower + (upper - lower) / 2;
        if covers_local(price) {
            upper = price;
        } else {
            lower = price + 1;
        }
    }
    Some(lower)
}

fn minimum_commission(agent_gain: impl Fn(i32) -> ExpectedProfit) -> Option<i32> {
    let rate = minimum_floor(1_000, |rate| agent_gain(rate as i32) > ExpectedProfit::ZERO)?;
    Some(rate as i32)
}

#[derive(Clone, Copy)]
struct MarketTerms {
    retail: RetailProjection,
    node: i32,
    currency: i32,
    list_price: i64,
    price: i64,
    spoil_permille: i32,
}

impl MarketTerms {
    fn at(ctx: &SimContext, node: i32, good: i32) -> Option<Self> {
        let markets = ctx.world.get::<MarketStore>();
        let cell = markets.try_find_cell(node as usize, good)?;
        let retail = RetailProjection::at(ctx, node, cell);
        let price = match retail.price {
            RetailPrice::Anchor(price) | RetailPrice::Observed(price) => price.max(0),
        };
        let goods = &ctx.services.database.goods;
        Some(Self {
            retail,
            node,
            currency: node_currency(ctx.services.get(), node),
            list_price: i64::from(markets.price[cell]),
            price,
            spoil_permille: goods[good as usize].traits.spoil_permille,
        })
    }

    /// Whether some of what arrives in week `first` can sell before week `end`.
    fn sells(&self, first: i32, end: i32) -> bool {
        self.price > 0
            && self
                .first_clearing(i128::from(first))
                .is_some_and(|clearing| self.week_of(clearing) < i128::from(end))
    }

    /// The first clearing with buyers left for what arrives in week `first`. Existing shelf stock
    /// clears before new intake, including while the load is still on the road.
    fn first_clearing(&self, first: i128) -> Option<i128> {
        let period = i128::from(self.retail.period);
        let next = i128::from(self.retail.next_clearance);
        let arrived = ((first - next).max(0) + period - 1) / period;
        let cleared = i128::from(self.retail.queue.ahead)
            .checked_div(i128::from(self.retail.funded_sales))?;
        Some(arrived.max(cleared))
    }

    fn week_of(&self, clearing: i128) -> i128 {
        i128::from(self.retail.next_clearance) + clearing * i128::from(self.retail.period)
    }

    fn sales(&self, first: i32, end: i32, mut remaining: i128) -> Sales {
        let mut sales = Sales::default();
        let start = i128::from(first);
        let end = i128::from(end);
        let Some(mut clearing) = self.first_clearing(start) else {
            sales.inventory_weeks = remaining * (end - start);
            return sales;
        };
        let rate = i128::from(self.retail.funded_sales) * SCALE;
        let queued = i128::from(self.retail.queue.ahead) * SCALE;
        let mut previous = start;
        while remaining > 0 && self.week_of(clearing) < end {
            let week = self.week_of(clearing);
            let ahead = (queued - clearing * rate).max(0);
            let sold = remaining.min(rate - ahead);
            let kept = survival_permille(self.spoil_permille, (week - start) as i32);
            sales.inventory_weeks += remaining * (week - previous);
            sales.planned_units += sold;
            sales.batches.push(sold * i128::from(kept) / 1_000);
            remaining -= sold;
            clearing += 1;
            previous = week;
        }
        sales.inventory_weeks += remaining * (end - previous);
        sales
    }

    fn valuation<'a>(&self, run: &'a Negotiation<'_>, rent_payer: Account) -> Valuation<'a> {
        self.owner_valuation(run.ctx, run.load.consignor, run.owner_currency, rent_payer)
    }

    fn owner_valuation<'a>(
        &self,
        ctx: &'a SimContext,
        owner: Account,
        owner_currency: i32,
        rent_payer: Account,
    ) -> Valuation<'a> {
        let world = &ctx.world;
        let config = &ctx.services.database.config;
        let operator = market_operator(world, world.get::<MarketStore>(), self.node);
        Valuation {
            fx: world.get::<CurrencyState>(),
            owner_currency,
            market_currency: self.currency,
            exchange_fee: i128::from(config.exchange_fee.raw()),
            price: amount_in(world, self.price, self.currency, owner_currency),
            intake_price: amount_in(world, self.list_price, self.currency, owner_currency),
            luxury_rate: i128::from(config.luxury_tax.raw()) * i128::from(self.retail.queue.taxed)
                / i128::from(self.retail.queue.units.max(1)),
            market_commission: operator
                .filter(|&operator| charges_seller(world, operator, owner))
                .map_or(0, |_| config.market_commission_permille),
            storage_rate: operator
                .filter(|&operator| charges_seller(world, operator, rent_payer))
                .map_or(0, |_| config.market_storage_permille_per_week),
        }
    }
}

/// Share market demand and FIFO position across lots on the same market
/// snapshot. Discard these quotes after a sale or dispatch changes the shelf.
#[derive(Default)]
pub(crate) struct FacilityRetailQuotes {
    markets: RefCell<BTreeMap<(i32, i32), Option<MarketTerms>>>,
    shelf: RefCell<BTreeMap<usize, ShelfPrefix>>,
}

type ShelfPrefix = Vec<(u64, i64)>;

impl FacilityRetailQuotes {
    fn terms(&self, ctx: &SimContext, market: i32, good: i32) -> Option<MarketTerms> {
        *self
            .markets
            .borrow_mut()
            .entry((market, good))
            .or_insert_with(|| MarketTerms::at(ctx, market, good))
    }

    /// Whether some of a load that arrives in week `first` can sell before week `end`.
    pub(crate) fn sells(
        &self,
        ctx: &SimContext,
        (market, good): (i32, i32),
        first: i32,
        end: i32,
    ) -> bool {
        self.terms(ctx, market, good)
            .is_some_and(|terms| terms.sells(first.min(end), end))
    }

    /// Whether goods the owner leaves on the market's shelf may return less than nothing.
    pub(crate) fn can_lose(
        &self,
        ctx: &SimContext,
        (market, good): (i32, i32),
        owner: Account,
        currency: i32,
    ) -> bool {
        self.terms(ctx, market, good).is_some_and(|terms| {
            terms
                .owner_valuation(ctx, owner, currency, owner)
                .can_lose()
        })
    }

    /// Stand-alone facility proceeds through the next quarter opening.
    pub(crate) fn proceeds(
        &self,
        ctx: &SimContext,
        source_cell: usize,
        lot: LotFill,
        units: i32,
        delivery: RetailDelivery,
    ) -> ExpectedProfit {
        self.proceeds_before(
            ctx,
            source_cell,
            lot,
            units,
            delivery,
            crate::clock::WEEKS_PER_QUARTER,
        )
    }

    pub(crate) fn proceeds_before(
        &self,
        ctx: &SimContext,
        source_cell: usize,
        lot: LotFill,
        units: i32,
        delivery: RetailDelivery,
        weeks: i32,
    ) -> ExpectedProfit {
        let markets = ctx.world.get::<MarketStore>();
        let good = markets.cell_good[source_cell];
        let terms = self.terms(ctx, delivery.market, good);
        let Some(mut market) = terms else {
            return ExpectedProfit::ZERO;
        };
        let Some(currency) = lot_owner_currency(&ctx.world, ctx.services.get(), lot.owner) else {
            return ExpectedProfit::ZERO;
        };
        if markets.try_find_cell(delivery.market as usize, good) == Some(source_cell) {
            // A load leaves from the end of its lot; the rest of the lot sells before it.
            market.retail.queue.ahead = self.ahead(ctx, source_cell, lot.sequence, &market)
                + i64::from(lot.units.saturating_sub(units).max(0));
        }
        let sales = market.sales(
            delivery.weeks.min(weeks),
            weeks,
            i128::from(units) * delivery.surviving_share,
        );
        let value = market.owner_valuation(ctx, lot.owner, currency, lot.owner);
        let gross = sales.gross(value.price);
        let proceeds = value.proceeds(gross - value.market_cost(gross) - value.rent(&sales));
        let rate = match quarterly_taxpayer(&ctx.world, lot.owner, ctx.turn() + weeks - 1) {
            Some(Account::Group(group)) => company_rate(ctx, group, ctx.turn() + weeks - 1),
            _ => 0,
        };
        profit(
            proceeds,
            0,
            delivery.freight.raw(),
            rate,
            ExpectedProfit::ZERO,
        )
    }

    fn ahead(&self, ctx: &SimContext, cell: usize, sequence: u64, market: &MarketTerms) -> i64 {
        let mut cache = self.shelf.borrow_mut();
        let shelf = cache.entry(cell).or_insert_with(|| {
            let lots = ctx.world.get::<MarketStore>().quote_shelf(
                cell,
                Account::Genesis,
                i32::MAX,
                |lot| super::listed_at(&ctx.world, lot, market.currency, market.price),
            );
            let mut units = 0;
            lots.into_iter()
                .map(|lot| {
                    units += i64::from(lot.units);
                    (lot.sequence, units)
                })
                .collect()
        });
        let prior = shelf.partition_point(|&(earlier, _)| earlier < sequence);
        prior.checked_sub(1).map_or(0, |index| shelf[index].1)
    }
}

#[derive(Default)]
struct Sales {
    planned_units: i128,
    inventory_weeks: i128,
    batches: Vec<i128>,
}

impl Sales {
    fn gross(&self, price: i64) -> i128 {
        self.batches.iter().sum::<i128>() * i128::from(price)
    }

    fn commission(&self, price: i64, permille: i32) -> i128 {
        self.batches
            .iter()
            .map(|units| units * i128::from(price) * i128::from(permille) / (1_000 * SCALE) * SCALE)
            .sum()
    }
}

struct Valuation<'a> {
    fx: &'a CurrencyState,
    owner_currency: i32,
    market_currency: i32,
    exchange_fee: i128,
    price: i64,
    intake_price: i64,
    luxury_rate: i128,
    market_commission: i32,
    storage_rate: i32,
}

impl Valuation<'_> {
    fn market_cost(&self, gross: i128) -> i128 {
        gross * self.luxury_rate / SCALE + gross * i128::from(self.market_commission) / 1_000
    }

    fn rent(&self, sales: &Sales) -> i128 {
        sales.inventory_weeks * i128::from(self.intake_price) * i128::from(self.storage_rate)
            / 1_000
    }

    /// Whether rent, or taxes and commission above the whole price, can turn a sale into a loss.
    fn can_lose(&self) -> bool {
        self.storage_rate > 0 || self.market_cost(1_000 * SCALE) > 1_000 * SCALE
    }

    fn transfer_ratio(&self, from: i32) -> i128 {
        SCALE - i128::from(from != self.owner_currency) * self.exchange_fee
    }

    fn proceeds(&self, net: i128) -> i128 {
        net * self.transfer_ratio(self.market_currency) / SCALE
    }

    fn in_owner_currency(&self, amount: i128, from: i32) -> i128 {
        amount
            * i128::from(
                self.fx
                    .rate(from as usize, self.owner_currency as usize)
                    .raw(),
            )
            / SCALE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::demand_forecast::RetailQueue;

    #[test]
    fn agency_forecast_uses_funded_clearings_after_arrival_and_ahead_of_expiry() {
        let market = MarketTerms {
            retail: RetailProjection {
                queue: RetailQueue {
                    units: 20,
                    ahead: 7,
                    ..RetailQueue::default()
                },
                price: RetailPrice::Observed(15),
                funded_sales: 5,
                next_clearance: 1,
                period: 2,
            },
            node: 0,
            currency: 0,
            list_price: 15,
            price: 15,
            spoil_permille: 0,
        };
        let local = market.sales(0, 7, 15 * SCALE);
        let destination = market.sales(4, 7, 15 * SCALE);
        assert_eq!(local.batches, vec![3 * SCALE, 5 * SCALE]);
        assert_eq!(destination.batches, vec![5 * SCALE]);
        assert_eq!(destination.inventory_weeks, 35 * SCALE);
    }

    #[test]
    fn the_seller_expects_the_loss() {
        let market = MarketTerms {
            retail: RetailProjection {
                queue: RetailQueue::default(),
                price: RetailPrice::Observed(15),
                funded_sales: 1000,
                next_clearance: 1,
                period: 1,
            },
            node: 0,
            currency: 0,
            list_price: 15,
            price: 15,
            spoil_permille: 250,
        };
        let sales = market.sales(0, 2, 1000 * SCALE);
        assert_eq!(sales.planned_units, 1000 * SCALE);
        assert_eq!(sales.batches.iter().sum::<i128>(), 750 * SCALE);
    }

    #[test]
    fn a_market_sells_what_reaches_a_clearing_ahead_of_the_shelf_stock() {
        let market = |ahead, funded_sales, next_clearance, price| MarketTerms {
            retail: RetailProjection {
                queue: RetailQueue {
                    ahead,
                    ..RetailQueue::default()
                },
                price: RetailPrice::Observed(price),
                funded_sales,
                next_clearance,
                period: 2,
            },
            node: 0,
            currency: 0,
            list_price: price,
            price,
            spoil_permille: 0,
        };
        let mut seen = [false; 2];
        for ahead in 0..20 {
            for (funded, next, first) in [(0, 0, 0), (3, 0, 1), (3, 1, 4), (5, 1, 6), (5, 0, 7)] {
                let market = market(ahead, funded, next, 15);
                let sold = market.sales(first, 7, SCALE).planned_units > 0;
                assert_eq!(
                    market.sells(first, 7),
                    sold,
                    "{ahead} {funded} {next} {first}"
                );
                seen[usize::from(sold)] = true;
            }
        }
        assert_eq!(seen, [true; 2]);
        assert!(!market(0, 5, 0, 0).sells(0, 7));
    }

    #[test]
    fn agency_counter_uses_the_lowest_whole_floor_and_strictly_profitable_rate() {
        let local = profit(44 * SCALE, 0, 0, 200, ExpectedProfit::ZERO);
        let covers_local = |price| {
            profit(
                3 * i128::from(price) * SCALE,
                0,
                0,
                200,
                ExpectedProfit::ZERO,
            ) >= local
        };
        assert_eq!(minimum_floor(33, covers_local), Some(15));
        assert_eq!(minimum_floor(14, covers_local), None);

        let sales = Sales {
            batches: vec![4 * SCALE, 4 * SCALE],
            ..Sales::default()
        };
        let gain = |rate| {
            profit(
                sales.commission(25, rate),
                0,
                10 * SCALE,
                200,
                ExpectedProfit::ZERO,
            )
        };
        assert_eq!(minimum_commission(gain), Some(60));
        assert_eq!(gain(59), ExpectedProfit::ZERO);
        assert!(gain(60) > ExpectedProfit::ZERO);
    }
}

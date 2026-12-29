//! New-year signing with carriage (l.340, V22, V27, R-44): parties are ranked rows, a trading
//! company standing for its rows; each priced pair is planned once with its cheapest feasible
//! carriage per side, and the ranking subtracts the lower side's unit carriage cost.
use super::carriage_plan::{
    fitted_term, own_capacity_fits, prospective_room, round_trip_weeks, CarrierOption, FreshCosts,
    Lane, RowFacts,
};
use super::{account, ContractRoute, Signer, Terms, WEEKS_PER_YEAR};
use crate::agents::contracts::ContractTable;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{GroupTable, KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::carriage::FreightAsk;
use crate::agents::intermediation::DeliveryTerm;
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::merchants::exits::dormancy::rests;
use crate::agents::merchants::AgentTable;
use crate::economy::CurrencyState;
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::node_currency;

/// A pair's signing plan: the parties, the agreed terms and who carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PairPlan {
    pub seller: i32,
    pub buyer: i32,
    pub terms: Terms,
    pub delivery: DeliveryTerm,
    /// The merchant row tied to the contract when it carries for itself (R-46).
    pub booked: Option<i32>,
    /// The lower side's total weekly carriage cost ÷ weekly units, floored (R-44).
    pub unit_cost: i64,
}

/// One side's cheapest feasible carriage for the weekly load, before its freight is settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Side {
    ask: FreightAsk,
    /// Last week whose cumulative obligations all fit on dated departures.
    term: i32,
    booked: Option<i32>,
}

/// A side's carriage at the freight it settles for, and what it can sign at that freight.
#[derive(Clone, Copy)]
struct Settled {
    cost: i64,
    booked: Option<i32>,
    terms: Option<Terms>,
}

impl Signer<'_> {
    /// V27: the node's possible parties, best first. Directly hired rows and carrier rows are not
    /// parties; a trading-company row ranks by its group's cash and stands for its group.
    pub(super) fn ranked_parties(&self, node: i32) -> Vec<i32> {
        self.ctx.world.probe().count(Counter::ContractPartyScans, 1);
        let parties = self.rank_parties(node, self.parties.homes(node).iter().copied());
        #[cfg(feature = "testing")]
        {
            let every = 0..self.ctx.world.get::<AgentTable>().count();
            assert_eq!(parties, self.rank_parties(node, every), "parties at {node}");
        }
        parties
    }

    /// `ranked_parties` over the rows `rows`, in row order: every row of the node among them.
    fn rank_parties(&self, node: i32, rows: impl Iterator<Item = usize>) -> Vec<i32> {
        let agents = self.ctx.world.get::<AgentTable>();
        let groups = self.ctx.world.get::<GroupTable>();
        let hired = &self
            .ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .employment;
        let mut ranked: Vec<(i64, i32, i32)> = Vec::new();
        for a in rows {
            if agents.home[a] != node
                || agents.owner[a] != OWNER_NPC
                || hired.contains_key(&(a as i32))
                || rests(&self.ctx.world, a as i32)
            {
                continue;
            }
            let group = agents.group[a];
            if groups.blocks_new_business(group) {
                continue;
            }
            let kind = usize::try_from(group)
                .ok()
                .and_then(|g| groups.kind.get(g).copied());
            match kind {
                Some(KIND_CARRIER) => continue,
                Some(KIND_TRADING_COMPANY) => {
                    ranked.push((groups.cash[group as usize], a as i32, group));
                }
                _ => ranked.push((own_coins(&self.ctx.world, a), a as i32, !(a as i32))),
            }
        }
        ranked.sort_by_key(|&(cash, row, _)| (std::cmp::Reverse(cash), row));
        let mut parties = Vec::with_capacity(ranked.len());
        for (_, _, party) in ranked {
            if !parties.contains(&party) {
                parties.push(party);
            }
        }
        parties
    }

    /// The best-ranked party at the node other than `except` (a same-group draw advances).
    pub(super) fn ranked_party(&self, node: i32, except: i32) -> i32 {
        self.ranked_parties(node)
            .into_iter()
            .find(|&party| party != except)
            .unwrap_or(i32::MIN)
    }

    /// The pair's cached plan (R-44).
    pub(super) fn plan(&mut self, route: ContractRoute) -> Option<PairPlan> {
        let key = super::route_key(route.from_cell, route.to_cell);
        let probe = self.ctx.world.probe();
        if let Some(&plan) = self.plans.get(&key) {
            if self.ahead.used(probe, key) {
                #[cfg(feature = "testing")]
                assert_eq!(
                    plan,
                    self.plan_pair(route, &mut FreshCosts::default()),
                    "the plan made ahead"
                );
            }
            return plan;
        }
        let mut fresh = FreshCosts::default();
        let plan = probe.time("contracts/gap_pair_plan", || {
            self.plan_pair(route, &mut fresh)
        });
        self.outside.absorb(probe, fresh);
        self.plans.insert(key, plan);
        plan
    }

    /// The pair's plan. Outside quotes the run does not know yet are priced into `fresh`.
    pub(super) fn plan_pair(
        &self,
        route: ContractRoute,
        fresh: &mut FreshCosts,
    ) -> Option<PairPlan> {
        let probe = self.ctx.world.probe();
        let traded = self.markets().cell_good[route.from_cell as usize];
        let parties = || {
            let seller = self.seller_at(route.from_node, traded);
            if seller == i32::MIN {
                return None;
            }
            let pick = self.turn / WEEKS_PER_YEAR + route.from_cell;
            let buyer = self.buyer_at(route.to_node, pick, seller);
            if buyer == i32::MIN
                || buyer == seller
                || !self.may_carry(seller, traded, route.to_node)
                || !self.may_carry(buyer, traded, route.to_node)
            {
                return None;
            }
            Some((seller, buyer))
        };
        let (seller, buyer) = probe.time("contracts/pair_parties", parties)?;
        let terms = || self.agree_terms(route, buyer, seller);
        let base = probe.time("contracts/agree_terms", terms)?;
        let lane = Lane {
            origin: route.from_node,
            destination: route.to_node,
            good: traded,
            units: base.quantity,
            unit_value: base.unit,
        };
        let mark = probe.timer();
        let mut settled = |party, delivery| {
            let side = self.side(party, lane, base.term, fresh)?;
            Some(self.settle(route, base, delivery, side))
        };
        let supplier = settled(seller, DeliveryTerm::SupplierCarries);
        let carrier_buyer = settled(buyer, DeliveryTerm::BuyerCarries);
        probe.stop("contracts/carriage_sides", mark);
        let costs = [supplier, carrier_buyer].map(|side| side.map(|side| side.cost));
        let unit_cost = costs.into_iter().flatten().min()? / i64::from(base.quantity);
        let order = carrying_order(costs[0], costs[1]);
        order.into_iter().find_map(|delivery| {
            let side = match delivery {
                DeliveryTerm::SupplierCarries => supplier,
                DeliveryTerm::BuyerCarries => carrier_buyer,
            }?;
            Some(PairPlan {
                seller,
                buyer,
                terms: side.terms?,
                delivery,
                booked: side.booked,
                unit_cost,
            })
        })
    }

    /// T1: a carrier comes down as far as the side gains nothing at the price it asks.
    fn settle(
        &self,
        route: ContractRoute,
        base: Terms,
        delivery: DeliveryTerm,
        side: Side,
    ) -> Settled {
        let terms = |cost| self.carried_terms(route, base, delivery, (cost, side.term));
        let agreed = side.ask.agreed(|cost| terms(cost).is_some());
        let cost = agreed.unwrap_or(side.ask.least);
        Settled {
            cost,
            booked: side.booked,
            terms: terms(cost),
        }
    }

    /// V22 price and the carrying side's expected net profit, then the dated schedule (l.340).
    fn carried_terms(
        &self,
        route: ContractRoute,
        base: Terms,
        delivery: DeliveryTerm,
        (cost, term): (i64, i32),
    ) -> Option<Terms> {
        let config = &self.db().config;
        let q = i64::from(base.quantity);
        let source = self.to_destination_coins(
            i64::from(self.markets().price[route.from_cell as usize]),
            route.from_node,
            route.to_node,
        );
        let sell = self.settled_price(route.to_node, route.to_cell as usize);
        let (unit, profit) = match delivery {
            DeliveryTerm::SupplierCarries => (base.unit, q * (base.unit - source) - cost),
            DeliveryTerm::BuyerCarries => {
                let unit = buyer_carried_price(source, base.unit, cost, base.quantity);
                (unit, q * (sell - unit) - cost)
            }
        };
        if profit <= 0 || term < config.contract_min_weeks {
            return None;
        }
        Some(Terms {
            quantity: base.quantity,
            unit,
            term,
            deposit: config
                .contract_deposit_share
                .mul_int(q * unit * i64::from(term)),
        })
    }

    /// The party's cheapest feasible carriage: its own vehicle when it fits the round trip,
    /// else the cheapest outside row (l.340: if own carriage fails, outsource). Outside rows
    /// are priced only when own carriage fails: pricing reads the world and changes nothing.
    fn side(&self, party: i32, lane: Lane, term: i32, fresh: &mut FreshCosts) -> Option<Side> {
        let ctx = &*self.ctx;
        let probe = ctx.world.probe();
        let pass = self.carriers.pass();
        let min_term = self.db().config.contract_min_weeks;
        let own = probe.time("contracts/side_own", || {
            if party < 0 {
                let option = self.carriers.own_option(ctx, party, lane);
                option.and_then(|option| merchant_side(ctx, pass, lane, term, option))
            } else {
                self.calendar
                    .signing_plan(ctx, Some(pass), lane, party, self.turn + 1, term)
                    .map(|(cost, term)| Side::unbooked(FreightAsk::at_cost(cost), term))
            }
        });
        let outside = || {
            let costs = (&self.outside, fresh);
            let cheapest = || {
                self.carriers
                    .outside(ctx, &self.calendar, (party, lane), costs)
            };
            let ask = probe.time("contracts/side_outside", cheapest)?;
            Some(Side::unbooked(ask, term))
        };
        let side = own.filter(|side| side.term >= min_term).or_else(outside);
        let side = side.map(|side| self.in_destination_coins(side, party, lane));
        #[cfg(feature = "testing")]
        assert_eq!(side, self.direct_side(party, lane, term), "carriage side");
        side
    }

    /// Every option priced first, as before lazy evaluation: the reference for `side`.
    #[cfg(feature = "testing")]
    fn direct_side(&self, party: i32, lane: Lane, term: i32) -> Option<Side> {
        use super::carriage_plan::Live;
        let ctx = &*self.ctx;
        let options = self.carriers.options(ctx, party, lane);
        let own = if party < 0 {
            options
                .iter()
                .find(|option| option.own)
                .and_then(|option| merchant_side(ctx, &Live, lane, term, *option))
        } else {
            self.calendar
                .signing_plan(ctx, None, lane, party, self.turn + 1, term)
                .map(|(cost, term)| Side::unbooked(FreightAsk::at_cost(cost), term))
        };
        let side = own
            .filter(|side| side.term >= self.db().config.contract_min_weeks)
            .or_else(|| {
                let fits = |option: &&CarrierOption| {
                    !option.own && prospective_room(ctx, &Live, option.row, lane.good) >= lane.units
                };
                let asks = options.iter().filter(fits).map(|option| option.ask);
                Some(Side::unbooked(asks.reduce(FreightAsk::beside)?, term))
            })?;
        Some(self.in_destination_coins(side, party, lane))
    }

    fn in_destination_coins(&self, mut side: Side, party: i32, lane: Lane) -> Side {
        let origin = account(party).node(&self.ctx.world);
        let coins = |cost| self.to_destination_coins(cost, origin, lane.destination);
        side.ask = side.ask.map(coins);
        side
    }

    fn to_destination_coins(&self, value: i64, origin: i32, destination: i32) -> i64 {
        self.ctx.world.get::<CurrencyState>().convert(
            value,
            node_currency(self.nodes(), origin) as usize,
            node_currency(self.nodes(), destination) as usize,
        )
    }
}

impl Side {
    /// Carriage with no merchant row tied to the contract.
    fn unbooked(ask: FreightAsk, term: i32) -> Self {
        Self {
            ask,
            term,
            booked: None,
        }
    }
}

fn merchant_side(
    ctx: &crate::SimContext,
    facts: &dyn RowFacts,
    lane: Lane,
    term: i32,
    option: CarrierOption,
) -> Option<Side> {
    let Account::Merchant(row) = option.carrier else {
        return None;
    };
    let travel = round_trip_weeks(ctx, lane.origin, lane.destination)?;
    if !own_capacity_fits(ctx, facts, &[row], lane.good, lane.units, travel) {
        return None;
    }
    let room = prospective_room(ctx, facts, row, lane.good);
    Some(Side {
        ask: option.ask,
        term: merchant_term(lane.units, room, term, travel.checked_add(1)?),
        booked: Some(row),
    })
}

fn merchant_term(weekly: i32, room: i32, term: i32, interval: i32) -> i32 {
    if i64::from(weekly) * i64::from(interval) <= i64::from(room) {
        fitted_term(term, interval)
    } else {
        i32::from(weekly <= room)
    }
}

/// V22: the buyer-carried price, `max(source + LEAST_SUPPLY_MARKUP, P − floor(buyer total quote ÷ weekly units))`.
pub fn buyer_carried_price(source: i64, delivered: i64, buyer_quote: i64, weekly: i32) -> i64 {
    (source + fes_data::money::LEAST_SUPPLY_MARKUP)
        .max(delivered - buyer_quote / i64::from(weekly.max(1)))
}

/// V22: the order in which the sides try to carry: the cheaper first, the seller on a tie; a
/// side with no feasible carriage does not try.
pub fn carrying_order(supplier: Option<i64>, buyer: Option<i64>) -> Vec<DeliveryTerm> {
    let mut sides: Vec<(i64, DeliveryTerm)> = [
        (supplier, DeliveryTerm::SupplierCarries),
        (buyer, DeliveryTerm::BuyerCarries),
    ]
    .into_iter()
    .filter_map(|(cost, term)| cost.map(|cost| (cost, term)))
    .collect();
    sides.sort_by_key(|&(cost, _)| cost);
    sides.into_iter().map(|(_, term)| term).collect()
}

#[cfg(test)]
#[path = "signing_tests.rs"]
mod tests;

//! Sites for new workshops and houses. The day of founding sets the price (DEC-128, X2).
use super::land::{ClosedPlot, LandState};
use crate::economy::settlement::across::{CoinRoute, Exact};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, TileWorks, WorkKind, WorldState};
use crate::SimClock;
use fes_data::SimulationConfig;

type Place<'a> = (&'a NodeTable, &'a SimulationConfig);

/// The row stays in use until it is paid for or taken back by the owner.
pub(crate) fn plot_closed(world: &mut WorldState, node: i32, owner: Account, facility: i32) {
    let since = world.get::<SimClock>().turn;
    world.get_mut::<LandState>().closed.push(ClosedPlot {
        node,
        since,
        owner,
        facility,
        reserved: false,
        estate_week: -1,
    });
}

pub(crate) fn holds_plot(world: &WorldState, owner: Account) -> bool {
    world
        .try_get::<LandState>()
        .is_some_and(|land| land.closed.iter().any(|p| p.owner == owner))
}

/// The proceeds go where the goods go. The bankruptcy week also distinguishes two house plots.
pub(crate) fn pass_on(world: &mut WorldState, from: Account, to: Account) {
    if !holds_plot(world, from) {
        return;
    }
    let to = match to {
        Account::Households(n) => Account::Households(world.household_account_node(n)),
        _ => to,
    };
    let batch = crate::agents::merchants::exits::estate::plot_batch(world, to);
    let land = world.get_mut::<LandState>();
    let mut rows = Vec::new();
    for p in land.closed.iter_mut().filter(|p| p.owner == from) {
        p.owner = to;
        if let Some((_, week)) = batch {
            p.estate_week = week;
            rows.push(p.facility);
        }
    }
    if let Some((row, _)) = batch {
        crate::agents::merchants::exits::estate::inherit_plots(world, row, rows);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plot {
    Own {
        at: usize,
    },
    /// The owner's price and the buyer's cost can be in different coins. The latter includes the fee.
    Former {
        at: usize,
        price: i64,
        cost: i64,
    },
    Town {
        price: i64,
    },
}

impl Plot {
    pub fn cost(self) -> i64 {
        match self {
            Self::Own { .. } => 0,
            Self::Former { cost, .. } => cost,
            Self::Town { price } => price,
        }
    }
}

/// Only an unopened replacement farm has a claim on a particular former plot.
pub(super) fn farm_plot(world: &WorldState, node: i32, tiles: &[u32]) -> Option<usize> {
    let [tile] = tiles else { return None };
    let works = world.try_get::<TileWorks>()?;
    let farm = works
        .at(*tile as usize)
        .find(|w| w.kind == WorkKind::Farmland && w.facility >= 0 && w.from == node)?;
    world
        .get::<LandState>()
        .closed
        .iter()
        .position(|p| p.facility == farm.facility)
}

pub(super) fn hold_farm(world: &mut WorldState, node: i32, tiles: &[u32], reserved: bool) {
    if let Some(at) = farm_plot(world, node, tiles) {
        world.get_mut::<LandState>().closed[at].reserved = reserved;
    }
}

impl LandState {
    /// The same quote also serves a state farm with a particular closed plot reserved.
    pub(super) fn at_plot(
        &self,
        world: &WorldState,
        place: Place<'_>,
        at: usize,
        buyer: Account,
    ) -> Option<Plot> {
        let p = self.closed.get(at)?;
        if p.owner == buyer {
            return Some(Plot::Own { at });
        }
        let price = self.price(world, place.0, place.1, p.node as usize);
        // A syndicate quotes before its group exists. It raises and spends the local coin.
        let source = if buyer == Account::Group(-1) {
            Account::Households(world.household_account_node(p.node))
        } else {
            buyer
        };
        let route = CoinRoute::between(world, place, (source, p.owner))?;
        route.reaches(world, price).then(|| Plot::Former {
            at,
            price,
            cost: route.cost(price),
        })
    }

    /// Take one's own first, then the oldest site the exchange can settle, then new land.
    pub(super) fn quote_plot(
        &self,
        world: &WorldState,
        place: Place<'_>,
        node: i32,
        buyer: Account,
    ) -> Option<Plot> {
        let here = self
            .closed
            .iter()
            .enumerate()
            .filter(|(_, p)| p.node == node && !p.reserved);
        if let Some((at, _)) = here.clone().find(|(_, p)| p.owner == buyer) {
            return Some(Plot::Own { at });
        }
        let former = here
            .filter_map(|(at, _)| self.at_plot(world, place, at, buyer))
            .next();
        former.or_else(|| {
            (self.free(node as usize) > 0).then(|| Plot::Town {
                price: self.price(world, place.0, place.1, node as usize),
            })
        })
    }
}

pub(crate) fn plot_for(
    world: &WorldState,
    place: Place<'_>,
    node: i32,
    buyer: Account,
) -> Option<Plot> {
    world
        .get::<LandState>()
        .quote_plot(world, place, node, buyer)
}

/// Pay before spending any building money. A change to the exchange can still stop the purchase.
pub(crate) fn take_plot(
    world: &mut WorldState,
    place: Place<'_>,
    plot: Plot,
    node: i32,
    buyer: Account,
    kind: TransferKind,
) -> Option<i64> {
    let at = match plot {
        Plot::Town { price } => {
            if buyer.spendable(world)? < price {
                return None;
            }
            let land = world.get_mut::<LandState>();
            if land.free(node as usize) > 0 {
                land.used[node as usize] += 1;
            }
            return Some(transfer(
                world,
                buyer,
                Account::Households(node),
                price,
                kind,
            ));
        }
        Plot::Own { at } | Plot::Former { at, .. } => at,
    };
    let p = *world.get::<LandState>().closed.get(at)?;
    if p.node != node || world.get::<LandState>().at_plot(world, place, at, buyer) != Some(plot) {
        return None;
    }
    if let Plot::Former { price, .. } = plot {
        let route = CoinRoute::between(world, place, (buyer, p.owner))?;
        let fill = route.pay(world, (price, TransferKind::Purchase), Exact::Whole);
        if fill.destination != price {
            return None;
        }
        debug_assert_eq!(fill.source + fill.fee, plot.cost());
        crate::agents::merchants::exits::estate::plot_sold(world, p, price);
    }
    world.get_mut::<LandState>().closed.remove(at);
    if p.facility >= 0
        && world
            .try_get_mut::<TileWorks>()
            .is_some_and(|works| works.remove_facility(p.facility))
        && !p.reserved
    {
        world.get_mut::<LandState>().redeveloped[node as usize] += 1;
    }
    Some(plot.cost())
}

/// Saved titles must be live accounts. Every bankruptcy plot occurs in exactly one batch.
pub(crate) fn validate(ctx: &crate::SimContext) -> Result<(), crate::SimError> {
    use super::groups::{KIND_CLOSED_COMPANY, KIND_MERCHANT_ESTATE};
    use super::{AgentTable, ContractTable, FacilityTable, GroupTable};
    let world = &ctx.world;
    let Some(land) = world.try_get::<LandState>() else {
        return Ok(());
    };
    let error = || crate::SimError::Invalid("Invalid saved plot or estate title.".into());
    let mut held = Vec::new();
    for p in &land.closed {
        let owner_ok = match p.owner {
            Account::Households(n) => {
                (n as usize) < land.used.len() && world.household_account_node(n) == n
            }
            Account::Group(g) => world
                .get::<GroupTable>()
                .kind
                .get(g as usize)
                .is_some_and(|&k| {
                    k != KIND_CLOSED_COMPANY && (k == KIND_MERCHANT_ESTATE) == (p.estate_week >= 0)
                }),
            Account::Merchant(m) => (m as usize) < world.get::<AgentTable>().count(),
            _ => false,
        };
        if !owner_ok || p.since > ctx.turn() {
            return Err(error());
        }
        if p.facility >= 0 {
            let table = world.get::<FacilityTable>();
            let f = p.facility as usize;
            if table.node.get(f) != Some(&p.node) || table.level[f] != 0 {
                return Err(error());
            }
        }
        if p.estate_week >= 0 {
            let Account::Group(group) = p.owner else {
                return Err(error());
            };
            held.push((group, p.estate_week, p.facility));
        }
    }
    let mut recorded = Vec::new();
    if let Some(table) = world.try_get::<ContractTable>() {
        for estate in table.exits.estates.values() {
            for batch in &estate.batches {
                recorded.extend(batch.plots.iter().map(|&f| (estate.group, batch.week, f)));
            }
        }
    }
    held.sort_unstable();
    recorded.sort_unstable();
    (held == recorded).then_some(()).ok_or_else(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::asset_prices::land_price;
    use crate::agents::GroupTable;
    use crate::stats::journal_tests::fixture;

    #[test]
    fn a_full_place_sells_no_plot_and_keeps_its_count() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let (node, buyer) = (ctx.world.get::<GroupTable>().node[0], Account::Group(0));
        let n = node as usize;
        ctx.world.get_mut::<GroupTable>().cash[0] = 1000;
        let land = ctx.world.get_mut::<LandState>();
        land.plots[n] = land.used[n] + land.player_plots[n] + 1;
        let used = land.used[n];
        let config = &ctx.services.database.config;
        let on_sale = |world: &WorldState| {
            let nodes = ctx.services.get::<NodeTable>();
            let price = land_price(world, nodes, config, n);
            (plot_for(world, (nodes, config), node, buyer), price)
        };
        let (plot, price) = on_sale(&ctx.world);
        assert_eq!(plot, Some(Plot::Town { price }));
        let plot = Plot::Town { price: 300 };
        assert_eq!(plot.cost(), 300);
        // The second is for whoever was promised one before the place was full.
        for (paid, count) in [(300, used + 1), (600, used + 1)] {
            let kind = TransferKind::Construction;
            assert_eq!(
                take_plot(
                    &mut ctx.world,
                    (ctx.services.get(), config),
                    plot,
                    node,
                    buyer,
                    kind
                ),
                Some(300)
            );
            assert_eq!(ctx.world.get::<GroupTable>().cash[0], 1000 - paid);
            assert_eq!(ctx.world.get::<LandState>().used[n], count);
            assert_eq!(on_sale(&ctx.world).0, None);
        }
    }
    #[test]
    fn a_closed_plot_is_booked_as_a_purchase() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let node = ctx.world.get::<GroupTable>().node[0];
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.cash[0] = 100_000_000;
        let seller =
            Account::Group(groups.add(crate::agents::groups::KIND_COMPANY, node, -1, 0, false));
        let w = &mut ctx.world;
        let place = (
            ctx.services.get::<NodeTable>(),
            &ctx.services.database.config,
        );
        plot_closed(w, node, seller, -1);
        let buyer = Account::Group(0);
        let plot = plot_for(w, place, node, buyer).unwrap();
        take_plot(w, place, plot, node, buyer, TransferKind::Construction).unwrap();
        let paid = w.journal.records().last().unwrap();
        assert_eq!(
            (paid.payee, paid.kind, paid.amount),
            (seller, TransferKind::Purchase, plot.cost())
        );
    }

    #[test]
    fn the_town_never_takes_part_of_its_price() {
        let mut sim = fixture();
        let ctx = sim.context_mut();
        let w = &mut ctx.world;
        let node = w.get::<GroupTable>().node[0];
        let n = node as usize;
        w.get_mut::<GroupTable>().cash[0] = 299;
        let land = w.get_mut::<LandState>();
        let used = land.used[n];
        land.plots[n] = used + land.player_plots[n] + 1;
        let place = (
            ctx.services.get::<NodeTable>(),
            &ctx.services.database.config,
        );
        assert!(take_plot(
            w,
            place,
            Plot::Town { price: 300 },
            node,
            Account::Group(0),
            TransferKind::Construction
        )
        .is_none());
        assert_eq!(w.get::<GroupTable>().cash[0], 299);
        assert_eq!(w.get::<LandState>().used[n], used);
    }

    #[test]
    fn between_two_coins_the_exchange_pays_the_former_owner() {
        use crate::agents::groups::KIND_COMPANY;
        use crate::agents::BankState;
        use crate::economy::CurrencyState;
        use crate::world::node_currency;
        use fes_core::Fx;

        let mut sim = fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let node = ctx.world.get::<GroupTable>().node[0];
        let from = node_currency(nodes, node) as usize;
        let there = (0..nodes.count() as i32)
            .find(|&n| node_currency(nodes, n) as usize != from)
            .unwrap();
        let to = node_currency(nodes, there) as usize;
        let w = &mut ctx.world;
        let groups = w.get_mut::<GroupTable>();
        let seller = groups.add(KIND_COMPANY, there, -1, 0, false);
        let next = groups.add(KIND_COMPANY, node, -1, 0, false);
        let buyer = Account::Group(0);
        let place = (nodes, &ctx.services.database.config);
        let rates = &mut w.get_mut::<CurrencyState>().exchange_rate;
        rates[from] = Fx::from_int(3);
        rates[to] = Fx::ONE;
        plot_closed(w, node, Account::Group(seller), -1);
        plot_closed(w, node, Account::Group(next), -1);
        let price = land_price(w, nodes, place.1, node as usize);
        let source = (price + 2) / 3;
        let cost = source + place.1.exchange_fee.mul_int(source);
        assert!(cost > source);
        w.get_mut::<BankState>().international_reserve[to] = price;
        let plot = plot_for(w, place, node, buyer).unwrap();
        assert!(matches!(plot, Plot::Former { at: 0, .. }));
        assert_eq!(plot.cost(), cost);
        assert_eq!(
            plot_for(w, place, node, Account::Group(-1)),
            Some(plot),
            "the local syndicate has no group yet"
        );
        let kind = TransferKind::Construction;
        w.get_mut::<GroupTable>().cash[0] = cost - 1;
        let start = w.journal.records().len();
        assert!(take_plot(w, place, plot, node, buyer, kind).is_none());
        w.get_mut::<GroupTable>().cash[0] = cost;
        w.get_mut::<BankState>().international_reserve[to] = price - 1;
        assert!(take_plot(w, place, plot, node, buyer, kind).is_none());
        assert_eq!(w.journal.records().len(), start);
        assert_eq!(w.get::<LandState>().closed.len(), 2);
        assert!(matches!(
            plot_for(w, place, node, buyer),
            Some(Plot::Former { at: 1, .. })
        ));
        w.get_mut::<BankState>().international_reserve[to] = price;
        assert_eq!(take_plot(w, place, plot, node, buyer, kind), Some(cost));
        let cash = &w.get::<GroupTable>().cash;
        assert_eq!(
            (
                cash[0],
                cash[seller as usize],
                w.get::<LandState>().closed.len()
            ),
            (0, price, 1)
        );
    }
}

//! The scenario switch (spec 5.2, 5.7): a service the scenario builder registers. Free mode never
//! registers it, so every guard below reads "off" there and the C# behaviour is untouched.
#[cfg(test)]
mod tests;

use super::OpeningBuyerHold;
use crate::agents::places::state_enterprise_of;
use crate::agents::{GroupTable, NobleState, PlayerState};
use crate::context::{Services, SimContext};
use crate::stats::Account;
use crate::world::{NodeTable, RouteTable, Way};
use fes_core::WorldLevel;

/// Teaching rules of a running scenario. Each flag is read at one site in the systems.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScenarioRules {
    /// A scenario is running.
    pub active: bool,
    /// The economy's own random world events and financial events do not roll.
    pub random_events_off: bool,
    /// Random route encounters (the player's trips and the merchants') do not roll.
    pub encounters_off: bool,
    pub pending_raids: Vec<PendingRaid>,
    /// Raids the script tells of when the player stands at a place, not told yet.
    pub untold_raids: Vec<UntoldRaid>,
    /// The protected opening (spec 5.3): the first goods bought sell for 1.5 times what was paid,
    /// until the first sale.
    pub opening: Opening,
    /// Goods held at delivery for the contract buyer outside the domestic retail listings.
    pub stored_delivery: Option<super::OpeningDelivery>,
    /// Licences are sold at every town of a nation, not only at its core towns.
    pub licences_anywhere: bool,
}

/// A scripted raid waiting for the player's next trip between two places. It holds the ends: route
/// ids move when the entries are built again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingRaid {
    pub from: i32,
    pub to: i32,
    pub loss_permille: i32,
}

impl PendingRaid {
    /// The way runs along the whole road from one end to the other. A way that passes the two
    /// places by has all the tiles between them; it takes two of those to tell the direction.
    pub(crate) fn is_on(&self, routes: &RouteTable, way: &[i32]) -> bool {
        let route = routes.between(self.from, self.to, Way::Land);
        let Some(entry) = route.and_then(|route| routes.entry(route)) else {
            return false;
        };
        let road = match &entry.tiles[..] {
            [_, between @ .., _] if between.len() >= 2 => between,
            ends => ends,
        };
        way.windows(road.len())
            .any(|part| part.iter().zip(road).all(|(&a, &b)| a as u32 == b))
    }
}

/// A raid whose warning waits for the player at `stop`. Until then no journey runs over its road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UntoldRaid {
    pub stop: i32,
    pub raid: PendingRaid,
}

/// The protected opening's progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opening {
    /// No protected opening in this scenario, or it ended with the first sale.
    #[default]
    Off,
    /// Waiting for the player's first purchase.
    Waiting,
    /// The first purchase: this good, at this price a unit, this many units (only these sell at
    /// the protected price).
    Bought {
        good: i32,
        price: i32,
        quantity: i32,
    },
}

impl ScenarioRules {
    /// The rules every scenario starts with: active, no randomness.
    pub fn scenario() -> Self {
        Self {
            active: true,
            random_events_off: true,
            encounters_off: true,
            ..Self::default()
        }
    }
}

/// A firm bid in the currency of the first purchase. Each party keeps title to its reserved cash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OpeningBid {
    pub buyer: Account,
    pub sponsor: Account,
    pub continent: i32,
    pub base_price: i32,
    pub floor: i32,
    pub quantity: i32,
}

impl OpeningBid {
    pub(crate) fn balances(self) -> [(Account, i64); 2] {
        let units = i64::from(self.quantity);
        [
            (self.buyer, units * i64::from(self.base_price)),
            (
                self.sponsor,
                units * i64::from(self.floor - self.base_price),
            ),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpeningReserve {
    Hold {
        buyer: Account,
        currency: i32,
        coins: i64,
    },
    Bid(OpeningBid),
}

impl OpeningReserve {
    pub(crate) fn currency(self) -> i32 {
        match self {
            Self::Hold { currency, .. } => currency,
            Self::Bid(bid) => bid.continent,
        }
    }

    pub(crate) fn balances(self) -> impl Iterator<Item = (Account, i64)> {
        match self {
            Self::Hold { buyer, coins, .. } => [Some((buyer, coins)), None],
            Self::Bid(bid) => bid.balances().map(Some),
        }
        .into_iter()
        .flatten()
    }
}

pub(crate) fn reserve_authored_opening(
    ctx: &mut SimContext,
    start_node: &str,
    hold: OpeningBuyerHold,
) -> Result<(), String> {
    let nodes = ctx.services.get::<NodeTable>();
    let node = nodes
        .try_find(start_node)
        .ok_or_else(|| format!("unknown protected opening start node {start_node}"))?
        .0;
    let currency = nodes.continent[node as usize];
    if hold.currency != currency || currency < 0 || hold.coins <= 0 {
        return Err(format!("invalid protected opening hold at {start_node}"));
    }
    let nation = nodes.ancestor_at(node, WorldLevel::Nation);
    if nation < 0 {
        return Err(format!("no nation for protected opening at {start_node}"));
    }
    let groups = ctx.world.get::<GroupTable>();
    let buyer = state_enterprise_of(groups, nation);
    if buyer < 0 {
        return Err(format!(
            "no state enterprise for protected opening at {start_node}"
        ));
    }
    let account = Account::Group(buyer);
    if !crate::stats::hold_opening_buyer_cash(&mut ctx.world, account, currency, hold.coins) {
        return Err(format!(
            "state enterprise {buyer} cannot hold {} coins for the protected opening at {start_node}",
            hold.coins
        ));
    }
    Ok(())
}

fn waiting(ctx: &SimContext) -> bool {
    ctx.services
        .try_get::<ScenarioRules>()
        .is_some_and(|r| r.active && r.opening == Opening::Waiting)
}

fn local_house(ctx: &SimContext, node: i32) -> Option<i32> {
    let nodes = ctx.services.get::<NodeTable>();
    match nodes.level_of(node) {
        WorldLevel::Village | WorldLevel::Nation => Some(node),
        WorldLevel::Region => Some(nodes.ancestor_at(node, WorldLevel::Nation)).filter(|&n| n >= 0),
        WorldLevel::City => Some(ctx.world.get::<NobleState>().city_holder[node as usize])
            .filter(|&house| house >= 0),
        _ => None,
    }
}

fn funded_bid(ctx: &SimContext, price: i32, quantity: i32) -> Option<OpeningBid> {
    let node = ctx.world.get::<PlayerState>().node;
    let nodes = ctx.services.get::<NodeTable>();
    let nation = nodes.ancestor_at(node, WorldLevel::Nation);
    if nation < 0 || price <= 0 {
        return None;
    }
    let continent = nodes.continent[node as usize];
    let (buyer, buyer_cash) = match ctx.world.opening_reserve {
        Some(OpeningReserve::Hold {
            buyer,
            currency,
            coins,
        }) if currency == continent => (buyer, coins),
        _ => {
            let groups = ctx.world.get::<GroupTable>();
            let buyer = Account::Group(state_enterprise_of(groups, nation));
            (buyer, buyer.spendable(&ctx.world)?)
        }
    };
    let nobles = ctx.world.get::<NobleState>();
    let sponsor = local_house(ctx, node)?;
    let sponsor_cash = *nobles.cash.get(usize::try_from(sponsor).ok()?)?;
    let base_price = price;
    let floor = (i64::from(price) * 3 / 2).min(i64::from(i32::MAX)) as i32;
    if base_price <= 0 || base_price > floor {
        return None;
    }
    let premium = floor - base_price;
    let mut units = i64::from(quantity).min(buyer_cash / i64::from(base_price));
    if premium > 0 {
        units = units.min(sponsor_cash / i64::from(premium));
    }
    (units > 0).then_some(OpeningBid {
        buyer,
        sponsor: Account::Noble(sponsor),
        continent,
        base_price,
        floor,
        quantity: units as i32,
    })
}

/// An opening purchase is limited to units both named parties can fund now.
pub(crate) fn opening_purchase_limit(ctx: &SimContext, price: i32, quantity: i32) -> i32 {
    if waiting(ctx) {
        funded_bid(ctx, price, quantity).map_or(0, |bid| bid.quantity)
    } else {
        quantity
    }
}

/// Funds the protected bid and returns the unused hold for release after purchase.
pub(crate) fn authorize_opening(
    ctx: &mut SimContext,
    good: i32,
    price: i32,
    quantity: i32,
) -> Option<(Account, i64)> {
    if quantity <= 0 || !waiting(ctx) {
        return None;
    }
    let bid = funded_bid(ctx, price, quantity).expect("opening purchase was validated");
    assert_eq!(bid.quantity, quantity);
    let unused = crate::stats::reserve_opening_cash(&mut ctx.world, bid);
    ctx.services.get_mut::<ScenarioRules>().opening = Opening::Bought {
        good,
        price,
        quantity,
    };
    unused
}

pub(crate) fn opening_bid(ctx: &SimContext, good: i32) -> Option<OpeningBid> {
    let rules = ctx.services.try_get::<ScenarioRules>()?;
    if rules.active && matches!(rules.opening, Opening::Bought { good: g, .. } if g == good) {
        match ctx.world.opening_reserve {
            Some(OpeningReserve::Bid(bid)) => Some(bid),
            _ => None,
        }
    } else {
        None
    }
}

/// Return both balances to their owners before settling the first sale, or when time runs out.
pub(crate) fn release_opening(ctx: &mut SimContext) {
    if crate::stats::refund_opening_cash(&mut ctx.world) {
        ctx.services.get_mut::<ScenarioRules>().opening = Opening::Off;
    }
}

/// True when a scenario switched the random world and financial events off.
pub fn random_events_off(services: &Services) -> bool {
    services
        .try_get::<ScenarioRules>()
        .is_some_and(|r| r.active && r.random_events_off)
}

/// True when a scenario switched the random route encounters off.
pub fn encounters_off(services: &Services) -> bool {
    services
        .try_get::<ScenarioRules>()
        .is_some_and(|r| r.active && r.encounters_off)
}

/// True when a scenario keeps the player's journeys to the roads: off them nothing can happen in it,
/// so a trail would lead round licence, toll and raid for free.
pub(crate) fn roads_only(services: &Services) -> bool {
    services
        .try_get::<ScenarioRules>()
        .is_some_and(|r| r.active)
}

/// The place to stop at before a journey may take this way.
pub(crate) fn stop_before(services: &Services, way: &[i32]) -> Option<i32> {
    let rules = services.try_get::<ScenarioRules>()?;
    let routes = services.get::<RouteTable>();
    let mut untold = rules.untold_raids.iter();
    untold.find(|u| u.raid.is_on(routes, way)).map(|u| u.stop)
}

/// Takes the first waiting raid that `strikes`: its cargo loss in permille.
pub(crate) fn take_raid(
    services: &mut Services,
    strikes: impl Fn(&RouteTable, &PendingRaid) -> bool,
) -> Option<i32> {
    let routes = services.get::<RouteTable>();
    let rules = services.try_get::<ScenarioRules>()?;
    let mut waiting = rules.pending_raids.iter();
    let at = waiting.position(|raid| strikes(routes, raid))?;
    let rules = services.get_mut::<ScenarioRules>();
    Some(rules.pending_raids.remove(at).loss_permille)
}

/// True when a scenario sells licences at every town of a nation.
pub fn licences_anywhere(services: &Services) -> bool {
    services
        .try_get::<ScenarioRules>()
        .is_some_and(|r| r.active && r.licences_anywhere)
}

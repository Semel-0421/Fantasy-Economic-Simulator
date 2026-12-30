//! What a noble house buys for itself on its own market (dispositions design N1 to N4).
use super::markets::{lot_owner_currency, MarketStore};
use super::name_demand::{Asked, NameShelf};
use super::settlement::settle_market_purchase;
use super::treasure::{keep, location, Holder};
use super::HouseholdState;
use crate::agents::regional_guilds::names::is_named;
use crate::agents::splendour::{count, Host};
use crate::agents::NobleState;
use crate::context::Services;
use crate::stats::{Account, GoodsRecord};
use crate::world::{NodeTable, WorldState};
use crate::SimClock;
use fes_core::{GoodId, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTraits;
use std::cmp::Reverse;

/// A base good the market carries: its cells, the best grade first.
type Offer = Vec<usize>;

/// Luxuries, then semi-luxuries, then what is left: the necessities.
fn class(traits: &GoodTraits) -> usize {
    match (traits.is_luxury, traits.is_semi) {
        (true, _) => 0,
        (_, true) => 1,
        _ => 2,
    }
}

/// The market a house buys on, and what it sees there.
struct Buyer {
    house: i32,
    account: Account,
    market: usize,
    currency: i32,
    turn: i32,
    names: NameShelf,
}

impl Buyer {
    fn new(world: &WorldState, services: &Services, house: i32) -> Self {
        let nodes = services.get::<NodeTable>();
        let (market, account) = location(world, Holder::Noble(house));
        Self {
            house,
            account,
            market,
            currency: nodes.continent[market],
            turn: world.get::<SimClock>().turn,
            names: NameShelf::of(world, services, market),
        }
    }

    /// The place whose people it lives among: a king's is his capital.
    fn place(&self, nodes: &NodeTable) -> usize {
        match nodes.level_of(self.house) {
            WorldLevel::Village => self.house as usize,
            _ => self.market,
        }
    }

    /// What it wants, in order: by class, the best grade there is, the lower price of that grade,
    /// the lower id. No necessity while the people of its place went short of any this year.
    fn wants(&self, world: &WorldState, db: &GameDatabase, place: usize) -> Vec<Offer> {
        let people = world.get::<HouseholdState>();
        let fed = people.necessity_met[place] >= people.necessity_wanted[place];
        let markets = world.get::<MarketStore>();
        let mut wants = Vec::new();
        for good in db.goods.iter().step_by(QualityGrade::COUNT) {
            let (id, class) = (good.id.0, class(&good.traits));
            if markets.good_base_demand[id as usize] <= 0 || (class == 2 && !fed) {
                continue;
            }
            let priced = |&cell: &usize| markets.price[cell] > 0;
            let cells = markets.grade_cells(self.market, id).into_iter().rev();
            let offer: Offer = cells.flatten().filter(priced).collect();
            if let Some(&best) = offer.first() {
                let grade = markets.cell_good[best] - id;
                wants.push(((class, Reverse(grade), markets.price[best], id), offer));
            }
        }
        wants.sort_unstable();
        wants.into_iter().map(|(_, offer)| offer).collect()
    }

    /// Buys the units of `cell` that `coins` pay for, as far as others offer them, those under a
    /// name first. Returns the coins left.
    fn take(&self, world: &mut WorldState, services: &Services, cell: usize, coins: i64) -> i64 {
        let markets = world.get::<MarketStore>();
        let price = i64::from(markets.price[cell]);
        let good = GoodId(markets.cell_good[cell]).base_index();
        let mut left = coins;
        for named in self.names.of_good(good) {
            let asked = Asked::named(price, named.premium);
            left = self.take_lots(world, services, (cell, Some(named.name)), (asked, left));
        }
        self.take_lots(world, services, (cell, None), (Asked::plain(price), left))
    }

    /// `take` of the lots of a cell under one name, or under none.
    fn take_lots(
        &self,
        world: &mut WorldState,
        services: &Services,
        (cell, name): (usize, Option<u16>),
        (asked, coins): (Asked, i64),
    ) -> i64 {
        let markets = world.get::<MarketStore>();
        let good = markets.cell_good[cell];
        let units = asked.units_for(coins).min(i64::from(i32::MAX)) as i32;
        if units == 0 {
            return coins;
        }
        let nodes = services.get::<NodeTable>();
        let lots = markets.quote_open_lots(cell, self.account, units, |lot| {
            lot.mark.map(|mark| mark.name) == name
                && lot_owner_currency(world, nodes, lot.owner) == Some(self.currency)
        });
        if lots.is_empty() {
            return coins;
        }
        assert!(world.get_mut::<MarketStore>().consume_owned(cell, &lots));
        let mut left = coins;
        for lot in lots {
            let qty = i64::from(lot.units);
            let goods = GoodsRecord {
                seller: lot.owner,
                buyer: self.account,
                good,
                qty,
                value: asked.worth(qty),
                turn: self.turn,
            };
            settle_market_purchase(world, cell, goods, lot);
            keep(world, Holder::Noble(self.house), good, qty);
            let named = is_named(world, lot.mark);
            let house = Host::House(self.house);
            count(world, &services.database, house, good, qty, named);
            left -= goods.value;
        }
        left
    }
}

/// Spends up to `budget` of what the house's purse holds, an equal part on each good it wants, and
/// returns the coins paid. A rest that buys no unit of the best grade goes on to the next good. One
/// that would is unmet demand: it leaves a bid, and the coins stay in the purse.
pub fn buy_for_house(world: &mut WorldState, services: &Services, house: i32, budget: i64) -> i64 {
    let budget = budget.min(world.get::<NobleState>().cash[house as usize]);
    if budget <= 0 {
        return 0;
    }
    let nodes = services.get::<NodeTable>();
    let buyer = Buyer::new(world, services, house);
    let wants = buyer.wants(world, &services.database, buyer.place(nodes));
    let Some(part) = budget.checked_div(wants.len() as i64) else {
        return 0;
    };
    let mut paid = 0;
    let mut carried = budget - part * wants.len() as i64;
    for offer in wants {
        let coins = part + std::mem::take(&mut carried);
        let mut left = coins;
        for &cell in &offer {
            left = buyer.take(world, services, cell, left);
        }
        paid += coins - left;
        let markets = world.get_mut::<MarketStore>();
        let missing = left / i64::from(markets.price[offer[0]]);
        if missing == 0 {
            carried = left;
            continue;
        }
        let bid = &mut markets.input_bid[offer[0]];
        *bid = MarketStore::clamp_to_non_negative_int(i64::from(*bid) + missing);
    }
    paid
}

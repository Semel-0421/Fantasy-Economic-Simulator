//! What somebody rich buys for his table on his own market: a noble house (dispositions design N1 to
//! N4), and whoever is in a race (splendour design SR4).
use super::markets::{lot_owner_currency, MarketStore};
use super::name_demand::{Asked, NameShelf};
use super::settlement::settle_table_purchase;
use super::treasure::{keep, location, Holder};
use super::HouseholdState;
use crate::agents::private_banks::fund::coins_of;
use crate::agents::regional_guilds::names::is_named;
use crate::agents::splendour::{count, shows_in_use, Host};
use crate::context::Services;
use crate::stats::inventory::owner_group;
use crate::stats::{Account, GoodsRecord, TransferKind};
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

/// Who has a table laid, on which market, and for how much.
pub struct Table {
    pub payer: Account,
    pub kind: TransferKind,
    pub host: Host,
    pub market: usize,
    pub budget: i64,
    /// Nothing but what shows once it is used.
    pub fine_only: bool,
}

impl Table {
    /// The ordinary table of a house, still without a budget.
    pub(crate) fn of_house(world: &WorldState, house: i32) -> Self {
        let (market, payer) = location(world, Holder::Noble(house));
        Self {
            payer,
            kind: TransferKind::Purchase,
            host: Host::House(house),
            market,
            budget: 0,
            fine_only: false,
        }
    }
}

/// The table's market, and what its buyer sees there.
struct Buyer<'a> {
    table: &'a Table,
    currency: i32,
    turn: i32,
    names: NameShelf,
}

impl<'a> Buyer<'a> {
    fn new(world: &WorldState, services: &Services, table: &'a Table) -> Self {
        Self {
            table,
            currency: services.get::<NodeTable>().continent[table.market],
            turn: world.get::<SimClock>().turn,
            names: NameShelf::of(world, services, table.market),
        }
    }

    /// The place whose people it lives among: a king's is his capital.
    fn place(&self, nodes: &NodeTable) -> usize {
        match self.table.host {
            Host::House(node) if nodes.level_of(node) == WorldLevel::Village => node as usize,
            _ => self.table.market,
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
            let fits = |&cell: &usize| {
                let is_fine = || shows_in_use(db, markets.cell_good[cell]);
                markets.price[cell] > 0 && (!self.table.fine_only || is_fine())
            };
            let cells = markets.grade_cells(self.table.market, id).into_iter().rev();
            let offer: Offer = cells.flatten().filter(fits).collect();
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
        let firm = owner_group(world, self.table.payer);
        let lots = markets.quote_open_lots(cell, self.table.payer, units, |lot| {
            lot.mark.map(|mark| mark.name) == name
                && lot_owner_currency(world, nodes, lot.owner) == Some(self.currency)
                && (firm.is_none() || owner_group(world, lot.owner) != firm)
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
                buyer: self.table.payer,
                good,
                qty,
                value: asked.worth(qty),
                turn: self.turn,
            };
            settle_table_purchase(world, cell, self.table.kind, goods, lot);
            if let Host::House(house) = self.table.host {
                keep(world, Holder::Noble(house), good, qty);
            }
            let named = is_named(world, lot.mark);
            count(world, &services.database, self.table.host, good, qty, named);
            left -= goods.value;
        }
        left
    }
}

/// `buy_for_table` for a house's ordinary table.
pub fn buy_for_house(world: &mut WorldState, services: &Services, house: i32, budget: i64) -> i64 {
    let table = Table {
        budget,
        ..Table::of_house(world, house)
    };
    buy_for_table(world, services, &table)
}

/// Spends up to the budget of what the purse holds, an equal part on each good it wants, and
/// returns the coins paid. A rest that buys no unit of the best grade goes on to the next good. One
/// that would is unmet demand: it leaves a bid, and the coins stay in the purse.
pub fn buy_for_table(world: &mut WorldState, services: &Services, table: &Table) -> i64 {
    let budget = table.budget.min(coins_of(world, table.payer));
    if budget <= 0 {
        return 0;
    }
    let nodes = services.get::<NodeTable>();
    let buyer = Buyer::new(world, services, table);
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

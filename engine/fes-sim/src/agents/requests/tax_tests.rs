//! The luxury tax on orders of households is the one of the shop (regional guilds design 8.3, RB4).
use super::least::enter;
use super::settle::{pay_seller, sweep};
use super::{NewRequest, Poster, RequestBoard};
use crate::agents::discontent::Discontent;
use crate::agents::purses_systems::settle_spending;
use crate::economy::household_cash::ConsumptionSale;
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::macro_accounts::lines::{boundary_line, BoundaryLine};
use crate::stats::{transfer, Account, Record, TransferKind};
use crate::world::NodeTable;
use crate::{SimClock, Simulation};
use fes_core::{Fx, GoodId, WorldLevel};

const SELLER: Account = Account::Facility(0);
const UNITS: i64 = 7;
const REWARD: i64 = 1_235;
const WORTH: i64 = UNITS * REWARD;

/// A city whose households buy one good and hold just the coins for it.
struct Place {
    sim: Simulation,
    node: i32,
    good: i32,
}

/// The coins that left a purse for goods: what the seller got, and each tax with who got it.
type Paid = (i64, Vec<(Account, i64)>);

impl Place {
    fn new(necessity: bool) -> Self {
        let sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context();
        let (nodes, db) = (ctx.services.get::<NodeTable>(), &ctx.services.database);
        let markets = ctx.world.get::<MarketStore>();
        let mut cities = 0..nodes.count() as i32;
        let node = cities
            .find(|&n| nodes.level_of(n) == WorldLevel::City)
            .expect("a city");
        let bought = |good: &usize| {
            let traits = &db.goods[*good].traits;
            let wanted = traits.is_necessity == necessity && db.goods[*good].base_demand > 0;
            wanted && markets.try_find_cell(node as usize, *good as i32).is_some()
        };
        let good = (0..db.goods.len()).find(bought).expect("a good") as i32;
        let mut place = Self { sim, node, good };
        let homes = place.homes();
        homes.cash.fill(0);
        place.hand(place.households());
        place
    }

    fn homes(&mut self) -> &mut HouseholdCash {
        self.sim.context_mut().world.get_mut()
    }

    fn households(&self) -> Account {
        Account::Households(self.node).canonical(self.sim.world())
    }

    fn hand(&mut self, who: Account) {
        let world = &mut self.sim.context_mut().world;
        let kind = TransferKind::Seeding;
        assert_eq!(transfer(world, Account::Genesis, who, WORTH, kind), WORTH);
    }

    fn cash(&self) -> i64 {
        let homes = self.sim.world().get::<HouseholdCash>();
        homes.cash[self.households().node(self.sim.world()) as usize]
    }

    /// The payments for goods and the taxes that `pay` makes.
    fn paid(&mut self, pay: impl FnOnce(&mut Self)) -> Paid {
        let first = self.sim.world().journal.records().len();
        pay(self);
        let records = &self.sim.world().journal.records()[first..];
        let to_seller = |r: &&Record| (r.payee, r.kind) == (SELLER, TransferKind::Purchase);
        let taxes = records.iter().filter(|r| r.kind == TransferKind::Tax);
        let line = Some(BoundaryLine::TaxHouseholds);
        assert!(taxes.clone().all(|r| boundary_line(r) == line));
        let got = records.iter().filter(to_seller).map(|r| r.amount).sum();
        (got, taxes.map(|r| (r.payee, r.amount)).collect())
    }

    /// They buy the good in the shop.
    fn buy(&mut self) {
        let (node, good) = (self.node as usize, self.good);
        let necessity = self.sim.context().services.database.goods[good as usize]
            .traits
            .is_necessity;
        let homes = self.homes();
        homes.cash[node] -= WORTH;
        homes.spent.fill(0);
        homes.spent[node] = WORTH;
        homes.desired_necessity[node] = WORTH * i64::from(necessity);
        homes.consumption_sales = vec![ConsumptionSale {
            sequence: 0,
            agency: None,
            basis: None,
            basis_currency: None,
            buyer: node as i32,
            seller: SELLER,
            market: node as i32,
            good,
            quantity: UNITS,
            needed: UNITS * i64::from(necessity),
            value: WORTH,
            named: false,
            exchange: None,
        }];
        settle_spending(self.sim.context_mut(), None);
    }

    /// `payers` lay in an order at the place.
    fn order(&mut self, payers: &[(Account, i64)]) -> usize {
        let new = NewRequest {
            poster: Poster::Town(self.node),
            node: self.node,
            good: self.good,
            min_grade: GoodId(self.good).grade(),
            quantity: UNITS,
            reward: REWARD,
            posted: 0,
            deadline: 8,
        };
        enter(&mut self.sim.context_mut().world, new, -1, payers).expect("a paid order")
    }

    /// Somebody brings all of it.
    fn fill(&mut self, r: usize) {
        let ctx = self.sim.context_mut();
        let board = ctx.world.get_mut::<RequestBoard>();
        let q = board.requests()[r];
        let coins = board.deliver(r, UNITS);
        let got = pay_seller(&mut ctx.world, &ctx.services, &q, SELLER, coins);
        assert_eq!(ctx.world.get::<RequestBoard>().requests()[r].escrow, 0);
        assert!(got <= coins);
    }
}

fn rate() -> i64 {
    let sim = crate::stats::journal_tests::fixture();
    let rate = sim.context().services.database.config.luxury_tax;
    assert!(rate > Fx::ZERO);
    rate.raw()
}

#[test]
fn a_shop_and_an_order_send_the_same_tax_to_the_same_purse() {
    let in_shop = Place::new(false).paid(Place::buy);
    let mut place = Place::new(false);
    let all = [(place.households(), WORTH)];
    let by_order = place.paid(|place| {
        let r = place.order(&all);
        place.fill(r);
    });
    let tax = Fx::mul_int_clamped(WORTH, rate());
    let [(purse, due)] = by_order.1[..] else {
        panic!("one tax: {by_order:?}");
    };
    assert_eq!((by_order.0, due), (WORTH - tax, tax));
    assert_eq!(in_shop.1, [(purse, due)]);
}

#[test]
fn player_delivery_reports_the_tax_paid_from_escrow() {
    use super::player::{deliver_player_lot, PLAYER_GROUP};
    use crate::agents::cargo::{CargoTable, PLAYER_CART};
    use crate::agents::player::PlayerState;

    let mut place = Place::new(false);
    let r = place.order(&[(place.households(), WORTH)]);
    let ctx = place.sim.context_mut();
    let currency = ctx.services.get::<NodeTable>().continent[place.node as usize];
    ctx.world.get_mut::<PlayerState>().node = place.node;
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.clear(PLAYER_CART);
    cargo.change(PLAYER_CART, place.good, UNITS as i32);
    assert!(ctx
        .world
        .get_mut::<RequestBoard>()
        .take_lot(r, PLAYER_GROUP, UNITS, 0, currency));
    let first = ctx.world.journal.records().len();
    let settled = deliver_player_lot(&mut ctx.world, &ctx.services, 0).unwrap();
    let payments = &ctx.world.journal.records()[first..];
    let tax: i64 = payments
        .iter()
        .filter(|r| r.kind == TransferKind::Tax)
        .map(|r| r.amount)
        .sum();
    assert!(tax > 0);
    assert_eq!((settled.gross, settled.tax), (WORTH, tax));
}

#[test]
fn an_ordered_necessity_pays_none() {
    assert_eq!(Place::new(true).paid(Place::buy).1, []);
    let mut place = Place::new(true);
    let all = [(place.households(), WORTH)];
    let paid = place.paid(|place| {
        let r = place.order(&all);
        place.fill(r);
    });
    assert_eq!(paid, (WORTH, vec![]));
}

#[test]
fn what_the_house_added_is_not_taxed() {
    let mut place = Place::new(false);
    let house = Account::Noble(place.node);
    place.hand(house);
    let own = WORTH / 3;
    let both = [(place.households(), own), (house, WORTH - own)];
    let (got, taxes) = place.paid(|place| {
        let r = place.order(&both);
        place.fill(r);
    });
    let tax = Fx::mul_int_clamped(own, rate());
    assert_eq!((got, taxes[0].1), (WORTH - tax, tax));
}

#[test]
fn an_order_that_ends_unfilled_pays_none() {
    let mut place = Place::new(false);
    let all = [(place.households(), WORTH)];
    let (got, taxes) = place.paid(|place| {
        place.order(&all);
        assert_eq!(place.cash(), 0);
        let ctx = place.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = 8;
        sweep(&mut ctx.world, &mut ctx.events, 8);
    });
    assert_eq!((got, taxes, place.cash()), (0, vec![], WORTH));
}

#[test]
fn luxury_tax_of_the_place_is_cut_and_the_seller_keeps_it() {
    let whole = Fx::mul_int_clamped(WORTH, rate());
    let mut shop = Place::new(false);
    let mut board = Place::new(false);
    let all = [(board.households(), WORTH)];
    for place in [&mut shop, &mut board] {
        let node = place.households().node(place.sim.world()) as usize;
        let world = &mut place.sim.context_mut().world;
        world.get_mut::<Discontent>().figure[node] = 1_000;
    }
    let cut = |paid: Paid| (paid.0, paid.1.iter().map(|tax| tax.1).sum::<i64>());
    let halved = (WORTH - whole / 2, whole / 2);
    assert_eq!(cut(shop.paid(Place::buy)), halved);
    let by_order = board.paid(|place| {
        let r = place.order(&all);
        place.fill(r);
    });
    assert_eq!(cut(by_order), halved);
}

/// Each lot is rounded for itself, so a unit of a hundred can bear more than a single one.
#[test]
fn no_lot_bears_more_than_a_unit_is_weighed_by() {
    let mut place = Place::new(false);
    let all = [(place.households(), WORTH)];
    let r = place.order(&all);
    let node = place.households().node(place.sim.world()) as usize;
    let mut close = false;
    for figure in [0, 1, 333, 410, 999, 1_000] {
        let world = &mut place.sim.context_mut().world;
        world.get_mut::<Discontent>().figure[node] = figure;
        for reward in (1..60).chain(1_000..1_060) {
            let ctx = place.sim.context();
            let mut q = ctx.world.get::<RequestBoard>().requests()[r];
            (q.open, q.reward) = (150, reward);
            (q.escrow, q.purse_part) = (150 * reward, 150 * reward);
            let unit = q.tax_of_unit(&ctx.world, &ctx.services);
            for units in 1..=q.open {
                let tax = q.luxury_tax(&ctx.world, &ctx.services, units * reward).0;
                assert!(tax <= units * unit, "{units} at {reward}, figure {figure}");
                close |= tax > units * (unit - 1);
            }
        }
    }
    assert!(close, "a coin less would be too little");
}

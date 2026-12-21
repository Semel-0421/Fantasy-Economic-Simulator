//! Plan 4a Task 12 Step 1a: goods whose book cost is unknown (start stock, inputs from another
//! continent, short production runs) carry a tax cost beside it. Banking treats such a lot like
//! any other and never gives it a book cost: not zero, not an invented value.
use crate::common;
use crate::consignment_bills::{scene_seeded, Scene};

use common::banks::assert_full_reserve;
use common::{assert_saved_and_loaded, continent_money};
use fes_core::Fx;
use fes_sim::agents::credit::{draw_bill, fill_pledged, BillTerms, CollateralOrder};
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::{BillRoom, FacilityTable, GroupTable, PrivateBanks};
use fes_sim::economy::markets::{InventoryBasis, LotFill};
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::Account;
use fes_sim::{views, System};

const SEED: u64 = 1;
const UNITS: i32 = 10;
/// The tax cost of the ten units, in Q16 coins.
const TAX_COST: i128 = 80 * Fx::ONE_RAW as i128;

/// The bill scene on seed 1 with a postal bank that can lend and a trade bank that can guarantee.
struct Pledge {
    s: Scene,
    trade: i32,
}

impl Pledge {
    /// `unpriced`: the ten units carry a tax cost and no book cost; else a book cost of 80.
    fn new(unpriced: bool) -> Self {
        let mut s = scene_seeded(&[], 300, SEED);
        let Account::Group(postal) = s.bank else {
            unreachable!()
        };
        let world = &mut s.sim.context_mut().world;
        let banks = world.get::<PrivateBanks>();
        let nation = banks.nation_of(postal) as usize;
        let trade = banks.trade[nation];
        world.get_mut::<BillRoom>().room[nation] = 100_000;
        let groups = world.get_mut::<GroupTable>();
        groups.cash[postal as usize] = 100_000;
        groups.cash[trade as usize] = 100_000;
        if unpriced {
            let basis = InventoryBasis::tax_only(s.guild, TAX_COST);
            let markets = world.get_mut::<MarketStore>();
            let taken = markets.withdraw_owned_with_basis(s.cell, s.borrower, UNITS);
            assert_eq!(taken.iter().map(|lot| lot.units).sum::<i32>(), UNITS);
            assert!(markets.consign_owned_with_basis(s.cell, s.borrower, UNITS, basis));
        }
        Self { s, trade }
    }

    fn markets(&self) -> &MarketStore {
        self.s.sim.world().get::<MarketStore>()
    }

    fn value(&self) -> i64 {
        self.markets()
            .collateral_value(self.s.cell, self.s.borrower, UNITS)
    }

    fn set_price(&mut self, price: i32) {
        let cell = self.s.cell;
        self.s
            .sim
            .context_mut()
            .world
            .get_mut::<MarketStore>()
            .price[cell] = price;
    }

    /// The lots `owner` has on the shelf.
    fn lots(&self, owner: Account) -> Vec<LotFill> {
        let lots = self.markets().titled_lots();
        lots.filter(|&(cell, lot)| cell == self.s.cell && lot.owner == owner)
            .map(|(_, lot)| lot)
            .collect()
    }

    /// The borrower's goods still have their tax cost and no book cost.
    fn assert_unpriced(&self, what: &str) {
        let lots = self.lots(self.s.borrower);
        assert_eq!(
            lots.iter().map(|lot| lot.units).sum::<i32>(),
            UNITS,
            "{what}"
        );
        let tax: i128 = lots
            .iter()
            .map(|lot| {
                let basis = lot.basis.expect("a basis");
                assert_eq!(basis.book_cost(), None, "{what}: no book cost");
                basis.tax_cost_raw(self.s.guild)
            })
            .sum();
        assert_eq!(tax, TAX_COST, "{what}: the tax cost");
    }

    /// A bill of `face` on the ten units, held by the postal bank and guaranteed by the trade bank.
    fn draw(&mut self, face: i64) -> u64 {
        let terms = BillTerms {
            units: UNITS,
            face,
            recourse: true,
            guarantor: self.trade,
            payable_at: -1,
        };
        let s = &mut self.s;
        draw_bill(s.sim.context_mut(), s.cell, s.borrower, s.bank, terms).expect("a bill")
    }

    fn advance(&self) -> i64 {
        self.s.sim.world().get::<BillRoom>().secured[0].advance
    }

    fn set_issuer_cash(&mut self, coins: i64) {
        let Account::Facility(f) = self.s.borrower else {
            unreachable!()
        };
        let world = &mut self.s.sim.context_mut().world;
        world.get_mut::<FacilityTable>().cash[f as usize] = coins;
    }

    fn fall_due(&mut self) {
        let ctx = self.s.sim.context_mut();
        let turn = ctx.turn();
        ctx.world.get_mut::<BillRoom>().secured[0].due = turn;
        CreditSystem::default().execute(ctx).unwrap();
    }

    /// Every continent's money. The scene sets balances by hand, so a test compares with this
    /// instead of with the coin supply.
    fn money(&self) -> Vec<i64> {
        let continents = self.s.sim.world().get::<CurrencyState>().coin_supply.len();
        (0..continents)
            .map(|c| continent_money(&self.s.sim, c))
            .collect()
    }

    /// Custody is covered in full and no coin was made or lost since `before`.
    fn assert_whole(&self, before: &[i64], what: &str) {
        assert_full_reserve(&self.s.sim, what);
        assert_eq!(
            self.money(),
            before,
            "{what}: every continent keeps its coins"
        );
    }
}

// (a) Pledged, the lot is valued like any lot; released, its costs are what they were.
#[test]
fn an_unpriced_lot_is_pledged_at_the_lower_of_intake_and_market_price() {
    let (mut known, mut unpriced) = (Pledge::new(false), Pledge::new(true));
    unpriced.assert_unpriced("on the shelf");
    for price in [300, 120, 900] {
        known.set_price(price);
        unpriced.set_price(price);
        let expected = i64::from(UNITS) * i64::from(price.min(300));
        assert_eq!(unpriced.value(), expected, "at price {price}");
        assert_eq!(unpriced.value(), known.value(), "at price {price}");
    }
    known.set_price(300);
    unpriced.set_price(300);
    let before = unpriced.money();
    let (a, b) = (known.draw(2_000), unpriced.draw(2_000));
    assert_eq!(unpriced.advance(), known.advance());
    assert_eq!(unpriced.markets().pledged_units(b), UNITS);
    assert_eq!(known.markets().pledged_units(a), UNITS);
    unpriced.assert_unpriced("pledged");
    unpriced.assert_whole(&before, "pledged");
    assert_saved_and_loaded(&unpriced.s.sim);
}

#[test]
fn a_paid_bill_leaves_the_unpriced_lot_as_it_was() {
    let mut p = Pledge::new(true);
    let id = p.draw(2_000);
    p.set_issuer_cash(5_000);
    let before = p.money();
    p.fall_due();
    assert!(p.s.sim.world().get::<BillRoom>().secured.is_empty(), "paid");
    assert_eq!(p.markets().pledged_units(id), 0, "released");
    p.assert_unpriced("after the bill was paid");
    p.assert_whole(&before, "after the bill was paid");
}

// (b) Seized and sold, the sale is booked without a cost error and without an invented book cost.
#[test]
fn a_seized_unpriced_lot_is_sold_without_an_invented_book_cost() {
    let mut p = Pledge::new(true);
    let id = p.draw(2_000);
    p.set_issuer_cash(0);
    let buyer = Account::Group(p.s.buyer);
    let ctx = p.s.sim.context_mut();
    ctx.world.get_mut::<GroupTable>().cash[p.s.buyer as usize] = 5_000;
    let before = p.money();
    let ctx = p.s.sim.context_mut();
    let order = CollateralOrder {
        buyer,
        units: UNITS,
        price: 150,
        commission: 2,
        storage: 3,
    };
    assert!(fill_pledged(ctx, id, order), "the collateral is sold");
    let world = p.s.sim.world();
    let sale = world.journal.goods().last().expect("the sale");
    assert_eq!((sale.seller, sale.buyer), (p.s.borrower, buyer));
    assert_eq!((sale.qty, sale.value), (i64::from(UNITS), 1_500));
    let cost = world
        .journal
        .external_inventory_costs()
        .last()
        .expect("the cost of the sale");
    let basis = cost.basis.expect("the seller's basis");
    assert_eq!(
        basis.book_cost(),
        None,
        "no book cost is invented for the seller"
    );
    assert_eq!(basis.tax_cost_raw(p.s.guild), TAX_COST);
    // The buyer paid a price, so its cost is known.
    let bought = p.lots(buyer);
    assert_eq!(bought.iter().map(|lot| lot.units).sum::<i32>(), UNITS);
    let book: i64 = bought
        .iter()
        .map(|lot| lot.basis.unwrap().book_cost().unwrap())
        .sum();
    assert_eq!(book, 1_500);
    assert!(p.lots(p.s.borrower).is_empty());
    p.assert_whole(&before, "after the sale");
    assert_saved_and_loaded(&p.s.sim);
}

// (c) A guard: nothing that 4a publishes or decides reads the book cost of goods, so an unpriced
// lot changes none of it.
#[test]
fn bank_figures_do_not_depend_on_a_lots_book_cost() {
    let (mut known, mut unpriced) = (Pledge::new(false), Pledge::new(true));
    known.draw(2_000);
    unpriced.draw(2_000);
    let seen = |p: &Pledge| {
        let ctx = p.s.sim.context();
        (views::private_banks(ctx), views::statement(ctx))
    };
    let (a, b) = (seen(&known), seen(&unpriced));
    assert_eq!(a, b);
    let trade =
        b.0.banks
            .iter()
            .find(|bank| bank.bank == unpriced.trade)
            .unwrap();
    assert_eq!(trade.guaranteed_face, 2_000);
    assert_eq!(trade.guarantee_reserve, 2_000);
    assert!(trade.book_capital > 0 && trade.share_price.raw() > 0);
    unpriced.assert_unpriced("after the views were read");
}

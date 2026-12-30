//! The premium of a name is part of the price: one payment, one goods record, one base of tax and
//! commissions (regional guilds design PN5).
use super::withheld_tax::COST;
use super::*;
use crate::agents::regional_guilds::guild_region;
use crate::economy::markets::LotMark;
use crate::economy::name_demand::{buy_names, NameShelf};
use crate::economy::settlement::accrue_storage;
use crate::testing::names;
use fes_core::GoodId;

/// What each unit costs on the shelf.
const PRICE: i64 = 20;

impl MarketFixture {
    /// A name from elsewhere on what came to the shelf last, which people want.
    fn name_last(&mut self) {
        let ctx = self.sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let here = guild_region(nodes, self.market as i32);
        let mut regions = (0..nodes.count() as i32).map(|node| guild_region(nodes, node));
        let away = regions.find(|&region| region >= 0 && region != here);
        let away = away.expect("another region");
        let markets = ctx.world.get_mut::<MarketStore>();
        let good = GoodId(markets.cell_good[self.cell]).base_index();
        let first = good as usize * fes_core::QualityGrade::COUNT;
        markets.good_base_demand[first..first + 4].fill(10_000);
        let name = names::grant(&mut ctx.world, (away, 0), good);
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.seal_last(self.cell, Some(LotMark { name, maker: 0 }));
    }

    /// The one sale the households make for a name: units, coins, and what the buyer paid.
    fn buy_name(&mut self) -> (i64, i64) {
        let before = self.sim.world().get::<HouseholdCash>().cash[self.payer];
        let coins = money(self.sim.context());
        buy_names(self.sim.context_mut());
        let ctx = self.sim.context();
        assert_eq!(money(ctx), coins, "no coin made or lost");
        let [sale] = ctx.world.journal.goods() else {
            panic!("one goods record: {:?}", ctx.world.journal.goods());
        };
        let paid = before - ctx.world.get::<HouseholdCash>().cash[self.payer];
        assert_eq!(paid, sale.value, "one payment");
        (sale.qty, sale.value)
    }

    /// Thousandths over the shelf price of the one name on it.
    fn premium(&self) -> i64 {
        let ctx = self.sim.context();
        NameShelf::of(&ctx.world, &ctx.services, self.market).names()[0].premium
    }
}

fn tenth(value: i64) -> i64 {
    Fx::mul_int_clamped(value, Fx::from_permille(100).raw())
}

#[test]
fn what_the_buyer_pays_is_what_the_owner_gets_with_tax_and_commission() {
    for foreign in [false, true] {
        let mut rig = MarketFixture::new(10_000, 1_000, 20);
        rig.charge(50, 50);
        let seller = rig.company(foreign, 40);
        rig.name_last();
        let premium = rig.premium();
        assert!((1..150).contains(&premium), "{premium}");
        accrue_storage(rig.sim.context_mut()).unwrap();
        let before = seller.spendable(rig.sim.world()).unwrap();
        let (units, value) = rig.buy_name();
        assert_eq!((units, value), (40, 40 * PRICE * (1_000 + premium) / 1_000));

        let ctx = rig.sim.context();
        let kinds = [
            TransferKind::Tax,
            TransferKind::MarketCommission,
            TransferKind::StorageFee,
        ];
        let [tax, commission, storage] = kinds.map(|kind| posted(ctx, kind));
        // A tenth of the whole, premium and all; a twentieth of the rest.
        assert_eq!(tax, tenth(value));
        assert_eq!(commission, (value - tax) / 20);
        let net = value - tax - commission - storage;
        let got = seller.spendable(&ctx.world).unwrap() - before;
        if foreign {
            let fee = Fx::from_permille(50).mul_int(2 * net);
            assert_eq!(
                got,
                2 * net - fee,
                "two of the owner's for one, less the fee"
            );
        } else {
            assert_eq!(got, net);
        }

        rig.close_books();
        let noted = rig.sim.world().journal.withheld_tax(0);
        assert_eq!(noted, Some(tax), "the luxury tax once");
        let profit = net - 40 * COST;
        assert_eq!(rig.taxable(seller), profit, "abroad: {foreign}");
    }
}

#[test]
fn an_agent_takes_its_commission_from_the_premium_too() {
    let mut rig = MarketFixture::new(0, 100_000, 0);
    rig.charge(0, 0);
    let consignor = domestic_agency(&mut rig, 100);
    rig.tax(consignor);
    rig.name_last();
    let markets = rig.sim.context_mut().world.get_mut::<MarketStore>();
    markets.price[rig.cell] = 100;
    let premium = rig.premium();
    assert!(premium > 0);
    let (units, value) = rig.buy_name();
    assert_eq!((units, value), (4, 4 * (1_000 + premium) / 10));
    rig.close_books();
    let kinds = [TransferKind::Tax, TransferKind::AgencyCommission];
    let [tax, commission] = kinds.map(|kind| posted(rig.sim.context(), kind));
    assert_eq!((tax, commission), (tenth(value), value / 10));
    assert_eq!(rig.taxable(consignor), value - tax - commission);
    assert_eq!(rig.fees(consignor).iter().sum::<i64>(), tax + commission);
}

/// The reserve of the owner's currency pays for a part only.
#[test]
fn no_more_is_sold_abroad_than_can_be_converted() {
    let mut rig = MarketFixture::new(105, 1_000, 0);
    rig.charge(0, 0);
    rig.company(true, 40);
    rig.name_last();
    let unit = PRICE * (1_000 + rig.premium());
    let (units, value) = rig.buy_name();
    // Two coins of the owner's for one of the place's.
    assert_eq!((units, value), (2, 2 * unit / 1_000));
    assert!(2 * value <= 105 && 2 * (3 * unit / 1_000) > 105);
}

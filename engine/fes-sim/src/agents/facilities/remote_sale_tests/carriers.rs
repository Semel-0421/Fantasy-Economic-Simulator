//! Which outside carrier a facility's goods go with, and for how much (T1, T2).
use super::*;
use crate::agents::dispositions::Dispositions;
use crate::agents::intermediation::carriage::marked_up;
use crate::agents::trade_books::TradeBooks;

const CAUTIOUS: u8 = 0;
const BOLD: u8 = 2;

#[test]
fn quarterly_facility_sale_freight_changes_the_winning_destination() {
    for mode in [1, 2] {
        for (expensive, destination) in [(false, 0), (true, 1)] {
            let mut rig = SaleRig::new(mode, 10_000_000);
            rig.provider(KIND_CARRIER, rig.origin, 10_000_000);
            let ctx = rig.sim.context_mut();
            ctx.world.get_mut::<MarketStore>().price[rig.destinations[1].1] = 180_000;
            let routes = ctx.services.get_mut::<RouteTable>();
            routes.base_fee.fill(0);
            routes.base_fee[rig.destinations[0].2 as usize] = if expensive { 800_000 } else { 0 };
            rig.finance();
            let world = rig.sim.world();
            let contracts = world.get::<ContractTable>();
            let (id, terms) = contracts.intermediation.carriage.iter().next().unwrap();
            assert_eq!(terms.shipper, rig.owner());
            assert_eq!(
                contracts.detailed_carriage[id].destination,
                rig.destinations[destination].0
            );
            assert_eq!(rig.shelf(rig.cell), UNITS - terms.signed_units);
        }
    }
}

/// The rig before its quarterly sale, taken up again for each price.
struct Offers {
    rig: SaleRig,
    opening: Vec<u8>,
}

impl Offers {
    fn new(mode: i32) -> Self {
        let rig = SaleRig::new(mode, 10_000_000);
        let opening = rig.sim.save();
        Self { rig, opening }
    }

    fn firm(&mut self, style: u8) -> i32 {
        self.reopen();
        let (firm, _) = self.rig.provider(KIND_CARRIER, self.rig.origin, 10_000_000);
        self.opening = self.rig.sim.save();
        self.set_style(firm, style);
        firm
    }

    fn reopen(&mut self) {
        let opening = std::mem::take(&mut self.opening);
        self.rig.reload(&opening);
        self.opening = opening;
    }

    fn change(&mut self, change: impl FnOnce(&mut crate::world::WorldState)) {
        self.reopen();
        change(&mut self.rig.sim.context_mut().world);
        self.opening = self.rig.sim.save();
    }

    fn set_style(&mut self, firm: i32, style: u8) {
        self.change(|world| world.get_mut::<Dispositions>().set_style(firm, style));
    }

    fn set_record(&mut self, firm: i32, record: (i32, i32)) {
        self.change(|world| {
            let mut books = TradeBooks::at_start(world.get::<GroupTable>());
            (books.loads[firm as usize], books.faults[firm as usize]) = record;
            *world.get_mut::<TradeBooks>() = books;
        });
    }

    /// The firm that gets the load, and its freight, when the goods bring `price` far away.
    fn signed(&mut self, price: i32) -> Option<(i32, i64)> {
        self.reopen();
        let world = &mut self.rig.sim.context_mut().world;
        world.get_mut::<MarketStore>().price[self.rig.destinations[0].1] = price;
        self.rig.finance();
        let contracts = self.rig.sim.world().get::<ContractTable>();
        let (_, terms) = contracts.intermediation.carriage.iter().next()?;
        let Account::Group(firm) = terms.carrier else {
            panic!("a firm carries");
        };
        Some((firm, terms.freight))
    }

    /// The lowest price at which the load goes at all.
    fn lowest_price(&mut self) -> i32 {
        let (mut poor, mut good) = (0, REMOTE_PRICE);
        while good - poor > 1 {
            let price = (poor + good) / 2;
            match self.signed(price) {
                Some(_) => good = price,
                None => poor = price,
            }
        }
        good
    }

    fn marked_up(&self, least: i64) -> i64 {
        let rules = &self.rig.sim.context().services.database.config.dispositions;
        marked_up(least, Some(CAUTIOUS), rules)
    }
}

#[test]
fn a_dear_carrier_loses_no_sale_to_its_markup() {
    for mode in [1, 2] {
        let mut offers = Offers::new(mode);
        let firm = offers.firm(BOLD);
        let price = offers.lowest_price();
        let (_, least) = offers.signed(price).unwrap();
        let (_, rich) = offers.signed(REMOTE_PRICE).unwrap();
        offers.set_style(firm, CAUTIOUS);
        let (_, agreed) = offers.signed(price).expect("it comes down");
        assert!((least..offers.marked_up(least)).contains(&agreed));
        assert_eq!(offers.signed(price - 1), None);
        let asked = offers.marked_up(rich);
        assert_eq!(offers.signed(REMOTE_PRICE), Some((firm, asked)));
    }
}

#[test]
fn a_clean_dearer_firm_gets_the_sale_of_a_faulty_one() {
    for mode in [1, 2] {
        let mut offers = Offers::new(mode);
        let [bold, cautious] = [BOLD, CAUTIOUS].map(|style| offers.firm(style));
        assert_eq!(offers.signed(REMOTE_PRICE).unwrap().0, bold);
        offers.set_record(bold, (4, 1));
        assert_eq!(offers.signed(REMOTE_PRICE).unwrap().0, cautious);
    }
}

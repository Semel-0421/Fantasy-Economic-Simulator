//! What an agent pays its carrier follows the carrier's character and record (T1, T2).
use super::super::offer::{quote_agency, AgencyLoad};
use super::*;
use crate::agents::dispositions::Dispositions;
use crate::agents::intermediation::carriage::marked_up;
use crate::agents::trade_books::TradeBooks;

const CAUTIOUS: u8 = 0;
const BOLD: u8 = 2;
const DEAR: i32 = 20_000;

/// An agent whose own vehicle is away, and one carrier beside it.
struct Stand {
    rig: Rig,
    load: AgencyLoad,
}

impl Stand {
    fn new(mode: i32) -> Self {
        let mut rig = Rig::new(mode, false, false, false);
        let cells = [rig.cell(rig.lane.origin), rig.destination_cell];
        let load = AgencyLoad {
            consignor: rig.owner,
            source_holder: rig.source_holder,
            origin: rig.lane.origin,
            good: rig.lane.good,
            units: 20,
        };
        let Account::Group(payer) = rig.agent else {
            panic!("a company is the agent");
        };
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<SimClock>().turn = 1;
        world.get_mut::<GroupTable>().cash[payer as usize] = 100_000_000;
        let agents = world.get_mut::<AgentTable>();
        let agent = rig.agent_row as usize;
        agents.mode[agent] = MODE_AUTOMATED;
        (agents.destination[agent], agents.arrival_turn[agent]) = (load.origin, 100);
        let lot = CargoLot::loaded(load.units, None, load.origin);
        world.get_mut::<CargoTable>().add_lot(
            load.source_holder,
            load.good,
            lot.with_delivery_title(load.consignor),
        );
        let homes = world.get_mut::<HouseholdCash>();
        homes.cash.fill(100_000_000);
        for cell in cells {
            homes.pending_units[cell] = 100;
        }
        let markets = world.get_mut::<MarketStore>();
        for cell in cells {
            markets.weekly_demand[cell] = 100;
        }
        markets.price[cells[0]] = 1_000;
        Self { rig, load }
    }

    /// The freight the agent's offer holds when the goods bring `price`.
    fn freight(&mut self, style: u8, price: i32) -> Option<i64> {
        let world = &mut self.rig.sim.context_mut().world;
        world.get_mut::<MarketStore>().price[self.rig.destination_cell] = price;
        let types = world.get_mut::<Dispositions>();
        types.set_style(self.rig.carrier, style);
        let offer = quote_agency(self.rig.sim.context(), self.load, self.rig.agent_row)?;
        assert_eq!(offer.order().carrier, self.rig.carrier);
        Some(offer.order().freight)
    }

    fn marked_up(&self, least: i64) -> i64 {
        let rules = &self.rig.sim.context().services.database.config.dispositions;
        marked_up(least, Some(CAUTIOUS), rules)
    }
}

#[test]
fn a_dear_carrier_loses_no_consignment_to_its_markup() {
    for mode in [1, 2] {
        let mut stand = Stand::new(mode);
        let least = stand.freight(BOLD, DEAR).expect("an offer");
        let asked = stand.marked_up(least);
        assert!(asked > least + 1);
        assert_eq!(stand.freight(CAUTIOUS, DEAR), Some(asked));

        let (mut poor, mut good) = (0, DEAR);
        while good - poor > 1 {
            let price = (poor + good) / 2;
            match stand.freight(BOLD, price) {
                Some(_) => good = price,
                None => poor = price,
            }
        }
        let least = stand.freight(BOLD, good).unwrap();
        let agreed = stand.freight(CAUTIOUS, good).expect("it comes down");
        assert!((least..stand.marked_up(least)).contains(&agreed));
        assert_eq!(stand.freight(CAUTIOUS, poor), None);
    }
}

#[test]
fn an_agent_pays_for_the_faults_it_expects() {
    for mode in [1, 2] {
        let mut stand = Stand::new(mode);
        let clean = stand.freight(BOLD, DEAR).expect("an offer");
        let world = &mut stand.rig.sim.context_mut().world;
        let mut books = TradeBooks::at_start(world.get::<GroupTable>());
        let carrier = stand.rig.carrier as usize;
        (books.loads[carrier], books.faults[carrier]) = (100, 1);
        *world.get_mut::<TradeBooks>() = books;
        let faulty = stand.freight(BOLD, DEAR).expect("an offer");
        let value = i64::from(DEAR) * i64::from(stand.load.units);
        assert!((value / 100 * 9 / 10..=value / 100 * 3 / 2).contains(&(faulty - clean)));
    }
}

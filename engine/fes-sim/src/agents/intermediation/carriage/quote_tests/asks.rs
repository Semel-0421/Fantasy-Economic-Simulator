//! The quotes for a load that is not there yet follow the carrier's character and record too.
use super::*;
use crate::agents::dispositions::Dispositions;
use crate::agents::intermediation::carriage::marked_up;
use crate::agents::trade_books::TradeBooks;
use crate::agents::FacilityTable;

const CAUTIOUS: u8 = 0;
const BOLD: u8 = 2;

impl QuoteFixture {
    fn carrier(&self) -> i32 {
        let agents = self.sim.world().get::<AgentTable>();
        agents.group[self.rows[0] as usize]
    }

    fn set_style(&mut self, style: u8) {
        let carrier = self.carrier();
        let world = &mut self.sim.context_mut().world;
        world.get_mut::<Dispositions>().set_style(carrier, style);
    }

    fn set_record(&mut self, loads: i32, faults: i32) {
        let carrier = self.carrier() as usize;
        let world = &mut self.sim.context_mut().world;
        let mut books = TradeBooks::at_start(world.get::<GroupTable>());
        (books.loads[carrier], books.faults[carrier]) = (loads, faults);
        *world.get_mut::<TradeBooks>() = books;
    }

    /// The load as a facility at its origin plans it before the first week.
    fn opening_load(&mut self) -> CarriageLoad {
        let origin = self.load.origin;
        let facilities = self.sim.context_mut().world.get_mut::<FacilityTable>();
        facilities.node[0] = origin;
        facilities.cash[0] = 1_000_000;
        CarriageLoad {
            shipper: Account::Facility(0),
            source_holder: facility_market_holder(origin),
            ..self.load
        }
    }

    fn weekly(&self, own: bool) -> FreightAsk {
        let load = self.load;
        let prospect = Prospect {
            shipper: load.shipper,
            row: self.rows[0],
            origin: load.origin,
            destination: load.destination,
            good: load.good,
            units: load.units,
            unit_value: load.unit_value,
            own,
        };
        prospective_cost(self.sim.context(), prospect).expect("a price")
    }
}

#[test]
fn an_opening_load_goes_for_what_the_planner_has_left() {
    for mode in [CarriageMode::Detailed, CarriageMode::Aggregate] {
        let mut fixture = QuoteFixture::new(mode);
        let load = fixture.opening_load();
        let freight = |fixture: &QuoteFixture, budget| {
            let ctx = fixture.sim.context();
            let quote = quote_opening_facility_carriage(ctx, load, fixture.rows[0], 0, budget);
            quote.map(|quote| quote.order.freight)
        };
        fixture.set_style(BOLD);
        let least = freight(&fixture, 1_000_000).expect("a price");
        fixture.set_style(CAUTIOUS);
        let rules = &fixture.sim.context().services.database.config.dispositions;
        let asked = marked_up(least, Some(CAUTIOUS), rules);
        assert!(asked > least + 1);
        for (budget, agreed) in [
            (asked, Some(asked)),
            (asked - 1, Some(asked - 1)),
            (least, Some(least)),
            (least - 1, None),
        ] {
            assert_eq!(freight(&fixture, budget), agreed);
        }
        fixture.set_record(4, 1);
        assert_eq!(freight(&fixture, least), None);
        let value = load.unit_value * i64::from(load.units);
        assert!(freight(&fixture, 1_000_000).unwrap() >= asked + value / 4);
    }
}

#[test]
fn a_weekly_load_is_priced_by_character_and_record_unless_the_vehicle_is_ones_own() {
    for mode in [CarriageMode::Detailed, CarriageMode::Aggregate] {
        let mut fixture = QuoteFixture::new(mode);
        fixture.set_style(BOLD);
        let bold = fixture.weekly(false);
        assert_eq!(bold.asked, bold.least);
        let own = fixture.weekly(true);
        fixture.set_style(CAUTIOUS);
        let cautious = fixture.weekly(false);
        let rules = &fixture.sim.context().services.database.config.dispositions;
        assert_eq!(cautious.least, bold.least);
        assert_eq!(cautious.asked, marked_up(bold.least, Some(CAUTIOUS), rules));
        fixture.set_record(4, 1);
        let value = fixture.load.unit_value * i64::from(fixture.load.units);
        assert!(fixture.weekly(false).least >= cautious.least + value / 4);
        assert_eq!(fixture.weekly(true), own);
    }
}

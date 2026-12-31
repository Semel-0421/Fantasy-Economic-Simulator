//! What outside carriers ask for a lot's loads, and what the lot gains by them.
use super::{Choice, Comparison, ExpectedProfit, Method};
use crate::agents::intermediation::carriage::{
    quote_carriage_with_inputs, recorded_fault, CarriageLoad, CarriageQuote,
};
use crate::agents::intermediation::hiring::payroll_employer;

/// The offers for one load that can matter.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::agents::facilities::remote_sale) struct OutsideOffers {
    /// The lowest freight asked.
    cheapest: CarriageQuote,
    /// Of the firms that come down below it, the one with the lowest least.
    lowest: Option<CarriageQuote>,
}

impl OutsideOffers {
    fn of(offers: &[CarriageQuote]) -> Option<Self> {
        let first = |freight: fn(&CarriageQuote) -> i64| {
            let order = |quote: &&CarriageQuote| {
                let order = quote.order();
                (freight(quote), order.carrier, order.row)
            };
            offers.iter().min_by_key(order).cloned()
        };
        let cheapest = first(|quote| quote.order().freight)?;
        let asked = cheapest.order().freight;
        Some(Self {
            cheapest,
            lowest: first(CarriageQuote::least).filter(|quote| quote.least() < asked),
        })
    }
}

impl Comparison<'_> {
    pub(super) fn outside(&self, load: CarriageLoad) -> Option<CarriageQuote> {
        self.outside_offers(load).map(|offers| offers.cheapest)
    }

    fn outside_offers(&self, load: CarriageLoad) -> Option<OutsideOffers> {
        let world = &self.ctx.world;
        let offers = || {
            let service = self.rows.service.iter();
            let quotes = service.filter_map(|&(row, _)| {
                let fault = recorded_fault(world, payroll_employer(world, row)?, load);
                quote_carriage_with_inputs(self.ctx, load, row, fault, self.inputs)
            });
            OutsideOffers::of(&quotes.collect::<Vec<_>>())
        };
        self.quotes()
            .outside((load.destination, load.units), offers)
    }

    /// Every distinct load size the outside carriers have room for, in ascending order.
    pub(super) fn outside_sales(&self, best: &mut Option<Choice>) {
        let mut previous = None;
        for &(destination, room) in &*self.service_rooms() {
            let units = room.min(self.lot.fill.units);
            if previous.replace((destination, units)) == Some((destination, units)) {
                continue;
            }
            self.outside_sale(best, destination, units);
        }
        #[cfg(feature = "testing")]
        self.assert_outside_gains_nothing_elsewhere();
    }

    fn outside_sale(&self, best: &mut Option<Choice>, destination: i32, units: i32) {
        let Some(receipt) = self.outside_return(destination, units) else {
            return;
        };
        if self.gains(units, receipt) {
            let quote = || {
                let load = self.load(destination, units);
                let quote = load.and_then(|load| self.outside(load));
                Method::Outside(quote.expect("a priced quote"))
            };
            self.consider(best, quote, units, receipt);
        } else if let Some((quote, receipt)) = self.outside_come_down(destination, units) {
            self.consider(best, || Method::Outside(quote), units, receipt);
        }
    }

    fn gains(&self, units: i32, receipt: ExpectedProfit) -> bool {
        receipt.net_of(self.local(units)) > ExpectedProfit::ZERO
    }

    /// No outside load toward a destination that is no outlet gains the lot anything.
    #[cfg(feature = "testing")]
    fn assert_outside_gains_nothing_elsewhere(&self) {
        use crate::agents::intermediation::carriage::facility_carriage_room;
        let units = self.lot.fill.units;
        for load in self.left_out().filter_map(|to| self.load(to, units)) {
            let destination = load.destination;
            let rooms = self.rows.service.iter().map(|&(row, _)| {
                facility_carriage_room(self.ctx, load, row, self.inputs).min(load.units)
            });
            for units in rooms.filter(|&units| units > 0) {
                let receipt = self.outside_return(destination, units);
                let gains = receipt.is_some_and(|receipt| self.gains(units, receipt))
                    || self.outside_come_down(destination, units).is_some();
                assert!(!gains, "{units} to {destination}");
            }
        }
    }

    fn outside_return(&self, destination: i32, units: i32) -> Option<ExpectedProfit> {
        self.quotes().outside_return((destination, units), || {
            self.outside_receipt(&self.outside(self.load(destination, units)?)?)
        })
    }

    fn outside_receipt(&self, quote: &CarriageQuote) -> Option<ExpectedProfit> {
        let delivery = quote.facility_delivery(self.ctx, self.inputs)?;
        Some(self.retail(quote.order().units, delivery))
    }

    /// T1: the lot gains nothing at the cheapest freight asked, so the firm that takes the lowest
    /// comes down to the highest at which the lot still gains.
    fn outside_come_down(
        &self,
        destination: i32,
        units: i32,
    ) -> Option<(CarriageQuote, ExpectedProfit)> {
        let lowest = || self.outside_offers(self.load(destination, units)?)?.lowest;
        let at = |freight| {
            let mut quote = lowest()?;
            let takes = quote.come_down_to(freight);
            let receipt = takes.then(|| self.outside_receipt(&quote)).flatten()?;
            Some((quote, receipt))
        };
        let least = self.quotes().least_return((destination, units), || {
            at(lowest()?.least()).map(|(_, receipt)| receipt)
        });
        if !self.gains(units, least?) {
            return None;
        }
        let gains = |freight| at(freight).is_some_and(|(_, receipt)| self.gains(units, receipt));
        at(lowest()?.ask().agreed(gains)?)
    }
}

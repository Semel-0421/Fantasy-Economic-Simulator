//! What a carrier asks for a load: the least that pays it, its founder's markup and the price of
//! its record (dispositions design 7.10, T1 and T2).
use super::{CarriageFaultForecast, CarriageLoad};
use crate::agents::dispositions::Dispositions;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::expected_profit::FreightForecast;
use crate::agents::intermediation::tax::TaxAmount;
use crate::agents::trade_books::TradeBooks;
use crate::agents::GroupTable;
use crate::world::WorldState;
use crate::SimContext;
use fes_core::Fx;
use fes_data::config::DispositionRules;

/// T1: what a founder of this character asks where `least` is the least that pays, rounded up.
pub fn marked_up(least: i64, style: Option<u8>, rules: &DispositionRules) -> i64 {
    let permille = style.and_then(|style| rules.markup_permille.get(usize::from(style)));
    let factor = 1_000 + i128::from(permille.copied().unwrap_or(0));
    let asked = (i128::from(least) * factor + 999) / 1_000;
    i64::try_from(asked).unwrap_or(i64::MAX)
}

/// T2: what the carrier's record lets a customer expect to lose of `cargo_value`.
pub fn fault_forecast(books: &TradeBooks, carrier: i32, cargo_value: i64) -> CarriageFaultForecast {
    let (loads, faults) = books.carriage_record(carrier);
    let lost = i128::from(cargo_value) * i128::from(faults) * i128::from(Fx::ONE_RAW);
    CarriageFaultForecast {
        damages: TaxAmount::from_raw(lost / i128::from(loads.max(1))),
        weeks_late: 0,
    }
}

/// `fault_forecast` of a firm for a load, in the shipper's coins.
pub(crate) fn recorded_fault(
    world: &WorldState,
    carrier: i32,
    load: CarriageLoad,
) -> CarriageFaultForecast {
    let value = load.unit_value.saturating_mul(i64::from(load.units));
    let books = world.try_get::<TradeBooks>();
    books.map_or_else(Default::default, |books| {
        fault_forecast(books, carrier, value)
    })
}

/// Other kinds have styles of their own, which say nothing about freight.
fn carrier_style(world: &WorldState, carrier: i32) -> Option<u8> {
    let kind = world.get::<GroupTable>().kind.get(carrier as usize);
    let carries = matches!(kind, Some(&(KIND_CARRIER | KIND_TRADING_COMPANY)));
    let types = world.try_get::<Dispositions>()?;
    types.style(carrier).filter(|_| carries)
}

/// The price a carrier names, and the least it comes down to before it loses the load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FreightAsk {
    pub least: i64,
    pub asked: i64,
}

impl FreightAsk {
    /// None: the shipper's `purse` does not hold what pays the carrier.
    pub fn of(
        ctx: &SimContext,
        carrier: i32,
        forecast: &FreightForecast,
        purse: i64,
    ) -> Option<Self> {
        let least = forecast.minimum_freight(purse)?;
        let rules = &ctx.services.database.config.dispositions;
        let asked = marked_up(least, carrier_style(&ctx.world, carrier), rules);
        Some(Self {
            least,
            asked: asked.min(purse),
        })
    }

    /// Carriage by one's own vehicle: nobody to bargain with.
    pub fn at_cost(cost: i64) -> Self {
        Self {
            least: cost,
            asked: cost,
        }
    }

    pub fn map(self, coins: impl Fn(i64) -> i64) -> Self {
        Self {
            least: coins(self.least),
            asked: coins(self.asked),
        }
    }

    /// Two firms for one load: the lower price, and the lower of what they come down to.
    pub fn beside(self, other: Self) -> Self {
        Self {
            least: self.least.min(other.least),
            asked: self.asked.min(other.asked),
        }
    }

    /// The freight for a customer who has `most` for it.
    pub fn within(self, most: i64) -> Option<i64> {
        (self.least <= most).then(|| self.asked.min(most))
    }

    /// The price asked, or the highest under it that still gains the customer something.
    pub fn agreed(self, gains: impl Fn(i64) -> bool) -> Option<i64> {
        if gains(self.asked) {
            return Some(self.asked);
        }
        self.come_down(gains)
    }

    /// `agreed` where the price asked is known to gain nothing.
    pub fn come_down(self, gains: impl Fn(i64) -> bool) -> Option<i64> {
        if self.least >= self.asked || !gains(self.least) {
            return None;
        }
        let (mut taken, mut refused) = (self.least, self.asked);
        while refused - taken > 1 {
            let middle = taken + (refused - taken) / 2;
            if gains(middle) {
                taken = middle;
            } else {
                refused = middle;
            }
        }
        Some(taken)
    }
}

#[cfg(test)]
mod tests {
    use super::FreightAsk;

    const ASK: FreightAsk = FreightAsk {
        least: 100,
        asked: 110,
    };

    #[test]
    fn a_firm_comes_down_to_the_most_that_still_gains() {
        for (most, agreed) in [
            (200, Some(110)),
            (110, Some(110)),
            (109, Some(109)),
            (103, Some(103)),
            (100, Some(100)),
            (99, None),
        ] {
            assert_eq!(ASK.agreed(|freight| freight <= most), agreed, "{most}");
            assert_eq!(ASK.within(most), agreed, "{most}");
        }
        let own = FreightAsk::at_cost(100);
        assert_eq!(own.agreed(|freight| freight < 100), None);
        assert_eq!(own.come_down(|_| panic!("nothing to come down to")), None);
    }

    #[test]
    fn of_two_firms_the_one_with_the_lower_least_comes_down() {
        let steady = FreightAsk::at_cost(105);
        let both = ASK.beside(steady);
        assert_eq!(both, steady.beside(ASK));
        for (most, agreed) in [(120, Some(105)), (103, Some(103)), (99, None)] {
            assert_eq!(both.agreed(|freight| freight <= most), agreed, "{most}");
        }
    }
}

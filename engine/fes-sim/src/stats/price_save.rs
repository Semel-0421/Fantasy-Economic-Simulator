use super::*;
use crate::stats::prices::{PriceCellTotals, PriceEvidence, PricePeriod};
use crate::stats::production_accounts::{ProductionEvidence, ProductionPeriod, ProductionTotals};

impl Wire for (i32, i32, i32, u8) {
    const MIN_BYTES: usize = 3 * i32::MIN_BYTES + u8::MIN_BYTES;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.0.write(w)?;
        self.1.write(w)?;
        self.2.write(w)?;
        self.3.write(w)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok((i32::read(r)?, i32::read(r)?, i32::read(r)?, u8::read(r)?))
    }
}
impl Wire for (i32, i32) {
    const MIN_BYTES: usize = 2 * i32::MIN_BYTES;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.0.write(w)?;
        self.1.write(w)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok((i32::read(r)?, i32::read(r)?))
    }
}
wire_struct!(ProductionTotals {
    quantity: i64,
    unpriced_quantity: i64,
    local_value: i128,
    reference_q16: i128
});
wire_struct!(ProductionPeriod {year:i32, quarter:u8, weeks:u32, totals:BTreeMap<(i32,i32,i32,u8),ProductionTotals>});
use crate::stats::regional::{RegionalEvidence, RegionalPeriod, RegionalTotals};

wire_struct!(RegionalTotals {
    held_sum_q16: i128,
    held_close_q16: i128,
    issued_sum_q16: i128,
    issued_close_q16: i128,
    population_sum: i128,
    employed_sum_q16: i128,
    outside_sum_q16: i128,
    outside_close_q16: i128,
    demand_sum_q16: i128,
    demand_close_q16: i128,
    bank_own_sum_q16: i128,
    bank_own_close_q16: i128,
    overdrawn_sum_q16: i128,
    overdrawn_close_q16: i128,
    term_sum_q16: i128,
    term_close_q16: i128,
    fund_sum_q16: i128,
    fund_close_q16: i128,
});
wire_struct!(RegionalPeriod {year:i32, quarter:u8, weeks:u32, by_scope:BTreeMap<Scope,RegionalTotals>});

macro_rules! period_history {
    ($evidence:ty, $period:ty) => {
        impl Wire for $evidence {
            const MIN_BYTES: usize = <$period>::MIN_BYTES + 2 * usize::MIN_BYTES;
            fn write(&self, w: &mut Writer) -> io::Result<()> {
                self.current.write(w)?;
                for periods in [&self.quarters, &self.yearly] {
                    periods.len().write(w)?;
                    for p in periods {
                        p.write(w)?;
                    }
                }
                Ok(())
            }
            fn read(r: &mut Reader) -> Result<Self, SimError> {
                Ok(Self {
                    current: <$period>::read(r)?,
                    quarters: read_periods(r, crate::stats::aggregate::QUARTER_HISTORY)?,
                    yearly: read_periods(r, crate::stats::aggregate::YEAR_HISTORY)?,
                })
            }
        }
    };
}
use crate::stats::bond_evidence::{BondEvidence, BondPeriod, Position, Value};
wire_struct!(Value {
    local: i128,
    reference: i128
});
wire_struct!(Position {
    opening: Value,
    issued: Value,
    redeemed: Value,
    written_off: Value,
    interest: Value,
    closing: Value,
    translation: i128
});
wire_struct!(BondPeriod { year:i32, quarter:u8, nodes:BTreeMap<(i32,i32),Position> });
period_history!(BondEvidence, BondPeriod);
period_history!(RegionalEvidence, RegionalPeriod);
period_history!(ProductionEvidence, ProductionPeriod);

wire_struct!(PriceCellTotals {
    quote_sum: i64,
    reference_quote_sum_q16: i128,
    available_quote_sum: i64,
    available_reference_quote_sum_q16: i128,
    quoted_weeks: u32,
    available_weeks: u32,
    settled_demand: i64,
    opening_pending: i32,
    closing_pending: i32,
});
wire_struct!(PricePeriod {
    year: i32, quarter: u8, weeks: u32, cells: Vec<PriceCellTotals>,
    deliveries: BTreeMap<(i32, i32, i32), i64>,
});

fn read_periods<T: Wire>(r: &mut Reader, limit: usize) -> Result<VecDeque<T>, SimError> {
    let count = read_count(r, T::MIN_BYTES)?;
    if count > limit {
        return Err(invalid("observed periods exceed retention"));
    }
    (0..count).map(|_| T::read(r)).collect()
}

use crate::stats::losses::{
    CarryingLossCause, CarryingLossEvidence, CarryingLossKey, CarryingLossQuarter, CarryingLosses,
    LossEvidence, LossPeriod, LossTotals,
};
wire_struct!(LossTotals {
    quantity: i64,
    value: i64,
    reference_value: i64
});
wire_struct!(LossPeriod { year: i32, quarter: u8, weeks: u32, totals: BTreeMap<(i32,i32,u8), LossTotals> });
wire_struct!(CarryingLossEvidence { current_weeks: u32, current: CarryingLosses, quarters: BTreeMap<i32, CarryingLossQuarter> });
wire_struct!(CarryingLossQuarter {
    weeks: u32,
    losses: CarryingLosses
});
wire_struct!(CarryingLossKey {
    node: i32, good: i32, owner: Account, group: Option<i32>, currency: i32, cause: CarryingLossCause,
});

impl Wire for CarryingLossCause {
    const MIN_BYTES: usize = u8::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        match self {
            Self::MarketSpoilage => 0u8,
            Self::RoadTheft => 1u8,
            Self::SeaWreck => 2u8,
            Self::WarehouseClaimExpiry => 3u8,
        }
        .write(w)
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        match u8::read(r)? {
            0 => Ok(Self::MarketSpoilage),
            1 => Ok(Self::RoadTheft),
            2 => Ok(Self::SeaWreck),
            3 => Ok(Self::WarehouseClaimExpiry),
            _ => Err(invalid("invalid carrying loss cause")),
        }
    }
}

impl Wire for LossEvidence {
    const MIN_BYTES: usize = u32::MIN_BYTES + 4 * usize::MIN_BYTES;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.current_weeks.write(w)?;
        self.current.write(w)?;
        self.unknown_consigned.write(w)?;
        for periods in [&self.quarters, &self.yearly] {
            periods.len().write(w)?;
            for period in periods {
                period.write(w)?;
            }
        }
        Ok(())
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(Self {
            current_weeks: u32::read(r)?,
            current: BTreeMap::read(r)?,
            unknown_consigned: BTreeMap::read(r)?,
            quarters: read_periods(r, crate::stats::aggregate::QUARTER_HISTORY)?,
            yearly: read_periods(r, crate::stats::aggregate::YEAR_HISTORY)?,
            carrying: CarryingLossEvidence::default(),
        })
    }
}

impl Wire for PriceEvidence {
    const MIN_BYTES: usize = PricePeriod::MIN_BYTES + 2 * usize::MIN_BYTES + 2;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.current.write(w)?;
        for periods in [&self.quarters, &self.yearly] {
            periods.len().write(w)?;
            for period in periods {
                period.write(w)?;
            }
        }
        self.first_quarter.write(w)?;
        self.second_year.write(w)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(Self {
            current: PricePeriod::read(r)?,
            quarters: read_periods(r, crate::stats::aggregate::QUARTER_HISTORY)?,
            yearly: read_periods(r, crate::stats::aggregate::YEAR_HISTORY)?,
            first_quarter: Option::read(r)?,
            second_year: Option::read(r)?,
        })
    }
}

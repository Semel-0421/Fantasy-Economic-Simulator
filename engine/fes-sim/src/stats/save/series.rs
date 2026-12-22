//! The wire of the statistics series (section version 25).
use super::{invalid, io, read_count, BTreeMap, Reader, SimError, VecDeque, Wire, Writer};
use crate::stats::aggregate::{QUARTER_HISTORY, YEAR_HISTORY};
use crate::stats::series::idle::{IdleLog, IdleTotals};
use crate::stats::series::shares::{Ring, ShareHistory, RING};
use crate::stats::series::{PeriodRows, PeriodSeries, StatsSeries};

impl<K: Wire + Ord + Copy, V: Wire + Copy + Default> Wire for PeriodRows<K, V> {
    const MIN_BYTES: usize = i32::MIN_BYTES + u8::MIN_BYTES + u32::MIN_BYTES + usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.year.write(w)?;
        self.quarter.write(w)?;
        self.weeks.write(w)?;
        self.rows.write(w)
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(Self {
            year: i32::read(r)?,
            quarter: u8::read(r)?,
            weeks: u32::read(r)?,
            rows: BTreeMap::read(r)?,
        })
    }
}

fn read_ring<T: Wire>(r: &mut Reader, limit: usize) -> Result<VecDeque<T>, SimError> {
    let count = read_count(r, T::MIN_BYTES)?;
    if count > limit {
        return Err(invalid("series periods exceed retention"));
    }
    (0..count).map(|_| T::read(r)).collect()
}

impl<K: Wire + Ord + Copy, V: Wire + Copy + Default> Wire for PeriodSeries<K, V> {
    const MIN_BYTES: usize = PeriodRows::<K, V>::MIN_BYTES + 2 * usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.current.write(w)?;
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
            current: PeriodRows::read(r)?,
            quarters: read_ring(r, QUARTER_HISTORY)?,
            yearly: read_ring(r, YEAR_HISTORY)?,
        })
    }
}

impl Wire for VecDeque<i64> {
    const MIN_BYTES: usize = usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.len().write(w)?;
        self.iter().try_for_each(|value| value.write(w))
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        read_ring(r, RING)
    }
}

wire_struct!(Ring { first_quarter: i32, values: VecDeque<i64> });
wire_struct!(ShareHistory {
    price: BTreeMap<i32, Ring>,
    shares: BTreeMap<i32, i64>,
    index: Vec<Ring>,
});
wire_struct!(IdleTotals {
    capacity_weeks: i64,
    run_weeks: i64,
    idle_weeks: [i64; 5],
    capacity_units: i64,
    made_units: i64,
});
wire_struct!(StatsSeries {
    idle: IdleLog,
    shares: ShareHistory
});

//! The wire of the statistics series. See STATS_VERSION in the parent module.
use super::{
    invalid, io, read_count, BTreeMap, Fx, Reader, Scope, SimError, VecDeque, Wire, Writer,
};
use crate::stats::aggregate::{QUARTER_HISTORY, YEAR_HISTORY};
use crate::stats::macro_accounts::gdp::{Income, Memo, Production};
use crate::stats::macro_accounts::money::{Money, QuantityCheck, RealRates};
use crate::stats::macro_accounts::real::{Real, ReferencePrices};
use crate::stats::macro_accounts::record::{BoundaryFlows, BoundaryTotals, PublicWageMarks};
use crate::stats::macro_accounts::{MacroFigures, MacroPeriod, MacroStore};
use crate::stats::series::demand_moments::{DemandBook, DemandMoments};
use crate::stats::series::idle::{IdleLog, IdleTotals};
use crate::stats::series::okun::{OkunBook, OkunMoments};
use crate::stats::series::price_moments::PriceMoments;
use crate::stats::series::rates::RateHistory;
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

pub(in crate::stats) fn write_ring<T: Wire>(w: &mut Writer, ring: &VecDeque<T>) -> io::Result<()> {
    ring.len().write(w)?;
    ring.iter().try_for_each(|value| value.write(w))
}

pub(in crate::stats) fn read_ring<T: Wire>(
    r: &mut Reader,
    limit: usize,
) -> Result<VecDeque<T>, SimError> {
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
        write_ring(w, &self.quarters)?;
        write_ring(w, &self.yearly)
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
        write_ring(w, self)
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
wire_struct!(PriceMoments { mean: Vec<i64>, var: Vec<i64>, weeks: Vec<u8> });
wire_struct!(DemandMoments {
    mean_ln_q: i64,
    mean_ln_p: i64,
    cov: i64,
    var_ln_p: i64,
    quarters: u8,
    mean_units: i64,
    var_units: i64,
    weeks: u8,
});
wire_struct!(RateHistory { rate: BTreeMap<i32, Ring>, spread: BTreeMap<i32, Ring> });
wire_struct!(BoundaryTotals {
    local: i128,
    reference_q16: i128
});
wire_struct!(PublicWageMarks { ranges: Vec<(u8, u32, u32)> });
wire_struct!(ReferencePrices {
    year: i32,
    good_q16: BTreeMap<i32, i64>,
    rate: Vec<i64>,
    link: BTreeMap<Scope, (i64, i64)>,
});

wire_struct!(Production {
    market_output: i128,
    own_account: i128,
    government: i128,
    construction: i128,
    intermediate: i128,
});
wire_struct!(Income {
    wages: i128,
    public_wages: i128,
    construction_pay: i128,
    own_account: i128,
    dividends: i128,
    retained_and_margin: i128,
});
wire_struct!(Memo {
    product_subsidy: i128,
    aid_subsidy: i128,
    subsidy_paid: i128,
    shipper_toll: i128,
    road_toll: i128,
    company_tax: i128,
    tax_households: i128,
    tax_merchants: i128,
    tax_other: i128,
    service_wages: i128,
    company_dividends: i128,
    passed_on_dividends: i128,
    transport_bought_in: i128,
    wages_from_excess: i128,
    wages_to_towns: i128,
    wages_from_bonds: i128,
    wages_for_roads: i128,
    unpriced_output_units: i64,
    unpriced_input_units: i64,
});
wire_struct!(Real {
    gdp: i128,
    goods_deflator: Fx,
    deflator: Fx
});
wire_struct!(QuantityCheck {
    dln_m: i64,
    dln_v: i64,
    dln_y: i64,
    dln_p_deflator: i64,
    residual_deflator: i64,
    dln_p_cpi: Option<i64>,
    residual_cpi: Option<i64>,
});
wire_struct!(Money {
    m0_mean_q16: Option<i128>,
    m1_mean_q16: i128,
    m2_mean_q16: i128,
    velocity: Option<Fx>,
    cambridge_k: Option<Fx>,
    real_balances_q16: Option<i128>,
    check: Option<QuantityCheck>,
});
wire_struct!(RealRates {
    inflation: Fx,
    loan_nominal: Fx,
    loan_real: Fx,
    bond_nominal: Option<Fx>,
    bond_real: Option<Fx>,
});
wire_struct!(MacroFigures {
    production: Production,
    income: Income,
    memo: Memo,
    real: Option<Real>,
    money: Money,
    rates: Option<RealRates>,
});
wire_struct!(MacroPeriod {
    year: i32,
    quarter: u8,
    by_scope: BTreeMap<Scope, MacroFigures>,
});
wire_struct!(OkunMoments {
    mean_du: i64,
    mean_gap: i64,
    cov: i64,
    var_gap: i64,
    last_unemployment: i64,
    trend_ln_y: i64,
    years: u8,
});
wire_struct!(StatsSeries {
    boundary: BoundaryFlows,
    public_wages: PublicWageMarks,
    references: Vec<ReferencePrices>,
    figures: MacroStore,
    okun: OkunBook,
    rates: RateHistory,
    prices: PriceMoments,
    demand: DemandBook,
    idle: IdleLog,
    shares: ShareHistory
});

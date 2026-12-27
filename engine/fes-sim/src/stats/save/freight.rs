use super::*;
use crate::stats::freight::{FreightEvidence, FreightQuarter};

wire_struct!(FreightQuarter {
    observed_weeks: u32,
    delivered: BTreeMap<(i32, i32, i32), i64>,
});

wire_struct!(FreightEvidence {
    quarters: BTreeMap<i32, FreightQuarter>,
});

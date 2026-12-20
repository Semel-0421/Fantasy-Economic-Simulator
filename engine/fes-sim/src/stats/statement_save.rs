use super::*;
use crate::stats::facility_basis::FacilityBasis;

impl Wire for (i32, i64) {
    const MIN_BYTES: usize = i32::MIN_BYTES + i64::MIN_BYTES;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.0.write(w)?;
        self.1.write(w)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok((i32::read(r)?, i64::read(r)?))
    }
}
wire_struct!(FacilityBasis {vintages:BTreeMap<usize,Vec<(i32,i64)>>});

pub(super) fn valid_basis(basis: &FacilityBasis, world: &WorldState) -> bool {
    let facilities = world
        .try_get::<FacilityTable>()
        .map_or(0, FacilityTable::count);
    let turn = world
        .try_get::<crate::SimClock>()
        .map_or(0, |clock| clock.turn);
    basis.vintages.iter().all(|(&facility, layers)| {
        facility < facilities
            && !layers.is_empty()
            && layers
                .iter()
                .all(|&(built, cost)| (0..=turn).contains(&built) && cost >= 0)
            && layers.windows(2).all(|pair| pair[0].0 <= pair[1].0)
    })
}

use crate::stats::disclosure::{Balance, CashFlow, RedFlags, Statement};
use crate::stats::statement_history::{Filing, GroupHistory, GroupStatements};

impl Wire for bool {
    const MIN_BYTES: usize = 1;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        u8::from(*self).write(w)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        match u8::read(r)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid("invalid statement flag")),
        }
    }
}
impl<T: Wire> Wire for Option<T> {
    const MIN_BYTES: usize = 1;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.is_some().write(w)?;
        if let Some(value) = self {
            value.write(w)?;
        }
        Ok(())
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        if bool::read(r)? {
            Ok(Some(T::read(r)?))
        } else {
            Ok(None)
        }
    }
}
wire_struct!(Balance { cash:i64, inputs:Option<i64>, receivables:i64, ventures:Option<i64>, facilities:Option<i64>, bonds:i64, loans:i64, claims_due:i64, equity:Option<i64>, contract_advances:i64, advances_received:i64, bond_holdings:i64, outside_equity:Option<i64> });
wire_struct!(CashFlow {
    operating: i64,
    investing: i64,
    financing: i64,
    unclassified: i64
});
wire_struct!(RedFlags { receivables_outrun_revenue:Option<bool>, input_turnover_falling:Option<bool>, quarter_end_spike:Option<bool> });
wire_struct!(Statement {
    year: i32,
    quarter: u8,
    balance: Balance,
    income: NodeFlows,
    cash_flow: CashFlow,
    flags: RedFlags
});
wire_struct!(Filing {
    statement: Statement,
    public: bool
});
wire_struct!(GroupHistory {opening:Option<Statement>, opening_public:bool, default_pending:bool, last_default:Option<Statement>, quarters:Vec<Filing>, years:Vec<Filing>});
use crate::stats::fraud::{FraudGroup, FraudState};
wire_struct!(FraudGroup {
    reserve_order: i64,
    financing_order: i64,
    reserve_gap: i64,
    annual_financing: i64,
    financing_exposure: i64,
    year: i32
});
wire_struct!(FraudState { rows:BTreeMap<usize,FraudGroup> });

pub(super) fn read_fraud(
    r: &mut Reader,
    version: i32,
    world: &WorldState,
    statements: &mut GroupStatements,
) -> Result<FraudState, SimError> {
    if version < 4 {
        return Ok(FraudState::default());
    }
    let fraud = FraudState::read(r)?;
    statements.reported = BTreeMap::read(r)?;
    if !valid_fraud(&fraud, statements, world) {
        return Err(invalid("invalid disclosure fraud state"));
    }
    Ok(fraud)
}

fn valid_fraud(fraud: &FraudState, filings: &GroupStatements, world: &WorldState) -> bool {
    let Some(groups) = world.try_get::<GroupTable>() else {
        return false;
    };
    fraud.rows.iter().all(|(&g, row)| {
        groups.is_player.get(g).is_some_and(|&p| p != 0)
            && row.reserve_order >= 0
            && row.financing_order >= 0
            && row.reserve_gap >= 0
            && row.annual_financing >= 0
            && row.financing_exposure >= row.annual_financing
            && row.year >= 0
    }) && filings
        .reported
        .iter()
        .all(|(&(g, year, quarter), reported)| {
            groups.is_player.get(g).is_some_and(|&p| p != 0)
                && (reported.year, reported.quarter) == (year, quarter)
                && filings.rows.get(g).is_some_and(|row| {
                    let retained = if quarter == 0 {
                        &row.years
                    } else {
                        &row.quarters
                    };
                    retained.iter().any(|f| {
                        f.public && (f.statement.year, f.statement.quarter) == (year, quarter)
                    })
                })
        })
}

#[cfg(test)]
#[test]
fn rejects_facility_vintages_that_could_not_have_occurred() {
    let mut sim = crate::stats::journal_tests::fixture();
    let world = &mut sim.context_mut().world;
    world.get_mut::<crate::SimClock>().turn = 2;
    let mut basis = FacilityBasis::default();
    for bad in [
        vec![],
        vec![(0, -1)],
        vec![(-1, 1)],
        vec![(3, 1)],
        vec![(2, 1), (1, 1)],
    ] {
        basis.vintages.insert(0, bad);
        assert!(!valid_basis(&basis, world));
    }
    basis.vintages.insert(0, vec![(0, 0), (1, 9)]);
    assert!(valid_basis(&basis, world));
    basis
        .vintages
        .insert(world.get::<FacilityTable>().count(), vec![(0, 1)]);
    assert!(!valid_basis(&basis, world));
}

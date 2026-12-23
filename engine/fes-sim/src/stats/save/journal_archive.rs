use super::{
    invalid, read_count, validate_external_inventory_costs, validate_player_sale_costs,
    validate_quoted_purchases, Reader, Wire, Writer,
};
use crate::agents::{AgentTable, FacilityTable};
use crate::economy::CurrencyState;
use crate::stats::aggregate::IntragroupReconciliation;
use crate::stats::Journal;
use crate::{SimContext, SimError};
use fes_core::Fx;
use std::collections::BTreeMap;
use std::io;

/// Closed periods stay encoded until an audit requests a specific closing turn.
#[derive(Default)]
pub struct JournalArchive {
    periods: BTreeMap<i32, Vec<u8>>,
    pub(super) reconciliation: BTreeMap<i32, BTreeMap<usize, IntragroupReconciliation>>,
}

pub struct JournalPeriod {
    pub journal: Journal,
    /// Fallbacks for postings after the last recorded rate or ownership change.
    pub closing_rates: Vec<Fx>,
    pub facility_groups: Vec<i32>,
    pub merchant_groups: Vec<i32>,
    /// Closing positions keyed by group and settlement currency.
    pub closing_inventory: Vec<(i32, i32, crate::stats::inventory::MarketInventory)>,
}

impl JournalArchive {
    pub(crate) fn close(
        ctx: &mut SimContext,
        reconciliation: BTreeMap<usize, IntragroupReconciliation>,
    ) {
        let turn = ctx.turn();
        let world = &mut ctx.world;
        let mut out = Writer::new(Vec::new());
        world.journal.write(&mut out).expect("writing to Vec");
        world
            .get::<CurrencyState>()
            .exchange_rate
            .write(&mut out)
            .expect("writing to Vec");
        let facilities = world
            .try_get::<FacilityTable>()
            .map_or(&[][..], |table| table.group.as_slice());
        let merchants = world
            .try_get::<AgentTable>()
            .map_or(&[][..], |table| table.group.as_slice());
        for groups in [facilities, merchants] {
            groups.len().write(&mut out).expect("writing to Vec");
            for group in groups {
                group.write(&mut out).expect("writing to Vec");
            }
        }
        world
            .journal
            .external_inventory_costs
            .write(&mut out)
            .expect("writing to Vec");
        let inventory: Vec<_> = crate::stats::inventory::group_inventory(
            world,
            ctx.services.get::<crate::world::NodeTable>(),
        )
        .into_iter()
        .map(|((group, currency), totals)| (group, currency, totals))
        .collect();
        inventory.write(&mut out).expect("writing to Vec");
        world
            .journal
            .quoted_purchases
            .write(&mut out)
            .expect("writing to Vec");
        world
            .journal
            .withheld_resale_fees
            .write(&mut out)
            .expect("writing to Vec");
        world
            .journal
            .player_sale_costs
            .write(&mut out)
            .expect("writing to Vec");
        crate::stats::inventory::close_notes(
            &mut world.inventory_notes,
            turn,
            &inventory,
            &world.journal,
        );
        world.journal_archive.periods.insert(turn, out.into_inner());
        if reconciliation.is_empty() {
            world.journal_archive.reconciliation.remove(&turn);
        } else {
            world
                .journal_archive
                .reconciliation
                .insert(turn, reconciliation);
        }
        world.journal.clear();
    }

    pub fn closing_turns(&self) -> impl Iterator<Item = i32> + '_ {
        self.periods.keys().copied()
    }

    pub(crate) fn reconciliation(
        &self,
        turn: i32,
        group: usize,
    ) -> Option<IntragroupReconciliation> {
        self.reconciliation.get(&turn)?.get(&group).copied()
    }

    pub(super) fn valid_reconciliation(&self, groups: usize) -> bool {
        self.reconciliation.iter().all(|(turn, rows)| {
            self.periods.contains_key(turn)
                && !rows.is_empty()
                && rows.iter().all(|(&group, row)| {
                    group < groups && (row.unmatched > 0 || row.missing_basis > 0)
                })
        })
    }

    /// Decode this period only. No raw rows are decoded during ordinary save loading.
    pub fn read_period(&self, closing_turn: i32) -> Result<Option<JournalPeriod>, SimError> {
        let Some(bytes) = self.periods.get(&closing_turn) else {
            return Ok(None);
        };
        let mut r = Reader::new(bytes);
        let mut period = JournalPeriod {
            journal: Journal::read(&mut r)?,
            closing_rates: Vec::read(&mut r)?,
            facility_groups: Vec::read(&mut r)?,
            merchant_groups: Vec::read(&mut r)?,
            closing_inventory: Vec::new(),
        };
        if r.remaining() != 0 {
            period.journal.external_inventory_costs = Vec::read(&mut r)?;
            validate_external_inventory_costs(&period.journal)?;
            period.closing_inventory = Vec::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.quoted_purchases = Vec::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.withheld_resale_fees = BTreeMap::read(&mut r)?;
        }
        if r.remaining() != 0 {
            period.journal.player_sale_costs = BTreeMap::read(&mut r)?;
        }
        validate_player_sale_costs(&period.journal, period.closing_rates.len())?;
        validate_quoted_purchases(&period.journal)?;
        if r.remaining() != 0 {
            return Err(invalid("trailing archived journal bytes"));
        }
        Ok(Some(period))
    }
}

impl Wire for JournalArchive {
    const MIN_BYTES: usize = usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.periods.len().write(w)?;
        for (turn, bytes) in &self.periods {
            turn.write(w)?;
            bytes.len().write(w)?;
            w.write_bytes(bytes)?;
        }
        Ok(())
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        let count = read_count(r, i32::MIN_BYTES + usize::MIN_BYTES)?;
        let mut periods = BTreeMap::new();
        for _ in 0..count {
            let turn = i32::read(r)?;
            if turn < 0
                || periods
                    .last_key_value()
                    .is_some_and(|(&previous, _)| previous >= turn)
            {
                return Err(invalid("invalid journal archive closing turn"));
            }
            let length = usize::read(r)?;
            periods.insert(turn, r.read_bytes(length)?.to_vec());
        }
        Ok(Self {
            periods,
            reconciliation: BTreeMap::new(),
        })
    }
}

#[cfg(test)]
#[test]
fn closed_journal_survives_save_without_entering_the_next_quarter() {
    let mut sim = crate::stats::journal_tests::fixture();
    for _ in 0..12 {
        sim.step().unwrap();
    }
    let closing_turn = sim.turn();
    let first = *sim.world().journal.records().first().unwrap();
    let posted_before_close = sim.world().journal.records().len();
    sim.step().unwrap();
    assert!(sim.world().journal.records().is_empty());
    for _ in 0..14 {
        sim.step().unwrap();
    }
    let services = &sim.context().services;
    let loaded = crate::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .unwrap();
    let archive = &loaded.world().journal_archive;
    assert_eq!(
        archive.closing_turns().collect::<Vec<_>>(),
        [closing_turn, closing_turn + 13]
    );
    let period = archive.read_period(closing_turn).unwrap().unwrap();
    assert_eq!(period.journal.records()[0], first);
    assert!(period.journal.records().len() >= posted_before_close);
    let original = sim
        .world()
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(period.journal.records(), original.journal.records());
    assert_eq!(period.journal.goods(), original.journal.goods());
    assert_eq!(period.journal.accruals(), original.journal.accruals());
    assert_eq!(
        period.journal.foreign_flows(),
        original.journal.foreign_flows()
    );
    assert_eq!(period.closing_rates, original.closing_rates);
    assert_eq!(period.facility_groups, original.facility_groups);
    assert_eq!(period.merchant_groups, original.merchant_groups);
    assert!(archive.read_period(closing_turn + 1).unwrap().is_none());
    assert!(loaded
        .world()
        .journal
        .records()
        .iter()
        .all(|r| r.turn > closing_turn + 13));
}

#[cfg(test)]
#[test]
fn ownership_at_each_posting_survives_save_and_quarter_close() {
    use crate::agents::GroupTable;
    use crate::clock::WEEKS_PER_QUARTER;
    use crate::stats::{finish_turn, set_facility_group, transfer, Account, Accrual, TransferKind};
    use crate::{SimClock, Simulation};

    let mut sim = crate::stats::journal_tests::fixture();
    let db = (*sim.context().services.database).clone();
    let map = (*sim.context().services.map).clone();
    let facility = Account::Facility(0);
    let prior_group = Account::Group(0);
    let node = facility.node(sim.world());
    let closing_turn = WEEKS_PER_QUARTER - 1;
    let world = &mut sim.context_mut().world;
    world.get_mut::<SimClock>().turn = closing_turn - 1;
    world.get_mut::<GroupTable>().node[0] = node;
    transfer(
        world,
        Account::Genesis,
        prior_group,
        100,
        TransferKind::Seeding,
    );
    set_facility_group(world, 0, 0);
    world.journal.clear();
    let post_trade = |world: &mut crate::WorldState, cash, interest| {
        assert_eq!(
            transfer(world, prior_group, facility, cash, TransferKind::Purchase),
            cash
        );
        world.journal.accrue(Accrual {
            week: world.get::<SimClock>().turn,
            payer: prior_group,
            payee: facility,
            amount: interest,
            kind: TransferKind::Interest,
        });
    };
    post_trade(world, 50, 5);
    set_facility_group(world, 0, 1);

    let mut resumed = Simulation::load(db.clone(), map.clone(), &sim.save()).unwrap();
    let ctx = resumed.context_mut();
    ctx.world.get_mut::<SimClock>().advance();
    post_trade(&mut ctx.world, 40, 4);
    finish_turn(ctx);
    ctx.world.get_mut::<SimClock>().advance();

    let mut reloaded = Simulation::load(db, map, &resumed.save()).unwrap();
    let world = reloaded.world();
    let quarter = world.stats_history.quarters.back().unwrap();
    let seller = &quarter.by_group[1].by_node[&node];
    let buyer = &quarter.by_group[0].by_node[&node];
    assert_eq!(seller.cash_received[&TransferKind::Purchase], 40);
    assert_eq!(buyer.cash_paid[&TransferKind::Purchase], 40);
    assert_eq!(seller.accrued_income[&TransferKind::Interest], 4);
    assert_eq!(buyer.accrued_expense[&TransferKind::Interest], 4);
    let archived = world
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(archived.facility_groups[0], 1);
    assert_eq!(archived.journal.records().len(), 2);
    assert_eq!(archived.journal.accruals().len(), 2);
    assert_eq!(archived.journal.records()[0].amount, 50);
    assert_eq!(archived.journal.records()[1].amount, 40);
    assert!(world.journal.records().is_empty());
    assert!(world.journal.accruals().is_empty());

    let ctx = reloaded.context_mut();
    ctx.world.get_mut::<SimClock>().turn += WEEKS_PER_QUARTER - 1;
    finish_turn(ctx);
    assert!(ctx.world.stats_history.quarters.back().unwrap().by_group[1]
        .by_node
        .is_empty());
}

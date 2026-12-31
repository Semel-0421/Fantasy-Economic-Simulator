//! The statistics section as an in-memory rollback point. A rollback region inside the quarter
//! opening posts to the journal and leaves the other evidence alone, and archived journal periods
//! change only at a quarter close, so the point copies the journal and puts only that back.
use super::journal_bytes;
#[cfg(feature = "testing")]
use super::{read_section, write_section, Periods};
use crate::stats::Journal;
use crate::WorldState;
#[cfg(any(test, feature = "testing"))]
use fes_save::RawSection;

pub(crate) struct StatsRollback {
    /// The journal itself, with what a save leaves out of it.
    journal: Journal,
    skipped: usize,
    /// The section the earlier rollback point copied whole.
    #[cfg(feature = "testing")]
    live: RawSection,
    #[cfg(feature = "testing")]
    full: RawSection,
}

impl StatsRollback {
    pub(crate) fn capture(world: &WorldState) -> Self {
        let rollback = Self {
            journal: world.journal.clone(),
            skipped: world.journal_archive.settled_len(),
            #[cfg(feature = "testing")]
            live: Self::live_section(world),
            #[cfg(feature = "testing")]
            full: super::save_section(world),
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            rollback.live.bytes.len() + world.journal_archive.stored_len(),
            rollback.full.bytes.len(),
            "the rollback section is the saved section without the archived periods"
        );
        rollback
    }

    /// Bytes the rollback point copied, as a section holds them.
    pub(crate) fn bytes(&self) -> u64 {
        journal_bytes(&self.journal) as u64
    }

    /// Bytes of archived periods the rollback point copied: only the comparison copy has them.
    pub(crate) fn archive_bytes(&self) -> u64 {
        if cfg!(feature = "testing") {
            self.skipped as u64
        } else {
            0
        }
    }

    /// Bytes of archived periods the rollback point left in the world, without a period that is
    /// still compressing.
    pub(crate) fn skipped_bytes(&self) -> u64 {
        self.skipped as u64
    }

    /// Puts the journal back. The other evidence stands as it was at the capture.
    pub(crate) fn restore(&self, world: &mut WorldState) {
        #[cfg(feature = "testing")]
        self.assert_restorable(world);
        self.put_back(world);
        #[cfg(feature = "testing")]
        self.check_against_full_restore(world);
    }

    fn put_back(&self, world: &mut WorldState) {
        world.journal = self.journal.clone();
    }
}

/// The restores this point replaces, kept to check it.
#[cfg(feature = "testing")]
impl StatsRollback {
    /// Checks that only the journal changed since the capture.
    pub(crate) fn assert_restorable(&self, world: &WorldState) {
        assert!(
            write_section(world, &self.journal, Periods::Live) == self.live,
            "a rollback region changed statistics outside the journal"
        );
    }

    /// The section the earlier rollback point would copy now.
    pub(crate) fn live_section(world: &WorldState) -> RawSection {
        write_section(world, &world.journal, Periods::Live)
    }

    /// Runs `check` on the world after the restore from the section copied whole, then puts back
    /// what that reread drops from the journal.
    pub(crate) fn with_whole_restore(
        &self,
        world: &mut WorldState,
        check: impl FnOnce(&WorldState),
    ) {
        self.reread(world, &self.live, Periods::Live, check);
    }

    /// Replays the restore from the whole saved section and compares the two saved results.
    fn check_against_full_restore(&self, world: &mut WorldState) {
        let kept = super::save_section(world);
        self.reread(world, &self.full, Periods::Stored, |world| {
            assert!(
                kept == super::save_section(world),
                "restoring without the archived periods must match a full restore"
            );
        });
    }

    fn reread(
        &self,
        world: &mut WorldState,
        section: &RawSection,
        periods: Periods,
        check: impl FnOnce(&WorldState),
    ) {
        read_section(world, &borrowed(section), periods, true)
            .expect("the section of a rollback point can be read");
        check(world);
        self.put_back(world);
    }
}

#[cfg(any(test, feature = "testing"))]
fn borrowed(section: &RawSection) -> RawSection<&[u8]> {
    RawSection {
        key: section.key.clone(),
        version: section.version,
        bytes: section.bytes.as_slice(),
    }
}

#[cfg(test)]
#[test]
fn rollback_keeps_archived_periods_and_matches_the_saved_section() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..15 {
        sim.step().unwrap();
    }
    let world = &mut sim.context_mut().world;
    let periods = world.journal_archive.closing_turns().count();
    assert!(periods > 0);
    let saved = super::save_section(world);
    let rollback = StatsRollback::capture(world);
    assert!(rollback.skipped_bytes() > 0);

    world.journal.clear();
    assert_ne!(super::save_section(world).bytes, saved.bytes);

    rollback.restore(world);
    let restored = super::save_section(world);
    assert_eq!(restored.version, saved.version);
    assert_eq!(restored.bytes, saved.bytes);
    assert_eq!(world.journal_archive.closing_turns().count(), periods);
}

/// After a change of the journal the point, the reread of the whole section and a world without the
/// change give one save, and one more quarter keeps them equal.
#[cfg(test)]
#[test]
fn a_restored_journal_plays_on_as_after_a_full_restore() {
    let play = |sim: &mut crate::Simulation, weeks| {
        for _ in 0..weeks {
            sim.step().unwrap();
        }
    };
    let played = || {
        let mut sim = crate::stats::journal_tests::seeded_fixture();
        play(&mut sim, 15);
        sim
    };
    let untouched = played();
    let saved = super::save_section(untouched.world());
    assert!(untouched.world().journal_archive.closing_turns().count() > 0);
    assert!(!untouched.world().journal.records().is_empty());
    let changed = |restore: &dyn Fn(&mut WorldState, &StatsRollback)| {
        let mut sim = played();
        let world = &mut sim.context_mut().world;
        let rollback = StatsRollback::capture(world);
        world.journal.clear();
        world.journal.accrue(crate::stats::Accrual {
            week: 14,
            payer: crate::stats::Account::Merchant(0),
            payee: crate::stats::Account::Households(0),
            amount: 5,
            kind: crate::stats::TransferKind::WriteOff,
        });
        assert!(super::save_section(world) != saved);
        restore(world, &rollback);
        sim
    };
    let mut worlds = [
        untouched,
        changed(&|world, rollback| rollback.restore(world)),
        changed(&|world, _| super::load_section(world, &borrowed(&saved)).unwrap()),
    ];
    for weeks in [0, crate::clock::WEEKS_PER_QUARTER] {
        let [untouched, restored, reread] = worlds.each_mut().map(|sim| {
            play(sim, weeks);
            sim.save()
        });
        assert!(
            restored == untouched && reread == untouched,
            "{weeks} weeks on"
        );
    }
}

#[cfg(test)]
#[test]
fn a_restore_brings_back_what_a_save_leaves_out_of_the_journal() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    let world = &mut sim.context_mut().world;
    let title = crate::stats::TitleChange {
        turn: 0,
        facility: 0,
        owner: 3,
        group: 0,
        cash: 0,
        accruals: 0,
        goods: 0,
    };
    let sale = crate::stats::PlayerConsignmentSettled {
        market: 0,
        good: 0,
        filled: 1,
        proceeds: 2,
        operator_fee: 0,
        continent: 0,
        turn: 0,
    };
    let unvalued = crate::stats::inventory::ExternalInventoryCost {
        goods_index: 0,
        group: 0,
        continent: 0,
        basis: None,
    };
    world.journal.change_title(title);
    world.journal.player_consignments.push(sale);
    world.journal.external_inventory_costs.push(unvalued);
    world.journal.relocation_cash_posted = true;
    let rollback = StatsRollback::capture(world);
    for _ in 0..2 {
        world.journal.clear();
        rollback.restore(world);
        let journal = &world.journal;
        assert!(journal.title_changes(0).eq([&title]));
        assert_eq!(journal.player_consignments, [sale]);
        assert_eq!(journal.external_inventory_costs, [unvalued]);
        assert!(journal.relocation_cash_posted);
    }
}

/// The series are neither in the copy nor written by a restore.
#[cfg(test)]
fn seed_baskets(world: &mut WorldState, continents: usize) {
    use crate::stats::aggregate::Scope;
    use crate::stats::macro_accounts::real::ReferencePrices;
    use crate::stats::prices::{price_cells, BasketYear, PricePeriod};

    let cells = price_cells(world.get::<crate::economy::MarketStore>()).count();
    for year in [2, 3] {
        world.stats_series.references.push(ReferencePrices {
            year,
            good_q16: [(0, 1)].into(),
            rate: vec![1; continents],
            link: if year == 2 {
                Default::default()
            } else {
                [(Scope::World, (2, 3))].into()
            },
        });
        world.price_evidence.baskets.push(BasketYear {
            year,
            period: PricePeriod {
                year,
                weeks: crate::clock::WEEKS_PER_YEAR as u32,
                cells: vec![Default::default(); cells],
                ..Default::default()
            },
            link: if year == 2 {
                Default::default()
            } else {
                [(Scope::World, 10500)].into()
            },
        });
    }
}

#[cfg(test)]
#[test]
fn rollback_leaves_the_series_as_they_are() {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..15 {
        sim.step().unwrap();
    }
    let world = &mut sim.context_mut().world;
    world.stats_series.shares.observe(
        1,
        1,
        &[crate::stats::series::shares::Listed {
            facility: 0,
            continent: 0,
            price: 7,
            shares: 3,
            since: crate::stats::series::shares::Since::UNCHANGED,
        }],
    );
    let issuer = std::collections::BTreeMap::from([(-1, (0, 5))]);
    world.stats_series.rates.observe(1, &issuer);
    let kind = crate::stats::TransferKind::Wage;
    let source = crate::stats::macro_accounts::record::PublicWageSource::Roads;
    crate::stats::macro_accounts::record::PublicWageMarks::pay(world, source, |world| {
        let reserve = crate::stats::Account::BankReserve(0);
        crate::stats::transfer(
            world,
            reserve,
            crate::stats::Account::Households(0),
            1,
            kind,
        )
    });
    let continents = world
        .get::<crate::economy::CurrencyState>()
        .continent_count();
    seed_baskets(world, continents);
    let mut period = crate::stats::macro_accounts::MacroPeriod {
        year: 9,
        quarter: 1,
        ..Default::default()
    };
    let figures = crate::stats::macro_accounts::MacroFigures {
        real: Some(crate::stats::macro_accounts::real::Real {
            gdp: 5,
            goods_deflator: fes_core::Fx::ONE,
            deflator: fes_core::Fx::ONE,
        }),
        ..Default::default()
    };
    let world_scope = crate::stats::aggregate::Scope::World;
    period.by_scope.insert(world_scope, figures);
    world.stats_series.figures.push(period);
    let okun = world.stats_series.okun.entry(world_scope).or_default();
    okun.observe_year(fes_core::Fx::ONE, 7, fes_core::Fx::ONE);
    let demand = &mut world.stats_series.demand;
    let units = std::collections::BTreeMap::from([((crate::stats::aggregate::Scope::World, 0), 9)]);
    crate::stats::series::demand_moments::observe_week(demand, &units, fes_core::Fx::ONE);
    let idle = world
        .stats_series
        .idle
        .current
        .rows
        .entry((0, 0))
        .or_default();
    idle.record(crate::stats::series::idle::Outcome::Ran as u8, 5, 4);
    let series = world.stats_series.clone();
    assert!(!series.shares.price.is_empty() && series.rates.rate.contains_key(&-1));
    assert!(!series.boundary.current.rows.is_empty() && !series.public_wages.ranges.is_empty());
    assert!(series.references.len() == 2 && series.figures != Default::default());
    assert!(!series.prices.mean.is_empty() && !series.demand.is_empty());
    let saved = super::save_section(world);
    let rollback = StatsRollback::capture(world);

    world.journal.clear();
    rollback.restore(world);
    assert_eq!(world.stats_series, series);
    assert_eq!(super::save_section(world).bytes, saved.bytes);
}

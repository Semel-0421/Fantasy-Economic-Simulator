//! A company pays by the discontent of the city of its headquarters (regional guilds design 8.5,
//! DC4): one part over the whole quarter, whatever moves in between.
use super::tests::{assess_at_opening, enter, fixture, open, reload_contract_table, settle};
use super::*;
use crate::agents::discontent::{collected, Discontent};
use crate::agents::migration::MigrationState;
use crate::agents::GroupTable;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::WorldLevel;
use fes_data::config::RegionalRules;
use fes_data::SimulationConfig;

const CASH: i64 = 100_000;
const RATE: i32 = 200;
/// By week; the advances of the good weeks come to more than the tax of the quarter.
const PROFITS: [i64; 13] = [
    1_003, 0, -400, 777, 5, 3, -1_250, 9_999, 0, 1, 412, -90, 2_311,
];

/// A company whose headquarters are in the first of two cities.
struct Firm {
    world: WorldState,
    nodes: NodeTable,
    cities: [i32; 2],
    period: TaxPeriodKey,
}

impl Firm {
    fn new(figures: [i32; 2]) -> Self {
        let (mut world, nodes) = fixture(CASH);
        let first = nodes.level_start(WorldLevel::City);
        let cities = [first, first + 1];
        let config = SimulationConfig::defaults();
        let people = MigrationState::new(&nodes, 1, &config);
        let mut books = Discontent::new(&people, Vec::new());
        for (city, figure) in cities.into_iter().zip(figures) {
            books.figure[city as usize] = figure;
        }
        world.add(books).unwrap();
        let period = open(&mut world, 0, 0, RATE);
        let mut firm = Self {
            world,
            nodes,
            cities,
            period,
        };
        firm.move_to(first);
        firm
    }

    fn move_to(&mut self, node: i32) {
        self.world.get_mut::<GroupTable>().node[0] = node;
    }

    fn feel(&mut self, node: i32, figure: i32) {
        self.world.get_mut::<Discontent>().figure[node as usize] = figure;
    }

    /// Runs the quarter; `between` comes before each week.
    fn quarter(&mut self, mut between: impl FnMut(&mut Self, usize)) {
        for (week, profit) in PROFITS.into_iter().enumerate() {
            between(self, week);
            self.world.get_mut::<SimClock>().turn = week as i32;
            if profit != 0 {
                enter(&mut self.world, self.period, week as i32, profit);
            }
            settle(&mut self.world, &self.nodes);
        }
    }

    fn paid(&self) -> i64 {
        CASH - self.world.get::<GroupTable>().cash[0]
    }

    /// The next opening settles the quarter; what was expected of it, and what was paid in all.
    fn close(&mut self) -> (i64, i64) {
        self.world.get_mut::<SimClock>().turn = 13;
        let before = self.paid();
        let expected = pending_assessment(&self.world, 0)[&(0, 0)];
        assess_at_opening(&mut self.world, &self.nodes, Fx::ZERO);
        assert_eq!(self.paid() - before, expected);
        assert!(self.debts().is_empty());
        (before, self.paid())
    }

    fn debts(&self) -> &[Debt] {
        &self.world.get::<ContractTable>().intermediation.debts
    }
}

fn due(profit: i64) -> i64 {
    profit.max(0) * i64::from(RATE) / 1_000
}

fn left(due: i64, figure: i32) -> i64 {
    collected(
        due,
        figure,
        RegionalRules::default().discontent_cut_permille,
        0,
    )
}

#[test]
fn company_tax_and_its_advances_agree_over_a_quarter() {
    for figure in [0, 410, 1_000] {
        let mut firm = Firm::new([figure, 0]);
        firm.quarter(|_, _| ());
        // The books close after the last advance and before the settlement.
        firm.feel(firm.cities[0], 777);
        let (advanced, paid) = firm.close();
        let advances = PROFITS.map(|profit| left(due(profit), figure));
        assert_eq!(advanced, advances.iter().sum::<i64>());
        assert_eq!(paid, left(due(PROFITS.iter().sum()), figure));
    }
}

#[test]
fn a_company_that_moves_pays_the_quarter_by_its_old_city() {
    let mut firm = Firm::new([1_000, 0]);
    firm.quarter(|firm, week| {
        if week == 5 {
            firm.move_to(firm.cities[1]);
        }
        if week == 9 {
            reload_contract_table(&mut firm.world);
        }
    });
    let (_, paid) = firm.close();
    assert_eq!(paid, left(due(PROFITS.iter().sum()), 1_000));
    // The next quarter is that of the new city.
    let before = firm.paid();
    enter(&mut firm.world, firm.period, 13, 1_000);
    settle(&mut firm.world, &firm.nodes);
    assert_eq!(firm.paid() - before, due(1_000));
}

/// A save of version 16 has no parts: its open quarter pays whole.
#[test]
fn an_older_save_pays_its_open_quarter_whole() {
    let mut firm = Firm::new([1_000, 0]);
    firm.quarter(|_, _| ());
    let table = firm.world.get::<ContractTable>();
    let (mut whole, mut tail) = (DotNetWriter::new(Vec::new()), DotNetWriter::new(Vec::new()));
    table.write(&mut whole);
    table.company_tax.write_parts(&mut tail);
    let (mut bytes, tail) = (whole.into_inner(), tail.into_inner());
    bytes.truncate(bytes.len() - tail.len());
    let mut older = ContractTable::default();
    let mut reader = DotNetReader::new(&bytes);
    older.read(&mut reader, 16).unwrap();
    *firm.world.get_mut::<ContractTable>() = older;
    assert_eq!(firm.close().1, due(PROFITS.iter().sum()));
}

#[test]
fn a_company_in_a_village_that_is_not_free_pays_whole() {
    let mut firm = Firm::new([1_000, 0]);
    let village = firm.nodes.level_start(WorldLevel::Village);
    firm.feel(village, 1_000);
    firm.move_to(village);
    firm.world.get_mut::<Discontent>().free[village as usize] = false;
    firm.quarter(|_, _| ());
    assert_eq!(firm.close().1, due(PROFITS.iter().sum()));
}

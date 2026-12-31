use super::*;
use crate::agents::facilities::{NewFacility, MODE_AUTOMATED, OWNER_PLAYER};
use crate::agents::requests::NewRequest;
use crate::economy::HouseholdCash;
use crate::stats::{Account, TransferKind};
use crate::testing::requests::post_funded;
use fes_core::{testing::free_data_dir, QualityGrade};
use fes_data::{FileDataSource, MapDef};

fn payroll_world(household_count: usize, facility_cash: i64) -> WorldState {
    let mut facilities = FacilityTable::default();
    facilities.add(NewFacility {
        node: 0,
        def_index: 0,
        owner: OWNER_PLAYER,
        mode: MODE_AUTOMATED,
        level: 1,
        efficiency: Fx::ONE,
        cash: facility_cash,
        method: 1,
        method_turn: -1,
    });
    let mut world = WorldState::new();
    world.add(crate::SimClock::default()).unwrap();
    world.add(facilities).unwrap();
    world.add(RequestBoard::default()).unwrap();
    world.add(HouseholdCash::new(household_count, 0)).unwrap();
    let mut tax = IncomeTaxState::new(1);
    tax.facility_dividends.push(0);
    world.add(tax).unwrap();
    world
}

#[test]
fn unpaid_wages_after_capped_payroll_count_toward_bankruptcy() {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    let nodes = crate::world::build_nodes(&MapDef::load(&source).unwrap(), &db.config).unwrap();
    db.config.facility_bankrupt_weeks = 2;
    let mut world = payroll_world(1, 3);
    let mut bankrupt = Vec::new();
    let mut upkeep = Upkeep {
        db: &db,
        nodes: &nodes,
        node_wage_away: &[0],
        input_cost: &[0],
        output_wage: &[5],
        output_capacity: &[0],
        handed: &[0],
        seasonal: &[FullWeek::default(); 8],
        output_worth: &[0; 8],
        dues: &BTreeMap::new(),
        fee_savings: &BTreeMap::new(),
        group_dividend: &mut [],
        bankrupt: &mut bankrupt,
        refunds: &mut Vec::new(),
    };

    upkeep.run(&mut world);
    assert_eq!(world.get::<FacilityTable>().cash[0], 0);
    assert_eq!(world.get::<HouseholdCash>().cash[0], 3);
    assert_eq!(world.get::<FacilityTable>().negative_cash_weeks[0], 1);
    assert!(upkeep.bankrupt.is_empty());
    let [payment] = world.journal.records() else {
        panic!("expected one payroll transfer");
    };
    assert_eq!(
        (payment.payer, payment.payee),
        (Account::Facility(0), Account::Households(0))
    );
    assert_eq!((payment.kind, payment.amount), (TransferKind::Wage, 3));
    let [unpaid] = world.journal.accruals() else {
        panic!("expected one unpaid wage accrual");
    };
    assert_eq!((unpaid.payer, unpaid.payee), (payment.payer, payment.payee));
    assert_eq!((unpaid.kind, unpaid.amount), (TransferKind::Wage, 2));

    world.get_mut::<FacilityTable>().cash[0] = 5;
    upkeep.run(&mut world);
    assert_eq!(world.get::<FacilityTable>().negative_cash_weeks[0], 0);
    assert!(upkeep.bankrupt.is_empty());

    upkeep.run(&mut world);
    assert!(upkeep.bankrupt.is_empty());
    upkeep.run(&mut world);
    assert_eq!(upkeep.bankrupt.as_slice(), &[0]);
    assert_eq!(world.get::<FacilityTable>().cash[0], 0);
    assert_eq!(world.get::<HouseholdCash>().cash[0], 8);
}

#[test]
fn recovered_escrow_can_cover_payroll_before_bankruptcy() {
    let source = FileDataSource::new(free_data_dir());
    let db = GameDatabase::load(&source).unwrap();
    let nodes = crate::world::build_nodes(&MapDef::load(&source).unwrap(), &db.config).unwrap();
    let mut world = payroll_world(1, 3);
    let poster = Poster::Facility(0);
    let new = NewRequest {
        poster,
        node: 0,
        good: 0,
        min_grade: QualityGrade::Low,
        quantity: 1,
        reward: 2,
        posted: 0,
        deadline: 1,
    };
    post_funded(&mut world, new, Account::Facility(0));
    world.journal.clear();
    let mut refunds = Vec::new();
    Upkeep {
        db: &db,
        nodes: &nodes,
        node_wage_away: &[0],
        input_cost: &[0],
        output_wage: &[5],
        output_capacity: &[0],
        handed: &[0],
        seasonal: &[FullWeek::default(); 8],
        output_worth: &[0; 8],
        dues: &BTreeMap::new(),
        fee_savings: &BTreeMap::new(),
        group_dividend: &mut [],
        bankrupt: &mut Vec::new(),
        refunds: &mut refunds,
    }
    .run(&mut world);

    assert_eq!(world.get::<FacilityTable>().cash, [0]);
    assert_eq!(world.get::<FacilityTable>().negative_cash_weeks, [0]);
    assert_eq!(world.get::<HouseholdCash>().cash, [5]);
    assert_eq!(world.get::<RequestBoard>().escrow_of(0), 0);
    assert_eq!(refunds[0].coins, 2);
    assert!(world.journal.accruals().is_empty());
    let [refund, wage] = world.journal.records() else {
        panic!("expected one refund and one wage transfer");
    };
    assert_eq!(refund.payer, Account::RequestEscrow(request_id(poster, 0)));
    assert_eq!((refund.payee, refund.amount), (wage.payer, 2));
    assert_eq!((wage.payee, wage.amount), (Account::Households(0), 5));
}

#[test]
fn away_payroll_preserves_cash_and_allocates_unpaid_wages() {
    let mut world = payroll_world(3, 10);
    let away_share = Fx::from_permille(500).raw();
    settle_wages(&mut world, 0, 0, (10, 6), away_share, &[(1, 3), (2, 1)], 4);

    assert_eq!(world.get::<FacilityTable>().cash, [0]);
    assert_eq!(world.get::<HouseholdCash>().cash, [5, 4, 1]);
    let mut unpaid = [0; 3];
    for entry in world.journal.accruals() {
        assert_eq!(entry.payer, Account::Facility(0));
        let Account::Households(node) = entry.payee else {
            panic!("expected household wage recipient");
        };
        unpaid[node as usize] += entry.amount;
    }
    assert_eq!(unpaid, [3, 3, 0]);

    world.get_mut::<FacilityTable>().cash[0] = 10;
    settle_wages(&mut world, 0, 0, (10, 0), away_share, &[(1, 0), (2, 0)], 0);
    assert_eq!(world.get::<FacilityTable>().cash, [0]);
    assert_eq!(world.get::<HouseholdCash>().cash, [15, 4, 1]);
}

/// Seasons design D6: a seasonal owner keeps 52 weeks of costs before it takes a dividend, others
/// the configured weeks.
#[test]
fn a_seasonal_farm_keeps_a_year_of_costs() {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    let nodes = crate::world::build_nodes(&MapDef::load(&source).unwrap(), &db.config).unwrap();
    db.config.dividend_buffer_weeks = 4;
    let dividend_over = |floor: i64, seasonal: i64, cash: i64| {
        let saving = FeeSaving { part: 0, floor };
        let mut world = payroll_world(1, cash);
        world.get_mut::<FacilityTable>().owner[0] = OWNER_NPC;
        Upkeep {
            db: &db,
            nodes: &nodes,
            node_wage_away: &[0],
            input_cost: &[10],
            output_wage: &[0],
            output_capacity: &[0],
            handed: &[0],
            seasonal: &[FullWeek {
                cost: seasonal,
                worth: 0,
            }],
            output_worth: &[0],
            dues: &BTreeMap::new(),
            fee_savings: &BTreeMap::from([(0, saving)]),
            group_dividend: &mut [],
            bankrupt: &mut Vec::new(),
            refunds: &mut Vec::new(),
        }
        .run(&mut world);
        world.get::<IncomeTaxState>().facility_dividends[0]
    };
    let dividend = |seasonal, cash| dividend_over(0, seasonal, cash);
    let year = 10 * i64::from(WEEKS_PER_YEAR);
    assert_eq!(dividend(10, year), 0);
    assert!(dividend(10, year + 1_000) > 0);
    assert!(dividend(0, year) > 0);

    // What a mine saves for its right only raises the reserve.
    let more = dividend(10, year + 1_000);
    assert_eq!(dividend_over(year - 1, 10, year), 0);
    assert_eq!(dividend_over(year - 1, 10, year + 1_000), more);
    assert_eq!(dividend_over(year + 500, 10, year + 500), 0);
    assert_eq!(dividend_over(year + 500, 10, year + 1_500), more);
}

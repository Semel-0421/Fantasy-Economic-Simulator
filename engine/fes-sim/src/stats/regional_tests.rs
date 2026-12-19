use super::*;
use crate::agents::{seeding::continent_money, AgentTable, BankState};
use crate::stats::journal_tests::fixture;

#[test]
fn cash_uses_home_seats_reserves_and_each_weeks_fx() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let mut evidence = RegionalEvidence::default();
    let expected: Vec<_> = (0..nodes.continent_count() as usize)
        .map(|c| i128::from(continent_money(world, nodes, c)))
        .collect();
    let unit = i128::from(Fx::ONE_RAW);
    world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
    evidence.finish_week(world, nodes);
    let home = world.get::<AgentTable>().home[0] as usize;
    let c = nodes.continent[home] as usize;
    let foreign = nodes
        .continent
        .iter()
        .position(|&id| id != c as i32)
        .unwrap();
    let bank = world.get_mut::<BankState>();
    bank.reserve[0] -= 777; // deposited coins stay in the continent's total
    bank.player_deposit[0] += 777;
    bank.national_custody[0] += 777;
    world.get_mut::<AgentTable>().node[0] = foreign as i32;
    world.get_mut::<AgentTable>().cash[0] += 31;
    world.get_mut::<CurrencyState>().exchange_rate[c] = Fx::from_int(2);
    world.get_mut::<SimClock>().advance();
    evidence.finish_week(world, nodes);
    let domestic = &evidence.current.by_scope[&Scope::Continent(c as i32)];
    assert_eq!(domestic.held_close_q16, (expected[c] + 31) * unit);
    assert_eq!(domestic.held_sum_q16, (2 * expected[c] + 31) * unit);
    let total: i128 = expected.iter().sum();
    let world_row = &evidence.current.by_scope[&Scope::World];
    assert_eq!(
        world_row.held_sum_q16,
        (2 * total + expected[c] + 62) * unit
    );
    assert_eq!(
        domestic.issued_close_q16,
        i128::from(world.get::<CurrencyState>().coin_supply[c]) * unit
    );
    assert!(evidence.valid_for(world));
}

#[test]
fn annual_employment_weights_all_quarter_end_populations_and_marks_a_partial_year() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let world = &mut ctx.world;
    let purses = world.get::<PurseState>();
    let a = 0;
    let b = purses
        .node_float
        .iter()
        .position(|p| *p != purses.node_float[a])
        .unwrap();
    let p = purses.node_float[b] as usize;
    world.get_mut::<LaborState>().employment.fill(0);
    world.get_mut::<LaborState>().employment[p] = Fx::ONE_RAW;
    world.get_mut::<HouseholdState>().population.fill(0);
    let mut evidence = RegionalEvidence::default();
    for turn in 3..52 {
        let population = &mut world.get_mut::<HouseholdState>().population;
        population[a] = 2;
        population[b] = if turn < 13 { 1 } else { 4 };
        world.get_mut::<SimClock>().turn = turn;
        evidence.finish_week(world, nodes);
    }
    let annual = evidence.yearly.back().unwrap();
    let row = &annual.by_scope[&Scope::World];
    assert_eq!(annual.weeks, 49);
    assert!(!annual.complete());
    assert!(!evidence.quarters[0].complete());
    assert!(evidence.quarters[1].complete());
    assert_eq!(row.population_sum, 21);
    assert_eq!(row.employed_sum_q16, 13 * i128::from(Fx::ONE_RAW));
    assert_eq!(
        row.held_close_q16,
        evidence.quarters[3].by_scope[&Scope::World].held_close_q16
    );
    assert_eq!(row.held_sum_q16, 49 * row.held_close_q16);
    assert!(evidence.valid_for(world));
}

#[test]
fn history_retains_four_quarters_and_ten_annual_observations() {
    let mut evidence = RegionalEvidence::default();
    for year in 1..=11 {
        for quarter in 1..=4 {
            evidence.current = RegionalPeriod {
                year,
                quarter,
                weeks: WEEKS_PER_QUARTER as u32,
                by_scope: BTreeMap::from([(Scope::World, RegionalTotals::default())]),
            };
            evidence.close_quarter();
        }
    }
    assert_eq!(evidence.quarters.len(), 4);
    assert!(evidence
        .quarters
        .iter()
        .all(|p| p.year == 11 && p.complete()));
    assert_eq!(evidence.yearly.len(), 10);
    assert_eq!(evidence.yearly[0].year, 2);
    assert!(evidence.yearly.iter().all(RegionalPeriod::complete));

    let sim = fixture();
    assert!(evidence.valid_for(sim.world()));
    evidence.quarters[0]
        .by_scope
        .get_mut(&Scope::World)
        .unwrap()
        .held_sum_q16 = i128::MAX;
    assert!(!evidence.valid_for(sim.world()));
}

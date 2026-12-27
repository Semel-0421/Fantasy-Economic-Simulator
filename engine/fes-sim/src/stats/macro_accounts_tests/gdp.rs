use super::*;
use crate::stats::macro_accounts::gdp::{
    by_industry_value_added, income, memo, production, Boundary, Income, Memo, Production,
};
use crate::stats::production_accounts::{Observation, ProductionPeriod};

/// Q16 of whole coins.
fn coins(amount: i128) -> i128 {
    amount << 16
}

/// The accounts of the world with one coin of every currency worth one of reference.
struct Books {
    period: ProductionPeriod,
    boundary: Boundary,
}

impl Books {
    fn accounts(&self, nodes: &NodeTable, scope: Scope) -> (Production, Income, Memo) {
        let made = production(&self.period, &self.boundary, nodes, scope);
        let earned = income(&made, &self.boundary, nodes, scope);
        let memo = memo(&self.period, &self.boundary, nodes, scope);
        (made, earned, memo)
    }
}

/// The world's accounts of the observations, all at one node of the first currency, and records.
fn world_accounts(
    seen: &[(ProductionClass, i64, Option<i64>)],
    post: impl FnOnce(&mut WorldState),
) -> (Production, Income, Memo) {
    let (sim, boundary) = booked(|world, _| post(world));
    let nodes = sim.context().services.get::<NodeTable>();
    let rates = &sim.world().get::<CurrencyState>().exchange_rate;
    let node = sim.world().account_continent_node(0);
    let mut period = ProductionPeriod::default();
    for &(class, quantity, value) in seen {
        let event = match value {
            Some(value) if quantity == 0 => Observation::coins(class, value),
            value => Observation::goods(class, 0, quantity, value),
        };
        period.record(nodes, rates, node, 0, event);
    }
    Books { period, boundary }.accounts(nodes, Scope::World)
}

/// The fixture's first four quarters.
fn a_year() -> Simulation {
    let mut sim = fixture();
    for _ in 0..52 {
        sim.step().unwrap();
    }
    sim
}

fn quarters(sim: &Simulation) -> Vec<Books> {
    let world = sim.world();
    let made = &world.production_evidence.quarters;
    let paid = &world.stats_series.boundary.quarters;
    assert_eq!((made.len(), paid.len()), (4, 4));
    let books = |(period, boundary): (&ProductionPeriod, &Boundary)| {
        assert_eq!(
            (period.year, period.quarter),
            (boundary.year, boundary.quarter)
        );
        Books {
            period: period.clone(),
            boundary: boundary.clone(),
        }
    };
    made.iter().zip(paid).map(books).collect()
}

/// The world, the continents, and the nations and regions with rows.
fn scopes(nodes: &NodeTable, books: &Books) -> std::collections::BTreeSet<Scope> {
    let made = books.period.totals.keys().map(|&(place, ..)| place);
    let places = made.chain(books.boundary.rows.keys().map(|&(place, _)| place));
    let mut scopes = std::collections::BTreeSet::from([Scope::World]);
    for place in places {
        scopes.insert(Scope::Continent(nodes.continent[place as usize]));
        scopes.insert(Scope::Region(place));
        let nation = nodes.ancestor_at(place, WorldLevel::Nation);
        if nation >= 0 {
            scopes.insert(Scope::Nation(nation));
        }
    }
    scopes
}

#[test]
fn market_output_is_the_engines_producer_boundary() {
    use ProductionClass::*;
    let sim = a_year();
    let nodes = sim.context().services.get::<NodeTable>();
    for books in quarters(&sim) {
        let rows = books.period.by_industry(nodes, Scope::World);
        let sum = |class| -> i128 {
            let of_class = rows.iter().filter(|((_, k), _)| *k == class);
            of_class.map(|(_, amount)| amount.value_q16).sum()
        };
        let inputs = sum(PurchasedInput)
            + sum(StoredInput)
            + sum(PurchasedAid)
            + sum(StoredAid)
            + sum(FacilityHaul);
        let producer = sum(FacilityOutput) + sum(HomeOutput) + sum(TransportOutput) - inputs;
        let (made, ..) = books.accounts(nodes, Scope::World);
        assert!(producer > 0);
        assert_eq!(made.market_value_added() + made.own_account, producer);
    }
}

#[test]
fn gdp_is_the_sum_of_industry_value_added_plus_the_two_cost_lines() {
    let sim = a_year();
    let nodes = sim.context().services.get::<NodeTable>();
    for books in quarters(&sim) {
        for scope in scopes(nodes, &books) {
            let (made, ..) = books.accounts(nodes, scope);
            let industries = by_industry_value_added(&books.period, nodes, scope);
            let added: i128 = industries.values().sum();
            assert_eq!(made.gdp(), added + made.government + made.construction);
        }
    }
}

#[test]
fn a_comparator_or_memo_class_never_changes_gdp() {
    use ProductionClass::*;
    let base = [(FacilityOutput, 10, Some(100)), (StoredInput, 4, Some(30))];
    let gdp = |more: &[_]| {
        let (made, ..) = world_accounts(&[&base, more].concat(), |_| {});
        made.gdp()
    };
    assert_eq!(gdp(&[]), coins(70));
    let beside = [
        (ConsignedOutput, 5, Some(50)),
        (FacilityListOutput, 5, Some(50)),
        (TransportPaid, 0, Some(50)),
        (TransportIntermediate, 0, Some(50)),
        (ProductSubsidy, 0, Some(50)),
    ];
    assert_eq!(gdp(&beside), coins(70));
    assert_eq!(gdp(&[(FacilityOutput, 5, Some(50))]), coins(120));
}

#[test]
fn consigned_units_are_counted_once() {
    use ProductionClass::*;
    let seen = [
        (FacilityOutput, 10, Some(100)),
        (ConsignedOutput, 10, Some(100)),
    ];
    let (made, ..) = world_accounts(&seen, |_| {});
    assert_eq!(made.market_output, coins(100));
}

#[test]
fn a_subsidy_changes_no_gdp_line() {
    use ProductionClass::*;
    let output = (FacilityOutput, 10, Some(100));
    let (made, ..) = world_accounts(&[output], |_| {});
    let seen = [output, (ProductSubsidy, 0, Some(20))];
    let (subsidized, _, memo) = world_accounts(&seen, |world| {
        let kind = TransferKind::Subsidy;
        post(world, BankReserve(0), Facility(0), 30, kind);
    });
    assert_eq!(made, subsidized);
    assert_eq!(memo.subsidy_paid, coins(30));
    assert_eq!(memo.product_subsidy, coins(20));
}

/// The accounts without and with the records, over one row of output.
fn before_and_after(
    post: impl FnOnce(&mut WorldState),
) -> ((Production, Income), (Production, Income, Memo)) {
    let seen = [(ProductionClass::FacilityOutput, 10, Some(100))];
    let (made, earned, _) = world_accounts(&seen, |_| {});
    ((made, earned), world_accounts(&seen, post))
}

#[test]
fn public_wages_raise_gdp_by_their_cost() {
    let ((made, earned), (more, paid, _)) = before_and_after(|world| {
        let home = world.account_continent_node(0);
        let kind = TransferKind::Wage;
        post(world, BankReserve(0), Households(home), 50, kind);
    });
    assert_eq!(more.gdp() - made.gdp(), coins(50));
    assert_eq!(paid.public_wages - earned.public_wages, coins(50));
    assert_eq!(paid.retained_and_margin, earned.retained_and_margin);
}

#[test]
fn a_facility_wage_moves_income_only() {
    let ((made, earned), (same, paid, _)) = before_and_after(|world| {
        let home = world.get::<FacilityTable>().node[0];
        let kind = TransferKind::Wage;
        world.get_mut::<FacilityTable>().node[0] = world.account_continent_node(0);
        post(world, Facility(0), Households(home), 50, kind);
    });
    assert_eq!(same.gdp(), made.gdp());
    assert_eq!(paid.wages - earned.wages, coins(50));
    let margins = (paid.retained_and_margin, earned.retained_and_margin);
    assert_eq!(margins.0 - margins.1, coins(-50));
}

#[test]
fn an_unpriced_input_is_shown_as_input() {
    let seen = [(ProductionClass::StoredInput, 10, None)];
    let (made, _, memo) = world_accounts(&seen, |_| {});
    assert_eq!(made.intermediate, 0);
    assert_eq!(memo.unpriced_input_units, 10);
    assert_eq!(memo.unpriced_output_units, 0);
}

#[test]
fn the_wage_source_lines_change_no_gdp_line() {
    use BoundaryLine::*;
    let sim = fixture();
    let nodes = sim.context().services.get::<NodeTable>();
    let mut books = Books {
        period: ProductionPeriod::default(),
        boundary: Boundary::default(),
    };
    let (made, earned, _) = books.accounts(nodes, Scope::World);
    for line in [WagesFromExcess, WagesToTowns, WagesFromBonds, WagesForRoads] {
        let totals = BoundaryTotals {
            local: 7,
            reference_q16: coins(7),
        };
        books.boundary.rows.insert((0, line as u8), totals);
    }
    let (same, paid, memo) = books.accounts(nodes, Scope::World);
    assert_eq!((same, paid), (made, earned));
    assert_eq!(memo.wages_from_bonds, coins(7));
}

/// The world of the rows of one continent alone is that continent in reference coins.
#[test]
fn world_gdp_is_the_sum_of_continent_gdp_at_reference_rates() {
    let sim = a_year();
    let nodes = sim.context().services.get::<NodeTable>();
    for books in quarters(&sim) {
        let (world, ..) = books.accounts(nodes, Scope::World);
        let mut sum = Production::default();
        for continent in 0..nodes.continent_count() {
            let inside = |place: i32| nodes.continent[place as usize] == continent;
            let mut period = books.period.clone();
            period.totals.retain(|&(place, ..), _| inside(place));
            let mut boundary = books.boundary.clone();
            boundary.rows.retain(|&(place, _), _| inside(place));
            let (part, ..) = Books { period, boundary }.accounts(nodes, Scope::World);
            sum.market_output += part.market_output;
            sum.own_account += part.own_account;
            sum.government += part.government;
            sum.construction += part.construction;
            sum.intermediate += part.intermediate;
        }
        assert_eq!(sum, world);
    }
}

#[test]
fn a_state_enterprises_profit_is_counted_once() {
    let (_, (_, paid, memo)) = before_and_after(|world| {
        world.get_mut::<crate::agents::GroupTable>().kind[0] =
            crate::agents::groups::KIND_STATE_ENTERPRISE;
        let kind = TransferKind::Dividend;
        post(world, Facility(0), Group(0), 10, kind);
        post(world, Group(0), BankReserve(0), 10, kind);
    });
    assert_eq!(paid.dividends, coins(10));
    assert_eq!(memo.company_dividends, coins(10));
}

#[test]
fn a_dividend_handed_on_by_households_is_counted_once() {
    let (_, (_, paid, memo)) = before_and_after(|world| {
        let home = world.account_continent_node(0);
        let kind = TransferKind::Dividend;
        post(world, Facility(0), Households(home), 10, kind);
        post(world, Households(home), Player(0), 4, kind);
    });
    assert_eq!(paid.dividends, coins(10));
    assert_eq!(memo.passed_on_dividends, coins(4));
}

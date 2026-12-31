use super::*;

#[test]
fn stockout_quotes_and_uncleared_demand_remain_distinct() {
    let sim = crate::stats::journal_tests::fixture();
    let nodes = sim.context().services.get::<NodeTable>();
    let mut markets = MarketStore::new(1, 2, 2);
    markets.market_cell_count[0] = 2;
    markets.cell_good = vec![0, 1];
    markets.good_base_demand[0] = 1;
    markets.good_full_demand[0] = 1;
    markets.price = vec![8, 70];
    markets.demand[0] = 3;
    let mut evidence = PriceEvidence::default();
    let mut clock = SimClock::default();
    evidence.record_delivery(0, 0, 0, 2);
    // Household acquisition can include a good outside the standing quote basket.
    evidence.record_delivery(0, 0, 1, 1);
    evidence.observe_week(
        &clock,
        nodes,
        &markets,
        &[Fx::ONE],
        [false; WorldLevel::COUNT],
        (
            crate::parallel::ForkJoin::new(2),
            &crate::probe::Probe::default(),
        ),
    );
    clock.advance();
    markets.price[0] = 9;
    markets.stock[0] = 3;
    markets.cleared_demand[0] = 7;
    markets.demand[0] = 1;
    evidence.observe_week(
        &clock,
        nodes,
        &markets,
        &[Fx::from_ratio(3, 2)],
        [true; WorldLevel::COUNT],
        (
            crate::parallel::ForkJoin::new(2),
            &crate::probe::Probe::default(),
        ),
    );
    assert_eq!(evidence.current.cells.len(), 1);
    let cell = &evidence.current.cells[0];
    assert_eq!(
        (
            cell.quote_sum,
            cell.reference_quote_sum_q16,
            cell.quoted_weeks
        ),
        (17, i128::from(Fx::from_ratio(43, 2).raw()), 2)
    );
    assert_eq!(
        (
            cell.available_quote_sum,
            cell.available_reference_quote_sum_q16,
            cell.available_weeks
        ),
        (9, i128::from(Fx::from_ratio(27, 2).raw()), 1)
    );
    assert_eq!(cell.net_market_demand(), Some(8));
    assert_eq!(evidence.current.deliveries[&(0, 0, 0)], 2);
    assert_eq!(evidence.current.deliveries[&(0, 0, 1)], 1);
    assert!(evidence.valid_for(Some(&markets), 1));
    evidence.current.cells[0].reference_quote_sum_q16 = i128::MAX;
    assert!(!evidence.valid_for(Some(&markets), 1));
}

#[test]
fn complete_reference_windows_outlive_rolling_history() {
    let mut evidence = PriceEvidence::default();
    for year in 1..=13 {
        for quarter in 1..=4 {
            evidence.current = PricePeriod {
                year,
                quarter,
                weeks: 13,
                cells: vec![PriceCellTotals {
                    settled_demand: 4,
                    ..Default::default()
                }],
                ..Default::default()
            };
            evidence.close_quarter();
        }
    }
    assert_eq!(evidence.first_quarter.as_ref().unwrap().year, 1);
    let base = &evidence.baskets[0].period;
    assert_eq!(base.cells[0].net_market_demand(), Some(16));
    assert_eq!(evidence.quarters.front().unwrap().year, 13);
    assert_eq!(evidence.yearly.front().unwrap().year, 4);
}

#[test]
fn a_partial_legacy_window_cannot_establish_a_reference_basket() {
    let mut evidence = PriceEvidence::default();
    for quarter in 1..=4 {
        evidence.current = PricePeriod {
            year: 2,
            quarter,
            weeks: if quarter == 1 { 12 } else { 13 },
            ..Default::default()
        };
        evidence.close_quarter();
    }
    assert!(evidence.first_quarter.is_none() && evidence.baskets.is_empty());
    assert_eq!(evidence.yearly[0].weeks, 51);
    assert!(PriceEvidence::default().valid_for(None, 0));
}

#[test]
fn saved_baskets_start_in_year_two_and_rise_with_their_periods() {
    let markets = MarketStore::new(1, 0, 0);
    let mut evidence = PriceEvidence::default();
    let basket = |year| BasketYear {
        year,
        period: PricePeriod {
            year,
            weeks: WEEKS_PER_YEAR as u32,
            ..Default::default()
        },
        link: BTreeMap::new(),
    };
    for years in [[2, 5, 8], [3, 5, 8], [2, 5, 5], [2, 8, 5]] {
        evidence.baskets = years.map(basket).into();
        assert_eq!(evidence.valid_for(Some(&markets), 1), years == [2, 5, 8]);
    }
    evidence.baskets = vec![basket(2), basket(5)];
    evidence.baskets[1].period.year = 4;
    assert!(!evidence.valid_for(Some(&markets), 1));
    evidence.baskets[1].period.year = 5;
    evidence.baskets[1].link.insert(Scope::Continent(1), 10_000);
    assert!(!evidence.valid_for(Some(&markets), 1));
    evidence.baskets[1].link.clear();
    evidence.baskets[1].link.insert(Scope::World, -1);
    assert!(!evidence.valid_for(Some(&markets), 1));
}

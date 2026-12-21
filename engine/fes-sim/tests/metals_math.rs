//! Plan 4m Tasks 1 and 3: the pure integer rules of mining quotas (spec G3 to G5) and of the mint's
//! purchases (U2a, P1 to P3a).
use fes_sim::economy::metals_math::{
    bid_units, crown_shares_of, fine_mils, mine_share, part_year_share, preempt_price,
    preempt_units, right_fee, step_quota, unit_par, weekly_cap,
};

fn q(quota: i64, capacity: i64, price: i64) -> i64 {
    step_quota(quota, capacity, price * 52, 52, 100, 100, 800, 300)
}

#[test]
fn quota_rises_when_metal_is_dear() {
    assert_eq!(q(1000, 2000, 110), 1100);
}
#[test]
fn quota_falls_when_metal_is_cheap() {
    assert_eq!(q(1000, 2000, 75), 900);
}
#[test]
fn quota_holds_between_the_marks() {
    for price in [80, 90, 100] {
        assert_eq!(q(1000, 2000, price), 1000);
    }
}
#[test]
fn quota_stays_within_capacity() {
    assert_eq!(q(1950, 2000, 110), 2000);
    assert_eq!(q(620, 2000, 75), 600);
    assert_eq!(q(500, 0, 110), 0);
}
#[test]
fn quota_without_a_price_holds() {
    assert_eq!(step_quota(1000, 2000, 0, 0, 100, 100, 800, 300), 1000);
    assert_eq!(step_quota(1000, 600, 0, 0, 100, 100, 800, 300), 600);
}
#[test]
fn shares_follow_capacity() {
    assert_eq!(mine_share(1000, &[900, 300]), vec![750, 250]);
    assert_eq!(mine_share(10, &[10, 10, 10]), vec![4, 3, 3]);
    assert_eq!(mine_share(900, &[300, 100]), vec![300, 100]); // the quota is above what the mines can dig
    assert_eq!(mine_share(500, &[]), Vec::<i64>::new());
}
#[test]
fn weekly_cap_spreads_the_remainder() {
    assert_eq!(weekly_cap(105, 52, 0), 3);
    assert_eq!(weekly_cap(105, 52, 1), 2);
    assert_eq!(weekly_cap(51, 52, 50), 1);
    assert_eq!(weekly_cap(51, 52, 51), 0);
}
#[test]
fn part_year_cap_divides_by_the_weeks_left() {
    assert_eq!(weekly_cap(260, 26, 0), 10);
    assert_eq!(weekly_cap(260, 26, 25), 10);
    assert_eq!(weekly_cap(260, 26, 26), 0);
    assert_eq!(weekly_cap(265, 26, 4), 11);
    assert_eq!(weekly_cap(265, 26, 5), 10);
    assert_eq!((0..26).map(|w| weekly_cap(265, 26, w)).sum::<i64>(), 265);
}
#[test]
fn part_year_share_examples() {
    assert_eq!(part_year_share(520, 1040, 1040, 26), 260);
    assert_eq!(part_year_share(520, 520, 1040, 26), 130);
    assert_eq!(part_year_share(520, 0, 0, 26), 260);
}
#[test]
fn fee_examples() {
    assert_eq!(right_fee(1000, 100, 800, 100), 8000);
    assert_eq!(right_fee(0, 100, 800, 100), 0);
}

// Edge cases that follow the spec.
#[test]
fn shares_sum_to_the_lesser_of_quota_and_capacity() {
    let caps = [7, 0, 13, 5, 5];
    for quota in [0, 1, 9, 29, 30, 100] {
        let s = mine_share(quota, &caps);
        assert_eq!(s.iter().sum::<i64>(), quota.min(30));
        assert!(s.iter().zip(caps).all(|(a, c)| *a <= c));
    }
    assert_eq!(mine_share(100, &[0, 0]), vec![0, 0]);
}
#[test]
fn remainder_goes_to_the_largest_capacity_first() {
    // total 4 over [1, 3, 3]: floors 0, 1, 1 (sum 2); the two spare units go to the two largest, lowest index first.
    assert_eq!(mine_share(4, &[1, 3, 3]), vec![0, 2, 2]);
}
#[test]
fn weekly_cap_is_zero_outside_the_share_weeks() {
    assert_eq!(weekly_cap(100, 52, -1), 0);
    assert_eq!(weekly_cap(100, 0, 0), 0);
    assert_eq!(weekly_cap(0, 52, 3), 0);
}
#[test]
fn part_year_share_handles_zero_weeks_and_big_numbers() {
    assert_eq!(part_year_share(520, 1040, 1040, 0), 0);
    assert_eq!(
        part_year_share(i64::MAX / 4, 1_000_000_000, 1_000_000_000, 52),
        i64::MAX / 4
    );
}

const MAX: i64 = i64::MAX;

#[test]
fn step_quota_is_exact_at_the_i64_edge() {
    // dear: delta = 2 * MAX is no longer narrowed to -2; the result is held at capacity
    assert_eq!(step_quota(MAX, MAX, 1, 1, 0, 2000, 800, 300), MAX);
    // cheap: quota falls far below zero and is held at the floor capacity * 300 / 1000
    assert_eq!(
        step_quota(MAX, MAX, 0, 1, MAX, 2000, 1000, 300),
        2_767_011_611_056_432_742
    );
    // a lower bound beyond i64 is held at capacity, not narrowed
    assert_eq!(step_quota(5, MAX, 0, 0, 100, 100, 800, MAX), MAX);
}
#[test]
fn step_quota_compares_without_overflow() {
    // par x weeks x low is beyond i128: cheap when positive, not cheap when negative
    assert_eq!(step_quota(1000, 2000, 0, MAX, MAX, 100, MAX, 300), 900);
    assert_eq!(
        step_quota(1000, 2000, 0, MAX, MAX, 100, i64::MIN, 300),
        1000
    );
}
#[test]
fn part_year_share_is_exact_with_a_huge_product() {
    assert_eq!(part_year_share(MAX, MAX, MAX, 52), MAX);
    assert_eq!(
        part_year_share(MAX, MAX, MAX, 26),
        4_611_686_018_427_387_903
    );
    assert_eq!(part_year_share(MAX, MAX, 1, 52), MAX); // saturates only past i64
}
#[test]
fn right_fee_does_not_overflow() {
    assert_eq!(right_fee(MAX, 1000, 1000, 1), MAX);
    assert_eq!(right_fee(MAX, MAX, MAX, MAX), MAX);
    assert_eq!(right_fee(MAX, MAX, MAX, -1_000_000), i64::MIN);
    assert_eq!(right_fee(MAX, MAX, -MAX, -MAX), MAX);
    assert_eq!(right_fee(MAX, MAX, MAX, 0), 0);
}
#[test]
fn a_units_par_follows_its_grade() {
    assert_eq!(unit_par(100, 1000), 100);
    assert_eq!(unit_par(100, 1800), 180);
    assert_eq!(unit_par(80, 600), 48);
    assert_eq!(fine_mils(3, 1800), 5400);
}
#[test]
fn pre_emption_price_is_four_fifths_of_the_units_par() {
    assert_eq!(preempt_price(100, 1000, 800), 80);
    assert_eq!(preempt_price(80, 1000, 800), 64);
    assert_eq!(preempt_price(100, 1800, 800), 144);
    assert_eq!(preempt_price(80, 600, 800), 38);
}
#[test]
fn crown_takes_what_it_needs_and_can_pay() {
    assert_eq!(preempt_units(40, 80, 3000, 100, 10_000), 30); // the gap binds
    assert_eq!(preempt_units(40, 80, 3000, 100, 800), 10); // the wallet binds
    assert_eq!(preempt_units(5, 80, 3000, 100, 10_000), 5); // the offer binds
    assert_eq!(preempt_units(40, 144, 3000, 180, 10_000), 16); // high grade: fewer units fill the gap
    assert_eq!(preempt_units(40, 80, 0, 100, 10_000), 0);
    assert_eq!(preempt_units(40, 80, 3000, 100, 0), 0);
    assert_eq!(preempt_units(40, 0, 3000, 100, 800), 0); // metal worth nothing is not taken
    assert_eq!(preempt_units(40, 80, -5, 100, -5), 0);
}
#[test]
fn bid_examples() {
    assert_eq!(bid_units(50, 90, 95, 2000, 100, 900), 10);
    assert_eq!(bid_units(50, 90, 95, 2000, 100, 100_000), 20);
    assert_eq!(bid_units(3, 90, 95, 2000, 100, 100_000), 3);
    assert_eq!(bid_units(50, 96, 95, 2000, 100, 100_000), 0);
    assert_eq!(bid_units(50, 80, 80, MAX, 100, 1000), 12); // the standing bid pays its posted 80
}

/// Mines of solith (par 100, pre-emption price 80) with these allowances.
fn solith_shares(gap: i64, spendable: i64, allowances: &[i64]) -> Vec<i64> {
    let mines: Vec<_> = allowances.iter().map(|&a| (a, 100, 80)).collect();
    crown_shares_of(gap, spendable, &mines)
}

#[test]
fn crowns_need_is_split_by_allowance() {
    assert_eq!(solith_shares(2000, 1_000_000, &[50]), [20]);
    // Rounded up, so that the gap can close.
    assert_eq!(solith_shares(2001, 1_000_000, &[50]), [21]);
    // The wallet pays for 10 units.
    assert_eq!(solith_shares(2000, 800, &[50]), [10]);
    // In proportion, the remainder one by one from the first mine that may dig.
    assert_eq!(solith_shares(1000, 1_000_000, &[30, 10]), [8, 2]);
    assert_eq!(
        solith_shares(1000, 1_000_000, &[0, 20, 20, 20]),
        [0, 4, 3, 3]
    );
    // Never over the allowance.
    assert_eq!(solith_shares(1_000_000, 1_000_000, &[30, 10]), [30, 10]);
    assert_eq!(solith_shares(i64::MAX, i64::MAX, &[30, 10]), [30, 10]);
    assert_eq!(solith_shares(0, 1_000_000, &[30]), [0]);
    assert_eq!(solith_shares(1000, 0, &[30]), [0]);
    assert_eq!(solith_shares(1000, 1000, &[0]), [0]);
    // Solith and argen: 5 and 5 units are worth 900 at par.
    let mines = [(20, 100, 80), (20, 80, 64)];
    assert_eq!(crown_shares_of(900, 1_000_000, &mines), [5, 5]);
}
use fes_sim::economy::metals_math::{content_mils, cut_to_metal, melt_yield, piece_bid};
#[test]
fn a_piece_holds_two_units_at_the_mid_grade() {
    assert_eq!(content_mils(6, 3, 1000), 2000);
    assert_eq!(content_mils(8, 4, 1000), 2000);
    assert_eq!(content_mils(6, 3, 1800), 3600);
    assert_eq!(content_mils(8, 4, 600), 1200);
    assert_eq!(content_mils(1, 1, 1800), 1800);
}
#[test]
fn melting_loses_a_tenth() {
    assert_eq!(melt_yield(10, 2000, 900), 18_000);
    assert_eq!(melt_yield(1, 2000, 900), 1800);
    assert_eq!(melt_yield(3, 2000, 900), 5400);
    assert_eq!(melt_yield(1, 3600, 900), 3240);
    assert_eq!(melt_yield(0, 2000, 900), 0);
}
#[test]
fn melting_gives_back_less_than_the_smith_took() {
    assert!(melt_yield(12, 2000, 900) < 24 * 1000);
    assert!(melt_yield(16, 2000, 900) < 40 * 1000);
}
#[test]
fn a_piece_is_worth_its_metal_to_a_mint() {
    assert_eq!(piece_bid(2000, 100, 900, 800), 144); // jewellery, standing bid
    assert_eq!(piece_bid(2000, 80, 900, 800), 115); // plate, standing bid
    assert_eq!(piece_bid(2000, 80, 900, 950), 136); // plate, a mint that is short
    assert_eq!(piece_bid(3600, 100, 900, 800), 259);
}
#[test]
fn cut_highest_last_on_ties() {
    let mut lines = [(1200, 1), (2000, 2), (2000, 1)];
    cut_to_metal(5200, &mut lines);
    assert_eq!(lines, [(1200, 1), (2000, 2), (2000, 0)]);
}

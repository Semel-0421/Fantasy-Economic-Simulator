//! Pure rules of package C1b Task 1: expected receipts, the pledge, the service of a year, the
//! room, the debt ratio, the tax cover and the split of a shortfall.
use fes_sim::economy::fiscal_math::{
    debt_ratio, expected_receipts, first_estimate, largest_face, pledge_cap, pledge_part,
    service_year, share_shortfall, tax_cover,
};

const FACES: [i64; 6] = [1, 100, 3700, 104_000, 520_000, 100_000_000];
const RATES: [i64; 3] = [0, 40, 140];

fn accrual(rate: i64) -> impl Fn(i64) -> i64 {
    move |face| face * rate / 1000 / 52
}

#[test]
fn first_estimate_is_four_quarters() {
    assert_eq!(first_estimate(250), 1000);
    assert_eq!(first_estimate(-5), 0);
}

#[test]
fn expectation_is_adaptive() {
    assert_eq!(expected_receipts(1000, 2000, 500), 1500);
    assert_eq!(expected_receipts(1000, 2000, 1000), 1000);
    assert_eq!(expected_receipts(1000, 2000, 0), 2000);
    assert_eq!(expected_receipts(1000, -300, 500), 500);
}

#[test]
fn pledge_cap_is_a_quarter_of_e() {
    assert_eq!(pledge_cap(4000, 250), 1000);
    assert_eq!(pledge_cap(0, 250), 0);
}

#[test]
fn service_year_sums_interest_and_parts() {
    let (s, left) = service_year(104_000, 1040, |_| 0);
    assert_eq!((s, left), (5200, 98_800));
    assert_eq!(service_year(0, 1040, |f| f).0, 0);
}

#[test]
fn a_later_year_is_never_larger() {
    for face in FACES {
        for rate in RATES {
            let (y1, left) = service_year(face, 1040, accrual(rate));
            let (y2, _) = service_year(left, 1040, accrual(rate));
            assert!(y2 <= y1, "face {face} rate {rate}: {y2} > {y1}");
        }
    }
}

#[test]
fn service_grows_with_the_face() {
    for face in FACES {
        for rate in RATES {
            let more = service_year(face + 1, 1040, accrual(rate)).0;
            assert!(more >= service_year(face, 1040, accrual(rate)).0);
        }
    }
}

#[test]
fn largest_face_fits_and_one_more_does_not() {
    for rate in RATES {
        let service = |x: i64| service_year(50_000 + x, 1040, accrual(rate)).0;
        for cap in (0..=200_000).step_by(9700) {
            let f = largest_face(cap, cap * 1040, service);
            assert!(service(f) <= cap || f == 0, "cap {cap} rate {rate}");
            assert!(service(f + 1) > cap, "cap {cap} rate {rate} face {f}");
        }
    }
}

#[test]
fn largest_face_searches_the_whole_range() {
    assert_eq!(largest_face(100, i64::MAX, |x| x), 100);
    assert_eq!(largest_face(i64::MAX, i64::MAX, |x| x), i64::MAX);
}

#[test]
fn largest_face_is_zero_when_already_over() {
    assert_eq!(largest_face(10, 10_400, |x| 11 + x), 0);
}

#[test]
fn zero_cases_of_the_ratio() {
    assert_eq!(debt_ratio(0, 0, 250), 0);
    assert_eq!(debt_ratio(0, 4000, 250), 0);
    assert_eq!(debt_ratio(1, 0, 250), 1000);
    assert_eq!(debt_ratio(500, 4000, 250), 500);
    assert_eq!(debt_ratio(5000, 4000, 250), 1000);
    assert_eq!(debt_ratio(1, 4000, 0), 1000);
}

#[test]
fn tax_cover_is_shown_only_with_debt() {
    assert_eq!(tax_cover(0, 4000, 250), None);
    assert_eq!(tax_cover(500, 4000, 250), Some(2000));
    assert_eq!(tax_cover(500, 0, 250), Some(0));
}

#[test]
fn pledge_takes_its_share_and_carries_the_rest() {
    assert_eq!(pledge_part(0, 10, 250, 0, 1_000), (2, 0, 500)); // 2.5 coins: 2 now, half carried
    assert_eq!(pledge_part(0, 10, 250, 500, 1_000), (3, 0, 0));
    assert_eq!(pledge_part(0, 1000, 250, 0, 100), (100, 0, 0)); // the fund needs only 100
    assert_eq!(pledge_part(0, 1000, 250, 0, 0), (0, 0, 0)); // no debt: nothing set aside
    assert_eq!(pledge_part(0, -40, 250, 7, 1_000), (0, -40, 7)); // a refund week
    assert_eq!(pledge_part(-40, 100, 250, 0, 1_000), (15, 0, 0)); // the refund is netted first
}

#[test]
fn a_shortfall_is_shared_in_proportion() {
    assert_eq!(share_shortfall(&[30, 20, 10], 30), vec![15, 10, 5]);
    assert_eq!(share_shortfall(&[5, 3], 100), vec![5, 3]); // enough: each is paid in full
    assert_eq!(share_shortfall(&[1, 1, 1], 2), vec![1, 1, 0]); // equal remainders: lower rows first
    assert_eq!(share_shortfall(&[10, 10, 1], 2), vec![1, 1, 0]); // 20/21 and 20/21 beat 2/21
    assert_eq!(share_shortfall(&[0, 7], 3), vec![0, 3]);
    assert_eq!(share_shortfall(&[4, 4], 0), vec![0, 0]);
    assert_eq!(share_shortfall(&[0, 0], 5), vec![0, 0]); // nothing owed: no division by zero
    assert!(share_shortfall(&[], 5).is_empty());
}

#[test]
fn shares_never_exceed_what_is_owed_and_use_every_coin() {
    let grid: [&[i64]; 5] = [
        &[3, 1, 4],
        &[10, 0, 7, 2],
        &[1, 1, 1, 1, 1],
        &[1_000_000, 3, 77, 0, 12, 5],
        &[i64::MAX / 8, i64::MAX / 8, 9],
    ];
    for owed in grid {
        let total: i64 = owed.iter().sum();
        let tries: Vec<i64> = if total > 1000 {
            vec![0, 1, total / 3, total - 1, total, total + 3]
        } else {
            (0..=total + 3).collect()
        };
        for available in tries {
            let parts = share_shortfall(owed, available);
            assert_eq!(parts.len(), owed.len());
            assert!(parts.iter().zip(owed).all(|(p, o)| (0..=*o).contains(p)));
            assert_eq!(
                parts.iter().sum::<i64>(),
                available.min(total),
                "{owed:?} {available}"
            );
        }
    }
}

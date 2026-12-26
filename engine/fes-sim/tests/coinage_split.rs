use fes_sim::economy::coinage_split::{
    bullion_target, metal_for, split_by_remainder, split_room, start_bullion,
};

#[test]
fn split_follows_weights_when_no_cap_binds() {
    assert_eq!(split_room(100, &[60, 40], &[60, 40]), vec![60, 40]);
}
#[test]
fn freed_room_goes_to_the_uncapped() {
    assert_eq!(split_room(100, &[90, 10], &[30, 100]), vec![30, 70]);
}
#[test]
fn remainder_goes_to_largest_weight_lowest_id() {
    assert_eq!(split_room(10, &[1, 1, 1], &[9, 9, 9]), vec![4, 3, 3]);
}
#[test]
fn zero_weights_get_nothing() {
    assert_eq!(split_room(10, &[0, 0, 0], &[5, 5, 5]), vec![0, 0, 0]);
}
#[test]
fn room_beyond_all_caps_is_left() {
    assert_eq!(split_room(100, &[1, 1], &[10, 20]), vec![10, 20]);
}
#[test]
fn single_entry_is_capped() {
    assert_eq!(split_room(50, &[20], &[20]), vec![20]);
}
#[test]
fn solith_only_cannot_make_odd_coins() {
    assert_eq!(metal_for(70, 5, 0, 100, 80), (0, 0));
}
#[test]
fn argen_covers_a_small_share() {
    assert_eq!(metal_for(270, 5, 100, 100, 80), (0, 3));
}
#[test]
fn both_metals_in_the_proportion_held() {
    assert_eq!(metal_for(2500, 20, 10, 100, 80), (17, 10));
}
#[test]
fn argen_running_out_leaves_the_rest() {
    assert_eq!(metal_for(890, 5, 5, 100, 80), (4, 5));
}
#[test]
fn solith_fills_what_argen_cannot() {
    assert_eq!(metal_for(95, 5, 1, 10, 80), (5, 0));
} // pars 10 and 80 only to reach the last step of C3
#[test]
fn share_over_the_bullion_takes_all_of_it() {
    assert_eq!(metal_for(9000, 20, 3, 100, 80), (20, 3));
}
#[test]
fn bullion_target_example() {
    assert_eq!(bullion_target(5_000_000, 30, 5, 1500), 45_000);
    assert_eq!(bullion_target(1_000_001, 30, 7, 1500), 6_428);
    assert_eq!(bullion_target(5_000_000, 30, 0, 1500), 0);
}
#[test]
fn start_bullion_is_half_in_each_metal() {
    assert_eq!(start_bullion(45_000, 100, 80), (225, 281));
}

// Edge cases that follow the spec (C1, C2a, C4, M2).
#[test]
fn no_room_gives_nothing() {
    assert_eq!(split_room(0, &[5, 5], &[9, 9]), vec![0, 0]);
    assert_eq!(split_room(-3, &[5], &[9]), vec![0]);
}
#[test]
fn empty_input_gives_empty_split() {
    assert_eq!(split_room(10, &[], &[]), Vec::<i64>::new());
}
#[test]
fn zero_cap_gets_nothing_and_frees_the_room() {
    assert_eq!(split_room(10, &[1, 1], &[0, 20]), vec![0, 10]);
}
#[test]
fn remainder_prefers_the_larger_weight() {
    assert_eq!(split_room(5, &[1, 2], &[9, 9]), vec![1, 4]);
}
#[test]
fn split_never_overflows_on_huge_room() {
    let s = split_room(i64::MAX, &[i64::MAX, i64::MAX], &[i64::MAX, i64::MAX]);
    assert!(s.iter().map(|&x| x as i128).sum::<i128>() <= i64::MAX as i128);
}
#[test]
fn nothing_held_strikes_nothing() {
    assert_eq!(metal_for(500, 0, 0, 100, 80), (0, 0));
}
#[test]
fn metal_never_exceeds_the_share() {
    for share in 0..400 {
        let (s, a) = metal_for(share, 7, 6, 100, 80);
        assert!(s * 100 + a * 80 <= share, "share {share}");
    }
}
#[test]
fn bullion_target_survives_huge_inputs() {
    assert_eq!(bullion_target(i64::MAX, i64::MAX, 1, i64::MAX), i64::MAX);
}
#[test]
fn start_bullion_rounds_down_whole_units() {
    assert_eq!(start_bullion(399, 100, 80), (1, 2));
    assert_eq!(start_bullion(0, 100, 80), (0, 0));
}
#[test]
fn metal_for_does_not_overflow_on_extreme_inputs() {
    assert_eq!(metal_for(i64::MAX, i64::MAX, 0, i64::MAX, i64::MAX), (1, 0));
    assert_eq!(
        metal_for(i64::MAX, i64::MAX, i64::MAX, i64::MAX, i64::MAX),
        (0, 1)
    );
}
#[test]
fn bullion_target_is_exact_when_the_numerator_overflows() {
    // 3 * M * M / (1_000_000 * M) = floor(3 * M / 1_000_000)
    assert_eq!(
        bullion_target(3, i64::MAX, i64::MAX, i64::MAX),
        27_670_116_110_564
    );
    assert_eq!(
        bullion_target(i64::MAX, i64::MAX, i64::MAX, 1),
        9_223_372_036_854
    );
}

#[test]
fn one_unit_goes_to_the_largest_remainder() {
    assert_eq!(split_by_remainder(1, &[3, 5, 4], &[3, 5, 4]), [0, 1, 0]);
    assert_eq!(split_by_remainder(7, &[3, 3, 3], &[3, 3, 3]), [3, 2, 2]);
    // 5 * 2 / 9 = 1 rest 1, 5 * 7 / 9 = 3 rest 8: not the first entry, the larger remainder.
    assert_eq!(split_by_remainder(5, &[2, 7], &[2, 7]), [1, 4]);
}

#[test]
fn equal_remainders_go_by_the_order_of_the_entries() {
    assert_eq!(split_by_remainder(2, &[4, 4, 4], &[4, 4, 4]), [1, 1, 0]);
    // The remainder decides, not the size: 1 of 6 and 5 of 6 at an amount of 3 tie at a half.
    assert_eq!(split_by_remainder(3, &[1, 5], &[1, 5]), [1, 2]);
}

#[test]
fn a_part_short_of_coins_gives_its_units_to_the_others_up_to_their_offers() {
    assert_eq!(split_by_remainder(9, &[6, 6, 6], &[1, 6, 6]), [1, 4, 4]);
    assert_eq!(split_by_remainder(15, &[6, 6, 6], &[1, 6, 6]), [1, 6, 6]);
    assert_eq!(split_by_remainder(5, &[6, 6], &[0, 6]), [0, 5]);
    // The first cap binds, then the second, then a unit is left over.
    let parts = split_by_remainder(10, &[10, 5, 2, 2], &[1, 4, 10, 10]);
    assert_eq!(parts, [1, 4, 3, 2]);
}

#[test]
fn nothing_is_split_over_no_one() {
    assert!(split_by_remainder(5, &[], &[]).is_empty());
    assert_eq!(split_by_remainder(5, &[0, 0], &[3, 3]), [0, 0]);
}

#[test]
fn the_parts_sum_to_what_is_wanted_and_payable() {
    let sizes = 0..=4i64;
    for (a, b, c) in sizes
        .clone()
        .flat_map(|a| (0..=4).flat_map(move |b| (0..=4).map(move |c| (a, b, c))))
    {
        for coins in sizes.clone() {
            let (offers, caps) = ([a, b, c], [a.min(coins), b, c]);
            for want in 0..=13 {
                let parts = split_by_remainder(want, &offers, &caps);
                let case = format!("{want} over {offers:?} capped {caps:?}: {parts:?}");
                assert_eq!(
                    parts.iter().sum::<i64>(),
                    want.min(caps.iter().sum()),
                    "{case}"
                );
                assert!(
                    parts.iter().zip(caps).all(|(&p, cap)| 0 <= p && p <= cap),
                    "{case}"
                );
            }
        }
    }
}

#[test]
fn a_split_of_wide_amounts_does_not_overflow() {
    let (max, wide) = (i64::MAX, i64::MAX / 3);
    assert_eq!(
        split_by_remainder(max, &[max; 3], &[max; 3]),
        [wide + 1, wide, wide]
    );
    assert_eq!(
        split_by_remainder(max, &[1, max], &[max, max]),
        [1, max - 1]
    );
    let parts = split_by_remainder(i64::MAX - 1, &[wide; 3], &[wide; 3]);
    assert_eq!(
        parts.iter().map(|&p| p as i128).sum::<i128>(),
        3 * (wide as i128)
    );
}

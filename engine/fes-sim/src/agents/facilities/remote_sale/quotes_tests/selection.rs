use super::*;
#[test]
fn thirteen_weeks_reach_every_group_once_in_each_mode() {
    for mode in [1, 2] {
        let groups: BTreeSet<_> = (0..13).map(|week| week_group(mode, week)).collect();
        assert_eq!(groups, (0..13).collect());
    }
    assert!((0..13).all(|week| week_group(1, week) != week_group(2, week)));
}

#[test]
fn consecutive_lot_numbers_spread_over_the_groups() {
    let mut counts = [0; 13];
    for sequence in 0..13_000u64 {
        counts[group_of(sequence) as usize] += 1;
    }
    assert!(
        counts.iter().all(|n| (850..=1_150).contains(n)),
        "{counts:?}"
    );
}

pub(super) const GROUPS: u64 = 13;
pub(super) fn group_of(sequence: u64) -> u64 {
    fes_core::det::det_hash::mix(sequence) % GROUPS
}
pub(super) fn week_group(mode: i32, index: i32) -> u64 {
    (index as u64 + if mode == 2 { 6 } else { 0 }) % GROUPS
}

pub(super) fn tied(c: &Comparison<'_>, best: &Choice) -> bool {
    let mut count = 0;
    for &row in &c.rows.automated {
        if payroll_employer(&c.ctx.world, row) != Some(c.lot.group) {
            continue;
        }
        for destination in c.destinations() {
            let Some((hire, receipt)) = c.direct(row, destination, true) else {
                continue;
            };
            count += usize::from(receipt.net_of(c.local(hire.load.units)) == best.gain);
            if count == 2 {
                return true;
            }
        }
    }
    false
}

pub(super) fn boundary_lots(
    ctx: &mut SimContext,
    lots: &[FacilityLot],
    inputs: &QuoteInputs,
    retail: &FacilityRetailQuotes,
) -> BTreeSet<u64> {
    let mut sorted = lots.to_vec();
    sorted.sort_by_key(|lot| lot.fill.sequence);
    let mut counts = [0; 8];
    let mut selected = BTreeSet::new();
    for lot in sorted {
        let hit = lot.with_staged(ctx, lot.fill, |ctx| {
            classes(ctx, lot, inputs, retail, &counts)
        });
        for (n, yes) in counts.iter_mut().zip(hit) {
            if yes && *n < 8 {
                *n += 1;
                selected.insert(lot.fill.sequence);
            }
        }
    }
    selected
}

fn classes(
    ctx: &SimContext,
    lot: FacilityLot,
    inputs: &QuoteInputs,
    retail: &FacilityRetailQuotes,
    counts: &[usize; 8],
) -> [bool; 8] {
    let best = best_sale(
        ctx,
        lot,
        retail,
        Some(inputs),
        Some(&QuoteScratch::default()),
    );
    let class = match best.as_ref().map(|b| &b.method) {
        None => 0,
        Some(Method::Direct { .. }) => 1,
        Some(Method::Outside(_)) => 2,
        Some(Method::Agency(_)) => 3,
        Some(Method::Wholesale(_)) => 4,
    };
    let mut hit = [false; 8];
    hit[class] = true;
    if let Some(c) = Comparison::new(ctx, lot, false, retail, Some(inputs), None) {
        hit[5] = c.destinations().next().is_none();
        hit[6] = counts[6] < 8
            && c.destinations().any(|d| {
                let load = c.load(d, lot.fill.units).unwrap();
                c.rows.service.iter().any(|&(row, _)| {
                    facility_carriage_room(ctx, load, row, c.inputs) < lot.fill.units
                })
            });
        hit[7] = counts[7] < 8 && best.as_ref().is_some_and(|b| tied(&c, b));
    }
    hit
}

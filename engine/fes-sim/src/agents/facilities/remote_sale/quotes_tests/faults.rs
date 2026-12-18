use super::*;

#[derive(Default)]
struct Score {
    affected: Vec<(i32, u64)>,
    selected: usize,
    structural: Option<i32>,
    first: Option<i32>,
}

fn score(
    ctx: &mut SimContext,
    stock: &[FacilityLot],
    correct: &Side<'_>,
    bad: &QuoteInputs,
    result: &mut Score,
) {
    let week = ctx.turn();
    let wrong = Side::new(Some(bad));
    if compare_rows(ctx, correct.inputs, wrong.inputs).is_err() {
        result.structural.get_or_insert(week);
    }
    let boundary = boundary_lots(ctx, stock, bad, &wrong.retail);
    for &lot in stock {
        if compare_lot(ctx, lot, correct, &wrong).is_err() {
            let seq = lot.fill.sequence;
            result.affected.push((week, seq));
            if boundary.contains(&seq) || group_of(seq) == week_group(2, week - 39) {
                result.selected += 1;
                result.first.get_or_insert(week);
            }
        }
    }
}

#[test]
#[ignore = "long gate: fault detection of the quote rotation"]
fn rotation_catches_the_faults_that_the_full_check_catches() {
    let mut sim = world_at(2, 39);
    let mut scores = BTreeMap::<&str, Score>::new();
    let mut changed = BTreeMap::new();
    // Freeze the last pre-opening rates. The following 13 scored weeks are exactly the exhaustive window.
    let initial = CarriageQuoteInputs::initial_rates(world_at(2, 38).context_mut());
    for _ in 0..13 {
        let ctx = sim.context_mut();
        let stock = lots(ctx);
        let inputs = QuoteInputs::new(ctx);
        let correct = Side::new(Some(&inputs));
        for fault in [
            "active",
            "agencies",
            "reserved",
            "pending",
            "service",
            "automated",
        ] {
            let mut bad = QuoteInputs::new(ctx);
            inject(&mut bad, fault);
            score(
                ctx,
                &stock,
                &correct,
                &bad,
                scores.entry(fault).or_default(),
            );
        }
        // Only the correct side's lazy cache identifies actually quoted groups.
        for (group, value) in inputs.carriage.quoted_rates() {
            if let Some(&old) = initial.get(&group).filter(|&&old| old != value) {
                changed.insert(group, old);
            }
        }
        sim.step().unwrap();
    }
    // Replay the quarter so the same carrier is stale throughout.
    if let Some((&group, &old)) = changed.first_key_value() {
        println!("stale group {group}, first rate {old:?}");
        let mut sim = world_at(2, 39);
        for _ in 0..13 {
            let ctx = sim.context_mut();
            let inputs = QuoteInputs::new(ctx);
            let mut bad = QuoteInputs::new(ctx);
            bad.carriage.set_rate_for_test(group, old);
            let stock = lots(ctx);
            score(
                ctx,
                &stock,
                &Side::new(Some(&inputs)),
                &bad,
                scores.entry("utilisation").or_default(),
            );
            sim.step().unwrap();
        }
    }
    verify(scores, !changed.is_empty());
}
fn verify(scores: BTreeMap<&str, Score>, has_stale: bool) {
    for (name, s) in &scores {
        println!(
            "{name}: affected {}, selected {}, first selected {:?}, first structural {:?}",
            s.affected.len(),
            s.selected,
            s.first,
            s.structural
        );
        if s.selected == 0 && !s.affected.is_empty() {
            println!("missed {:?}", s.affected);
        }
    }
    assert!(has_stale, "no quoted group changed utilisation");
    for name in ["service", "automated"] {
        assert!(scores[name].structural.is_some(), "{name}");
    }
    for (name, s) in &scores {
        assert!(
            s.affected.is_empty() || s.selected > 0,
            "rotation missed {name}"
        );
    }
    assert!(
        scores.values().filter(|s| !s.affected.is_empty()).count() >= 5,
        "fewer than five faults changed a lot"
    );
}

fn inject(bad: &mut QuoteInputs, fault: &str) {
    match fault {
        "service" => {
            bad.markets
                .iter_mut()
                .find(|m| !m.service.is_empty())
                .unwrap()
                .service
                .pop();
        }
        "automated" => {
            for m in &mut bad.markets {
                m.automated.reverse();
            }
        }
        _ => bad.carriage.clear_for_test(fault),
    }
}

use fes_save::read_save_borrowed;
use fes_sim::{
    testing::{carry_difference, cut_is_empty, refreshed_values},
    Simulation, TurnReport,
};

#[derive(Debug)]
pub struct Difference {
    pub turn: i32,
    pub what: String,
}

fn sections(original: &Simulation, copy: &Simulation) -> Result<(), Difference> {
    let a = original.save();
    let b = copy.save();
    let (ha, sa) = read_save_borrowed(&a).unwrap();
    let (hb, sb) = read_save_borrowed(&b).unwrap();
    let turn = original.turn();
    if ha != hb {
        return Err(Difference {
            turn,
            what: "header".into(),
        });
    }
    for (left, right) in sa.iter().zip(&sb) {
        if left != right {
            return Err(Difference {
                turn,
                what: left.key.clone(),
            });
        }
    }
    if sa.len() != sb.len() {
        return Err(Difference {
            turn,
            what: sa
                .get(sb.len())
                .or_else(|| sb.get(sa.len()))
                .unwrap()
                .key
                .clone(),
        });
    }
    Ok(())
}

pub fn same_future(
    original: &mut Simulation,
    copy: &mut Simulation,
    weeks: i32,
) -> Result<(), Difference> {
    let cut = original.turn();
    at_cut(original, copy)?;
    for _ in 0..weeks {
        let turn = original.turn();
        let events = original.step().unwrap();
        after_step(original, copy, cut, turn, &events)?;
    }
    Ok(())
}

/// `same_future` for several copies of one original: a copy is loaded at each cut and stepped
/// beside the original until its end, and each is compared as `same_future` compares one. The
/// original is stepped once for all cuts. An error names the cut of the copy that differed.
pub fn same_futures(
    original: &mut Simulation,
    cuts: &[(i32, i32)],
    load: impl Fn(&[u8]) -> Simulation,
) -> Result<(), (i32, Difference)> {
    for &(cut, end) in cuts {
        assert!(
            cut >= original.turn() && end >= cut,
            "cut {cut} (end {end}) must not precede turn {} and must end at or after its cut",
            original.turn()
        );
    }
    let last = cuts.iter().map(|&(_, end)| end).max().unwrap_or(0);
    let mut copies: Vec<(i32, i32, Simulation)> = Vec::new();
    loop {
        let turn = original.turn();
        for &(cut, end) in cuts.iter().filter(|&&(cut, _)| cut == turn) {
            let mut copy = load(&original.save());
            at_cut(original, &mut copy).map_err(|d| (cut, d))?;
            copies.push((cut, end, copy));
        }
        if turn >= last {
            assert_eq!(
                copies.len(),
                cuts.len(),
                "a cut was never reached before the last end"
            );
            return Ok(());
        }
        let events = original.step().unwrap();
        for (cut, _, copy) in copies.iter_mut().filter(|(_, end, _)| turn < *end) {
            after_step(original, copy, *cut, turn, &events).map_err(|d| (*cut, d))?;
        }
    }
}

fn at_cut(original: &mut Simulation, copy: &mut Simulation) -> Result<(), Difference> {
    sections(original, copy)?;
    let cut = original.turn();
    if !cut_is_empty(original) || !cut_is_empty(copy) {
        return Err(Difference {
            turn: cut,
            what: "pending work".into(),
        });
    }
    if let Some(what) = carry_difference(original, copy) {
        return Err(Difference {
            turn: cut,
            what: what.into(),
        });
    }
    compare_live(original, copy, cut)
}

/// Steps `copy` through `turn`, which the original has just stepped with `events`.
fn after_step(
    original: &mut Simulation,
    copy: &mut Simulation,
    cut: i32,
    turn: i32,
    events: &TurnReport,
) -> Result<(), Difference> {
    if *events != copy.step().unwrap() {
        return Err(Difference {
            turn,
            what: "events".into(),
        });
    }
    sections(original, copy)?;
    compare_live(original, copy, cut)
}

fn compare_live(a: &mut Simulation, b: &mut Simulation, cut: i32) -> Result<(), Difference> {
    let turn = a.turn();
    let interval = a.context().services.database.config.defense_interval_weeks;
    let ready = |v: &fes_sim::testing::LiveValue| v.written.since(cut, turn, interval);
    let mut left = refreshed_values(a).into_iter().filter(ready);
    let mut right = refreshed_values(b).into_iter().filter(ready);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ok(()),
            (Some(x), Some(y)) if x == y => {}
            (Some(v), _) | (_, Some(v)) => {
                return Err(Difference {
                    turn,
                    what: v.name.into(),
                })
            }
        }
    }
}

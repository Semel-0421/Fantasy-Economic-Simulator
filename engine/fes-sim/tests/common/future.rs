use fes_save::read_save_borrowed;
use fes_sim::{
    testing::{carry_difference, cut_is_empty, refreshed_values},
    Simulation,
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
    compare_live(original, copy, cut)?;
    for _ in 0..weeks {
        let turn = original.turn();
        if original.step().unwrap() != copy.step().unwrap() {
            return Err(Difference {
                turn,
                what: "events".into(),
            });
        }
        sections(original, copy)?;
        compare_live(original, copy, cut)?;
    }
    Ok(())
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

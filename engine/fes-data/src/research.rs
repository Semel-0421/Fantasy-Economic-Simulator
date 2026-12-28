//! `research.csv`: the tree of what a nation can find out (era change R1, R2). A node is one trade
//! in one era; it opens the methods of that era for every type of the trade.
use crate::database::GameDatabase;
use crate::defs::FacilityDef;
use crate::era_span::ERAS;
use crate::tables::missing;
use crate::{CsvTable, DataError};
use fes_core::GoodId;

pub const RESEARCH_FILE: &str = "research.csv";

/// Index into `GameDatabase::techs`.
pub type TechId = u8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tech {
    /// Category index of the goods.
    pub trade: i32,
    pub era: u8,
    pub points: i64,
    /// The nodes that must be finished first.
    pub before: Vec<TechId>,
}

/// A row as it is written; `before` holds `trade:era` parts.
struct Row {
    trade: String,
    era: u8,
    points: i64,
    before: Vec<String>,
}

impl Row {
    fn name(&self) -> String {
        format!("{}:{}", self.trade, self.era)
    }
}

fn bad(message: &str) -> DataError {
    DataError::Format(format!("{RESEARCH_FILE}: {message}"))
}

/// The nodes up to the last era held, in file order. Later rows are read, not resolved.
pub(crate) fn load(t: Option<&CsvTable>, db: &GameDatabase) -> Result<Vec<Tech>, DataError> {
    let Some(t) = t else {
        return match db.last_era() {
            1 => Ok(Vec::new()),
            _ => Err(missing(RESEARCH_FILE)),
        };
    };
    let mut rows = Vec::new();
    for r in 0..t.row_count() {
        rows.push(read(t, r)?);
    }
    rows.retain(|row| row.era <= db.last_era());
    if TechId::try_from(rows.len()).is_err() {
        return Err(bad("more nodes than a node number can name."));
    }
    (0..rows.len()).map(|i| resolve(&rows, i, db)).collect()
}

fn read(t: &CsvTable, r: usize) -> Result<Row, DataError> {
    let (era, points) = (t.get_int(r, "era")?, t.get_long(r, "points")?);
    let in_tree = u8::try_from(era).ok().filter(|e| (2..=ERAS).contains(e));
    let Some(era) = in_tree else {
        return Err(bad(&format!("row {}: era must be 2 to {ERAS}.", r + 1)));
    };
    if points < 1 {
        return Err(bad(&format!("row {}: points must be 1 or more.", r + 1)));
    }
    let before = t.get_string_or(r, "before", "")?;
    let parts = before.split('|').map(str::trim).filter(|p| !p.is_empty());
    Ok(Row {
        trade: t.get_string(r, "trade")?,
        era,
        points,
        before: parts.map(str::to_string).collect(),
    })
}

fn resolve(rows: &[Row], i: usize, db: &GameDatabase) -> Result<Tech, DataError> {
    let row = &rows[i];
    let name = row.name();
    if rows[..i].iter().any(|r| r.name() == name) {
        return Err(bad(&format!("node '{name}' is listed twice.")));
    }
    let trade = db
        .category(&row.trade)
        .ok_or_else(|| bad(&format!("unknown trade '{}'.", row.trade)))?;
    let node = |part: &String| {
        let found = rows.iter().position(|r| r.name() == *part);
        let earlier = found.filter(|&b| rows[b].era <= row.era);
        earlier.map(|b| b as TechId).ok_or_else(|| {
            bad(&format!(
                "node '{name}' waits for '{part}', which is no node of its era or before."
            ))
        })
    };
    Ok(Tech {
        trade,
        era: row.era,
        points: row.points,
        before: row.before.iter().map(node).collect::<Result<_, _>>()?,
    })
}

/// Every node opens a method, every method after the first era has its node, the nodes can be
/// finished one after the other, and what each opens first can run.
pub(crate) fn check(db: &GameDatabase) -> Result<(), DataError> {
    let mut opens = vec![false; db.techs().len()];
    for def in &db.facilities {
        for method in def.methods.iter().filter(|m| m.era > 1) {
            let node = db.tech(def, method.era).ok_or_else(|| {
                bad(&format!(
                    "no node opens the method of '{}' in era {}.",
                    def.key, method.era
                ))
            })?;
            opens[usize::from(node)] = true;
        }
    }
    all_true(db, &opens, "opens no method")?;
    all_true(
        db,
        &finished(db.techs()),
        "stands in a circle or behind one",
    )?;
    (0..db.techs().len()).try_for_each(|node| check_first_workshops(db, node))
}

/// The first workshops of a node can get what they cannot do without (R2): their inputs, and
/// their machines where they are no new type, come from the start, the node or one before it. A
/// type that only changes its method beside a new one keeps the old method until they are there.
fn check_first_workshops(db: &GameDatabase, node: usize) -> Result<(), DataError> {
    let era = db.techs()[node].era;
    let of_node = |def: &&FacilityDef| {
        def.method(era).era == era && db.tech(def, era).map(usize::from) == Some(node)
    };
    let opened = || db.facilities.iter().filter(of_node);
    let is_new = |def: &&FacilityDef| def.era == era;
    let any_new = opened().any(|def| is_new(&def));
    let machine = db.machine_need(era).filter(|_| !any_new);
    let known = known_with(db.techs(), node);
    for def in opened().filter(|def| !any_new || is_new(def)) {
        let inputs = &db.recipes[def.method(era).recipe].inputs;
        let needs = inputs.iter().map(|line| line.good);
        let mut needs = needs.chain(machine.map(|(good, _)| good));
        if let Some(good) = needs.find(|&good| !can_be_had(db, good, &known)) {
            return Err(bad(&format!(
                "node '{}' opens '{}', which needs '{}' before anybody can make it.",
                name(db, node),
                def.key,
                db.good(good).base_key
            )));
        }
    }
    Ok(())
}

/// Whether a good is made from the start or by a node that is `known`. One of the first era that
/// no type makes comes from elsewhere.
fn can_be_had(db: &GameDatabase, good: GoodId, known: &[bool]) -> bool {
    match db.first_maker(good.base_index()) {
        Some((era, maker)) => db
            .tech(maker, era)
            .is_none_or(|node| known[usize::from(node)]),
        None => db.good(good).era <= 1,
    }
}

/// The node and all that must be finished before it, directly or through others.
fn known_with(techs: &[Tech], node: usize) -> Vec<bool> {
    let mut known = vec![false; techs.len()];
    let mut open = vec![node];
    while let Some(next) = open.pop() {
        if !std::mem::replace(&mut known[next], true) {
            open.extend(techs[next].before.iter().map(|&b| usize::from(b)));
        }
    }
    known
}

fn name(db: &GameDatabase, node: usize) -> String {
    let Tech { trade, era, .. } = db.techs()[node];
    format!("{}:{era}", db.categories[trade as usize].key)
}

/// Which nodes can be finished when each waits for those before it.
fn finished(techs: &[Tech]) -> Vec<bool> {
    let mut done = vec![false; techs.len()];
    let next = |done: &[bool]| {
        let free = |t: &Tech| t.before.iter().all(|&b| done[usize::from(b)]);
        (0..techs.len()).find(|&i| !done[i] && free(&techs[i]))
    };
    while let Some(i) = next(&done) {
        done[i] = true;
    }
    done
}

fn all_true(db: &GameDatabase, nodes: &[bool], otherwise: &str) -> Result<(), DataError> {
    let Some(node) = nodes.iter().position(|ok| !ok) else {
        return Ok(());
    };
    Err(bad(&format!("node '{}' {otherwise}.", name(db, node))))
}

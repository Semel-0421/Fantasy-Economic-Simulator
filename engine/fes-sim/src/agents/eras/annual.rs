//! Workshop shares at installed capacity and royalties in the nation's own coin.
use super::{FacilityTable, GameDatabase, Research, SimContext, TradeState};
use crate::agents::columns::Elem;
use crate::agents::investment::output_scale;
use crate::agents::research::{Aim, Giver, Purse};
use crate::world::{NodeBanks, NodeTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EraYear {
    pub year: i32,
    pub nation: i32,
    pub method: u8,
    pub workshops_permille: i32,
    pub output_permille: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ResearchYear {
    pub year: i32,
    pub nation: i32,
    pub royalties_got: i64,
    pub royalties_paid: i64,
}

impl Elem for EraYear {
    const SIZE: usize = 4 * i32::SIZE + u8::SIZE;
    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        self.year.put(w);
        self.nation.put(w);
        self.method.put(w);
        self.workshops_permille.put(w);
        self.output_permille.put(w);
    }
    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        Ok(Self {
            year: i32::get(r)?,
            nation: i32::get(r)?,
            method: u8::get(r)?,
            workshops_permille: i32::get(r)?,
            output_permille: i32::get(r)?,
        })
    }
}

impl Elem for ResearchYear {
    const SIZE: usize = 2 * i32::SIZE + 2 * i64::SIZE;
    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        self.year.put(w);
        self.nation.put(w);
        self.royalties_got.put(w);
        self.royalties_paid.put(w);
    }
    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        Ok(Self {
            year: i32::get(r)?,
            nation: i32::get(r)?,
            royalties_got: i64::get(r)?,
            royalties_paid: i64::get(r)?,
        })
    }
}

/// Actual settlements needed by the annual report that a year-end balance cannot identify.
/// Only an explicitly observed week retains them. No journal, save or event schema changes.
#[derive(Clone, Copy, Debug)]
pub enum EraPosting {
    Research {
        nation: i32,
        giver: Giver,
        aim: Aim,
        paid: i64,
    },
    Royalty {
        home: i32,
        nation: i32,
        tech: u8,
        holder: Giver,
        paid: i64,
        received: i64,
        exchange_fee: i64,
    },
    EntryFee {
        nation: i32,
        tech: u8,
        holder: Giver,
        received: i64,
    },
    Machines {
        node: i32,
        good: i32,
        units: i64,
        paid: i64,
    },
    Necessities {
        node: i32,
        met: i64,
        wanted: i64,
    },
    Wish {
        cell: usize,
        units: i64,
    },
}

impl crate::world::WorldState {
    pub(crate) fn note_era(&mut self, posting: EraPosting) {
        if let Some(rows) = &mut self.era_postings {
            rows.push(posting);
        }
    }
}

impl crate::Simulation {
    /// Same pipeline as advance_week. Take the unsaved observations back on both success and error.
    pub fn observe_era_week(&mut self) -> Result<Vec<EraPosting>, crate::SimError> {
        self.ctx.world.era_postings = Some(Vec::new());
        let result = self.advance_week();
        let rows = self
            .ctx
            .world
            .era_postings
            .take()
            .expect("installed for this week");
        result.map(|_| rows)
    }
}

/// One week's capacity valued at base prices (decision 17).
pub(crate) fn base_output(db: &GameDatabase, t: &FacilityTable, f: usize) -> i64 {
    let value = t
        .recipe_of(db, f)
        .outputs
        .iter()
        .map(|line| i64::from(line.quantity) * i64::from(db.good(line.good).base_price))
        .sum();
    output_scale(t.level[f], &db.config).mul_int(value)
}

#[derive(Clone, Copy, Default)]
pub struct MethodTotal {
    pub workshops: i64,
    pub output: i128,
}

/// Active workshops and installed capacity by nation and method, before rounding to shares.
pub fn by_method(ctx: &SimContext) -> Vec<Vec<MethodTotal>> {
    let db = &ctx.services.database;
    let nations = ctx.world.get::<Research>().tree.nations() as usize;
    let methods = db.last_era() as usize;
    let t = ctx.world.get::<FacilityTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let nodes = ctx.services.get::<NodeTable>();
    let mut rows = vec![vec![MethodTotal::default(); methods]; nations];
    for f in (0..t.count()).filter(|&f| t.level[f] > 0) {
        let nation = banks.nation_of(nodes, t.node[f]);
        let Some(counts) = rows.get_mut(nation as usize) else {
            continue;
        };
        let totals = &mut counts[usize::from(t.method[f]) - 1];
        totals.workshops += 1;
        totals.output += i128::from(base_output(db, t, f));
    }
    rows
}

/// Turn 52 opens year two. File the first year's books, keyed by calendar year zero.
pub(super) fn record(ctx: &mut SimContext) {
    let year = ctx.clock().year();
    let db = &ctx.services.database;
    if db.last_era() == 1
        || ctx
            .world
            .get::<TradeState>()
            .royalties
            .last()
            .is_some_and(|r| r.year >= year)
    {
        return;
    }
    let research = ctx.world.get::<Research>();
    let nations = research.tree.nations();
    let rows = by_method(ctx);
    let royalties = (0..nations)
        .map(|nation| {
            let paid = research.rights.books.of(year - 1, Purse::Nation(nation));
            ResearchYear {
                year,
                nation,
                royalties_got: paid.got,
                royalties_paid: paid.paid,
            }
        })
        .collect::<Vec<_>>();
    let state = ctx.world.get_mut::<TradeState>();
    state.royalties.extend(royalties);
    for (nation, counts) in rows.iter().enumerate() {
        let count = counts.iter().map(|r| r.workshops).sum::<i64>().max(1);
        let output = counts.iter().map(|r| r.output).sum::<i128>().max(1);
        state
            .curve
            .extend(counts.iter().enumerate().map(|(i, r)| EraYear {
                year,
                nation: nation as i32,
                method: (i + 1) as u8,
                workshops_permille: (r.workshops * 1000 / count) as i32,
                output_permille: (r.output * 1000 / output) as i32,
            }));
    }
}

impl TradeState {
    pub(super) fn valid_years(&self, ctx: &SimContext) -> bool {
        if self.royalties.is_empty() {
            return self.curve.is_empty();
        }
        let methods = usize::from(ctx.services.database.last_era());
        let nations = ctx.world.get::<Research>().tree.nations() as usize;
        if methods <= 1
            || nations == 0
            || !self.royalties.len().is_multiple_of(nations)
            || self.royalties.len().checked_mul(methods) != Some(self.curve.len())
        {
            return false;
        }
        let mut last = 0;
        for books in self.royalties.chunks_exact(nations) {
            let year = books[0].year;
            if year <= last || year > ctx.clock().year() {
                return false;
            }
            last = year;
            if !books.iter().enumerate().all(|(i, r)| {
                r.year == year
                    && r.nation == i as i32
                    && r.royalties_got >= 0
                    && r.royalties_paid >= 0
            }) {
                return false;
            }
        }
        self.curve.iter().enumerate().all(|(i, r)| {
            let book = &self.royalties[i / methods];
            r.year == book.year
                && r.nation == book.nation
                && usize::from(r.method) == i % methods + 1
                && (0..=1000).contains(&r.workshops_permille)
                && (0..=1000).contains(&r.output_permille)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::research::RoyaltyYear;
    use crate::testing::eras::four_eras;
    use crate::world::Component;

    #[test]
    fn the_first_nation_sets_the_link_year_once() {
        let mut sim = four_eras();
        let ctx = sim.context_mut();
        let db = &ctx.services.database;
        let techs: Vec<_> = db
            .techs()
            .iter()
            .enumerate()
            .filter(|(_, tech)| tech.era == 2)
            .map(|(tech, _)| tech as u8)
            .collect();
        let needed = techs.len().div_ceil(2);
        let tree = &mut ctx.world.get_mut::<Research>().tree;
        for &tech in &techs[..needed - 1] {
            tree.finish(0, tech, 12);
        }
        assert!(!tree.entered(db, 0, 2));
        tree.finish(0, techs[needed - 1], 52);
        assert!(tree.entered(db, 0, 2));
        for &tech in &techs {
            tree.finish(1, tech, 104);
        }
        let year = 2 + db.config.eras.basket_years;
        assert!(!crate::stats::link_year(ctx, year - 1));
        assert!(crate::stats::link_year(ctx, year));
        assert!(!crate::stats::link_year(ctx, year + 1));
    }

    #[test]
    fn annual_records_save_distinct_years_and_reject_mismatched_rows() {
        let mut sim = four_eras();
        let ctx = sim.context_mut();
        for year in [0, 1] {
            let research = ctx.world.get_mut::<Research>();
            research.rights.books.book(
                year,
                Purse::Nation(0),
                RoyaltyYear::got(51 + i64::from(year)),
            );
            ctx.clock_mut().turn = (year + 1) * 52;
            record(ctx);
        }
        let state = ctx.world.get::<TradeState>();
        let mut bytes = DotNetWriter::new(Vec::new());
        state.write(&mut bytes);
        let bytes = bytes.into_inner();
        let mut saved = TradeState::at_start(&ctx.services.database);
        let mut reader = DotNetReader::new(&bytes);
        saved.read(&mut reader, 1).unwrap();
        assert_eq!(reader.remaining(), 0);
        assert_eq!(saved, *state);
        assert!(saved.valid_years(ctx));
        let got = saved
            .royalties
            .iter()
            .filter(|r| r.nation == 0)
            .map(|r| r.royalties_got);
        assert_eq!(got.collect::<Vec<_>>(), [51, 52]);
        saved.curve[0].method = 0;
        assert!(!saved.valid_years(ctx));
    }
}

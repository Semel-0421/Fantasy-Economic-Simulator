//! Lots owned by a noble, a nation or its crown (Plan 4m Task 3A, Plan 4c 8b). Only `consign_sovereign` lets one in, the
//! closed purchase forms never see one, the open forms do when the caller's `eligible` admits it,
//! and every sale leaves one row in a queue that `settle_sovereign_sales` empties.
use super::{LotBook, LotFill, MarketStore};
use crate::agents::{BankState, NobleState};
use crate::context::SimContext;
use crate::economy::fiscal::Fiscal;
use crate::economy::sovereign_sales::raw_metal;
use crate::error::SimError;
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;

/// True for `Account::Noble`, `Account::BankReserve` and `Account::CrownPurse`.
pub fn is_sovereign(owner: Account) -> bool {
    matches!(
        owner,
        Account::Noble(_) | Account::BankReserve(_) | Account::CrownPurse(_)
    )
}

/// Lots sold first: the households' and the sovereign owners' [User 12-13f].
pub(super) fn first_rank(owner: Account) -> bool {
    matches!(owner, Account::Households(_)) || is_sovereign(owner)
}

/// One sale of a sovereign lot, written by `LotBook::consume`, removed by `settle_sovereign_sales`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SovereignFill {
    pub owner: Account,
    pub cell: u32,
    pub units: i32,
}

/// The market of a noble's seat or a nation's capital, and its continent. `None` for an id
/// outside its table.
pub fn sovereign_seat(world: &WorldState, nodes: &NodeTable, owner: Account) -> Option<(i32, i32)> {
    let node = match owner {
        Account::Noble(id) => {
            let purses = world.try_get::<NobleState>()?.cash.len();
            (0..purses as i32).contains(&id).then_some(id)?
        }
        Account::BankReserve(nation) | Account::CrownPurse(nation) => {
            let wallets = match owner {
                Account::CrownPurse(_) => world.try_get::<Fiscal>()?.crown.len(),
                _ => world.try_get::<BankState>()?.reserve.len(),
            };
            (0..wallets as i32)
                .contains(&nation)
                .then(|| world.account_nation_node(nation))?
        }
        _ => return None,
    };
    let market = *nodes.core.get(node as usize)?;
    Some((market, *nodes.continent.get(market as usize)?))
}

/// Whether `owner` may hold a lot in `cell`: the market lies in its continent, a nation's raw
/// solith or argen is of the mid grade and on its own capital's market, and a crown has none.
fn admits(
    world: &WorldState,
    nodes: &NodeTable,
    db: &GameDatabase,
    cell: usize,
    owner: Account,
) -> bool {
    let markets = world.get::<MarketStore>();
    let Some(&good) = markets.cell_good.get(cell) else {
        return false;
    };
    let Some((seat, continent)) = sovereign_seat(world, nodes, owner) else {
        return false;
    };
    let market = markets.market_for_cell(cell);
    if nodes.continent[market as usize] != continent {
        return false;
    }
    let raw = raw_metal(db, good).is_some();
    match owner {
        Account::BankReserve(_) if raw => {
            GoodId(good).grade() == QualityGrade::Mid && market == seat
        }
        Account::CrownPurse(_) => !raw,
        _ => true,
    }
}

/// The one way a sovereign lot enters a market. False, with nothing changed, when the owner or
/// the cell is refused or the shelf has no room.
pub fn consign_sovereign(
    ctx: &mut SimContext,
    cell: usize,
    owner: Account,
    units: i32,
    intake_price: i32,
) -> bool {
    let nodes = ctx.services.get::<NodeTable>();
    if !is_sovereign(owner) || !admits(&ctx.world, nodes, &ctx.services.database, cell, owner) {
        return false;
    }
    let markets = ctx.world.get_mut::<MarketStore>();
    if !markets
        .lots
        .insert(cell, owner, units, intake_price, (None, None))
    {
        return false;
    }
    markets.deposited_owned[cell] = markets.deposited_owned[cell].saturating_add(units);
    true
}

/// Whether a lot like `fill` may stand in `cell`: no sovereign custodian, and a sovereign owner
/// holds no agency stock and is admitted to the cell.
pub(crate) fn admits_fill(ctx: &SimContext, cell: usize, fill: &LotFill) -> bool {
    let nodes = ctx.services.get::<NodeTable>();
    let db = &ctx.services.database;
    let custodian = fill.agency.map(|agency| agency.custodian);
    !custodian.is_some_and(is_sovereign)
        && (!is_sovereign(fill.owner)
            || (fill.agency.is_none() && admits(&ctx.world, nodes, db, cell, fill.owner)))
}

impl MarketStore {
    /// `quote_owned_where` with sovereign lots included. `eligible` admits a sovereign owner only
    /// when the caller holds that owner's cash slot.
    pub fn quote_open_where(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<LotFill> {
        self.quote_open_lots(cell, buyer, units, |lot| eligible(lot.owner))
    }

    /// `quote_open_where` by lot.
    pub(crate) fn quote_open_lots(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        let book = &self.lots;
        book.select(cell, units, book.next_sequence, |lot| {
            lot.agency.is_none()
                && lot.owner != buyer
                && book.local_sale(cell, lot.owner)
                && eligible(lot)
        })
    }

    /// The count of `quote_open_where`.
    pub fn open_units_where(
        &self,
        cell: usize,
        buyer: Account,
        eligible: impl Fn(Account) -> bool,
    ) -> i32 {
        let book = &self.lots;
        book.units_where(cell, |lot, all_local| {
            lot.agency.is_none()
                && lot.owner != buyer
                && (all_local || book.local_sale(cell, lot.owner))
                && eligible(lot.owner)
        })
    }

    /// The sovereign units `open_units_where` counts beside `owned_units`: zero at once for a
    /// cell without a sovereign lot.
    pub(crate) fn open_sovereign_units(
        &self,
        cell: usize,
        buyer: Account,
        eligible: impl Fn(Account) -> bool,
    ) -> i32 {
        if !self.lots.has_sovereign(cell) {
            return 0;
        }
        self.open_units_where(cell, buyer, |owner| is_sovereign(owner) && eligible(owner))
    }

    /// `quote_shelf` with sovereign lots included when `eligible` admits them.
    pub(crate) fn quote_open_shelf(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        self.lots
            .select(cell, units, self.lots.next_sequence, |lot| {
                lot.owner != buyer && eligible(lot)
            })
    }

    /// The rows of sold sovereign lots not yet settled, in order of sale.
    pub fn sovereign_fills(&self) -> &[SovereignFill] {
        &self.lots.sovereign_fills
    }

    pub(crate) fn take_sovereign_fills(&mut self) -> Vec<SovereignFill> {
        std::mem::take(&mut self.lots.sovereign_fills)
    }

    /// Settles the goods `hold_owned` took for a purchase that closes now: they count as sold,
    /// and a sovereign lot's rows are written.
    pub(crate) fn settle_held(&mut self, cell: usize, fills: &[LotFill]) {
        self.note_sold(cell, fills);
        self.lots.queue_sales(cell, fills);
    }

    pub(super) fn validate_sovereign_lots(&self, ctx: &SimContext) -> Result<(), SimError> {
        if !self.lots.sovereign_fills.is_empty() {
            return Err(SimError::Invalid(
                "A save holds unsettled sales of sovereign lots.".into(),
            ));
        }
        let refused = self.lots.cells.iter().find_map(|(&cell, lots)| {
            let custody = self.lots.custody.get(&cell);
            lots.entries.iter().find_map(|lot| {
                let wrong = !admits_fill(ctx, cell, &lot.fill(custody));
                wrong.then_some((cell, lot.owner))
            })
        });
        if let Some((cell, owner)) = refused {
            return Err(SimError::Invalid(format!(
                "Invalid sovereign lot of {owner:?} in cell {cell}."
            )));
        }
        Ok(())
    }
}

impl LotBook {
    /// `quote_before` with sovereign lots included when `eligible` admits them.
    pub(crate) fn quote_open_before(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        cutoff: u64,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<LotFill> {
        self.select(cell, units, cutoff, |lot| {
            lot.agency.is_none()
                && lot.owner != buyer
                && self.local_sale(cell, lot.owner)
                && eligible(lot.owner)
        })
    }

    /// `units_before` with sovereign lots included, every owner tested by `eligible` as in
    /// `quote_open_before`. With no buyer it also counts the buyer's own lots: an upper bound,
    /// taken again by the quote once the carrier is known (`flow_job.rs` `move_owned`).
    pub(crate) fn open_units_before(
        &self,
        cell: usize,
        cutoff: u64,
        eligible: impl Fn(Account) -> bool,
    ) -> i32 {
        let custody = self.custody.get(&cell);
        let holds = self.cell_holds(cell);
        let lots = self
            .cells
            .get(&cell)
            .into_iter()
            .flat_map(|lots| &lots.entries);
        lots.take_while(|lot| lot.sequence < cutoff)
            .filter(|lot| {
                custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
                    && self.local_sale(cell, lot.owner)
                    && eligible(lot.owner)
            })
            .map(|lot| holds.on_offer(lot.sequence, lot.units))
            .sum()
    }

    pub(super) fn has_sovereign(&self, cell: usize) -> bool {
        self.sovereign_cells.contains(&cell)
    }

    pub(super) fn queue_sales(&mut self, cell: usize, fills: &[LotFill]) {
        let rows = fills.iter().filter(|fill| is_sovereign(fill.owner));
        self.sovereign_fills.extend(rows.map(|fill| SovereignFill {
            owner: fill.owner,
            cell: cell as u32,
            units: fill.units,
        }));
    }

    /// Marks or clears `cell` after its lots changed.
    pub(super) fn remark_sovereign(&mut self, cell: usize) {
        let any = self
            .cells
            .get(&cell)
            .is_some_and(|lots| lots.entries.iter().any(|lot| is_sovereign(lot.owner)));
        if any {
            self.sovereign_cells.insert(cell);
        } else {
            self.sovereign_cells.remove(&cell);
        }
    }

    pub(super) fn derive_sovereign_cells(&mut self) {
        let cells: Vec<usize> = self.cells.keys().copied().collect();
        for cell in cells {
            self.remark_sovereign(cell);
        }
    }

    pub(crate) fn write_sovereign_fills(&self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u32(self.sovereign_fills.len() as u32).unwrap();
        for row in &self.sovereign_fills {
            let (tag, id) = super::owner_key(row.owner).expect("a sovereign owner");
            w.write_u8(tag).unwrap();
            w.write_i32(id).unwrap();
            w.write_u32(row.cell).unwrap();
            w.write_i32(row.units).unwrap();
        }
    }

    pub(super) fn read_sovereign_fills(
        &mut self,
        r: &mut DotNetReader,
        cells: usize,
    ) -> Result<(), IoError> {
        let count = r.read_u32()? as usize;
        if count > r.remaining() / 13 {
            return Err(IoError::InvalidLength);
        }
        for _ in 0..count {
            let owner = super::decode_owner(r.read_u8()?, r.read_i32()?)?;
            let cell = r.read_u32()?;
            let units = r.read_i32()?;
            if !is_sovereign(owner) || cell as usize >= cells || units <= 0 {
                return Err(IoError::InvalidLength);
            }
            self.sovereign_fills
                .push(SovereignFill { owner, cell, units });
        }
        Ok(())
    }
}

// Settlement records only sovereign owners; the save reader validates the owner kind.
const _: fn(&SovereignFill) = |SovereignFill {
                                   owner: _,
                                   cell: _,
                                   units: _,
                               }| {};

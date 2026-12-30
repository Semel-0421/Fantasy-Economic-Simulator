use super::{LotBook, LotFill, MarketStore};
use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

/// A lien, not a lock: the units stay on sale, and what they sell for pays the bill first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pledge {
    pub(super) cell: usize,
    owner: Account,
    pub(super) fills: Vec<LotFill>,
    /// Units by lot of the sale being paid: from `take`, or the settlement of an open purchase,
    /// to `claim_liens`. Never saved.
    sold: BTreeMap<u64, i32>,
}

/// The units of one lot a purchase took from a bill's pledge. An open purchase of the player
/// keeps its own until it settles or is cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldLien {
    pub bill: u64,
    pub sequence: u64,
    pub units: i32,
}

impl MarketStore {
    pub fn finance_candidates(
        &self,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<(usize, Account, i32)> {
        self.finance_candidates_in(.., eligible)
    }

    /// `finance_candidates` of the cells in `cells` only, in the same order.
    pub(crate) fn finance_candidates_in(
        &self,
        cells: impl std::ops::RangeBounds<usize>,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<(usize, Account, i32)> {
        let mut candidates = Vec::new();
        for (&cell, lots) in self.lots.cells.range(cells) {
            let mut owners = std::collections::BTreeMap::new();
            let custody = self.lots.custody.get(&cell);
            let holds = self.lots.cell_holds(cell);
            let eligible_lots = lots.entries.iter().filter(|lot| {
                custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
                    && !super::is_sovereign(lot.owner)
                    && eligible(lot.owner)
                    && lot.intake_price > 0
            });
            let free_units =
                eligible_lots.map(|lot| (lot.owner, holds.free(lot.sequence, lot.units)));
            for (owner, free) in free_units.filter(|&(_, free)| free > 0) {
                let (_, units) = owners
                    .entry(super::owner_key(owner).unwrap())
                    .or_insert((owner, 0));
                *units += free;
            }
            candidates.extend(
                owners
                    .into_values()
                    .map(|(owner, units)| (cell, owner, units)),
            );
        }
        candidates
    }
    /// Value of the available collateral at the lower of intake and today's price.
    pub fn collateral_value(&self, cell: usize, owner: Account, units: i32) -> i64 {
        if cell >= self.cell_count() || super::is_sovereign(owner) {
            return 0;
        }
        self.lots
            .select_free(cell, units, |lot| {
                lot.owner == owner && lot.agency.is_none()
            })
            .iter()
            .map(|f| i64::from(f.units) * i64::from(f.intake_price.min(self.price[cell]).max(0)))
            .sum()
    }

    pub fn pledge(&mut self, cell: usize, owner: Account, units: i32, bill_id: u64) -> bool {
        if units <= 0
            || super::is_sovereign(owner)
            || self.lots.pledges.contains_key(&bill_id)
            || self.collateral_value(cell, owner, units) == 0
        {
            return false;
        }
        let mut fills = self.lots.select_free(cell, units, |lot| {
            lot.owner == owner && lot.agency.is_none()
        });
        if fills.iter().map(|f| f.units).sum::<i32>() != units {
            return false;
        }
        for fill in &mut fills {
            fill.basis = None;
            fill.basis_currency = None;
        }
        self.lots
            .insert_pledge(bill_id, Pledge::new(cell, owner, fills));
        true
    }

    pub fn pledges(&self) -> impl Iterator<Item = (u64, usize, Account)> + '_ {
        self.lots
            .pledges
            .iter()
            .map(|(&id, p)| (id, p.cell, p.owner))
    }

    pub(crate) fn pledge_cell(&self, bill_id: u64) -> Option<usize> {
        self.lots.pledges.get(&bill_id).map(|pledge| pledge.cell)
    }

    /// The lots behind a bill: cell, arrival sequence and units.
    pub(crate) fn pledged_lots(
        &self,
        bill_id: u64,
    ) -> impl Iterator<Item = (usize, u64, i32)> + '_ {
        let pledge = self.lots.pledges.get(&bill_id).into_iter();
        pledge.flat_map(|pledge| {
            let fills = pledge.fills.iter().filter(|fill| fill.units > 0);
            fills.map(|fill| (pledge.cell, fill.sequence, fill.units))
        })
    }

    pub fn pledged_units(&self, bill_id: u64) -> i32 {
        self.lots
            .pledges
            .get(&bill_id)
            .map_or(0, |p| p.fills.iter().map(|f| f.units).sum())
    }

    /// The bill's units no order holds, which a sale of the collateral may take.
    pub fn pledged_on_offer(&self, bill_id: u64) -> i32 {
        self.lots.pledges.get(&bill_id).map_or(0, |pledge| {
            let offered = |fill: &LotFill| self.lots.pledged_offer(pledge.cell, fill);
            pledge.fills.iter().map(offered).sum()
        })
    }

    pub fn release_pledge(&mut self, bill_id: u64) {
        if let Some(p) = self.lots.pledges.remove(&bill_id) {
            let ids = self.lots.pledges_by_cell.get_mut(&p.cell).unwrap();
            ids.remove(&bill_id);
            if ids.is_empty() {
                self.lots.pledges_by_cell.remove(&p.cell);
            }
        }
    }

    /// Consume only units encumbered by this bill on a funded sale. The debtor retains any remainder.
    pub fn consume_pledge(&mut self, bill_id: u64, units: i32) -> bool {
        self.consume_pledge_with_basis(bill_id, units).is_some()
    }

    pub fn consume_pledge_with_basis(&mut self, bill_id: u64, units: i32) -> Option<Vec<LotFill>> {
        let pledge = self.lots.pledges.get(&bill_id)?;
        let cell = pledge.cell;
        if units <= 0 || units > self.pledged_on_offer(bill_id) {
            return None;
        }
        let mut left = units;
        let mut fills = Vec::new();
        for &f in &pledge.fills {
            let take = self.lots.pledged_offer(cell, &f).min(left);
            if take > 0 {
                fills.push(self.lots.lot(cell, f.sequence)?.allocate(take));
                left -= take;
            }
        }
        self.lots.remove(cell, &fills)?;
        let pledge = self.lots.pledges.get_mut(&bill_id).unwrap();
        for sold in &fills {
            pledge.release(sold.sequence, sold.units);
        }
        self.sold_owned[cell] = self.sold_owned[cell].saturating_add(units);
        Some(fills)
    }
}

impl Pledge {
    fn new(cell: usize, owner: Account, fills: Vec<LotFill>) -> Self {
        Self {
            cell,
            owner,
            fills,
            sold: BTreeMap::new(),
        }
    }

    fn units_of(&self, sequence: u64) -> i32 {
        let fill = self.fills.iter().find(|f| f.sequence == sequence);
        fill.map_or(0, |f| f.units)
    }

    fn release(&mut self, sequence: u64, units: i32) {
        if let Some(fill) = self.fills.iter_mut().find(|f| f.sequence == sequence) {
            fill.units -= units;
        }
        self.fills.retain(|f| f.units > 0);
    }

    /// Takes up to `units` off the sold units of a lot; how many.
    fn settle_sold(&mut self, sequence: u64, units: i32) -> i32 {
        let Some(sold) = self.sold.get_mut(&sequence) else {
            return 0;
        };
        let settled = units.min(*sold);
        *sold -= settled;
        if *sold == 0 {
            self.sold.remove(&sequence);
        }
        settled
    }

    fn restore(&mut self, lot: LotFill) {
        match self
            .fills
            .binary_search_by_key(&lot.sequence, |f| f.sequence)
        {
            Ok(at) => self.fills[at].units += lot.units,
            Err(at) => self.fills.insert(
                at,
                LotFill {
                    basis: None,
                    basis_currency: None,
                    ..lot
                },
            ),
        }
    }
}

impl LotBook {
    fn pledged_offer(&self, cell: usize, fill: &LotFill) -> i32 {
        let lot = self.lot(cell, fill.sequence).map_or(0, |lot| lot.units);
        (lot - self.reserved_units(cell, fill.sequence)).clamp(0, fill.units)
    }

    /// What of `fills` is pledged, the oldest bill first: a lot's free units are sold before its
    /// pledged ones.
    pub(super) fn liens_on(&self, cell: usize, fills: &[LotFill]) -> Vec<HeldLien> {
        let Some(ids) = self.pledges_by_cell.get(&cell) else {
            return Vec::new();
        };
        let mut liens = Vec::new();
        for fill in fills {
            let Some(lot) = self.lot(cell, fill.sequence) else {
                continue;
            };
            let mut left = fill.units - self.free_units(cell, &lot);
            liens.extend(ids.iter().filter_map(|&bill| {
                let sequence = fill.sequence;
                let units = self.pledges[&bill].units_of(sequence).min(left).max(0);
                left -= units;
                (units > 0).then_some(HeldLien {
                    bill,
                    sequence,
                    units,
                })
            }));
        }
        liens
    }

    /// Takes the units of a purchase out of their pledges.
    pub(super) fn unpledge(&mut self, liens: &[HeldLien]) {
        for lien in liens {
            let pledge = self.pledges.get_mut(&lien.bill);
            let pledge = pledge.expect("a pledge just read");
            pledge.release(lien.sequence, lien.units);
        }
    }

    /// The liens of a purchase that is paid next. A bill closed since then claims nothing.
    pub(super) fn sell_pledged(&mut self, liens: &[HeldLien]) {
        for lien in liens {
            if let Some(pledge) = self.pledges.get_mut(&lien.bill) {
                *pledge.sold.entry(lien.sequence).or_default() += lien.units;
            }
        }
    }

    /// The bills behind `units` sold of a lot, with the units each has a claim on. Each sold unit
    /// is claimed once, when its seller is paid.
    pub(crate) fn claim_liens(
        &mut self,
        cell: usize,
        sequence: u64,
        units: i32,
    ) -> Vec<(u64, i32)> {
        let mut claims = Vec::new();
        let mut left = units;
        for id in self.pledges_by_cell.get(&cell).into_iter().flatten() {
            let pledge = self.pledges.get_mut(id).unwrap();
            let claimed = pledge.settle_sold(sequence, left);
            if claimed > 0 {
                claims.push((*id, claimed));
                left -= claimed;
            }
        }
        claims
    }

    /// Puts exactly a cancelled purchase's pledged units, back on their lots, under their
    /// pledges again, whatever orders reserve there. A bill closed since then holds nothing.
    pub(super) fn repledge(&mut self, liens: &[HeldLien]) -> Option<()> {
        for &HeldLien {
            bill,
            sequence,
            units,
        } in liens
        {
            let Some(cell) = self.pledges.get(&bill).map(|pledge| pledge.cell) else {
                continue;
            };
            let lot = self.lot(cell, sequence)?;
            if lot.owner != self.pledges[&bill].owner
                || lot.agency.is_some()
                || units > lot.units - self.pledged_in(cell, sequence)
            {
                return None;
            }
            let pledge = self.pledges.get_mut(&bill).unwrap();
            pledge.restore(LotFill { units, ..lot });
        }
        Some(())
    }

    /// Whether pledged units of this lot are sold and their seller is not paid yet.
    pub(crate) fn has_unpaid_lien(&self, cell: usize, sequence: u64) -> bool {
        let mut bills = self.pledges_by_cell.get(&cell).into_iter().flatten();
        bills.any(|id| self.pledges[id].sold.contains_key(&sequence))
    }

    /// Whether a sale of pledged units is being paid.
    pub(crate) fn has_unpaid_liens(&self) -> bool {
        self.pledges.values().any(|pledge| !pledge.sold.is_empty())
    }

    fn insert_pledge(&mut self, id: u64, pledge: Pledge) {
        self.pledges_by_cell
            .entry(pledge.cell)
            .or_default()
            .insert(id);
        self.pledges.insert(id, pledge);
    }

    pub(super) fn cell_pledges(&self, cell: usize) -> impl Iterator<Item = &LotFill> {
        self.pledges_by_cell
            .get(&cell)
            .into_iter()
            .flatten()
            .flat_map(|id| &self.pledges[id].fills)
    }

    pub(crate) fn write_pledges(&self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u32(self.pledges.len() as u32).unwrap();
        for (&id, pledge) in &self.pledges {
            w.write_u64(id).unwrap();
            w.write_u32(pledge.cell as u32).unwrap();
            let (tag, owner) = super::owner_key(pledge.owner).unwrap();
            w.write_u8(tag).unwrap();
            w.write_i32(owner).unwrap();
            w.write_u32(pledge.fills.len() as u32).unwrap();
            for f in &pledge.fills {
                w.write_u64(f.sequence).unwrap();
                w.write_i32(f.units).unwrap();
            }
        }
    }

    pub(super) fn read_pledges(
        &mut self,
        r: &mut DotNetReader,
        cells: usize,
    ) -> Result<(), IoError> {
        let count = r.read_u32()? as usize;
        if count > r.remaining() / 21 {
            return Err(IoError::InvalidLength);
        }
        for _ in 0..count {
            let id = r.read_u64()?;
            let cell = r.read_u32()? as usize;
            let tag = r.read_u8()?;
            let index = r.read_i32()?;
            let owner = match tag {
                0 => Account::Households(index),
                1 => Account::Merchant(index),
                2 => Account::Facility(index),
                3 => Account::Group(index),
                4 => Account::Player(index),
                _ => return Err(IoError::InvalidLength),
            };
            let n = r.read_u32()? as usize;
            if cell >= cells
                || index < 0
                || n > r.remaining() / 12
                || self.pledges.contains_key(&id)
            {
                return Err(IoError::InvalidLength);
            }
            let fills = self.read_pledged_units(r, cell, owner, n)?;
            self.insert_pledge(id, Pledge::new(cell, owner, fills));
        }
        Ok(())
    }
    fn read_pledged_units(
        &self,
        r: &mut DotNetReader,
        cell: usize,
        owner: Account,
        n: usize,
    ) -> Result<Vec<LotFill>, IoError> {
        let mut fills = Vec::with_capacity(n);
        for _ in 0..n {
            let sequence = r.read_u64()?;
            let units = r.read_i32()?;
            let f = self.lot(cell, sequence).ok_or(IoError::InvalidLength)?;
            if f.owner != owner
                || f.agency.is_some()
                || fills
                    .last()
                    .is_some_and(|last: &LotFill| last.sequence >= sequence)
                || !(1..=f.units - self.pledged_in(cell, sequence)).contains(&units)
            {
                return Err(IoError::InvalidLength);
            }
            fills.push(LotFill {
                units,
                basis: None,
                basis_currency: None,
                ..f
            });
        }
        Ok(fills)
    }
}

impl Pledge {
    pub(super) fn row_accounts(&self) -> impl Iterator<Item = Account> + '_ {
        let Self {
            cell: _,
            owner,
            fills,
            sold: _,
        } = self;
        std::iter::once(*owner).chain(fills.iter().flat_map(super::fill_row_accounts).flatten())
    }
}

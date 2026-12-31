//! Bills, bond holdings and credit statistics (C# `Credit.cs`; sections `agents.bills`,
//! `agents.bill_room`, `agents.bonds`). `CreditStats` and `BondOffers` are unsaved services.
use super::columns::{native_table, read_col, write_col};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

mod liens;
mod secured;
pub(crate) use liens::settle_liens;
pub use liens::{Liens, PaidLot};
pub use secured::{
    draw_bill, fill_pledged, issue_bill, validate_secured_bills, BillTerms, CollateralOrder,
    SecuredBill,
};
pub(crate) use secured::{
    end_bills_of, finance_consignments, free_collateral, pay_bill, pay_ended_bill, service_bills,
    write_off_bill, EndedBill,
};

pub(crate) fn working_cash_shortfall(
    cash: i64,
    borrower: crate::stats::Account,
    wages: &std::collections::BTreeMap<crate::stats::Account, i64>,
) -> i64 {
    if cash == 0 {
        wages.get(&borrower).copied().unwrap_or(0)
    } else {
        cash.saturating_neg().max(0)
    }
}

native_table! {
    /// Bills of exchange (C# `BillTable`, `agents.bills`, version 1).
    BillTable, "agents.bills", 1,
    {
        holder: i32,
        purse: i32,
        face: i64,
        due_turn: i32,
    }
}

native_table! {
    /// Bonds by issuer and holder (C# `BondTable`, `agents.bonds`). Version 2 (package C1b):
    /// `overdue`, and no older version is read.
    BondTable, "agents.bonds", 2,
    only_this_version true,
    {
        issuer: i32,
        holder: i32,
        face: i64,
        interest: i64,
        behind_weeks: i32,
        /// Principal that fell due and was not paid; a part of `face` (state rows only).
        overdue: i64,
    }
}

/// Jurisdictional issue limits, outstanding secured bills and what stands behind the guaranteed ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillRoom {
    pub secured: Vec<SecuredBill>,
    next_id: u64,
    pub room: Vec<i64>,
    /// Per nation: the coins its trade bank has set aside, the face of every bill it guarantees.
    pub reserve: Vec<i64>,
    /// By group: how often it did not pay a bond or a bill.
    defaults: std::collections::BTreeMap<i32, i32>,
    /// Paid by sales of pledged goods since the last credit pass, for `CreditStats`. Not saved.
    paid_by_sales: i64,
}

impl BillRoom {
    /// Adds a bill under the next id.
    #[cfg(test)]
    pub(crate) fn add(&mut self, bill: SecuredBill) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.secured.push(SecuredBill { id, ..bill });
        id
    }

    pub fn owes(&self, account: crate::stats::Account) -> bool {
        self.secured.iter().any(|bill| bill.borrower == account)
    }

    /// Whether a bill of this id was ever drawn, closed since or not.
    pub(crate) fn was_issued(&self, id: u64) -> bool {
        (1..self.next_id).contains(&id)
    }

    pub fn new(jurisdictions: usize) -> Self {
        Self {
            secured: Vec::new(),
            next_id: 1,
            room: vec![0; jurisdictions],
            reserve: vec![0; jurisdictions],
            defaults: std::collections::BTreeMap::new(),
            paid_by_sales: 0,
        }
    }

    /// How often `group` did not pay a bond or a bill.
    pub fn defaults_of(&self, group: i32) -> i32 {
        self.defaults.get(&group).copied().unwrap_or(0)
    }

    pub fn note_default(&mut self, group: i32) {
        *self.defaults.entry(group).or_default() += 1;
    }
}

impl Component for BillRoom {
    fn key(&self) -> &'static str {
        "agents.bill_room"
    }

    fn version(&self) -> i32 {
        3
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.room);
        write_col(w, &self.reserve);
        w.write_u64(self.next_id).unwrap();
        w.write_u32(self.secured.len() as u32).unwrap();
        for bill in &self.secured {
            bill.write(w);
        }
        w.write_u32(self.defaults.len() as u32).unwrap();
        for (&group, &times) in &self.defaults {
            w.write_i32(group).unwrap();
            w.write_i32(times).unwrap();
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 3 {
            return Err(IoError::InvalidLength);
        }
        read_col(r, &mut self.room)?;
        read_col(r, &mut self.reserve)?;
        self.next_id = r.read_u64()?;
        let n = r.read_u32()? as usize;
        if n > r.remaining() / secured::BILL_BYTES || self.next_id == 0 {
            return Err(IoError::InvalidLength);
        }
        self.secured = (0..n)
            .map(|_| SecuredBill::read(r))
            .collect::<Result<_, _>>()?;
        let groups = r.read_u32()? as usize;
        if groups > r.remaining() / 8 {
            return Err(IoError::InvalidLength);
        }
        self.defaults = (0..groups)
            .map(|_| Ok((r.read_i32()?, r.read_i32()?)))
            .collect::<Result<_, IoError>>()?;
        Ok(())
    }
}

/// Credit statistics, not saved (C# `CreditStats`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreditStats {
    pub bills_sold: i64,
    pub bills_sold_face: i64,
    pub shares_listed: i64,
    pub bills_issued: i64,
    pub bills_discounted: i64,
    pub bills_paid: i64,
    pub bills_lost: i64,
    pub state_raised: i64,
    pub company_raised: i64,
    pub groups_topped_up: i64,
    pub bonds_paid: i64,
    pub bonds_lost: i64,
    pub defaults: i64,
}

/// Bond offers of the current turn, not saved (C# `BondOffers`). A fund offers the coins it holds
/// (Plan 4a P3b), so its offer is not kept here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BondOffers {
    pub turn: i32,
    pub houses: Vec<i64>,
    pub groups: Vec<i64>,
    /// Per node: what the safe house seated there places in bonds in its week of the quarter.
    pub nobles: Vec<i64>,
    /// Per node: what the house keeps for new bonds of its state while that is short.
    pub nobles_state: Vec<i64>,
    /// Per nation: the same of a safe king's crown purse.
    pub crown: Vec<i64>,
    /// The banks whose funds buy nothing while they raise coins for one payment together.
    pub raising: Vec<i32>,
}

impl BondOffers {
    /// What group `g` offers. One founded after the offers were made has none this turn.
    pub(crate) fn of_group(&self, g: i32) -> i64 {
        self.groups.get(g as usize).copied().unwrap_or(0)
    }

    /// Houses and crowns offer nothing before they have placed their week's coins.
    pub(super) fn clear_purses(&mut self, nodes: usize, nations: usize) {
        self.nobles = vec![0; nodes];
        self.nobles_state = vec![0; nodes];
        self.crown = vec![0; nations];
    }
}

impl Default for BondOffers {
    fn default() -> Self {
        Self {
            turn: -1,
            houses: Vec::new(),
            groups: Vec::new(),
            nobles: Vec::new(),
            nobles_state: Vec::new(),
            crown: Vec::new(),
            raising: Vec::new(),
        }
    }
}

impl BillRoom {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self {
            secured,
            next_id: _,
            room: _,
            reserve: _,
            defaults: _,
            paid_by_sales: _,
        } = self;
        for SecuredBill {
            id: _,
            borrower,
            lender: _,
            cell: _,
            face: _,
            advance: _,
            balance: _,
            due: _,
            recourse: _,
            guarantor: _,
            payable_at: _,
        } in secured
        {
            crate::agents::facilities::rows::mark_account(used, *borrower);
        }
    }
}

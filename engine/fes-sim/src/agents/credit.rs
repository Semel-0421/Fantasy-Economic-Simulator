//! Bills, bond holdings and credit statistics (C# `Credit.cs`; sections `agents.bills`,
//! `agents.bill_room`, `agents.bonds`). `CreditStats` and `BondOffers` are unsaved services.
use super::columns::{native_table, read_col, write_col};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

mod secured;
pub use secured::{fill_pledged, issue_bill, validate_secured_bills, CollateralOrder, SecuredBill};
pub(crate) use secured::{finance_consignments, service_bills};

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
    /// Bonds by issuer and holder (C# `BondTable`, `agents.bonds`, version 1).
    BondTable, "agents.bonds", 1,
    {
        issuer: i32,
        holder: i32,
        face: i64,
        interest: i64,
        behind_weeks: i32,
    }
}

/// Jurisdictional issue limits and outstanding secured bills. Version 1 stored only the limits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillRoom {
    pub secured: Vec<SecuredBill>,
    next_id: u64,
    pub room: Vec<i64>,
    pub bank_room: Vec<i64>,
    pub bank_spent: Vec<i64>,
}

impl BillRoom {
    pub fn owes(&self, account: crate::stats::Account) -> bool {
        self.secured.iter().any(|bill| bill.borrower == account)
    }

    pub fn new(jurisdictions: usize) -> Self {
        Self {
            secured: Vec::new(),
            next_id: 1,
            room: vec![0; jurisdictions],
            bank_room: vec![0; jurisdictions],
            bank_spent: vec![0; jurisdictions],
        }
    }
}

impl Component for BillRoom {
    fn key(&self) -> &'static str {
        "agents.bill_room"
    }

    fn version(&self) -> i32 {
        if self.next_id == 1 {
            1
        } else {
            2
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.room);
        write_col(w, &self.bank_room);
        write_col(w, &self.bank_spent);
        if self.version() == 2 {
            w.write_u64(self.next_id).unwrap();
            w.write_u32(self.secured.len() as u32).unwrap();
            for bill in &self.secured {
                bill.write(w);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_col(r, &mut self.room)?;
        read_col(r, &mut self.bank_room)?;
        read_col(r, &mut self.bank_spent)?;
        self.secured.clear();
        self.next_id = 1;
        if version == 2 {
            self.next_id = r.read_u64()?;
            let n = r.read_u32()? as usize;
            if n > r.remaining() / 49 || self.next_id < 2 {
                return Err(IoError::InvalidLength);
            }
            for _ in 0..n {
                self.secured.push(SecuredBill::read(r)?);
            }
        } else if version != 1 {
            return Err(IoError::InvalidLength);
        }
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

/// Bond offers of the current turn, not saved (C# `BondOffers`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BondOffers {
    pub turn: i32,
    pub houses: Vec<i64>,
    pub groups: Vec<i64>,
    pub nations: Vec<i64>,
    /// Per fund row: its coins, all offered for new issues (Plan 4a P3b).
    pub funds: Vec<i64>,
}

impl Default for BondOffers {
    fn default() -> Self {
        Self {
            turn: -1,
            houses: Vec::new(),
            groups: Vec::new(),
            nations: Vec::new(),
            funds: Vec::new(),
        }
    }
}

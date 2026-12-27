//! Saved evidence for the closure of a merchant row's client obligations.
use super::interest::owable;
use super::state::{saved_enum, saved_record, Reader, Wire, Writer};
use super::{Debt, DebtKind};
use crate::agents::ContractTable;
use crate::stats::TransferKind;
use fes_core::io::IoError;
use std::collections::BTreeMap;

mod close;
mod freight;
mod payment;
mod returns;

pub(crate) use close::{
    close, company_estate_blocked, prepare_company_estate, retry_escrows, retry_returns,
    settle_company_estate, settle_memberless_estate, settle_rank, take_unreturned,
};
#[cfg(test)]
pub(crate) use freight::begin_return as begin_transport_return;
pub(crate) use payment::write_off_memberless_claims;
pub(crate) use returns::return_goods;

saved_enum!(ClaimCause {
    0 => Storage, 1 => AgencyPenalty, 2 => Damages, 3 => Delay,
});

impl ClaimCause {
    fn transfer_kind(self) -> TransferKind {
        match self {
            Self::Storage => TransferKind::StorageReimbursement,
            Self::AgencyPenalty => TransferKind::AgencyPenalty,
            Self::Damages => TransferKind::CarriageDamages,
            Self::Delay => TransferKind::DelayPenalty,
        }
    }
}

saved_record!(CustodyClaim {
    contract: i32,
    cause: ClaimCause,
    debt: Debt,
    paid: i64,
    written_off: i64,
    /// Taken over by the row that leaves, whose own debt it now is.
    passed: i64,
});

impl CustodyClaim {
    pub(crate) fn remaining(&self) -> i64 {
        self.debt.outstanding - self.paid - self.written_off - self.passed
    }

    /// The debt with what is still open of it.
    pub(crate) fn open_debt(&self) -> Debt {
        Debt {
            outstanding: self.remaining(),
            ..self.debt.clone()
        }
    }
}

saved_record!(CarriageReturn {
    close_turn: i32,
    original_held: i32,
    replacement_held: i32,
    original_returned: i32,
    replacement_returned: i32,
    claim_units: i32,
});

saved_record!(
    #[derive(Default)]
    CustodyLedger {
        pending_rows: BTreeMap<i32, i32>,
        returns: BTreeMap<i32, CarriageReturn>,
        claims: Vec<CustodyClaim>,
    }
);

impl CustodyLedger {
    pub(crate) fn is_empty(&self) -> bool {
        self.pending_rows.is_empty() && self.returns.is_empty() && self.claims.is_empty()
    }

    pub(crate) fn write_all(&self, writer: &mut Writer) {
        self.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<Self, IoError> {
        Self::read(reader)
    }

    pub(crate) fn valid(&self, table: &ContractTable) -> bool {
        let mut held: BTreeMap<(i32, bool), i64> = BTreeMap::new();
        for lot in &table.loaded_titles {
            if let Some(id) = lot.contract_id.filter(|id| self.returns.contains_key(id)) {
                *held.entry((id, lot.replacement)).or_default() += i64::from(lot.units);
            }
        }
        self.returns.iter().all(|(id, record)| {
            table.detailed_carriage.contains_key(id)
                && table.intermediation.carriage[id].closed_turn == Some(record.close_turn)
                && (0..=table.intermediation.carriage[id].signed_units)
                    .contains(&record.claim_units)
                && (0..=record.original_held).contains(&record.original_returned)
                && (0..=record.replacement_held).contains(&record.replacement_returned)
                && held.get(&(*id, false)).copied().unwrap_or(0)
                    == i64::from(record.original_held - record.original_returned)
                && held.get(&(*id, true)).copied().unwrap_or(0)
                    == i64::from(record.replacement_held - record.replacement_returned)
        }) && self.claims.iter().all(|claim| {
            let contract = match claim.debt.kind {
                DebtKind::Consignor => table
                    .intermediation
                    .agencies
                    .get(&claim.contract)
                    .is_some_and(|terms| {
                        claim.debt.row == Some(terms.agent_row)
                            && claim.debt.debtor == terms.custodian
                            && claim.debt.creditor == terms.consignor
                    }),
                DebtKind::Shipper => table
                    .detailed_carriage
                    .get(&claim.contract)
                    .is_some_and(|assignment| claim.debt.row == Some(assignment.row)),
                _ => false,
            };
            contract
                && claim.debt.currency >= 0
                && claim.debt.row.is_some_and(|row| row >= 0)
                && owable(claim.debt.outstanding)
                && (0..=claim.debt.outstanding).contains(&claim.paid)
                && (0..=claim.debt.outstanding - claim.paid).contains(&claim.written_off)
                && (0..=claim.debt.outstanding - claim.paid - claim.written_off)
                    .contains(&claim.passed)
        })
    }

    /// The contracts with goods to hand back or a claim still open.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = i32> + '_ {
        let held = |record: &CarriageReturn| {
            record.original_held > record.original_returned
                || record.replacement_held > record.replacement_returned
        };
        let returns = self.returns.iter().filter(move |(_, record)| held(record));
        let claims = self.claims.iter().filter(|claim| claim.remaining() > 0);
        returns
            .map(|(&id, _)| id)
            .chain(claims.map(|claim| claim.contract))
    }

    pub(crate) fn add_claim(&mut self, contract: i32, cause: ClaimCause, debt: Debt) {
        if debt.outstanding > 0 {
            self.claims.push(CustodyClaim {
                contract,
                cause,
                debt,
                paid: 0,
                written_off: 0,
                passed: 0,
            });
        }
    }
}

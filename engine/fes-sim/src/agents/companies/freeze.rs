//! No coin leaves a bankrupt company or its workshops but for what a workshop at work needs and what
//! a sale withholds (founding design NC32). Read from the week's records, since every payment leaves
//! one. Only a build for tests looks.
use super::{bankrupt_companies, is_frozen};
use crate::agents::FacilityTable;
use crate::clock::SimClock;
use crate::stats::{Account, Journal, Record, TransferKind};
use crate::world::WorldState;
use std::collections::BTreeMap;

/// Whose payments of a kind may go on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Payer {
    Nobody,
    /// A workshop, to anyone but its own company.
    Workshop,
    /// A workshop, also for what its own company has on the shelf.
    Buyer,
    /// A workshop, to the households that carry its goods.
    Sender,
    /// Both: the keeper of a market takes it out of the price.
    Seller,
    /// Both, up to what their sales of the week withheld.
    TaxedSeller,
    /// A workshop, and the company out of what it just got from abroad.
    Receiver,
}

/// Without a wildcard: whoever adds a kind decides here.
fn payer_of(kind: TransferKind) -> Payer {
    use TransferKind as K;
    match kind {
        K::Purchase => Payer::Buyer,
        K::Fee => Payer::Sender,
        K::MarketCommission | K::StorageFee => Payer::Seller,
        K::Tax => Payer::TaxedSeller,
        K::FxFee => Payer::Receiver,
        K::Wage
        | K::WeeklyWage
        | K::Rent
        | K::Upkeep
        | K::StorageReimbursement
        | K::CarriageFreight
        | K::RoadToll
        | K::ShipperToll
        | K::RouteFee
        | K::EscortFee
        | K::MiningRight
        | K::AgencyCommission
        | K::AgencyPenalty
        | K::CarriageDamages
        | K::DelayPenalty
        | K::Premium
        | K::Claim
        | K::MakersPart
        | K::Royalty
        | K::Interest
        | K::Repay => Payer::Workshop,
        K::Subsidy
        | K::Dividend
        | K::ShareIssue
        | K::BondIssue
        | K::BondRedeem
        | K::Loan
        | K::Deposit
        | K::Withdraw
        | K::Seizure
        | K::Transfer
        | K::Seeding
        | K::Mint
        | K::WriteOff
        | K::Construction
        | K::LobbyFee
        | K::SurplusLevy
        | K::StolenCash
        | K::CollateralSeizure
        | K::InternalFunding
        | K::CompanyTax
        | K::CompanyTaxRefund
        | K::CompanyTaxDistribution
        | K::MetalPurchase
        | K::CrownGrant
        | K::ProfitShare
        | K::PartnerDistribution
        | K::EstateRecovery
        | K::BondSale
        | K::CrownLoan
        | K::TollPart
        | K::SiteGoods
        | K::OwnerConsumption => Payer::Nobody,
    }
}

/// How far into the journal a look went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Looked {
    records: usize,
    goods: usize,
}

impl Looked {
    pub fn at(journal: &Journal) -> Self {
        Self {
            records: journal.records().len(),
            goods: journal.goods().len(),
        }
    }
}

/// Luxury tax the week's sales withheld from the journal's sale `from` on, by seller.
fn withheld(world: &WorldState, turn: i32, from: usize) -> BTreeMap<Account, i64> {
    let journal = &world.journal;
    let mut taxes = BTreeMap::new();
    let goods = journal.goods().iter().enumerate().skip(from).rev();
    for (index, sale) in goods.take_while(|(_, sale)| sale.turn == turn) {
        *taxes.entry(sale.seller).or_default() += journal.withheld_tax(index).unwrap_or(0);
    }
    taxes
}

/// Whether payer and payee are a company and a workshop of its own.
fn is_inside(world: &WorldState, record: &Record) -> bool {
    match (record.payer, record.payee) {
        (Account::Group(group), Account::Facility(f))
        | (Account::Facility(f), Account::Group(group)) => {
            world.get::<FacilityTable>().group[f as usize] == group
        }
        _ => false,
    }
}

/// The bank pays from its reserve and takes its fee there right after.
fn is_on_receipt(before: Option<&Record>, fee: &Record) -> bool {
    matches!(fee.payee, Account::InternationalReserve(_))
        && before.is_some_and(|before| (before.payer, before.payee) == (fee.payee, fee.payer))
}

/// Stops the run at a payment of this turn, after what `from` has looked at, that a bankrupt
/// company or its workshop may not make. Returns where the next look begins.
pub(crate) fn check(world: &WorldState, from: Looked) -> Looked {
    let looked = Looked::at(&world.journal);
    if !cfg!(feature = "testing") || bankrupt_companies(world).is_empty() {
        return looked;
    }
    let turn = world.get::<SimClock>().turn;
    let week = world.journal.week_records(turn);
    let first = looked.records - week.len();
    let mut taxes = withheld(world, turn, from.goods);
    let seen = from.records.saturating_sub(first);
    for (at, record) in week.iter().enumerate().skip(seen) {
        if !is_frozen(world, record.payer) {
            continue;
        }
        let is_workshop = matches!(record.payer, Account::Facility(_));
        let is_inside = is_inside(world, record);
        let may_pay = match payer_of(record.kind) {
            Payer::Nobody => false,
            Payer::Buyer => is_workshop,
            Payer::Workshop => is_workshop && !is_inside,
            Payer::Sender => is_workshop && matches!(record.payee, Account::Households(_)),
            Payer::Seller => !is_inside,
            Payer::TaxedSeller => {
                let left = taxes.entry(record.payer).or_default();
                *left -= record.amount;
                *left >= 0
            }
            Payer::Receiver => {
                is_workshop || is_on_receipt(at.checked_sub(1).map(|i| &week[i]), record)
            }
        };
        assert!(may_pay, "a frozen payer: {record:?}");
    }
    looked
}

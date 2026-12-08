use super::Account;
use crate::agents::{
    AgentTable, BankState, FacilityTable, GroupTable, NobleState, PlayerState, PurseState,
    RequestBoard, VentureTable,
};
use crate::economy::HouseholdCash;
use crate::{SimClock, WorldState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransferKind {
    /// Purchases of goods and services.
    Purchase,
    /// Compensation of employees.
    Wage,
    /// Rent.
    Rent,
    /// Taxes and compulsory levies.
    Tax,
    /// Subsidies.
    Subsidy,
    /// Interest.
    Interest,
    /// Dividends.
    Dividend,
    /// Issuance of shares.
    ShareIssue,
    /// Issuance of bonds.
    BondIssue,
    /// Redemption of bonds.
    BondRedeem,
    /// Loan principal advanced.
    Loan,
    /// Loan principal repaid.
    Repay,
    /// Cash deposited.
    Deposit,
    /// Deposits withdrawn.
    Withdraw,
    /// Insurance premiums.
    Premium,
    /// Insurance claims paid.
    Claim,
    /// Fees and commissions.
    Fee,
    /// Proceeds from seizure.
    Seizure,
    /// Other transfers.
    Transfer,
    /// Opening capital.
    Seeding,
    /// Coin issuance.
    Mint,
    /// Coin write-offs.
    WriteOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub payer: Account,
    pub payee: Account,
    pub amount: i64,
    pub kind: TransferKind,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodsRecord {
    pub seller: Account,
    pub buyer: Account,
    pub good: i32,
    pub qty: i64,
    pub value: i64,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accrual {
    pub week: i32,
    pub payer: Account,
    pub payee: Account,
    pub amount: i64,
    pub kind: TransferKind,
}

/// Transient world resource. Its records are excluded from saves and determinism hashes.
#[derive(Default)]
pub struct Journal {
    records: Vec<Record>,
    goods: Vec<GoodsRecord>,
    accruals: Vec<Accrual>,
}

impl Journal {
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn goods(&self) -> &[GoodsRecord] {
        &self.goods
    }

    pub fn accruals(&self) -> &[Accrual] {
        &self.accruals
    }

    pub fn accrue(&mut self, entry: Accrual) {
        if entry.amount > 0 {
            self.accruals.push(entry);
        }
    }

    pub fn clear(&mut self) {
        self.records.clear();
        self.goods.clear();
        self.accruals.clear();
    }
}

fn balance_mut(world: &mut WorldState, account: Account) -> &mut i64 {
    match account {
        Account::Households(id) => &mut world.get_mut::<HouseholdCash>().cash[id as usize],
        Account::Merchant(id) => &mut world.get_mut::<AgentTable>().cash[id as usize],
        Account::Facility(id) => &mut world.get_mut::<FacilityTable>().cash[id as usize],
        Account::Group(id) => &mut world.get_mut::<GroupTable>().cash[id as usize],
        Account::Venture(id) => &mut world.get_mut::<VentureTable>().cash[id as usize],
        Account::Noble(id) => &mut world.get_mut::<NobleState>().cash[id as usize],
        Account::Player(id) => &mut world.get_mut::<PlayerState>().coins[id as usize],
        Account::Float(id) => &mut world.get_mut::<PurseState>().float[id as usize],
        Account::BankReserve(id) => &mut world.get_mut::<BankState>().reserve[id as usize],
        Account::InternationalReserve(id) => {
            &mut world.get_mut::<BankState>().international_reserve[id as usize]
        }
        Account::RequestEscrow(id) => world.get_mut::<RequestBoard>().reward_escrow_mut(id),
        Account::Genesis => unreachable!("Genesis holds no balance"),
    }
}

/// Move up to the payer's available cash. Genesis is the explicit source or sink for coins.
pub fn transfer(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    want: i64,
    kind: TransferKind,
) -> i64 {
    if want <= 0 {
        return 0;
    }
    let payer = payer.canonical(world);
    let payee = payee.canonical(world);
    if payer == payee {
        return 0;
    }

    if payer == Account::Genesis {
        assert!(matches!(kind, TransferKind::Seeding | TransferKind::Mint));
    }
    if payee == Account::Genesis {
        assert_eq!(kind, TransferKind::WriteOff);
    }

    let amount = if payer == Account::Genesis {
        want
    } else {
        want.min((*balance_mut(world, payer)).max(0))
    };
    if amount == 0 {
        return 0;
    }
    let closing = (payee != Account::Genesis).then(|| {
        balance_mut(world, payee)
            .checked_add(amount)
            .expect("cash balance overflow")
    });
    let turn = world.get::<SimClock>().turn;
    if payer != Account::Genesis {
        *balance_mut(world, payer) -= amount;
    }
    if let Some(closing) = closing {
        *balance_mut(world, payee) = closing;
    }
    world.journal.records.push(Record {
        payer,
        payee,
        amount,
        kind,
        turn,
    });
    amount
}

pub fn record_goods(world: &mut WorldState, mut record: GoodsRecord) {
    if record.qty > 0 {
        record.seller = record.seller.canonical(world);
        record.buyer = record.buyer.canonical(world);
        world.journal.goods.push(record);
    }
}

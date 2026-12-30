//! R-80 treasury holds and attribution to the tax period's original HQ.

use super::{CompanyTaxLedger, TaxPeriodKey};
use crate::agents::intermediation::state::{saved_record, Debt, DebtKind, Reader, Wire, Writer};
use crate::agents::{ContractTable, NobleState, PurseState};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::io::IoError;
use std::collections::BTreeMap;
use std::mem::size_of;

saved_record!(
    #[derive(Copy)]
    AllotmentPeriod {
        headquarters: i32,
        state_permille: i32,
    }
);

saved_record!(
    #[derive(Copy, PartialOrd, Ord)]
    SettlementKey {
        group: i32,
        week: i32,
        nation: i32,
        currency: i32,
    }
);

saved_record!(
    #[derive(Copy)]
    PeriodCash {
        period: TaxPeriodKey,
        principal: i64,
    }
);

saved_record!(
    Refund {
        held_refund: i64,
        distributions: Vec<PeriodCash>,
    }
);

saved_record!(
    Payment {
        arrears: Vec<PeriodCash>,
        distributions: Vec<PeriodCash>,
    }
);

impl Payment {
    fn principal(&self) -> i64 {
        self.arrears.iter().map(|part| part.principal).sum()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct AllotmentLedger {
    pub periods: BTreeMap<TaxPeriodKey, AllotmentPeriod>,
    cash: BTreeMap<i32, i64>,
    tax_arrears: BTreeMap<SettlementKey, Payment>,
    refunds: BTreeMap<SettlementKey, Refund>,
}

impl AllotmentLedger {
    pub fn is_empty(&self) -> bool {
        self.periods.is_empty()
            && self.cash.is_empty()
            && self.tax_arrears.is_empty()
            && self.refunds.is_empty()
    }

    /// The periods an unpaid tax or refund still names.
    pub fn claimed_periods(&self) -> impl Iterator<Item = TaxPeriodKey> + '_ {
        let taxes = self
            .tax_arrears
            .values()
            .flat_map(|payment| payment.arrears.iter().chain(&payment.distributions));
        let refunds = self.refunds.values().flat_map(|r| &r.distributions);
        taxes.chain(refunds).map(|part| part.period)
    }

    /// Bytes a copy of the ledger holds, without the lists inside its records.
    pub fn bytes(&self) -> usize {
        self.periods.len() * size_of::<(TaxPeriodKey, AllotmentPeriod)>()
            + self.cash.len() * size_of::<(i32, i64)>()
            + self.tax_arrears.len() * size_of::<(SettlementKey, Payment)>()
            + self.refunds.len() * size_of::<(SettlementKey, Refund)>()
    }

    pub fn write(&self, writer: &mut Writer) {
        self.periods.write(writer);
        self.cash.write(writer);
        self.tax_arrears.write(writer);
        self.refunds.write(writer);
    }

    pub fn read(reader: &mut Reader) -> Result<Self, IoError> {
        Ok(Self {
            periods: Wire::read(reader)?,
            cash: Wire::read(reader)?,
            tax_arrears: Wire::read(reader)?,
            refunds: Wire::read(reader)?,
        })
    }

    pub fn valid(&self, tax: &CompanyTaxLedger) -> bool {
        let valid_portions = |key: &SettlementKey, portions: &[PeriodCash]| {
            let jurisdiction = Some((key.nation, key.currency));
            key.group >= 0
                && key.week >= 0
                && portions.iter().all(|part| {
                    part.principal > 0
                        && part.period.taxpayer == Account::Group(key.group)
                        && tax
                            .periods()
                            .get(&part.period)
                            .map(|record| (record.nation, record.currency))
                            == jurisdiction
                })
        };
        self.periods.iter().all(|(key, record)| {
            tax.periods().contains_key(key)
                && record.headquarters >= 0
                && (0..=1000).contains(&record.state_permille)
        }) && self.cash.iter().all(|(&id, &coins)| id >= 0 && coins >= 0)
            && self.tax_arrears.iter().all(|(key, payment)| {
                !payment.arrears.is_empty()
                    && valid_portions(key, &payment.arrears)
                    && payment.distributions.is_empty()
            })
            && self.refunds.iter().all(|(key, refund)| {
                refund.held_refund >= 0
                    && valid_portions(key, &refund.distributions)
                    && refund
                        .distributions
                        .iter()
                        .all(|part| self.periods.contains_key(&part.period))
            })
    }
}

impl CompanyTaxLedger {
    pub(crate) fn hold_balances(&self) -> &BTreeMap<i32, i64> {
        &self.allotment.cash
    }

    pub(crate) fn hold_cash_mut(&mut self, id: i32) -> &mut i64 {
        self.allotment.cash.entry(id).or_default()
    }

    /// Grow each quarter's balance once. Annual debts to the same treasury
    /// may have the same week, but their shares were already assessed.
    pub(crate) fn grow_arrears(&mut self, grow: impl Fn(i32, i32, i64) -> i64) {
        for (key, payment) in &mut self.allotment.tax_arrears {
            let open = payment.principal();
            let interest = grow(key.group, key.week, open) - open;
            if let Some(last) = payment.arrears.last_mut() {
                last.principal += interest;
            }
        }
    }

    pub(crate) fn has_allotment_state(&self) -> bool {
        !self.allotment.is_empty()
    }

    pub(crate) fn valid_allotment_accounts(&self, world: &WorldState, debts: &[Debt]) -> bool {
        let ledger = &self.allotment;
        if ledger.is_empty() {
            return true;
        }
        let Some(purses) = world.try_get::<PurseState>() else {
            return false;
        };
        let mut expected = BTreeMap::<Account, i128>::new();
        for (&key, allotment) in &ledger.periods {
            let record = &self.periods()[&key];
            let Account::Group(_) = key.taxpayer else {
                return false;
            };
            if key.taxpayer.spendable(world).is_none()
                || (record.nation as usize) >= purses.nation_count
                || purses.node_float.get(allotment.headquarters as usize) != Some(&record.nation)
                || purses.continent_of(record.nation as usize) != record.currency
            {
                return false;
            }
        }
        for (quarter, payment) in &self.quarter_payments {
            if payment.assessment.is_some() || !ledger.periods.contains_key(&quarter.period) {
                continue;
            }
            let Account::Group(group) = quarter.period.taxpayer else {
                return false;
            };
            let record = self.periods()[&quarter.period];
            let hold = Account::company_tax_hold(world, group, record.nation);
            *expected.entry(hold).or_default() += i128::from(payment.advances_paid);
        }
        for (&key, refund) in &ledger.refunds {
            if Account::Group(key.group).spendable(world).is_none()
                || (key.nation as usize) >= purses.nation_count
                || purses.continent_of(key.nation as usize) != key.currency
            {
                return false;
            }
            let Some(debt) = debts.iter().find(|d| {
                d.kind == DebtKind::TaxRefund && SettlementKey::from_debt(d) == Some(key)
            }) else {
                return false;
            };
            if refund.held_refund > debt.outstanding {
                return false;
            }
            let hold = Account::company_tax_hold(world, key.group, key.nation);
            *expected.entry(hold).or_default() += i128::from(refund.held_refund)
                + refund
                    .distributions
                    .iter()
                    .map(|part| i128::from(part.principal))
                    .sum::<i128>();
        }
        for (&key, payment) in &ledger.tax_arrears {
            let outstanding: i128 = payment
                .arrears
                .iter()
                .map(|part| i128::from(part.principal))
                .sum();
            if !debts.iter().any(|d| {
                d.kind == DebtKind::Tax
                    && SettlementKey::from_debt(d) == Some(key)
                    && i128::from(d.outstanding) == outstanding
            }) {
                return false;
            }
        }
        for (&id, &coins) in &ledger.cash {
            let account = Account::CompanyTaxHold(id);
            if account.company_tax_hold_owner(world).is_none()
                || expected.remove(&account).unwrap_or(0) != i128::from(coins)
            {
                return false;
            }
        }
        expected.values().all(|&remaining| remaining == 0)
    }
}

impl SettlementKey {
    pub(super) fn from_debt(debt: &Debt) -> Option<Self> {
        let (Account::Group(group), Account::BankReserve(nation)) = (match debt.kind {
            DebtKind::Tax => (debt.debtor, debt.creditor),
            DebtKind::TaxRefund => (debt.creditor, debt.debtor),
            _ => return None,
        }) else {
            return None;
        };
        Some(Self {
            group,
            week: debt.accrual_turn,
            nation,
            currency: debt.currency,
        })
    }

    fn hold(self, world: &WorldState) -> Account {
        Account::company_tax_hold(world, self.group, self.nation)
    }
}

fn ledger(world: &WorldState) -> &AllotmentLedger {
    &world.get::<ContractTable>().company_tax.allotment
}

fn ledger_mut(world: &mut WorldState) -> &mut AllotmentLedger {
    &mut world.get_mut::<ContractTable>().company_tax.allotment
}

fn hold_cash(world: &mut WorldState, key: SettlementKey, coins: i64) {
    if coins > 0 {
        let hold = key.hold(world);
        let paid = transfer(
            world,
            Account::BankReserve(key.nation),
            hold,
            coins,
            TransferKind::Transfer,
        );
        assert_eq!(paid, coins, "company tax cash must be held immediately");
    }
}

fn release_cash(world: &mut WorldState, key: SettlementKey, coins: i64) {
    if coins > 0 {
        let hold = key.hold(world);
        let paid = transfer(
            world,
            hold,
            Account::BankReserve(key.nation),
            coins,
            TransferKind::Transfer,
        );
        assert_eq!(paid, coins, "company tax cash was held at collection");
    }
}

pub(super) fn hold_advance(world: &mut WorldState, period: TaxPeriodKey, debt: &Debt, paid: i64) {
    if ledger(world).periods.contains_key(&period) {
        let key = SettlementKey::from_debt(debt).expect("company tax advance key");
        hold_cash(world, key, paid);
    }
}

fn distribute(world: &mut WorldState, nodes: &NodeTable, key: SettlementKey, part: PeriodCash) {
    let record = ledger(world).periods[&part.period];
    let shares = world.get::<NobleState>().allotted_tax_shares(
        nodes,
        record.headquarters,
        part.principal,
        record.state_permille,
    );
    let state = part.principal - shares.iter().map(|&(_, coins)| coins).sum::<i64>();
    let payer = key.hold(world);
    let state_paid = transfer(
        world,
        payer,
        Account::BankReserve(key.nation),
        state,
        TransferKind::CompanyTaxDistribution,
    );
    assert_eq!(state_paid, state, "state share was held at collection");
    for (house, amount) in shares.into_iter().filter(|&(_, amount)| amount > 0) {
        let paid = transfer(
            world,
            payer,
            Account::Noble(house),
            amount,
            TransferKind::CompanyTaxDistribution,
        );
        assert_eq!(paid, amount, "noble share was held at collection");
    }
}

/// One period's assessment and actual advance, before treasury-level netting.
pub(super) struct AssessedPeriod {
    pub period: TaxPeriodKey,
    pub assessed: i64,
    pub advanced: i64,
}

fn offset_held_advance(
    basis: &mut BTreeMap<TaxPeriodKey, i64>,
    advance: TaxPeriodKey,
    deficit: TaxPeriodKey,
    coins: i64,
) -> i64 {
    if !basis.contains_key(&advance) {
        return 0;
    }
    match basis.get_mut(&deficit) {
        Some(amount_paid) => {
            *amount_paid += coins;
            0
        }
        None => coins,
    }
}

fn offset_treasury_balances(
    basis: &mut BTreeMap<TaxPeriodKey, i64>,
    excess: &mut [PeriodCash],
    need: &mut [PeriodCash],
) -> i64 {
    let mut transfer_to_legacy = 0;
    let mut supply = excess.iter_mut().peekable();
    for debit in need {
        while debit.principal > 0 {
            let Some(credit) = supply.peek_mut() else {
                break;
            };
            let amount = debit.principal.min(credit.principal);
            transfer_to_legacy += offset_held_advance(basis, credit.period, debit.period, amount);
            credit.principal -= amount;
            debit.principal -= amount;
            if credit.principal == 0 {
                supply.next();
            }
        }
    }
    transfer_to_legacy
}

/// Preserve the original net cash payment per treasury and the individual period tax bases.
/// Within a treasury, the oldest surplus funds the oldest deficit first.
pub(super) fn settle(
    world: &mut WorldState,
    nodes: &NodeTable,
    key: SettlementKey,
    periods: Vec<AssessedPeriod>,
) {
    let mut basis = BTreeMap::<TaxPeriodKey, i64>::new();
    let mut excess = Vec::<PeriodCash>::new();
    let mut need = Vec::<PeriodCash>::new();
    for part in periods {
        let period = part.period;
        if ledger(world).periods.contains_key(&period) {
            basis.insert(period, part.advanced.min(part.assessed));
        }
        let balance = part.advanced - part.assessed;
        if balance > 0 {
            excess.push(PeriodCash {
                period,
                principal: balance,
            });
        } else if balance < 0 {
            need.push(PeriodCash {
                period,
                principal: -balance,
            });
        }
    }
    if basis.is_empty() {
        return;
    }
    let transfer_to_legacy = offset_treasury_balances(&mut basis, &mut excess, &mut need);
    release_cash(world, key, transfer_to_legacy);
    let distributions: Vec<_> = basis
        .into_iter()
        .filter(|&(_, coins)| coins > 0)
        .map(|(period, coins)| PeriodCash {
            period,
            principal: coins,
        })
        .collect();
    if excess.iter().any(|part| part.principal > 0) {
        let held_refund = excess
            .iter()
            .filter(|part| ledger(world).periods.contains_key(&part.period))
            .map(|part| part.principal)
            .sum();
        ledger_mut(world).refunds.insert(
            key,
            Refund {
                held_refund,
                distributions,
            },
        );
        return;
    }
    need.retain(|part| part.principal > 0);
    if !need.is_empty()
        && (!distributions.is_empty()
            || need
                .iter()
                .any(|part| ledger(world).periods.contains_key(&part.period)))
    {
        ledger_mut(world).tax_arrears.insert(
            key,
            Payment {
                arrears: need,
                distributions,
            },
        );
        return;
    }
    for part in distributions {
        distribute(world, nodes, key, part);
    }
}

/// Distribute only the principal that actually reached the original treasury.
pub(crate) fn record_company_tax_payment(
    world: &mut WorldState,
    nodes: &NodeTable,
    debt: &Debt,
    paid: i64,
) {
    let Some(key) = SettlementKey::from_debt(debt) else {
        return;
    };
    let Some(mut payment) = ledger_mut(world).tax_arrears.remove(&key) else {
        return;
    };
    let mut held: BTreeMap<_, _> = payment
        .distributions
        .drain(..)
        .map(|part| (part.period, part.principal))
        .collect();
    let mut left = paid.min(payment.principal());
    for part in &mut payment.arrears {
        let coins = left.min(part.principal);
        if coins == 0 {
            break;
        }
        if ledger(world).periods.contains_key(&part.period) {
            hold_cash(world, key, coins);
            *held.entry(part.period).or_default() += coins;
        }
        part.principal -= coins;
        left -= coins;
    }
    assert_eq!(
        left, 0,
        "cash tax payment must discharge assessed principal"
    );
    for (period, coins) in held {
        distribute(
            world,
            nodes,
            key,
            PeriodCash {
                period,
                principal: coins,
            },
        );
    }
    payment.arrears.retain(|part| part.principal > 0);
    if !payment.arrears.is_empty() {
        ledger_mut(world).tax_arrears.insert(key, payment);
    }
}

/// Release only the attributed principal to the original treasury for its existing refund path.
pub(super) fn release_for_refund(world: &mut WorldState, debt: &Debt) -> i64 {
    let Some(key) = SettlementKey::from_debt(debt) else {
        return 0;
    };
    let released = ledger(world)
        .refunds
        .get(&key)
        .map_or(0, |refund| refund.held_refund);
    release_cash(world, key, released);
    released
}

pub(super) fn record_refund(
    world: &mut WorldState,
    nodes: &NodeTable,
    debt: &Debt,
    released: i64,
    paid: i64,
) {
    let Some(key) = SettlementKey::from_debt(debt) else {
        return;
    };
    let Some(mut refund) = ledger_mut(world).refunds.remove(&key) else {
        return;
    };
    refund.held_refund = (released - paid).max(0);
    if paid < debt.outstanding {
        hold_cash(world, key, refund.held_refund);
        ledger_mut(world).refunds.insert(key, refund);
    } else {
        assert_eq!(refund.held_refund, 0);
        for part in refund.distributions {
            distribute(world, nodes, key, part);
        }
    }
}

/// A row takes over `coins` of a tax debt. What it pays goes to the treasury alone, so this part
/// loses its attribution to the company's periods.
pub(crate) fn pass_company_tax_allotment(world: &mut WorldState, debt: &Debt, coins: i64) {
    let Some(key) = SettlementKey::from_debt(debt).filter(|_| debt.kind == DebtKind::Tax) else {
        return;
    };
    let arrears = &mut ledger_mut(world).tax_arrears;
    let Some(payment) = arrears.get_mut(&key) else {
        return;
    };
    let mut left = coins;
    for part in payment.arrears.iter_mut().rev() {
        let passed = left.min(part.principal);
        part.principal -= passed;
        left -= passed;
    }
    payment.arrears.retain(|part| part.principal > 0);
    if payment.arrears.is_empty() {
        arrears.remove(&key);
    }
}

pub(crate) fn discard_company_tax_allotment(world: &mut WorldState, debt: &Debt) {
    if debt.kind == DebtKind::Tax {
        if let Some(key) = SettlementKey::from_debt(debt) {
            ledger_mut(world).tax_arrears.remove(&key);
        }
    }
}

use crate::agents::contracts::FacilityRefs;

impl AllotmentLedger {
    pub(super) fn visit_facility_refs(&self, refs: &mut FacilityRefs<'_>) {
        let Self {
            periods: _, // Companion records of the tax periods, also pruned with them.
            cash: _,    // IDs of treasury holds.
            tax_arrears,
            refunds,
        } = self;
        let taxes = tax_arrears.values().flat_map(
            |Payment {
                 arrears,
                 distributions,
             }| { arrears.iter().chain(distributions) },
        );
        let refunds = refunds.values().flat_map(
            |Refund {
                 held_refund: _,
                 distributions,
             }| { distributions },
        );
        for PeriodCash {
            period:
                TaxPeriodKey {
                    taxpayer,
                    start_turn: _,
                },
            principal,
        } in taxes.chain(refunds)
        {
            if *principal > 0 {
                refs.account(*taxpayer, "company_tax.allotment.claimed_periods");
            }
        }
    }
}

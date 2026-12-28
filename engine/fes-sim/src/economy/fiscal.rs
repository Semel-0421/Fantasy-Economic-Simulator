//! A nation's fiscal state (Plan 4c package C1b; section `economy.fiscal`, version 1): expected
//! tax receipts, the debt service fund, the crown purse and the figures published each year.
//! The formulas are in `fiscal_math`.
use super::credibility::Credibility;
use super::fiscal_math::{
    debt_ratio, expected_receipts, first_estimate, pledge_again, pledge_cap, pledge_part,
    tax_cover, FIRST_ESTIMATE_WEEKS,
};
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::agents::credit_system::{state_room, state_service_due, BOND_PLAYER_HOLDER};
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::{BankState, BondTable};
use crate::clock::{SimClock, WEEKS_PER_YEAR};
use crate::context::SimContext;
use crate::error::SimError;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;
use std::sync::Arc;

/// A nation's fiscal figures as fixed at a year's close (spec A10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FiscalYear {
    /// The year the figures were fixed for; −1 before the first publication.
    pub year: i32,
    /// `E` (A1).
    pub expected: i64,
    /// Tax received in the year just ended (the first 13 weeks at the first publication).
    pub receipts: i64,
    /// Arrears and the service of the coming 52 weeks.
    pub service_due: i64,
    pub pledge_cap: i64,
    pub fund: i64,
    /// Permille; `None` without debt.
    pub tax_cover: Option<i64>,
    pub room: i64,
    /// Permille.
    pub debt_ratio: i64,
    pub arrears: i64,
    pub weeks_behind: i32,
    pub paid_from_fund: i64,
    pub paid_from_excess: i64,
    pub paid_under_target: i64,
    pub crown_received: i64,
    pub crown_granted: i64,
    pub crown_spent: i64,
}

/// Per nation index. Whole coins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fiscal {
    /// Balance of `Account::DebtFund`.
    pub fund: Vec<i64>,
    /// Balance of `Account::CrownPurse`.
    pub crown: Vec<i64>,
    /// `E` (A1).
    pub expected: Vec<i64>,
    /// Net tax of the running year; may be negative within a year.
    pub receipts_year: Vec<i64>,
    /// `R` of the year just ended.
    pub last_receipts: Vec<i64>,
    /// Unpledged net tax carried (`fiscal_math::pledge_part`).
    pub pending: Vec<i64>,
    /// Permille remainder of the pledge carried, 0..=999.
    pub remainder: Vec<i64>,
    /// Σ interest + overdue of the nation's rows after the last service.
    pub arrears: Vec<i64>,
    /// This year's service by source, and the crown purse's flows, for the view.
    pub paid_from_fund: Vec<i64>,
    pub paid_from_excess: Vec<i64>,
    pub paid_under_target: Vec<i64>,
    pub crown_received: Vec<i64>,
    pub crown_granted: Vec<i64>,
    pub crown_spent: Vec<i64>,
    /// One per nation, fixed at the year's close.
    pub published: Vec<FiscalYear>,
}

/// The `i64` fields of `FiscalYear` in struct order, `tax_cover` as −1 for `None`.
const PUBLISHED_I64: usize = 14;

impl FiscalYear {
    fn i64_fields(&self) -> [i64; PUBLISHED_I64] {
        [
            self.expected,
            self.receipts,
            self.service_due,
            self.pledge_cap,
            self.fund,
            self.tax_cover.unwrap_or(-1),
            self.room,
            self.debt_ratio,
            self.arrears,
            self.paid_from_fund,
            self.paid_from_excess,
            self.paid_under_target,
            self.crown_received,
            self.crown_granted,
        ]
    }

    fn valid(&self) -> bool {
        let rest = [
            self.expected,
            self.service_due,
            self.pledge_cap,
            self.fund,
            self.room,
            self.arrears,
            self.paid_from_fund,
            self.paid_from_excess,
            self.paid_under_target,
            self.crown_received,
            self.crown_granted,
            self.crown_spent,
            i64::from(self.weeks_behind),
        ];
        self.year >= -1
            && self.tax_cover.is_none_or(|cover| cover >= 0)
            && (0..=1000).contains(&self.debt_ratio)
            && rest.iter().all(|&v| v >= 0)
    }
}

impl Fiscal {
    pub fn new(nations: usize) -> Self {
        let zero = || vec![0; nations];
        Self {
            fund: zero(),
            crown: zero(),
            expected: zero(),
            receipts_year: zero(),
            last_receipts: zero(),
            pending: zero(),
            remainder: zero(),
            arrears: zero(),
            paid_from_fund: zero(),
            paid_from_excess: zero(),
            paid_under_target: zero(),
            crown_received: zero(),
            crown_granted: zero(),
            crown_spent: zero(),
            published: vec![
                FiscalYear {
                    year: -1,
                    ..FiscalYear::default()
                };
                nations
            ],
        }
    }

    pub fn nation_count(&self) -> usize {
        self.fund.len()
    }

    /// Clears what is counted per year.
    fn start_year(&mut self) {
        for counter in [
            &mut self.receipts_year,
            &mut self.paid_from_fund,
            &mut self.paid_from_excess,
            &mut self.paid_under_target,
            &mut self.crown_received,
            &mut self.crown_granted,
            &mut self.crown_spent,
        ] {
            counter.fill(0);
        }
    }

    fn columns(&self) -> [&Vec<i64>; 14] {
        [
            &self.fund,
            &self.crown,
            &self.expected,
            &self.receipts_year,
            &self.last_receipts,
            &self.pending,
            &self.remainder,
            &self.arrears,
            &self.paid_from_fund,
            &self.paid_from_excess,
            &self.paid_under_target,
            &self.crown_received,
            &self.crown_granted,
            &self.crown_spent,
        ]
    }

    fn columns_mut(&mut self) -> [&mut Vec<i64>; 14] {
        [
            &mut self.fund,
            &mut self.crown,
            &mut self.expected,
            &mut self.receipts_year,
            &mut self.last_receipts,
            &mut self.pending,
            &mut self.remainder,
            &mut self.arrears,
            &mut self.paid_from_fund,
            &mut self.paid_from_excess,
            &mut self.paid_under_target,
            &mut self.crown_received,
            &mut self.crown_granted,
            &mut self.crown_spent,
        ]
    }

    fn valid(&self) -> bool {
        let non_negative = [
            &self.fund,
            &self.crown,
            &self.expected,
            &self.arrears,
            &self.paid_from_fund,
            &self.paid_from_excess,
            &self.paid_under_target,
            &self.crown_received,
            &self.crown_granted,
            &self.crown_spent,
        ];
        non_negative.iter().all(|c| c.iter().all(|&v| v >= 0))
            && self.remainder.iter().all(|r| (0..=999).contains(r))
            && self.published.iter().all(FiscalYear::valid)
    }
}

impl Component for Fiscal {
    fn key(&self) -> &'static str {
        "economy.fiscal"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for column in self.columns() {
            write_i64s(w, column);
        }
        let years: Vec<i32> = self.published.iter().map(|p| p.year).collect();
        write_i32s(w, &years);
        for field in 0..PUBLISHED_I64 {
            let column: Vec<i64> = self
                .published
                .iter()
                .map(|p| p.i64_fields()[field])
                .collect();
            write_i64s(w, &column);
            if field == 8 {
                // `weeks_behind` stands after `arrears` in the struct.
                let weeks: Vec<i32> = self.published.iter().map(|p| p.weeks_behind).collect();
                write_i32s(w, &weeks);
            }
        }
        let spent: Vec<i64> = self.published.iter().map(|p| p.crown_spent).collect();
        write_i64s(w, &spent);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 1 {
            return Err(IoError::InvalidLength);
        }
        for column in self.columns_mut() {
            read_i64s(r, column)?;
        }
        let nations = self.published.len();
        let mut years = vec![0i32; nations];
        read_i32s(r, &mut years)?;
        let mut fields = vec![vec![0i64; nations]; PUBLISHED_I64];
        let mut weeks = vec![0i32; nations];
        for (field, column) in fields.iter_mut().enumerate() {
            read_i64s(r, column)?;
            if field == 8 {
                read_i32s(r, &mut weeks)?;
            }
        }
        let mut spent = vec![0i64; nations];
        read_i64s(r, &mut spent)?;
        for (n, p) in self.published.iter_mut().enumerate() {
            let f = |field: usize| fields[field][n];
            if f(5) < -1 {
                return Err(IoError::InvalidLength);
            }
            *p = FiscalYear {
                year: years[n],
                expected: f(0),
                receipts: f(1),
                service_due: f(2),
                pledge_cap: f(3),
                fund: f(4),
                tax_cover: (f(5) >= 0).then(|| f(5)),
                room: f(6),
                debt_ratio: f(7),
                arrears: f(8),
                weeks_behind: weeks[n],
                paid_from_fund: f(9),
                paid_from_excess: f(10),
                paid_under_target: f(11),
                crown_received: f(12),
                crown_granted: f(13),
                crown_spent: spent[n],
            };
        }
        if !self.valid() {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }

    fn reads_version(&self, version: i32) -> bool {
        version == 1
    }
}

/// What a coin entering a nation's wallet is (spec A2 as SC1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptClass {
    /// Taken by taxing power: it counts in `E`, the pledge and the room.
    Tax,
    /// Income of the crown's assets.
    Crown,
    /// Metal and pieces sold: plain wallet money, no tax.
    Sale,
    /// Bond proceeds.
    Debt,
    /// Money that only comes back.
    Return,
    /// The opening.
    Opening,
    /// No rule sends this kind to a wallet.
    Unexpected,
}

/// The class of a coin entering a nation's wallet. Every kind is named: a new kind does not
/// compile until it is given a class.
pub fn receipt_class(kind: TransferKind, payer: Account) -> ReceiptClass {
    use TransferKind as K;
    match kind {
        K::Tax
        | K::ShipperToll
        | K::RoadToll
        | K::Fee
        | K::LobbyFee
        | K::MiningRight
        | K::CompanyTax
        | K::CompanyTaxDistribution => ReceiptClass::Tax,
        K::Transfer if matches!(payer, Account::CompanyTaxHold(_)) => ReceiptClass::Tax,
        K::Dividend | K::Interest | K::CrownGrant => ReceiptClass::Crown,
        K::Purchase | K::MetalPurchase => ReceiptClass::Sale,
        K::BondIssue => ReceiptClass::Debt,
        // `Mint`: what reaches the wallet is the metal's cost, paid earlier from it.
        K::Mint
        | K::Transfer
        | K::Repay
        | K::Seizure
        | K::CollateralSeizure
        | K::InternalFunding
        | K::EstateRecovery => ReceiptClass::Return,
        K::Seeding => ReceiptClass::Opening,
        K::Wage
        | K::Rent
        | K::Subsidy
        | K::ShareIssue
        | K::BondRedeem
        | K::BondSale
        | K::Loan
        | K::Deposit
        | K::Withdraw
        | K::Premium
        | K::Claim
        | K::WriteOff
        | K::Construction
        | K::StorageFee
        | K::MarketCommission
        | K::FxFee
        | K::RouteFee
        | K::EscortFee
        | K::Upkeep
        | K::SurplusLevy
        | K::WeeklyWage
        | K::StolenCash
        | K::CarriageFreight
        | K::CarriageDamages
        | K::DelayPenalty
        | K::CompanyTaxRefund
        | K::AgencyCommission
        | K::AgencyPenalty
        | K::StorageReimbursement
        | K::ProfitShare
        | K::PartnerDistribution => ReceiptClass::Unexpected,
    }
}

/// A coin leaving the wallet that is tax going back or being held.
pub fn is_tax_outflow(kind: TransferKind, payee: Account) -> bool {
    match kind {
        TransferKind::CompanyTaxRefund => true,
        TransferKind::Transfer => matches!(payee, Account::CompanyTaxHold(_)),
        _ => false,
    }
}

/// Whether the coins only come back to who placed them: principal, a bond sold, units given back.
fn only_comes_back(kind: TransferKind) -> bool {
    matches!(
        kind,
        TransferKind::BondRedeem | TransferKind::BondSale | TransferKind::Withdraw
    )
}

/// Per nation, from the records of this turn only: the net tax, and the credits of the crown
/// purse but for what only comes back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeekReceipts {
    pub net_tax: Vec<i64>,
    pub crown_income: Vec<i64>,
}

/// One pass over this turn's journal records.
pub fn week_receipts(world: &mut WorldState) -> WeekReceipts {
    let nations = world.try_get::<Fiscal>().map_or(0, Fiscal::nation_count);
    let mut week = WeekReceipts {
        net_tax: vec![0; nations],
        crown_income: vec![0; nations],
    };
    let turn = world.get::<SimClock>().turn;
    let start = world.journal.week_start(turn);
    let slot = |nation: i32| usize::try_from(nation).ok().filter(|&n| n < nations);
    for (_, r) in start.records.rows(world.journal.records()) {
        if r.turn != turn || r.payer == r.payee {
            continue;
        }
        match r.payee {
            Account::BankReserve(n) if receipt_class(r.kind, r.payer) == ReceiptClass::Tax => {
                if let Some(n) = slot(n) {
                    week.net_tax[n] += r.amount;
                }
            }
            Account::CrownPurse(n) if !only_comes_back(r.kind) => {
                if let Some(n) = slot(n) {
                    week.crown_income[n] += r.amount;
                }
            }
            _ => {}
        }
        if let Account::BankReserve(n) = r.payer {
            if let Some(n) = slot(n).filter(|_| is_tax_outflow(r.kind, r.payee)) {
                week.net_tax[n] -= r.amount;
            }
        }
    }
    week
}

/// The week's net tax per nation.
pub fn week_net_tax(world: &mut WorldState) -> Vec<i64> {
    week_receipts(world).net_tax
}

/// A4: the pledged share of the week's net tax goes from the wallet to the debt fund until the fund
/// holds the service of the coming 52 weeks; what it holds above that goes back. The hold does not
/// stop it. A nation without debt sets nothing aside and carries nothing to a later bond.
fn pledge_week(world: &mut WorldState, config: &SimulationConfig, nation: usize, net: i64) {
    let n = nation as i32;
    let (wallet, fund) = (Account::BankReserve(n), Account::DebtFund(n));
    let has_debt = world
        .try_get::<BondTable>()
        .is_some_and(|bonds| bonds.issuer.contains(&!n));
    if !has_debt {
        let f = world.get_mut::<Fiscal>();
        (f.pending[nation], f.remainder[nation]) = (0, 0);
        let held = f.fund[nation];
        transfer(world, fund, wallet, held, TransferKind::InternalFunding);
        return;
    }
    let target = state_service_due(world, config, n, &[]);
    let pledge = config.fiscal.pledge_permille;
    let f = world.get::<Fiscal>();
    let need = target.saturating_sub(f.fund[nation]);
    let (coins, mut pending, mut remainder) =
        pledge_part(f.pending[nation], net, pledge, f.remainder[nation], need);
    let paid = transfer(world, wallet, fund, coins, TransferKind::InternalFunding);
    if paid < coins {
        // What the wallet could not pay is pledged again next week.
        (pending, remainder) = pledge_again(coins - paid, pledge, remainder);
    }
    let f = world.get_mut::<Fiscal>();
    f.pending[nation] = pending;
    f.remainder[nation] = remainder;
    let above = f.fund[nation] - target;
    if above > 0 {
        transfer(world, fund, wallet, above, TransferKind::InternalFunding);
    }
}

/// 8a, 8b, lead's calls: gives the wallet what it is short of its target plus the arrears, as far
/// as the purse reaches. Returns the coins.
pub(crate) fn grant_from_purse(ctx: &mut SimContext, nation: i32) -> i64 {
    let s = &ctx.services;
    let (nodes, banks) = (s.get::<NodeTable>(), s.get::<NodeBanks>());
    let excess = raw_state_excess(&ctx.world, nodes, banks, &s.database.config, nation);
    let n = nation as usize;
    let f = ctx.world.get::<Fiscal>();
    let short = f.arrears[n].saturating_sub(excess);
    give_from_purse(&mut ctx.world, nation, short)
}

/// Moves `wanted` coins from the crown's purse to the wallet, as far as the purse reaches. Returns
/// the coins.
pub(crate) fn give_from_purse(world: &mut WorldState, nation: i32, wanted: i64) -> i64 {
    let n = nation as usize;
    let coins = wanted.clamp(0, world.get::<Fiscal>().crown[n].max(0));
    let given = transfer(
        world,
        Account::CrownPurse(nation),
        Account::BankReserve(nation),
        coins,
        TransferKind::CrownGrant,
    );
    world.get_mut::<Fiscal>().crown_granted[n] += given;
    given
}

/// The close of the week (A1): called in `finish_turn` before the statistics archive the
/// journal. Returns at once without the fiscal state or the node tables.
pub(crate) fn close_week(ctx: &mut SimContext) {
    let s = &ctx.services;
    if ctx.world.try_get::<Fiscal>().is_none()
        || ctx.world.try_get::<BankState>().is_none()
        || s.try_get::<NodeTable>().is_none()
        || s.try_get::<NodeBanks>().is_none()
    {
        return;
    }
    let db = Arc::clone(&s.database);
    let keep = db.config.fiscal.expect_keep_permille;
    let (turn, week) = (ctx.clock().turn, ctx.clock().week());
    let receipts = week_receipts(&mut ctx.world);
    for (n, &net) in receipts.net_tax.iter().enumerate() {
        pledge_week(&mut ctx.world, &db.config, n, net);
        ctx.world.get_mut::<Fiscal>().crown_received[n] += receipts.crown_income[n];
        grant_from_purse(ctx, n as i32);
    }
    let fiscal = ctx.world.get_mut::<Fiscal>();
    for n in 0..fiscal.nation_count() {
        fiscal.receipts_year[n] += receipts.net_tax[n];
        if turn == FIRST_ESTIMATE_WEEKS - 1 {
            fiscal.expected[n] = first_estimate(fiscal.receipts_year[n]);
        }
        if week == 51 {
            fiscal.last_receipts[n] = fiscal.receipts_year[n];
            fiscal.expected[n] =
                expected_receipts(fiscal.expected[n], fiscal.last_receipts[n], keep);
        }
    }
    if turn == FIRST_ESTIMATE_WEEKS - 1 || week == 51 {
        publish(&mut ctx.world, &db.config, turn / WEEKS_PER_YEAR);
    }
    if week == 51 {
        ctx.world.get_mut::<Fiscal>().start_year();
    }
}

/// A10: fixes each nation's figures of `year`, after `E`.
fn publish(world: &mut WorldState, config: &SimulationConfig, year: i32) {
    let pledge = config.fiscal.pledge_permille;
    for n in 0..world.get::<Fiscal>().nation_count() {
        let nation = n as i32;
        let service_due = state_service_due(world, config, nation, &[]);
        // What a new holder may buy: the player's own test for a purchase.
        let room = state_room(world, config, nation, |x| vec![(BOND_PLAYER_HOLDER, x)]);
        let weeks_behind = world
            .try_get::<Credibility>()
            .map_or(0, |c| c.behind_weeks[n]);
        let f = world.get_mut::<Fiscal>();
        let expected = f.expected[n];
        f.published[n] = FiscalYear {
            year,
            expected,
            receipts: f.receipts_year[n],
            service_due,
            pledge_cap: pledge_cap(expected, pledge),
            fund: f.fund[n],
            tax_cover: tax_cover(service_due, expected, pledge),
            room,
            debt_ratio: debt_ratio(service_due, expected, pledge),
            arrears: f.arrears[n],
            weeks_behind,
            paid_from_fund: f.paid_from_fund[n],
            paid_from_excess: f.paid_from_excess[n],
            paid_under_target: f.paid_under_target[n],
            crown_received: f.crown_received[n],
            crown_granted: f.crown_granted[n],
            crown_spent: f.crown_spent[n],
        };
    }
}

/// At load: a state row's overdue principal is a part of its face, a company row has none, and
/// each nation's arrears are what its rows say.
pub(crate) fn validate(world: &WorldState) -> Result<(), SimError> {
    let Some(bonds) = world.try_get::<BondTable>() else {
        return Ok(());
    };
    for r in 0..bonds.count() {
        let (face, overdue, interest) = (bonds.face[r], bonds.overdue[r], bonds.interest[r]);
        let most = if bonds.issuer[r] < 0 { face } else { 0 };
        if face < 0 || interest < 0 || !(0..=most).contains(&overdue) {
            return Err(SimError::Invalid(format!(
                "Bond row {r} has a face of {face}, overdue principal {overdue} and interest \
                 {interest}."
            )));
        }
    }
    let Some(fiscal) = world.try_get::<Fiscal>() else {
        return Ok(());
    };
    for (n, &arrears) in fiscal.arrears.iter().enumerate() {
        let owed = crate::agents::credit_system::state_arrears(world, n as i32);
        if arrears != owed {
            return Err(SimError::Invalid(format!(
                "Nation {n} has arrears of {arrears}, its bond rows say {owed}."
            )));
        }
    }
    Ok(())
}

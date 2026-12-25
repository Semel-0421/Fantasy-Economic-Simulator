//! State bond service, the first payment of the week (package C1b, A5 and A6): paid without a
//! decision from the debt service fund, then from the wallet; what cannot be paid stays owed
//! with interest.
use super::banks::BankState;
use super::credit::{BondTable, CreditStats};
use super::credit_system::{pay_bond_holder, state_arrears, weekly_accrual};
use super::money_ledger::raw_state_excess;
use crate::context::SimContext;
use crate::economy::credibility::Credibility;
use crate::economy::fiscal::Fiscal;
use crate::economy::fiscal_math::share_shortfall;
use crate::error::SimError;
use crate::pipeline::{SimPhase, System};
use crate::stats::bond_evidence::{record, Change};
use crate::stats::Account;
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_data::SimulationConfig;
use std::sync::Arc;

/// `agents.debt_service`: before every other system of the week, the player's commands included.
pub struct DebtServiceSystem;

impl System for DebtServiceSystem {
    fn id(&self) -> &'static str {
        "agents.debt_service"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Commands
    }

    fn order(&self) -> i32 {
        i32::MIN
    }

    fn initialize(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        set_holds(&mut ctx.world);
        Ok(())
    }

    /// The hold is not saved: it follows the arrears, which are.
    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        set_holds(&mut ctx.world);
        Ok(())
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let s = &ctx.services;
        let (Some(nodes), Some(banks)) = (s.try_get::<NodeTable>(), s.try_get::<NodeBanks>())
        else {
            return Ok(());
        };
        if ctx.world.try_get::<BondTable>().is_none() {
            return Ok(());
        }
        let Some(nations) = ctx.world.try_get::<Fiscal>().map(Fiscal::nation_count) else {
            return Ok(());
        };
        let db = Arc::clone(&s.database);
        let mut paid = 0;
        for n in 0..nations {
            // The target is read with the hold off: this step alone pays while it stands.
            hold(&mut ctx.world, n, false);
            let excess = raw_state_excess(&ctx.world, nodes, banks, &db.config, n as i32);
            paid += NationService::new(&mut ctx.world, &db.config, n, excess).run();
        }
        ctx.services.get_mut::<CreditStats>().bonds_paid += paid;
        Ok(())
    }
}

fn hold(world: &mut WorldState, nation: usize, held: bool) {
    let Some(bank) = world.try_get_mut::<BankState>() else {
        return;
    };
    if bank.debt_hold.len() <= nation {
        bank.debt_hold.resize(nation + 1, false);
    }
    bank.debt_hold[nation] = held;
}

/// Every nation's hold from its arrears.
fn set_holds(world: &mut WorldState) {
    let Some(fiscal) = world.try_get::<Fiscal>() else {
        return;
    };
    let behind: Vec<bool> = fiscal.arrears.iter().map(|&owed| owed > 0).collect();
    for (nation, held) in behind.into_iter().enumerate() {
        hold(world, nation, held);
    }
}

/// Where a payment comes from, in the order the sources are drawn.
const FUND: usize = 0;
const EXCESS: usize = 1;
const UNDER_TARGET: usize = 2;

/// One nation's service of one week.
struct NationService<'a> {
    world: &'a mut WorldState,
    config: &'a SimulationConfig,
    nation: usize,
    issuer: i32,
    /// Each source's account and the coins it may still give.
    sources: [(Account, i64); 3],
    paid: [i64; 3],
}

impl<'a> NationService<'a> {
    fn new(
        world: &'a mut WorldState,
        config: &'a SimulationConfig,
        nation: usize,
        excess: i64,
    ) -> Self {
        let n = nation as i32;
        let fund = world.get::<Fiscal>().fund[nation].max(0);
        let wallet = world.get::<BankState>().reserve[nation].max(0);
        let above = excess.clamp(0, wallet);
        let reserve = Account::BankReserve(n);
        Self {
            world,
            config,
            nation,
            issuer: !n,
            sources: [
                (Account::DebtFund(n), fund),
                (reserve, above),
                (reserve, wallet - above),
            ],
            paid: [0; 3],
        }
    }

    /// Returns the coins paid.
    fn run(mut self) -> i64 {
        let rows = self.rows();
        let owed: Vec<i64> = rows.iter().map(|&r| self.charge(r)).collect();
        let available = self.sources.iter().map(|s| s.1).sum();
        let parts = share_shortfall(&owed, available);
        for ((&r, &owed), &part) in rows.iter().zip(&owed).zip(&parts) {
            self.pay(r, owed, part);
        }
        self.remove_paid_off(&rows);
        self.close()
    }

    fn rows(&self) -> Vec<usize> {
        let bonds = self.world.get::<BondTable>();
        (0..bonds.count())
            .filter(|&r| bonds.issuer[r] == self.issuer)
            .collect()
    }

    /// The week's interest and part fall due on row `r`; what the row is owed.
    fn charge(&mut self, r: usize) -> i64 {
        let bonds = self.world.get::<BondTable>();
        let (face, interest) = (bonds.face[r], bonds.interest[r]);
        // Unpaid interest bears interest (A5).
        let accrued = weekly_accrual(self.world, self.config, self.issuer, face + interest);
        let weeks = i64::from(self.config.state_bond_weeks).max(1);
        let bonds = self.world.get_mut::<BondTable>();
        let part = (face / weeks)
            .max(fes_data::money::LEAST_STATE_PRINCIPAL)
            .min(face - bonds.overdue[r])
            .max(0);
        bonds.interest[r] += accrued;
        bonds.overdue[r] += part;
        bonds.interest[r] + bonds.overdue[r]
    }

    /// Pays `part` of what row `r` is owed, interest before principal, source after source.
    fn pay(&mut self, r: usize, owed: i64, part: i64) {
        let bonds = self.world.get::<BondTable>();
        let holder = bonds.holder[r];
        let mut interest = part.min(bonds.interest[r]);
        let mut face = part - interest;
        let (mut to_interest, mut to_face) = (0, 0);
        for source in [FUND, EXCESS, UNDER_TARGET] {
            let (payer, left) = self.sources[source];
            let want_interest = interest.min(left);
            let want_face = face.min(left - want_interest);
            if want_interest + want_face <= 0 {
                continue;
            }
            let wants = (want_interest, want_face);
            let paid = pay_bond_holder(self.world, holder, self.issuer, payer, wants);
            self.sources[source].1 -= paid.0 + paid.1;
            self.paid[source] += paid.0 + paid.1;
            (interest, face) = (interest - paid.0, face - paid.1);
            (to_interest, to_face) = (to_interest + paid.0, to_face + paid.1);
        }
        let bonds = self.world.get_mut::<BondTable>();
        bonds.interest[r] -= to_interest;
        bonds.face[r] -= to_face;
        bonds.overdue[r] -= to_face;
        if to_interest + to_face >= owed {
            bonds.behind_weeks[r] = 0;
        } else {
            bonds.behind_weeks[r] += 1;
        }
        record(self.world, self.issuer, Change::Redemption, to_face);
    }

    fn remove_paid_off(&mut self, rows: &[usize]) {
        let bonds = self.world.get_mut::<BondTable>();
        // From the last row down: a removal moves only a later row.
        for &r in rows.iter().rev() {
            if bonds.face[r] <= 0 && bonds.interest[r] <= 0 && bonds.overdue[r] <= 0 {
                bonds.remove_row_swap_back(r);
            }
        }
    }

    /// Writes the year's sources, the arrears and whether the nation is behind.
    fn close(self) -> i64 {
        let arrears = state_arrears(self.world, self.nation as i32);
        let fiscal = self.world.get_mut::<Fiscal>();
        fiscal.paid_from_fund[self.nation] += self.paid[FUND];
        fiscal.paid_from_excess[self.nation] += self.paid[EXCESS];
        fiscal.paid_under_target[self.nation] += self.paid[UNDER_TARGET];
        fiscal.arrears[self.nation] = arrears;
        if let Some(cred) = self.world.try_get_mut::<Credibility>() {
            cred.behind_now[self.nation] = u8::from(arrears > 0);
        }
        hold(self.world, self.nation, arrears > 0);
        self.paid.iter().sum()
    }
}

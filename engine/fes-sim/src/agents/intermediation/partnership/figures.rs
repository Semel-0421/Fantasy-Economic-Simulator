//! The derived figures of a member row and of its company (design 5.3). Pure: `assets.rs` reads
//! what they are made of.
use super::split::split;
use super::{Stake, WorkingAccount};

/// What a row holds and owes, in its own currency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowAssets {
    pub coins: i64,
    /// Own goods, each lot at the lower of its cost and its home-market value.
    pub lots: i64,
    pub lots_at_cost: i64,
    /// Coins set aside but not spent (Z).
    pub set_aside: i64,
    /// Tax book value of the vehicle.
    pub vehicle: i64,
    pub own_debts: i64,
    /// Open operating debts of the company that name the row.
    pub tagged_debts: i64,
}

#[derive(Clone, Copy)]
pub(crate) struct RowFigures<'a> {
    pub account: &'a WorkingAccount,
    pub assets: &'a RowAssets,
}

impl RowFigures<'_> {
    /// D: the row's own debts and the company's debts that name it.
    pub(crate) fn debts(&self) -> i64 {
        self.assets.own_debts + self.assets.tagged_debts
    }

    /// N: what the assets leave after the company's capital and the debts.
    pub(crate) fn left(&self) -> i64 {
        let a = self.assets;
        a.coins + self.account.held + a.set_aside + a.lots - self.account.capital - self.debts()
    }

    /// K*: the own capital that is still there.
    pub(crate) fn own_left(&self) -> i64 {
        (self.left() + self.account.lost)
            .max(0)
            .min(self.account.own)
    }

    /// P: the profit to settle.
    pub(crate) fn profit(&self) -> i64 {
        let account = self.account;
        self.assets.coins + account.held - account.capital - account.own - self.debts()
    }

    /// L: the loss measured against the limit.
    pub(crate) fn loss(&self) -> i64 {
        let a = self.assets;
        self.account.capital + self.debts()
            - self.account.held
            - a.coins
            - a.set_aside
            - a.lots_at_cost
    }

    /// h: what the row holds.
    pub(crate) fn holding(&self) -> i64 {
        let a = self.assets;
        a.coins + a.set_aside + a.lots + a.vehicle - a.own_debts
    }
}

/// A company's balance, in its own currency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CompanyFigures {
    pub coins: i64,
    pub lots: i64,
    pub set_aside: i64,
    /// What former partners owe the company.
    pub claims: i64,
    /// The sum of h − K* over its rows.
    pub rows: i64,
    pub debts: i64,
    pub capital_debts: i64,
    pub spin_off: i64,
    /// Deposits received and not yet earned.
    pub deposits: i64,
    /// Tax of the closed quarter not yet assessed.
    pub tax_due: i64,
}

impl CompanyFigures {
    /// E: the partners' equity.
    pub(crate) fn equity(&self) -> i64 {
        self.coins + self.lots + self.set_aside + self.claims + self.rows
            - self.debts
            - self.capital_debts
            - self.spin_off
            - self.deposits
            - self.tax_due
    }

    /// G: what is earned and not paid out, or the deficit.
    pub(crate) fn gain(&self, stakes: &[&Stake]) -> i64 {
        self.equity() - stakes.iter().map(|stake| stake.claim()).sum::<i64>()
    }

    /// C of each partner. A deficit is shared by the stakes without calls.
    pub(crate) fn parts(&self, stakes: &[&Stake]) -> Vec<i64> {
        let gain = self.gain(stakes);
        let changes = share_gain(gain, stakes.iter().map(|s| (s.stake, s.base)));
        stakes
            .iter()
            .zip(changes)
            .map(|(s, delta)| s.claim() + delta)
            .collect()
    }
}

/// Gain follows the stake, losses follow the original base.
pub(crate) fn share_gain(gain: i64, holdings: impl Iterator<Item = (i64, i64)>) -> Vec<i64> {
    let weights: Vec<_> = holdings
        .map(|(stake, base)| if gain < 0 { base } else { stake })
        .collect();
    split(gain.abs(), &weights)
        .into_iter()
        .map(|part| gain.signum() * part)
        .collect()
}

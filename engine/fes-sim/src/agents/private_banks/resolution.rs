//! The capital floor, the stop of new business under it, and new capital (Plan 4a Task 10, rules
//! B1, B2, N8).
use super::shares::{
    all_banks, book_capital, founding_price, fundamental_price, shares_for, Books,
};
use super::PrivateBanks;
use crate::agents::asset_prices::{Refs, PLAYER_HOLDER};
use crate::agents::share_capital::{with_desk, Desk, ShareCapital, ShareChange, ShareIssuer};
use crate::agents::share_income::{close, Holding};
use crate::agents::GroupTable;
use crate::context::SimContext;
use crate::world::WorldState;
use fes_data::SimulationConfig;

/// Whether `bank`'s book capital is under `bank.min_capital_permille` of its start capital (B1).
pub fn under_floor(world: &WorldState, r: Refs, bank: i32) -> bool {
    book_capital(world, r, bank) < capital_floor(world, &r.db.config, bank)
}

fn capital_floor(world: &WorldState, config: &SimulationConfig, bank: i32) -> i64 {
    let start = world.get::<PrivateBanks>().start_capital[bank as usize];
    start * i64::from(config.bank_min_capital_permille) / 1000
}

/// A bank was given new capital (rule B2): by an issue, or founded anew after every share was
/// cancelled unpaid. Not a paid issue by rights, which tells only its share count change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BankRecapitalised {
    pub bank: i32,
    pub nation: i32,
    /// Whether the old shares were cancelled first.
    pub anew: bool,
    /// Shares placed with the treasury and the funds; the player's right is apart.
    pub shares: i64,
    /// Coins the bank's capital received for them.
    pub coins: i64,
    pub turn: i32,
}

/// Whether `bank` was under its floor at the last weekly count: it then makes no new loan, margin
/// draw, bill advance, guarantee, cover sale or investment, and serves its customers as before.
pub fn resting(world: &WorldState, bank: i32) -> bool {
    world
        .try_get::<PrivateBanks>()
        .and_then(|b| b.weeks_under.get(bank as usize))
        .is_some_and(|&weeks| weeks > 0)
}

impl Desk<'_> {
    /// New capital (B2). With book capital above zero: a consolidation when the price is under a
    /// tenth of the founding price, then an issue at the price that brings book capital back to
    /// the start capital. Without: every share is cancelled unpaid and the bank is founded anew.
    pub fn recapitalise(&mut self, bank: i32) {
        let config = &self.r.db.config;
        let start = self.world.get::<PrivateBanks>().start_capital[bank as usize];
        let founding = founding_price(self.world, config, bank);
        let book = book_capital(self.world, self.r, bank);
        let price = fundamental_price(self.world, self.r, bank);
        let anew = book <= 0 || price.raw() <= 0;
        let before = self.world.get::<GroupTable>().cash[bank as usize];
        let shares = if anew {
            self.write_off_bank(bank);
            self.issue_shares(bank, i64::from(config.bank_shares), founding)
        } else {
            if price.raw().saturating_mul(10) < founding.raw() {
                self.consolidate_shares(bank, i64::from(config.share_regroup_ratio));
            }
            let price = fundamental_price(self.world, self.r, bank);
            self.issue_shares(bank, shares_for(price, start - book), price)
        };
        self.world.get_mut::<PrivateBanks>().weeks_under[bank as usize] = 0;
        self.mark_quarter(&Books::of(self.world, self.r, &[bank]), bank);
        let banks = self.world.get::<PrivateBanks>();
        self.events.publish(BankRecapitalised {
            bank,
            nation: banks.nation_of(bank),
            anew,
            shares,
            coins: self.world.get::<GroupTable>().cash[bank as usize] - before,
            turn: self.turn,
        });
    }

    fn write_off_bank(&mut self, bank: i32) {
        let holders = self
            .world
            .get::<super::shares::BankShareTable>()
            .holders(bank);
        let mut cancelled = 0;
        for (holder, count) in holders {
            if holder == PLAYER_HOLDER {
                // Cancelled for no coins: what they cost is a loss of the year (DEC-152).
                let nation = self.world.get::<PrivateBanks>().nation_of(bank);
                close(self.world, Holding::Bank(bank), (count, count), 0, nation);
            }
            self.cancel_shares(bank, holder, count);
            cancelled += count;
        }
        self.world
            .get_mut::<ShareCapital>()
            .rights
            .retain(|r| !(r.issuer_kind == 0 && r.issuer == bank));
        self.announce(
            ShareIssuer::Bank(bank),
            ShareChange::WriteOff,
            -cancelled,
            0,
        );
    }

    fn count_weeks_under(&mut self) {
        let weeks = self.r.db.config.bank_resolution_weeks;
        let mut books = self.all_books();
        for bank in all_banks(self.world) {
            let floor = capital_floor(self.world, &self.r.db.config, bank);
            let under = self.book(&books, bank) < floor;
            let banks = self.world.get_mut::<PrivateBanks>();
            let counter = &mut banks.weeks_under[bank as usize];
            *counter = if under { *counter + 1 } else { 0 };
            if under && *counter >= weeks {
                self.recapitalise(bank);
                books = self.all_books();
            }
        }
    }
}

/// Counts each bank's weeks under the floor and recapitalises the one that stayed there.
pub(super) fn step(ctx: &mut SimContext) {
    with_desk(ctx, |desk| desk.count_weeks_under());
}

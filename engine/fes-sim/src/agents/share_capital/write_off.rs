//! A facility lost in bankruptcy: its residual paid to every holder, the short closed and every
//! share cancelled (Plan 4a Task 10A, spec K9, K9a).
use super::companies::{own_shares, pay_for_short, pay_share_holder};
use super::{Desk, ShareCapital, ShareChange, ShareChangeRecord, ShareIssuer};
use crate::agents::asset_prices::{households_holder, share_fundamental, share_price, Refs};
use crate::agents::share_income::{close, Holding};
use crate::agents::{FacilityTable, ShareTable, ShortTable, VentureTable};
use crate::stats::{Account, TransferKind};
use crate::world::WorldState;

/// The short position on a facility being written off: its bank, shares and sale proceeds.
#[derive(Clone, Default)]
struct Short {
    /// Every seller's row: (seller, bank, shares).
    rows: Vec<(i32, i32, i64)>,
    shares: i64,
    proceeds: i64,
}

/// Keeps the price in the week of a seizure or takeover until the write-off (K9a).
pub(crate) fn note_bankruptcy_price(world: &mut WorldState, r: Refs, f: usize) {
    let price = share_price(world, r, f);
    let facilities = world.get::<FacilityTable>().count();
    let ventures = world.get::<VentureTable>().count();
    if let Some(capital) = world.try_get_mut::<ShareCapital>() {
        capital.fit(facilities, ventures, &r.db.config);
        capital.bankruptcy_price[f] = price;
    }
}

impl Desk<'_> {
    fn take_short(&mut self, f: usize) -> Short {
        let shorts = self.world.get_mut::<ShortTable>();
        let mut short = Short::default();
        // Closes the rows of every seller, the player's and the funds' (DEC-152 S3).
        while let Some(&r) = shorts.rows_of(false, f as i32).first() {
            let shares = i64::from(shorts.shares[r]);
            short.rows.push((shorts.seller[r], shorts.bank[r], shares));
            short.shares += shares;
            short.proceeds += shorts.proceeds[r];
            shorts.remove_row_swap_back(r);
        }
        short
    }

    /// Pays `residual = proceeds − loan_repaid`, from `payer`, to every holder by shares held over
    /// shares outstanding (`own` takes the group's own part, the short seller's deposit pays for
    /// the shares sold short), the rounding remainder to the largest holder; then cancels every
    /// share, closes the short and starts the count again (K9, K9a).
    pub fn write_off_facility(
        &mut self,
        f: usize,
        payer: Account,
        (proceeds, loan_repaid): (i64, i64),
        own: Account,
    ) -> ShareChangeRecord {
        self.fit();
        let issuer = ShareIssuer::Facility(f as i32);
        let nation = self.facility_nation(f);
        let out = self.count(issuer).max(1);
        let residual = (proceeds - loan_repaid).max(0);
        let per = residual / out;
        let own_count = own_shares(self.world, self.config(), f);
        let short = self.take_short(f);
        let mut holders = self.cancel_rows(f, nation, short.shares);
        holders.push((None, own_count));
        let group = self.world.get::<FacilityTable>().group[f];
        let id = |holder: Option<i32>| holder.unwrap_or(group);
        let largest =
            (0..holders.len()).max_by_key(|&i| (holders[i].1, std::cmp::Reverse(id(holders[i].0))));
        let mut player_coins = 0;
        for (i, &(holder, count)) in holders.iter().enumerate() {
            let rest = if Some(i) == largest {
                residual - per * out
            } else {
                0
            };
            let paid = self.pay_residual(nation, (payer, own), holder, count * per + rest);
            if holder == Some(crate::agents::asset_prices::PLAYER_HOLDER) {
                player_coins += paid;
                close(
                    self.world,
                    Holding::Facility(f as i32),
                    (count, count),
                    paid,
                    nation,
                );
            }
        }
        let mut cost = 0;
        for &(seller, bank, shares) in &short.rows {
            let owed = shares * per;
            let payment = (seller, bank, nation);
            let r_turn = (self.r, self.turn);
            let paid = pay_for_short(self.world, self.offers, r_turn, payment, owed, false);
            cost += paid;
            if seller == crate::agents::asset_prices::PLAYER_HOLDER {
                close(
                    self.world,
                    Holding::ShortFacility(f as i32),
                    (shares, shares),
                    paid,
                    nation,
                );
            }
        }
        let capital = self.world.get_mut::<ShareCapital>();
        capital
            .rights
            .retain(|r| (r.issuer_kind, r.issuer) != issuer.code());
        let before = std::mem::take(&mut capital.bankruptcy_price[f]);
        let price_before = if before > 0 { before } else { per };
        let record = ShareChangeRecord {
            proceeds,
            loan_repaid,
            residual,
            price_before,
            holders_loss: (price_before - per) * (out + short.shares),
            short_shares: short.shares,
            short_gain: (price_before - per) * short.shares,
            short_realised: short.proceeds - cost,
            ..self.restart_count(f, out, player_coins)
        };
        *self
            .world
            .get_mut::<ShareCapital>()
            .records
            .last_mut()
            .expect("the record") = record;
        record
    }

    /// Removes every row of `f`, returning each holder with the shares it holds itself (the
    /// households' row less the shares sold short to them).
    fn cancel_rows(&mut self, f: usize, nation: i32, short: i64) -> Vec<(Option<i32>, i64)> {
        let fi = f as i32;
        let table = self.world.get_mut::<ShareTable>();
        let mut holders = Vec::new();
        let mut r = 0;
        while r < table.count() {
            if table.facility[r] != fi {
                r += 1;
                continue;
            }
            let lent = if table.holder[r] == households_holder(nation) {
                short
            } else {
                0
            };
            holders.push((Some(table.holder[r]), i64::from(table.count[r]) - lent));
            table.remove_row_swap_back(r);
        }
        holders
    }

    fn pay_residual(
        &mut self,
        nation: i32,
        (payer, own): (Account, Account),
        holder: Option<i32>,
        amount: i64,
    ) -> i64 {
        match holder {
            Some(holder) => pay_share_holder(
                self.world,
                nation,
                (payer, holder),
                amount,
                TransferKind::Transfer,
            ),
            None if own == payer => 0,
            None => crate::stats::transfer(self.world, payer, own, amount, TransferKind::Transfer),
        }
    }

    /// The write-off's event and record; the facility starts again with the starting count, all
    /// its group's, at a new reference price.
    fn restart_count(&mut self, f: usize, out: i64, player_coins: i64) -> ShareChangeRecord {
        let issuer = ShareIssuer::Facility(f as i32);
        self.change_count(issuer, ShareChange::WriteOff, -out, (0, player_coins));
        let start = self.config().facility_shares;
        self.world.get_mut::<ShareCapital>().facility_shares[f] = start;
        let reference = share_fundamental(self.world, self.r, f);
        let capital = self.world.get_mut::<ShareCapital>();
        capital.facility_reference[f] = reference;
        *capital.records.last().expect("the record")
    }
}

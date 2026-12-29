//! A maker's own load fills the orders its guild received where it arrives, before the shelf
//! (regional guilds design 8.3, RB6). No load is sent because of an order.
use super::job::{u, DetailedJob};
use crate::agents::cargo::CargoLot;
use crate::agents::requests::{request_id, Poster, Request};
use crate::stats::{Account, TransferKind};

impl DetailedJob<'_> {
    /// What is left of a lot for the shelf of `node`. Only a member of the guild that received the
    /// order answers it, and only where the place's coins are its own.
    pub(super) fn fill_orders_with(
        &mut self,
        (node, good): (i32, i32),
        owner: Account,
        mut lot: CargoLot,
    ) -> Option<CargoLot> {
        let Account::Facility(maker) = owner else {
            return Some(lot);
        };
        let local = self.carriage_currency(owner) == self.p.continent[u(node)];
        if lot.on_order || !local || !self.s.board.on_order(node, good) {
            return Some(lot);
        }
        let Some(guild) = (self.g.guild_of)(maker) else {
            return Some(lot);
        };
        for r in 0..self.s.board.len() {
            let q = self.s.board.requests()[r];
            let wants = (q.node, q.guild) == (node, guild) && q.wanted_goods().any(|g| g == good);
            if !wants || q.poster == Poster::Facility(maker) {
                continue;
            }
            let units = self.receive_part(r, &q, owner, (good, lot));
            if units == lot.units {
                return None;
            }
            lot = lot.without(lot.allocate(units));
        }
        Some(lot)
    }

    /// Hands the poster what it lacks of the lot and has room for; the units it paid for.
    fn receive_part(
        &mut self,
        r: usize,
        q: &Request,
        owner: Account,
        (good, lot): (i32, CargoLot),
    ) -> i32 {
        let wanted = q.open.min(i64::from(lot.units));
        let units = match q.poster {
            Poster::Facility(f) => wanted.min(self.store_room(u(f), q.good, good)),
            Poster::Town(_) => self.consign_to_town(q.node, good, wanted),
        };
        if units <= 0 {
            return 0;
        }
        let value = self.s.board.deliver_open(r, units);
        let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
        let entry = self.entry(escrow, owner, value, TransferKind::Purchase);
        let paid = self.s.transfer_from_detached(entry, &mut { value });
        assert_eq!(paid, value, "the maker takes its pay");
        self.receive_lot(q, owner, (good, lot.allocate(units as i32)), (value, true));
        units as i32
    }

    /// Room for `good` under the cap of the slot of `wanted`.
    pub(super) fn store_room(&self, f: usize, wanted: i32, good: i32) -> i64 {
        let store = &self.s.input_store;
        let held = if good == wanted {
            store.held(f, good)
        } else {
            store.held_in_any_grade(f, good)
        };
        (store.cap(f, wanted) - held).max(0)
    }
}

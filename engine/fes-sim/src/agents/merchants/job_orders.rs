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

    /// Pays coins that left the account of `q` to who brought the goods, less the luxury tax; what
    /// the seller got. `q` is the entry as it stood before they left.
    pub(super) fn pay_seller(&mut self, q: &Request, seller: Account, mut coins: i64) -> i64 {
        let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
        let (tax, state) = (self.g.order_tax)(q, coins);
        let rest = coins - tax;
        for (payee, amount, kind) in [
            (state, tax, TransferKind::Tax),
            (seller, rest, q.poster.pays_as()),
        ] {
            let entry = self.entry(escrow, payee, amount, kind);
            self.s.transfer_from_detached(entry, &mut coins);
        }
        assert_eq!(coins, 0, "all of it is paid");
        rest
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
            Poster::Facility(f) => wanted.min(self.s.input_store.room_under(u(f), q.good)),
            Poster::Town(_) => self.town_room(q.node, good, wanted),
            Poster::Site(_) => wanted,
        };
        if units <= 0 {
            return 0;
        }
        let part = lot.allocate(units as i32);
        if matches!(q.poster, Poster::Town(_)) {
            self.consign_to_town(q.node, good, &[part]);
        }
        let coins = self.s.board.deliver_open(r, units);
        let value = self.pay_seller(q, owner, coins);
        self.receive_lot(q, owner, (good, part), (value, true));
        units as i32
    }
}

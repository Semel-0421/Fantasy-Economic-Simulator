//! Coins, ranges and what traders can pay (C# `DetailedMerchantJob`: `Abroad`, `CoinsIn`, `Earn`,
//! `Spend`, `PayThere`, `MayGo`, `TradersPay`, `OfferAt`).
use super::job::{u, DetailedJob};
use crate::stats::{Account, Accrual, GoodsRecord, Record, TransferKind};
use fes_core::{Fx, WorldLevel};

/// Where a group may go from here, and whether it may sell licensed goods (C# `GroupReach`).
#[derive(Clone, Copy, Debug)]
pub struct GroupReach {
    pub licensed: bool,
    pub anchor: i32,
    pub in_range: bool,
    /// The group's own part of `may_go`, fixed for a search: large and bold enough to cross to
    /// another continent, and its two trade licences (each a hash of the seed and the group).
    pub may_cross: bool,
    pub intercontinental: bool,
    pub international: bool,
}

impl DetailedJob<'_> {
    /// The dealer's unit offer before checking available cash and resale demand.
    pub(super) fn offer_at(&self, cell: i32) -> i64 {
        i64::from(crate::economy::markets::dealer_offer(self.p.price[u(cell)]))
    }

    pub(super) fn abroad(&self, a: usize, node: i32) -> bool {
        self.p.continent[u(node)] != self.p.continent[u(self.g.home[a])]
    }

    pub(super) fn coins_in(&self, amount: i64, from: i32, to: i32) -> i64 {
        if from == to {
            return amount;
        }
        Fx::mul_int_raw(
            amount,
            self.p.coin_rate[u(from * self.r.continent_count + to)],
        )
    }

    /// Local coins at a node in the group's own, after the exchange fee abroad (DEC-008).
    pub(super) fn earn(&self, a: usize, node: i32, local: i64) -> i64 {
        if !self.abroad(a, node) {
            return local;
        }
        let home = self.p.continent[u(self.g.home[a])];
        let own = self.coins_in(local, self.p.continent[u(node)], home);
        own - Fx::mul_int_raw(own, self.r.exchange_fee_raw)
    }

    /// What local coins at a node cost in the group's own when it buys abroad.
    pub(super) fn spend(&self, a: usize, node: i32, local: i64) -> i64 {
        if !self.abroad(a, node) {
            return local;
        }
        let home = self.p.continent[u(self.g.home[a])];
        let own = self.coins_in(local, self.p.continent[u(node)], home);
        own + Fx::mul_int_raw(own, self.r.exchange_fee_raw)
    }

    pub(super) fn merchant(a: usize) -> Account {
        Account::Merchant(a as i32)
    }

    pub(super) fn household(&self, node: i32) -> Account {
        Account::Households(self.p.household_core.map_or(node, |core| core[u(node)]))
    }

    pub(super) fn state_account(&self, node: i32) -> Account {
        let purse = self.p.node_float[u(node)];
        if u(purse) < self.s.bank_reserve.len() {
            Account::BankReserve(purse)
        } else {
            Account::InternationalReserve(self.p.continent[u(node)])
        }
    }

    pub(super) fn entry(
        &self,
        payer: Account,
        payee: Account,
        amount: i64,
        kind: TransferKind,
    ) -> Record {
        Record {
            payer,
            payee,
            amount,
            kind,
            turn: self.r.turn,
        }
    }

    pub(super) fn pay(
        &mut self,
        payer: Account,
        payee: Account,
        amount: i64,
        kind: TransferKind,
    ) -> i64 {
        self.s.transfer(self.entry(payer, payee, amount, kind))
    }

    pub(super) fn unpaid(
        &mut self,
        payer: Account,
        payee: Account,
        amount: i64,
        kind: TransferKind,
    ) {
        self.s.journal.accrue(Accrual {
            week: self.r.turn,
            payer,
            payee,
            amount,
            kind,
        });
    }

    pub(super) fn goods(
        &mut self,
        seller: Account,
        buyer: Account,
        good: i32,
        qty: i64,
        value: i64,
    ) {
        self.s.journal.record_goods(GoodsRecord {
            seller,
            buyer,
            good,
            qty,
            value,
            turn: self.r.turn,
        });
    }

    /// Pay in the group's currency or settle through the two international banks.
    pub(super) fn pay_there(
        &mut self,
        a: usize,
        node: i32,
        payee: Account,
        own: i64,
        kind: TransferKind,
    ) -> i64 {
        let merchant = Self::merchant(a);
        if !self.abroad(a, node) {
            return self.pay(merchant, payee, own, kind);
        }
        let home = self.p.continent[u(self.g.home[a])];
        let here = self.p.continent[u(node)];
        let converted = |own| {
            let gross = self.coins_in(own, home, here);
            gross - Fx::mul_int_raw(gross, self.r.exchange_fee_raw)
        };
        let mut low = 0;
        let mut high = own.min(self.s.cash[a]).max(0);
        let reserve = self.s.international[u(here)];
        while low < high {
            let mid = low + (high - low + 1) / 2;
            if converted(mid) <= reserve {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        let local = converted(low);
        if local <= 0 {
            return 0;
        }
        let first = self.s.journal.records().len();
        let paid = self.pay(merchant, Account::InternationalReserve(home), low, kind);
        assert_eq!(paid, low);
        if payee != Account::InternationalReserve(here) {
            assert_eq!(
                self.pay(Account::InternationalReserve(here), payee, local, kind),
                local
            );
        }
        self.s.journal.link_foreign(home, here, first);
        paid
    }

    /// The group's part of `may_go`, worked out once per search (C# evaluates it per route).
    pub(super) fn may_cross(&self, a: usize) -> bool {
        let range = self.g.traits.range_level[usize::from(self.g.trait_id[a])];
        self.r.cross_level >= 0
            && i32::from(self.g.scale[a]) <= self.r.cross_level
            && (range <= WorldLevel::Nation as i32 || self.p.node_port[u(self.g.home[a])] != 0)
    }

    /// Within its range at home, anywhere once abroad, and between continents only if large and
    /// bold enough (DEC-066, DEC-096).
    pub(super) fn may_go(&self, a: usize, at: i32, to: i32, reach: &GroupReach) -> bool {
        let c = self.p.continent;
        let home = self.g.home[a];
        if c[u(to)] != c[u(at)] {
            return reach.may_cross && (c[u(to)] == c[u(home)] || reach.intercontinental);
        }
        let row = self.p.license_row;
        if row[u(to)] != row[u(at)] && row[u(to)] != row[u(home)] && !reach.international {
            return false;
        }
        !reach.in_range || self.abroad(a, at) || self.within(to, reach.anchor)
    }

    pub(super) fn trader_cash(&self, node: i32) -> i64 {
        let dealer = self.p.dealer[u(node)];
        if dealer < 0 {
            0
        } else {
            self.s.group_cash[u(dealer)].max(0)
        }
    }

    /// A fair lot needs a funded market buyer or domestic households with cash and unmet need.
    pub(super) fn traders_pay(&self, a: usize, node: i32, cell: i32, price: i64) -> bool {
        let units = i64::from(self.r.judge_coin_units);
        if units <= 0 {
            return true;
        }
        let lot = units * price;
        if self.trader_cash(node) >= lot {
            return true;
        }
        let Account::Households(owner) = self.household(node) else {
            unreachable!()
        };
        !self.abroad(a, node)
            && self.x.household_need[u(cell)] >= units
            && self.s.household_cash[u(owner)] >= lot
    }
}

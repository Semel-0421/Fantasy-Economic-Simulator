//! Coins, ranges and what traders can pay (C# `DetailedMerchantJob`: `Abroad`, `CoinsIn`, `Earn`,
//! `Spend`, `PayThere`, `MayGo`, `Payable`, `SellForBill`, `TradersPay`, `OfferAt`).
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

/// C# `BillHolders.Bank`.
pub const BILL_HOLDER_BANK: i32 = -1;

impl DetailedJob<'_> {
    /// What traders pay a seller per unit: the price less their margin (DEC-098).
    pub(super) fn offer_at(&self, cell: i32) -> i64 {
        let price = i64::from(self.p.price[u(cell)]);
        price - Fx::mul_int_raw(price, self.r.spread_raw)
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
        let first = self.s.journal.records().len();
        let paid = self.pay(merchant, Account::InternationalReserve(home), own, kind);
        let local = self.coins_in(paid, home, here);
        let local = local - Fx::mul_int_raw(local, self.r.exchange_fee_raw);
        self.pay(Account::InternationalReserve(here), payee, local, kind);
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

    /// As much of a sum as the traders of a node can pay in coins, then in bills at home (DEC-097).
    pub(super) fn payable(&self, a: usize, node: i32, value: i64) -> i64 {
        let purse = u(self.p.node_float[u(node)]);
        let coins = value.min(self.s.float[purse].max(0));
        if self.abroad(a, node) || self.no_bills(a) {
            return coins;
        }
        let billed = (value - coins).min(self.s.bill_room[purse]);
        coins + billed - Fx::mul_int_raw(billed, self.r.bill_discount_raw)
    }

    /// Traders who cannot pay give a bill; the bank pays the seller at a discount as far as it has
    /// room, or the seller holds it to maturity (DEC-097). Returns the coins received now.
    pub(super) fn sell_for_bill(&mut self, a: usize, purse: i32, face: i64) -> i64 {
        let p = u(purse);
        self.s.bill_room[p] -= face;
        self.x.bill_stats[0] += face;
        let discounted = face - Fx::mul_int_raw(face, self.r.bill_discount_raw);
        let bank = self.s.bill_bank_room[p] >= discounted;
        self.s
            .bill_holder
            .push(if bank { BILL_HOLDER_BANK } else { a as i32 });
        self.s.bill_purse.push(purse);
        self.s.bill_face.push(face);
        self.s.bill_due.push(self.r.turn + self.r.bill_weeks);
        if !bank {
            return 0;
        }
        self.s.bill_bank_room[p] -= discounted;
        let paid = self.pay(
            Account::BankReserve(purse),
            Self::merchant(a),
            discounted,
            TransferKind::Loan,
        );
        self.x.bill_stats[1] += paid;
        paid
    }

    /// Whether the traders of a market can pay for a fair lot at this price, in coins or at home
    /// in bills (DEC-096); households who wish for a necessity pay as well at home (DEC-124).
    pub(super) fn traders_pay(&self, a: usize, node: i32, cell: i32, price: i64) -> bool {
        let units = i64::from(self.r.judge_coin_units);
        if units <= 0 {
            return true;
        }
        let lot = units * price;
        let purse = u(self.p.node_float[u(node)]);
        let abroad = self.abroad(a, node);
        if self.s.float[purse] >= lot
            || (!abroad && !self.no_bills(a) && self.s.bill_room[purse] >= lot)
        {
            return true;
        }
        !abroad && self.x.household_need[u(cell)] >= units && self.s.household_cash[u(node)] >= lot
    }
}

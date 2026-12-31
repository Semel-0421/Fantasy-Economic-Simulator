//! Coins, ranges and what traders can pay (C# `DetailedMerchantJob`: `Abroad`, `CoinsIn`, `Earn`,
//! `Spend`, `PayThere`, `MayGo`, `TradersPay`, `OfferAt`).
use super::job::{u, DetailedJob, JobState};
use crate::agents::cargo::CargoLot;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::economy::settlement::exchange::{
    principal_within, source_to_cover, ExchangeFill, ExchangeLedger, ExchangePayment, FeePayer,
};
use crate::stats::{Account, Accrual, GoodsRecord, Journal, Record, TransferKind};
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
    /// The next marginal unit's bid from the schedule prepared with the world intact.
    pub(super) fn offer_at(&self, cell: i32) -> i64 {
        self.x.wholesale_bids.get(&u(cell)).map_or(0, |schedule| {
            schedule
                .quote(1, self.s.group_cash[u(schedule.dealer)])
                .price
        })
    }

    pub(super) fn wholesale_value(&self, cell: i32, ahead: i64, units: i64, cash: i64) -> i64 {
        self.x
            .wholesale_bids
            .get(&u(cell))
            .map_or(0, |schedule| schedule.proceeds(ahead, units, cash))
    }

    pub(super) fn household_units(&self, a: usize, node: i32, cell: i32, units: i64) -> i64 {
        let price = i64::from(self.p.price[u(cell)]);
        if price <= 0 || self.abroad(a, node) {
            return 0;
        }
        let Account::Households(owner) = self.household(node) else {
            unreachable!()
        };
        units
            .min(self.x.household_need.get(u(cell)).copied().unwrap_or(0))
            .min(self.s.household_cash[u(owner)].max(0) / price)
    }

    /// What `units` bring in `cell` after `ahead` units already consigned there in the same
    /// valuation: households first, then the facilities' room, the dealer for the rest. Also
    /// returns the units consigned.
    pub(super) fn local_sale_value(
        &self,
        a: usize,
        node: i32,
        cell: i32,
        units: i64,
        ahead: i64,
    ) -> (i64, i64) {
        let retail = self.household_units(a, node, cell, units);
        let left = self.consign_units(a, node, cell, units - retail, ahead);
        let rest = (retail, units - retail - left);
        let value = retail * i64::from(self.p.price[u(cell)])
            + self.x.consign.value(u(cell), ahead, left)
            + self.dealer_value(cell, rest, self.trader_cash(node), ahead + left);
        (value, left)
    }

    /// How many of `units` the group would consign in `cell` after `ahead` others: within what
    /// the facilities lack, and only where a consigned unit beats the dealer's offer.
    pub(super) fn consign_units(
        &self,
        a: usize,
        node: i32,
        cell: i32,
        units: i64,
        ahead: i64,
    ) -> i64 {
        if self.consign_value(a, node, cell) > self.offer_at(cell) {
            units.min(self.x.consign.units(u(cell)) - ahead).max(0)
        } else {
            0
        }
    }

    /// `wholesale_value` of `units` after `ahead` once `consigned` units lie on the shelf for the
    /// facilities: the dealer no longer bids for those.
    pub(super) fn dealer_value(
        &self,
        cell: i32,
        (ahead, units): (i64, i64),
        cash: i64,
        consigned: i64,
    ) -> i64 {
        if consigned <= 0 {
            return self.wholesale_value(cell, ahead, units, cash);
        }
        self.x.wholesale_bids.get(&u(cell)).map_or(0, |schedule| {
            let mut schedule = schedule.clone();
            schedule.yield_facility(consigned);
            schedule.proceeds(ahead, units, cash)
        })
    }

    pub(super) fn sale_unit_price(&self, a: usize, node: i32, cell: i32) -> i64 {
        if self.household_units(a, node, cell, 1) > 0 {
            i64::from(self.p.price[u(cell)])
        } else {
            self.offer_at(cell).max(self.consign_value(a, node, cell))
        }
    }

    /// What households or the dealer pay for the next unit: no consigning for facilities.
    pub(super) fn plain_unit_price(&self, a: usize, node: i32, cell: i32) -> i64 {
        if self.household_units(a, node, cell, 1) > 0 {
            i64::from(self.p.price[u(cell)])
        } else {
            self.offer_at(cell)
        }
    }

    /// How many units the value `there` of a unit carried to `cell` holds for: where it rests on
    /// consigning for the facilities (households and the dealer pay less, `plain_cap` bounding an
    /// unknown market's price), no more than the facilities still lack.
    pub(super) fn units_worth_there(
        &self,
        a: usize,
        node: i32,
        cell: i32,
        there: i64,
        plain_cap: i64,
    ) -> i64 {
        if there <= 0 || self.consign_value(a, node, cell) <= 0 {
            return i64::MAX;
        }
        let price = i64::from(self.p.price[u(cell)]);
        let plain = if self.buyers_pay(a, node, cell, price) {
            let direct = self.plain_unit_price(a, node, cell).min(plain_cap);
            self.earn(a, node, direct.max(self.offer_at(cell)))
        } else {
            0
        };
        if there > plain {
            self.x.consign.units(u(cell))
        } else {
            i64::MAX
        }
    }

    /// What the next unit the group consigns in `cell` for its facilities is worth, 0 without
    /// room; only at home on its continent, as facilities buy only from owners of their own.
    pub(super) fn consign_value(&self, a: usize, node: i32, cell: i32) -> i64 {
        if self.abroad(a, node) {
            0
        } else {
            self.x.consign.unit_value(u(cell))
        }
    }

    pub(super) fn abroad(&self, a: usize, node: i32) -> bool {
        self.p.continent[u(node)] != self.p.continent[u(self.g.home[a])]
    }

    pub(super) fn coins_in(&self, amount: i64, from: i32, to: i32) -> i64 {
        if from == to {
            return amount;
        }
        Fx::mul_int_clamped(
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
        own - Fx::mul_int_clamped(own, self.r.exchange_fee_raw)
    }

    /// What local coins at a node cost in the group's own when it buys abroad.
    pub(super) fn spend(&self, a: usize, node: i32, local: i64) -> i64 {
        if !self.abroad(a, node) {
            return local;
        }
        let home = self.p.continent[u(self.g.home[a])];
        let own = self.coins_in(local, self.p.continent[u(node)], home);
        own + Fx::mul_int_clamped(own, self.r.exchange_fee_raw)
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

    /// Households show what is fine of the goods they buy, which is counted after the job.
    pub(super) fn note_home_goods(&mut self, buyer: Account, good: i32, lot: CargoLot) {
        if matches!(buyer, Account::Households(_)) {
            self.s.home_goods.push((buyer, good, lot));
        }
    }

    /// Pay in the group's currency or convert through the shared budget. Returns the row's debit,
    /// any exchange fee included.
    pub(super) fn pay_there(
        &mut self,
        a: usize,
        node: i32,
        payee: Account,
        own: i64,
        kind: TransferKind,
    ) -> i64 {
        let home = self.p.continent[u(self.g.home[a])];
        let limit = Limit {
            own,
            local: i64::MAX,
        };
        let fill = self.convert_pay(Self::merchant(a), home, node, payee, limit, kind);
        fill.source + fill.fee
    }

    /// Pay from any account holding currency `from` to a payee at `node`, within `limit`.
    pub(super) fn convert_pay(
        &mut self,
        payer: Account,
        from: i32,
        node: i32,
        payee: Account,
        limit: Limit,
        kind: TransferKind,
    ) -> ExchangeFill {
        let Limit { own, local } = limit;
        let here = self.p.continent[u(node)];
        let funds = job_balance(self.s, payer).unwrap_or(0);
        let own = own.min(funds);
        let none = ExchangeFill {
            source: 0,
            destination: 0,
            fee: 0,
        };
        if own <= 0 || local <= 0 {
            return none;
        }
        if from == here {
            let paid = self.pay(payer, payee, own.min(local), kind);
            return ExchangeFill {
                source: paid,
                destination: paid,
                fee: 0,
            };
        }
        let fee_rate = Fx::from_raw(self.r.exchange_fee_raw);
        let payment = ExchangePayment {
            pair: (from, here),
            payer,
            payee,
            amount: principal_within(own, fee_rate),
            destination_limit: local,
            rate: self.rate(from, here),
            fee_rate,
            fee_payer: FeePayer::Payer,
            kind,
            turn: self.r.turn,
        };
        let mut budget = self
            .s
            .exchange
            .take()
            .expect("detailed jobs borrow the turn exchange budget");
        let fill = budget.convert_and_pay(&mut *self.s, payment);
        self.s.exchange = Some(budget);
        fill.unwrap_or(none)
    }

    /// Destination coins per source coin on this turn, as the job's rate table holds them.
    pub(super) fn rate(&self, from: i32, to: i32) -> Fx {
        Fx::from_raw(self.p.coin_rate[u(from * self.r.continent_count + to)])
    }

    /// Top up the row only for the payable outlay and return any unused funding to the group.
    fn pay_funded_outlay(
        &mut self,
        row: usize,
        node: i32,
        payee: Account,
        due: i64,
        kind: TransferKind,
        (group, links): (i32, &[(i32, i32)]),
    ) -> ExchangeFill {
        let merchant = Self::merchant(row);
        let from = self.p.continent[u(self.g.home[row])];
        let to = self.p.continent[u(node)];
        let initial = self.s.cash[row];
        let own = if from == to {
            due
        } else {
            let rate = self.rate(from, to);
            let fx = self.s.exchange.as_ref().expect("turn exchange budget");
            let principal =
                source_to_cover(due.max(0), rate).min(fx.source_limit((from, to), rate));
            principal.saturating_add(Fx::mul_int_clamped(principal, self.r.exchange_fee_raw))
        };
        let shortfall = own.saturating_sub(initial.max(0));
        let funded = self.fund_carriage_row(row, group, shortfall, links);
        let first = self.s.journal.records().len();
        let fill = self.convert_pay(merchant, from, node, payee, Limit { own, local: due }, kind);
        self.link_carriage_from(first, links);
        let spare = self.s.cash[row].saturating_sub(initial).clamp(0, funded);
        self.return_spare_funding(row, group, spare, links);
        fill
    }

    /// Set the local obligation at the week of service, preserving the full trip budget in the
    /// row's coins including the existing payer-side FX fee. Store the recipient's unpaid coins.
    pub(super) fn pay_employer_operating_cost(
        &mut self,
        row: usize,
        node: i32,
        amount: i64,
        kind: TransferKind,
        (employer, links): (i32, &[(i32, i32)]),
    ) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let due = self.cost_in_local_coins(row, node, amount);
        let creditor = self.household(node);
        let fill = self.pay_funded_outlay(row, node, creditor, due, kind, (employer, links));
        self.accrue_employer_operating_cost(row, node, employer, due - fill.destination, kind);
        fill.source + fill.fee
    }

    /// A cost of a row on its own account: what it cannot pay is its own debt.
    pub(super) fn pay_own_operating_cost(
        &mut self,
        row: usize,
        node: i32,
        amount: i64,
        kind: TransferKind,
    ) -> i64 {
        let debt_kind = match kind {
            TransferKind::Wage | TransferKind::Upkeep => DebtKind::OwnUpkeep,
            TransferKind::Fee | TransferKind::RouteFee => DebtKind::OwnRouteFee,
            _ => unreachable!("an own-account row accrues upkeep and route fees"),
        };
        let (payer, payee) = (Self::merchant(row), self.household(node));
        let home = self.p.continent[u(self.g.home[row])];
        let limit = Limit {
            own: amount,
            local: self.cost_in_local_coins(row, node, amount),
        };
        let due = limit.local;
        let fill = self.convert_pay(payer, home, node, payee, limit, kind);
        self.accrue_job_debt(
            row,
            payer,
            payee,
            (self.p.continent[u(node)], due - fill.destination),
            (debt_kind, kind),
        );
        fill.source + fill.fee
    }

    pub(super) fn cost_in_local_coins(&self, row: usize, node: i32, amount: i64) -> i64 {
        let from = self.p.continent[u(self.g.home[row])];
        let to = self.p.continent[u(node)];
        if from == to {
            return amount;
        }
        let principal = principal_within(amount, Fx::from_raw(self.r.exchange_fee_raw));
        self.coins_in(principal, from, to)
    }

    pub(super) fn accrue_employer_operating_cost(
        &mut self,
        row: usize,
        node: i32,
        employer: i32,
        outstanding: i64,
        kind: TransferKind,
    ) {
        let debt_kind = match kind {
            TransferKind::Upkeep => DebtKind::EmployerUpkeep,
            TransferKind::RouteFee => DebtKind::EmployerRouteFee,
            _ => unreachable!("the employer accrues upkeep and route fees"),
        };
        self.accrue_job_debt(
            row,
            Account::Group(employer),
            self.household(node),
            (self.p.continent[u(node)], outstanding),
            (debt_kind, kind),
        );
    }

    pub(super) fn accrue_job_debt(
        &mut self,
        row: usize,
        debtor: Account,
        creditor: Account,
        (currency, outstanding): (i32, i64),
        (kind, transfer_kind): (DebtKind, TransferKind),
    ) {
        if outstanding <= 0 {
            return;
        }
        let from = self.carriage_currency(debtor);
        let own = if from == currency {
            outstanding
        } else {
            source_to_cover(outstanding, self.rate(from, currency))
        };
        self.unpaid(debtor, creditor, own, transfer_kind);
        self.s.job_debts.push(Debt {
            debtor,
            creditor,
            currency,
            kind,
            accrual_turn: self.r.turn,
            row: Some(row as i32),
            outstanding,
        });
    }

    /// A route toll in the destination's coins: what conversion or cash leaves unpaid becomes
    /// only the shipper's toll debt, and the trip still departs. Returns the row's debit.
    pub(super) fn pay_toll(
        &mut self,
        a: usize,
        destination: i32,
        treasury: Account,
        due: i64,
        kind: TransferKind,
    ) -> i64 {
        let shipper = Self::merchant(a);
        let from = self.p.continent[u(self.g.home[a])];
        let here = self.p.continent[u(destination)];
        let (debtor, fill) = if let Some(&employer) = self.s.intermediation_rows.get(&a) {
            let links = self.carriage_links(a);
            let fill =
                self.pay_funded_outlay(a, destination, treasury, due, kind, (employer, &links));
            (Account::Group(employer), fill)
        } else {
            let limit = Limit {
                own: i64::MAX,
                local: due,
            };
            let fill = self.convert_pay(shipper, from, destination, treasury, limit, kind);
            (shipper, fill)
        };
        self.s.tolls_taken.add(destination, fill.destination);
        let unpaid = due - fill.destination;
        if unpaid > 0 {
            self.accrue_job_debt(a, debtor, treasury, (here, unpaid), (DebtKind::Toll, kind));
        }
        fill.source + fill.fee
    }

    /// The group's part of `may_go`, worked out once per search (C# evaluates it per route).
    pub(super) fn may_cross(&self, a: usize) -> bool {
        let range = self.g.traits.range_level[usize::from(self.g.trait_id[a])];
        self.r.cross_level >= 0
            && i32::from(self.g.scale[a]) <= self.r.cross_level
            && (range <= WorldLevel::Nation as i32 || self.p.node_port[u(self.g.home[a])] != 0)
    }

    /// Within its range at home, anywhere once abroad, and between continents only if large and
    /// bold enough (DEC-066, DEC-096). Nobody asks for a trade licence on a trail, whatever other
    /// routes join its ends.
    pub(super) fn may_go(&self, a: usize, route: i32, reach: &GroupReach) -> bool {
        let routes = self.p.routes;
        let (at, to) = (routes.from[u(route)], routes.to[u(route)]);
        let c = self.p.continent;
        let home = self.g.home[a];
        if c[u(to)] != c[u(at)] {
            return reach.may_cross && (c[u(to)] == c[u(home)] || reach.intercontinental);
        }
        let row = self.p.license_row;
        let homeward = row[u(to)] == row[u(home)] && row[u(at)] != row[u(home)];
        let posts = || match routes.entry(u(route)) {
            Some(entry) => entry.gates.iter().any(|gate| gate.leaves >= 0),
            None => row[u(to)] != row[u(at)] && !routes.is_trail(u(route)),
        };
        if !homeward && !reach.international && posts() {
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

    /// A fair lot needs a funded market buyer, domestic households with cash and unmet need, or
    /// facilities that lack the good (a consigned unit is paid when one of them buys it).
    pub(super) fn traders_pay(&self, a: usize, node: i32, cell: i32, price: i64) -> bool {
        self.consign_value(a, node, cell) > 0 || self.buyers_pay(a, node, cell, price)
    }

    /// `traders_pay` without the facilities: buyers that pay on delivery.
    pub(super) fn buyers_pay(&self, a: usize, node: i32, cell: i32, price: i64) -> bool {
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

/// Caps on one payment: `own` on the payer's debit including a payer-paid fee, `local` on the
/// payee's credit in its own currency.
#[derive(Clone, Copy)]
pub(super) struct Limit {
    pub own: i64,
    pub local: i64,
}

/// The affected account slots for an atomic preflight using a cloned turn budget.
#[derive(Default)]
pub(super) struct CashPreview {
    balances: std::collections::BTreeMap<Account, i64>,
    journal: Journal,
}

impl CashPreview {
    pub(super) fn new(
        state: &JobState,
        accounts: impl IntoIterator<Item = Account>,
    ) -> Option<Self> {
        let mut preview = Self::default();
        for account in accounts {
            preview
                .balances
                .insert(account, job_balance(state, account)?);
        }
        Some(preview)
    }

    pub(super) fn cash(&self, account: Account) -> i64 {
        self.balances[&account]
    }
}

impl ExchangeLedger for CashPreview {
    fn balance(&mut self, account: Account) -> Option<i64> {
        self.balances.get(&account).copied()
    }

    fn post(&mut self, entry: Record) -> i64 {
        let mut payer = self.balances.remove(&entry.payer).unwrap();
        let paid = self.journal.transfer_buffered(
            entry,
            &mut payer,
            self.balances.get_mut(&entry.payee).unwrap(),
        );
        self.balances.insert(entry.payer, payer);
        paid
    }

    fn journal(&mut self) -> &mut Journal {
        &mut self.journal
    }
}

#[cfg(test)]
#[test]
fn payer_fee_limit_accepts_the_largest_coin_balances() {
    assert_eq!(principal_within(i64::MAX, Fx::ZERO), i64::MAX);
    assert_eq!(principal_within(i64::MAX, Fx::ONE), i64::MAX / 2);
}

/// A detached cash slot of the job, or `None` for an account the job does not hold.
pub(super) fn job_balance(s: &JobState, account: Account) -> Option<i64> {
    let at = |cash: &[i64], id: i32| usize::try_from(id).ok().and_then(|i| cash.get(i).copied());
    match account {
        Account::Merchant(id) => at(&s.cash, id),
        Account::Households(id) => at(&s.household_cash, id),
        Account::Facility(id) => at(&s.facility_cash, id),
        Account::Group(id) => at(&s.group_cash, id),
        Account::Player(id) => at(&s.player_cash, id),
        Account::BankReserve(id) => at(&s.bank_reserve, id),
        Account::InternationalReserve(id) => at(&s.international, id),
        Account::ContractEscrow(id) => s.escrow_cash.get(&id).copied(),
        _ => None,
    }
}

/// The detached job settles conversions on its own cash slots and journal.
impl ExchangeLedger for JobState {
    fn balance(&mut self, account: Account) -> Option<i64> {
        job_balance(self, account)
    }

    fn post(&mut self, entry: Record) -> i64 {
        self.transfer(entry)
    }

    fn journal(&mut self) -> &mut Journal {
        &mut self.journal
    }
}

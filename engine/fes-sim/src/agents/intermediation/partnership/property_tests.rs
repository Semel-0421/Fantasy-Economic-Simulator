//! Random companies keep the rules of the design's section 11. Each property has the number of the
//! plan's task 17; `Broken` edits the book as an engine without one rule would leave it.
use super::assets::{company_figures, row_assets};
use super::call::{callable, Funding};
use super::closing::uncovered;
use super::figures::RowFigures;
use super::marks::mark;
use super::quarter::{pay_out, settle_members};
use super::rig::{Firm, OPENING};
use super::week::{company_coins, vehicle_delivered, vehicle_sold};
use super::StakeForm;
use crate::agents::cargo::merchant_holder;
use crate::agents::credit::SecuredBill;
use crate::agents::groups::{KIND_COMPANY, KIND_TRADING_COMPANY};
use crate::agents::intermediation::arrears::{collect_arrears, collect_operating_arrears};
use crate::agents::intermediation::hiring::lifecycle::release;
use crate::agents::intermediation::hiring::{run_payroll, Conversion};
use crate::agents::intermediation::partnership::purse::credit_freight;
use crate::agents::intermediation::relocation::{
    advance_at_opening, group_is_relocating, tests::arrive,
};
use crate::agents::intermediation::tax::prepare_company_tax_periods;
use crate::agents::intermediation::{tax_books, Debt, DebtKind, DismissalCause};
use crate::agents::merchant_vehicles::PACK;
use crate::agents::merchants::exits::dormancy::{
    enter_dormancy, is_dormant, note_bankruptcy, try_restart,
};
use crate::agents::merchants::exits::estate::{
    pay_estates,
    tests::{borrow, owed_by_estates, pledged_price, pledged_units},
};
use crate::agents::merchants::exits::liquidation::settle_bankruptcy;
use crate::agents::merchants::exits::own_debts::{collect_own_debts, oldest_age};
use crate::agents::merchants::exits::{list_bankrupts, rank_of, PayRank};
use crate::agents::order_system::cancel_merchant_orders;
use crate::agents::seeding::continent_money;
use crate::agents::{AgentTable, BillRoom, CargoTable, ContractTable, GroupTable};
use crate::economy::markets::dealer_offer;
use crate::economy::settlement::exchange::{cost_with_fee, ExchangeBudget};
use crate::economy::{clear_market_order, CurrencyState, HouseholdCash, MarketOrder, MarketStore};
use crate::schedule::TierSchedule;
use crate::stats::merchant_exits::MerchantExitStats;
use crate::stats::{transfer, Account, TransferKind};
use crate::SimClock;
use fes_core::{DetRandom, Fx, WorldLevel};
use std::collections::BTreeMap;

/// A rule taken away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Broken {
    /// Coins that come fill an old loss.
    SkipX,
    /// A deficit is shared by the stakes with their calls.
    CallsByS,
    /// The company's payment of a row's cost is no capital of the row.
    TaggedDebtUnbooked,
    /// Partners are paid while the company still holds coins for a row.
    PayoutBeforeF,
}

/// The number of the property that failed, and what was seen.
type Checked = Result<(), (u8, String)>;

/// The figures of the company and its members before a step.
#[derive(Clone, Debug, Default)]
struct Figures {
    equity: i64,
    gain: i64,
    /// P, K* and K of each member, C of each partner.
    profit: BTreeMap<i32, i64>,
    own_left: BTreeMap<i32, i64>,
    own: BTreeMap<i32, i64>,
    held: BTreeMap<i32, i64>,
    tagged: BTreeMap<i32, i64>,
    part: BTreeMap<i32, i64>,
}

const RANKS: [PayRank; 3] = [PayRank::Wage, PayRank::Tax, PayRank::Operating];

/// The properties of coins of any currency.
const COINS: [u8; 5] = [1, 2, 19, 20, 21];

const SEEDS: std::ops::Range<u64> = 0..64;
const STEPS: usize = 40;

struct Play {
    firm: Option<Firm>,
    rng: DetRandom,
    broken: Option<Broken>,
    /// A place of another currency, where some of the rows live.
    abroad: Option<i32>,
    /// Those outside the company that rows or their estates owe.
    creditors: Vec<Creditor>,
    /// Loans whose collateral an estate sells.
    loans: Vec<Loan>,
    /// A group with coins that buys on the shelves.
    buyer: i32,
    /// Coins by currency, with what the test handed out.
    coins: Vec<i64>,
    /// S0 of the partners as they paid it in.
    paid_in: BTreeMap<i32, i64>,
    made: BTreeMap<PayRank, i64>,
    paid: BTreeMap<PayRank, i64>,
    seen: Seen,
}

/// A group that nobody but its debtor pays.
#[derive(Clone, Copy, Debug)]
struct Creditor {
    who: Account,
    /// The currency of the debt.
    signed: i32,
    /// The debt when it was made, in the coins of the creditor.
    whole: i64,
}

/// A claim on the estate of the row, by those who bear it; the first has the pledge.
#[derive(Clone, Debug)]
struct Loan {
    row: i32,
    bearers: Vec<Creditor>,
}

/// What an estate has for a loan before or after a payout, in its own coins.
#[derive(Clone, Copy, Debug)]
struct Secured {
    /// The price of sold units that is not paid out.
    price: i64,
    /// What the open claim costs.
    cost: i64,
    /// What the payouts of its sales may leave over.
    slack: i64,
}

/// A bill of a row that is about to fall, on a lot of its own.
#[derive(Clone, Copy, Debug)]
struct Pledged {
    holder: Creditor,
    cell: usize,
    sequence: u64,
    units: i32,
    /// What the dealer bids for a unit.
    bid: i64,
}

/// How often the interesting cases came up.
#[derive(Debug, Default)]
struct Seen {
    calls: i64,
    payouts: i64,
    leavers: i64,
    deficits: i64,
    bankrupts: i64,
    written_off: i64,
    closed: i64,
    successors: i64,
    moves: i64,
    /// Moves with coins that bought none of the other currency.
    rests: i64,
    crossings: i64,
    /// Openings that left a partner a share the exchange could not change.
    owed: i64,
    /// Payouts that left a part of a debt open, and those that reached one bearer of two.
    parts: i64,
    uneven: i64,
    /// Bankruptcies whose dealer could still buy of a pledged lot at the end.
    refilled: i64,
}

impl Seen {
    fn add(&mut self, other: &Self) {
        self.calls += other.calls;
        self.payouts += other.payouts;
        self.leavers += other.leavers;
        self.deficits += other.deficits;
        self.bankrupts += other.bankrupts;
        self.written_off += other.written_off;
        self.closed += other.closed;
        self.successors += other.successors;
        self.moves += other.moves;
        self.rests += other.rests;
        self.crossings += other.crossings;
        self.owed += other.owed;
        self.parts += other.parts;
        self.uneven += other.uneven;
        self.refilled += other.refilled;
    }
}

impl Play {
    fn new(seed: u64, broken: Option<Broken>, two_currencies: bool) -> Self {
        let mut firm = Firm::trading();
        let abroad = two_currencies.then(|| open_exchange(&mut firm));
        let node = firm.world().get::<AgentTable>().home[firm.next_row() as usize];
        let home = firm.world().get::<GroupTable>().node[firm.company as usize];
        assert_eq!(node_currency(&firm, node), firm.currency());
        let groups = firm.world_mut().get_mut::<GroupTable>();
        let buyer = groups.add(KIND_COMPANY, home, -1, 1_000_000, false);
        let mut play = Self {
            coins: vec![],
            firm: Some(firm),
            rng: DetRandom::new(seed),
            broken,
            abroad,
            creditors: vec![],
            loans: vec![],
            buyer,
            paid_in: BTreeMap::new(),
            made: BTreeMap::new(),
            paid: BTreeMap::new(),
            seen: Seen::default(),
        };
        play.coins = play.money();
        play.enter(true);
        play.enter(true);
        play
    }

    /// With a second currency only the coins themselves are checked: the other properties add up
    /// coins of one currency.
    fn check(&self, number: u8, holds: bool, seen: impl std::fmt::Debug) -> Checked {
        if holds || self.abroad.is_some() && !COINS.contains(&number) {
            Ok(())
        } else {
            Err((number, format!("{seen:?}")))
        }
    }

    fn firm(&self) -> &Firm {
        self.firm.as_ref().expect("between two builders")
    }

    fn firm_mut(&mut self) -> &mut Firm {
        self.firm.as_mut().expect("between two builders")
    }

    fn build(&mut self, change: impl FnOnce(Firm) -> Firm) {
        self.firm = self.firm.take().map(change);
    }

    fn below(&mut self, limit: i64) -> i64 {
        i64::from(self.rng.next_int(limit as i32))
    }

    fn chance(&mut self, permille: i32) -> bool {
        self.rng.chance_permille(permille)
    }

    fn money(&self) -> Vec<i64> {
        let (world, nodes) = (self.firm().world(), self.firm().nodes());
        let currencies = world.get::<CurrencyState>().continent_count();
        (0..currencies)
            .map(|at| continent_money(world, nodes, at))
            .collect()
    }

    fn households(&self) -> Account {
        let world = self.firm().world();
        Account::Households(world.get::<GroupTable>().node[self.buyer as usize]).canonical(world)
    }

    /// The households where the account keeps its coins.
    fn near(&self, account: Account) -> Account {
        let world = self.firm().world();
        let node = match account {
            Account::Merchant(row) => world.get::<AgentTable>().home[row as usize],
            Account::Group(group) => world.get::<GroupTable>().node[group as usize],
            _ => unreachable!("a row or a group"),
        };
        Account::Households(node).canonical(world)
    }

    fn members(&self) -> Vec<i32> {
        let firm = self.firm();
        firm.table().partnership.members(firm.company)
    }

    fn a_member(&mut self) -> Option<i32> {
        let members = self.members();
        let at = self.rng.next_int(members.len().max(1) as i32);
        members.get(at as usize).copied()
    }

    fn index_of(&self, row: i32) -> usize {
        let rows = &self.firm().rows;
        rows.iter().position(|&own| own == row).unwrap()
    }

    fn cash(&self, row: i32) -> i64 {
        self.firm().world().get::<AgentTable>().cash[row as usize]
    }

    fn trade(&mut self, payer: Account, payee: Account, coins: i64) {
        let world = self.firm_mut().world_mut();
        let kind = TransferKind::Purchase;
        assert_eq!(transfer(world, payer, payee, coins, kind), coins);
    }

    fn figures(&self) -> Figures {
        let firm = self.firm();
        let company = firm.figures();
        let book = &firm.table().partnership;
        let partners = book.partners(firm.company);
        let stakes: Vec<_> = partners.iter().map(|row| &book.stakes[row]).collect();
        let mut now = Figures {
            equity: company.equity(),
            gain: company.gain(&stakes),
            part: partners.into_iter().zip(company.parts(&stakes)).collect(),
            ..Figures::default()
        };
        for row in self.members() {
            let assets = &row_assets(firm.world(), firm.nodes(), &[], row);
            let account = &book.accounts[&row];
            let figures = RowFigures { account, assets };
            now.profit.insert(row, figures.profit());
            now.own_left.insert(row, figures.own_left());
            now.own.insert(row, account.own);
            now.held.insert(row, account.held);
            now.tagged.insert(row, assets.tagged_debts);
        }
        now
    }

    // -- steps -----------------------------------------------------------------------------------

    fn step(&mut self) -> Checked {
        if self.members().is_empty() {
            self.found_again();
        }
        if self.abroad.is_some() {
            self.change_reserves();
            if self.chance(80) {
                self.relocate();
            }
        }
        prepare_company_tax_periods(self.firm_mut().ctx_mut());
        if self.abroad.is_some() {
            self.outside()?;
        }
        match self.rng.next_int(18) {
            0 | 1 => self.earn(),
            2 | 3 => self.lose(),
            4..=6 => self.owe(),
            7 | 8 => self.call()?,
            9 => self.vehicle()?,
            10 => self.top_up(),
            11 => self.client_pays(),
            12 => self.deposit(),
            13 => self.dismiss(),
            14 | 15 => self.opening()?,
            _ => self.outside()?,
        }
        if self.broken == Some(Broken::CallsByS) {
            let stakes = &mut self.firm_mut().table_mut().partnership.stakes;
            for stake in stakes.values_mut() {
                stake.base = stake.stake;
            }
        }
        self.count_payments();
        self.check_all()
    }

    /// Goods bought and sold again, and other prices for all goods at home.
    fn earn(&mut self) {
        let Some(row) = self.a_member() else { return };
        let holder = merchant_holder(row);
        let cargo = self.firm().world().get::<CargoTable>();
        if let Some(&(good, units)) = cargo.collect_owned(holder).first() {
            let cargo = self.firm_mut().world_mut().get_mut::<CargoTable>();
            let lots = cargo.take_with_basis(holder, good, units);
            let cost: i64 = lots
                .iter()
                .filter_map(|lot| lot.basis)
                .map(|b| b.book)
                .sum();
            let price = cost * self.below(30) / 10;
            self.trade(
                self.near(Account::Merchant(row)),
                Account::Merchant(row),
                price,
            );
        } else {
            let share = self.below(40) + 1;
            self.trade(
                self.near(Account::Merchant(row)),
                Account::Merchant(row),
                share,
            );
        }
    }

    fn lose(&mut self) {
        let Some(row) = self.a_member() else { return };
        let cost = self.below(self.cash(row).max(0) + 1);
        if cost == 0 {
            return;
        }
        self.trade(
            Account::Merchant(row),
            self.near(Account::Merchant(row)),
            cost,
        );
        let price = cost * (self.below(13) + 3) / 10;
        let shelves = self.firm().world().get::<MarketStore>().titled_lots();
        let ours =
            |owner| matches!(owner, Account::Merchant(row) if self.firm().rows.contains(&row));
        let crowded = shelves.filter(|(_, lot)| ours(lot.owner)).count() > 2;
        let at = self.index_of(row);
        if crowded || self.chance(400) || !self.lives_at_home(row) {
            self.build(|firm| firm.lots_worth(at, cost, price.max(1)));
        } else {
            let goods = (1, cost, price.max(1) as i32);
            self.build(|firm| firm.shelf_of(Account::Merchant(row), goods));
        }
    }

    /// Wages, tax, or a cost of a row that the company bears.
    fn owe(&mut self) {
        let Some(row) = self.a_member() else { return };
        let (kind, creditor) = match self.rng.next_int(3) {
            0 => (DebtKind::Wage, self.households()),
            1 => (DebtKind::Tax, Account::BankReserve(0)),
            _ => (DebtKind::EmployerRouteFee, Account::BankReserve(0)),
        };
        let coins = self.below(200) + 1;
        *self.made.entry(rank_of(kind)).or_default() += coins;
        let firm = self.firm_mut();
        let debt = Debt {
            debtor: Account::Group(firm.company),
            creditor,
            currency: firm.currency(),
            kind,
            accrual_turn: firm.ctx().turn(),
            row: (rank_of(kind) == PayRank::Operating).then_some(row),
            outstanding: coins,
        };
        firm.table_mut().intermediation.debts.push(debt);
    }

    fn at(&mut self, turn: i32) {
        self.firm_mut().world_mut().get_mut::<SimClock>().turn = turn;
    }

    fn call(&mut self) -> Checked {
        let turn = self.firm().ctx().turn();
        self.at(turn + 1);
        let before = self.figures();
        self.with_budget(|firm, budget| {
            let fee_rate = firm.config().exchange_fee;
            let ctx = firm.ctx_mut();
            let nodes = &ctx.services.get::<crate::world::NodeTable>().clone();
            let conversion = &mut Conversion { budget, fee_rate };
            let world = &mut ctx.world;
            world.get_mut::<ContractTable>().intermediation.payroll_turn = None;
            run_payroll(world, nodes, 0, Some(conversion), None);
            collect_arrears(world, nodes, conversion);
            collect_operating_arrears(world, nodes, conversion);
        });
        if self.broken == Some(Broken::TaggedDebtUnbooked) {
            let paid = self.figures().tagged;
            let accounts = &mut self.firm_mut().table_mut().partnership.accounts;
            for (row, owed) in &before.tagged {
                accounts.get_mut(row).unwrap().capital -= owed - paid[row];
            }
        }
        self.skip_x();
        let after = self.figures();
        self.seen.calls += 1;
        let of = |figures: &Figures| (figures.gain, figures.profit.clone());
        self.check(8, of(&before) == of(&after), (&before, &after))?;
        let firm = self.firm();
        if firm.figures().debts > 0 {
            let at = (firm.company, firm.currency());
            let left = callable(firm.world(), firm.nodes(), Funding::ROWS, at);
            self.check(9, left == 0, left)?;
        }
        Ok(())
    }

    fn with_budget(&mut self, act: impl FnOnce(&mut Firm, &mut ExchangeBudget)) {
        let firm = self.firm_mut();
        let mut budget = ExchangeBudget::take(firm.world_mut());
        act(firm, &mut budget);
        budget.put_back(firm.world_mut());
    }

    fn skip_x(&mut self) {
        if self.broken == Some(Broken::SkipX) {
            let accounts = &mut self.firm_mut().table_mut().partnership.accounts;
            accounts.values_mut().for_each(|account| account.lost = 0);
        }
    }

    /// The row orders a cart and gets it, or sells the one it has.
    fn vehicle(&mut self) -> Checked {
        let Some(row) = self.a_member() else {
            return Ok(());
        };
        let (at, cash, account) = (self.index_of(row), self.cash(row), Account::Merchant(row));
        let firm = self.firm();
        if firm.world().get::<AgentTable>().vehicle[row as usize] != PACK {
            let book = firm.assets(at).vehicle;
            let bid = self.below(book + 1);
            self.trade(self.near(account), account, bid);
            let ctx = self.firm_mut().ctx_mut();
            ctx.world.get_mut::<AgentTable>().vehicle[row as usize] = PACK;
            vehicle_sold(&mut ctx.world, row, bid);
            tax_books::dispose_vehicle(&mut ctx.world, ctx.services.get(), row);
            return Ok(());
        }
        let price = self.below(cash.max(0) + 1);
        if price == 0 {
            return Ok(());
        }
        let before = self.figures();
        self.firm_mut().reserve(at, price);
        self.check(8, self.figures().equity == before.equity, "an order")?;
        cancel_merchant_orders(self.firm_mut().world_mut(), row);
        self.trade(account, self.near(account), price);
        vehicle_delivered(self.firm_mut().world_mut(), row, price);
        self.build(|firm| firm.cart_of(at, price));
        let after = self.figures();
        let of = |figures: &Figures| (figures.equity, figures.own_left.clone());
        self.check(8, of(&before) == of(&after), (before, after))
    }

    fn top_up(&mut self) {
        let ctx = self.firm_mut().ctx_mut();
        let lod = ctx.services.get_mut::<crate::agents::LodState>();
        lod.detail.fill(fes_core::SimDetail::Detailed as u8);
        super::week::close_merchant_week(ctx).unwrap();
    }

    fn client_pays(&mut self) {
        let Some(row) = self.a_member() else { return };
        let (company, coins) = (self.firm().company, self.below(200) + 1);
        self.trade(
            self.near(Account::Group(company)),
            Account::Group(company),
            coins,
        );
        let book = &mut self.firm_mut().table_mut().partnership;
        credit_freight(book, company, coins, &[(row, 1)]);
    }

    /// An advance comes in, or is earned.
    fn deposit(&mut self) {
        let company = self.firm().company;
        if self.firm().figures().deposits > 0 {
            let table = self.firm_mut().table_mut();
            let advances = table.seller.iter().zip(&mut table.prepaid);
            let earned = advances.filter(|(seller, _)| **seller == company);
            earned.for_each(|(_, prepaid)| *prepaid = 0);
        } else {
            let coins = self.below(150) + 1;
            self.trade(
                self.near(Account::Group(company)),
                Account::Group(company),
                coins,
            );
            self.firm_mut().deposit(coins);
        }
    }

    fn dismiss(&mut self) {
        let Some(row) = self.a_member() else { return };
        let (company, turn) = (self.firm().company, self.firm().ctx().turn());
        let table = self.firm_mut().table_mut();
        mark(table, row, company, turn, DismissalCause::Loss);
    }

    fn opening(&mut self) -> Checked {
        let turn = self.firm().ctx().turn();
        self.at((turn / 13 + 1) * 13);
        let before = self.figures();
        settle_members(self.firm_mut().ctx_mut());
        self.check_settlement(&before)?;
        for row in self.members() {
            let marked = self.firm().table().dismissals.contains_key(&row);
            if marked || self.chance(100) {
                self.leave(row)?;
            }
        }
        if self.members().is_empty() {
            return Ok(());
        }
        self.pay_out()?;
        if self.chance(400) {
            let partner = self.chance(300);
            self.enter(partner);
        }
        Ok(())
    }

    fn check_settlement(&self, before: &Figures) -> Checked {
        let firm = self.firm();
        for (&row, account) in &firm.table().partnership.accounts {
            if before.profit[&row] > 0 {
                let assets = row_assets(firm.world(), firm.nodes(), &[], row);
                let has = assets.coins + account.held;
                let debts = assets.own_debts + assets.tagged_debts;
                self.check(
                    10,
                    has == account.capital + account.own + debts,
                    (row, account),
                )?;
            }
        }
        Ok(())
    }

    fn leave(&mut self, row: i32) -> Checked {
        let before = self.figures();
        let firm = self.firm();
        let company = firm.company;
        let last = self.members().len() == 1;
        let mut due = before.own_left[&row];
        if before.part.contains_key(&row) {
            let book = &firm.table().partnership;
            let partners = book.partners(company);
            let stakes: Vec<_> = partners.iter().map(|row| &book.stakes[row]).collect();
            let mut figures = company_figures(firm.world(), firm.nodes(), &[], company);
            figures.capital_debts -= uncovered(firm.ctx(), company);
            let at = partners.iter().position(|&partner| partner == row);
            due += figures.parts(&stakes)[at.unwrap()];
        }
        self.count_payments();
        assert!(release(self.firm_mut().ctx_mut(), row, company, None, true, false).unwrap());
        self.seen.leavers += 1;
        self.seen.deficits += i64::from(due < 0);
        if last {
            self.seen.closed += 1;
            return Ok(());
        }
        let firm = self.firm();
        let (us, member) = (Account::Group(company), Account::Merchant(row));
        let records = || firm.world().journal.records().iter();
        let given: i64 = records()
            .filter(|entry| entry.payee == us && entry.payer != member)
            .map(|entry| entry.amount)
            .sum();
        let owed = firm.table().partnership.capital_debts.iter();
        let owed = owed.filter(|debt| (debt.debtor, debt.creditor) == (us, member));
        let owed: i64 = owed.map(|debt| debt.outstanding).sum();
        let assets = row_assets(firm.world(), firm.nodes(), &[], row);
        let goods = assets.lots + assets.set_aside + assets.vehicle;
        let rounding = self.rounding();
        let got = assets.coins + goods - assets.own_debts + owed - given;
        // Goods beyond its part that its receiver could not pay for: the company's severance.
        let unpaid = got - due;
        let fair = (-rounding..=goods + rounding).contains(&unpaid);
        let coins_first = unpaid <= rounding || assets.coins == 0;
        self.check(13, fair && coins_first, (got, due, assets, &before))?;
        let severance = unpaid.max(0);

        let after = self.figures();
        for (stayer, part) in &after.part {
            let Some(had) = before.part.get(stayer) else {
                self.seen.successors += 1;
                continue;
            };
            let has = part + after.own_left[stayer];
            let had = had + before.own_left[stayer];
            self.check(
                14,
                has + rounding + severance >= had,
                (stayer, has, had, &before, &after),
            )?;
        }
        let kept = before.part.keys().any(|partner| *partner != row);
        if let Some(part) = before.part.get(&row).filter(|_| kept) {
            let expected = before.equity - part - severance;
            let gap = (after.equity - expected).abs();
            self.check(
                16,
                gap <= rounding,
                (after.equity, expected, &before, &after),
            )?;
        }
        Ok(())
    }

    /// A coin for each lot and each party.
    fn rounding(&self) -> i64 {
        2 + self.firm().rows.len() as i64
    }

    fn pay_out(&mut self) -> Checked {
        let before = self.figures();
        let cash = self.firm().company_cash();
        pay_out(self.firm_mut().ctx_mut());
        if self.broken == Some(Broken::PayoutBeforeF) {
            let accounts = &mut self.firm_mut().table_mut().partnership.accounts;
            for (row, held) in &before.held {
                let account = accounts.get_mut(row).unwrap();
                let paid = held - account.held;
                account.held += paid;
                account.own += paid;
            }
        }
        self.skip_x();
        let after = self.figures();
        let paid = |row: &i32| after.own[row] - before.own[row];
        let payout: i64 = before.own.keys().map(paid).sum();
        self.seen.payouts += i64::from(payout > 0);
        let owed = self.firm().stakes().iter().any(|stake| stake.owed > 0);
        self.seen.owed += i64::from(owed);
        let firm = self.firm();
        for row in before.own.keys() {
            let kept = after.own_left[row] - before.own_left[row];
            self.check(17, kept == paid(row), (row, &before, &after))?;
        }
        let open: i64 = after.held.values().sum();
        let payable = company_coins(firm.world(), &firm.ctx().services, firm.company).payable;
        self.check(
            18,
            open == 0 || payout == 0 && payable == 0,
            (open, payout, payable),
        )?;
        if payout > 0 {
            self.check(11, after.gain >= 0, (payout, after.gain))?;
        }
        if firm.company_cash() < cash {
            let (left, deposits) = (firm.company_cash(), firm.figures().deposits);
            self.check(12, left >= deposits, (left, deposits))?;
        }
        Ok(())
    }

    /// A row with a few coins joins, as a partner or for a price.
    fn enter(&mut self, partner: bool) {
        let coins = self.below(200) + 20;
        let row = self.firm().next_row();
        let had = self.money();
        let cargo = self.firm_mut().world_mut().get_mut::<CargoTable>();
        cargo.clear(merchant_holder(row));
        // The rig moves its rows to one city, so a former group may keep its coins in another
        // currency. The row has none.
        let state = &mut self.firm_mut().table_mut().intermediation;
        state.employment.remove(&row);
        state.membership.remove(&row);
        self.build(|firm| match partner {
            true => firm.partner(coins, coins, coins, 0),
            false => firm.hire(coins, coins, 0),
        });
        if let Some(abroad) = self.abroad.filter(|_| self.chance(500)) {
            self.firm_mut().settle(row, abroad);
        }
        let now = self.money();
        for (sum, (now, had)) in self.coins.iter_mut().zip(now.into_iter().zip(had)) {
            *sum += now - had;
        }
        if partner {
            self.paid_in.insert(row, coins);
        }
    }

    fn lives_at_home(&self, row: i32) -> bool {
        let firm = self.firm();
        firm.world().get::<AgentTable>().home[row as usize] == firm.home
    }

    /// The exchange has no coin, a few or many of each currency.
    fn change_reserves(&mut self) {
        let abroad = self.abroad.expect("two currencies");
        for node in [self.firm().home, abroad] {
            let most = [0, 40, 4_000][self.rng.next_int(3) as usize];
            self.fill_exchange(node, most);
        }
    }

    fn fill_exchange(&mut self, node: i32, coins: i64) {
        let reserve = Account::InternationalReserve(node_currency(self.firm(), node));
        let world = self.firm_mut().world_mut();
        let near = Account::Households(node).canonical(world);
        let more = coins - reserve.spendable(world).unwrap();
        let (payer, payee) = if more > 0 {
            (near, reserve)
        } else {
            (reserve, near)
        };
        transfer(world, payer, payee, more.abs(), TransferKind::Transfer);
        // The budget of the week was counted from the old reserve.
        world.exchange_budget = None;
    }

    /// The company moves abroad and back; each time the exchange is empty at first and some coins
    /// come late.
    fn relocate(&mut self) {
        let home = self.firm().home;
        for destination in [self.abroad.expect("two currencies"), home] {
            // One move a week; at a quarter opening an empty exchange would cancel it.
            let turn = self.firm().ctx().turn() + 1;
            self.at(turn + i32::from(turn % 13 == 0));
            self.sell_shelves();
            let company = self.firm().company;
            let world = self.firm().world();
            let origin = world.get::<GroupTable>().node[company as usize];
            let homes = &world.get::<AgentTable>().home;
            let shelves = world.get::<MarketStore>();
            let free = |row: &i32| {
                homes[*row as usize] == origin && !shelves.has_title(Account::Merchant(*row))
            };
            let rows: Vec<i32> = self.members().into_iter().filter(free).collect();
            for &row in &rows {
                cancel_merchant_orders(self.firm_mut().world_mut(), row);
            }
            let purse = Account::Group(company);
            let coins = purse.spendable(self.firm().world()).unwrap();
            if coins > 1 && self.chance(100) {
                self.trade(purse, self.near(purse), coins - 1);
            }
            arrive(self.firm_mut().ctx_mut(), company, &rows, destination);
            self.fill_exchange(destination, 0);
            advance_at_opening(self.firm_mut().ctx_mut());
            if let Some(&row) = rows.first() {
                let coins = self.below(50);
                self.trade(
                    self.near(Account::Merchant(row)),
                    Account::Merchant(row),
                    coins,
                );
            }
            self.fill_exchange(destination, 1_000_000);
            advance_at_opening(self.firm_mut().ctx_mut());
            assert!(
                !group_is_relocating(self.firm().world(), company),
                "nothing holds the company up"
            );
            self.seen.moves += 1;
            self.seen.rests += i64::from(self.left_a_rest(company, origin));
            settle_members(self.firm_mut().ctx_mut());
            pay_out(self.firm_mut().ctx_mut());
        }
    }

    /// Whether the exchange kept coins of the old currency for nothing this week.
    fn left_a_rest(&self, company: i32, origin: i32) -> bool {
        let firm = self.firm();
        let exchange = Account::InternationalReserve(node_currency(firm, origin));
        let records = firm.world().journal.records().iter().rev();
        let mut week = records.take_while(|record| record.turn == firm.ctx().turn());
        week.any(|record| {
            let own = matches!(record.payer, Account::RelocationCash(_))
                || record.payer == Account::Group(company);
            own && record.kind == TransferKind::FxFee && record.payee == exchange
        })
    }

    fn found_again(&mut self) {
        let buyer = self.buyer as usize;
        let firm = self.firm_mut();
        let groups = firm.world_mut().get_mut::<GroupTable>();
        let node = groups.node[buyer];
        let company = groups.add(KIND_TRADING_COMPANY, node, -1, 0, false);
        let forms = &mut firm.table_mut().partnership.forms;
        forms.insert(company, StakeForm::Closed);
        firm.company = company;
        self.enter(true);
        self.enter(true);
    }

    /// Former members pay what they owe or fall, and estates sell.
    fn outside(&mut self) -> Checked {
        if self.abroad.is_some() {
            self.deal_with_estates();
        }
        self.sell_shelves();
        let had: Vec<_> = self.creditors.iter().map(|of| self.stands(of)).collect();
        let secured: Vec<_> = self.loans.iter().map(|loan| self.secured(loan)).collect();
        self.with_budget(|firm, budget| {
            collect_own_debts(firm.ctx_mut(), budget);
            pay_estates(firm.ctx_mut(), budget);
        });
        self.check_payout(&had)?;
        self.check_pledges(&had, &secured)?;
        let mut fallen: Vec<i32> = list_bankrupts(self.firm().ctx())
            .into_iter()
            .map(|(row, _)| row)
            .filter(|row| self.firm().rows.contains(row))
            .collect();
        if self.abroad.is_some() {
            fallen.extend(self.a_former_member().filter(|row| !fallen.contains(row)));
        }
        for row in fallen {
            self.fall(row)?;
        }
        Ok(())
    }

    /// A row that trades for itself.
    fn a_free_row(&mut self) -> Option<i32> {
        let members = self.members();
        let world = self.firm().world();
        let free = |row: &&i32| !members.contains(row) && !is_dormant(world, **row);
        let rows: Vec<i32> = self.firm().rows.iter().filter(free).copied().collect();
        let at = self.rng.next_int(rows.len().max(1) as i32) as usize;
        rows.get(at).copied()
    }

    /// Now and then one at home, with goods on the shelf, so that there are estates enough.
    fn a_former_member(&mut self) -> Option<i32> {
        let row = self.a_free_row()?;
        if !self.lives_at_home(row) || !self.chance(500) {
            return None;
        }
        let goods = (self.below(5) as i32 + 1, 50, 10);
        self.build(|firm| firm.shelf_of(Account::Merchant(row), goods));
        Some(row)
    }

    fn open_estates(&self) -> Vec<(i32, i32)> {
        let estates = self.firm().table().exits.estates.iter();
        let open = estates.filter(|(_, estate)| estate.exists());
        open.map(|(&row, estate)| (row, estate.group)).collect()
    }

    /// A new group at home or abroad that is owed `owed` coins of a currency.
    fn creditor(&mut self, node: i32, (owed, signed): (i64, i32)) -> Creditor {
        let groups = self.firm_mut().world_mut().get_mut::<GroupTable>();
        let group = groups.add(KIND_COMPANY, node, -1, 0, false);
        let who = Account::Group(group);
        let creditor = Creditor {
            who,
            signed,
            whole: self.worth(who, (owed, signed)),
        };
        self.creditors.push(creditor);
        creditor
    }

    fn currency_of(&self, account: Account) -> i32 {
        node_currency(self.firm(), account.node(self.firm().world()))
    }

    /// The coins `who` gets for all of a debt.
    fn worth(&self, who: Account, (owed, signed): (i64, i32)) -> i64 {
        let rates = self.firm().world().get::<CurrencyState>();
        let coins = rates.convert(owed, signed as usize, self.currency_of(who) as usize);
        coins.max(fes_data::money::LEAST_DEBT_COST.min(owed))
    }

    /// What a creditor has, and what it is still owed.
    fn stands(&self, of: &Creditor) -> (i64, i64) {
        let world = self.firm().world();
        let debts = self.firm().table().intermediation.debts.iter();
        let debts = debts.filter(|debt| debt.creditor == of.who);
        let owed = debts.map(|debt| debt.outstanding).sum::<i64>();
        let owed = owed + owed_by_estates(world, of.who);
        (of.who.spendable(world).unwrap(), owed)
    }

    /// What `coins` of `who` cost the estate of the row.
    fn cost(&self, row: i32, who: Account, coins: i64) -> i64 {
        let estate = &self.firm().table().exits.estates[&row];
        let (from, to) = (
            self.currency_of(Account::Group(estate.group)),
            self.currency_of(who),
        );
        let world = self.firm().world();
        let rate = world
            .get::<CurrencyState>()
            .rate(from as usize, to as usize);
        let fee = self.firm().ctx().services.database.config.exchange_fee;
        cost_with_fee(coins, rate, if from == to { Fx::ZERO } else { fee })
    }

    fn secured(&self, loan: &Loan) -> Secured {
        let world = self.firm().world();
        let (price, sales) = pledged_price(world, loan.row, loan.bearers[0].who);
        let cost = |of: &Creditor, owed| {
            let coins = self.worth(of.who, (owed, of.signed));
            self.cost(loan.row, of.who, coins)
        };
        let bearers = loan.bearers.iter();
        Secured {
            price,
            cost: bearers.clone().map(|of| cost(of, self.stands(of).1)).sum(),
            // A bearer gets no part of a coin of the debt, and each part rounds its share and fee.
            slack: (sales + 1) * bearers.map(|of| cost(of, 1) + 2).sum::<i64>(),
        }
    }

    /// Each creditor gets the worth of what ends of its debt, and never more than the whole.
    fn check_payout(&mut self, had: &[(i64, i64)]) -> Checked {
        for (of, &(coins, owed)) in self.creditors.clone().iter().zip(had) {
            let (now, left) = self.stands(of);
            let worth = |owed| self.worth(of.who, (owed, of.signed));
            let (got, ended) = (now - coins, worth(owed) - worth(left));
            // The estate may end with the claim open.
            let paid = got == ended || left == 0 && got < ended;
            self.check(
                21,
                paid && now <= of.whole,
                (of, (coins, owed), (now, left)),
            )?;
            self.seen.parts += i64::from(got > 0 && left > 0);
        }
        Ok(())
    }

    /// The price of a pledge goes to those who bear the loan or waits for them, as far as they need
    /// it and no further.
    fn check_pledges(&mut self, had: &[(i64, i64)], secured: &[Secured]) -> Checked {
        for (loan, before) in self.loans.clone().iter().zip(secured) {
            let now = self.secured(loan);
            let got = |of: &Creditor| {
                let at = self.creditors.iter().position(|other| other.who == of.who);
                self.stands(of).0 - had[at.expect("a known creditor")].0
            };
            let coins: Vec<i64> = loan.bearers.iter().map(got).collect();
            let bearers = loan.bearers.iter().zip(&coins);
            let spent: i64 = bearers
                .map(|(of, &coins)| self.cost(loan.row, of.who, coins))
                .sum();
            let due = before.price.min(before.cost);
            let seen = (loan, before, now, &coins);
            self.check(20, spent + now.price + before.slack >= due, seen)?;
            self.check(20, now.price <= now.cost + now.slack, seen)?;
            let uneven = coins.len() > 1 && coins[0] == 0 && coins[1] > 0;
            self.seen.uneven += i64::from(uneven);
        }
        let open = |loan: &Loan| loan.bearers.iter().any(|of| self.stands(of).1 > 0);
        let loans = self.loans.iter().filter(|loan| open(loan));
        self.loans = loans.cloned().collect();
        Ok(())
    }

    /// Debtors of the estates pay, and a lender abroad turns out to hold a pledge, alone or with
    /// depositors at home. Rows run into debts too.
    fn deal_with_estates(&mut self) {
        let abroad = self.abroad.expect("two currencies");
        for (row, group) in self.open_estates() {
            if self.chance(300) {
                let coins = self.below(100) + 1;
                self.trade(
                    self.near(Account::Group(group)),
                    Account::Group(group),
                    coins,
                );
            }
            let known = self.loans.iter().any(|loan| loan.row == row);
            if !known && self.lives_at_home(row) && self.chance(500) {
                let signed = self.a_currency();
                let mut nodes = vec![abroad];
                nodes.extend(self.chance(500).then_some(self.firm().home));
                let owed: Vec<i64> = nodes.iter().map(|_| self.below(200) + 1).collect();
                let places = nodes.into_iter().zip(&owed);
                let bearers: Vec<_> = places
                    .map(|(node, &owed)| self.creditor(node, (owed, signed)))
                    .collect();
                let parts: Vec<_> = bearers.iter().map(|of| of.who).zip(owed).collect();
                borrow(self.firm_mut().world_mut(), row, &parts, signed);
                self.loans.push(Loan { row, bearers });
            }
        }
        if let Some(row) = self.a_free_row().filter(|_| self.chance(400)) {
            self.run_into_debt(row);
        }
    }

    fn a_place(&mut self) -> i32 {
        let abroad = self.abroad.expect("two currencies");
        [self.firm().home, abroad][self.rng.next_int(2) as usize]
    }

    fn a_currency(&mut self) -> i32 {
        let place = self.a_place();
        node_currency(self.firm(), place)
    }

    fn run_into_debt(&mut self, row: i32) {
        let node = self.a_place();
        let (owed, signed) = (self.below(60) + 1, self.a_currency());
        let creditor = self.creditor(node, (owed, signed)).who;
        let debtor = Account::Merchant(row);
        let debt = Debt {
            debtor,
            creditor,
            currency: signed,
            kind: DebtKind::Shipper,
            accrual_turn: self.firm().ctx().turn(),
            row: Some(row),
            outstanding: owed,
        };
        self.firm_mut().table_mut().intermediation.debts.push(debt);
        let coins = self.below(20);
        self.trade(self.near(debtor), debtor, coins);
    }

    /// The row draws a bill on a new lot, owes storage for some weeks and a debt that is paid
    /// before the bill. The dealer has coins for a few units; the storage fee brings them back.
    fn draw_bill(&mut self, row: i32) -> Pledged {
        self.run_into_debt(row);
        let (owner, home) = (Account::Merchant(row), self.firm().home);
        let (units, price) = (self.below(5) as i32 + 2, self.below(40) as i32 + 5);
        let next = self.firm().world().get::<MarketStore>();
        let next = next.lots.arrival_cutoff();
        self.build(|firm| firm.shelf_of(owner, (units, 50, price)));
        let mut lots = self.firm().world().get::<MarketStore>().titled_lots();
        let new = lots.find(|(_, lot)| lot.sequence >= next && lot.owner == owner);
        let (cell, sequence) = new.map(|(cell, lot)| (cell, lot.sequence)).unwrap();
        drop(lots);
        let owed = self.below(150) + 1;
        let holder = self.creditor(home, (owed, self.firm().currency()));
        let bid = i64::from(dealer_offer(price, 0));
        let (coins, storage) = (bid * (self.below(3) + 1), self.below(100) + 1);
        let firm = self.firm_mut();
        firm.ctx_mut().schedule = TierSchedule::every_turn();
        let world = firm.world_mut();
        let id = world.get_mut::<BillRoom>().add(SecuredBill {
            id: 0,
            borrower: owner,
            lender: holder.who,
            cell,
            face: owed,
            advance: owed,
            balance: owed,
            due: OPENING + 1_000,
            recourse: true,
            guarantor: -1,
            payable_at: -1,
        });
        world.get_mut::<HouseholdCash>().pending_units[cell] = 1000;
        let groups = world.get_mut::<GroupTable>();
        let dealer = groups.market_operator(home);
        let dealer = dealer.unwrap_or_else(|| groups.add_wholesaler(home));
        let had = groups.cash[dealer as usize];
        let markets = world.get_mut::<MarketStore>();
        assert!(markets.pledge(cell, owner, units, id));
        markets.owe_storage(cell, owner, dealer, storage);
        let dealer = Account::Group(dealer);
        self.trade(dealer, self.near(dealer), had);
        self.trade(self.near(dealer), dealer, coins);
        Pledged {
            holder,
            cell,
            sequence,
            units,
            bid,
        }
    }

    /// Whoever bought of the pledged lot, its price has paid the bill first; what is left of the lot
    /// stands for what is left of the bill.
    fn check_collateral(&mut self, row: i32, pledged: Pledged, first: usize) -> Checked {
        let world = self.firm().world();
        let left = world.get::<MarketStore>();
        let left = left.lot_units(pledged.cell, pledged.sequence);
        let records = world.journal.records()[first..].iter();
        let fees = records.filter(|entry| {
            let kinds = [TransferKind::StorageFee, TransferKind::MarketCommission];
            kinds.contains(&entry.kind)
        });
        let fees: i64 = fees.map(|entry| entry.amount).sum();
        let price = i64::from(pledged.units - left) * pledged.bid - fees;
        let (got, open) = self.stands(&pledged.holder);
        let seen = (row, pledged, (left, price), (got, open));
        self.check(20, got >= price.min(pledged.holder.whole), seen)?;
        if open == 0 {
            return Ok(());
        }
        let liens = pledged_units(world, row, pledged.holder.who);
        self.check(20, liens == left, (seen, liens))?;
        let home = self.firm().home;
        let groups = world.get::<GroupTable>();
        let dealer = groups.market_operator(home).expect("a dealer");
        let refilled = left > 0 && groups.cash[dealer as usize] >= pledged.bid;
        self.seen.refilled += i64::from(refilled);
        self.loans.push(Loan {
            row,
            bearers: vec![pledged.holder],
        });
        Ok(())
    }

    fn fall(&mut self, row: i32) -> Checked {
        cancel_merchant_orders(self.firm_mut().world_mut(), row);
        let bills = self.abroad.is_some() && self.lives_at_home(row) && self.chance(500);
        let pledged = bills.then(|| self.draw_bill(row));
        let first = self.firm().world().journal.records().len();
        let lost = self.lost(None);
        settle_bankruptcy(self.firm_mut().ctx_mut(), row, true);
        if let Some(pledged) = pledged {
            self.check_collateral(row, pledged, first)?;
        }
        let written = self.lost(None) - lost;
        self.seen.bankrupts += 1;
        self.seen.written_off += i64::from(written > 0);
        let debts = row_assets(self.firm().world(), self.firm().nodes(), &[], row).own_debts;
        self.check(
            15,
            written == 0 || self.cash(row) == 0,
            (row, written, self.cash(row)),
        )?;
        self.check(
            15,
            debts == 0 && oldest_age(self.firm().world(), row) == 0,
            (row, debts),
        )?;
        let ctx = self.firm_mut().ctx_mut();
        note_bankruptcy(ctx, row);
        if !try_restart(ctx, row) {
            enter_dormancy(ctx, row);
        }
        Ok(())
    }

    /// A buyer takes whole cells at new prices.
    fn sell_shelves(&mut self) {
        let markets = self.firm().world().get::<MarketStore>();
        let estates = &self.firm().table().exits.estates;
        let ours = |owner: Account| match owner {
            Account::Merchant(row) => self.firm().rows.contains(&row),
            Account::Group(group) => estates.values().any(|estate| estate.group == group),
            _ => false,
        };
        let lots = markets.titled_lots();
        let cells: Vec<_> = lots
            .filter(|(_, lot)| ours(lot.owner))
            .map(|(cell, lot)| (cell, lot.units))
            .collect();
        for (cell, mut units) in cells {
            if self.abroad.is_some() {
                // Every lot of the cell, also those before ours.
                let shelves = self.firm().world().get::<MarketStore>();
                let there = shelves.titled_lots().filter(|&(at, _)| at == cell);
                units = there.map(|(_, lot)| lot.units).sum();
                let buyer = Account::Group(self.buyer);
                self.trade(self.near(buyer), buyer, i64::from(units) * 65);
            }
            // Abroad a price must buy a coin.
            let least = if self.abroad.is_some() { 5 } else { 1 };
            let price = self.below(60) as i32 + least;
            let order = MarketOrder {
                buyer: Account::Group(self.buyer),
                cell,
                units,
                limit: i32::MAX,
            };
            let ctx = self.firm_mut().ctx_mut();
            ctx.world.get_mut::<MarketStore>().price[cell] = price;
            clear_market_order(ctx, order);
        }
    }

    // -- after every step ------------------------------------------------------------------------

    /// Written off so far, of one rank or of all.
    fn lost(&self, rank: Option<PayRank>) -> i64 {
        let stats = self.firm().world().get::<MerchantExitStats>();
        let lost = stats.written_off.iter();
        let lost = lost.filter(|((of, _), _)| rank.is_none_or(|rank| rank == *of));
        lost.map(|(_, coins)| coins).sum()
    }

    /// Reads the journal and empties it.
    fn count_payments(&mut self) {
        let households = self.households();
        let records = self.firm().world().journal.records().iter();
        let fees = records.filter(|entry| entry.kind == TransferKind::FxFee);
        self.seen.crossings += fees.count() as i64;
        for entry in self.firm().world().journal.records().to_vec() {
            let rank = match (entry.payee, entry.kind) {
                (payee, TransferKind::WeeklyWage) if payee == households => PayRank::Wage,
                (Account::BankReserve(0), TransferKind::RouteFee) => PayRank::Operating,
                (Account::BankReserve(0), TransferKind::EstateRecovery) => continue,
                (Account::BankReserve(0), _) => PayRank::Tax,
                _ => continue,
            };
            *self.paid.entry(rank).or_default() += entry.amount;
        }
        self.firm_mut().world_mut().journal.clear();
    }

    fn check_all(&self) -> Checked {
        let firm = self.firm();
        let (world, book) = (firm.world(), &firm.table().partnership);
        self.check(1, self.money() == self.coins, (self.money(), &self.coins))?;
        let lowest = |values: &[i64]| values.iter().copied().min().unwrap_or(0);
        self.check(
            2,
            lowest(&world.get::<AgentTable>().cash) >= 0,
            "a row's coins",
        )?;
        self.check(
            2,
            lowest(&world.get::<GroupTable>().cash) >= 0,
            "a group's coins",
        )?;
        for account in book.accounts.values() {
            let saved = [account.capital, account.own, account.held, account.lost];
            self.check(2, lowest(&saved) >= 0, account)?;
        }
        for stake in book.stakes.values() {
            self.check(2, stake.stake.min(stake.base).min(stake.owed) >= 0, stake)?;
        }
        let estates = firm.table().exits.estates.values();
        for estate in estates.filter(|estate| !estate.exists()) {
            let left = world.get::<GroupTable>().cash[estate.group as usize];
            self.check(
                19,
                left < self.a_coin(),
                (left, "an ended estate keeps what buys a coin"),
            )?;
        }
        self.check_debts()?;
        let now = self.figures();
        if now.own.is_empty() {
            return Ok(());
        }
        self.check(3, !now.part.is_empty(), "no partner")?;
        self.check(4, now.part.values().sum::<i64>() == now.equity, &now)?;
        for (row, own_left) in &now.own_left {
            self.check(5, (0..=now.own[row]).contains(own_left), &now)?;
        }
        let paid_in = |row| self.paid_in.get(row).copied().unwrap_or(0);
        let base: i64 = now.part.keys().map(paid_in).sum();
        if now.gain < 0 && base > 0 {
            for (row, part) in &now.part {
                let borne = book.stakes[row].claim() - part;
                let fair = (-now.gain * paid_in(row) + base - 1) / base;
                self.check(6, borne <= fair, (row, borne, fair, &now))?;
            }
        }
        Ok(())
    }

    /// What the dearest coin of the other currency costs.
    fn a_coin(&self) -> i64 {
        let Some(abroad) = self.abroad else { return 1 };
        let firm = self.firm();
        let [home, abroad] = [firm.home, abroad].map(|node| node_currency(firm, node) as usize);
        let rates = firm.world().get::<CurrencyState>();
        let fee = firm.ctx().services.database.config.exchange_fee;
        let ways = [(home, abroad), (abroad, home)];
        let costs = ways.map(|(from, to)| cost_with_fee(1, rates.rate(from, to), fee));
        costs.into_iter().max().unwrap()
    }

    fn check_debts(&self) -> Checked {
        let debts = &self.firm().table().intermediation.debts;
        for debt in debts {
            self.check(2, debt.outstanding > 0, debt)?;
        }
        for rank in RANKS {
            let open = debts.iter().filter(|debt| rank_of(debt.kind) == rank);
            let open: i64 = open.map(|debt| debt.outstanding).sum();
            let of = |sums: &BTreeMap<PayRank, i64>| sums.get(&rank).copied().unwrap_or(0);
            let ended = (of(&self.paid), self.lost(Some(rank)), open);
            let sum = ended.0 + ended.1 + ended.2;
            self.check(7, of(&self.made) == sum, (rank, of(&self.made), ended))?;
        }
        Ok(())
    }
}

fn node_currency(firm: &Firm, node: i32) -> i32 {
    crate::world::node_currency(firm.nodes(), node)
}

/// A city where a coin of the company buys four. The households of both places are rich.
fn open_exchange(firm: &mut Firm) -> i32 {
    let (nodes, domestic) = (firm.nodes(), firm.currency());
    let mut cities = (0..nodes.count() as i32).filter(|&n| nodes.level_of(n) == WorldLevel::City);
    let abroad = cities
        .find(|&node| node_currency(firm, node) != domestic)
        .unwrap();
    let rates = &mut firm.world_mut().get_mut::<CurrencyState>().exchange_rate;
    rates.fill(Fx::ONE);
    rates[domestic as usize] = Fx::from_int(4);
    for node in [firm.home, abroad] {
        let house = firm.world().household_account_node(node) as usize;
        firm.world_mut().get_mut::<HouseholdCash>().cash[house] = 100_000_000;
    }
    abroad
}

/// The first property that fails, with its number.
fn run(seed: u64, broken: Option<Broken>, seen: &mut Seen) -> Checked {
    play(Play::new(seed, broken, false), seed, seen)
}

fn play(mut play: Play, seed: u64, seen: &mut Seen) -> Checked {
    assert_eq!(play.firm().ctx().turn(), OPENING);
    for step in 0..STEPS {
        let place = |(number, found)| (number, format!("seed {seed}, step {step}: {found}"));
        play.step().map_err(place)?;
    }
    seen.add(&play.seen);
    Ok(())
}

#[test]
fn merchant_exits_random_companies_keep_every_property() {
    let mut seen = Seen::default();
    for seed in SEEDS {
        if let Err((number, found)) = run(seed, None, &mut seen) {
            panic!("property {number}: {found}");
        }
    }
    let cases = [
        seen.calls,
        seen.payouts,
        seen.leavers,
        seen.deficits,
        seen.bankrupts,
        seen.written_off,
        seen.closed,
        seen.successors,
    ];
    assert!(cases.iter().all(|&count| count > 0), "{seen:?}");
}

#[test]
fn merchant_exits_keep_the_coins_of_two_currencies() {
    let mut seen = Seen::default();
    for seed in SEEDS {
        if let Err((number, found)) = play(Play::new(seed, None, true), seed, &mut seen) {
            panic!("property {number}: {found}");
        }
    }
    let cases = [
        seen.payouts,
        seen.leavers,
        seen.bankrupts,
        seen.written_off,
        seen.closed,
        seen.moves,
        seen.rests,
        seen.crossings,
        seen.owed,
        seen.parts,
        seen.uneven,
        seen.refilled,
    ];
    assert!(cases.iter().all(|&count| count > 0), "{seen:?}");
}

#[test]
fn merchant_exits_properties_catch_a_broken_rule() {
    use Broken::{CallsByS, PayoutBeforeF, SkipX, TaggedDebtUnbooked};
    let rules = [
        (SkipX, 17),
        (CallsByS, 6),
        (TaggedDebtUnbooked, 8),
        (PayoutBeforeF, 18),
    ];
    for (broken, number) in rules {
        let failed = |seed| run(seed, Some(broken), &mut Seen::default()).err();
        let caught = SEEDS.into_iter().find_map(failed);
        assert_eq!(caught.map(|found| found.0), Some(number), "{broken:?}");
    }
}

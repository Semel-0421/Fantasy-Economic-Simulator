//! Reads from the world what the figures are made of.
use super::figures::{CompanyFigures, RowAssets, RowFigures};
use super::purse::charged_to_row;
use crate::agents::balance_sheet::merchant_loan;
use crate::agents::cargo::{holder_owns, merchant_holder, CargoLot, CargoTable};
use crate::agents::credit::BillRoom;
use crate::agents::intermediation::carriage::vehicle_upkeep;
use crate::agents::intermediation::hiring::valuation::{
    home_market_value, revalue, round_half_away, SCALE,
};
use crate::agents::intermediation::tax::{pending_assessment, quarterly_taxpayer, TaxAmount};
use crate::agents::intermediation::tax_books::lot_basis;
use crate::agents::intermediation::{Debt, SettlementStatus};
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::order_system::reserved_balances;
use crate::agents::requests::{Payee, RequestBoard};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::markets::InventoryBasis;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use fes_data::SimulationConfig;
use std::collections::{BTreeMap, HashMap};

/// One owned lot, wherever it lies.
pub(crate) struct Good {
    pub good: i32,
    pub units: i32,
    pub basis: Option<InventoryBasis>,
    pub currency: Option<i32>,
}

/// Debts of a company before its capital debts and the spin-off claim, in its currency.
pub(crate) struct Senior {
    pub debts: i64,
    pub deposits: i64,
    pub tax_due: i64,
}

/// Adds amounts of several currencies in one, rounded once at the end.
struct Sum<'a> {
    rates: &'a CurrencyState,
    to: i32,
    raw: i128,
}

impl<'a> Sum<'a> {
    fn new(world: &'a WorldState, to: i32) -> Self {
        Self {
            rates: world.get::<CurrencyState>(),
            to,
            raw: 0,
        }
    }

    fn add(&mut self, coins: i64, from: i32) {
        self.add_raw(TaxAmount::from_coins(coins).raw(), from);
    }

    fn add_raw(&mut self, raw: i128, from: i32) {
        self.raw += revalue(self.rates, raw, from, self.to);
    }

    fn of(mut self, amounts: impl Iterator<Item = (i64, i32)>) -> i64 {
        for (coins, currency) in amounts {
            self.add(coins, currency);
        }
        self.coins()
    }

    fn coins(self) -> i64 {
        whole(self.raw)
    }
}

fn whole(raw: i128) -> i64 {
    // Only amounts no world holds reach the bound, which leaves the sums of figures room.
    const MOST: i128 = i64::MAX as i128 / 16;
    round_half_away(raw, SCALE).clamp(-MOST, MOST) as i64
}

/// A damage or a penalty due, in its currency.
#[derive(Clone, Copy)]
struct Claim {
    row: Option<i32>,
    due: i64,
    currency: i32,
}

/// The stores that name an account in every entry, by that account: built once for a reader of
/// several owners.
struct Books<'a> {
    debts: ByAccount<&'a Debt>,
    claims: ByAccount<Claim>,
    set_aside: ByAccount<(i64, i32)>,
    reserves: ByAccount<i64>,
}

type ByAccount<T> = HashMap<Account, Vec<T>>;

fn by_account<T>(entries: impl Iterator<Item = (Account, T)>) -> ByAccount<T> {
    let mut found = ByAccount::new();
    for (account, entry) in entries {
        found.entry(account).or_default().push(entry);
    }
    found
}

/// The account's entries, from the reader's books when it has them.
fn entries_of<T: Copy>(
    books: Option<&ByAccount<T>>,
    account: Account,
    all: impl Iterator<Item = (Account, T)>,
) -> Vec<T> {
    let Some(books) = books else {
        let own = all.filter(|(named, _)| *named == account);
        return own.map(|(_, entry)| entry).collect();
    };
    books.get(&account).cloned().unwrap_or_default()
}

/// The assets and debts of a set of owners with their goods.
pub(crate) struct AssetReader<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    /// Debts a payment pass holds outside the table.
    taken: &'a [Debt],
    goods: BTreeMap<Account, Vec<Good>>,
    books: Option<Books<'a>>,
}

impl<'a> AssetReader<'a> {
    pub(crate) fn new(
        world: &'a WorldState,
        nodes: &'a NodeTable,
        taken: &'a [Debt],
        owners: impl IntoIterator<Item = Account>,
    ) -> Self {
        let mut reader = Self {
            world,
            nodes,
            taken,
            goods: owners.into_iter().map(|owner| (owner, vec![])).collect(),
            books: None,
        };
        if reader.goods.len() > 1 {
            reader.books = Some(Books {
                debts: by_account(reader.all_debts()),
                claims: by_account(reader.all_claims()),
                set_aside: by_account(reader.all_set_aside()),
                reserves: by_account(reserved_balances(world)),
            });
        }
        reader.collect_cargo();
        reader.collect_shelves();
        reader
    }

    /// A company with its members.
    pub(crate) fn of_company(
        world: &'a WorldState,
        nodes: &'a NodeTable,
        taken: &'a [Debt],
        company: i32,
    ) -> Self {
        let book = &world.get::<ContractTable>().partnership;
        let rows = book.members(company).into_iter().map(Account::Merchant);
        Self::new(world, nodes, taken, rows.chain([Account::Group(company)]))
    }

    /// For the figures that count no goods.
    pub(crate) fn without_goods(world: &'a WorldState, nodes: &'a NodeTable) -> Self {
        Self {
            world,
            nodes,
            taken: &[],
            goods: BTreeMap::new(),
            books: None,
        }
    }

    fn collect_cargo(&mut self) {
        let cargo = self.world.get::<CargoTable>();
        let good = |good, lot: &CargoLot| Good {
            good,
            units: lot.units,
            basis: lot.basis,
            currency: lot.basis_currency,
        };
        if let [owner] = *self.goods.keys().copied().collect::<Vec<_>>() {
            let holder = match owner {
                Account::Merchant(row) => Some(merchant_holder(row)),
                _ => None,
            };
            let owned = |holder, lot: &CargoLot| {
                lot.title()
                    .map_or_else(|| holder_owns(holder, owner), |title| title == owner)
            };
            let found = cargo.lots_where(holder, owned);
            let list = self.goods.get_mut(&owner).expect("one owner");
            list.extend(found.iter().map(|(id, lot)| good(*id, lot)));
            return;
        }
        let rows = self.world.get::<AgentTable>().count();
        for (holder, id, lot) in cargo.basis_lots() {
            let row = holder.wrapping_sub(merchant_holder(0));
            let holding = ((row as usize) < rows).then_some(Account::Merchant(row));
            let owner = lot.title().or(holding);
            if let Some(list) = owner.and_then(|owner| self.goods.get_mut(&owner)) {
                list.push(good(id, &lot));
            }
        }
    }

    fn collect_shelves(&mut self) {
        let markets = self.world.get::<MarketStore>();
        for (&owner, list) in &mut self.goods {
            let lots = markets.owner_walk(owner, None);
            list.extend(lots.map(|(cell, lot)| Good {
                good: markets.cell_good[cell],
                units: lot.units,
                basis: lot.basis,
                currency: lot.basis_currency,
            }));
        }
    }

    fn currency_at(&self, node: i32) -> i32 {
        node_currency(self.nodes, node)
    }

    pub(crate) fn company_currency(&self, company: i32) -> i32 {
        self.currency_at(self.world.get::<GroupTable>().node[company as usize])
    }

    pub(crate) fn row_currency(&self, row: i32) -> i32 {
        self.currency_at(self.world.get::<AgentTable>().home[row as usize])
    }

    /// (lower of cost and home-market value, cost) of the owner's goods.
    fn goods_value(&self, owner: Account, home: i32, taxpayer: i32) -> (i64, i64) {
        let quarterly = self.quarterly(taxpayer);
        let (mut lower, mut at_cost) = (0, 0);
        for lot in &self.goods[&owner] {
            let (cost, value) = self.good_value(lot, home, (taxpayer, quarterly));
            at_cost += cost;
            lower += cost.min(value);
        }
        (whole(lower), whole(at_cost))
    }

    fn quarterly(&self, taxpayer: i32) -> bool {
        let turn = self.world.get::<crate::SimClock>().turn;
        quarterly_taxpayer(self.world, Account::Group(taxpayer), turn).is_some()
    }

    /// Raw cost and home-market value of one lot, in the currency of `home`.
    fn good_value(
        &self,
        lot: &Good,
        home: i32,
        (taxpayer, quarterly): (i32, bool),
    ) -> (i128, i128) {
        let currency = self.currency_at(home);
        let rates = self.world.get::<CurrencyState>();
        let basis = lot_basis(lot.basis, quarterly, taxpayer);
        let cost = revalue(rates, basis, lot.currency.unwrap_or(currency), currency);
        let value = home_market_value(self.world, self.nodes, home, lot.good, lot.units, currency);
        (cost, value)
    }

    /// The lower of cost and home-market value of goods of a member, in whole coins rounded down.
    pub(crate) fn lower_value(&self, row: i32, company: i32, lot: &Good) -> i64 {
        let home = self.world.get::<AgentTable>().home[row as usize];
        let (cost, value) = self.good_value(lot, home, (company, self.quarterly(company)));
        (cost.min(value) / SCALE) as i64
    }

    pub(crate) fn row(&self, row: i32) -> RowAssets {
        let table = self.world.get::<ContractTable>();
        let agents = self.world.get::<AgentTable>();
        let company = table
            .partnership
            .accounts
            .get(&row)
            .map_or(agents.group[row as usize], |account| account.company);
        let owner = Account::Merchant(row);
        let currency = self.row_currency(row);
        let (lots, lots_at_cost) = self.goods_value(owner, agents.home[row as usize], company);
        let vehicle = table.company_tax.vehicle_books.get(&row).map_or(0, |book| {
            let mut sum = Sum::new(self.world, currency);
            sum.add_raw(book.remaining_book_value().raw(), book.currency);
            sum.coins()
        });
        RowAssets {
            coins: own_coins(self.world, row as usize),
            lots,
            lots_at_cost,
            set_aside: self.set_aside(owner, currency),
            vehicle,
            own_debts: Sum::new(self.world, currency).of(self.row_debts(row)),
            tagged_debts: Sum::new(self.world, currency).of(self.tagged_debts(row, company)),
        }
    }

    fn row_debts(&self, row: i32) -> impl Iterator<Item = (i64, i32)> + '_ {
        let owner = Account::Merchant(row);
        let loan = merchant_loan(self.world, self.nodes, row);
        let bills = self.world.try_get::<BillRoom>().into_iter();
        let markets = self.world.get::<MarketStore>();
        let bills = bills
            .flat_map(|room| &room.secured)
            .filter(move |bill| bill.borrower == owner)
            .map(|bill| {
                let market = markets.market_for_cell(bill.cell);
                (bill.balance, self.currency_at(market))
            });
        let capital = self.capital_debts(move |debt| debt.debtor == owner);
        let own = self.debts_of(owner).into_iter();
        let own = own.map(|debt| (debt.outstanding, debt.currency));
        loan.map(|(currency, balance)| (balance, currency))
            .into_iter()
            .chain(bills)
            .chain(own)
            .chain(capital)
    }

    fn capital_debts(
        &self,
        keep: impl Fn(&super::CapitalDebt) -> bool + 'a,
    ) -> impl Iterator<Item = (i64, i32)> + 'a {
        let world: &'a WorldState = self.world;
        let debts = world
            .get::<ContractTable>()
            .partnership
            .capital_debts
            .iter();
        debts
            .filter(move |debt| keep(debt))
            .map(|debt| (debt.outstanding, debt.currency))
    }

    /// The company's open operating debts that name the row.
    fn tagged_debts(&self, row: i32, company: i32) -> impl Iterator<Item = (i64, i32)> + '_ {
        let debtor = Account::Group(company);
        let named = self.debts_of(debtor).into_iter();
        named
            .filter(move |debt| debt.row == Some(row) && charged_to_row(debt.kind))
            .map(|debt| (debt.outstanding, debt.currency))
            .chain(self.claims_on(debtor, Some(row)))
    }

    fn all_debts(&self) -> impl Iterator<Item = (Account, &'a Debt)> {
        all_debts(self.world, self.taken).map(|debt| (debt.debtor, debt))
    }

    fn debts_of(&self, debtor: Account) -> Vec<&'a Debt> {
        let books = self.books.as_ref().map(|books| &books.debts);
        entries_of(books, debtor, self.all_debts())
    }

    /// Damages and penalties that are owed and not paid: those of closed contracts are custody
    /// claims, an open contract keeps its delay penalty in its terms and the interest on it in
    /// its progress.
    fn all_claims(&self) -> impl Iterator<Item = (Account, Claim)> + 'a {
        let world: &'a WorldState = self.world;
        let table = world.get::<ContractTable>();
        let closed = table.custody.claims.iter().map(|claim| {
            let due = Claim {
                row: claim.debt.row,
                due: claim.remaining(),
                currency: claim.debt.currency,
            };
            (claim.debt.debtor, due)
        });
        let open = table.detailed_carriage.iter().filter_map(|(id, load)| {
            let terms = &table.intermediation.carriage[id];
            let progress = table.carriage_progress.get(id)?;
            let interest = progress
                .late_liability
                .map_or(0, |late| late.penalty_interest);
            let due = terms.penalty - progress.penalties_paid + interest;
            let claim = Claim {
                row: Some(load.row),
                due,
                currency: terms.currency,
            };
            (terms.status != SettlementStatus::Closed && due > 0).then_some((terms.carrier, claim))
        });
        closed.chain(open)
    }

    fn claims_on(&self, debtor: Account, row: Option<i32>) -> impl Iterator<Item = (i64, i32)> {
        let books = self.books.as_ref().map(|books| &books.claims);
        entries_of(books, debtor, self.all_claims())
            .into_iter()
            .filter(move |claim| row.is_none() || claim.row == row)
            .map(|claim| (claim.due, claim.currency))
    }

    /// Deposits paid, bonds and freight in escrow.
    fn all_set_aside(&self) -> impl Iterator<Item = (Account, (i64, i32))> + 'a {
        let (world, nodes): (&'a WorldState, &'a NodeTable) = (self.world, self.nodes);
        let table = world.get::<ContractTable>();
        let buyers = table.buyer.iter().enumerate();
        let deposits = buyers.map(|(contract, &buyer)| {
            let currency = node_currency(nodes, table.to_node[contract]);
            (party_account(buyer), (table.prepaid[contract], currency))
        });
        let escrows = &table.intermediation.escrows;
        let escrows = escrows.iter().flat_map(|(id, escrow)| {
            let extra = table.intermediation.carriage.get(id);
            let (funder, extra) = extra.and_then(|terms| terms.replacement.as_ref()).map_or(
                (escrow.principal, 0),
                |extra| {
                    let open =
                        extra.freight_deposited - extra.freight_paid - extra.freight_refunded;
                    (extra.funder, open.clamp(0, escrow.balance))
                },
            );
            [
                (funder, (extra, escrow.currency)),
                (escrow.principal, (escrow.balance - extra, escrow.currency)),
            ]
        });
        deposits.chain(escrows)
    }

    /// Z: deposits paid, bonds, order reserves, freight in escrow and coins on a relocation.
    fn set_aside(&self, owner: Account, currency: i32) -> i64 {
        let table = self.world.get::<ContractTable>();
        let books = self.books.as_ref();
        let mut sum = Sum::new(self.world, currency);
        let aside = books.map(|books| &books.set_aside);
        for (coins, currency) in entries_of(aside, owner, self.all_set_aside()) {
            sum.add(coins, currency);
        }
        if let Some((origin, coins)) = table.relocations.coins_of(owner) {
            sum.add(coins, self.currency_at(origin));
        }
        if let Account::Merchant(row) = owner {
            let reserves = books.map(|books| &books.reserves);
            for amount in entries_of(reserves, owner, reserved_balances(self.world)) {
                sum.add(amount, currency);
            }
            for (coins, currency) in self.held_by_the_board(row) {
                sum.add(coins, currency);
            }
        }
        sum.coins()
    }

    /// The row's bond and what the request board still owes it.
    fn held_by_the_board(&self, row: i32) -> Vec<(i64, i32)> {
        let Some(board) = self.world.try_get::<RequestBoard>() else {
            return vec![];
        };
        let bond = board
            .lot_of(row)
            .map(|lot| (lot.bond, board.requests()[lot.request].node));
        let owed = board.owed().iter();
        let owed = owed.filter(|owed| owed.to == Payee::Group(row));
        bond.into_iter()
            .chain(owed.map(|owed| (owed.coins, owed.node)))
            .map(|(coins, node)| (coins, self.currency_at(node)))
            .collect()
    }

    /// A foreign balance can round to zero when valued in the home currency.
    pub(crate) fn owes_senior(&self, company: i32) -> bool {
        let row = Account::Group(company);
        self.debts_of(row).iter().any(|d| d.outstanding > 0)
            || self.claims_on(row, None).any(|(coins, _)| coins > 0)
    }

    /// What the company's coins must cover before a member gets any for good.
    pub(crate) fn senior(&self, company: i32) -> Senior {
        let table = self.world.get::<ContractTable>();
        let (owner, currency) = (Account::Group(company), self.company_currency(company));
        let sum = || Sum::new(self.world, currency);
        let debts = self.debts_of(owner).into_iter();
        let debts = debts.map(|debt| (debt.outstanding, debt.currency));
        let deposits = table.seller.iter().enumerate();
        let deposits = deposits
            .filter(|(_, &seller)| party_account(seller) == owner)
            .map(|(at, _)| (table.prepaid[at], self.currency_at(table.to_node[at])));
        let tax = pending_assessment(self.world, company).into_iter();
        Senior {
            debts: sum().of(debts.chain(self.claims_on(owner, None))),
            deposits: sum().of(deposits),
            tax_due: sum().of(tax.map(|((_, currency), coins)| (coins, currency))),
        }
    }

    pub(crate) fn capital_owed(&self, company: i32) -> i64 {
        let owed = self.capital_debts(move |debt| debt.debtor == Account::Group(company));
        Sum::new(self.world, self.company_currency(company)).of(owed)
    }

    pub(crate) fn company(&self, company: i32) -> CompanyFigures {
        let table = self.world.get::<ContractTable>();
        let groups = self.world.get::<GroupTable>();
        let (owner, node) = (Account::Group(company), groups.node[company as usize]);
        let currency = self.currency_at(node);
        let sum = || Sum::new(self.world, currency);
        let senior = self.senior(company);
        CompanyFigures {
            coins: groups.cash[company as usize],
            lots: self.goods_value(owner, node, company).0,
            set_aside: self.set_aside(owner, currency),
            claims: sum().of(self.capital_debts(move |debt| debt.creditor == owner)),
            rows: sum().of(self.row_equity(company)),
            debts: senior.debts,
            capital_debts: self.capital_owed(company),
            spin_off: table
                .intermediation
                .spin_off_claims
                .get(&company)
                .map_or(0, |claim| {
                    sum().of([(claim.outstanding_principal, claim.currency)].into_iter())
                }),
            deposits: senior.deposits,
            tax_due: senior.tax_due,
        }
    }

    /// h − K* of each member, in the row's currency.
    fn row_equity(&self, company: i32) -> impl Iterator<Item = (i64, i32)> + '_ {
        let book = &self.world.get::<ContractTable>().partnership;
        book.members(company).into_iter().map(move |row| {
            let (account, assets) = (&book.accounts[&row], &self.row(row));
            let figures = RowFigures { account, assets };
            (figures.holding() - figures.own_left(), account.currency)
        })
    }
}

/// The account of a supply contract's party: a group, or a merchant row on its own.
fn party_account(party: i32) -> Account {
    if party < 0 {
        Account::Merchant(!party)
    } else {
        Account::Group(party)
    }
}

/// What merchants owe in home coins, rounded once per row. An overdue row cannot found (NC5).
pub(crate) fn founding_debts(world: &WorldState, nodes: &NodeTable) -> Vec<Option<i64>> {
    use crate::agents::bank_npc::merchant_of;
    use crate::agents::merchants::exits::own_debts::debt_ages;
    use crate::agents::NpcLoanTable;
    use fes_core::WorldLevel;

    let agents = world.get::<AgentTable>();
    let ages = debt_ages(world);
    let mut sums: Vec<_> = agents
        .home
        .iter()
        .zip(ages)
        .map(|(&home, age)| (age == 0).then(|| Sum::new(world, node_currency(nodes, home))))
        .collect();
    let mut note = |who, amount, currency, overdue| {
        let Account::Merchant(row) = who else { return };
        let slot = &mut sums[row as usize];
        if overdue {
            *slot = None;
        } else if let Some(sum) = slot {
            sum.add(amount, currency);
        }
    };
    if let Some(loans) = world.try_get::<NpcLoanTable>() {
        for (at, &borrower) in loans.borrower.iter().enumerate() {
            if let Some(row) = merchant_of(borrower) {
                let bank =
                    loans.owed(at).lender.nation(world) + nodes.level_start(WorldLevel::Nation);
                note(
                    Account::Merchant(row),
                    loans.balance[at],
                    node_currency(nodes, bank),
                    loans.overdue_weeks[at] > 0,
                );
            }
        }
    }
    if let Some(room) = world.try_get::<BillRoom>() {
        let turn = world.get::<crate::SimClock>().turn;
        let markets = world.get::<MarketStore>();
        for bill in room.secured.iter().filter(|b| b.recourse) {
            let market = markets.market_for_cell(bill.cell);
            note(
                bill.borrower,
                bill.balance,
                node_currency(nodes, market),
                bill.due < turn,
            );
        }
    }
    if let Some(table) = world.try_get::<ContractTable>() {
        for debt in all_debts(world, &[]) {
            note(debt.debtor, debt.outstanding, debt.currency, false);
        }
        for debt in &table.partnership.capital_debts {
            note(debt.debtor, debt.outstanding, debt.currency, false);
        }
    }
    sums.into_iter().map(|s| s.map(Sum::coins)).collect()
}

pub(crate) fn row_assets(
    world: &WorldState,
    nodes: &NodeTable,
    taken: &[Debt],
    row: i32,
) -> RowAssets {
    AssetReader::new(world, nodes, taken, [Account::Merchant(row)]).row(row)
}

pub(crate) fn company_figures(
    world: &WorldState,
    nodes: &NodeTable,
    taken: &[Debt],
    company: i32,
) -> CompanyFigures {
    AssetReader::of_company(world, nodes, taken, company).company(company)
}

/// The debts of both stores: the table's and the tolls of carriage dispatches.
fn all_debts<'a>(world: &'a WorldState, taken: &'a [Debt]) -> impl Iterator<Item = &'a Debt> {
    let table = world.get::<ContractTable>();
    let tolls = table.carriage_progress.values();
    let tolls = tolls.flat_map(|progress| progress.toll_arrears.iter().map(|arrear| &arrear.debt));
    table.intermediation.debts.iter().chain(taken).chain(tolls)
}

/// What the row itself owes, from both stores.
pub(crate) fn own_debts<'a>(
    world: &'a WorldState,
    taken: &'a [Debt],
    row: i32,
) -> impl Iterator<Item = &'a Debt> {
    let debtor = Account::Merchant(row);
    all_debts(world, taken).filter(move |debt| debt.debtor == debtor)
}

pub(crate) fn weekly_upkeep(world: &WorldState, config: &SimulationConfig, row: i32) -> i64 {
    let agents = world.get::<AgentTable>();
    let row = row as usize;
    let traits = MerchantTraitTable::new(config);
    vehicle_upkeep(
        config.merchant_upkeep[usize::from(agents.scale[row])],
        traits.upkeep_raw[usize::from(agents.trait_id[row])],
        config.merchant_vehicle_cost[usize::from(agents.vehicle[row])].raw(),
    )
}

/// W: the coins a member works with.
pub(crate) fn working_cash(world: &WorldState, config: &SimulationConfig, row: i32) -> i64 {
    let group = world.get::<AgentTable>().group[row as usize];
    let kinds = &world.get::<GroupTable>().kind;
    let carrier = kinds.get(group as usize) == Some(&crate::agents::groups::KIND_CARRIER);
    let weeks = config.merchant_reserve_upkeep_weeks + config.merchant_exits.trade_weeks(carrier);
    weekly_upkeep(world, config, row) * i64::from(weeks)
}

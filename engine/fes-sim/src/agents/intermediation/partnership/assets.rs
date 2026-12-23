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
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::order_system::reserved_balances;
use crate::agents::requests::{Payee, RequestBoard};
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::markets::InventoryBasis;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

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
    i64::try_from(round_half_away(raw, SCALE)).expect("a figure fits coins")
}

/// The assets and debts of a set of owners, their goods collected in one walk of the lots.
pub(crate) struct AssetReader<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    /// Debts a payment pass holds outside the table.
    taken: &'a [Debt],
    goods: BTreeMap<Account, Vec<Good>>,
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
        };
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
        for (cell, lot) in markets.titled_lots() {
            if let Some(list) = self.goods.get_mut(&lot.owner) {
                list.push(Good {
                    good: markets.cell_good[cell],
                    units: lot.units,
                    basis: lot.basis,
                    currency: lot.basis_currency,
                });
            }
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
            coins: agents.cash[row as usize],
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
        let own =
            own_debts(self.world, self.taken, row).map(|debt| (debt.outstanding, debt.currency));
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
        all_debts(self.world, self.taken)
            .filter(move |debt| {
                debt.debtor == debtor && debt.row == Some(row) && charged_to_row(debt.kind)
            })
            .map(|debt| (debt.outstanding, debt.currency))
            .chain(self.claims_on(debtor, Some(row)))
    }

    /// Damages and penalties the account owes and has not paid: those of closed contracts are
    /// custody claims, an open contract keeps its delay penalty in its terms.
    fn claims_on(
        &self,
        debtor: Account,
        row: Option<i32>,
    ) -> impl Iterator<Item = (i64, i32)> + '_ {
        let table = self.world.get::<ContractTable>();
        let claims = table.custody.claims.iter();
        let claims = claims
            .filter(move |claim| {
                claim.debt.debtor == debtor && (row.is_none() || claim.debt.row == row)
            })
            .map(|claim| (claim.remaining(), claim.debt.currency));
        let open = table
            .detailed_carriage
            .iter()
            .filter_map(move |(id, load)| {
                let terms = &table.intermediation.carriage[id];
                let due = terms.penalty - table.carriage_progress.get(id)?.penalties_paid;
                let named = terms.carrier == debtor && row.is_none_or(|row| load.row == row);
                (named && terms.status != SettlementStatus::Closed && due > 0)
                    .then_some((due, terms.currency))
            });
        claims.chain(open)
    }

    /// Z: deposits paid, bonds, order reserves, freight in escrow and coins on a relocation.
    fn set_aside(&self, owner: Account, currency: i32) -> i64 {
        let table = self.world.get::<ContractTable>();
        let mut sum = Sum::new(self.world, currency);
        for (contract, &buyer) in table.buyer.iter().enumerate() {
            if party_account(buyer) == owner {
                let node = table.to_node[contract];
                sum.add(table.prepaid[contract], self.currency_at(node));
            }
        }
        for (id, escrow) in &table.intermediation.escrows {
            let extra = table.intermediation.carriage.get(id);
            let (funder, extra) = extra.and_then(|terms| terms.replacement.as_ref()).map_or(
                (escrow.principal, 0),
                |extra| {
                    let open =
                        extra.freight_deposited - extra.freight_paid - extra.freight_refunded;
                    (extra.funder, open.clamp(0, escrow.balance))
                },
            );
            if funder == owner {
                sum.add(extra, escrow.currency);
            }
            if escrow.principal == owner {
                sum.add(escrow.balance - extra, escrow.currency);
            }
        }
        if let Some((origin, coins)) = table.relocations.coins_of(owner) {
            sum.add(coins, self.currency_at(origin));
        }
        if let Account::Merchant(row) = owner {
            let reserves = reserved_balances(self.world);
            for (_, amount) in reserves.filter(|(account, _)| *account == owner) {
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

    /// What the company's coins must cover before a member gets any for good.
    pub(crate) fn senior(&self, company: i32) -> Senior {
        let table = self.world.get::<ContractTable>();
        let (owner, currency) = (Account::Group(company), self.company_currency(company));
        let sum = || Sum::new(self.world, currency);
        let debts = all_debts(self.world, self.taken)
            .filter(|debt| debt.debtor == owner)
            .map(|debt| (debt.outstanding, debt.currency));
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
            capital_debts: sum().of(self.capital_debts(move |debt| debt.debtor == owner)),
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

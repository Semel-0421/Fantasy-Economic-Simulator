//! Loans of NPC facilities and merchant groups (C# `BankSystem.ServiceNpc`, `LendToNpcs`,
//! `NpcLending.Lend`, `NpcBorrowers`; DEC-037, DEC-038, DEC-044, DEC-046, DEC-061).
use super::asset_prices::{facility_upkeep, facility_value, Refs};
use super::balance_sheet::cargo_value;
use super::bank_system::{interest, Bank};
use super::cargo::{merchant_holder, CargoLot, CargoTable};
use super::companies::{is_bankrupt, money::rescue, owner_is_bankrupt};
use super::facilities::{FacilityTable, OWNER_NPC};
use super::finance::IncomeTaxState;
use super::loans::NpcLoanTable;
use super::merchants::AgentTable;
use super::money_ledger::merchant_settles_at;
use super::private_banks::lender::{
    book_loss, cheapest, loan_rate, open_lenders, pay_out_loan, reduce_loan, take_repayment,
    LenderId,
};
use super::production::bankruptcy::{seize_facility_in, NpcLoanDefaulted};
use super::share_capital::Desk;
use crate::agents::merchants::coins_at_bank::{own_coins, top_up};
use crate::agents::merchants::exits::credit::{note_credit_loss, Refusals};
use crate::agents::merchants::exits::dealer_sale::DealerSale;
use crate::economy::{markets::InventoryBasis, MarketStore};
use crate::stats::bond_evidence::{record_npc_loan, NpcRepaid};
use crate::stats::{
    distribute_sale_proceeds, record_goods, transfer, Account, GoodsRecord, TransferKind,
};
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::SimulationConfig;

const MERCHANT_BASE: i32 = 1 << 28;

pub(crate) fn borrower_account(borrower: i32) -> Account {
    if borrower >= MERCHANT_BASE {
        Account::Merchant(borrower - MERCHANT_BASE)
    } else {
        Account::Facility(borrower)
    }
}

/// The merchant row behind a borrower.
pub(crate) fn merchant_of(borrower: i32) -> Option<i32> {
    (borrower >= MERCHANT_BASE).then(|| borrower - MERCHANT_BASE)
}

/// C# `NpcBorrowers.Merchant`.
pub fn merchant_borrower(agent: i32) -> i32 {
    MERCHANT_BASE + agent
}

impl IncomeTaxState {
    /// C# `MoveFacilityCapital`.
    pub fn move_facility_capital(&mut self, f: usize, amount: i64) {
        if let Some(start) = self.facility_start.get_mut(f) {
            *start += amount;
        }
    }

    /// C# `MoveMerchantCapital`.
    pub fn move_merchant_capital(&mut self, a: usize, amount: i64) {
        if let Some(start) = self.merchant_start.get_mut(a) {
            *start += amount;
        }
    }
}

impl NpcLoanTable {
    /// A new loan of the lender's own money, no instalment due yet.
    pub fn add(&mut self, borrower: i32, lender: i32, balance: i64, weekly: i64) {
        self.borrower.push(borrower);
        self.lender.push(lender);
        self.balance.push(balance);
        self.capital_part.push(balance);
        self.interest.push(0);
        self.weekly_payment.push(weekly);
        self.due.push(0);
        self.overdue_weeks.push(0);
        self.rate.push(Fx::ZERO);
    }
}

/// C# `NpcLending.Lend`: up to `amount` from the cheapest of the nation's lenders. No loan is over
/// the config share of what its lender has to lend; when none can lend the whole amount, the one
/// with the most lends what it can. Returns what was lent.
pub fn lend(world: &mut WorldState, r: Refs, borrower: i32, nation: i32, amount: i64) -> i64 {
    if borrower < MERCHANT_BASE
        && crate::agents::facilities::closing::is_leaving(world, borrower as usize)
    {
        return 0;
    }
    let config = &r.db.config;
    let term = config.npc_loan_term_weeks;
    let last_week = Some(world.get::<crate::clock::SimClock>().turn + term);
    let mut lenders = open_lenders(world, r, nation, true, last_week);
    for (_, room) in &mut lenders {
        *room = config.npc_loan_max_reserve_share.mul_int(*room);
    }
    let most = lenders.iter().map(|&(_, room)| room).max().unwrap_or(0);
    let amount = amount.min(most);
    if amount <= 0 {
        return 0;
    }
    let Some(lender) = cheapest(world, config, &lenders, last_week, amount) else {
        return 0;
    };
    let rate = loan_rate(world, lender);
    let interest = interest(rate, amount, term);
    let account = borrower_account(borrower);
    let owed = pay_out_loan(
        world,
        config,
        lender,
        account,
        (amount, interest),
        last_week,
    );
    let weekly = (owed.balance + i64::from(term) - 1) / i64::from(term);
    let loans = world.get_mut::<NpcLoanTable>();
    loans.add(borrower, lender.0, owed.balance, weekly);
    *loans.interest.last_mut().expect("the new loan") = interest;
    *loans.rate.last_mut().expect("the new loan") = rate;
    *loans.capital_part.last_mut().expect("the new loan") = owed.capital_part;
    record_npc_loan(world, nation, amount, interest, 0, 0);
    amount
}

/// Takes up to `amount` of a merchant's coins for its loan: a repayment, or the price of cargo the
/// lender has the first claim on.
pub(crate) fn take_from_merchant(
    world: &mut WorldState,
    config: &SimulationConfig,
    row: usize,
    (amount, kind): (i64, TransferKind),
) {
    let loans = world.get::<NpcLoanTable>();
    let (borrower, owed) = (loans.borrower[row], loans.owed(row));
    let payer = borrower_account(borrower);
    let paid = if kind == TransferKind::CollateralSeizure {
        let capital = owed.lender.capital_account();
        let taken = transfer(world, payer, capital, amount.min(owed.balance), kind);
        owed.part(world, taken)
    } else {
        take_repayment(world, owed, payer, amount)
    };
    let merchant = (borrower - MERCHANT_BASE) as usize;
    let taxes = world.get_mut::<IncomeTaxState>();
    taxes.move_merchant_capital(merchant, -paid.balance);
    reduce_loan::<NpcLoanTable>(world, config, row, paid);
    let nation = owed.lender.nation(world);
    record_npc_loan(world, nation, 0, 0, paid.balance, 0);
}

/// Retire the outstanding claim: the lender bears what the proceeds do not cover. Collateral
/// proceeds can exceed the debt. Returns who bore the loss, together the whole of it.
pub(crate) fn close_npc_loan(
    world: &mut WorldState,
    config: &SimulationConfig,
    row: usize,
    proceeds: i64,
) -> Vec<(Account, i64)> {
    let owed = world.get::<NpcLoanTable>().owed(row);
    let recovered = proceeds.min(owed.balance);
    reduce_loan::<NpcLoanTable>(world, config, row, owed.part(world, recovered));
    let loans = world.get_mut::<NpcLoanTable>();
    let (borrower, lost) = (loans.borrower[row], loans.owed(row));
    loans.remove_row_swap_back(row);
    let nation = owed.lender.nation(world);
    record_npc_loan(world, nation, 0, 0, recovered, lost.balance);
    if let Some(row) = merchant_of(borrower).filter(|_| lost.balance > 0) {
        note_credit_loss(world, row);
    }
    book_loss(world, lost, borrower_account(borrower))
}

pub(crate) fn internal_sale_basis(prior: InventoryBasis, group: i32, book: i64) -> InventoryBasis {
    let Some(prior_book) = prior.book_cost() else {
        return prior;
    };
    let cost = prior
        .group
        .filter(|&(id, _)| id == group)
        .map_or(prior_book, |(_, cost)| cost);
    InventoryBasis {
        book,
        group: Some((group, cost)),
        tax: prior.carried_tax(group, cost, cost, 0),
    }
}

/// What a seized cargo lot needs to know about the sale it belongs to.
struct SeizedLot {
    cell: usize,
    buyer: Account,
    price: i64,
    good: i32,
    sale: GoodsRecord,
    seller_group: Option<i32>,
    internal_group: Option<i32>,
    continent: i32,
    market_count: usize,
    destination: i32,
}

/// The same loan, tax and evidence entries whether paid from earnings or a rescue.
pub(crate) fn pay_npc_loan(
    world: &mut WorldState,
    config: &SimulationConfig,
    l: usize,
    amount: i64,
    repaid: &mut NpcRepaid,
) -> i64 {
    let loans = world.get::<NpcLoanTable>();
    let (borrower, owed) = (loans.borrower[l], loans.owed(l));
    let payment = take_repayment(world, owed, borrower_account(borrower), amount);
    let paid = payment.balance;
    repaid.add(world, owed.lender.nation(world), paid);
    let books = world.get_mut::<IncomeTaxState>();
    if let Some(a) = merchant_of(borrower) {
        books.move_merchant_capital(a as usize, -paid);
    } else {
        books.move_facility_capital(borrower as usize, -paid);
    }
    reduce_loan::<NpcLoanTable>(world, config, l, payment);
    paid
}

impl Bank<'_> {
    /// Instalments come out of the borrower's cash; after the grace period the bank takes the
    /// facility, or a merchant group's cargo, and writes off what that does not cover.
    #[cfg(test)]
    pub(crate) fn service_npc(&mut self, l: usize) {
        let mut repaid = NpcRepaid::default();
        self.service_npc_into(l, &mut repaid);
        repaid.post(self.world);
    }

    /// `service_npc` with the repayment's bond evidence summed into `repaid`; the caller posts it.
    pub(crate) fn service_npc_into(&mut self, l: usize, repaid: &mut NpcRepaid) {
        let loans = self.world.get::<NpcLoanTable>();
        let (borrower, lender) = (loans.borrower[l], LenderId(loans.lender[l]));
        let nation = lender.nation(self.world);
        let merchant = borrower >= MERCHANT_BASE;
        let late = self.world.get_mut::<NpcLoanTable>().grow_overdue(l);
        if late > 0 {
            record_npc_loan(self.world, nation, 0, late, 0, 0);
        }
        if !merchant
            && self.world.get::<FacilityTable>().owner[borrower as usize]
                == super::facilities::OWNER_BANK
        {
            return;
        }
        let a = (borrower.wrapping_sub(MERCHANT_BASE)) as usize;
        let loans = self.world.get_mut::<NpcLoanTable>();
        loans.due[l] = loans.balance[l].min(loans.due[l] + loans.weekly_payment[l]);
        let due = loans.due[l];
        top_up(self.world, borrower_account(borrower), due);
        let paid = pay_npc_loan(self.world, &self.r.db.config, l, due, repaid);
        if merchant {
            self.spent_loans += paid;
        }
        let loans = self.world.get_mut::<NpcLoanTable>();
        if loans.balance[l] == 0 {
            loans.remove_row_swap_back(l);
            return;
        }
        loans.overdue_weeks[l] = if loans.due[l] > 0 {
            loans.overdue_weeks[l] + 1
        } else {
            0
        };
        if loans.overdue_weeks[l] <= self.r.db.config.loan_grace_weeks {
            return;
        }
        if !merchant {
            let f = borrower as usize;
            if owner_is_bankrupt(self.world, f) {
                return;
            }
            let shortfall = self.world.get::<FacilityTable>().cash[f]
                .saturating_neg()
                .max(0);
            let mut desk = Desk {
                world: self.world,
                events: self.events,
                offers: self.offers,
                r: self.r,
                turn: self.turn,
            };
            if rescue(&mut desk, f, shortfall, Some(l), repaid) {
                return;
            }
        }
        if lender.group().is_none() && self.set_off_claim(l, borrower, nation, repaid) {
            return;
        }
        if merchant {
            self.seize_merchant_cargo(l, a, lender);
        } else {
            seize_facility_in(
                self.world,
                self.events,
                self.r,
                self.turn,
                borrower as usize,
            );
        }
    }

    /// 5.1b E8a: a national bank's overdue loan first takes the borrowing group's custody claim held
    /// at that bank, booked as a payment of the week. True when that pays the loan off.
    fn set_off_claim(
        &mut self,
        l: usize,
        borrower: i32,
        nation: i32,
        repaid: &mut NpcRepaid,
    ) -> bool {
        let group = if borrower >= MERCHANT_BASE {
            let a = (borrower - MERCHANT_BASE) as usize;
            self.world.get::<AgentTable>().group[a]
        } else {
            self.world.get::<FacilityTable>().group[borrower as usize]
        };
        let bank = self.world.get::<super::BankState>();
        if group < 0
            || is_bankrupt(self.world, group)
            || bank.group_custody_nation.get(group as usize) != Some(&nation)
        {
            return false;
        }
        let claim = bank.group_custody[group as usize];
        let owed = self.world.get::<NpcLoanTable>().owed(l);
        let take = claim.min(owed.balance);
        let part = owed.part(self.world, take);
        let moved = crate::stats::transfer(
            self.world,
            Account::NationalCustody(nation),
            Account::BankReserve(nation),
            part.balance,
            TransferKind::CollateralSeizure,
        );
        assert_eq!(moved, part.balance, "custody holds the claim");
        super::banks::change_group_claim(self.world, group as usize, nation, -moved);
        repaid.add(self.world, nation, moved);
        reduce_loan::<NpcLoanTable>(self.world, &self.r.db.config, l, part);
        let loans = self.world.get_mut::<NpcLoanTable>();
        if loans.balance[l] == 0 {
            loans.remove_row_swap_back(l);
            return true;
        }
        false
    }

    /// The merchant keeps unsold goods and the bank keeps its corresponding claim.
    fn seize_merchant_cargo(&mut self, l: usize, a: usize, lender: LenderId) {
        let holder = merchant_holder(a as i32);
        let agents = self.world.get::<AgentTable>();
        let (node, home) = (agents.node[a], agents.home[a]);
        let continent = self.r.nodes.continent[home as usize];
        if agents.destination[a] >= 0 {
            return;
        }
        let sale = DealerSale::of(self.world, self.services, a as i32);
        if sale.is_abroad() {
            let recovered = self.seize_abroad(l, sale, a, lender);
            let nation = lender.nation(self.world);
            return self.record_merchant_foreclosure(l, a, nation, recovered);
        }
        let cargo = self.world.get::<CargoTable>().probed(self.world.probe());
        let cargo = cargo.collect_owned(holder);
        let mut carried: i64 = cargo.iter().map(|&(_, qty)| i64::from(qty)).sum();
        let opening = self.world.get::<NpcLoanTable>().balance[l];
        let seller_group = (agents.group[a] >= 0).then_some(agents.group[a]);
        let mut balance = opening;
        for (good, quantity) in cargo {
            let quantity = self.uncommitted(a, good, quantity);
            if balance == 0 {
                break;
            }
            let Some((cell, bid)) = self.cargo_bid(node, good, quantity) else {
                continue;
            };
            let units = i64::from(bid.units).min(1 + (balance - 1) / bid.price);
            let gross = units * bid.price;
            let payment = gross.min(balance);
            balance -= payment;
            let lots =
                self.world
                    .get_mut::<CargoTable>()
                    .take_with_basis(holder, good, units as i32);
            let sale = GoodsRecord {
                seller: Account::Merchant(a as i32),
                buyer: bid.buyer,
                good,
                qty: units,
                value: gross,
                turn: self.turn,
            };
            distribute_sale_proceeds(
                self.world,
                sale,
                &[(
                    lender.capital_account(),
                    payment,
                    TransferKind::CollateralSeizure,
                )],
                None,
            );
            let market = self.world.get::<MarketStore>();
            let destination = market.market_for_cell(cell);
            let market_count = market.market_count();
            let internal_group = seller_group.filter(|&group| bid.buyer == Account::Group(group));
            let ctx = SeizedLot {
                cell,
                buyer: bid.buyer,
                price: bid.price,
                good,
                sale,
                seller_group,
                internal_group,
                continent,
                market_count,
                destination,
            };
            for lot in lots {
                self.settle_seized_lot(lot, &ctx);
            }
            self.world.get_mut::<AgentTable>().unload(a, units, carried);
            carried -= units;
        }
        let nation = lender.nation(self.world);
        self.record_merchant_foreclosure(l, a, nation, opening - balance);
    }

    /// Abroad the row sells to the dealer and the bank takes what it receives in its own currency.
    fn seize_abroad(&mut self, l: usize, sale: DealerSale, a: usize, lender: LenderId) -> i64 {
        let holder = merchant_holder(a as i32);
        let cargo = self.world.get::<CargoTable>().collect_owned(holder);
        let mut carried: i64 = cargo.iter().map(|&(_, qty)| i64::from(qty)).sum();
        let opening = self.world.get::<NpcLoanTable>().balance[l];
        let mut balance = opening;
        for (good, quantity) in cargo {
            if balance == 0 {
                break;
            }
            let free = self.uncommitted(a, good, quantity);
            let dealers = (self.services, self.schedule);
            let Some(cell) = sale.cell(self.world, self.services, good) else {
                continue;
            };
            let bid = sale.bid(self.world, dealers, cell, free);
            let bid = bid.and_then(|bid| sale.bid_for(self.world, bid, balance));
            let Some(bid) = bid else {
                continue;
            };
            let received = sale.take_price(self.world, &bid);
            let cargo = self.world.get_mut::<CargoTable>();
            for lot in cargo.take_with_basis(holder, good, bid.units) {
                sale.deliver(self.world, (cell, good), &bid, lot);
            }
            let (payer, bank) = (Account::Merchant(a as i32), lender.capital_account());
            let kind = TransferKind::CollateralSeizure;
            balance -= transfer(self.world, payer, bank, received.min(balance), kind);
            let units = i64::from(bid.units);
            self.world.get_mut::<AgentTable>().unload(a, units, carried);
            carried -= units;
        }
        opening - balance
    }

    /// The merchant's units of a good without those it has already pledged to a request.
    fn uncommitted(&self, a: usize, good: i32, quantity: i32) -> i32 {
        let board = self.world.get::<super::RequestBoard>();
        let lot = board.lot_of(a as i32).filter(|lot| lot.source < 0);
        let lot = lot.filter(|lot| board.requests()[lot.request].good == good);
        let pledged = lot.map_or(0, |lot| lot.units);
        (i64::from(quantity) - pledged).max(0) as i32
    }

    fn settle_seized_lot(&mut self, lot: CargoLot, ctx: &SeizedLot) {
        let qty = i64::from(lot.units);
        let book = qty * ctx.price;
        let basis = if let Some(group) = ctx.internal_group {
            lot.basis
                .map(|prior| internal_sale_basis(prior, group, book))
        } else {
            Some(InventoryBasis {
                book,
                group: None,
                tax: None,
            })
        };
        let market = self.world.get_mut::<MarketStore>();
        assert!(match basis {
            Some(basis) => market.consign_owned_with_basis(ctx.cell, ctx.buyer, lot.units, basis),
            None => market.consign_owned(ctx.cell, ctx.buyer, lot.units),
        });
        market.seal_last(ctx.cell, lot.mark);
        if let Some(source) = lot.freight_source().filter(|&source| {
            source == crate::stats::freight::UNKNOWN_SOURCE || (source as usize) < ctx.market_count
        }) {
            self.world
                .merchant_freight
                .record(self.turn, source, ctx.destination, ctx.good, qty);
        }
        if let Some(group) = ctx.seller_group.filter(|_| ctx.internal_group.is_none()) {
            self.world
                .journal
                .note_external_inventory(group, ctx.continent, lot.basis);
        }
        record_goods(
            self.world,
            GoodsRecord {
                qty,
                value: book,
                ..ctx.sale
            },
        );
    }

    fn record_merchant_foreclosure(&mut self, l: usize, a: usize, nation: i32, recovered: i64) {
        let loans = self.world.get::<NpcLoanTable>();
        let first_default = loans.overdue_weeks[l] == self.r.db.config.loan_grace_weeks + 1;
        let paid = loans.owed(l).part(self.world, recovered);
        reduce_loan::<NpcLoanTable>(self.world, &self.r.db.config, l, paid);
        let loans = self.world.get_mut::<NpcLoanTable>();
        if loans.balance[l] == 0 {
            loans.remove_row_swap_back(l);
        }
        record_npc_loan(self.world, nation, 0, 0, recovered, 0);
        if !first_default {
            return;
        }
        let nation_node = self.r.banks.nation_node(self.r.nodes, nation);
        let group = self.world.get::<AgentTable>().group[a];
        crate::stats::statement_history::force_discovery(self.world, self.events, group);
        self.events.publish(NpcLoanDefaulted {
            facility: -1,
            merchant: a as i32,
            nation_node,
            turn: self.turn,
        });
    }

    /// NPCs whose cash ran out borrow the shortfall plus a few weeks of upkeep, up to the
    /// loan-to-value share of their collateral: a facility's value, or a group's cargo.
    pub(crate) fn lend_to_npcs(&mut self) {
        let config = &self.r.db.config;
        if config.npc_loan_max_reserve_share.raw() <= 0 {
            return;
        }
        let mut requests = Vec::new();
        let wages = self.world.journal.wage_shortfalls(self.turn);
        for f in 0..self.world.get::<FacilityTable>().count() {
            let facilities = self.world.get::<FacilityTable>();
            let cash = facilities.cash[f];
            let shortfall =
                super::credit::working_cash_shortfall(cash, Account::Facility(f as i32), &wages);
            if shortfall <= 0
                || facilities.owner[f] != OWNER_NPC
                || facilities.level[f] == 0
                || crate::agents::facilities::closing::is_leaving(self.world, f)
            {
                continue;
            }
            let nation = self.r.banks.nation_of(self.r.nodes, facilities.node[f]);
            if nation < 0 || crate::agents::loans::find_npc_loan(self.world, f as i32).is_some() {
                continue;
            }
            let upkeep = facility_upkeep(self.r.db, facilities, f);
            let need = shortfall.saturating_add(i64::from(config.npc_loan_buffer_weeks) * upkeep);
            let limit = config
                .loan_to_value
                .mul_int(facility_value(self.r.db, facilities, f));
            requests.push((f as i32, nation, facilities.group[f], need.min(limit)));
        }
        let refusals = Refusals::of(self.world, config);
        let agents = self.world.get::<AgentTable>();
        for a in 0..agents.count() {
            let coins = own_coins(self.world, a);
            let shortfall =
                super::credit::working_cash_shortfall(coins, Account::Merchant(a as i32), &wages);
            if shortfall <= 0
                || agents.owner[a] != OWNER_NPC
                || refusals.contain(self.world, a as i32)
                || crate::agents::intermediation::relocation::row_is_changing_currency(
                    self.world,
                    self.r.nodes,
                    a as i32,
                )
            {
                continue;
            }
            let node = merchant_settles_at(self.r.nodes, agents.node[a], agents.home[a]);
            let nation = self.r.banks.nation_of(self.r.nodes, node);
            let borrower = merchant_borrower(a as i32);
            if nation < 0 || crate::agents::loans::find_npc_loan(self.world, borrower).is_some() {
                continue;
            }
            let upkeep = config.merchant_upkeep[usize::from(agents.scale[a])];
            let need = shortfall.saturating_add(i64::from(config.npc_loan_buffer_weeks) * upkeep);
            let collateral = cargo_value(self.world, self.r, merchant_holder(a as i32), node);
            let limit = config.loan_to_value.mul_int(collateral);
            requests.push((borrower, nation, agents.group[a], need.min(limit)));
        }

        // Ties keep the original facility-then-merchant order within each bank.
        if requests.len() > 1 && !self.world.newspapers.issues.is_empty() {
            requests.sort_by_cached_key(|&(_, nation, group, _)| {
                let seat = self.r.banks.nation_node(self.r.nodes, nation);
                let score = crate::stats::news_access::market_sentiment(
                    self.world,
                    self.r.nodes.continent[seat as usize],
                    (group >= 0).then_some(group),
                    config.news_tabloid_weight_permille,
                );
                std::cmp::Reverse(score)
            });
        }
        for (borrower, nation, _, amount) in requests {
            let lent = lend(self.world, self.r, borrower, nation, amount);
            let tax = self.world.get_mut::<IncomeTaxState>();
            if borrower >= MERCHANT_BASE {
                tax.move_merchant_capital((borrower - MERCHANT_BASE) as usize, lent);
            } else {
                tax.move_facility_capital(borrower as usize, lent);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::cargo::CargoLot;
    use crate::agents::credit::BondOffers;
    use crate::agents::{BankState, GroupTable};
    use crate::economy::HouseholdCash;
    use crate::world::{NodeBanks, NodeTable};
    use crate::SimulationBuilder;
    use fes_core::testing::flat_free_data_dir;
    use fes_data::{FileDataSource, MapDef};

    fn seat_shipper_dealer_and_row(world: &mut crate::WorldState, node: i32, cell: usize) -> i32 {
        let shipper = world.get_mut::<GroupTable>().add(
            super::super::groups::KIND_PRIVATE_ENTERPRISE,
            node,
            -1,
            0,
            false,
        );
        let dealer = world.get_mut::<GroupTable>().add_wholesaler(node);
        world.get_mut::<GroupTable>().cash[dealer as usize] = 100_000;
        let payer = world.household_account_node(node);
        let households = world.get_mut::<HouseholdCash>();
        households.pending_units[cell] = 100_000;
        households.cash[payer as usize] = 100_000_000;
        world.get_mut::<MarketStore>().price[cell] = 2_000;
        let agents = world.get_mut::<AgentTable>();
        agents.node[0] = node;
        agents.home[0] = node;
        agents.destination[0] = -1;
        agents.cash[0] = 0;
        agents.load_cost[0] = 2_000;
        shipper
    }

    fn stock_shipper_and_own_lots(
        world: &mut crate::WorldState,
        holder: i32,
        good: i32,
        (shipper, continent): (i32, i32),
    ) {
        let cargo = world.get_mut::<CargoTable>();
        cargo.add_titled_lot(
            holder,
            good,
            Account::Group(shipper),
            Some(7),
            CargoLot::in_currency(
                5,
                Some(InventoryBasis {
                    book: 5_500,
                    group: None,
                    tax: None,
                }),
                Some(continent),
            ),
        );
        cargo.add_with_basis(
            holder,
            good,
            2,
            Some(InventoryBasis {
                book: 2_000,
                group: None,
                tax: None,
            }),
        );
    }

    #[test]
    fn overdue_vehicle_excludes_shipper_title_from_collateral_inventory_and_seizure() {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut db = fes_data::database::GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        let turn = ctx.turn();
        let world = &mut ctx.world;
        let market = world.get::<MarketStore>();
        let node = (0..market.market_count())
            .find(|&node| market.market_cell_count[node] > 0)
            .unwrap() as i32;
        let cell = market.market_cell_start[node as usize] as usize;
        let good = market.cell_good[cell];
        let nation = r.banks.nation_of(r.nodes, node);
        let shipper = seat_shipper_dealer_and_row(world, node, cell);
        let holder = merchant_holder(0);
        world.get_mut::<CargoTable>().clear(holder);
        let continent = r.nodes.continent[node as usize];
        stock_shipper_and_own_lots(world, holder, good, (shipper, continent));
        assert_eq!(cargo_value(world, r, holder, node), 4_000);
        let inventory = crate::stats::inventory::group_inventory(world, r.nodes);
        assert_eq!(
            inventory[&(shipper, r.nodes.continent[node as usize])].legal_cost,
            5_500
        );
        let loans = world.get_mut::<NpcLoanTable>();
        let row = loans.borrower.len();
        loans.add(merchant_borrower(0), nation, 20_000, 20_000);
        loans.overdue_weeks[row] = r.db.config.loan_grace_weeks;
        let reserve = world.get::<BankState>().reserve[nation as usize];
        world.journal.clear();
        Bank {
            world,
            events: &mut ctx.events,
            offers: &mut BondOffers::default(),
            r,
            services: &ctx.services,
            schedule: &ctx.schedule,
            turn,
            spent_loans: 0,
        }
        .service_npc(row);
        assert_eq!(
            world.get::<BankState>().reserve[nation as usize],
            reserve + 3_800
        );
        assert_eq!(world.get::<NpcLoanTable>().balance[row], 16_200);
        assert_eq!(world.get::<CargoTable>().quantity_of(holder, good), 5);
        assert_eq!(world.get::<CargoTable>().titles()[0].units, 5);
        assert_eq!(cargo_value(world, r, holder, node), 0);
        assert_eq!(
            world
                .journal
                .goods()
                .iter()
                .map(|sale| sale.qty)
                .sum::<i64>(),
            2
        );
    }
}

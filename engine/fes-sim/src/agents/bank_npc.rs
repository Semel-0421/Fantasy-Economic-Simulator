//! Loans of NPC facilities and merchant groups (C# `BankSystem.ServiceNpc`, `LendToNpcs`,
//! `NpcLending.Lend`, `NpcBorrowers`; DEC-037, DEC-038, DEC-044, DEC-046, DEC-061).
use super::asset_prices::{facility_upkeep, facility_value};
use super::balance_sheet::cargo_value;
use super::bank_system::{interest, Bank};
use super::banks::BankState;
use super::cargo::{merchant_holder, CargoTable};
use super::facilities::{FacilityTable, OWNER_NPC};
use super::finance::{FinanceState, IncomeTaxState};
use super::loans::NpcLoanTable;
use super::merchants::AgentTable;
use super::money_ledger::merchant_settles_at;
use super::production::bankruptcy::{seize_facility_in, NpcLoanDefaulted};
use crate::economy::{markets::InventoryBasis, MarketStore};
use crate::stats::bond_evidence::record_npc_loan;
use crate::stats::{
    distribute_sale_proceeds, record_goods, transfer, Account, GoodsRecord, TransferKind,
};
use crate::world::WorldState;
use fes_core::Fx;
use fes_data::SimulationConfig;

/// C# `FinancialEventKind.CreditCrunch`.
const CREDIT_CRUNCH: u8 = 2;
const MERCHANT_BASE: i32 = 1 << 28;

fn borrower_account(borrower: i32) -> Account {
    if borrower >= MERCHANT_BASE {
        Account::Merchant(borrower - MERCHANT_BASE)
    } else {
        Account::Facility(borrower)
    }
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
    /// C# `Add`.
    pub fn add(&mut self, borrower: i32, nation: i32, balance: i64, weekly: i64) {
        self.borrower.push(borrower);
        self.nation.push(nation);
        self.balance.push(balance);
        self.weekly_payment.push(weekly);
        self.due.push(0);
        self.overdue_weeks.push(0);
    }
}

/// C# `NpcLending.Lend`: up to `amount` from the nation's bank, unless a credit crunch stops new
/// loans, and no more than the config share of the reserve. Returns what was lent.
pub fn lend(
    world: &mut WorldState,
    config: &SimulationConfig,
    borrower: i32,
    nation: i32,
    amount: i64,
) -> i64 {
    let n = nation as usize;
    let finance = world.get::<FinanceState>();
    if finance.event[n] == CREDIT_CRUNCH {
        return 0;
    }
    let rate = Fx::from_raw(finance.loan_rate[n]);
    let bank = world.get::<BankState>();
    let amount = amount.min(bank.spendable(n)).min(
        config
            .npc_loan_max_reserve_share
            .mul_int(bank.reserve[n].max(0)),
    );
    if amount <= 0 {
        return 0;
    }
    let amount = transfer(
        world,
        Account::BankReserve(nation),
        borrower_account(borrower),
        amount,
        TransferKind::Loan,
    );
    let term = config.npc_loan_term_weeks;
    let balance = amount + interest(rate, amount, term);
    let weekly = (balance + i64::from(term) - 1) / i64::from(term);
    world
        .get_mut::<NpcLoanTable>()
        .add(borrower, nation, balance, weekly);
    record_npc_loan(world, nation, amount, balance - amount, 0, 0);
    amount
}

/// Retire the outstanding claim; collateral proceeds can exceed the debt.
pub(crate) fn close_npc_loan(world: &mut WorldState, row: usize, proceeds: i64) {
    let loans = world.get_mut::<NpcLoanTable>();
    let (nation, balance) = (loans.nation[row], loans.balance[row]);
    loans.remove_row_swap_back(row);
    let recovered = proceeds.min(balance);
    record_npc_loan(world, nation, 0, 0, recovered, balance - recovered);
}

impl Bank<'_> {
    /// Instalments come out of the borrower's cash; after the grace period the bank takes the
    /// facility, or a merchant group's cargo, and writes off what that does not cover.
    pub(crate) fn service_npc(&mut self, l: usize) {
        let loans = self.world.get::<NpcLoanTable>();
        let (borrower, nation) = (loans.borrower[l], loans.nation[l]);
        let merchant = borrower >= MERCHANT_BASE;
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
        let paid = transfer(
            self.world,
            borrower_account(borrower),
            Account::BankReserve(nation),
            due,
            TransferKind::Repay,
        );
        record_npc_loan(self.world, nation, 0, 0, paid, 0);
        if merchant {
            self.world
                .get_mut::<IncomeTaxState>()
                .move_merchant_capital(a, -paid);
            self.spent_loans += paid;
        } else {
            let f = borrower as usize;
            self.world
                .get_mut::<IncomeTaxState>()
                .move_facility_capital(f, -paid);
        }
        let loans = self.world.get_mut::<NpcLoanTable>();
        loans.balance[l] -= paid;
        loans.due[l] -= paid;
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
        if merchant {
            self.seize_merchant_cargo(l, a, nation);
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

    /// The merchant keeps unsold goods and the bank keeps its corresponding claim.
    fn seize_merchant_cargo(&mut self, l: usize, a: usize, nation: i32) {
        let holder = merchant_holder(a as i32);
        let agents = self.world.get::<AgentTable>();
        let (node, home) = (agents.node[a], agents.home[a]);
        let continent = self.r.nodes.continent[home as usize];
        if self.r.nodes.continent[node as usize] != continent {
            return;
        }
        if agents.destination[a] >= 0 {
            return;
        }
        let board = self.world.get::<super::RequestBoard>();
        let committed = board
            .lot_of(a as i32)
            .filter(|lot| lot.source < 0)
            .map(|lot| (board.requests()[lot.request].good, lot.units));
        let cargo = self.world.get::<CargoTable>().collect(holder);
        let mut carried: i64 = cargo.iter().map(|&(_, qty)| i64::from(qty)).sum();
        let opening = self.world.get::<NpcLoanTable>().balance[l];
        let seller_group = (agents.group[a] >= 0).then_some(agents.group[a]);
        let mut balance = opening;
        for (good, quantity) in cargo {
            let reserved = committed
                .filter(|(pledged, _)| *pledged == good)
                .map_or(0, |(_, units)| units);
            let quantity = (i64::from(quantity) - reserved).max(0) as i32;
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
                &[(Account::BankReserve(nation), payment, TransferKind::Seizure)],
                None,
            );
            self.consign_merchant_lots(lots, cell, bid.price, sale, seller_group, continent);
            let agents = self.world.get_mut::<AgentTable>();
            agents.load_cost[a] -=
                (i128::from(agents.load_cost[a]) * i128::from(units) / i128::from(carried)) as i64;
            carried -= units;
        }
        self.record_merchant_foreclosure(l, a, nation, opening, balance);
    }

    fn consign_merchant_lots(
        &mut self,
        lots: Vec<super::cargo::CargoLot>,
        cell: usize,
        price: i64,
        sale: GoodsRecord,
        seller_group: Option<i32>,
        continent: i32,
    ) {
        let market = self.world.get::<MarketStore>();
        let destination = market.market_for_cell(cell);
        let market_count = market.market_count();
        let internal_group = seller_group.filter(|&group| sale.buyer == Account::Group(group));
        for lot in lots {
            let qty = i64::from(lot.units);
            let book = qty * price;
            let basis = if let Some(group) = internal_group {
                lot.basis.map(|prior| InventoryBasis {
                    book,
                    group: Some((
                        group,
                        prior
                            .group
                            .filter(|&(id, _)| id == group)
                            .map_or(prior.book, |(_, cost)| cost),
                    )),
                })
            } else {
                Some(InventoryBasis { book, group: None })
            };
            let market = self.world.get_mut::<MarketStore>();
            assert!(match basis {
                Some(basis) => market.consign_owned_with_basis(cell, sale.buyer, lot.units, basis),
                None => market.consign_owned(cell, sale.buyer, lot.units),
            });
            if let Some(source) = lot.freight_source().filter(|&source| {
                source == crate::stats::freight::UNKNOWN_SOURCE || (source as usize) < market_count
            }) {
                self.world
                    .merchant_freight
                    .record(self.turn, source, destination, sale.good, qty);
            }
            if let Some(group) = seller_group.filter(|_| internal_group.is_none()) {
                self.world
                    .journal
                    .note_external_inventory(group, continent, lot.basis);
            }
            record_goods(
                self.world,
                GoodsRecord {
                    qty,
                    value: book,
                    ..sale
                },
            );
        }
    }

    fn record_merchant_foreclosure(
        &mut self,
        l: usize,
        a: usize,
        nation: i32,
        opening: i64,
        balance: i64,
    ) {
        let recovered = opening - balance;
        let loans = self.world.get_mut::<NpcLoanTable>();
        let first_default = loans.overdue_weeks[l] == self.r.db.config.loan_grace_weeks + 1;
        loans.balance[l] = balance;
        loans.due[l] = (loans.due[l] - recovered).max(0);
        if balance == 0 {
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
            if shortfall <= 0 || facilities.owner[f] != OWNER_NPC {
                continue;
            }
            let nation = self.r.banks.nation_of(self.r.nodes, facilities.node[f]);
            if nation < 0 || self.world.get::<NpcLoanTable>().find(f as i32).is_some() {
                continue;
            }
            let upkeep = facility_upkeep(self.r.db, facilities, f);
            let need = shortfall.saturating_add(i64::from(config.npc_loan_buffer_weeks) * upkeep);
            let limit = config
                .loan_to_value
                .mul_int(facility_value(self.r.db, facilities, f));
            requests.push((f as i32, nation, facilities.group[f], need.min(limit)));
        }
        let agents = self.world.get::<AgentTable>();
        for a in 0..agents.count() {
            let cash = agents.cash[a];
            let shortfall =
                super::credit::working_cash_shortfall(cash, Account::Merchant(a as i32), &wages);
            if shortfall <= 0 || agents.owner[a] != OWNER_NPC {
                continue;
            }
            let node = merchant_settles_at(self.r.nodes, agents.node[a], agents.home[a]);
            let nation = self.r.banks.nation_of(self.r.nodes, node);
            let borrower = merchant_borrower(a as i32);
            if nation < 0 || self.world.get::<NpcLoanTable>().find(borrower).is_some() {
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
            let lent = lend(self.world, config, borrower, nation, amount);
            let tax = self.world.get_mut::<IncomeTaxState>();
            if borrower >= MERCHANT_BASE {
                tax.move_merchant_capital((borrower - MERCHANT_BASE) as usize, lent);
            } else {
                tax.move_facility_capital(borrower as usize, lent);
            }
        }
    }
}

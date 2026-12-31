//! `agents.income_tax` (C# `IncomeTaxSystem`, `Agents/IncomeTax.cs`): once a year households pay
//! on what they measurably received and facilities and merchant groups on their profit; the
//! money is split between the nobles and the state (DEC-076, DEC-107).
use super::asset_prices::Refs;
use super::companies::money::pay_company_tax;
use super::credit::BondOffers;
use super::eras::{left_behind::mark_due, MethodShares};
use super::facilities::closing::{
    can_close, close_after_harvest, close_facility, close_harvested, is_closing, wait_for_years_end,
};
use super::facilities::{FacilityTable, OWNER_BANK, OWNER_NPC};
use super::finance::IncomeTaxState;
use super::groups::KIND_CLOSED_COMPANY;
use super::intermediation::hiring::{pay_from_unit, Conversion};
use super::intermediation::tax::{defer_tax_fx_fee, quarterly_taxpayer, TaxAmount};
use super::intermediation::{Debt, DebtKind};
use super::investment::has_crop;
use super::merchants::coins_at_bank::{all_own_coins, draw, own_coins};
use super::merchants::AgentTable;
use super::money_ledger::{merchant_settles_at, state_account};
use super::nobles::{collect_allotted_tax, collect_tax};
use super::orders::MerchantTripStats;
use super::production::upkeep::pay_out;
use super::production::{lines::Lines, lines_cache::shared_lines};
use super::requests::RequestBoard;
use super::research::Research;
use super::share_capital::Desk;
use super::{ContractTable, GroupTable};
use crate::clock::SimClock;
use crate::context::{Services, SimContext};
use crate::economy::HouseholdCash;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{Account, TransferKind};
use crate::world::{node_currency, NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use std::sync::Arc;

/// C# `FinanceOrder.IncomeTax`.
pub const ORDER: i32 = sim_order::LATE + 15;

/// The year's income tax was collected (C# `IncomeTaxCollected`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IncomeTaxCollected {
    /// The year taxed.
    pub year: i32,
    pub households: i64,
    pub companies: i64,
}

/// A facility closed after years of losses (C# `FacilityClosed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FacilityClosed {
    pub facility: i32,
    pub turn: i32,
}

impl IncomeTaxState {
    /// C# `EnsureRows`: companies founded since the last call start their books with their cash,
    /// merchants with all their own coins.
    pub fn ensure_rows(&mut self, facilities: &FacilityTable, merchant_coins: &[i64]) {
        for f in self.facility_start.len()..facilities.count() {
            self.facility_start.push(facilities.cash[f]);
            self.facility_dividends.push(0);
        }
        let known = self.merchant_start.len().min(merchant_coins.len());
        self.merchant_start
            .extend_from_slice(&merchant_coins[known..]);
    }

    /// C# `FacilityProfit`: the change in its money (cash and request escrow, which is its own)
    /// plus the dividends it paid; `cash` is its cash plus escrow.
    pub fn facility_profit(&self, f: usize, cash: i64) -> i64 {
        if f < self.facility_start.len() {
            cash - self.facility_start[f] + self.facility_dividends[f]
        } else {
            0
        }
    }

    /// C# `OpenBooks`.
    fn open_books(
        &mut self,
        facilities: &FacilityTable,
        merchant_coins: &[i64],
        board: &RequestBoard,
    ) {
        self.open_books_except(facilities, merchant_coins, board, &[], &[]);
    }

    fn open_books_except(
        &mut self,
        facilities: &FacilityTable,
        merchant_coins: &[i64],
        board: &RequestBoard,
        reopened_facilities: &[usize],
        reopened_merchants: &[usize],
    ) {
        for f in 0..facilities.count() {
            if reopened_facilities.binary_search(&f).is_err() {
                self.open_facility_book(facilities, board, f as i32);
            }
        }
        for (a, &coins) in merchant_coins.iter().enumerate() {
            if reopened_merchants.binary_search(&a).is_err() {
                self.merchant_start[a] = coins;
            }
        }
        self.opened = true;
    }

    fn open_facility_book(&mut self, facilities: &FacilityTable, board: &RequestBoard, row: i32) {
        self.facility_start[row as usize] = facilities.cash[row as usize] + board.escrow_of(row);
        self.facility_dividends[row as usize] = 0;
    }
}

/// Runs `f` on the books beside the facilities and the own coins of every merchant.
fn with_books<R>(
    world: &mut WorldState,
    f: impl FnOnce(&mut IncomeTaxState, &FacilityTable, &[i64], &RequestBoard) -> R,
) -> R {
    let coins = all_own_coins(world);
    let mut books = std::mem::replace(world.get_mut::<IncomeTaxState>(), IncomeTaxState::new(0));
    let result = f(
        &mut books,
        world.get::<FacilityTable>(),
        &coins,
        world.get::<RequestBoard>(),
    );
    *world.get_mut::<IncomeTaxState>() = books;
    result
}

/// `agents.income_tax`.
pub struct IncomeTaxSystem;

impl System for IncomeTaxSystem {
    fn id(&self) -> &'static str {
        "agents.income_tax"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let opened = with_books(&mut ctx.world, |books, facilities, coins, board| {
            books.ensure_rows(facilities, coins);
            let opened = books.opened;
            if !opened {
                books.open_books(facilities, coins, board);
            }
            opened
        });
        if !opened {
            return Ok(());
        }
        if !ctx.clock().is_new_year() || ctx.turn() == 0 {
            close_harvested(ctx);
            return Ok(());
        }
        let year = ctx.clock().year() - 1;
        let review = (ctx.services.database.last_era() > 1)
            .then(|| (MethodShares::of_week(ctx), shared_lines(ctx)));
        let turn = ctx.turn();
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let mut t = Taxer {
            world: &mut ctx.world,
            events: &mut ctx.events,
            db: Arc::clone(&ctx.services.database),
            services: &ctx.services,
            nodes: ctx.services.get::<NodeTable>(),
            turn,
        };
        let (households, companies, spent) = t.collect(&mut offers, review);
        *ctx.services.get_mut::<BondOffers>() = offers;
        // DEC-152: the year's tax on the player's share income, nation by nation.
        let nations = ctx.world.get::<super::BankState>().reserve.len() as i32;
        let config = Arc::clone(&ctx.services.database);
        for nation in 0..nations {
            super::share_income::collect_share_income(&mut ctx.world, &config.config, nation);
        }
        ctx.services.get_mut::<MerchantTripStats>().spent_tax += spent;
        ctx.events.publish(IncomeTaxCollected {
            year,
            households,
            companies,
        });
        Ok(())
    }
}

/// Close one former NPC annual tax window at a regime boundary, before that week's activity.
/// The after-payment opening reference makes another close with no activity add zero tax.
pub fn close_annual_tax_window(ctx: &mut SimContext, actor: Account) -> i64 {
    let nodes = ctx.services.get::<NodeTable>();
    let agents = ctx.world.get::<AgentTable>();
    let settles_at = match actor {
        Account::Merchant(row) if agents.owner.get(row as usize) == Some(&OWNER_NPC) => {
            let row = row as usize;
            Some(merchant_settles_at(
                nodes,
                agents.node[row],
                agents.home[row],
            ))
        }
        _ => None,
    };
    let snapshot = with_books(&mut ctx.world, |books, facilities, coins, board| {
        books.ensure_rows(facilities, coins);
        if !books.opened {
            books.open_books(facilities, coins, board);
        }
        match actor {
            Account::Merchant(row) => {
                let row = row as usize;
                settles_at.map(|node| (node, coins[row] - books.merchant_start[row]))
            }
            Account::Facility(id) if facilities.owner.get(id as usize) == Some(&OWNER_NPC) => {
                let row = id as usize;
                let money = facilities.cash[row] + board.escrow_of(id);
                Some((facilities.node[row], books.facility_profit(row, money)))
            }
            _ => None,
        }
    });
    let Some((node, profit)) = snapshot else {
        return 0;
    };
    let mut taxer = Taxer {
        turn: ctx.turn(),
        world: &mut ctx.world,
        events: &mut ctx.events,
        db: Arc::clone(&ctx.services.database),
        services: &ctx.services,
        nodes,
    };
    let paid = taxer.pay(actor, node, profit, true);
    with_books(taxer.world, |books, facilities, coins, board| match actor {
        Account::Merchant(row) => books.merchant_start[row as usize] = coins[row as usize],
        Account::Facility(row) => books.open_facility_book(facilities, board, row),
        _ => unreachable!("annual facility or merchant window"),
    });
    if matches!(actor, Account::Merchant(_)) {
        ctx.services.get_mut::<MerchantTripStats>().spent_tax += paid;
    }
    paid
}

/// P1 opens facility annual books after the group's final company-tax settlement.
pub(crate) fn reopen_facility_annual_windows(world: &mut WorldState, rows: &[i32]) {
    with_books(world, |books, facilities, coins, board| {
        books.ensure_rows(facilities, coins);
        for &row in rows {
            books.open_facility_book(facilities, board, row);
        }
    });
}

/// Start the row's annual window on its actual post-settlement coins.
pub(crate) fn reopen_merchant_annual_window(world: &mut WorldState, row: i32) {
    with_books(world, |books, facilities, coins, _| {
        books.ensure_rows(facilities, coins);
        books.restart_merchant(row as usize, coins[row as usize]);
    });
}

/// Assess a V40 award in the annual row's currency and keep any unpaid principal with
/// the original treasury. Open the next annual window on the after-payment cash.
pub(crate) fn assess_severance_tax(ctx: &mut SimContext, row: i32, award: TaxAmount) {
    let debtor = Account::Merchant(row);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let agents = ctx.world.get::<AgentTable>();
    let index = row as usize;
    let home = agents.home[index];
    let node = merchant_settles_at(nodes, agents.node[index], home);
    let due = annual_severance_due(award, ctx.services.database.config.tax_company);
    let mut debt = Debt {
        debtor,
        creditor: state_account(nodes, banks, node),
        currency: node_currency(nodes, home),
        kind: DebtKind::SeveranceTax,
        accrual_turn: ctx.turn(),
        row: Some(row),
        outstanding: due,
    };
    let paid = pay_from_unit(&mut ctx.world, nodes, None, &debt, TransferKind::Tax);
    debt.outstanding -= paid;
    if debt.outstanding > 0 {
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(debt);
    }
    with_books(&mut ctx.world, |books, facilities, coins, board| {
        books.ensure_rows(facilities, coins);
        if !books.opened {
            books.open_books(facilities, coins, board);
        }
        books.merchant_start[index] = coins[index];
    });
}

fn annual_severance_due(award: TaxAmount, rate: Fx) -> i64 {
    // With fractional book values round once, using annual tax's half-away arithmetic.
    let scale = i128::from(Fx::ONE_RAW).pow(2);
    let rate = i128::from(rate.raw());
    let raw = award.raw().max(0);
    let due = raw / scale * rate + (raw % scale * rate + scale / 2) / scale;
    i64::try_from(due).expect("annual severance assessment fits whole treasury coins")
}

/// A later payment is principal only. Neutralize its actual row-currency debit in
/// the annual cash window so the income used to fund it remains taxable.
pub(crate) fn pay_severance_tax_arrears(
    world: &mut WorldState,
    nodes: &NodeTable,
    conversion: &mut Conversion,
    debt: &Debt,
) -> i64 {
    let Account::Merchant(row) = debt.debtor else {
        return 0;
    };
    let first = world.journal.records().len();
    let paid = pay_from_unit(world, nodes, Some(conversion), debt, TransferKind::Tax);
    defer_tax_fx_fee(world, first);
    if paid > 0 {
        let debit: i64 = world.journal.records()[first..]
            .iter()
            .filter(|record| record.payer == debt.debtor && record.kind == TransferKind::Tax)
            .map(|record| record.amount)
            .sum();
        world
            .get_mut::<IncomeTaxState>()
            .move_merchant_capital(row as usize, -debit);
    }
    paid
}

struct Taxer<'a> {
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    db: Arc<GameDatabase>,
    services: &'a Services,
    nodes: &'a NodeTable,
    turn: i32,
}

impl Taxer<'_> {
    fn collect_households(&mut self) -> i64 {
        let config = &self.db.config;
        let mut households = 0i64;
        for node in 0..self.nodes.count() {
            let cash = self.world.get::<HouseholdCash>();
            let income = cash.year_income(node).max(0);
            let paid = config
                .tax_household
                .mul_int(income)
                .min(cash.cash[node].max(0));
            if paid <= 0 {
                continue;
            }
            let payer = Account::Households(node as i32);
            let paid = collect_tax(self.world, self.services, node as i32, payer, paid);
            let continent = self.nodes.continent[node] as usize;
            self.world.get_mut::<IncomeTaxState>().last_households[continent] += paid;
            households += paid;
        }
        households
    }

    /// Returns what households and companies paid, and what merchants paid.
    fn collect(
        &mut self,
        offers: &mut BondOffers,
        review: Option<(Arc<MethodShares>, Arc<Lines>)>,
    ) -> (i64, i64, i64) {
        let books = self.world.get_mut::<IncomeTaxState>();
        books.last_households.fill(0);
        books.last_companies.fill(0);
        let households = self.collect_households();
        let (mut companies, reopened_facilities) = self.collect_facilities(offers, review);
        let mut spent = 0i64;
        let mut reopened_merchants = Vec::new();
        for a in 0..self.world.get::<AgentTable>().count() {
            let actor = Account::Merchant(a as i32);
            let opened_at_boundary = self.world.try_get::<ContractTable>().is_some_and(|table| {
                table
                    .intermediation
                    .annual_merchant_openings
                    .get(&(a as i32))
                    == Some(&self.turn)
            });
            if opened_at_boundary {
                reopened_merchants.push(a);
                continue;
            }
            if quarterly_taxpayer(self.world, actor, self.turn - 1).is_some()
                || quarterly_taxpayer(self.world, actor, self.turn).is_some()
            {
                continue;
            }
            let agents = self.world.get::<AgentTable>();
            let node = merchant_settles_at(self.nodes, agents.node[a], agents.home[a]);
            let npc = agents.owner[a] == OWNER_NPC;
            let start = self.world.get::<IncomeTaxState>().merchant_start[a];
            let profit = own_coins(self.world, a) - start;
            let paid = self.pay(actor, node, profit, npc);
            spent += paid;
            companies += paid;
        }
        companies += self.collect_on_rights();
        with_books(self.world, |books, facilities, coins, board| {
            books.open_books_except(
                facilities,
                coins,
                board,
                &reopened_facilities,
                &reopened_merchants,
            )
        });
        (households, companies, spent)
    }

    fn collect_facilities(
        &mut self,
        offers: &mut BondOffers,
        review: Option<(Arc<MethodShares>, Arc<Lines>)>,
    ) -> (i64, Vec<usize>) {
        let mut losses = Vec::new();
        let mut companies = 0i64;
        let mut reopened_facilities = Vec::new();
        for f in 0..self.world.get::<FacilityTable>().count() {
            let facilities = self.world.get::<FacilityTable>();
            if facilities.owner[f] == OWNER_BANK {
                continue;
            }
            let node = facilities.node[f];
            let npc = facilities.owner[f] == OWNER_NPC;
            let money = facilities.cash[f] + self.world.get::<RequestBoard>().escrow_of(f as i32);
            let profit = self.world.get::<IncomeTaxState>().facility_profit(f, money);
            let actor = Account::Facility(f as i32);
            let previous_company = quarterly_taxpayer(self.world, actor, self.turn - 1).is_some();
            let current_company = quarterly_taxpayer(self.world, actor, self.turn).is_some();
            // Entry settled before activity. An exit reopens its annual book below.
            if previous_company && !current_company {
                reopened_facilities.push(f);
            }
            if previous_company != current_company {
                continue;
            }
            if !current_company {
                companies += self.pay(actor, node, profit, npc);
            }
            self.close_after_losses(offers, f, profit);
            let facilities = self.world.get::<FacilityTable>();
            if review.is_some()
                && facilities.level[f] > 0
                && facilities.loss_years[f] >= self.db.config.eras.left_loss_years
            {
                losses.push((f, profit));
            }
        }
        let Some((shares, lines)) = review.filter(|_| !losses.is_empty()) else {
            return (companies, reopened_facilities);
        };
        let rows = mark_due(
            (self.world, self.events),
            Refs::from(self.services),
            &shares,
            &lines,
            &mut losses,
            self.turn,
        );
        for f in rows {
            if can_close(self.world, self.nodes, f) {
                self.close(offers, f);
            }
        }
        (companies, reopened_facilities)
    }

    /// Groups pay on what their rights brought in the calendar year just ended, less what they paid
    /// for research, and pass on their share of the rest (era change S5). The last year of a closed
    /// company was assessed at its end.
    fn collect_on_rights(&mut self) -> i64 {
        let year = self.world.get::<SimClock>().year() - 1;
        let research = self.world.try_get::<Research>();
        let gains = research.map(|research| research.rights.books.gains(year));
        let mut taxed = 0;
        for (group, gain) in gains.into_iter().flatten() {
            let (groups, g) = (self.world.get::<GroupTable>(), group as usize);
            if groups.kind[g] == KIND_CLOSED_COMPANY {
                continue;
            }
            let (node, npc) = (groups.node[g], groups.is_player[g] == 0);
            let paid = self.pay(Account::Group(group), node, gain, npc);
            taxed += paid;
            // The player takes out of the company what they want.
            if npc {
                let tables = (self.nodes, self.services.get(), &*self.db);
                pay_out(self.world, tables, g, gain - paid);
            }
        }
        taxed
    }

    /// C# `Pay`: as far as the payer's coins go; a merchant's bank pays for it from its claim. A
    /// bankrupt company and its workshops pay no tax before its end.
    fn pay(&mut self, payer: Account, node: i32, profit: i64, npc: bool) -> i64 {
        let config = &self.db.config;
        let due = config.tax_company.mul_int(profit.max(0));
        if due <= 0 {
            return 0;
        }
        let continent = self.nodes.continent[node as usize] as usize;
        if let Some(paid) = pay_company_tax(self.world, self.services, payer, node, due) {
            self.world.get_mut::<IncomeTaxState>().last_companies[continent] += paid;
            return paid;
        }
        if let Account::Merchant(row) = payer {
            draw(self.world, row, due);
        }
        let paid = due.min(payer.spendable(self.world).unwrap_or(0).max(0));
        if paid <= 0 {
            return 0;
        }
        let paid = match config.tax_state_allotment_permille.filter(|_| npc) {
            Some(permille) => {
                collect_allotted_tax(self.world, self.services, node, payer, paid, permille)
            }
            None => collect_tax(self.world, self.services, node, payer, paid),
        };
        self.world.get_mut::<IncomeTaxState>().last_companies[continent] += paid;
        paid
    }

    /// C# `CloseAfterLosses`: an NPC facility that lost money for too many years closes as soon as
    /// the year finds it free to, and the row stays at level 0 (DEC-051). One with a crop closes
    /// after its harvest, whatever it earns until then (DEC-120).
    fn close_after_losses(&mut self, offers: &mut BondOffers, f: usize, profit: i64) {
        let facilities = self.world.get_mut::<FacilityTable>();
        if facilities.level[f] == 0 {
            return;
        }
        facilities.loss_years[f] = if profit < 0 && facilities.owner[f] == OWNER_NPC {
            facilities.loss_years[f] + 1
        } else {
            0
        };
        let def = facilities.def_index[f] as usize;
        let lost = facilities.loss_years[f] >= self.db.config.facility_close_loss_years
            && !self.db.facilities[def].state_owned;
        let closing = is_closing(self.world, f);
        if !lost && !closing {
            return;
        }
        if has_crop(self.world, f) {
            if !closing {
                close_after_harvest(self.world, self.events, self.turn, f);
            }
            return;
        }
        if !can_close(self.world, self.nodes, f) {
            if closing {
                wait_for_years_end(self.world, f);
            }
            return;
        }
        self.close(offers, f);
    }

    fn close(&mut self, offers: &mut BondOffers, f: usize) {
        let mut desk = Desk {
            world: self.world,
            events: self.events,
            r: Refs {
                db: &self.db,
                nodes: self.nodes,
                banks: self.services.get::<NodeBanks>(),
            },
            offers,
            turn: self.turn,
        };
        close_facility(&mut desk, f);
    }
}

#[cfg(test)]
#[path = "income_tax/facility_regime_tests.rs"]
mod facility_regime_tests;

#[cfg(test)]
#[path = "income_tax/allotment_tests.rs"]
mod allotment_tests;

#[cfg(test)]
mod regime_tests {
    use super::*;
    use crate::agents::groups::KIND_TRADING_COMPANY;
    use crate::agents::intermediation::{GroupMetadata, TaxRegime};
    use crate::agents::{ContractTable, GroupTable};
    use crate::stats::transfer;
    use crate::SimClock;

    #[test]
    fn q3_boundary_closes_only_the_old_annual_window_once() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let row = (0..ctx.world.get::<AgentTable>().count())
            .find(|&row| ctx.world.get::<AgentTable>().owner[row] == OWNER_NPC)
            .unwrap();
        let home = ctx.world.get::<AgentTable>().home[row];
        let group = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_TRADING_COMPANY, home, -1, 0, false);
        ctx.world.get_mut::<AgentTable>().group[row] = group;
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .groups
            .insert(
                group,
                GroupMetadata {
                    headquarters: home,
                    tax_regime: TaxRegime::Quarterly,
                    regime_effective_quarter: 2,
                },
            );
        let actor = Account::Merchant(row as i32);
        let opening = ctx.world.get::<AgentTable>().cash[row];
        transfer(
            &mut ctx.world,
            actor,
            Account::Genesis,
            opening,
            TransferKind::WriteOff,
        );
        transfer(
            &mut ctx.world,
            Account::Genesis,
            actor,
            40,
            TransferKind::Seeding,
        );
        with_books(&mut ctx.world, |books, facilities, agents, board| {
            books.ensure_rows(facilities, agents);
            books.open_books(facilities, agents, board);
            books.merchant_start[row] = 0;
        });
        ctx.world.get_mut::<SimClock>().turn = 26;
        assert_eq!(quarterly_taxpayer(&ctx.world, actor, 25), None);
        assert_eq!(
            quarterly_taxpayer(&ctx.world, actor, 26),
            Some(Account::Group(group))
        );
        let due = ctx.services.database.config.tax_company.mul_int(40);
        let first = close_annual_tax_window(ctx, actor);
        assert_eq!(first, due);
        assert_eq!(
            ctx.world.get::<IncomeTaxState>().merchant_start[row],
            40 - first
        );
        let records = ctx.world.journal.records().len();
        assert_eq!(close_annual_tax_window(ctx, actor), 0);
        assert_eq!(ctx.world.journal.records().len(), records);
        transfer(
            &mut ctx.world,
            Account::Genesis,
            actor,
            100,
            TransferKind::Seeding,
        );
        ctx.world.get_mut::<SimClock>().turn = 52;
        IncomeTaxSystem.execute(ctx).unwrap();
        assert!(!ctx.world.journal.records()[records..]
            .iter()
            .any(|record| { record.kind == TransferKind::Tax && record.payer == actor }));
    }
}

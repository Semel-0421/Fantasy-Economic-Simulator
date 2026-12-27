//! `agents.banks` (C# `BankSystem`, `Agents/BankSystem.cs`): balances the international banks
//! (DEC-096; a refill is pro rata to what each wallet can spend, Plan 4b C5), services the
//! player's loans and NPC loans, calls for margin (DEC-130), lends to NPCs short of cash and closes
//! auctions. Seizure lives in `bank_seizure`, NPC lending in `bank_npc`.
use super::asset_prices::{asking_price, Refs};
use super::balance_sheet::{collateral_value, convert, debt, margin_shortfall, nation_continent};
use super::banks::{AuctionTable, BankState, LoanTable, MarginState};
use super::credit::BondOffers;
use super::facilities::{FacilityTable, MODE_AUTOMATED, OWNER_NPC, OWNER_PLAYER};
use super::groups::GroupTable;
use super::orders::MerchantTripStats;
use super::player::PlayerState;
use super::private_banks::deposits::{
    pay_from, player_accounts, player_deposit_in, spendable_in, take_claim,
};
use super::private_banks::lender::{reduce_loan, take_repayment, LenderId, Owed};
use super::production::bankruptcy::{restart_facility, return_shelf};
use super::requests::settle::{leave_board, pay_detached};
use super::requests::RequestBoard;
use super::share_capital::Desk;
use super::IncomeTaxState;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::CurrencyState;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::stats::{release_order_cash, reserve_order_cash, transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use std::sync::Arc;

mod auction_buyers;
mod pending_titles;
use auction_buyers::AuctionBuyers;
use pending_titles::PendingTitles;

/// C# `FinanceOrder.Banks`.
pub const ORDER: i32 = sim_order::LATE;
/// C# `ControlMode.Manual`.
const MODE_MANUAL: u8 = 0;

/// The player's loan with a bank was paid off (C# `LoanRepaid`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoanRepaid {
    pub nation_node: i32,
    pub turn: i32,
}

/// DEC-130: the debt rose above the call share of the collateral (C# `MarginCalled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MarginCalled {
    pub nation_node: i32,
    /// What is over the loan-to-value, in the lending bank's coin.
    pub shortfall: i64,
    pub sale_turn: i32,
}

/// C# `CollateralKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum CollateralKind {
    Deposit = 0,
    WarehouseCargo = 1,
    CartCargo = 2,
    Facility = 3,
    Ship = 4,
    Shares = 5,
    Land = 6,
}

/// Collateral the bank took for an overdue loan (C# `CollateralSeized`); `value` is in the lending
/// bank's coin, `facility` is -1 when none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CollateralSeized {
    pub nation_node: i32,
    pub kind: CollateralKind,
    pub facility: i32,
    pub value: i64,
    pub turn: i32,
}

/// C# `AuctionClosed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AuctionClosed {
    pub facility: i32,
    pub won_by_player: bool,
    pub price: i64,
    pub turn: i32,
}

/// `agents.banks`.
#[derive(Default)]
pub struct BankSystem;

impl System for BankSystem {
    fn id(&self) -> &'static str {
        "agents.banks"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        let db = Arc::clone(&ctx.services.database);
        let turn = ctx.turn();
        let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        let spent = {
            let r = Refs {
                db: &db,
                nodes: ctx.services.get::<NodeTable>(),
                banks: ctx.services.get::<NodeBanks>(),
            };
            let mut bank = Bank {
                world: &mut ctx.world,
                events: &mut ctx.events,
                offers: &mut offers,
                r,
                services: &ctx.services,
                schedule: &ctx.schedule,
                turn,
                spent_loans: 0,
            };
            bank.run();
            bank.spent_loans
        };
        *ctx.services.get_mut::<BondOffers>() = offers;
        ctx.services.get_mut::<MerchantTripStats>().spent_loans += spent;
        Ok(())
    }
}

/// One run of the bank system over the world.
pub struct Bank<'a> {
    pub world: &'a mut WorldState,
    pub events: &'a mut EventBus,
    pub offers: &'a mut BondOffers,
    pub r: Refs<'a>,
    pub services: &'a crate::context::Services,
    pub schedule: &'a crate::schedule::TierSchedule,
    pub turn: i32,
    /// C# `MerchantTripStats.SpentLoans`, added when the run ends.
    pub spent_loans: i64,
}

impl Bank<'_> {
    fn run(&mut self) {
        if self.r.db.config.international_balance {
            self.stage("bank/balance_international", Self::balance_international);
        }
        self.stage("bank/service_loans", |bank| {
            for l in (0..bank.loans().count()).rev() {
                bank.service(l);
            }
        });
        self.stage("bank/check_margin", Self::check_margin);
        self.stage("bank/service_npc_loans", |bank| {
            let mut repaid = crate::stats::bond_evidence::NpcRepaid::default();
            for l in (0..bank.world.get::<super::NpcLoanTable>().count()).rev() {
                bank.service_npc_into(l, &mut repaid);
            }
            let nations = repaid.post(bank.world);
            bank.world
                .probe()
                .count(crate::probe::Counter::NpcLoanEvidenceBatched, nations);
        });
        self.stage("bank/lend_to_npcs", Self::lend_to_npcs);
        self.stage("bank/auctions", Self::close_due_auctions);
    }

    fn close_due_auctions(&mut self) {
        let world = &*self.world;
        world.probe().count_with(Counter::AuctionRows, || {
            world.get::<AuctionTable>().count() as u64
        });
        // Both are read again after a sale; a refusal changes nothing.
        let mut read = None;
        for a in (0..self.world.get::<AuctionTable>().count()).rev() {
            if self.turn < self.world.get::<AuctionTable>().closes_turn[a] {
                continue;
            }
            self.world.probe().count(Counter::AuctionDue, 1);
            let (titles, buyers) = read.get_or_insert_with(|| {
                let buyers = AuctionBuyers::build(self.world, self.r);
                (self.build_titles(), buyers)
            });
            if self.close(a, titles, buyers) {
                read = None;
            }
        }
    }

    fn build_titles(&self) -> PendingTitles {
        let mark = self.world.probe().timer();
        let built = PendingTitles::build(self.world);
        self.world.probe().stop("bank/auctions/titles", mark);
        built
    }

    fn stage(&mut self, label: &'static str, f: impl FnOnce(&mut Self)) {
        let mark = self.world.probe().timer();
        f(self);
        self.world.probe().stop(label, mark);
    }

    fn distribute(&mut self, continent: i32, payer: Account, amount: i64, kind: TransferKind) {
        let members: Vec<i32> = (0..self.r.banks.nation_count(self.r.nodes))
            .filter(|&nation| nation_continent(self.r, nation) == continent)
            .collect();
        let share = amount / (members.len() as i64).max(1);
        for &nation in &members {
            transfer(self.world, payer, Account::BankReserve(nation), share, kind);
        }
        transfer(
            self.world,
            payer,
            Account::InternationalReserve(continent),
            amount - share * members.len() as i64,
            kind,
        );
    }

    /// A continent's nations refill its international bank to its share of the coin supply and
    /// take back what it holds above twice that (DEC-096).
    fn balance_international(&mut self) {
        let share = self.r.db.config.international_bank_reserve_share;
        let continents = self.world.get::<CurrencyState>().continent_count();
        for c in 0..continents {
            let target = share.mul_int(self.world.get::<CurrencyState>().coin_supply[c]);
            let held = self.world.get::<BankState>().international_reserve[c];
            let international = Account::InternationalReserve(c as i32);
            if held > 2 * target {
                self.distribute(
                    c as i32,
                    international,
                    held - 2 * target,
                    TransferKind::Transfer,
                );
                continue;
            }
            self.refill_international(c as i32, target - held);
        }
    }

    fn refill_international(&mut self, continent: i32, need: i64) {
        let international = Account::InternationalReserve(continent);
        let members: Vec<i32> = (0..self.r.banks.nation_count(self.r.nodes))
            .filter(|&nation| nation_continent(self.r, nation) == continent)
            .collect();
        let bank = self.world.get::<BankState>();
        let spendable: Vec<i64> = members
            .iter()
            .map(|&n| bank.spendable(n as usize))
            .collect();
        for (nation, take) in members.into_iter().zip(refill_shares(need, &spendable)) {
            transfer(
                self.world,
                Account::BankReserve(nation),
                international,
                take,
                TransferKind::Transfer,
            );
        }
    }

    pub(crate) fn loans(&self) -> &LoanTable {
        self.world.get::<LoanTable>()
    }

    pub(crate) fn owed(&self, l: usize) -> i64 {
        self.loans().balance[l]
    }

    pub(crate) fn lender(&self, l: usize) -> LenderId {
        LenderId(self.loans().lender[l])
    }

    pub(crate) fn lender_nation(&self, l: usize) -> i32 {
        self.lender(l).nation(self.world)
    }

    pub(crate) fn lender_node(&self, l: usize) -> i32 {
        self.r
            .banks
            .nation_node(self.r.nodes, self.lender_nation(l))
    }

    pub(crate) fn convert(&self, amount: i64, from: i32, to: i32) -> i64 {
        convert(self.world, amount, from, to)
    }

    /// Instalments come out of the deposit with the lending bank first, then the coins carried.
    fn service(&mut self, l: usize) {
        let nation = self.lender_nation(l);
        let continent = nation_continent(self.r, nation);
        let loans = self.world.get_mut::<LoanTable>();
        let late = loans.grow_overdue(l);
        loans.due[l] = loans.balance[l].min(loans.due[l] + loans.weekly_payment[l]);
        if late > 0 {
            crate::stats::bond_evidence::record_player_loan(self.world, nation, 0, late, 0, 0);
        }
        let custody = self.lender(l).custody_account();
        let deposit = player_deposit_in(self.world, custody);
        let paid = self.take_instalment(l, custody, deposit);
        take_claim(self.world, custody, paid);
        self.take_instalment(l, Account::Player(continent), i64::MAX);

        if self.owed(l) == 0 {
            super::banks::retire_player_loan(self.world, l);
            self.publish_repaid(nation);
            return;
        }
        let loans = self.world.get_mut::<LoanTable>();
        loans.overdue_weeks[l] = if loans.due[l] > 0 {
            loans.overdue_weeks[l] + 1
        } else {
            0
        };
        if loans.overdue_weeks[l] > self.r.db.config.loan_grace_weeks {
            self.seize(l);
        }
    }

    /// Takes what is due on loan `l` out of `payer`, at most `limit`; returns what was paid.
    fn take_instalment(&mut self, l: usize, payer: Account, limit: i64) -> i64 {
        let (due, owed) = (self.loans().due[l], self.loans().owed(l));
        let paid = take_repayment(self.world, owed, payer, due.min(limit));
        self.reduce_loan(l, paid);
        paid.balance
    }

    pub(super) fn reduce_loan_balance(&mut self, l: usize, amount: i64) {
        self.reduce_loan(l, self.loans().owed(l).part(self.world, amount));
    }

    fn reduce_loan(&mut self, l: usize, paid: Owed) {
        reduce_loan::<LoanTable>(self.world, &self.r.db.config, l, paid);
        let (nation, amount) = (self.lender_nation(l), paid.balance);
        crate::stats::bond_evidence::record_player_loan(self.world, nation, 0, 0, amount, 0);
    }

    fn publish_repaid(&mut self, nation: i32) {
        let nation_node = self.r.banks.nation_node(self.r.nodes, nation);
        self.events.publish(LoanRepaid {
            nation_node,
            turn: self.turn,
        });
    }

    /// DEC-130: over the call share the player has some weeks; then shares and land are sold, week
    /// after week, until the debt is within the loan-to-value.
    fn check_margin(&mut self) {
        let config = &self.r.db.config;
        let count = self.loans().count();
        let continent = if count > 0 {
            nation_continent(self.r, self.lender_nation(0))
        } else {
            0
        };
        if count == 0
            || debt(self.world, self.r, continent)
                <= config
                    .margin_call_share
                    .mul_int(collateral_value(self.world, self.r, continent))
        {
            self.world.get_mut::<MarginState>().called_turn = -1;
            return;
        }
        let called = self.world.get::<MarginState>().called_turn;
        if called < 0 {
            self.world.get_mut::<MarginState>().called_turn = self.turn;
            let event = MarginCalled {
                nation_node: self.lender_node(0),
                shortfall: margin_shortfall(self.world, self.r, continent),
                sale_turn: self.turn + config.margin_call_weeks,
            };
            self.events.publish(event);
            return;
        }
        if self.turn - called < config.margin_call_weeks {
            return;
        }
        let mut l = 0;
        while l < self.loans().count() {
            self.sell_assets(l, true);
            l += 1;
        }
        for l in (0..self.loans().count()).rev() {
            if self.owed(l) > 0 {
                continue;
            }
            let nation = self.lender_nation(l);
            super::banks::retire_player_loan(self.world, l);
            self.publish_repaid(nation);
        }
    }

    /// Keep a seized facility in custody until a bidder can pay. Returns whether it was handed
    /// over; a refusal leaves the world as it was. Its shelf lots pass with it, as its cash does.
    fn close(&mut self, a: usize, titles: &PendingTitles, buyers: &AuctionBuyers) -> bool {
        let auctions = self.world.get::<AuctionTable>();
        let (f, lender) = (auctions.facility[a] as usize, LenderId(auctions.lender[a]));
        if self.has_pending_title(titles, f) {
            self.world.probe().count(Counter::AuctionFailTitle, 1);
            return false;
        }
        let claim = auctions.for_player_loan[a];
        let for_player_loan = claim != 0;
        let bid = auctions.player_bid[a];
        let reserve = auctions.reserve_at(a, &self.r.db.config, self.turn);
        let node = self.world.get::<FacilityTable>().node[f];
        let facility_continent = self.r.nodes.continent[node as usize];
        let continent = nation_continent(self.r, lender.nation(self.world));
        let reserve_account = lender.capital_account();
        let cross_continent = facility_continent != continent;
        let payee = if cross_continent {
            Account::InternationalReserve(facility_continent)
        } else {
            reserve_account
        };
        let first = self.world.journal.records().len();
        let clears = |price, bank: &Self| bank.reserve_clears(price, facility_continent, continent);
        // The player wins only with the coins for the bid and the arrears together.
        let won = bid >= reserve
            && bid > 0
            && clears(bid, self)
            && self.player_means(facility_continent)
                >= bid.saturating_add(self.buyers_contribution(f, true));
        let price = if won { bid } else { reserve };
        let found = if won {
            Ok((self.players_group(), Counter::AuctionToPlayer))
        } else {
            self.reserve_buyer(f, price, clears(price, self), buyers)
        };
        let (buyer, tier) = match found {
            Ok(found) => found,
            Err(reason) => {
                self.world.probe().count(reason, 1);
                return false;
            }
        };
        self.world.probe().count(tier, 1);
        let contribution = self.buyers_contribution(f, won);
        let payer = if won {
            self.gather(facility_continent, price + contribution)
        } else {
            Account::Group(buyer)
        };
        let paid = transfer(self.world, payer, payee, price, TransferKind::Seizure);
        assert_eq!(paid, price);
        // Out of the buyer's hands until the title has changed: the write-off draws on the player's
        // deposits for a short and can sell a family the shares of another facility of its own.
        let held = reserve_order_cash(self.world, payer, contribution);
        assert!(held || contribution == 0);
        self.world.get_mut::<AuctionTable>().remove_row_swap_back(a);
        self.world.probe().count(Counter::AuctionClosed, 1);
        let value = self.convert(price, facility_continent, continent);
        if cross_continent {
            let received = transfer(
                self.world,
                Account::InternationalReserve(continent),
                reserve_account,
                value,
                TransferKind::Seizure,
            );
            assert_eq!(received, value);
            self.world
                .journal
                .link_foreign(facility_continent, continent, first);
        }
        self.distribute_auction_proceeds(f, lender, claim, value);
        self.hand_over(f, buyer, for_player_loan, (payer, contribution));
        self.events.publish(AuctionClosed {
            facility: f as i32,
            won_by_player: won,
            price,
            turn: self.turn,
        });
        true
    }

    /// The family that buys an auction nobody won at its reserve `price`, or why none does.
    fn reserve_buyer(
        &self,
        f: usize,
        price: i64,
        clears: bool,
        buyers: &AuctionBuyers,
    ) -> Result<(i32, Counter), Counter> {
        #[cfg(feature = "testing")]
        assert_eq!(*buyers, AuctionBuyers::build(self.world, self.r));
        if !clears {
            return Err(Counter::AuctionFailReserve);
        }
        let node = self.world.get::<FacilityTable>().node[f];
        let needed = price.saturating_add(self.buyers_contribution(f, false));
        let found = buyers.first_able(self.world, self.r, node, needed)?;
        if asking_price(self.world, self.r, f) <= needed {
            return Err(Counter::AuctionFailAsking);
        }
        Ok(found)
    }

    /// What a buyer pays into the facility beside the price: the player brings a cash below zero
    /// to zero, a family pays its new manager's starting cash (DEC-061).
    fn buyers_contribution(&self, f: usize, player: bool) -> i64 {
        let facilities = self.world.get::<FacilityTable>();
        let tier = self.r.db.facilities[facilities.def_index[f] as usize].tier as usize;
        let least = if player {
            0
        } else {
            self.r.db.config.facility_start_cash[tier]
        };
        least.saturating_sub(facilities.cash[f]).max(0)
    }

    fn players_group(&self) -> i32 {
        let groups = self.world.get::<GroupTable>();
        let own = groups.is_player.iter().position(|&player| player != 0);
        own.map_or(-1, |g| g as i32)
    }

    fn reserve_clears(&self, price: i64, from: i32, to: i32) -> bool {
        from == to
            || (self.convert(price, from, to) > 0
                && self.world.get::<BankState>().international_reserve[to as usize]
                    >= self.convert(price, from, to))
    }

    fn has_pending_title(&self, titles: &PendingTitles, f: usize) -> bool {
        let found = titles.first(f);
        #[cfg(feature = "testing")]
        assert_eq!(
            found,
            PendingTitles::scan(self.world, f),
            "pending titles of facility {f}"
        );
        let probe = self.world.probe();
        probe.count(Counter::PendingTitleCalls, 1);
        if let Some(source) = found {
            probe.count(source.hit_counter(), 1);
        }
        found.is_some()
    }

    fn distribute_auction_proceeds(&mut self, f: usize, lender: LenderId, claim: u8, value: i64) {
        let nation = lender.nation(self.world);
        let continent = nation_continent(self.r, nation);
        let previous_group = self.world.get::<FacilityTable>().group[f];
        let reserve_account = lender.capital_account();
        let l = if claim == 1 {
            self.loans().lender.iter().position(|&id| id == lender.0)
        } else {
            None
        };
        let paid = l.map_or(0, |l| value.min(self.owed(l)));
        if paid > 0 {
            self.reduce_loan_balance(l.expect("a loan"), paid);
        }
        if let Some(l) = l.filter(|&l| self.owed(l) == 0) {
            super::banks::retire_player_loan(self.world, l);
            self.publish_repaid(nation);
        }
        let repaid = if claim != 0 {
            paid
        } else if let Some(row) = crate::agents::loans::find_npc_loan(self.world, f as i32) {
            let recovered = value.min(self.world.get::<super::NpcLoanTable>().balance[row]);
            super::bank_npc::close_npc_loan(self.world, &self.r.db.config, row, recovered);
            recovered
        } else {
            0
        };
        let players = previous_group >= 0
            && self.world.get::<GroupTable>().is_player[previous_group as usize] != 0;
        let own = if claim != 0 || players {
            Account::Player(continent)
        } else if previous_group >= 0 {
            Account::Group(previous_group)
        } else {
            reserve_account
        };
        let mut desk = Desk {
            world: self.world,
            events: self.events,
            r: self.r,
            offers: self.offers,
            turn: self.turn,
        };
        desk.write_off_facility(f, reserve_account, (value, repaid), own);
    }

    /// `held` is what the buyer set aside for the facility's cash.
    fn hand_over(
        &mut self,
        f: usize,
        group: i32,
        for_player_loan: bool,
        (payer, held): (Account, i64),
    ) {
        let won = matches!(payer, Account::Player(_));
        let config = &self.r.db.config;
        leave_board(self.world, self.events, self.turn, f);
        if !won && for_player_loan {
            return_shelf(self.world, f);
        }
        let owner = if won { OWNER_PLAYER } else { OWNER_NPC };
        crate::stats::set_facility_title(self.world, f, owner, group);
        let facilities = self.world.get_mut::<FacilityTable>();
        facilities.mode[f] = if won { MODE_MANUAL } else { MODE_AUTOMATED };
        facilities.repurposable[f] = 1; // taken over by others (DEC-125)
                                        // What the player left in the warehouse stays theirs for a while (DEC-052).
        if won {
            facilities.warehouse_claim_until[f] = -1;
        } else if for_player_loan {
            facilities.warehouse_claim_until[f] = self.turn + config.lost_warehouse_weeks;
        }
        // The coins of its open requests came back to the facility with the board.
        let need = self.buyers_contribution(f, won).min(held);
        let payee = Account::Facility(f as i32);
        pay_detached(self.world, payer, payee, need, TransferKind::Transfer);
        release_order_cash(self.world, payer, held - need);
        let money = self.world.get::<FacilityTable>().cash[f]
            + self.world.get::<RequestBoard>().escrow_of(f as i32);
        restart_facility(self.world.get_mut::<IncomeTaxState>(), f, money);
        self.world.get_mut::<FacilityTable>().negative_cash_weeks[f] = 0;
    }

    fn player_deposits(&self, continent: i32) -> Vec<Account> {
        (0..self.r.banks.nation_count(self.r.nodes))
            .filter(|&nation| nation_continent(self.r, nation) == continent)
            .flat_map(|nation| player_accounts(self.world, nation))
            .collect()
    }

    /// The coins of a continent the player can pay for a facility: those carried and the deposits
    /// there. A bid is voluntary: it never draws the margin a deposit holds on short sales.
    fn player_means(&self, continent: i32) -> i64 {
        let accounts = self.player_deposits(continent).into_iter();
        let deposits: i64 = accounts.map(|a| spendable_in(self.world, self.r, a)).sum();
        let coins = self.world.get::<PlayerState>().coins[continent as usize];
        coins.max(0).saturating_add(deposits)
    }

    /// Brings `amount` of the player's `player_means` into the returned purse: the deposits give
    /// what the coins carried lack.
    fn gather(&mut self, continent: i32, amount: i64) -> Account {
        let purse = Account::Player(continent);
        let carried = self.world.get::<PlayerState>().coins[continent as usize];
        let mut rest = (amount - carried.max(0)).max(0);
        for account in self.player_deposits(continent) {
            let draw = rest.min(spendable_in(self.world, self.r, account));
            rest -= pay_from(self.world, account, purse, draw, TransferKind::Withdraw);
        }
        purse
    }
}

/// C5: what each wallet gives to a refill of `need`, in proportion to what it can spend and never
/// more; the remainder of the division comes from the wallets with room left, largest spendable
/// first, lowest index on a tie.
pub fn refill_shares(need: i64, spendable: &[i64]) -> Vec<i64> {
    let total: i64 = spendable.iter().sum();
    let need = need.min(total).max(0);
    if need == 0 {
        return vec![0; spendable.len()];
    }
    let mut shares: Vec<i64> = spendable
        .iter()
        .map(|&s| (need as i128 * s as i128 / total as i128) as i64)
        .collect();
    let mut rest = need - shares.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..spendable.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(spendable[i]), i));
    for i in order {
        let take = rest.min(spendable[i] - shares[i]);
        shares[i] += take;
        rest -= take;
    }
    shares
}

/// C# `FinanceRules.Interest`: a yearly rate over a term of weeks.
pub fn interest(yearly_rate: Fx, amount: i64, term_weeks: i32) -> i64 {
    yearly_rate.mul_int(amount) * i64::from(term_weeks) / i64::from(WEEKS_PER_YEAR)
}

#[cfg(test)]
#[path = "bank_statistics_tests.rs"]
mod statistics_tests;

#[cfg(test)]
mod auction_rule_tests;
#[cfg(test)]
mod auction_title_tests;
#[cfg(test)]
mod handover_tests;
#[cfg(test)]
mod lost_shelf_tests;

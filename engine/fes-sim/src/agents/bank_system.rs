//! `agents.banks` (C# `BankSystem`, `Agents/BankSystem.cs`): hands newly minted coins to the
//! nations' banks (DEC-042), balances the international banks (DEC-096), credits deposit interest,
//! services the player's loans and NPC loans, calls for margin (DEC-130), lends to NPCs short of cash
//! and closes auctions. Seizure lives in `bank_seizure`, NPC lending in `bank_npc`.
use super::asset_prices::{asking_price, Refs};
use super::balance_sheet::{collateral_value, convert, debt, margin_shortfall, nation_continent};
use super::banks::{AuctionTable, BankState, LoanTable, MarginState};
use super::credit::BondOffers;
use super::facilities::{FacilityTable, MODE_AUTOMATED, OWNER_NPC, OWNER_PLAYER};
use super::groups::GroupTable;
use super::money_ledger::family_at_node;
use super::orders::MerchantTripStats;
use super::player::PlayerState;
use super::production::bankruptcy::restart_facility;
use super::requests::settle::leave_board;
use super::requests::RequestBoard;
use super::IncomeTaxState;
use crate::agents::banks::change_deposit;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::economy::CurrencyState;
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::probe::Counter;
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::Fx;
use std::sync::Arc;

mod pending_titles;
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

impl BankState {
    /// C# `PayableDeposit`: the deposit as far as the bank holds its coins.
    pub fn payable_deposit(&self, nation: usize) -> i64 {
        self.player_deposit[nation].min(self.reserve[nation].max(0))
    }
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
        self.stage("bank/distribute_minted", Self::distribute_minted);
        if self.r.db.config.international_balance {
            self.stage("bank/balance_international", Self::balance_international);
        }
        let interest_mark = self.world.probe().timer();
        // Weekly share of the yearly rate; small deposits round down to no interest.
        let rate = self.r.db.config.deposit_interest_per_year;
        let nations = self.world.get::<BankState>().player_deposit.len();
        for nation in 0..nations {
            let deposit = self.world.get::<BankState>().player_deposit[nation];
            let amount = interest(rate, deposit, 1);
            change_deposit(self.world, nation as i32, amount, true);
            self.world.journal.accrue(Accrual {
                week: self.turn,
                payer: Account::BankReserve(nation as i32),
                payee: Account::Player(nation_continent(self.r, nation as i32)),
                amount,
                kind: TransferKind::Interest,
            });
        }
        self.world
            .probe()
            .stop("bank/deposit_interest", interest_mark);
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
        let mut titles = None;
        for a in (0..self.world.get::<AuctionTable>().count()).rev() {
            if self.turn < self.world.get::<AuctionTable>().closes_turn[a] {
                continue;
            }
            self.world.probe().count(Counter::AuctionDue, 1);
            let held = titles.get_or_insert_with(|| self.build_titles());
            if self.close(a, held) {
                titles = None;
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

    fn distribute_minted(&mut self) {
        let continents = self.world.get::<CurrencyState>().continent_count();
        for c in 0..continents {
            let supply = self.world.get::<CurrencyState>().coin_supply[c];
            let minted = supply - self.world.get::<BankState>().distributed_supply[c];
            if minted <= 0 {
                continue;
            }
            self.distribute(c as i32, Account::Genesis, minted, TransferKind::Mint);
            self.world.get_mut::<BankState>().distributed_supply[c] = supply;
        }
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

    fn refill_international(&mut self, continent: i32, mut need: i64) {
        let international = Account::InternationalReserve(continent);
        for nation in 0..self.r.banks.nation_count(self.r.nodes) {
            if need <= 0 {
                break;
            }
            if nation_continent(self.r, nation) != continent {
                continue;
            }
            let take = need.min(self.world.get::<BankState>().spendable(nation as usize));
            need -= transfer(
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

    pub(crate) fn lender_node(&self, l: usize) -> i32 {
        self.r
            .banks
            .nation_node(self.r.nodes, self.loans().nation[l])
    }

    pub(crate) fn convert(&self, amount: i64, from: i32, to: i32) -> i64 {
        convert(self.world, amount, from, to)
    }

    /// Instalments come out of the deposit with the lending bank first, then the coins carried.
    fn service(&mut self, l: usize) {
        let nation = self.loans().nation[l];
        let n = nation as usize;
        let continent = nation_continent(self.r, nation);
        let (loans, bank) = self.world.get2_mut::<LoanTable, BankState>();
        loans.due[l] = loans.balance[l].min(loans.due[l] + loans.weekly_payment[l]);
        let from_deposit = loans.due[l].min(bank.player_deposit[n]);
        let still = loans.due[l] - from_deposit;
        change_deposit(self.world, nation, -from_deposit, false);
        let from_coins = transfer(
            self.world,
            Account::Player(continent),
            Account::BankReserve(nation),
            still,
            TransferKind::Repay,
        );
        self.reduce_loan_balance(l, from_deposit + from_coins);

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

    pub(super) fn reduce_loan_balance(&mut self, l: usize, amount: i64) {
        let loans = self.world.get_mut::<LoanTable>();
        loans.balance[l] -= amount;
        loans.due[l] = (loans.due[l] - amount).max(0);
        let nation = loans.nation[l];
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
            nation_continent(self.r, self.loans().nation[0])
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
            let nation = self.loans().nation[l];
            super::banks::retire_player_loan(self.world, l);
            self.publish_repaid(nation);
        }
    }

    /// Keep a seized facility in custody until a bidder can pay. Returns whether it was handed
    /// over; a refusal leaves the world as it was.
    fn close(&mut self, a: usize, titles: &PendingTitles) -> bool {
        let auctions = self.world.get::<AuctionTable>();
        let (f, nation) = (auctions.facility[a] as usize, auctions.nation[a]);
        if self.has_pending_title(titles, f) {
            self.world.probe().count(Counter::AuctionFailTitle, 1);
            return false;
        }
        let claim = auctions.for_player_loan[a];
        let for_player_loan = claim != 0;
        let (bid, reserve) = (auctions.player_bid[a], auctions.reserve_price[a]);
        let node = self.world.get::<FacilityTable>().node[f];
        let facility_continent = self.r.nodes.continent[node as usize];
        let continent = nation_continent(self.r, nation);
        let reserve_account = Account::BankReserve(nation);
        let cross_continent = facility_continent != continent;
        let payee = if cross_continent {
            Account::InternationalReserve(facility_continent)
        } else {
            reserve_account
        };
        let first = self.world.journal.records().len();
        let clears = |price, bank: &Self| bank.reserve_clears(price, facility_continent, continent);
        let won = bid >= reserve
            && bid > 0
            && clears(bid, self)
            && self.pay(facility_continent, payee, bid);
        let price = if won { bid } else { reserve };
        if !won {
            let failure = self.lost_auction_refusal(f, node, price, clears(price, self));
            if let Some(reason) = failure {
                self.world.probe().count(reason, 1);
                return false;
            }
            let family = family_at_node(self.world, node);
            let paid = transfer(
                self.world,
                Account::Group(family),
                payee,
                price,
                TransferKind::Seizure,
            );
            assert_eq!(paid, price);
        }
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
        self.distribute_auction_proceeds(f, nation, claim, value);
        self.hand_over(f, node, won, for_player_loan);
        self.events.publish(AuctionClosed {
            facility: f as i32,
            won_by_player: won,
            price,
            turn: self.turn,
        });
        true
    }

    /// Why a lost auction cannot be settled by the bank, if it cannot.
    fn lost_auction_refusal(
        &self,
        f: usize,
        node: i32,
        price: i64,
        clears: bool,
    ) -> Option<Counter> {
        let facilities = self.world.get::<FacilityTable>();
        let tier = self.r.db.facilities[facilities.def_index[f] as usize].tier as usize;
        let start = self.r.db.config.facility_start_cash[tier];
        let needed = price.saturating_add(start.saturating_sub(facilities.cash[f]).max(0));
        let family = family_at_node(self.world, node);
        if !clears {
            Some(Counter::AuctionFailReserve)
        } else if family < 0 || self.world.get::<GroupTable>().cash[family as usize] < needed {
            Some(Counter::AuctionFailBuyer)
        } else if asking_price(self.world, self.r, f) <= needed {
            Some(Counter::AuctionFailAsking)
        } else {
            None
        }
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

    fn distribute_auction_proceeds(&mut self, f: usize, nation: i32, claim: u8, value: i64) {
        let continent = nation_continent(self.r, nation);
        let previous_group = self.world.get::<FacilityTable>().group[f];
        let reserve_account = Account::BankReserve(nation);
        let l = if claim == 1 {
            self.loans().nation.iter().position(|&n| n == nation)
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
        let residual = if claim != 0 {
            Some((Account::Player(continent), value - paid))
        } else if let Some(row) = crate::agents::loans::find_npc_loan(self.world, f as i32) {
            let recovered = value.min(self.world.get::<super::NpcLoanTable>().balance[row]);
            super::bank_npc::close_npc_loan(self.world, row, recovered);
            (previous_group >= 0).then_some((Account::Group(previous_group), value - recovered))
        } else {
            None
        };
        if let Some((owner, surplus)) = residual {
            if surplus > 0 {
                let moved = transfer(
                    self.world,
                    reserve_account,
                    owner,
                    surplus,
                    TransferKind::Transfer,
                );
                assert_eq!(moved, surplus);
            }
        }
    }

    fn hand_over(&mut self, f: usize, node: i32, won: bool, for_player_loan: bool) {
        let config = &self.r.db.config;
        let group = if won {
            let groups = self.world.get::<GroupTable>();
            (0..groups.count())
                .position(|g| groups.is_player[g] != 0)
                .map_or(-1, |g| g as i32)
        } else {
            family_at_node(self.world, node)
        };
        leave_board(self.world, self.events, self.turn, f);
        crate::stats::set_facility_group(self.world, f, group);
        let facilities = self.world.get_mut::<FacilityTable>();
        facilities.owner[f] = if won { OWNER_PLAYER } else { OWNER_NPC };
        facilities.mode[f] = if won { MODE_MANUAL } else { MODE_AUTOMATED };
        facilities.repurposable[f] = 1; // taken over by others (DEC-125)
                                        // What the player left in the warehouse stays theirs for a while (DEC-052).
        if won {
            facilities.warehouse_claim_until[f] = -1;
        } else if for_player_loan {
            facilities.warehouse_claim_until[f] = self.turn + config.lost_warehouse_weeks;
        }
        if won {
            return;
        }
        // The buyer pays the price, and its new manager's starting cash, from its cash (DEC-061).
        let old_cash = facilities.cash[f];
        let tier = self.r.db.facilities[facilities.def_index[f] as usize].tier as usize;
        let start = config.facility_start_cash[tier];
        let need = start.saturating_sub(old_cash).max(0);
        let paid = transfer(
            self.world,
            Account::Group(group),
            Account::Facility(f as i32),
            need,
            TransferKind::Transfer,
        );
        assert_eq!(paid, need);
        let money = old_cash + paid + self.world.get::<RequestBoard>().escrow_of(f as i32);
        restart_facility(self.world.get_mut::<IncomeTaxState>(), f, money);
        self.world.get_mut::<FacilityTable>().negative_cash_weeks[f] = 0;
    }

    /// A winning bid is paid from the coins of the facility's continent, then deposits there.
    fn pay(&mut self, continent: i32, payee: Account, amount: i64) -> bool {
        let nations = self.world.get::<BankState>().player_deposit.len();
        let mut deposits = 0;
        for n in 0..nations {
            if nation_continent(self.r, n as i32) == continent {
                deposits += self.world.get::<BankState>().payable_deposit(n);
            }
        }
        let coins = self.world.get::<PlayerState>().coins[continent as usize].max(0);
        if coins.saturating_add(deposits) < amount {
            return false;
        }
        let paid = transfer(
            self.world,
            Account::Player(continent),
            payee,
            amount,
            TransferKind::Seizure,
        );
        let mut rest = amount - paid;
        for n in 0..nations {
            if rest <= 0 {
                break;
            }
            if nation_continent(self.r, n as i32) != continent {
                continue;
            }
            let take = rest.min(self.world.get::<BankState>().payable_deposit(n));
            // A deposit with the lender can fund a bid without reserve coins changing hands.
            let payer = Account::BankReserve(n as i32);
            let paid = if payer == payee {
                take
            } else {
                transfer(self.world, payer, payee, take, TransferKind::Seizure)
            };
            change_deposit(self.world, n as i32, -paid, false);
            rest -= paid;
        }
        true
    }
}

/// C# `FinanceRules.Interest`: a yearly rate over a term of weeks.
pub fn interest(yearly_rate: Fx, amount: i64, term_weeks: i32) -> i64 {
    yearly_rate.mul_int(amount) * i64::from(term_weeks) / i64::from(WEEKS_PER_YEAR)
}

#[cfg(test)]
#[path = "bank_statistics_tests.rs"]
mod statistics_tests;

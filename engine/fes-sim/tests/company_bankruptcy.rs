//! The order of the sales that precede payment by a bankrupt founded company (NC11).
use crate::common::companies::{add_workshop, families, merchants, plant, Plant};
use crate::common::credibility::{claim, give_claim, records_since};
use crate::common::eras::fund;
use crate::common::metals::set_turn;
use crate::common::{build_sample, clear_market_cell, market_seller, on_own_account};
use fes_core::QualityGrade;
use fes_sim::agents::asset_prices::{sell_shares_for_player, PLAYER_HOLDER};
use fes_sim::agents::cargo::warehouse_holder;
use fes_sim::agents::companies::CompanyState::Bankrupt;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
use fes_sim::agents::income_tax::close_annual_tax_window;
use fes_sim::agents::intermediation::{
    CarriageAssignment, CarriageIntake, CarriageProgress, CarriageTerms, CarriageTollArrear, Debt,
    DebtKind, Employment, RiskTerms, SettlementStatus,
};
use fes_sim::agents::private_banks::deposits::{player_account_in, player_deposit_in};
use fes_sim::agents::private_banks::fund::{fund_holder, subscribe, FundTable};
use fes_sim::agents::requests::{NewRequest, Poster};
use fes_sim::agents::share_capital::with_desk;
use fes_sim::agents::{
    AgentTable, AuctionTable, CargoTable, ContractTable, FacilityTable, GroupTable, IncomeTaxState,
    NpcLoanTable, PrivateBanks, RequestBoard, ShareTable,
};
use fes_sim::commands::private_bank::RedeemFundUnits;
use fes_sim::economy::{clear_market_order, MarketOrder, MarketStore};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::companies::{stand, stop};
use fes_sim::testing::requests::post_funded;
use fes_sim::world::{node_currency, NodeBanks};
use fes_sim::{Command, Simulation, TurnPipeline, WorldState};

struct Estate {
    sim: Simulation,
    group: i32,
    shop: usize,
    seat: i32,
}

impl Estate {
    fn open() -> Self {
        let mut sim = build_sample(&[
            "market.commission_permille,40",
            "market.storage_permille_per_week,100",
            "tax.company_permille,100",
        ]);
        let family = families(&sim).next().expect("a family");
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let group = plant(&mut sim, seat, Plant::default());
        let shop = add_workshop(&mut sim, seat, group, "mill");
        Self {
            sim,
            group,
            shop,
            seat,
        }
    }

    fn bankrupt() -> Self {
        let mut estate = Self::open();
        let group = estate.group;
        stand(estate.world(), group, (Bankrupt, false));
        estate
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn row(&self) -> Account {
        Account::Group(self.group)
    }

    fn workshop(&self) -> Account {
        Account::Facility(self.shop as i32)
    }

    fn nation(&self) -> i32 {
        let services = &self.sim.context().services;
        services
            .get::<NodeBanks>()
            .nation_of(services.get(), self.seat)
    }

    fn currency(&self) -> i32 {
        node_currency(self.sim.context().services.get(), self.seat)
    }

    fn cash(&self, account: Account) -> i64 {
        account.spendable(self.sim.world()).expect("an account")
    }

    fn cell(&self) -> usize {
        let markets = self.sim.world().get::<MarketStore>();
        markets.market_cell_start[self.seat as usize] as usize
    }

    fn give_workshop(&mut self, coins: i64) {
        let (shop, group) = (self.shop, self.group as usize);
        fund(&mut self.sim, group, coins);
        self.world().get_mut::<GroupTable>().cash[group] -= coins;
        self.world().get_mut::<FacilityTable>().cash[shop] += coins;
    }

    fn loan(&mut self, balance: i64) {
        let (shop, nation) = (self.shop as i32, self.nation());
        self.world()
            .get_mut::<NpcLoanTable>()
            .add(shop, nation, balance, 0);
    }

    fn balance(&self) -> Option<i64> {
        let loans = self.sim.world().get::<NpcLoanTable>();
        loans.find(self.shop as i32).map(|row| loans.balance[row])
    }

    fn put_on_board(&mut self, reward: i64) {
        let payer = self.workshop();
        let good = self.sim.world().get::<MarketStore>().cell_good[self.cell()];
        let turn = self.sim.turn();
        let request = NewRequest {
            poster: Poster::Facility(self.shop as i32),
            node: self.seat,
            good,
            min_grade: QualityGrade::Low,
            quantity: 1,
            reward,
            posted: turn,
            deadline: turn + 20,
        };
        post_funded(self.world(), request, payer);
        assert_eq!(
            self.sim
                .world()
                .get::<RequestBoard>()
                .escrow_of(self.shop as i32),
            reward
        );
    }

    fn step(&mut self) {
        // Use the normal opening and close with no unrelated systems changing the fixtures.
        TurnPipeline::new(Vec::new())
            .advance(self.sim.context_mut())
            .expect("a week");
    }

    fn owner(&self) -> i32 {
        self.sim.world().get::<FacilityTable>().owner[self.shop]
    }

    fn debt(&self, kind: DebtKind, outstanding: i64) -> Debt {
        Debt {
            debtor: self.workshop(),
            creditor: Account::BankReserve(self.nation()),
            currency: self.currency(),
            kind,
            accrual_turn: self.sim.turn(),
            row: None,
            outstanding,
        }
    }
}

/// Another owner's goods in the workshop's warehouse remain bound to the row.
pub(crate) fn hold_title(sim: &mut Simulation, shop: usize) -> i32 {
    let holder = warehouse_holder(shop as i32);
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    let good = 0;
    cargo.change(holder, good, 1);
    let lot = cargo.take_with_basis(holder, good, 1)[0];
    cargo.add_titled_lot(holder, good, Account::Player(0), None, lot);
    good
}

#[test]
fn the_lender_gets_the_coins_and_the_board_money_first() {
    let mut estate = Estate::open();
    estate.give_workshop(80);
    estate.put_on_board(20);
    set_turn(&mut estate.sim, 1);
    let group = estate.group;
    stand(estate.world(), group, (Bankrupt, false));
    assert_eq!(estate.cash(estate.workshop()), 80);
    estate.loan(150);
    let company = estate.cash(estate.row());
    let lender = Account::BankReserve(estate.nation());
    let lender_cash = estate.cash(lender);

    estate.step();

    assert_eq!(estate.owner(), OWNER_BANK);
    assert_eq!(estate.cash(lender) - lender_cash, 100);
    assert_eq!(estate.balance(), Some(50));
    assert_eq!(estate.cash(estate.row()), company);
    assert_eq!(estate.cash(estate.workshop()), 0);
    let auctions = estate.sim.world().get::<AuctionTable>();
    assert!(auctions.facility.contains(&(estate.shop as i32)));
}

pub(super) fn carriage(workshop: Account, currency: i32) -> CarriageTerms {
    CarriageTerms {
        shipper: workshop,
        carrier: Account::Group(0),
        owner: workshop,
        custodian: Account::Merchant(0),
        lot: 11,
        signed_units: 1,
        delivered_units: 0,
        losses: Vec::new(),
        allowance_units: 0,
        deadline_turn: 52,
        replacement_deadline_turn: 54,
        unit_price: 25,
        freight: 0,
        currency,
        risk: RiskTerms::default(),
        replacement: None,
        penalty: 0,
        status: SettlementStatus::Open,
        settlements: Vec::new(),
        closed_turn: None,
    }
}

#[test]
fn a_waiting_facility_is_seized_in_the_week_its_contract_ends() {
    let mut estate = Estate::open();
    set_turn(&mut estate.sim, 49);
    estate.give_workshop(80);
    estate.put_on_board(20);
    set_turn(&mut estate.sim, 50);
    let group = estate.group;
    stand(estate.world(), group, (Bankrupt, false));
    estate.loan(150);
    let shop = estate.shop;
    let terms = carriage(estate.workshop(), estate.currency());
    estate
        .world()
        .get_mut::<ContractTable>()
        .intermediation
        .carriage
        .insert(11, terms);
    let grace = estate
        .sim
        .context()
        .services
        .database
        .config
        .loan_grace_weeks;
    let loans = estate.world().get_mut::<NpcLoanTable>();
    let loan = loans.find(shop as i32).expect("the loan");
    loans.overdue_weeks[loan] = grace + 1;

    estate.step();
    assert_eq!(estate.owner(), OWNER_NPC);
    assert!(estate.sim.context().clock().is_quarter_end());
    let cash = estate.cash(estate.workshop());
    let company_cash = estate.cash(estate.row());
    let row = estate.row();
    let workshop = estate.workshop();
    close_annual_tax_window(estate.sim.context_mut(), workshop);
    estate
        .world()
        .get_mut::<IncomeTaxState>()
        .facility_dividends[shop] = 1_000;
    assert_eq!(
        close_annual_tax_window(estate.sim.context_mut(), workshop),
        0
    );
    let table = estate.sim.world().get::<ContractTable>();
    assert!(table
        .intermediation
        .debts
        .iter()
        .any(|debt| debt.debtor == row
            && debt.kind == DebtKind::AnnualTax
            && debt.outstanding > 0));
    assert_eq!(estate.cash(workshop), cash);
    assert_eq!(estate.cash(row), company_cash);
    estate.step();
    assert_eq!(estate.owner(), OWNER_NPC);

    let release = estate.sim.turn();
    let terms = estate
        .world()
        .get_mut::<ContractTable>()
        .intermediation
        .carriage
        .get_mut(&11)
        .unwrap();
    terms.delivered_units = terms.signed_units;
    terms.status = SettlementStatus::Closed;
    terms.closed_turn = Some(release);
    let auction_weeks = estate.sim.context().services.database.config.auction_weeks;
    estate.step();
    assert_eq!(estate.owner(), OWNER_BANK);
    assert_eq!(estate.balance(), Some(50));
    let auctions = estate.sim.world().get::<AuctionTable>();
    let auction = auctions
        .facility
        .iter()
        .position(|&f| f == shop as i32)
        .unwrap();
    assert_eq!(auctions.closes_turn[auction], release + auction_weeks);
}

#[test]
fn its_coins_above_the_buffer_go_to_lender_and_outside_holders_at_the_seizure() {
    let mut estate = Estate::bankrupt();
    estate.give_workshop(1_000_000);
    estate.loan(200);
    let shop = estate.shop;
    let holder = player_account_in(estate.sim.world(), estate.nation());
    let deposit = |estate: &Estate| player_deposit_in(estate.sim.world(), holder);
    estate
        .world()
        .get_mut::<ShareTable>()
        .add(shop as i32, PLAYER_HOLDER, 1);
    let before = deposit(&estate);
    let good = hold_title(&mut estate.sim, shop);
    estate.step();
    assert_eq!(estate.owner(), OWNER_NPC);
    assert_eq!(deposit(&estate), before);
    assert_eq!(estate.cash(estate.workshop()), 1_000_000);

    estate.world().get_mut::<CargoTable>().take_for_owner(
        warehouse_holder(shop as i32),
        good,
        Account::Player(0),
        1,
    );
    let before_records = estate.sim.world().journal.records().len();
    estate.step();
    assert_eq!(estate.balance(), None);
    assert_eq!(estate.cash(estate.workshop()), 0);
    assert!(deposit(&estate) > before);
    let records = records_since(&estate.sim, before_records);
    let repaid = records
        .iter()
        .position(|r| r.0 == estate.workshop() && r.2 == 200 && r.3 == TransferKind::Repay)
        .expect("the lender is paid");
    let dividend = records
        .iter()
        .position(|r| r.1 == holder && r.3 == TransferKind::Dividend)
        .expect("the outside holder is paid");
    assert!(repaid < dividend);
    assert_eq!(
        estate.cash(estate.row()) + deposit(&estate) - before,
        1_000_000 - 200
    );
}

fn sell_player_and_fund_shares(estate: &mut Estate) {
    let (seat, nation, shop) = (estate.seat, estate.nation(), estate.shop);
    let bank = estate.sim.world().get::<PrivateBanks>().postal[nation as usize];
    crate::common::banks::player_at_branch(&mut estate.sim, nation as usize);
    let fund = estate
        .sim
        .world()
        .get::<FundTable>()
        .of_bank(bank)
        .expect("the postal fund");
    let purse = Account::Player(estate.currency());
    let households = Account::Households(Account::Households(seat).node(estate.sim.world()));
    let world = estate.world();
    transfer(
        world,
        Account::Genesis,
        households,
        100_000_000,
        TransferKind::Seeding,
    );
    transfer(world, Account::Genesis, purse, 1_000, TransferKind::Seeding);
    let units = subscribe(world, fund, purse, 1_000);
    assert!(units > 0);
    // Move the fund's subscription cash out, leaving its only liquidity in shares.
    let fund_cash = Account::BankFund(bank).spendable(world).unwrap();
    transfer(
        world,
        Account::BankFund(bank),
        households,
        fund_cash,
        TransferKind::Transfer,
    );
    let shares = world.get_mut::<ShareTable>();
    shares.add(shop as i32, PLAYER_HOLDER, 1);
    shares.add(shop as i32, fund_holder(bank), 1);
    let sale = with_desk(estate.sim.context_mut(), |desk| {
        sell_shares_for_player(desk.world, desk.offers, desk.r, desk.turn, shop, 1)
    });
    assert_eq!(sale.count(), 1);
    assert_eq!(sale.to_group, 0);
    let redeem = RedeemFundUnits { bank, units };
    assert_eq!(
        redeem.validate(estate.sim.context()),
        fes_sim::CommandResult::Ok
    );
    redeem.apply(estate.sim.context_mut());
    assert_eq!(
        estate
            .sim
            .world()
            .get::<ShareTable>()
            .held(shop as i32, fund_holder(bank)),
        0,
        "the fund sold its share",
    );
}

#[test]
fn no_coin_leaves_the_row_until_the_payment() {
    let mut estate = Estate::open();
    set_turn(&mut estate.sim, 49);
    let (seat, group, nation, row) = (estate.seat, estate.group, estate.nation(), estate.row());
    let second = add_workshop(&mut estate.sim, seat, group, "mill");
    let shop = estate.shop;
    hold_title(&mut estate.sim, shop);
    fund(&mut estate.sim, group as usize, 100_000_000);
    give_claim(&mut estate.sim, group as usize, nation as usize, 600);
    set_turn(&mut estate.sim, 50);
    let merchant = merchants(&estate.sim)
        .find(|&row| on_own_account(estate.sim.world(), row as usize))
        .expect("an independent merchant");
    estate.world().get_mut::<AgentTable>().group[merchant as usize] = group;
    estate
        .world()
        .get_mut::<ContractTable>()
        .intermediation
        .employment
        .insert(
            merchant,
            Employment {
                employer: group,
                pre_hire_group: None,
            },
        );
    let grace = estate
        .sim
        .context()
        .services
        .database
        .config
        .loan_grace_weeks;
    let loans = estate.world().get_mut::<NpcLoanTable>();
    loans.add(second as i32, nation, 100, 100);
    let loan = loans.find(second as i32).expect("the loan");
    loans.overdue_weeks[loan] = grace + 1;
    let mut due = estate.debt(DebtKind::Tax, 800);
    due.debtor = row;
    estate
        .world()
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(due);
    stop(estate.sim.context_mut(), group, Bankrupt);
    assert_eq!(claim(&estate.sim, group as usize).0, 0);

    let before = estate.cash(row);
    sell_player_and_fund_shares(&mut estate);

    for _ in 0..2 {
        estate.step();
        let records = crate::common::fiscal::turn_records(&estate.sim);
        assert!(records.iter().all(|r| r.payer != row));
        assert_eq!(estate.cash(row), before);
    }

    assert_eq!(estate.owner(), OWNER_NPC);
    assert_eq!(
        estate.sim.world().get::<FacilityTable>().owner[second],
        OWNER_BANK
    );
}

#[test]
fn the_keeper_takes_commission_and_storage_from_the_price_of_the_goods() {
    let mut estate = Estate::bankrupt();
    let shop = estate.shop;
    hold_title(&mut estate.sim, shop);
    let (cell, seller, seat) = (estate.cell(), estate.row(), estate.seat);
    let keeper = market_seller(&mut estate.sim, seat as usize);
    let buyer =
        estate
            .world()
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, seat, -1, 0, false);
    fund(&mut estate.sim, buyer as usize, 1_000);
    let markets = estate.world().get_mut::<MarketStore>();
    clear_market_cell(markets, cell);
    markets.price[cell] = 25;
    assert!(markets.consign_owned(cell, seller, 5));
    estate.step();
    let keeper_cash = estate.cash(keeper);
    let seller_cash = estate.cash(seller);
    let order = MarketOrder {
        buyer: Account::Group(buyer),
        cell,
        units: 4,
        limit: 25,
    };
    let sale = clear_market_order(estate.sim.context_mut(), order).expect("a sale");
    assert_eq!(sale.unfilled, 0);
    assert!(sale.commission > 0 && sale.storage > 0);
    assert_eq!(
        estate.cash(keeper) - keeper_cash,
        sale.commission + sale.storage
    );
    assert_eq!(
        estate.cash(seller) - seller_cash,
        sale.gross - sale.commission - sale.storage
    );
    estate.step();
}

#[test]
fn a_toll_the_facility_owed_is_owed_by_the_company_after_the_seizure() {
    let mut estate = Estate::bankrupt();
    let debt = estate.debt(DebtKind::Toll, 37);
    let fee = estate.debt(DebtKind::Commission, 13);
    let creditor = debt.creditor;
    let before = estate.cash(creditor);
    let shop = estate.shop as i32;
    let mut progress = CarriageProgress::new(CarriageIntake::FacilityWarehouse(shop), 12, 13);
    progress
        .toll_arrears
        .push(CarriageTollArrear { dispatch: 12, debt });
    let mut terms = carriage(estate.workshop(), estate.currency());
    terms.status = SettlementStatus::Closed;
    terms.delivered_units = terms.signed_units;
    terms.closed_turn = Some(estate.sim.turn());
    let assignment = CarriageAssignment {
        row: 0,
        destination: estate.seat,
        good: 0,
        deadline_value: None,
        replacement_losses: Vec::new(),
    };
    let table = estate.world().get_mut::<ContractTable>();
    table.intermediation.carriage.insert(11, terms);
    table.detailed_carriage.insert(11, assignment);
    table.carriage_progress.insert(11, progress);
    table.intermediation.debts.push(fee);

    estate.step();

    assert_eq!(estate.owner(), OWNER_BANK);
    assert_eq!(estate.cash(creditor), before);
    let table = estate.sim.world().get::<ContractTable>();
    let arrear = &table.carriage_progress[&11].toll_arrears[0];
    assert_eq!(
        (arrear.dispatch, arrear.debt.debtor, arrear.debt.outstanding),
        (12, estate.row(), 37)
    );
    assert!(table.intermediation.debts.iter().any(|debt| {
        debt.kind == DebtKind::Commission && debt.debtor == estate.row() && debt.outstanding == 13
    }));
}

#[test]
fn a_stopped_company_sells_its_bonds_to_other_buyers() {
    use fes_sim::agents::bond_desk::group_holder;
    use fes_sim::agents::BondTable;

    let mut estate = Estate::bankrupt();
    let (shop, nation, group) = (estate.shop, estate.nation(), estate.group);
    hold_title(&mut estate.sim, shop);
    let buyer = families(&estate.sim)
        .find(|&g| estate.sim.world().get::<GroupTable>().node[g as usize] == estate.seat)
        .expect("the local family");
    fund(&mut estate.sim, buyer as usize, 100_000_000);
    estate
        .world()
        .get_mut::<BondTable>()
        .push_holding(!nation, group_holder(group), 500);
    let principal = |estate: &Estate, seller: bool| {
        let bonds = estate.sim.world().get::<BondTable>();
        (0..bonds.count())
            .filter(|&r| {
                bonds.issuer[r] == !nation && (bonds.holder[r] == group_holder(group)) == seller
            })
            .map(|r| bonds.face[r])
            .sum::<i64>()
    };
    let buyers = principal(&estate, false);
    let before = estate.cash(estate.row());
    estate.step();
    // The empty seller row can now be removed, swapping the buyer into its place.
    let sold = 500 - principal(&estate, true);
    assert!(sold > 0);
    assert_eq!(principal(&estate, false) - buyers, sold);
    assert_eq!(estate.cash(estate.row()) - before, sold);
}

// A company with no workshop still owes its own taxes, bonds and other debts.
fn final_payment(cash: i64) -> (Simulation, i32, i32, i32) {
    let mut sim = crate::common::eras::build_with(
        crate::common::research::ERAS,
        42,
        &["tax.company_permille,100"],
    );
    let family = families(&sim).next().unwrap();
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let group = plant(
        &mut sim,
        seat,
        Plant {
            cash,
            ..Plant::default()
        },
    );
    stand(&mut sim.context_mut().world, group, (Bankrupt, false));
    (sim, group, family, seat)
}

fn pay_at_end(sim: &mut Simulation, group: i32) -> fes_sim::agents::companies::CompanyBankrupt {
    let gap = crate::common::coin_gap(sim);
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
    assert_eq!(crate::common::coin_gap(sim), gap);
    assert_eq!(
        sim.world().get::<GroupTable>().kind[group as usize],
        fes_sim::agents::groups::KIND_CLOSED_COMPANY
    );
    assert_eq!(Account::Group(group).spendable(sim.world()), Some(0));
    assert!(sim
        .world()
        .get::<fes_sim::agents::companies::Companies>()
        .get(group)
        .is_none());
    let ends = sim
        .context()
        .events
        .turn_log()
        .iter()
        .filter_map(|event| {
            event
                .as_ref()
                .as_any()
                .downcast_ref::<fes_sim::agents::companies::CompanyBankrupt>()
        })
        .filter(|event| event.company == group)
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(ends.len(), 1);
    ends[0]
}

#[test]
fn a_closed_row_owes_and_owns_nothing() {
    let (mut sim, group, _, seat) = final_payment(90);
    let row = Account::Group(group);
    let services = &sim.context().services;
    let nation = services.get::<NodeBanks>().nation_of(services.get(), seat);
    let currency = node_currency(services.get(), seat);
    let world = &mut sim.context_mut().world;
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: row,
            creditor: Account::BankReserve(nation),
            currency,
            kind: DebtKind::AnnualTax,
            accrual_turn: 0,
            row: None,
            outstanding: 50,
        });
    world
        .get_mut::<fes_sim::agents::BondTable>()
        .add(group, seat, 80);
    let end = pay_at_end(&mut sim, group);
    assert_eq!(
        (end.proceeds, end.paid, end.lost, end.by_members),
        (90, 90, 40, 0)
    );
    let paid = records_since(&sim, 0);
    let own = paid
        .iter()
        .filter(|r| r.0 == row)
        .map(|r| (r.3, r.2))
        .collect::<Vec<_>>();
    assert_eq!(
        own,
        [
            (TransferKind::CompanyTax, 50),
            (TransferKind::BondRedeem, 40)
        ]
    );
    assert!(!sim
        .world()
        .get::<ContractTable>()
        .intermediation
        .debts
        .iter()
        .any(|debt| debt.debtor == row));
    assert!(!sim
        .world()
        .get::<fes_sim::agents::BondTable>()
        .issuer
        .contains(&group));
    crate::common::assert_saved_and_loaded(&sim);
}

#[test]
fn members_pay_nothing_when_the_property_is_enough_and_get_the_surplus() {
    use fes_sim::agents::companies::Member;
    use fes_sim::agents::intermediation::partnership::Liability;
    let (mut sim, group, family, seat) = final_payment(300);
    let world = &mut sim.context_mut().world;
    let holder = Account::Group(family);
    fes_sim::testing::companies::entry_mut(world, group)
        .members
        .push(Member {
            holder,
            stake: 50,
            base: 50,
            estate_since: -1,
            liability: Liability::Unlimited,
        });
    world
        .get_mut::<fes_sim::agents::BondTable>()
        .add(group, seat, 80);
    let end = pay_at_end(&mut sim, group);
    assert_eq!((end.paid, end.lost, end.by_members), (80, 0, 0));
    let paid = records_since(&sim, 0);
    assert!(paid.contains(&(Account::Group(group), holder, 220, TransferKind::Transfer)));
    assert!(!paid
        .iter()
        .any(|r| r.0 == holder && r.3 == TransferKind::ShareIssue));
}

#[test]
fn the_rights_of_an_ended_company_are_the_states_and_their_last_year_is_taxed() {
    use crate::common::research::{grant, tech};
    use fes_sim::agents::research::{Giver, Research, RoyaltyYear};
    let (mut sim, group, _, seat) = final_payment(300);
    let services = &sim.context().services;
    let nation = services.get::<NodeBanks>().nation_of(services.get(), seat);
    let node = (nation, tech(&sim, "food", 2));
    grant(&mut sim, node, (Giver::Group(group), true), &[]);
    fes_sim::testing::eras::book_royalties(
        &mut sim.context_mut().world,
        0,
        group,
        RoyaltyYear::got(1_000),
    );
    let end = pay_at_end(&mut sim, group);
    let right = &sim.world().get::<Research>().rights.rows[&node];
    assert_eq!((right.holder, right.kept), (Giver::State, false));
    let payments = records_since(&sim, 0);
    let tax = payments
        .iter()
        .filter(|r| r.0 == Account::Group(group) && r.3 == TransferKind::CompanyTax)
        .map(|r| r.2)
        .sum::<i64>();
    assert!(tax > 0 && tax <= 100);
    assert_eq!(end.paid, tax);
    assert_eq!(
        payments
            .iter()
            .filter(|r| r.0 == Account::Group(group))
            .map(|r| r.2)
            .sum::<i64>(),
        300
    );
}

#[test]
fn capital_comes_after_bonds_and_the_members_make_up_only_the_shortfall() {
    use fes_sim::agents::companies::Member;
    use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
    use fes_sim::agents::intermediation::partnership::{CapitalDebt, Liability};
    let (mut sim, group, family, seat) = final_payment(60);
    let currency = node_currency(sim.context().services.get(), seat);
    let world = &mut sim.context_mut().world;
    let payer = Account::Group(world.get_mut::<GroupTable>().add(
        KIND_PRIVATE_ENTERPRISE,
        seat,
        -1,
        40,
        false,
    ));
    fes_sim::testing::companies::entry_mut(world, group)
        .members
        .push(Member {
            holder: payer,
            stake: 1,
            base: 1,
            estate_since: -1,
            liability: Liability::Unlimited,
        });
    let row = Account::Group(group);
    world
        .get_mut::<fes_sim::agents::BondTable>()
        .add(group, seat, 80);
    fes_sim::testing::companies::capital_debts(world).push(CapitalDebt {
        debtor: row,
        creditor: Account::Group(family),
        currency,
        made: 0,
        outstanding: 30,
        taken_over: None,
        before_successor: false,
    });
    let start = sim.world().journal.records().len();
    let end = pay_at_end(&mut sim, group);
    assert_eq!(
        (end.proceeds, end.paid, end.lost, end.by_members),
        (60, 100, 10, 40)
    );
    let paid = records_since(&sim, start);
    let own = paid
        .iter()
        .filter(|r| r.0 == row || r.1 == row)
        .map(|r| (r.3, r.2))
        .collect::<Vec<_>>();
    assert_eq!(
        own,
        [
            (TransferKind::BondRedeem, 60),
            (TransferKind::ShareIssue, 40),
            (TransferKind::BondRedeem, 20),
            (TransferKind::InternalFunding, 20)
        ]
    );
    let table = sim.world().get::<ContractTable>();
    assert!(table
        .intermediation
        .liquidation_write_offs
        .iter()
        .any(|d| d.debtor == row && d.outstanding == 10));
    assert!(fes_sim::testing::companies::capital_debts(&mut sim.context_mut().world).is_empty());
}

/// The home purse, terms of payment and blocked foreign claim belong to different ranks.
fn add_unsettled_claims(
    sim: &mut Simulation,
    group: i32,
    seat: i32,
    away: usize,
    reserve: i64,
    storage: bool,
) {
    use fes_sim::agents::intermediation::partnership::CapitalDebt;
    use fes_sim::agents::{BankState, BondTable};
    let row = Account::Group(group);
    let nodes = sim.context().services.get();
    let home = node_currency(nodes, seat);
    let foreign = node_currency(nodes, away as i32);
    let creditor = market_seller(sim, away);
    let world = &mut sim.context_mut().world;
    world.get_mut::<BankState>().international_reserve[foreign as usize] = reserve;
    let debt = |creditor, currency, outstanding| Debt {
        debtor: row,
        creditor,
        currency,
        outstanding,
        kind: DebtKind::Commission,
        accrual_turn: 2,
        row: None,
    };
    if storage {
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.market_cell_start[away] as usize;
        clear_market_cell(markets, cell);
        markets.price[cell] = 100;
        assert!(markets.consign_owned(cell, row, 10));
    } else {
        world
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .push(debt(creditor, foreign, 100));
    }
    // A payable senior claim must still be met when another of its rank lacks foreign coins.
    world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(debt(Account::Households(seat), home, 20));
    world.get_mut::<BondTable>().add(group, seat, 40);
    fes_sim::testing::companies::capital_debts(world).push(CapitalDebt {
        debtor: row,
        creditor: Account::Households(seat),
        currency: home,
        made: 1,
        outstanding: 10,
        taken_over: None,
        before_successor: false,
    });
}

fn close_short_of_exchange(cash: i64, reserve: i64, storage: bool) {
    use fes_sim::agents::intermediation::partnership::Liability::{Limited, Unlimited};
    let mut sim = build_sample(&[
        "company.sale_years,1",
        "market.storage_permille_per_week,100",
    ]);
    let family = families(&sim).next().unwrap();
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let nodes = sim.context().services.get();
    let home = node_currency(nodes, seat);
    let markets = sim.world().get::<MarketStore>();
    let away = (0..markets.market_count())
        .find(|&m| markets.market_cell_count[m] > 0 && node_currency(nodes, m as i32) != home)
        .unwrap();
    let payer = Account::Group(family);
    let house = Account::Noble(seat);
    let group = plant(
        &mut sim,
        seat,
        Plant {
            kind: fes_sim::agents::companies::CompanyKind::LimitedPartnership,
            cash,
            members: vec![(payer, 1, Unlimited), (house, 99, Limited)],
            ..Plant::default()
        },
    );
    let row = Account::Group(group);
    set_turn(&mut sim, 60);
    stand(&mut sim.context_mut().world, group, (Bankrupt, false));
    sim.context_mut().world.get_mut::<GroupTable>().cash[family as usize] = 1_000;
    add_unsettled_claims(&mut sim, group, seat, away, reserve, storage);
    let before = house.spendable(sim.world());
    let end = pay_at_end(&mut sim, group);
    let world = sim.world();
    let payments = records_since(&sim, 0);
    assert!(
        !payments.iter().any(|r| r.0 == row
            && matches!(
                r.3,
                TransferKind::BondRedeem | TransferKind::InternalFunding
            )),
        "a junior claim jumped the queue"
    );
    assert!(end.lost >= 50);
    assert_eq!(end.by_members, (end.paid - cash).max(0));
    if reserve == 0 {
        assert_eq!(end.paid, 20);
    } else {
        assert!(end.paid > 20);
    }
    if cash == 0 {
        assert_eq!(
            house.spendable(world),
            before,
            "a limited member kept part of the call"
        );
        assert_eq!(payer.spendable(world), Some(1_000 - end.by_members));
    }
}

#[test]
fn an_unpaid_foreign_claim_blocks_bonds_and_capital_debts() {
    close_short_of_exchange(90, 0, false);
}

#[test]
fn only_the_used_part_of_a_call_stays_with_creditors() {
    close_short_of_exchange(0, 0, false);
    close_short_of_exchange(0, 7, false);
}

#[test]
fn unpaid_foreign_storage_also_precedes_bonds() {
    close_short_of_exchange(90, 0, true);
}

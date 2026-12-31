use super::super::estate::{pay_estates, MerchantEstate};
use super::super::rig::{Solo, TURN};
use super::super::BankruptcyCause;
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::cargo::{merchant_holder, CargoLot, CargoTable};
use crate::agents::credit::SecuredBill;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::groups::{KIND_COMPANY, KIND_WHOLESALER};
use crate::agents::intermediation::partnership::CapitalDebt;
use crate::agents::intermediation::{Debt, DebtKind, DeliveryTerm, Employment, SupplyTerms};
use crate::agents::merchant_vehicles::CART;
use crate::agents::merchants::exits::list_bankrupts;
use crate::agents::merchants::go_bankrupt_all;
use crate::agents::private_banks::lender::{lenders_of, pay_out_loan};
use crate::agents::private_banks::term::{open_deposit, TermBuckets};
use crate::agents::{
    AgentTable, BankState, BillRoom, ContractTable, GroupTable, NpcLoanTable, PrivateBanks,
};
use crate::economy::markets::dealer_offer;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::{clear_market_order, HouseholdCash, MarketOrder, MarketStore};
use crate::stats::{Account, Record, TransferKind};
use crate::world::{node_currency, NodeBanks, NodeTable, WorldState};
use crate::{SimClock, SimContext};
use DebtKind::{OwnUpkeep, Toll};

/// What the dealer bids for a unit.
const BID: i64 = 10;

/// A row with a dealer where it stands, and no other goods on that shelf.
pub(in super::super) struct Case {
    pub(in super::super) solo: Solo,
    dealer: i32,
    pub(in super::super) cell: usize,
    pub(in super::super) good: i32,
}

impl Case {
    pub(in super::super) fn new(coins: i64, dealer_cash: i64) -> Self {
        Self::of(Solo::with(coins, free_of_charges), dealer_cash)
    }

    pub(in super::super) fn of(mut solo: Solo, dealer_cash: i64) -> Self {
        let node = solo.world().get::<AgentTable>().node[0];
        let world = solo.world_mut();
        let payer = world.household_account_node(node) as usize;
        let markets = world.get_mut::<MarketStore>();
        let owned: Vec<_> = markets
            .titled_lots()
            .map(|(cell, lot)| (cell, lot.owner, lot.units))
            .collect();
        for (cell, owner, units) in owned {
            markets.withdraw_owned(cell, owner, units);
        }
        let cell = markets.market_cell_start[node as usize] as usize;
        let good = markets.cell_good[cell];
        let price = (1..).find(|&price| i64::from(dealer_offer(price, 0)) == BID);
        markets.price[cell] = price.unwrap();
        let households = world.get_mut::<HouseholdCash>();
        households.cash[payer] = 100_000;
        households.pending_units[cell] = 1000;
        let groups = world.get_mut::<GroupTable>();
        let dealer = (0..groups.count())
            .find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == node);
        let dealer = dealer.map_or_else(|| groups.add_wholesaler(node), |g| g as i32);
        groups.cash[dealer as usize] = dealer_cash;
        world.journal.clear();
        solo.ctx().schedule = crate::schedule::TierSchedule::every_turn();
        Self {
            solo,
            dealer,
            cell,
            good,
        }
    }

    pub(in super::super) fn row(&self) -> usize {
        self.solo.row as usize
    }

    pub(in super::super) fn account(&self) -> Account {
        self.solo.debtor()
    }

    pub(in super::super) fn group(&mut self) -> Account {
        let home = self.solo.home;
        let groups = self.solo.world_mut().get_mut::<GroupTable>();
        Account::Group(groups.add(KIND_COMPANY, home, -1, 0, false))
    }

    pub(in super::super) fn cargo(&mut self, units: i32) {
        let (row, good) = (self.solo.row, self.good);
        let cargo = self.solo.world_mut().get_mut::<CargoTable>();
        cargo.add_lot(merchant_holder(row), good, CargoLot::new(units, None));
    }

    pub(in super::super) fn owes(
        &mut self,
        kind: DebtKind,
        age: i32,
        amount: i64,
        creditor: Account,
    ) {
        let mut debt = self.solo.debt(kind, age, amount);
        debt.creditor = creditor;
        self.solo.table_mut().intermediation.debts.push(debt);
    }

    /// A loan of the national bank; its own money.
    pub(in super::super) fn loan(&mut self, balance: i64) -> Account {
        let (row, home) = (self.solo.row, self.solo.home);
        let services = &self.solo.sim.context().services;
        let nodes = services.get::<NodeTable>();
        let nation = services.get::<NodeBanks>().nation_of(nodes, home);
        let loans = self.solo.world_mut().get_mut::<NpcLoanTable>();
        loans.add(merchant_borrower(row), nation, balance, 10);
        Account::BankReserve(nation)
    }

    /// A bill of `balance` on `units` put on the shelf for it; its holder.
    pub(in super::super) fn bill(&mut self, units: i32, balance: i64) -> Account {
        let (holder, borrower, cell) = (self.group(), self.account(), self.cell);
        let world = self.solo.world_mut();
        let id = world.get_mut::<BillRoom>().add(SecuredBill {
            id: 0,
            borrower,
            lender: holder,
            cell,
            face: balance,
            advance: balance,
            balance,
            due: TURN + 4,
            recourse: true,
            guarantor: -1,
            payable_at: -1,
        });
        let markets = world.get_mut::<MarketStore>();
        assert!(markets.consign_owned(cell, borrower, units));
        assert!(markets.pledge(cell, borrower, units, id));
        holder
    }

    pub(in super::super) fn settle(&mut self) {
        let row = self.row();
        go_bankrupt_all(self.solo.ctx(), [(row, BankruptcyCause::OwnDebt)]);
    }

    pub(in super::super) fn next_week(&mut self) {
        self.solo.world_mut().get_mut::<SimClock>().turn += 1;
    }

    fn pay_estates(&mut self) {
        let ctx = self.solo.ctx();
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        pay_estates(ctx, &mut budget);
        budget.put_back(&mut ctx.world);
    }

    pub(in super::super) fn world(&self) -> &WorldState {
        self.solo.world()
    }

    pub(in super::super) fn write_offs(&self) -> Vec<(Account, Account, i64)> {
        let accrued = self.world().journal.accruals().iter();
        let lost = accrued.filter(|entry| entry.kind == TransferKind::WriteOff);
        lost.map(|entry| (entry.payer, entry.payee, entry.amount))
            .collect()
    }

    /// What `creditor` gave up of the row's debts; lenders book a loss the other way round.
    fn written_off(&self, creditor: Account) -> i64 {
        let row = self.account();
        let lost = self.write_offs().into_iter();
        let of = |&(payer, payee, _): &(Account, Account, i64)| {
            (payer, payee) == (row, creditor) || (payer, payee) == (creditor, row)
        };
        lost.filter(of).map(|(_, _, amount)| amount).sum()
    }

    pub(in super::super) fn cash(&self, group: Account) -> i64 {
        group.spendable(self.world()).unwrap()
    }

    fn estate(&self) -> Option<&MerchantEstate> {
        let estates = &self.world().get::<ContractTable>().exits.estates;
        estates.get(&self.solo.row).filter(|estate| estate.exists())
    }

    fn owes_nothing(&self) -> bool {
        let world = self.world();
        let borrower = merchant_borrower(self.solo.row);
        let capital = &world.get::<ContractTable>().partnership.capital_debts;
        self.solo.debts().is_empty()
            && world.get::<NpcLoanTable>().find(borrower).is_none()
            && !world.get::<BillRoom>().owes(self.account())
            && capital.iter().all(|debt| debt.debtor != self.account())
    }

    /// Whether the row waits for coins of its group or has started again, without a debt.
    fn completed(&self) -> bool {
        let titles = self.world().get::<MarketStore>().has_title(self.account());
        let cargo = self.world().get::<CargoTable>();
        let cargo = cargo.collect(merchant_holder(self.solo.row));
        self.owes_nothing() && !titles && cargo.is_empty()
    }

    fn sell(&mut self, units: i32, price: i32) {
        let buyer = self.group();
        let cell = self.cell;
        let Account::Group(group) = buyer else {
            unreachable!()
        };
        let world = self.solo.world_mut();
        world.get_mut::<GroupTable>().cash[group as usize] = 100_000;
        world.get_mut::<MarketStore>().price[cell] = price;
        let order = MarketOrder {
            buyer,
            cell,
            units,
            limit: i32::MAX,
        };
        let sale = clear_market_order(self.solo.ctx(), order).expect("a sale");
        assert_eq!(sale.unfilled, 0);
    }

    fn records(&self) -> &[Record] {
        self.world().journal.records()
    }
}

pub(in super::super) fn free_of_charges(config: &mut fes_data::SimulationConfig) {
    config.market_commission_permille = 0;
    config.market_storage_permille_per_week = 0;
}

pub(in super::super) fn set_group_cash(ctx: &mut SimContext, group: i32, coins: i64) {
    ctx.world.get_mut::<GroupTable>().cash[group as usize] = coins;
}

/// Coins 5, a cart, cargo the dealer bids 60 for, a pledged lot, upkeep 30, toll 10, a loan of 200
/// and a bill of 40; the group has 50.
#[test]
fn example_6_7_a_bankruptcy() {
    let mut s = Case::new(5, 6 * BID);
    let owner = s.solo.owner;
    set_group_cash(s.solo.ctx(), owner, 50);
    s.solo.world_mut().get_mut::<AgentTable>().vehicle[0] = CART;
    s.cargo(6);
    let bank = s.loan(200);
    let holder = s.bill(10, 40);
    let households = s.solo.households();
    let treasury = s.group();
    s.owes(OwnUpkeep, 6, 30, households);
    s.owes(Toll, 5, 10, treasury);

    s.settle();

    let creditors = [households, treasury, bank, holder];
    assert_eq!(creditors.map(|c| s.written_off(c)), [25, 10, 140, 40]);
    assert_eq!(s.solo.cash(), 0);
    assert!(s.completed());
    assert_eq!(s.cash(Account::Group(owner)), 50);
    let estate = s.estate().expect("goods and claims are left");
    let goods = estate.batches[0].lots.len() + estate.stored.len();
    assert_eq!(goods, 2, "the cart and the pledged lot");
    let claims: Vec<_> = estate.batches[0]
        .claims
        .iter()
        .map(|claim| (claim.creditor, claim.open, claim.liens.len()))
        .collect();
    assert_eq!(
        claims,
        [
            (households, 25, 0),
            (treasury, 10, 0),
            (bank, 140, 0),
            (holder, 40, 1)
        ]
    );
    let seized = s.records().iter();
    let seized = seized.filter(|entry| entry.kind == TransferKind::CollateralSeizure);
    let seized: Vec<_> = seized.map(|entry| (entry.payee, entry.amount)).collect();
    assert_eq!(seized, [(bank, 60)]);
}

#[test]
fn unsold_cargo_stays_pledged_to_the_loan() {
    let mut s = Case::new(0, 2 * BID);
    s.cargo(6);
    let bank = s.loan(100);
    let upkeep = s.group();
    s.owes(OwnUpkeep, 6, 30, upkeep);
    s.settle();
    assert_eq!(s.written_off(bank), 80);
    s.sell(6, 5); // two of them the dealer's
    let before = s.cash(bank);
    s.pay_estates();
    assert_eq!((s.cash(bank) - before, s.cash(upkeep)), (20, 0));
}

#[test]
fn a_loan_a_bill_a_contract_or_a_poor_group_no_longer_waits() {
    type Block = fn(&mut Case);
    let blocks: [(&str, Block); 5] = [
        ("loan", |s| {
            s.loan(50);
        }),
        ("bill", |s| {
            s.bill(3, 20);
        }),
        ("contract", |s| supply(s, 12)),
        ("poor group", |_| {}),
        ("no bid", |s| {
            let dealer = s.dealer;
            set_group_cash(s.solo.ctx(), dealer, 0);
            s.cargo(7);
        }),
    ];
    for (name, block) in blocks {
        for coins in [0, 1_000_000] {
            let mut s = Case::new(0, 1000);
            let owner = s.solo.owner;
            set_group_cash(s.solo.ctx(), owner, coins);
            block(&mut s);
            let creditor = s.solo.households();
            s.owes(OwnUpkeep, 6, 10, creditor);
            s.settle();
            assert!(s.completed(), "{name}");
            assert_eq!(s.solo.cash() > 0, coins > 0, "{name}");
        }
    }
}

/// The row has taken an advance for goods it has not delivered.
fn supply(s: &mut Case, advance: i64) {
    let Account::Group(buyer) = s.group() else {
        unreachable!()
    };
    let (cell, home) = (s.cell as i32, s.solo.home);
    let table = s.solo.table_mut();
    let terms = SupplyTerms {
        term: Some(DeliveryTerm::SupplierCarries),
        ..SupplyTerms::default()
    };
    table.seller.push(!0);
    table.buyer.push(buyer);
    table.from_cell.push(cell);
    table.to_cell.push(cell);
    table.from_node.push(home);
    table.to_node.push(home);
    table.quantity.push(1);
    table.unit_price.push(10);
    table.end_turn.push(TURN + 10);
    table.prepaid.push(advance);
    table.undelivered.push(0);
    let id = table.intermediation.next_contract_id;
    table.intermediation.next_contract_id += 1;
    table.intermediation.supply_ids.push(id);
    table.intermediation.supply.insert(id, terms);
}

#[test]
fn an_advance_of_a_closed_contract_is_paid_before_taxes() {
    let mut s = Case::new(20, 0);
    supply(&mut s, 12);
    let buyer = Account::Group(s.world().get::<ContractTable>().buyer[0]);
    let treasury = s.group();
    s.owes(DebtKind::Tax, 9, 10, treasury);
    s.settle();
    assert_eq!((s.cash(buyer), s.cash(treasury)), (12, 8));
    assert_eq!(s.world().get::<ContractTable>().count(), 0);
    assert_eq!(s.written_off(treasury), 2);
}

/// A row without coins at a foreign market.
pub(in super::super) fn abroad(dealer_cash: i64) -> Case {
    let mut solo = Solo::with(0, |config| {
        free_of_charges(config);
        config.international_balance = false;
        config.npc_loan_max_reserve_share = fes_core::Fx::ZERO;
    });
    let (nodes, home) = (solo.nodes(), solo.currency());
    let markets = solo.world().get::<MarketStore>();
    let abroad = (0..markets.market_count()).find(|&node| {
        markets.market_cell_count[node] > 0 && node_currency(nodes, node as i32) != home
    });
    let abroad = abroad.expect("a foreign market") as i32;
    solo.world_mut().get_mut::<AgentTable>().node[0] = abroad;
    Case::of(solo, dealer_cash)
}

#[test]
fn foreign_goods_are_settled_where_the_row_stands() {
    for reserve in [100_000, 0] {
        let mut s = abroad(1000);
        let bank = s.solo.world_mut().get_mut::<BankState>();
        bank.international_reserve.fill(reserve);
        s.next_week();
        s.cargo(8);
        let creditor = s.solo.households();
        s.owes(OwnUpkeep, 6, 10_000, creditor);
        let before = coins_by_currency(&s);
        s.settle();
        assert_eq!(coins_by_currency(&s), before);
        assert!(s.completed());
        let left = 10_000 - s.written_off(creditor);
        assert_eq!(left > 0, reserve > 0, "sold through the exchange or kept");
        let estate = s.estate().expect("claims are left");
        assert_eq!(!estate.batches[0].lots.is_empty(), reserve == 0);
    }
}

pub(in super::super) fn coins_by_currency(s: &Case) -> Vec<i64> {
    let here = node_currency(
        s.solo.nodes(),
        s.world().get::<GroupTable>().node[s.dealer as usize],
    );
    let bank = &s.world().get::<BankState>().international_reserve;
    let mut coins = bank.clone();
    coins[here as usize] += s.cash(Account::Group(s.dealer));
    let paid = s
        .records()
        .iter()
        .filter(|entry| entry.payee == s.solo.households());
    coins[s.solo.currency() as usize] +=
        s.solo.cash() + paid.map(|entry| entry.amount).sum::<i64>();
    coins
}

#[test]
fn the_group_does_not_pay_the_rows_own_debts() {
    for kind in [OwnUpkeep, DebtKind::Tax, DebtKind::Wage] {
        let mut s = Case::new(0, 0);
        let owner = s.solo.owner;
        set_group_cash(s.solo.ctx(), owner, 50);
        let creditor = s.group();
        s.owes(kind, 6, 30, creditor);
        s.settle();
        assert_eq!(s.cash(Account::Group(owner)), 50);
        assert_eq!((s.cash(creditor), s.written_off(creditor)), (0, 30));
    }
}

#[test]
fn a_debt_is_written_off_once() {
    let mut s = Case::new(0, 0);
    let creditor = s.group();
    s.owes(OwnUpkeep, 6, 10, creditor);
    s.owes(OwnUpkeep, 5, 10, creditor);
    for _ in 0..3 {
        s.settle();
        s.next_week();
    }
    assert_eq!(s.write_offs(), [(s.account(), creditor, 20)]);
    let estate = &s.world().get::<ContractTable>().exits.estates[&0];
    assert_eq!(estate.batches.len(), 1);
    assert_eq!(estate.batches[0].claims.len(), 1);
}

#[test]
fn a_taken_over_capital_debt_is_written_off_to_the_former_partner() {
    let mut s = Case::new(20, 0);
    let partners = [Account::Merchant(1), Account::Merchant(2)];
    let currency = s.solo.currency();
    let agents = s.solo.world_mut().get_mut::<AgentTable>();
    (agents.home[1], agents.home[2]) = (agents.home[0], agents.home[0]);
    for (creditor, outstanding) in partners.into_iter().zip([60, 20]) {
        let debt = CapitalDebt {
            debtor: s.account(),
            creditor,
            currency,
            made: TURN - 9,
            taken_over: Some(TURN - 5),
            before_successor: false,
            outstanding,
        };
        let owed = &mut s.solo.table_mut().partnership.capital_debts;
        owed.push(debt);
    }
    s.settle();
    assert_eq!(partners.map(|partner| s.written_off(partner)), [45, 15]);
    assert!(s.owes_nothing());
}

#[test]
fn a_capital_claim_of_the_row_passes_to_its_estate() {
    let mut s = Case::new(0, 0);
    let creditor = s.group();
    s.owes(OwnUpkeep, 6, 30, creditor);
    let (row, currency) = (s.account(), s.solo.currency());
    let debt = CapitalDebt {
        debtor: Account::Merchant(1),
        creditor: row,
        currency,
        made: TURN - 9,
        taken_over: Some(TURN - 1),
        before_successor: false,
        outstanding: 20,
    };
    let owed = &mut s.solo.table_mut().partnership.capital_debts;
    owed.push(debt);
    s.solo.world_mut().get_mut::<AgentTable>().cash[1] = 1000;
    s.settle();
    s.next_week();
    s.solo.collect();
    let kinds = s.records().iter().filter(|entry| entry.amount == 20);
    let kinds: Vec<_> = kinds.map(|entry| entry.kind).collect();
    assert_eq!(kinds, [TransferKind::PartnerDistribution]);
    s.pay_estates();
    assert_eq!(s.cash(creditor), 20);
    assert!(s.estate().is_none(), "nothing is left to collect");
}

#[test]
fn a_guarantor_pays_the_holder_and_takes_its_place() {
    let mut s = Case::new(0, 0);
    let holder = s.bill(10, 40);
    let guarantor = s.world().get::<PrivateBanks>().trade[0];
    let world = s.solo.world_mut();
    world.get_mut::<BillRoom>().secured[0].guarantor = guarantor;
    set_group_cash(s.solo.ctx(), guarantor, 40);
    let bank = Account::Group(guarantor);
    let world = s.solo.world_mut();
    crate::agents::private_banks::guarantee::set_aside(world, guarantor, bank, 40, 0);
    s.settle();
    let claim = &s.estate().expect("a claim").batches[0].claims[0];
    assert_eq!((s.cash(holder), claim.creditor), (40, bank));
    assert_eq!((claim.open, claim.liens[0].units), (40, 10));
    assert_eq!((s.written_off(bank), s.written_off(holder)), (40, 0));
}

#[test]
fn a_recovery_for_a_gone_creditor_reaches_its_successor() {
    let mut s = Case::new(0, 0);
    let gone = s.solo.households();
    s.owes(OwnUpkeep, 6, 30, gone);
    s.cargo(4);
    s.settle();
    // The households of the node now keep their coins with those of another.
    let Account::Households(node) = gone else {
        unreachable!()
    };
    let successor = Account::Households(node + 1);
    let world = s.solo.world_mut();
    world.join_households(node, node + 1);
    assert_eq!(gone.canonical(world), successor);
    let before = s.cash(successor);
    s.sell(4, 5);
    s.pay_estates();
    assert_eq!(s.cash(successor) - before, 20);
}

#[test]
fn an_employed_row_is_never_listed() {
    let mut s = Case::new(0, 0);
    let creditor = s.solo.households();
    s.owes(DebtKind::Tax, 30, 10, creditor);
    assert!(s.solo.is_bankrupt());
    let employment = Employment {
        employer: s.solo.owner,
        pre_hire_group: None,
    };
    let table = s.solo.table_mut();
    table.intermediation.employment.insert(0, employment);
    assert!(list_bankrupts(s.solo.ctx()).is_empty());
}

#[test]
fn a_player_owned_row_goes_bankrupt_by_the_same_rule() {
    let mut s = Case::new(0, 0);
    s.solo.world_mut().get_mut::<AgentTable>().owner[0] = OWNER_PLAYER;
    let creditor = s.solo.households();
    s.owes(OwnUpkeep, 6, 10, creditor);
    assert!(s.solo.is_bankrupt());
    s.settle();
    assert!(s.owes_nothing());
}

/// The debts of a week are paid by rank, not by age.
#[test]
fn an_older_junior_debt_waits_for_a_senior_one() {
    let mut s = Case::new(15, 0);
    let [wages, upkeep] = [s.group(), s.group()];
    s.owes(OwnUpkeep, 9, 10, upkeep);
    s.owes(DebtKind::Wage, 2, 10, wages);
    let debts: &[Debt] = &s.world().get::<ContractTable>().intermediation.debts;
    assert!(debts.len() >= 2);
    s.settle();
    assert_eq!((s.cash(wages), s.cash(upkeep)), (10, 5));
}

/// Own lots where the row stands are offered with their charges; a second row finds its own.
#[test]
fn free_shelf_lots_are_offered_to_the_dealer() {
    let mut s = Case::of(
        Solo::with(0, |config| {
            config.market_commission_permille = 100;
            config.market_storage_permille_per_week = 0;
        }),
        1000,
    );
    let (cell, row) = (s.cell, s.account());
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, row, 10));
    let creditor = s.group();
    s.owes(OwnUpkeep, 6, 500, creditor);
    s.settle();
    assert_eq!(s.cash(creditor), 90);
    let markets = s.world().get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, Account::Group(s.dealer)), 10);
}

/// The storage fee of the first pledged unit refills the dealer, who could then buy more of them.
#[test]
fn a_pledged_lot_is_not_sold_as_a_free_one() {
    for units in [2, 5] {
        let price = i64::from(
            (1..)
                .find(|&p| i64::from(dealer_offer(p, 0)) == BID)
                .unwrap(),
        );
        let fee = (BID * 1000 + 1) / (i64::from(units) * price) + 1;
        let mut s = Case::of(
            Solo::with(0, |config| {
                config.market_commission_permille = 0;
                config.market_storage_permille_per_week = fee as i32;
            }),
            BID,
        );
        let holder = s.bill(units, 40);
        let (dealer, account, cell) = (Account::Group(s.dealer), s.account(), s.cell);
        let markets = s.solo.world_mut().get_mut::<MarketStore>();
        let operator = |_, _| Some(dealer);
        markets.assess_storage_week(TURN, operator).unwrap();
        assert_eq!(markets.storage_owed(cell, account), BID);
        let upkeep = s.group();
        s.owes(OwnUpkeep, 6, 500, upkeep);
        s.settle();
        assert_eq!((s.cash(holder), s.cash(upkeep)), (0, 0), "{units}");
        assert_eq!(s.cash(dealer), BID, "it could buy another unit");
        let claims = &s.estate().expect("a pledged lot").batches[0].claims;
        let secured = claims.iter().find(|claim| claim.creditor == holder);
        assert_eq!(secured.unwrap().liens[0].units, units - 1);
        s.sell(units, 50); // one of them the dealer's
        s.pay_estates();
        let price = 50 * i64::from(units - 1);
        assert_eq!((s.cash(holder), s.cash(upkeep)), (40, price - 40));
    }
}

/// A loan lent from a time deposit: the price of its cargo reaches the depositor's bank coins or,
/// after the loss, the depositor, and never the bank's capital.
#[test]
fn a_pledge_sold_for_a_loan_from_time_deposits_pays_the_depositors() {
    let mut s = Case::new(0, 2 * BID);
    let home = s.solo.home;
    let services = &s.solo.sim.context().services;
    let nation = services
        .get::<NodeBanks>()
        .nation_of(services.get::<NodeTable>(), home);
    let config = services.database.config.clone();
    let lender = lenders_of(s.world().get::<PrivateBanks>(), nation)[0];
    let bank = lender.group().expect("a private bank");
    let (saver, spent_at) = (s.group(), s.group());
    let Account::Group(group) = saver else {
        unreachable!()
    };
    set_group_cash(s.solo.ctx(), group, 100);
    let (row, account) = (s.solo.row, s.account());
    let world = s.solo.world_mut();
    let term = config.bank_term_weeks.iter().copied().max().unwrap();
    assert_eq!(open_deposit(world, &config, saver, bank, term, 100), 100);
    let owed = pay_out_loan(world, &config, lender, account, (100, 0), Some(TURN + 1));
    assert_eq!((owed.balance, owed.capital_part), (100, 0));
    crate::stats::transfer(world, account, spent_at, 100, TransferKind::Purchase);
    let loans = world.get_mut::<NpcLoanTable>();
    loans.add(merchant_borrower(row), lender.0, 100, 10);
    *loans.capital_part.last_mut().unwrap() = 0;
    let capital = s.cash(Account::Group(bank));
    let sound = |s: &Case| {
        let buckets = s.world().get::<TermBuckets>();
        let own = (0..buckets.count()).filter(|&at| buckets.bank[at] == bank);
        let due: i64 = own.map(|at| buckets.idle[at] + buckets.interest[at]).sum();
        assert_eq!(buckets.coins[bank as usize], due, "full reserve");
        assert_eq!(s.cash(Account::Group(bank)), capital);
        due
    };
    assert_eq!(sound(&s), 0);

    s.cargo(6);
    s.settle();
    assert_eq!(sound(&s), 20, "two units to the dealer");
    s.sell(6, 5); // two of them the dealer's
    s.pay_estates();
    assert_eq!((sound(&s), s.cash(saver)), (20, 20));
}

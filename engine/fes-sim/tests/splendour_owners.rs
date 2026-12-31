//! The owner of a private firm spends what lies idle to be seen (splendour design SR4, SB1, SB2;
//! plan S-k, S-l).
use crate::common::companies::STANDINGS;
use crate::common::metals::{move_coins, set_turn};
use crate::common::splendour::{Show, QUARTER_END};
use crate::common::{
    assert_conserved, assert_saved_and_loaded, build_sample, coin_gap, set_owner_offer,
};
use crate::houses_consume::{House, NECESSITY, SEMI};
use fes_core::QualityGrade::{Best, High};
use fes_core::WorldLevel;
use fes_data::config::SplendourRules;
use fes_sim::agents::bank_npc::merchant_borrower;
use fes_sim::agents::groups::{
    KIND_CARRIER, KIND_CLOSED_COMPANY, KIND_COMPANY, KIND_COMPANY_ESTATE, KIND_GUILD,
    KIND_PRIVATE_ENTERPRISE, KIND_STATE_ENTERPRISE, KIND_TRADING_COMPANY,
};
use fes_sim::agents::intermediation::tax_books::accrue_week;
use fes_sim::agents::splendour::owners::{may_show, owner_budget, OwnerSystem};
use fes_sim::agents::splendour::{Host, Splendour, CALM};
use fes_sim::agents::{
    AgentTable, BondTable, ContractTable, FacilityTable, GroupTable, NpcLoanTable,
};
use fes_sim::economy::{HouseholdState, MarketStore};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::companies::stand;
use fes_sim::testing::company_tax::company;
use fes_sim::testing::run_alone;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;
use TransferKind::{Dividend, OwnerConsumption, Purchase, ShareIssue, Wage};

const LOUD: i32 = 1_500;
const PLATE: &str = "argen_plate";
/// Of a purse of 10,000 beside a year of 2,000: a twentieth of the rest.
const PURSE: i64 = 10_000;
const YEAR: i64 = 2_000;
const BUDGET: i64 = 400;

/// A private firm seated in a city, on whose market nothing lies but what a test lays down.
struct Firm {
    at: House,
    group: i32,
}

impl Firm {
    fn new() -> Self {
        Self::of(KIND_COMPANY, false)
    }

    /// It has closed a year and is rich. The quarter that runs does not count.
    fn of(kind: u8, is_player: bool) -> Self {
        let mut at = House::at(WorldLevel::City);
        let groups = at.sim.context_mut().world.get_mut::<GroupTable>();
        let group = groups.add(kind, at.market as i32, -1, 0, is_player);
        let mut firm = Self { at, group };
        firm.closed_year(YEAR);
        firm.fill(PURSE);
        firm
    }

    fn books(&mut self) -> &mut Splendour {
        self.at.sim.context_mut().world.get_mut::<Splendour>()
    }

    fn closed_year(&mut self, costs: i64) {
        let row = self.group as usize;
        let books = self.books();
        books.costs.resize(row + 1, [0; 5]);
        books.closed.resize(row + 1, 0);
        (books.costs[row], books.closed[row]) = ([PURSE, costs, 0, 0, 0], 4);
    }

    fn fill(&mut self, coins: i64) {
        let more = coins - self.cash();
        let nodes = self.at.sim.context().services.get::<NodeTable>();
        let land = nodes.continent[self.at.market];
        let places = &self.at.sim.world().get::<FacilityTable>().node;
        let near = places
            .iter()
            .position(|&n| nodes.continent[n as usize] == land);
        let account = self.account();
        move_coins(&mut self.at.sim, account, near.unwrap(), more);
    }

    fn account(&self) -> Account {
        Account::Group(self.group)
    }

    fn cash(&self) -> i64 {
        self.at.sim.world().get::<GroupTable>().cash[self.group as usize]
    }

    fn sees(&self) -> bool {
        may_show(self.at.sim.world(), self.group)
    }

    fn week(&mut self, turn: i32) {
        set_turn(&mut self.at.sim, turn);
        run_alone(&mut OwnerSystem, self.at.sim.context_mut()).unwrap();
    }

    /// The week in which it shows.
    fn its_week(&mut self) {
        self.week(52 + self.group % 13);
    }

    fn shown(&self) -> i64 {
        let records = self.at.sim.world().journal.records().iter();
        let own = records.filter(|r| r.payer == self.account() && r.kind == OwnerConsumption);
        own.map(|r| r.amount).sum()
    }
}

#[test]
fn five_percent_of_what_is_spare_times_the_pace() {
    let rules = SplendourRules::default();
    let of = |cash, year, pace| owner_budget(cash, year, pace, &rules);
    assert_eq!(of(PURSE, YEAR, CALM), BUDGET);
    assert_eq!(of(PURSE, YEAR, LOUD), 600);
    assert_eq!(of(PURSE, PURSE, CALM), 0);
    assert_eq!(of(0, 0, CALM), 0);
    assert_eq!(of(YEAR, PURSE, CALM), 0, "poorer than its year");
    assert_eq!(of(-5, 0, CALM), 0);
    let whole = SplendourRules {
        owner_permille: 1_000,
        ..rules
    };
    assert_eq!(owner_budget(i64::MAX, 0, 2 * CALM, &whole), i64::MAX);
}

#[test]
fn nobody_races_in_the_first_year() {
    let mut show = Show::new();
    let node = show.at(crate::common::land::MIDDLE);
    let firm = |show: &mut Show| {
        let groups = show.world().get_mut::<GroupTable>();
        groups.add(KIND_COMPANY, node, -1, 0, false)
    };
    let old = firm(&mut show);
    for _ in 0..3 {
        show.close();
        assert!(!may_show(show.world(), old));
    }
    let young = firm(&mut show);
    show.close();
    let sees = [old, young].map(|group| may_show(show.world(), group));
    assert_eq!(sees, [true, false]);
}

#[test]
fn a_founded_company_shows_while_it_is_open_and_pays_in_time() {
    let mut show = Show::new();
    let node = show.at(crate::common::land::MIDDLE);
    let groups = show.world().get_mut::<GroupTable>();
    let company = groups.add(KIND_COMPANY, node, -1, 0, false);
    for _ in 0..4 {
        show.close();
    }
    let sees = STANDINGS.map(|standing| {
        stand(show.world(), company, standing);
        may_show(show.world(), company)
    });
    assert_eq!(sees, [true, false, false, false]);
}

/// A firm with a workshop and a merchant of its own, in a land where no system runs.
struct Business {
    show: Show,
    group: i32,
    shop: Account,
    merchant: Account,
}

impl Business {
    fn new() -> Self {
        // Without the levy on what the merchant has to spare.
        let mut show = Show::with(&["labor.merchant_wage_permille,0"]);
        let world = show.world();
        let node = world.get::<FacilityTable>().node[0];
        let group = world
            .get_mut::<GroupTable>()
            .add(KIND_COMPANY, node, -1, 0, false);
        world.get_mut::<FacilityTable>().group[0] = group;
        world.get_mut::<AgentTable>().group[0] = group;
        let (shop, merchant) = (Account::Facility(0), Account::Merchant(0));
        let mut own = Self {
            show,
            group,
            shop,
            merchant,
        };
        for account in [Account::Group(group), shop, merchant] {
            transfer(
                own.show.world(),
                Account::Genesis,
                account,
                10_000,
                TransferKind::Seeding,
            );
        }
        own
    }

    fn pays(&mut self, from: Account, to: Account, coins: i64, kind: TransferKind) {
        assert_eq!(transfer(self.show.world(), from, to, coins, kind), coins);
    }

    fn costs(&self) -> [i64; 5] {
        self.show.sim.world().get::<Splendour>().costs[self.group as usize]
    }
}

#[test]
fn only_running_costs_make_the_year() {
    let mut own = Business::new();
    let (firm, homes) = (Account::Group(own.group), Account::Households(0));
    set_turn(&mut own.show.sim, QUARTER_END);
    own.pays(firm, homes, 100, Wage);
    own.pays(firm, homes, 500, Dividend);
    own.pays(firm, homes, 300, ShareIssue);
    own.pays(firm, homes, 50, OwnerConsumption);
    own.pays(firm, own.shop, 70, Purchase);
    own.show.step(1);
    assert_eq!(own.costs(), [0, 100, 0, 0, 0], "the quarter is over");

    // Its workshop and its merchant spend for it.
    own.pays(own.shop, homes, 10, Wage);
    own.pays(own.merchant, homes, 20, TransferKind::RoadToll);
    own.pays(homes, own.shop, 40, Purchase);
    own.show.step(1);
    assert_eq!(own.costs(), [30, 100, 0, 0, 0]);
}

#[test]
fn a_firm_in_arrears_buys_nothing() {
    let mut firm = Firm::new();
    let city = firm.at.market as i32;
    let world = &mut firm.at.sim.context_mut().world;
    world.get_mut::<FacilityTable>().group[0] = firm.group;
    world.get_mut::<AgentTable>().group[0] = firm.group;
    let merchant = merchant_borrower(0);
    for borrower in [0, merchant] {
        let loans = firm.at.sim.context_mut().world.get_mut::<NpcLoanTable>();
        loans.add(borrower, city, 100, 10);
        assert!(firm.sees(), "it pays in time");
        let last = firm.at.sim.context_mut().world.get_mut::<NpcLoanTable>();
        *last.overdue_weeks.last_mut().unwrap() = 1;
        assert!(!firm.sees());
        firm.at.one(SEMI, 10, 900);
        firm.its_week();
        assert_eq!(firm.shown(), 0);
        let loans = firm.at.sim.context_mut().world.get_mut::<NpcLoanTable>();
        loans.write_off(borrower);
        assert!(firm.sees());
    }
    let bonds = firm.at.sim.context_mut().world.get_mut::<BondTable>();
    bonds.add(firm.group, city, 100);
    assert!(firm.sees());
    let bonds = firm.at.sim.context_mut().world.get_mut::<BondTable>();
    *bonds.behind_weeks.last_mut().unwrap() = 1;
    assert!(!firm.sees());
}

#[test]
fn it_buys_at_its_seat_once_a_quarter() {
    let mut firm = Firm::new();
    firm.at.one(SEMI, 10, 900);
    let mut weeks = Vec::new();
    for turn in 52..65 {
        let had = firm.shown();
        firm.week(turn);
        if firm.shown() > had {
            weeks.push(turn % 13);
        }
    }
    assert_eq!(weeks, [firm.group % 13]);
    assert_eq!((firm.shown(), firm.cash()), (BUDGET, PURSE - BUDGET));
    assert_eq!(firm.at.left(SEMI)[3], 900 - 40);
    let shown = firm.at.sim.world().get::<Splendour>();
    assert!(shown.row(Host::Owner(firm.group)).used > 0);
}

#[test]
fn its_pace_adds_to_what_it_spends() {
    let mut firm = Firm::new();
    let host = Host::Owner(firm.group);
    firm.books().row_mut(host).pace = LOUD;
    firm.at.offer(SEMI, [(10, 9), (10, 9), (10, 9), (10, 50)]);
    firm.its_week();
    assert_eq!(firm.shown(), 590, "all of the best and the high");
    assert_eq!(firm.at.left(SEMI), [9, 9, 0, 0]);
    assert_eq!(firm.at.bids(SEMI), [0, 0, 0, 1]);
}

#[test]
fn it_buys_no_treasure_and_no_bread_in_a_short_place() {
    for (met, bought) in [(899, 0), (1_000, BUDGET)] {
        let mut firm = Firm::new();
        let place = firm.at.market;
        let people = firm.at.sim.context_mut().world.get_mut::<HouseholdState>();
        people.necessity_wanted[place] = 1_000;
        people.necessity_met[place] = met;
        firm.at.one(PLATE, 10, 900);
        firm.at.one(NECESSITY, 10, 900);
        firm.its_week();
        assert_eq!(firm.shown(), bought);
        assert_eq!(firm.at.left(PLATE)[3], 900);
        assert_eq!(firm.at.bids(PLATE), [0; 4]);
    }
}

/// The coins would come back to it, and the books would show no sale (S-l).
#[test]
fn its_own_shelf_is_no_show() {
    let mut firm = Firm::new();
    let (city, cell) = (firm.at.market, firm.at.cell(SEMI, Best));
    firm.at.one(SEMI, 10, 0);
    let world = &mut firm.at.sim.context_mut().world;
    let facilities = world.get_mut::<FacilityTable>();
    let shop = facilities.node.iter().position(|&n| n as usize == city);
    let shop = shop.expect("a workshop in the city");
    facilities.group[shop] = firm.group;
    let markets = world.get_mut::<MarketStore>();
    set_owner_offer(markets, cell, Account::Facility(shop as i32), 900);
    firm.its_week();
    assert_eq!((firm.shown(), firm.at.left(SEMI)[3]), (0, 900));
}

#[test]
fn the_players_company_never_buys_by_itself() {
    for (is_player, shown) in [(true, 0), (false, BUDGET)] {
        let mut firm = Firm::of(KIND_COMPANY, is_player);
        firm.at.one(SEMI, 10, 900);
        firm.its_week();
        assert_eq!((firm.sees(), firm.shown()), (!is_player, shown));
    }
}

#[test]
fn an_estate_and_a_closed_company_buy_nothing() {
    let shows = |kind| {
        let mut firm = Firm::of(kind, false);
        firm.at.one(SEMI, 10, 900);
        firm.its_week();
        firm.shown()
    };
    for kind in [
        KIND_COMPANY,
        KIND_PRIVATE_ENTERPRISE,
        KIND_TRADING_COMPANY,
        KIND_CARRIER,
    ] {
        assert_eq!(shows(kind), BUDGET);
    }
    for kind in [
        KIND_COMPANY_ESTATE,
        KIND_CLOSED_COMPANY,
        KIND_GUILD,
        KIND_STATE_ENTERPRISE,
    ] {
        assert_eq!(shows(kind), 0);
    }
}

/// The same week with and without the show: a sale for the seller, nothing in the owner's books.
#[test]
fn the_company_tax_stays_the_same() {
    let week = |units| {
        let mut firm = Firm::new();
        let city = firm.at.market as i32;
        let turn = 52;
        set_turn(&mut firm.at.sim, turn);
        let ctx = firm.at.sim.context_mut();
        let [owner, seller] = [city; 2].map(|node| company(ctx, node));
        firm.group = owner;
        firm.closed_year(YEAR);
        firm.fill(PURSE);
        firm.at.one(SEMI, 10, 0);
        let cell = firm.at.cell(SEMI, Best);
        let markets = firm.at.sim.context_mut().world.get_mut::<MarketStore>();
        set_owner_offer(markets, cell, Account::Group(seller), units);
        firm.its_week();
        let shown = firm.shown();
        let ctx = firm.at.sim.context_mut();
        accrue_week(&mut ctx.world, ctx.services.get::<NodeTable>());
        let entries = ctx
            .world
            .get::<ContractTable>()
            .company_tax
            .accruals()
            .iter();
        let of = |group| {
            let own = entries
                .clone()
                .filter(move |e| e.actor == Account::Group(group));
            own.map(|e| (e.kind, e.amount)).collect::<Vec<_>>()
        };
        (shown, of(owner), of(seller).len())
    };
    let (quiet, loud) = (week(0), week(900));
    assert_eq!((quiet.0, loud.0), (0, BUDGET));
    assert_eq!(quiet.1, loud.1);
    assert_eq!((quiet.2, loud.2), (0, 1), "the seller's revenue");
}

#[test]
fn coins_are_conserved_over_a_quarter() {
    let mut sim = build_sample(&["world.sized_start,1"]);
    let gap = coin_gap(&sim);
    let groups = sim.world().get::<GroupTable>().count();
    let books = sim.context_mut().world.get_mut::<Splendour>();
    books.closed = vec![4; groups];
    let mut shown = 0;
    for week in 0..13 {
        sim.step().unwrap();
        assert_conserved(&sim, &format!("week {week}"));
        assert_eq!(coin_gap(&sim), gap);
        shown += own_shows(&sim, week);
    }
    assert!(shown > 0, "an owner bought something fine");
    assert_saved_and_loaded(&sim);
}

/// The goods owners used up in a week, all of them fine.
fn own_shows(sim: &Simulation, week: i32) -> usize {
    let journal = &sim.world().journal;
    let paid = journal.records().iter();
    let paid = paid.filter(|r| r.turn == week && r.kind == OwnerConsumption);
    for payment in paid.clone() {
        let mut goods = journal.goods().iter();
        let found = goods.find(|g| (g.turn, g.buyer) == (week, payment.payer));
        assert!(found.expect("goods for its coins").good % 4 >= High as i32);
    }
    paid.count()
}

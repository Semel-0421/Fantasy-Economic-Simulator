//! What each weekly pass does with a founded company that is open, behind, winding up or bankrupt
//! (founding design NC1, NC3, NC15, NC30).
use crate::common::companies::{add_workshop, families, merchants, plant, Plant, STANDINGS};
use crate::common::credibility::{add_player_bond, give_claim, records_since};
use crate::common::eras::{fund, mid, shelve};
use crate::common::metals::set_turn;
use crate::common::{bank_kit, build_sample, coin_gap, on_own_account};
use crate::consignment_bills::{scene_with, Scene as Goods};
use crate::era_founding::Town;
use crate::facility_closing::Scene;
use fes_core::WorldLevel;
use fes_sim::agents::asset_prices::{
    households_holder, quote_shares_for_player, share_price, PLAYER_HOLDER,
};
use fes_sim::agents::bank_npc::merchant_borrower;
use fes_sim::agents::bond_desk::offers_of;
use fes_sim::agents::companies::CompanyState::{Bankrupt, Open};
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::{HABIT_CUSTOMARY, KIND_COMPANY, KIND_GUILD};
use fes_sim::agents::intermediation::{Debt, DebtKind, Employment};
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::merchant_membership::MerchantMembershipSystem;
use fes_sim::agents::policy_system::PolicySystem;
use fes_sim::agents::production::bankruptcy::go_bankrupt;
use fes_sim::agents::strategic_subsidy::StrategicSubsidySystem;
use fes_sim::agents::subsidies::SubsidySystem;
use fes_sim::agents::{
    AgentTable, BankState, BillRoom, BondTable, ContractTable, FacilityTable, GroupTable,
    NpcLoanTable, PolicyState, ShareTable,
};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::national_credibility::entrusts_at;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::stand;
use fes_sim::testing::run_alone;
use fes_sim::world::{node_currency, NodeBanks, NodeTable};
use fes_sim::{Simulation, System, WorldState};

/// More than any reserve a group keeps.
const RICH: i64 = 100_000_000;
const OWED: i64 = 10_000;
/// So far under zero that a week's sales leave nothing to pay with.
const NO_CASH: i64 = -10_000_000;

/// Four companies in the town of a family that stand as `STANDINGS` says, each with a workshop
/// without coins and otherwise the same.
struct Four {
    sim: Simulation,
    groups: [i32; 4],
    shops: [usize; 4],
    seat: i32,
}

impl Four {
    /// Each with `coins`.
    fn with(coins: i64) -> Self {
        Self::on(&[], coins)
    }

    fn on(lines: &[&str], coins: i64) -> Self {
        let mut sim = build_sample(lines);
        let family = families(&sim).next().expect("a family");
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let (mut groups, mut shops) = ([0; 4], [0; 4]);
        for (at, standing) in STANDINGS.into_iter().enumerate() {
            let group = plant(&mut sim, seat, Plant::default());
            shops[at] = add_workshop(&mut sim, seat, group, "mill");
            fund(&mut sim, group as usize, coins);
            stand(&mut sim.context_mut().world, group, standing);
            groups[at] = group;
        }
        Self {
            sim,
            groups,
            shops,
            seat,
        }
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn table<T: fes_sim::Component>(&self) -> &T {
        self.sim.world().get()
    }

    fn cash(&self) -> [i64; 4] {
        let groups = self.table::<GroupTable>();
        self.groups.map(|group| groups.cash[group as usize])
    }

    fn shop_cash(&self) -> [i64; 4] {
        let shops = self.table::<FacilityTable>();
        self.shops.map(|shop| shops.cash[shop])
    }

    fn fill_shops(&mut self, coins: i64) {
        let shops = self.shops;
        let table = self.world().get_mut::<FacilityTable>();
        for shop in shops {
            table.cash[shop] = coins;
        }
    }

    /// Which workshops a bank has taken.
    fn seized(&self) -> [bool; 4] {
        let shops = self.table::<FacilityTable>();
        self.shops.map(|shop| shops.owner[shop] == OWNER_BANK)
    }

    fn nation(&self) -> i32 {
        let services = &self.sim.context().services;
        let nodes = services.get::<NodeTable>();
        services.get::<NodeBanks>().nation_of(nodes, self.seat)
    }

    fn currency(&self) -> i32 {
        node_currency(self.sim.context().services.get(), self.seat)
    }

    /// Each owes the player a bond that was not served for as long as a company may.
    fn owe_bonds(&mut self) -> i32 {
        let weeks = self
            .sim
            .context()
            .services
            .database
            .config
            .company_default_weeks;
        for group in self.groups {
            let row = add_player_bond(&mut self.sim, group, OWED);
            self.world().get_mut::<BondTable>().behind_weeks[row] = weeks;
        }
        weeks
    }

    /// Principal, interest and weeks behind of the bond of each.
    fn bonds(&self) -> [Option<(i64, i64, i32)>; 4] {
        let bonds = self.table::<BondTable>();
        self.groups.map(|group| {
            let row = bonds.issuer.iter().position(|&issuer| issuer == group)?;
            Some((
                bonds.face[row],
                bonds.interest[row],
                bonds.behind_weeks[row],
            ))
        })
    }

    /// Each has a merchant in its pay, without coins; their rows.
    fn hire(&mut self) -> [i32; 4] {
        let free = |&row: &i32| on_own_account(self.sim.world(), row as usize);
        let nodes = self.sim.context().services.get::<NodeTable>();
        let home = &self.table::<AgentTable>().home;
        let here = |&row: &i32| node_currency(nodes, home[row as usize]) == self.currency();
        let mut rows = merchants(&self.sim).filter(free).filter(here);
        let hired = self.groups.map(|_| rows.next().expect("a merchant"));
        drop(rows);
        for (row, group) in hired.into_iter().zip(self.groups) {
            let agents = self.world().get_mut::<AgentTable>();
            (agents.group[row as usize], agents.cash[row as usize]) = (group, 0);
            let employment = Employment {
                employer: group,
                pre_hire_group: None,
            };
            let table = self.world().get_mut::<ContractTable>();
            table.intermediation.employment.insert(row, employment);
        }
        hired
    }

    /// What each owes of a kind.
    fn owes(&self, kind: DebtKind) -> [i64; 4] {
        let debts = &self.table::<ContractTable>().intermediation.debts;
        self.groups.map(|group| {
            let own = |debt: &&Debt| (debt.debtor, debt.kind) == (Account::Group(group), kind);
            debts.iter().filter(own).map(|debt| debt.outstanding).sum()
        })
    }

    fn run(&mut self, system: &mut dyn System) {
        run_alone(system, self.sim.context_mut()).expect("a run");
    }

    fn step(&mut self) {
        self.sim.step().expect("a week");
    }

    /// Who paid something of `kind` this turn, from the company's own coins.
    fn paid(&self, kind: TransferKind) -> [bool; 4] {
        let records = records_since(&self.sim, 0);
        let pays = |payer| records.iter().any(|r| r.0 == payer && r.3 == kind);
        self.groups.map(|group| pays(Account::Group(group)))
    }
}

#[test]
fn a_bankrupt_company_with_bonds_does_not_hold_up_the_week() {
    for coins in [0, RICH] {
        let mut four = Four::with(coins);
        let weeks = four.owe_bonds();
        four.run(&mut CreditSystem::default());
        let [served @ .., bankrupt] = four.bonds();
        assert_eq!(bankrupt, Some((OWED, 0, weeks)));
        for bond in served {
            let (face, interest, behind) = bond.expect("no bond is written off");
            if coins == 0 {
                assert_eq!((face, behind), (OWED, weeks + 1));
                assert!(interest > 0);
            } else {
                assert!(face < OWED);
                assert_eq!((interest, behind), (0, 0));
            }
        }
    }
}

#[test]
fn a_company_without_an_entry_is_written_off_as_before() {
    let mut four = Four::with(0);
    let weeks = four.owe_bonds();
    let seat = four.seat;
    let groups = four.world().get_mut::<GroupTable>();
    let plain = groups.add(KIND_COMPANY, seat, -1, 0, false);
    let row = add_player_bond(&mut four.sim, plain, OWED);
    four.world().get_mut::<BondTable>().behind_weeks[row] = weeks;
    four.run(&mut CreditSystem::default());
    assert!(!four.table::<BondTable>().issuer.contains(&plain));
    assert!(four.bonds().iter().all(Option::is_some));
}

#[test]
fn no_claim_on_a_bankrupt_company_is_paid_or_grows() {
    let kinds = [DebtKind::Tax, DebtKind::Wage, DebtKind::Toll];
    let owing = |coins| {
        let mut four = Four::with(coins);
        four.owe_bonds();
        let (state, homes) = (
            Account::BankReserve(four.nation()),
            Account::Households(four.seat),
        );
        let currency = four.currency();
        let groups = four.groups;
        let table = four.world().get_mut::<ContractTable>();
        for (group, kind) in groups.into_iter().flat_map(|g| kinds.map(|kind| (g, kind))) {
            table.intermediation.debts.push(Debt {
                debtor: Account::Group(group),
                creditor: if kind == DebtKind::Wage { homes } else { state },
                currency,
                kind,
                accrual_turn: -1,
                row: None,
                outstanding: OWED,
            });
        }
        let before = (four.bonds()[3], four.cash()[3]);
        four.step();
        assert_eq!((four.bonds()[3], four.cash()[3]), before);
        kinds.map(|kind| four.owes(kind))
    };
    for [paid @ .., bankrupt] in owing(RICH) {
        assert_eq!(paid, [0; 3]);
        assert_eq!(bankrupt, OWED);
    }
    for [grown @ .., bankrupt] in owing(0) {
        assert!(grown.iter().all(|&owed| owed > OWED), "{grown:?}");
        assert_eq!(bankrupt, OWED);
    }
}

#[test]
fn a_wage_worked_for_a_bankrupt_company_is_a_debt() {
    let mut four = Four::with(RICH);
    let hired = four.hire();
    let before = four.cash()[3];
    for week in 1..=2 {
        four.step();
        let wage = four
            .sim
            .context()
            .services
            .database
            .config
            .labor_weekly_wage;
        let [paid @ .., owed] = four.owes(DebtKind::Wage);
        assert_eq!(paid, [0; 3]);
        assert_eq!(owed, week * wage);
    }
    let costs = [
        TransferKind::WeeklyWage,
        TransferKind::InternalFunding,
        TransferKind::Upkeep,
    ];
    assert!(costs.iter().all(|&kind| !four.paid(kind)[3]));
    assert_eq!(four.cash()[3], before, "nothing for merchant {}", hired[3]);
}

#[test]
fn a_waiting_facility_pays_no_dividend_and_is_not_seized_or_closed() {
    let mut four = Four::with(0);
    four.fill_shops(RICH);
    crate::company_bankruptcy::hold_title(&mut four.sim, four.shops[3]);
    four.step();
    assert!(!four.seized()[3]);
    let got = four.cash().map(|coins| coins > 0);
    assert_eq!(got, [true, true, true, false], "a dividend");
    assert_eq!(
        four.paid(TransferKind::Dividend),
        [true, false, false, false]
    );

    // Even without an open title, the ordinary bankruptcy pass must leave it alone.
    let mut four = Four::with(0);
    four.fill_shops(0);
    for shop in four.shops {
        go_bankrupt(four.sim.context_mut(), shop);
    }
    assert_eq!(four.seized(), [true, true, true, false]);

    let mut scene = Scene::new();
    let group = scene.group;
    stand(&mut scene.sim.context_mut().world, group, (Bankrupt, false));
    scene.close();
    assert_eq!(scene.level(), 1);
}

#[test]
fn a_lender_takes_neither_workshop_nor_claim_of_a_bankrupt_company() {
    for claim in [0, 500] {
        let mut four = Four::with(claim);
        let nation = four.nation();
        let grace = four.sim.context().services.database.config.loan_grace_weeks;
        four.world()
            .get_mut::<Credibility>()
            .custody_share
            .fill(1_000);
        four.fill_shops(NO_CASH);
        for (group, shop) in four.groups.into_iter().zip(four.shops) {
            if claim > 0 {
                give_claim(&mut four.sim, group as usize, nation as usize, claim);
            }
            let loans = four.world().get_mut::<NpcLoanTable>();
            loans.add(shop as i32, nation, 300, 300);
            let row = loans.count() - 1;
            loans.overdue_weeks[row] = grace + 5;
        }
        // The claims are of a week before the bankruptcy.
        set_turn(&mut four.sim, 1);
        // An open title leaves this facility to the end-of-week company pass once it is free.
        crate::company_bankruptcy::hold_title(&mut four.sim, four.shops[3]);
        four.step();
        let is_taken = claim == 0;
        assert_eq!(four.seized(), [is_taken, is_taken, is_taken, false]);
        let custody = Account::NationalCustody(nation);
        let records = records_since(&four.sim, 0);
        let set_off = records.iter().filter(|r| r.0 == custody);
        let set_off = set_off.filter(|r| r.3 == TransferKind::CollateralSeizure);
        assert_eq!(set_off.count(), if is_taken { 0 } else { 3 });
        let loans = four.table::<NpcLoanTable>();
        assert!(loans.find(four.shops[3] as i32).is_some());
        assert_eq!(four.cash()[3], claim, "its custody comes home whole");
    }
}

#[test]
fn the_loan_of_a_hired_merchant_takes_no_claim_of_a_bankrupt_company() {
    const CLAIM: i64 = 500;
    let mut four = Four::with(CLAIM);
    let nation = four.nation();
    let grace = four.sim.context().services.database.config.loan_grace_weeks;
    let shares = &mut four.world().get_mut::<Credibility>().custody_share;
    shares.fill(1_000);
    let hired = four.hire();
    for (group, row) in four.groups.into_iter().zip(hired) {
        give_claim(&mut four.sim, group as usize, nation as usize, CLAIM);
        let loans = four.world().get_mut::<NpcLoanTable>();
        loans.add(merchant_borrower(row), nation, 300, 300);
        let loan = loans.count() - 1;
        loans.overdue_weeks[loan] = grace + 5;
    }
    // The claims are of a week before the bankruptcy.
    set_turn(&mut four.sim, 1);
    four.step();
    let records = records_since(&four.sim, 0);
    let set_off = |r: &&(Account, Account, i64, TransferKind)| {
        r.0 == Account::NationalCustody(nation) && r.3 == TransferKind::CollateralSeizure
    };
    assert_eq!(records.iter().filter(set_off).count(), 3);
    assert_eq!(four.cash()[3], CLAIM, "its custody comes home whole");
}

#[test]
fn a_stopped_company_does_not_vote() {
    let ways: [fn(&mut Four); 3] = [
        |four| {
            let groups = four.groups;
            let table = four.world().get_mut::<GroupTable>();
            for group in groups {
                table.cash[group as usize] = RICH;
            }
        },
        |four| {
            let (groups, shops) = (four.groups, four.shops);
            let table = four.world().get_mut::<FacilityTable>();
            for (shop, group) in shops.into_iter().zip(groups) {
                table.group[shop] = group;
            }
        },
        |four| {
            four.hire();
        },
    ];
    for (way, speak) in ways.into_iter().enumerate() {
        let mut four = Four::with(0);
        let shops = four.shops;
        let table = four.world().get_mut::<FacilityTable>();
        for shop in shops {
            table.group[shop] = -1;
        }
        speak(&mut four);
        set_turn(&mut four.sim, 52);
        four.run(&mut PolicySystem);
        let heard = &four.table::<PolicyState>().last_group_influence;
        let heard = four.groups.map(|group| heard[group as usize] > 0);
        assert_eq!(heard, [true, true, false, false], "voice {way}");
    }
}

#[test]
fn a_company_behind_buys_deposits_entrusts_and_tops_up_nothing() {
    const ONLY_OPEN: [bool; 4] = [true, false, false, false];
    let mut four = Four::with(RICH);
    let (ctx, mut offers) = (four.sim.context(), BondOffers::default());
    let config = &ctx.services.database.config;
    offers_of(&mut offers, &ctx.world, config, ctx.turn());
    let offered = four.groups.map(|group| offers.groups[group as usize] > 0);
    assert_eq!(offered, ONLY_OPEN, "bonds and deposits");
    let entrusts = |group: i32| entrusts_at(&ctx.world, group as usize).is_some();
    assert_eq!(four.groups.map(entrusts), ONLY_OPEN, "custody");

    four.run(&mut CreditSystem::default());
    assert_eq!(four.shop_cash().map(|coins| coins > 0), ONLY_OPEN, "help");

    let groups = four.groups;
    let table = four.world().get_mut::<GroupTable>();
    for group in groups {
        table.aid_habit[group as usize] = HABIT_CUSTOMARY;
    }
    set_turn(&mut four.sim, 52);
    four.run(&mut PolicySystem);
    assert_eq!(four.paid(TransferKind::LobbyFee), ONLY_OPEN, "lobbying");
}

#[test]
fn households_take_all_shares_a_stopped_company_would_have_bought() {
    let mut four = Four::with(RICH);
    for shop in four.shops {
        let shares = four.world().get_mut::<ShareTable>();
        shares.add(shop as i32, PLAYER_HOLDER, 10);
    }
    let (ctx, mut offers) = (four.sim.context(), BondOffers::default());
    let sales = four.shops.map(|shop| {
        let sale = quote_shares_for_player(
            &ctx.world,
            &mut offers,
            bank_kit::refs(&four.sim),
            ctx.turn(),
            shop,
            10,
        );
        (sale.to_group, sale.to_households > 0)
    });
    assert_eq!(sales, [(10, false), (0, true), (0, true), (0, true)]);
}

#[test]
fn a_stopped_company_buys_back_no_shares_of_its_workshops() {
    let mut four = Four::with(0);
    let holder = households_holder(four.nation());
    for shop in four.shops {
        let shares = four.world().get_mut::<ShareTable>();
        shares.add(shop as i32, holder, 30);
        let coins = 100 * share_price(four.sim.world(), bank_kit::refs(&four.sim), shop);
        four.world().get_mut::<FacilityTable>().cash[shop] = coins + RICH;
    }
    bank_kit::desk(&mut four.sim, |desk| desk.buy_back_facilities());
    let shares = four.table::<ShareTable>();
    let bought = four.shops.map(|shop| shares.held(shop as i32, holder) < 30);
    assert_eq!(bought, [true, true, false, false]);
}

#[test]
fn the_state_gives_no_workshop_to_a_founded_company() {
    for is_founded in [false, true] {
        let mut town = Town::new(&["mill"]);
        town.ready_for("bakery", 0);
        let node = town.node;
        let groups = town.sim.context_mut().world.get_mut::<GroupTable>();
        let baker = groups.add(KIND_COMPANY, node, -1, 0, false);
        add_workshop(&mut town.sim, node, baker, "bakery");
        if is_founded {
            stand(&mut town.sim.context_mut().world, baker, (Open, false));
        }
        town.subsidise_bread();
        let new = town.run(&mut SubsidySystem::default());
        assert_eq!(new.len(), 1);
        assert_eq!(town.table().group[new[0]] == baker, !is_founded);
    }
}

#[test]
fn an_open_company_gets_the_strategic_subsidy_a_stopped_one_does_not() {
    let mut four = Four::on(&["state.strategic_subsidy_permille,500"], 0);
    let defs = &four.sim.context().services.database.facilities;
    let strategic = defs.iter().position(|def| def.strategic).expect("a type") as i32;
    let (shops, nation) = (four.shops, four.nation());
    let table = four.world().get_mut::<FacilityTable>();
    for shop in shops {
        table.def_index[shop] = strategic;
    }
    four.world().get_mut::<BankState>().reserve[nation as usize] += RICH;
    set_turn(&mut four.sim, 52);
    four.run(&mut StrategicSubsidySystem::default());
    let got = four.cash().map(|coins| coins > 0);
    assert_eq!(got, [true, true, false, false]);
}

#[test]
fn a_company_at_the_nation_node_is_no_association_and_no_investor_of_other_towns() {
    for is_founded in [false, true] {
        let mut sim = build_sample(&["merchants.join_permille,1000"]);
        let nodes = sim.context().services.get::<NodeTable>();
        let is_nation = |&node: &i32| nodes.level_of(node) == WorldLevel::Nation;
        let nation = (0..nodes.count() as i32).find(is_nation).expect("a nation");
        let world = &mut sim.context_mut().world;
        world.get_mut::<AgentTable>().association.fill(-1);
        let groups = world.get_mut::<GroupTable>();
        // No guild takes them.
        let guilds = groups.kind.iter_mut().filter(|kind| **kind == KIND_GUILD);
        guilds.for_each(|kind| *kind = KIND_COMPANY);
        groups.node.iter_mut().for_each(|node| *node = nation);
        let company = groups.add(KIND_COMPANY, nation, -1, 0, false);
        groups.cash.fill(0);
        groups.cash[company as usize] = RICH;
        if is_founded {
            stand(world, company, (Open, false));
        }
        set_turn(&mut sim, 52);
        run_alone(&mut MerchantMembershipSystem::default(), sim.context_mut()).unwrap();
        let joined = &sim.world().get::<AgentTable>().association;
        assert_eq!(joined.contains(&company), !is_founded, "an association");

        let mut town = Town::new(&["mill"]);
        town.ready_for("bakery", 0);
        let services = &town.sim.context().services;
        let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
        let nation = banks.nation_node(nodes, town.nation() as i32);
        let world = &mut town.sim.context_mut().world;
        let groups = world.get_mut::<GroupTable>();
        groups.cash.fill(0);
        let company = groups.add(KIND_COMPANY, nation, -1, RICH, false);
        if is_founded {
            stand(world, company, (Open, false));
        }
        let new = town.run(&mut InvestmentSystem::default());
        let by_it = new.iter().any(|&f| town.table().group[f] == company);
        assert_eq!(by_it, !is_founded, "an investor");
    }
}

/// NC32: it buys its inputs and pays its wages until it is sold.
#[test]
fn a_workshop_of_a_stopped_company_works_on() {
    let mut four = Four::with(0);
    four.fill_shops(RICH);
    // A titled lot keeps the workshop operating until the company can sell it.
    crate::company_bankruptcy::hold_title(&mut four.sim, four.shops[3]);
    let (seat, grain) = (four.seat as usize, mid(&four.sim, "grain"));
    shelve(&mut four.sim, seat, grain, 10_000);
    for _ in 0..3 {
        four.step();
    }
    let records = records_since(&four.sim, 0);
    for kind in [TransferKind::Purchase, TransferKind::Wage] {
        let pays = |shop| {
            let payer = Account::Facility(shop as i32);
            records.iter().any(|r| r.0 == payer && r.3 == kind)
        };
        assert_eq!(four.shops.map(pays), [true; 4], "{kind:?}");
    }
    let owner = &four.table::<FacilityTable>().owner;
    assert!(four.shops.iter().all(|&shop| owner[shop] == OWNER_NPC));
}

/// Neither its workshop nor a merchant in its pay takes a new loan on goods once it stops.
#[test]
fn only_an_open_company_draws_bills_on_its_goods() {
    for is_merchant in [false, true] {
        let draws = STANDINGS.map(|standing| {
            let Goods {
                mut sim,
                borrower: Account::Facility(shop),
                buyer,
                cell,
                ..
            } = scene_with(&["credit.bill_producers,1"], 20)
            else {
                unreachable!("a workshop's goods");
            };
            let seat = sim.world().get::<GroupTable>().node[buyer as usize];
            let company = plant(&mut sim, seat, Plant::default());
            let row = merchants(&sim).next().expect("a merchant");
            let world = &mut sim.context_mut().world;
            stand(world, company, standing);
            world.get_mut::<HouseholdCash>().desired.fill(100);
            let borrower = if is_merchant {
                let agents = world.get_mut::<AgentTable>();
                let own = (&mut agents.group, &mut agents.home, &mut agents.cash);
                (
                    own.0[row as usize],
                    own.1[row as usize],
                    own.2[row as usize],
                ) = (company, seat, -5);
                let goods = world.get_mut::<MarketStore>();
                assert!(goods.consign_owned(cell, Account::Merchant(row), 10));
                Account::Merchant(row)
            } else {
                let shops = world.get_mut::<FacilityTable>();
                (shops.group[shop as usize], shops.cash[shop as usize]) = (company, -5);
                Account::Facility(shop)
            };
            let coins = coin_gap(&sim);
            run_alone(&mut CreditSystem::default(), sim.context_mut()).expect("a run");
            assert_eq!(coin_gap(&sim), coins);
            let bills = &sim.world().get::<BillRoom>().secured;
            bills.iter().any(|bill| bill.borrower == borrower)
        });
        assert_eq!(draws, [true, true, false, false], "merchant: {is_merchant}");
    }
}

/// The workshop of a company that winds up is sold though there are coins; one of a bankrupt
/// company waits as it is.
#[test]
fn only_an_open_company_helps_its_workshop() {
    let mut four = Four::with(RICH);
    let coins = coin_gap(&four.sim);
    let before = (four.cash(), four.shop_cash());
    for shop in four.shops {
        go_bankrupt(four.sim.context_mut(), shop);
    }
    assert_eq!(coin_gap(&four.sim), coins);
    assert_eq!(four.seized(), [false, false, true, false]);
    let after = (four.cash(), four.shop_cash());
    for at in [0, 1] {
        let given = before.0[at] - after.0[at];
        assert!(given > 0);
        assert_eq!(after.1[at] - before.1[at], given);
    }
    for at in [2, 3] {
        assert_eq!((after.0[at], after.1[at]), (before.0[at], before.1[at]));
    }
}

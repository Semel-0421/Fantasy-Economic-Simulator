//! What a founded company keeps back, pays its owners and builds (founding design NC4, NC9, NC10).
use crate::common::companies::{add_workshop, families, plant, Plant, STANDINGS};
use crate::common::credibility::{add_player_bond, records_since};
use crate::common::eras::fund;
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, bank_kit, build_sample, coin_gap};
use fes_core::Fx;
use fes_sim::agents::asset_markets::AssetMarketSystem;
use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::bond_desk::offers_of;
use fes_sim::agents::companies::Member;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::credit_system::CreditSystem;
use fes_sim::agents::groups::{KIND_COMPANY, KIND_MERCHANT_ESTATE};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::intermediation::partnership::Liability::Limited;
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::production::upkeep::pass_on_dividends;
use fes_sim::agents::research::RoyaltyYear;
use fes_sim::agents::{
    AssetMarkets, BondTable, ContractTable, FacilityTable, GroupTable, ShareTable,
};
use fes_sim::economy::national_credibility::keep_level;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::{entry_mut, stand};
use fes_sim::testing::eras::book_royalties;
use fes_sim::testing::run_alone;
use fes_sim::world::{node_currency, NodeBanks, NodeTable};
use fes_sim::{Simulation, WorldState};

/// What a family starts with here, and an opening company.
const KEPT: i64 = 100_000;
const RESERVES: [&str; 3] = [
    "groups.private.start_cash,100000",
    "groups.company.start_cash,900000",
    "credit.bond_group_keep_times,2",
];

/// A founded company with `coins` and a workshop in the town of a family.
fn company(sim: &mut Simulation, coins: i64) -> (i32, usize) {
    let family = families(sim).next().expect("a family");
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let group = plant(sim, seat, Plant::default());
    fund(sim, group as usize, coins);
    let shop = add_workshop(sim, seat, group, "mill");
    (group, shop)
}

fn cash(sim: &Simulation, group: i32) -> i64 {
    sim.world().get::<GroupTable>().cash[group as usize]
}

/// At the cap only expansions pay. The richer family can expand at most once,
/// leaving any spare turns to the two companies seated here, in book order.
fn levels(limit: i32, family_owns: bool, first_behind: bool) -> [i32; 3] {
    use crate::era_founding::Town;
    use fes_sim::agents::facilities::OWNER_NPC;
    use std::sync::Arc;

    let mut town = Town::new(&["bakery"; 3]);
    town.ready_for("bakery", 0);
    let seat = town.node;
    let sim = &mut town.sim;
    let family = families(sim)
        .find(|&g| cash(sim, g) > 0)
        .expect("the town's rich investor");
    let companies = [(); 2].map(|_| plant(sim, seat, Plant::default()));
    for id in companies {
        fund(sim, id as usize, 100_000_000);
    }
    let ctx = sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.investment_projects_per_node = limit;
    config.investment_max_per_node = 3;
    config.facility_max_level = 2;
    config.facility_value.fill(100);
    config.facility_upkeep.fill(0);
    entry_mut(&mut ctx.world, companies[0]).behind = first_behind;
    let shops = ctx.world.get_mut::<FacilityTable>();
    let rows: Vec<_> = (0..shops.count()).filter(|&i| shops.level[i] > 0).collect();
    assert_eq!(rows.len(), 3);
    let owners = [
        if family_owns { family } else { -1 },
        companies[0],
        companies[1],
    ];
    for (&row, owner) in rows.iter().zip(owners) {
        shops.owner[row] = OWNER_NPC;
        shops.group[row] = owner;
    }
    assert!(town.run(&mut InvestmentSystem::default()).is_empty());
    [0, 1, 2].map(|i| town.table().level[rows[i]])
}

#[test]
fn a_founded_company_invests_though_a_richer_group_is_there() {
    assert_eq!(levels(1, false, false), [1, 2, 1]);
    assert_eq!(levels(1, false, true), [1, 1, 2]);
}

#[test]
fn the_place_carries_out_no_more_projects_than_its_limit() {
    assert_eq!(levels(1, true, false), [2, 1, 1]);
    assert_eq!(levels(2, true, false), [2, 2, 1]);
    assert_eq!(levels(3, true, false), [2, 2, 2]);
}

/// The level above which the group entrusts coins, and what it offers for bonds.
fn kept_and_offered(sim: &Simulation, group: i32) -> (i64, i64) {
    let (ctx, mut offers) = (sim.context(), BondOffers::default());
    let config = &ctx.services.database.config;
    offers_of(&mut offers, &ctx.world, config, ctx.turn());
    let kept = keep_level(&ctx.world, config, group as usize);
    (kept, offers.groups[group as usize])
}

#[test]
fn a_founded_company_keeps_the_start_cash_of_a_family() {
    let mut sim = build_sample(&RESERVES);
    let (group, _) = company(&mut sim, 2 * KEPT + 100_000);
    let part = sim.context().services.database.config.bond_buy_share;
    let offered = part.mul_int(100_000);
    assert!(offered > 0);
    assert_eq!(kept_and_offered(&sim, group), (2 * KEPT, offered));

    // One without an entry in the book counts as an opening company.
    let seat = sim.world().get::<GroupTable>().node[group as usize];
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let plain = groups.add(KIND_COMPANY, seat, -1, 0, false);
    fund(&mut sim, plain as usize, 2 * KEPT + 100_000);
    assert_eq!(kept_and_offered(&sim, plain), (1_800_000, 0));
}

#[test]
fn help_for_a_workshop_leaves_the_reserve_of_a_family() {
    let mut sim = build_sample(&RESERVES);
    let (group, shop) = company(&mut sim, KEPT + 7);
    sim.context_mut().world.get_mut::<FacilityTable>().cash[shop] = 0;
    let gap = coin_gap(&sim);
    run_alone(&mut CreditSystem::default(), sim.context_mut()).expect("a run");
    assert_eq!(cash(&sim, group), KEPT);
    assert!(sim.world().get::<FacilityTable>().cash[shop] >= 7);
    assert_eq!(coin_gap(&sim), gap);
}

#[test]
fn a_company_buys_back_shares_above_the_reserve_of_a_family() {
    for (coins, buys) in [(2 * KEPT, false), (9 * KEPT, true)] {
        let mut sim = build_sample(&RESERVES);
        let (group, shop) = company(&mut sim, coins);
        let seat = sim.world().get::<GroupTable>().node[group as usize];
        let refs = bank_kit::refs(&sim);
        let holder = households_holder(refs.banks.nation_of(refs.nodes, seat));
        let world = &mut sim.context_mut().world;
        world.get_mut::<ShareTable>().add(shop as i32, holder, 100);
        let premiums = &mut world.get_mut::<AssetMarkets>().premium;
        premiums.fill(Fx::from_permille(500).raw());
        let quarter_end = (0..13).find(|&turn| {
            set_turn(&mut sim, turn);
            sim.context().clock().is_quarter_end()
        });
        assert!(quarter_end.is_some());
        let gap = coin_gap(&sim);
        run_alone(&mut AssetMarketSystem::default(), sim.context_mut()).expect("a run");
        let left = sim.world().get::<ShareTable>().held(shop as i32, holder);
        assert_eq!(left < 100, buys, "{coins}");
        assert_eq!(cash(&sim, group) < coins, buys);
        assert!(cash(&sim, group) >= 2 * KEPT);
        assert_eq!(coin_gap(&sim), gap);
    }
}

#[test]
fn a_company_behind_or_stopped_keeps_nothing_back() {
    let mut sim = build_sample(&RESERVES);
    let (group, _) = company(&mut sim, KEPT);
    let kept = STANDINGS.map(|standing| {
        stand(&mut sim.context_mut().world, group, standing);
        kept_and_offered(&sim, group).0
    });
    assert_eq!(kept, [2 * KEPT, 0, 0, 0]);
}

/// What the owners of a founded company get of the coins that reached it (NC9).
struct Owned {
    sim: Simulation,
    company: i32,
    seat: i32,
}

impl Owned {
    /// A company with `coins` in the town of a family; its members by `(holder, stake)`.
    fn by(coins: i64, members: impl Fn(&Simulation, i32) -> Vec<(Account, i64)>) -> Self {
        let mut sim = build_sample(&[]);
        let family = families(&sim).next().expect("a family");
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let members = members(&sim, family).into_iter();
        let plan = Plant {
            members: members
                .map(|(holder, stake)| (holder, stake, Limited))
                .collect(),
            ..Plant::default()
        };
        let company = plant(&mut sim, seat, plan);
        fund(&mut sim, company as usize, coins);
        Self { sim, company, seat }
    }

    fn by_family(coins: i64) -> Self {
        Self::by(coins, |_, family| vec![(Account::Group(family), 1)])
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    /// `coins` have reached the company; who is paid what for it. No coin is lost.
    fn receive(&mut self, coins: i64) -> Vec<(Account, Account, i64)> {
        let (gap, first) = (
            coin_gap(&self.sim),
            self.sim.world().journal.records().len(),
        );
        let ctx = self.sim.context_mut();
        let mut dividends = vec![0; ctx.world.get::<GroupTable>().count()];
        dividends[self.company as usize] = coins;
        let services = &ctx.services;
        let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
        pass_on_dividends(&mut ctx.world, nodes, banks, &services.database, &dividends);
        assert_eq!(coin_gap(&self.sim), gap);
        assert_saved_and_loaded(&self.sim);
        let paid = records_since(&self.sim, first).into_iter();
        paid.map(|(from, to, coins, kind)| {
            assert_eq!(kind, TransferKind::Dividend);
            (from, to, coins)
        })
        .collect()
    }

    /// The player holds a bond of the company with `interest` unpaid, on which it pays `face`.
    fn owe_bond(&mut self, face: i64, interest: i64) -> usize {
        let row = add_player_bond(&mut self.sim, self.company, face);
        self.world().get_mut::<BondTable>().interest[row] = interest;
        row
    }

    fn owe_tax(&mut self, kind: DebtKind) {
        let nodes = self.sim.context().services.get::<NodeTable>();
        let currency = node_currency(nodes, self.seat);
        let debt = Debt {
            debtor: Account::Group(self.company),
            creditor: Account::BankReserve(0),
            currency,
            kind,
            accrual_turn: self.sim.turn(),
            row: None,
            outstanding: 1,
        };
        let table = self.world().get_mut::<ContractTable>();
        table.intermediation.debts.push(debt);
    }
}

#[test]
fn the_payout_leaves_what_the_bonds_need_this_week() {
    for (coins, paid) in [(500, 50), (60, 20), (41, 1), (40, 0), (30, 0)] {
        let mut owned = Owned::by_family(coins);
        let row = owned.owe_bond(10, 30);
        owned.receive(100);
        assert_eq!(cash(&owned.sim, owned.company), coins - paid);
        run_alone(&mut CreditSystem::default(), owned.sim.context_mut()).expect("a run");
        let bonds = owned.sim.world().get::<BondTable>();
        let is_served = !bonds.issuer.contains(&owned.company);
        assert_eq!(is_served, coins >= 40, "{coins}");
        assert_eq!(
            bonds.behind_weeks.get(row).is_some_and(|&weeks| weeks > 0),
            !is_served
        );
    }
}

#[test]
fn outside_holders_come_first_and_half_of_the_rest_goes_on() {
    let mut owned = Owned::by_family(0);
    let (seat, company) = (owned.seat, owned.company);
    let shop = add_workshop(&mut owned.sim, seat, company, "mill");
    let services = &owned.sim.context().services;
    let nation = services
        .get::<NodeBanks>()
        .nation_of(services.get::<NodeTable>(), seat);
    let world = owned.world();
    let shares = world.get_mut::<ShareTable>();
    shares.add(shop as i32, households_holder(nation), 49);
    world.get_mut::<FacilityTable>().cash[shop] = 10_000_000;
    let gap = coin_gap(&owned.sim);
    owned.sim.step().expect("a week");
    assert_eq!(coin_gap(&owned.sim), gap);
    let dividends = records_since(&owned.sim, 0).into_iter();
    let dividends: Vec<_> = dividends
        .filter(|record| record.3 == TransferKind::Dividend)
        .collect();
    let sum = |from: Account, to: fn(Account) -> bool| -> i64 {
        let own = dividends.iter().filter(|r| r.0 == from && to(r.1));
        own.map(|record| record.2).sum()
    };
    let row = Account::Group(company);
    let received = sum(Account::Facility(shop as i32), |_| true);
    let outside = sum(row, |to| !matches!(to, Account::Group(_)));
    assert!(received > 1_000);
    assert_eq!(outside, received * 49 / 100);
    let to_member = sum(row, |to| matches!(to, Account::Group(_)));
    let config = &owned.sim.context().services.database.config;
    let half = config.group_payout_share.mul_int(received - outside);
    assert_eq!(to_member, half);
}

#[test]
fn a_family_passes_on_its_part_and_an_estate_does_not() {
    let mut owned = Owned::by(500, |_, _| Vec::new());
    let (seat, company) = (owned.seat, owned.company);
    let family = Account::Group(families(&owned.sim).next().expect("a family"));
    let (house, homes) = (Account::Noble(seat), Account::Households(seat));
    let groups = owned.world().get_mut::<GroupTable>();
    let estate = Account::Group(groups.add(KIND_MERCHANT_ESTATE, seat, -1, 0, false));
    let members = [(family, 300), (estate, 100), (house, 200)];
    entry_mut(owned.world(), company).members = members
        .map(|(holder, stake)| Member {
            holder,
            stake,
            base: 0,
            liability: Limited,
            estate_since: -1,
        })
        .to_vec();
    let row = Account::Group(company);
    let paid = owned.receive(206);
    // 103 by 300, 100 and 200: the rest goes to the largest remainders.
    let expected = [
        (row, family, 52),
        (family, homes, 26),
        (row, estate, 17),
        (row, house, 34),
    ];
    assert_eq!(paid, expected);
}

#[test]
fn nothing_is_paid_while_a_debt_is_behind_or_tax_is_owed() {
    for (standing, pays) in STANDINGS.into_iter().zip([true, false, false, false]) {
        let mut owned = Owned::by_family(500);
        let company = owned.company;
        stand(owned.world(), company, standing);
        assert_eq!(!owned.receive(100).is_empty(), pays, "{standing:?}");
    }
    let mut owned = Owned::by_family(500);
    for kind in [DebtKind::Tax, DebtKind::AnnualTax] {
        owned.owe_tax(kind);
        assert!(owned.receive(100).is_empty());
        owned
            .world()
            .get_mut::<ContractTable>()
            .intermediation
            .debts
            .clear();
    }
    assert!(!owned.receive(100).is_empty());
}

#[test]
fn a_company_without_members_pays_the_households_of_its_place() {
    let mut owned = Owned::by(60, |_, _| Vec::new());
    let (row, homes) = (
        Account::Group(owned.company),
        Account::Households(owned.seat),
    );
    assert_eq!(owned.receive(100), [(row, homes, 50)]);
    owned.owe_bond(10, 0);
    assert!(owned.receive(100).is_empty(), "the bond needs the rest");
}

#[test]
fn the_gain_on_a_right_goes_to_the_owners_by_the_same_rule() {
    for (is_behind, bond, is_paid) in [(false, 0, true), (false, 9_900, false), (true, 0, false)] {
        let mut owned = Owned::by_family(10_000);
        let company = owned.company;
        let family = Account::Group(families(&owned.sim).next().expect("a family"));
        if bond > 0 {
            owned.owe_bond(100, bond);
        }
        entry_mut(owned.world(), company).behind = is_behind;
        // The first run opens the books.
        run_alone(&mut IncomeTaxSystem, owned.sim.context_mut()).expect("a run");
        book_royalties(owned.world(), 0, company, RoyaltyYear::got(1_000));
        set_turn(&mut owned.sim, 52);
        let gap = coin_gap(&owned.sim);
        run_alone(&mut IncomeTaxSystem, owned.sim.context_mut()).expect("a run");
        assert_eq!(coin_gap(&owned.sim), gap);
        let row = Account::Group(company);
        let (mut tax, mut got) = (0, 0);
        for (from, to, coins, kind) in records_since(&owned.sim, 0) {
            match kind {
                TransferKind::Tax if from == row => tax += coins,
                TransferKind::Dividend if (from, to) == (row, family) => got += coins,
                _ => {}
            }
        }
        assert!(tax > 0);
        let expected = if is_paid { (1_000 - tax) / 2 } else { 0 };
        assert_eq!(got, expected, "{is_behind} {bond}");
    }
}

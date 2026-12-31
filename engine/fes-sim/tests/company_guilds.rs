//! Families of one regional craft guild can pay for a workshop together (NC28).
use crate::common::companies::add_workshop;
use crate::company_kinds::{cost, found, fund, town};
use crate::era_founding::Town;
use fes_core::WorldLevel;
use fes_sim::agents::companies::{Companies, CompanyKind};
use fes_sim::agents::facilities::OWNER_BANK;
use fes_sim::agents::groups::{group_start_cash, KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::intermediation::partnership::Liability;
use fes_sim::agents::investment::InvestmentSystem;
use fes_sim::agents::regional_guilds::{guild_region, member_of, trade_of};
use fes_sim::agents::{FacilityTable, GroupTable, PurseState};
use fes_sim::stats::Account::Group;
use fes_sim::world::NodeTable;

fn village(t: &Town, same_region: bool) -> i32 {
    let nodes = t.sim.context().services.get::<NodeTable>();
    let region = guild_region(nodes, t.node);
    (0..nodes.count() as i32)
        .find(|&n| {
            nodes.level_of(n) == WorldLevel::Village
                && (guild_region(nodes, n) == region) == same_region
        })
        .unwrap()
}

pub(super) fn millers<const N: usize>(spare: [i64; N]) -> (Town, [(i32, usize); N]) {
    let mut t = town();
    let seat = village(&t, true);
    let config = &t.sim.context().services.database.config;
    let keep = group_start_cash(config, KIND_PRIVATE_ENTERPRISE);
    // Only the target town has its investment turn in these cases.
    for places in &mut t
        .sim
        .context_mut()
        .world
        .get_mut::<PurseState>()
        .nation_nodes
    {
        places.retain(|&n| n == t.node);
    }
    let mills = spare.map(|coins| {
        let group = t.sim.context_mut().world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            seat,
            -1,
            keep + coins,
            false,
        );
        let f = add_workshop(&mut t.sim, seat, group, "mill");
        (group, f)
    });
    (t, mills)
}

fn guild(t: &Town, f: usize) -> i32 {
    let ctx = t.sim.context();
    member_of(&ctx.world, &ctx.services, f).unwrap()
}

#[test]
fn the_fewest_families_of_the_guild_found_what_the_place_cannot() {
    let price = cost();
    let unit = price / 4;
    let (mut t, mills) = millers([unit, 3 * unit, unit, 2 * unit]);
    let trade = guild(&t, mills[0].1);
    assert!(mills.iter().all(|&(_, f)| guild(&t, f) == trade));
    let before = t.sim.world().get::<GroupTable>().cash.clone();
    let (shop, _, company) = found(&mut t);
    assert_eq!(company.kind, CompanyKind::LimitedCompany);
    let largest = (price * 3 + 2) / 5;
    let stakes: Vec<_> = company
        .members
        .iter()
        .map(|m| (m.holder, m.stake, m.liability))
        .collect();
    assert_eq!(
        stakes,
        [
            (Group(mills[1].0), largest, Liability::Limited),
            (Group(mills[3].0), price - largest, Liability::Limited)
        ]
    );
    assert_eq!(guild(&t, shop), trade);
    let after = &t.sim.world().get::<GroupTable>().cash;
    for ((g, _), paid) in mills.into_iter().zip([0, largest, 0, price - largest]) {
        assert_eq!(before[g as usize] - after[g as usize], paid);
    }
}

#[test]
fn never_a_family_of_another_trade_or_region_a_company_or_the_player() {
    let price = cost();
    let (mut t, [(_, f), (_, other), (company, _), (player, _), (foreign, _)]) =
        millers([price; 5]);
    let nodes = t.sim.context().services.get::<NodeTable>();
    let other_region = village(&t, false);
    let abroad = (0..nodes.count() as i32)
        .find(|&n| {
            nodes.level_of(n) == WorldLevel::Village
                && nodes.ancestor_at(n, WorldLevel::Nation)
                    != nodes.ancestor_at(t.node, WorldLevel::Nation)
        })
        .unwrap();
    let db = &t.sim.context().services.database;
    let food = trade_of(db, t.table().def_index[f]);
    let another = (0..db.facilities.len() as i32)
        .find(|&def| {
            let trade = trade_of(db, def);
            trade >= 0 && trade != food
        })
        .unwrap();
    let key = db.facilities[another as usize].key.clone();
    let world = &mut t.sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    groups.kind[company as usize] = KIND_COMPANY;
    groups.is_player[player as usize] = 1;
    groups.node[foreign as usize] = abroad;
    let facilities = world.get_mut::<FacilityTable>();
    facilities.node[other] = other_region;
    let seat = facilities.node[f];
    // Two rich members of a different craft cannot buy the bakery either.
    for _ in 0..2 {
        let extra = t.sim.context_mut().world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            seat,
            -1,
            price * 2,
            false,
        );
        add_workshop(&mut t.sim, seat, extra, &key);
    }
    assert!(t.run(&mut InvestmentSystem::default()).is_empty());
}

#[test]
fn the_guilds_coins_are_unchanged() {
    let (mut t, [(_, f), _]) = millers([cost(); 2]);
    let g = guild(&t, f) as usize;
    t.sim.context_mut().world.get_mut::<GroupTable>().cash[g] = 123;
    found(&mut t);
    assert_eq!(t.sim.world().get::<GroupTable>().cash[g], 123);
}

#[test]
fn a_place_that_can_pay_itself_does_not_ask_the_guild() {
    let price = cost();
    let (mut t, _) = millers([price; 2]);
    let [owner] = fund(&mut t, [price]);
    let (_, _, company) = found(&mut t);
    assert_eq!(company.members.len(), 1);
    assert_eq!(company.members[0].holder, owner);
}

#[test]
fn a_member_who_loses_its_workshop_keeps_its_stake() {
    let (mut t, [(family, f), _]) = millers([cost(); 2]);
    let (_, group, _) = found(&mut t);
    t.sim.context_mut().world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
    crate::common::metals::set_turn(&mut t.sim, 104);
    t.run(&mut InvestmentSystem::default());
    let ctx = t.sim.context();
    assert_eq!(member_of(&ctx.world, &ctx.services, f), None);
    assert_eq!(
        ctx.world.get::<Companies>().stake_of(Group(family)),
        Some(group)
    );
}

#[test]
fn two_mills_of_one_family_are_only_one_purse() {
    let (mut t, [(family, f)]) = millers([cost()]);
    let seat = t.table().node[f];
    add_workshop(&mut t.sim, seat, family, "mill");
    assert!(t.run(&mut InvestmentSystem::default()).is_empty());
}

fn offer_a_second_bakery(t: &mut Town) {
    let nodes = t.sim.context().services.get::<NodeTable>();
    let region = guild_region(nodes, t.node);
    let other = (0..nodes.count() as i32)
        .find(|&n| {
            n != t.node && nodes.level_of(n) == WorldLevel::City && guild_region(nodes, n) == region
        })
        .unwrap();
    let first = t.node;
    let nation = t.nation();
    t.node = other;
    t.ready_for("bakery", 0);
    t.node = first;
    let world = &mut t.sim.context_mut().world;
    world.get_mut::<fes_sim::agents::LandState>().plots[other as usize] += 100;
    world.get_mut::<PurseState>().nation_nodes[nation].push(other);
}

#[test]
fn an_early_guild_founding_takes_the_families_out_of_the_later_search() {
    let (mut t, [(family, _), _]) = millers([10 * cost(); 2]);
    offer_a_second_bakery(&mut t);
    let (_, group, _) = found(&mut t);
    assert_eq!(
        t.sim.world().get::<Companies>().stake_of(Group(family)),
        Some(group)
    );

    // The second project really is available when two other families can join.
    let (mut four, mills) = millers([10 * cost(); 4]);
    offer_a_second_bakery(&mut four);
    let shops = four.run(&mut InvestmentSystem::default());
    assert_eq!(shops.len(), 2);
    for (i, (family, _)) in mills.into_iter().enumerate() {
        let group = four.table().group[shops[i / 2]];
        assert_eq!(
            four.sim.world().get::<Companies>().stake_of(Group(family)),
            Some(group)
        );
    }
}

fn guild_facts(t: &Town, guild: i32) -> fes_sim::views::GuildFacts {
    fes_sim::views::dispositions(t.sim.context())
        .groups
        .into_iter()
        .find(|line| line.group == guild)
        .unwrap()
        .guild
        .unwrap()
}

fn four_mills() -> (Town, i32, [(i32, usize); 4]) {
    let (mut t, mills) = millers([0; 4]);
    let g = guild(&t, mills[0].1);
    // Leave only these four shops on the craft roll.
    let facilities = t.sim.context_mut().world.get_mut::<FacilityTable>();
    for f in 0..mills[0].1 {
        facilities.owner[f] = OWNER_BANK;
    }
    (t, g, mills)
}

#[test]
fn the_view_shows_the_part_of_companies_and_of_the_largest_owner() {
    use fes_sim::agents::groups::KIND_STOPPED_COMPANY;
    let (mut t, g, [(one, _), (_, second), (stopped, _), _]) = four_mills();
    let world = &mut t.sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    groups.kind[one as usize] = KIND_COMPANY;
    groups.kind[stopped as usize] = KIND_STOPPED_COMPANY;
    world.get_mut::<FacilityTable>().group[second] = one;
    let facts = guild_facts(&t, g);
    assert_eq!(
        (
            facts.members,
            facts.companies_permille,
            facts.largest_owner_permille
        ),
        (4, 750, 500)
    );
}

#[test]
fn a_guild_without_a_member_shows_zero() {
    let (mut t, g, mills) = four_mills();
    let facilities = t.sim.context_mut().world.get_mut::<FacilityTable>();
    for (_, f) in mills {
        facilities.owner[f] = OWNER_BANK;
    }
    let facts = guild_facts(&t, g);
    assert_eq!(
        (
            facts.members,
            facts.companies_permille,
            facts.largest_owner_permille
        ),
        (0, 0, 0)
    );
}

#[test]
fn the_players_workshops_count_as_one_owner_only_while_the_fee_is_paid() {
    use fes_sim::agents::{facilities::OWNER_PLAYER, GuildMembershipTable};
    let (mut t, g, mills) = four_mills();
    let turn = t.sim.turn();
    let facilities = t.sim.context_mut().world.get_mut::<FacilityTable>();
    for &(_, f) in &mills[..3] {
        facilities.owner[f] = OWNER_PLAYER;
    }
    let facts = guild_facts(&t, g);
    assert_eq!((facts.members, facts.largest_owner_permille), (1, 1000));
    t.sim
        .context_mut()
        .world
        .get_mut::<GuildMembershipTable>()
        .extend(g, turn);
    let facts = guild_facts(&t, g);
    assert_eq!(
        (
            facts.members,
            facts.companies_permille,
            facts.largest_owner_permille
        ),
        (4, 0, 750)
    );
}

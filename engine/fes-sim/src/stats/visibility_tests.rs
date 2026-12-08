use super::aggregate::Scope;
use super::visibility::{can_receive_scope, EconomicActor};
use crate::agents::{AgentTable, FacilityTable, GroupTable, VentureTable};
use crate::world::NodeTable;
use fes_core::WorldLevel;

#[test]
fn local_and_jurisdictional_statistics_stay_with_their_intended_recipients() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.level_start(WorldLevel::Village);
    let region = Scope::Region(nodes.ancestor_at(home, WorldLevel::Region));
    let nation_node = nodes.ancestor_at(home, WorldLevel::Nation);
    let nation = Scope::Nation(nation_node);
    let nation_id = nation_node - nodes.level_start(WorldLevel::Nation);
    ctx.world.get_mut::<FacilityTable>().node[0] = home;
    let allowed = |actor, scope| can_receive_scope(&ctx.world, nodes, actor, scope);
    for local in [EconomicActor::Household(home), EconomicActor::Facility(0)] {
        assert!(allowed(local, region));
        assert!(!allowed(local, nation));
        assert!(!allowed(local, Scope::World));
    }
    for authority in [
        EconomicActor::Government(nation_id),
        EconomicActor::Bank(nation_id),
    ] {
        assert!(allowed(authority, nation));
        assert!(!allowed(authority, Scope::Nation(nation_node + 1)));
        assert!(!allowed(
            authority,
            Scope::Continent(nodes.continent[home as usize])
        ));
    }
    assert!(allowed(EconomicActor::InternationalBank(0), Scope::World));
    assert!(!allowed(EconomicActor::InternationalBank(-1), Scope::World));
    assert!(!allowed(EconomicActor::Facility(i32::MAX), region));
    assert!(!allowed(EconomicActor::Household(-1), Scope::Region(-1)));
}

#[test]
fn businesses_receive_statistics_only_for_their_own_operations() {
    use crate::agents::groups::{KIND_COMPANY, KIND_GUILD};

    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let villages = nodes.level_start(WorldLevel::Village)..nodes.count() as i32;
    let home = villages.start;
    let continent = nodes.continent[home as usize];
    let foreign = villages
        .clone()
        .find(|&v| nodes.continent[v as usize] != continent)
        .unwrap();
    let region = |node| Scope::Region(nodes.ancestor_at(node, WorldLevel::Region));
    let third = villages
        .clone()
        .find(|&v| region(v) != region(home) && region(v) != region(foreign))
        .unwrap();
    let company = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_COMPANY, home, -1, 0, false);
    let guild = ctx
        .world
        .get_mut::<GroupTable>()
        .add(KIND_GUILD, home, -1, 0, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    let a = agents.add(home, -1, 0, 0, 0);
    agents.group[a] = company;
    agents.association[a] = guild;
    agents.memory[a].slots[0] = third;
    let merchant = EconomicActor::Merchant(a as i32);
    assert!(!can_receive_scope(
        &ctx.world,
        nodes,
        merchant,
        Scope::Continent(continent)
    ));
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.destination[a] = foreign;
    agents.arrival_turn[a] = 1;
    for actor in [
        merchant,
        EconomicActor::Group(company),
        EconomicActor::Group(guild),
    ] {
        let allowed = |scope| can_receive_scope(&ctx.world, nodes, actor, scope);
        assert!(allowed(region(home)));
        assert!(allowed(region(foreign)));
        assert!(allowed(Scope::Continent(continent)));
        assert!(allowed(Scope::Continent(nodes.continent[foreign as usize])));
        assert!(!allowed(region(third)));
        assert!(!allowed(Scope::World));
    }
    assert_facility_scope(ctx, company, third, region(third));
    let nodes = ctx.services.get::<NodeTable>();
    let region = |node| Scope::Region(nodes.ancestor_at(node, WorldLevel::Region));
    let ventures = ctx.world.get_mut::<VentureTable>();
    let v = ventures.count();
    ventures.add(continent, home, foreign);
    let actor = EconomicActor::Venture(v as i32);
    assert!(!can_receive_scope(
        &ctx.world,
        nodes,
        actor,
        region(foreign)
    ));
    ctx.world.get_mut::<VentureTable>().sail_until[v] = 3;
    assert!(can_receive_scope(
        &ctx.world,
        nodes,
        actor,
        Scope::Continent(nodes.continent[foreign as usize])
    ));
    assert!(!can_receive_scope(&ctx.world, nodes, actor, Scope::World));
}

fn assert_facility_scope(ctx: &mut crate::SimContext, company: i32, third: i32, region: Scope) {
    let nodes = ctx.services.get::<NodeTable>();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.node[0] = third;
    facilities.group[0] = company;
    facilities.level[0] = 1;
    assert!(can_receive_scope(
        &ctx.world,
        nodes,
        EconomicActor::Group(company),
        region
    ));
    ctx.world.get_mut::<FacilityTable>().level[0] = 0;
    assert!(!can_receive_scope(
        &ctx.world,
        nodes,
        EconomicActor::Group(company),
        region
    ));
    assert!(!can_receive_scope(
        &ctx.world,
        nodes,
        EconomicActor::Facility(0),
        region
    ));
}

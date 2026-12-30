use super::*;
use crate::agents::buildings::BuildingState;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::nobles::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use crate::stats::transfer;
use crate::SimClock;
use fes_core::WorldLevel;

type Posting = (Account, i64);

fn place_taxpayer(ctx: &mut SimContext, node: i32, merchant: bool, npc: bool) -> Account {
    if merchant {
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents
            .owner
            .iter()
            .position(|&owner| owner == OWNER_NPC)
            .unwrap();
        agents.node[row] = node;
        agents.home[row] = node;
        agents.group[row] = -1;
        let intermediation = &mut ctx.world.get_mut::<ContractTable>().intermediation;
        intermediation.employment.remove(&(row as i32));
        intermediation
            .annual_merchant_openings
            .remove(&(row as i32));
        Account::Merchant(row as i32)
    } else {
        let facilities = ctx.world.get_mut::<FacilityTable>();
        let row = facilities
            .owner
            .iter()
            .position(|&owner| owner == OWNER_NPC)
            .unwrap();
        facilities.node[row] = node;
        facilities.owner[row] = if npc { OWNER_NPC } else { OWNER_PLAYER };
        facilities.group[row] = -1;
        Account::Facility(row as i32)
    }
}

fn annual_postings(
    state_permille: Option<i32>,
    merchant: bool,
    npc: bool,
    early: bool,
) -> (Vec<Posting>, [Posting; 4]) {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.tax_state_allotment_permille = state_permille;
    config.tax_company = Fx::ONE;
    config.noble_royal_share = Fx::from_permille(250);
    config.noble_city_share = Fx::from_permille(250);
    config.noble_village_share = Fx::from_permille(250);
    let nodes = ctx.services.get::<NodeTable>();
    let node = (0..nodes.count() as i32)
        .find(|&node| {
            nodes.level_of(node) == WorldLevel::Village
                && nodes.ancestor_at(node, WorldLevel::Nation) >= 0
                && nodes.ancestor_at(node, WorldLevel::City) >= 0
        })
        .expect("fixture has a village with all three titles");
    let nation = nodes.ancestor_at(node, WorldLevel::Nation);
    let city = nodes.ancestor_at(node, WorldLevel::City);
    let noble = ctx.world.get_mut::<NobleState>();
    noble.city_holder[city as usize] = nation;
    let state = state_account(nodes, ctx.services.get::<NodeBanks>(), node);
    let actor = place_taxpayer(ctx, node, merchant, npc);
    with_books(&mut ctx.world, |books, facilities, agents, board| {
        books.ensure_rows(facilities, agents);
        books.open_books(facilities, agents, board);
    });
    transfer(
        &mut ctx.world,
        Account::Genesis,
        actor,
        13,
        TransferKind::Seeding,
    );
    if early {
        assert_eq!(close_annual_tax_window(ctx, actor), 13);
        assert_eq!(close_annual_tax_window(ctx, actor), 0);
        let (books, n) = (ctx.world.get::<BuildingState>(), node as usize);
        let booked = (books.state_tax_year[n], books.house_tax_year[n]);
        assert_eq!(booked, (2, 3), "the treasury and the village's own house");
    } else {
        ctx.world.get_mut::<SimClock>().turn = WEEKS_PER_YEAR;
        assert_eq!(
            quarterly_taxpayer(&ctx.world, actor, WEEKS_PER_YEAR - 1),
            None
        );
        assert_eq!(quarterly_taxpayer(&ctx.world, actor, WEEKS_PER_YEAR), None);
        IncomeTaxSystem.execute(ctx).unwrap();
    }
    let postings = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == actor && r.kind == TransferKind::Tax)
        .map(|r| (r.payee, r.amount))
        .collect();
    let allotted = [
        (state, 2),
        (Account::Noble(nation), 4),
        (Account::Noble(nation), 4),
        (Account::Noble(node), 3),
    ];
    (postings, allotted)
}

#[test]
fn npc_merchant_and_facility_pay_allotted_annual_tax_at_both_closes() {
    for merchant in [false, true] {
        for early in [false, true] {
            let (actual, allotted) = annual_postings(Some(200), merchant, true, early);
            assert_eq!(actual, allotted, "merchant {merchant}, early {early}");
        }
    }
}

#[test]
fn active_allotment_preserves_legacy_player_facility_tax() {
    let (legacy, [state, royal, city, village]) = annual_postings(None, false, true, false);
    let (active, _) = annual_postings(Some(200), false, false, false);
    let expected = [(royal.0, 3), (city.0, 3), (village.0, 3), (state.0, 4)];
    assert_eq!(legacy, expected);
    assert_eq!(active, expected);
}

#[test]
fn allotment_distributes_only_among_existing_titles() {
    let sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let nobles = ctx.world.get::<NobleState>();
    let nation = (0..nodes.count() as i32)
        .find(|&node| nodes.level_of(node) == WorldLevel::Nation)
        .unwrap();
    let continent = nodes.ancestor_at(nation, WorldLevel::Continent);
    assert_eq!(
        nobles.allotted_tax_shares(nodes, nation, 13, 0),
        [(nation, 13), (-1, 0), (-1, 0)]
    );
    assert_eq!(
        nobles.allotted_tax_shares(nodes, nation, 13, 1000),
        [(nation, 0), (-1, 0), (-1, 0)]
    );
    assert_eq!(
        nobles.allotted_tax_shares(nodes, continent, 13, 0),
        [(-1, 0); 3]
    );
}

use crate::{counter, trade::Game};
use fes_sim::{
    RejectCode,
    agents::{
        asset_prices::PLAYER_HOLDER, bond_desk::offers_of, credit::BondOffers,
        facilities::FacilityTable, groups::GroupTable, player::PlayerState, purses::PurseState,
        securities::ShareTable,
    },
    economy::HouseholdCash,
    views,
    world::{NodeBanks, NodeTable},
};
use serde_json::json;

#[test]
fn partial_facility_sale_reports_the_same_fill_before_and_after_commit() {
    let mut game = Game::new().unwrap();
    game.0.open_week().unwrap().unwrap();
    let ctx = game.0.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let branches: Vec<_> = (0..nodes.count() as i32)
        .filter(|&node| banks.branch_nation(nodes, node) >= 0)
        .map(|node| (node, nodes.continent[node as usize]))
        .collect();
    let listing = branches
        .into_iter()
        .find_map(|(node, continent)| {
            ctx.world.get_mut::<PlayerState>().node = node;
            views::exchange_of(ctx, continent)
                .into_iter()
                .find(|listing| listing.held == 0)
        })
        .expect("a listed facility at a local branch");
    let facility = listing.facility;
    let group = ctx.world.get::<FacilityTable>().group[facility as usize] as usize;
    let household_cash = &ctx.world.get::<HouseholdCash>().cash;
    let town = ctx.world.get::<PurseState>().nation_nodes[listing.nation as usize]
        .iter()
        .map(|&node| node as usize)
        .find(|&node| {
            household_cash[node] > 0 && ctx.world.household_account_node(node as i32) == node as i32
        })
        .expect("a household purse in the facility's nation");
    ctx.world
        .get_mut::<ShareTable>()
        .add(facility, PLAYER_HOLDER, 10);
    ctx.world.get_mut::<GroupTable>().cash[group] = 0;
    let mut offers = BondOffers::default();
    let turn = ctx.turn();
    offers_of(&mut offers, &ctx.world, &ctx.services.database.config, turn);
    offers.houses.fill(0);
    *ctx.services.get_mut::<BondOffers>() = offers;

    let actions = json!(crate::invest::actions(ctx, &[]));
    let index = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["op"] == "SellShare")
        .unwrap()["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|option| option["args"]["facility"] == facility)
        .expect("a sale option for the player's holding");
    let request = json!({"op":"SellShare","index":index,"value":"10"});
    let before = game.bytes().unwrap();
    let error = counter::execute(&mut game.0, &actions, &request, false).unwrap_err();
    assert_eq!(json!(error)["code"], RejectCode::NoBidder.as_str());
    assert_eq!(game.bytes().unwrap(), before);

    let ctx = game.0.context_mut();
    let price = views::exchange_of(ctx, listing.continent)
        .into_iter()
        .find(|row| row.facility == facility)
        .unwrap()
        .price;
    ctx.world.get_mut::<GroupTable>().cash[group] = 3 * price;
    ctx.world.get_mut::<HouseholdCash>().cash[town] = 4 * price;
    // The offer cache is unsaved. Preview and execute on the same fixture, then reload.
    ctx.services.get_mut::<BondOffers>().houses[town] = 4 * price;
    let before = game.bytes().unwrap();
    let preview = counter::execute(&mut game.0, &actions, &request, false).unwrap();
    assert_eq!(
        preview["shareSale"],
        json!({
            "facility":facility, "requested":10, "filled":7, "toGroup":3,
            "toHouseholds":4, "remaining":3, "price":price.to_string(),
            "coins":(7 * price).to_string(), "continent":listing.continent, "turn":turn
        })
    );
    assert_eq!(preview["filled"], 7);
    assert_eq!(game.bytes().unwrap(), before);

    let committed = counter::execute(&mut game.0, &actions, &request, true).unwrap();
    assert_eq!(committed["shareSale"], preview["shareSale"]);
    assert_eq!(committed["filled"], preview["filled"]);
    assert_eq!(game.0.turn(), turn + 1);
    let resumed = Game::from_bytes(&game.bytes().unwrap()).unwrap();
    for state in [&game, &resumed] {
        let shares = state.0.world().get::<ShareTable>();
        assert_eq!(shares.held(facility, PLAYER_HOLDER), 3);
    }
}

use crate::{counter, trade::Game};
use fes_sim::{
    Command, CommandResult, RejectCode, SimContext,
    agents::{
        asset_prices::{PLAYER_HOLDER, share_price},
        bond_desk::offers_of,
        credit::BondOffers,
        facilities::{FacilityTable, OWNER_NPC},
        groups::GroupTable,
        player::PlayerState,
        purses::PurseState,
        securities::ShareTable,
    },
    commands::support::refs,
    economy::HouseholdCash,
    world::{NodeBanks, NodeTable},
};
use serde_json::json;

const HELD: i32 = 10;

#[derive(Debug)]
struct OpenHolding {
    facility: i32,
    branch: i32,
}

impl Command for OpenHolding {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }
    fn apply(&self, ctx: &mut SimContext) {
        ctx.world.get_mut::<PlayerState>().node = self.branch;
        ctx.world
            .get_mut::<ShareTable>()
            .add(self.facility, PLAYER_HOLDER, HELD);
        let group = ctx.world.get::<FacilityTable>().group[self.facility as usize] as usize;
        let price = share_price(&ctx.world, refs(ctx), self.facility as usize);
        ctx.world.get_mut::<GroupTable>().cash[group] = 1000 * price;
    }
}

#[derive(Debug)]
struct SetBids {
    facility: i32,
    group: i64,
    households: i64,
}

impl Command for SetBids {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }
    fn apply(&self, ctx: &mut SimContext) {
        let r = refs(ctx);
        let facility = self.facility as usize;
        let assets = ctx.world.get::<FacilityTable>();
        let group = assets.group[facility] as usize;
        let nation = r.banks.nation_of(r.nodes, assets.node[facility]);
        let price = share_price(&ctx.world, r, facility);
        let available = &ctx.world.get::<HouseholdCash>().cash;
        let town = ctx.world.get::<PurseState>().nation_nodes[nation as usize]
            .iter()
            .map(|&node| node as usize)
            .find(|&node| available[node] > 0)
            .unwrap();
        let mut offers = BondOffers::default();
        offers_of(
            &mut offers,
            &ctx.world,
            &ctx.services.database.config,
            ctx.turn(),
        );
        offers.houses.fill(0);
        offers.houses[town] = self.households * price;
        ctx.world.get_mut::<GroupTable>().cash[group] = self.group * price;
        ctx.world.get_mut::<HouseholdCash>().cash[town] = self.households * price;
        *ctx.services.get_mut::<BondOffers>() = offers;
    }
}

#[test]
fn partial_facility_sale_reports_the_same_fill_before_and_after_commit() {
    let mut game = Game::new().unwrap();
    let ctx = game.0.context();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let assets = ctx.world.get::<FacilityTable>();
    let (facility, branch) = (0..assets.count())
        .filter(|&f| {
            assets.owner[f] == OWNER_NPC
                && assets.group[f] >= 0
                && assets.level[f] > 0
                && !ctx.services.database.facilities[assets.def_index[f] as usize].state_owned
        })
        .find_map(|f| {
            let nation = banks.nation_of(nodes, assets.node[f]);
            (nation >= 0)
                .then(|| {
                    (0..nodes.count() as i32)
                        .find(|&node| banks.branch_nation(nodes, node) == nation)
                })
                .flatten()
                .map(|branch| (f as i32, branch))
        })
        .expect("a listed business with a local exchange");
    game.0.queue(Box::new(OpenHolding { facility, branch }));
    game.0.step().unwrap();
    let ctx = game.0.context();
    let actions = json!(crate::invest::actions(ctx, &[]));
    let index = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["op"] == "SellShare")
        .unwrap()["options"]
        .as_array()
        .unwrap()
        .iter()
        .position(|o| o["args"]["facility"] == facility)
        .unwrap();
    let request = json!({"op":"SellShare","index":index,"value":HELD.to_string()});
    let state = game.bytes().unwrap();
    game.0.queue(Box::new(SetBids {
        facility,
        group: 0,
        households: 0,
    }));
    let error = counter::execute(&mut game.0, &actions, &request, false).unwrap_err();
    assert_eq!(json!(error)["code"], RejectCode::NoBidder.as_str());
    assert_eq!(game.bytes().unwrap(), state);

    let mut game = Game::from_bytes(&state).unwrap();
    game.0.queue(Box::new(SetBids {
        facility,
        group: 3,
        households: 4,
    }));
    let preview = counter::execute(&mut game.0, &actions, &request, false).unwrap();
    let sale = &preview["shareSale"];
    assert_eq!(sale["requested"], HELD);
    assert_eq!(sale["toGroup"], 3);
    assert!(sale["toHouseholds"].as_i64().unwrap() > 0);
    let filled = sale["filled"].as_i64().unwrap() as i32;
    assert!((1..HELD).contains(&filled));
    assert_eq!(sale["remaining"], HELD - filled);
    let price = sale["price"].as_str().unwrap().parse::<i64>().unwrap();
    assert_eq!(sale["coins"], (price * i64::from(filled)).to_string());
    assert_eq!(game.bytes().unwrap(), state);
    let committed = counter::execute(&mut game.0, &actions, &request, true).unwrap();
    assert_eq!(committed["shareSale"], preview["shareSale"]);
    let resumed = Game::from_bytes(&game.bytes().unwrap()).unwrap();
    assert_eq!(
        resumed
            .0
            .world()
            .get::<ShareTable>()
            .held(facility, PLAYER_HOLDER),
        HELD - filled
    );
}

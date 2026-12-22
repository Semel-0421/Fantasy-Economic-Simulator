//! Exercise published chapter routes through the existing weekly command interface.
use crate::{journey, story};
use fes_sim::{
    Simulation,
    agents::{
        asset_prices::PLAYER_HOLDER,
        cargo::{CargoTable, PLAYER_CART},
        facilities::FacilityTable,
        player::PlayerState,
        securities::ShareTable,
    },
    commands::{
        Command,
        bonds::BuyBond,
        licenses::{BuyLicense, BuyTradeLicense},
        securities::{BuyShare, SellShare},
        trade::{BuyGoods, SellGoods},
        travel::Travel,
    },
    world::NodeTable,
};
fn order(s: &mut Simulation, c: impl Command + 'static) {
    assert_eq!(s.preview_queued(&c).error, None);
    s.queue(Box::new(c));
}
fn tick(s: &mut Simulation) {
    journey::advance(s).unwrap();
}
fn hop(s: &mut Simulation, key: &str, guards: bool) {
    let destination = s
        .context()
        .services
        .get::<NodeTable>()
        .try_find(key)
        .unwrap()
        .0;
    order(
        s,
        Travel {
            destination,
            guards,
            insurance: guards,
        },
    );
    tick(s);
    while journey::view(s.context())["active"] == true {
        tick(s)
    }
}
fn good(s: &Simulation, name: &str) -> i32 {
    s.context()
        .services
        .database
        .goods
        .iter()
        .position(|g| g.key() == format!("{name}@mid"))
        .unwrap() as i32
}
fn buy(s: &mut Simulation, good: i32, quantity: i32) {
    order(
        s,
        BuyGoods {
            good,
            quantity,
            pay_from_deposit: false,
        },
    )
}
fn finish(mut s: Simulation, id: u8, weeks: i32) {
    while !s.scenario_ended() {
        tick(&mut s)
    }
    let v = story::view(&s);
    assert_eq!(v["ended"], true);
    assert_eq!(v["statement"]["weeks"], weeks);
    println!("Chapter {id} results {}", v["objectives"]);
    assert!(s.objectives().iter().all(|o| o.done));
    if id == 1 {
        assert!(s.scenario_contracts()[0].delivered)
    }
}
#[test]
fn first_venture() {
    let mut s = story::start(1).unwrap();
    let produce = good(&s, "produce");
    let tools = good(&s, "hand_tools");
    buy(&mut s, produce, 40);
    hop(&mut s, "k0n0r0c1", false);
    s.accept_contract("order").unwrap();
    let accepted = story::view(&s);
    s.accept_contract("order").unwrap();
    assert_eq!(story::view(&s), accepted);
    for _ in 0..8 {
        if s.preview_queued(&SellGoods {
            good: produce,
            quantity: 1,
        })
        .error
        .is_none()
        {
            break;
        }
        tick(&mut s);
    }
    order(
        &mut s,
        SellGoods {
            good: produce,
            quantity: 40,
        },
    );
    buy(&mut s, tools, 6);
    hop(&mut s, "k0n0r0", false);
    hop(&mut s, "k0n0r0c0", true);
    tick(&mut s);
    assert!(s.scenario_contracts()[0].delivered);
    finish(s, 1, 20);
}
#[test]
fn investments() {
    use fes_sim::scenario::Effect;
    const WORKSHOP: i32 = 427;
    let chapter = story::definition(2).unwrap();
    let targets =
        chapter
            .events
            .iter()
            .flat_map(|e| &e.effects)
            .filter_map(|effect| match effect {
                Effect::CompanyOrders { facility, .. }
                | Effect::Dividend { facility, .. }
                | Effect::CompanyNews { facility, .. } => Some(*facility),
                _ => None,
            });
    assert!(targets.eq([WORKSHOP; 3]));
    let mut s = story::start(2).unwrap();
    let ctx = s.context();
    let facilities = ctx.world.get::<FacilityTable>();
    let row = WORKSHOP as usize;
    let def = &ctx.services.database.facilities[facilities.def_index[row] as usize];
    assert_eq!(def.key, "toolsmith");
    let town = ctx
        .services
        .get::<NodeTable>()
        .try_find("k0n0r1c3")
        .unwrap();
    assert_eq!(facilities.node[row], town.0);
    order(
        &mut s,
        BuyShare {
            facility: WORKSHOP,
            count: 6,
        },
    );
    let mut dividend = None;
    while s.statement().unwrap().weeks < 7 {
        let week = journey::advance(&mut s).unwrap();
        if s.statement().unwrap().weeks == 5 {
            dividend = week["messages"]
                .as_array()
                .unwrap()
                .iter()
                .find_map(|m| m["coins"].as_str().filter(|n| *n != "0").map(str::to_owned));
        }
    }
    assert_eq!(dividend.as_deref(), Some("60"));
    assert_eq!(
        s.world().get::<ShareTable>().held(WORKSHOP, PLAYER_HOLDER),
        6
    );
    order(
        &mut s,
        SellShare {
            facility: WORKSHOP,
            count: 6,
        },
    );
    while s.statement().unwrap().weeks < 9 {
        tick(&mut s)
    }
    assert_eq!(
        s.world().get::<ShareTable>().held(WORKSHOP, PLAYER_HOLDER),
        0
    );
    let p = s.context().world.get::<PlayerState>();
    let c = s.context().services.get::<NodeTable>().continent[p.node as usize];
    let amount = p.coins[c as usize] / 100 * 100;
    order(&mut s, BuyBond { issuer: -1, amount });
    finish(s, 2, 22);
}
#[test]
fn foreign_trade() {
    let mut s = story::start(3).unwrap();
    let g = good(&s, "solith_jewellery");
    order(&mut s, BuyTradeLicense { kind: -1 });
    buy(&mut s, g, 12);
    for to in ["k0n0r0", "k0n0", "k0", "k0n1", "k0n1r0", "k0n1r0c1"] {
        hop(&mut s, to, true)
    }
    order(&mut s, BuyLicense { good: g });
    while !s.scenario_ended() {
        let quantity = s
            .context()
            .world
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, g);
        if quantity == 0 {
            break;
        }
        let sell = SellGoods { good: g, quantity };
        if s.preview_queued(&sell).error.is_none() {
            s.queue(Box::new(sell));
        }
        tick(&mut s)
    }
    finish(s, 3, 30);
}

#[test]
fn missed_delivery_expires_without_reward() {
    let mut s = story::start(1).unwrap();
    for _ in 0..3 {
        tick(&mut s);
    }
    s.accept_contract("order").unwrap();
    while !s.scenario_ended() {
        tick(&mut s);
    }
    let end = story::view(&s);
    assert_eq!(end["contracts"][0]["expired"], true);
    assert_eq!(end["contracts"][0]["delivered"], false);
    assert!(s.accept_contract("order").is_err());
    assert!(s.objectives().iter().any(|o| !o.done));
    assert_eq!(story::view(&s), end);
}

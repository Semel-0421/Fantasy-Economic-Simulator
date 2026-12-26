//! Exercise published chapter routes through the existing weekly command interface.
use crate::{journey, story};
use fes_data::money::LEAST_BOND_PART;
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
        journey::PlannedJourney,
        licenses::{BuyLicense, BuyTradeLicense},
        securities::BuyShare,
        trade::{BuyGoods, SellGoods},
    },
    scenario::defs::{Effect, Trigger},
    world::{Criterion, NodeTable},
};
fn order(s: &mut Simulation, c: impl Command + 'static) {
    assert_eq!(
        s.preview_queued(&c).error,
        None,
        "{c:?} at turn {}",
        s.turn()
    );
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
        PlannedJourney {
            destination,
            way: Criterion::Cost,
            order: Criterion::ALL,
            guards,
            insurance: guards,
        },
    );
    let departure = journey::advance(s).unwrap();
    assert!(
        departure["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| { event["kind"] == "departure" && event["destination"] == destination })
    );
    while journey::view(s.context())["active"] == true {
        tick(s)
    }
    assert_eq!(s.world().get::<PlayerState>().node, destination);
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
fn finish(s: &mut Simulation, id: u8) {
    let weeks = story::definition(id).unwrap().weeks;
    while s.statement().unwrap().weeks < weeks {
        assert!(!s.scenario_ended());
        tick(s);
    }
    let v = story::view(s);
    assert_eq!(v["ended"], true);
    assert_eq!(v["statement"]["weeks"], weeks);
    assert!(journey::advance(s).is_err());
}
#[test]
fn first_venture() {
    let mut s = story::start(1).unwrap();
    let produce = good(&s, "produce");
    let tools = good(&s, "hand_tools");
    buy(&mut s, produce, 40);
    hop(&mut s, "k0n0r1c1", false);
    assert_eq!(
        s.world()
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, produce),
        40
    );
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
    hop(&mut s, "k0n0r1c0", false);
    let cart = s.world().get::<CargoTable>();
    assert_eq!(cart.quantity_of(PLAYER_CART, produce), 0);
    assert_eq!(cart.quantity_of(PLAYER_CART, tools), 6);
    hop(&mut s, "k0n0r1c4", true);
    tick(&mut s);
    assert_eq!(story::view(&s)["contracts"][0]["delivered"], true);
    finish(&mut s, 1);
    let objectives = s.objectives();
    assert!(objectives.iter().all(|goal| goal.done), "{objectives:?}");
}
#[test]
fn investments() {
    use fes_sim::scenario::script::Keys;
    const SHARES: i32 = 20;
    const ISSUER: i32 = -1;
    let chapter = story::definition(2).unwrap();
    let targets = chapter
        .events
        .iter()
        .flat_map(|e| &e.effects)
        .filter_map(|effect| effect.company());
    let targets: Vec<_> = targets.collect();
    assert_eq!(targets.len(), 3);
    assert!(targets.iter().all(|key| *key == targets[0]));
    let (dividend_week, dividend_text, per_share) = chapter
        .events
        .iter()
        .find_map(|event| {
            let Trigger::Week(week) = event.trigger else {
                return None;
            };
            event.effects.iter().find_map(|effect| match effect {
                Effect::Dividend {
                    text, per_share, ..
                } => Some((week, text, *per_share)),
                _ => None,
            })
        })
        .unwrap();
    let mut s = story::start(2).unwrap();
    let ctx = s.context();
    let facilities = ctx.world.get::<FacilityTable>();
    let workshop = Keys(ctx).facility(targets[0]).unwrap();
    let row = workshop as usize;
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
            facility: workshop,
            count: SHARES,
        },
    );
    let mut dividend = None;
    while s.statement().unwrap().weeks < 7 {
        let week = journey::advance(&mut s).unwrap();
        if s.statement().unwrap().weeks == dividend_week {
            dividend = week["messages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|message| message["text"] == dividend_text.as_str())
                .and_then(|message| message["coins"].as_str()?.parse::<i64>().ok());
        }
    }
    let held = s.world().get::<ShareTable>().held(workshop, PLAYER_HOLDER);
    assert_eq!(held, SHARES);
    assert_eq!(dividend, Some(per_share * i64::from(held)));
    let bank = fes_sim::views::private_banks(s.context());
    let actions = serde_json::Value::Array(crate::invest::actions(s.context(), &bank.banks));
    let options = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["op"] == "SellShare")
        .unwrap()["options"]
        .as_array()
        .unwrap();
    let index = options
        .iter()
        .position(|option| option["args"]["facility"] == workshop)
        .expect("the investment chapter lists the shares held");
    let request = serde_json::json!({"op":"SellShare","index":index,"value":held.to_string()});
    let turn = s.turn();
    let quote = crate::counter::execute(&mut s, &actions, &request, false).unwrap();
    assert_eq!(s.turn(), turn);
    assert_eq!(
        s.world().get::<ShareTable>().held(workshop, PLAYER_HOLDER),
        held
    );
    let result = crate::counter::execute(&mut s, &actions, &request, true).unwrap();
    let sale = &result["shareSale"];
    assert_eq!(sale, &quote["shareSale"]);
    let filled = sale["filled"].as_i64().unwrap() as i32;
    assert!((1..held).contains(&filled));
    assert!(sale["toHouseholds"].as_i64().unwrap() > 0);
    assert_eq!(sale["remaining"], held - filled);
    assert_eq!(
        s.world().get::<ShareTable>().held(workshop, PLAYER_HOLDER),
        held - filled
    );
    while s.statement().unwrap().weeks < 9 {
        tick(&mut s)
    }
    let purse = fes_sim::views::purse(s.context());
    let cash = purse.coins[purse.local_continent as usize];
    let amount = cash / LEAST_BOND_PART * LEAST_BOND_PART;
    order(
        &mut s,
        BuyBond {
            issuer: ISSUER,
            amount,
        },
    );
    tick(&mut s);
    assert!(
        fes_sim::views::purse(s.context())
            .bonds
            .iter()
            .any(|&(issuer, face)| issuer == ISSUER && (1..=amount).contains(&face))
    );
    finish(&mut s, 2);
    let objectives = s.objectives();
    assert!(objectives.iter().all(|goal| goal.done), "{objectives:?}");
}
#[test]
fn foreign_trade() {
    const CARGO: i32 = 8;
    let mut s = story::start(3).unwrap();
    let g = good(&s, "solith_jewellery");
    order(&mut s, BuyTradeLicense { kind: -1 });
    buy(&mut s, g, CARGO);
    for to in ["k0n1r1c1", "k0n1r1c0", "k0n1r0c4", "k0n1r0c1"] {
        hop(&mut s, to, true)
    }
    let cargo = |s: &Simulation| s.world().get::<CargoTable>().quantity_of(PLAYER_CART, g);
    assert_eq!(
        cargo(&s),
        CARGO,
        "the protected cargo must reach the foreign market"
    );
    order(&mut s, BuyLicense { good: g });
    while !s.scenario_ended() {
        let quantity = cargo(&s);
        if quantity == 0 {
            break;
        }
        let sell = SellGoods { good: g, quantity };
        if s.preview_queued(&sell).error.is_none() {
            s.queue(Box::new(sell));
        }
        tick(&mut s)
    }
    assert_eq!(
        cargo(&s),
        0,
        "licensed jewellery must sell before the ending"
    );
    finish(&mut s, 3);
    let objectives = s.objectives();
    assert!(objectives.iter().all(|goal| goal.done), "{objectives:?}");
}

#[test]
fn missed_delivery_expires_without_reward() {
    let mut s = story::start(1).unwrap();
    for _ in 0..3 {
        tick(&mut s);
    }
    s.accept_contract("order").unwrap();
    finish(&mut s, 1);
    let end = story::view(&s);
    assert_eq!(end["contracts"][0]["expired"], true);
    assert_eq!(end["contracts"][0]["delivered"], false);
    assert!(s.accept_contract("order").is_err());
    assert!(s.objectives().iter().any(|o| !o.done));
    assert_eq!(story::view(&s), end);
}

//! Exercise the authored chapter objectives through the native client.
use crate::{
    journey,
    session::{Request, Session},
    story,
};
use fes_data::money::LEAST_BOND_PART;
use fes_sim::{
    Simulation,
    agents::{asset_prices::PLAYER_HOLDER, facilities::FacilityTable, securities::ShareTable},
    commands::{Command, bonds::BuyBond, securities::BuyShare},
    scenario::defs::{Effect, Trigger},
    world::NodeTable,
};
use serde_json::{Value, json};

struct Chapter {
    session: Session,
    _directory: tempfile::TempDir,
    key: Value,
    version: Value,
    request_id: u64,
    view: Value,
}

impl Chapter {
    fn open(id: u8) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut chapter = Self {
            session: Session::new(directory.path().join("free-p4-v2.slot")),
            _directory: directory,
            key: Value::Null,
            version: json!(0),
            request_id: 0,
            view: Value::Null,
        };
        let hello = chapter.send("hello", json!({}));
        assert_eq!(hello["ok"], true);
        chapter.key = hello["session"].clone();
        chapter.view = chapter.call("storyStart", json!({"id":id}));
        chapter
    }

    fn send(&mut self, op: &str, payload: Value) -> Value {
        self.request_id += 1;
        let request: Request = serde_json::from_value(json!({
            "id":self.request_id,"session":self.key,"version":self.version,"op":op,"payload":payload
        }))
        .unwrap();
        let mut reply = self.session.handle(request);
        self.version = reply["version"].take();
        reply
    }

    fn call(&mut self, op: &str, payload: Value) -> Value {
        let mut reply = self.send(op, payload);
        assert_eq!(reply["ok"], true, "{op}: {}", reply["error"]);
        reply["value"].take()
    }

    fn turn(&mut self, op: &str, payload: Value) {
        let week = self.view["week"].as_i64().unwrap();
        self.view = self.call(op, payload);
        assert_eq!(self.view["week"], week + 1, "{op} at week {week}");
    }

    fn advance(&mut self) {
        self.turn("advance", json!({}));
    }

    fn good(&self, name: &str) -> &Value {
        self.view["goods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("{name} is missing at {}", self.view["city"]))
    }

    fn trade(&mut self, side: &str, name: &str, quantity: i64) -> Option<i64> {
        let payload = json!({"good":self.good(name)["good"],"qty":quantity,"side":side});
        let version = self.version.clone();
        let quote = self.send("preview", payload.clone());
        assert_eq!(self.version, version);
        if quote["ok"] == false
            && side == "sell"
            && matches!(
                quote["error"]["code"].as_str(),
                Some("no_bidder" | "no_demand")
            )
        {
            return None;
        }
        assert_eq!(quote["ok"], true, "{side} {name}: {}", quote["error"]);
        self.turn(side, payload);
        let row = self.view["ledger"].as_array().unwrap().last().unwrap();
        assert_eq!(row["qty"], quote["value"]["qty"]);
        Some(row["qty"].as_i64().unwrap())
    }

    fn licence(&mut self, op: &str, matches: impl Fn(&Value) -> bool) {
        let action = self.view["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["op"] == op)
            .unwrap();
        let index = action["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|option| matches(&option["args"]))
            .unwrap_or_else(|| panic!("{op} is unavailable at {}", self.view["city"]));
        let payload = json!({"op":op,"index":index});
        let version = self.version.clone();
        self.call("previewCounter", payload.clone());
        assert_eq!(self.version, version);
        self.turn("counter", payload);
    }

    fn hop(&mut self, destination: &str, guards: bool) {
        let target = self.view["atlas"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == destination)
            .unwrap()["id"]
            .clone();
        let plans = self.call(
            "mapRoutes",
            json!({"destination":target,"guards":guards,"insurance":guards}),
        );
        // The chapter Route Book ranks stops by cost, then quotes each leg's recommended way.
        let edges = plans[2]["edges"]
            .as_array()
            .unwrap_or_else(|| panic!("no route from {} to {destination}", self.view["city"]));
        for edge in edges {
            let route = &self.view["atlas"]["routes"][edge.as_u64().unwrap() as usize];
            assert_eq!(route["from"], self.view["node"]);
            let stop = route["to"].clone();
            let payload = json!({"destination":stop,"guards":guards,"insurance":guards});
            let quote = self.call("previewTravel", payload.clone());
            assert_eq!(quote["affordable"], true, "{destination}: {quote}");
            assert!(quote["refusal"].is_null(), "{destination}: {quote}");
            self.turn("travel", payload);
            let departure = self.view["ledger"].as_array().unwrap().last().unwrap();
            assert_eq!(departure["arrivalWeek"], quote["arrivalWeek"]);
            while self.view["journey"]["active"] == true {
                self.advance();
            }
            assert_eq!(self.view["node"], stop);
        }
        assert_eq!(self.view["node"], target);
    }

    fn win(&mut self, id: u8) {
        while self.view["story"]["ended"] == false {
            self.advance();
        }
        let chapter = story::definition(id).unwrap();
        assert_eq!(self.view["story"]["ended"], true);
        assert_eq!(self.view["story"]["statement"]["weeks"], chapter.weeks);
        let objectives = self.view["story"]["objectives"].as_array().unwrap();
        assert_eq!(objectives.len(), chapter.objectives.len());
        for (actual, authored) in objectives.iter().zip(chapter.objectives) {
            assert_eq!(actual["id"], authored.id);
            assert_eq!(actual["done"], true, "{actual}");
        }
        assert_eq!(self.send("advance", json!({}))["ok"], false);
    }
}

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
    let mut c = Chapter::open(1);
    let (produce, tools) = ("produce@mid", "hand_tools@mid");
    assert_eq!(c.trade("buy", produce, 40), Some(40));
    c.hop("k0n0r1c1", false);
    assert_eq!(c.good(produce)["holding"], 40);
    let contract = json!({"contract":"order"});
    let before = c.view["week"].clone();
    c.view = c.call("contract", contract.clone());
    assert_eq!(c.view["week"], before);
    assert_eq!(c.view["story"]["contracts"][0]["accepted"], true);
    let accepted = c.view["story"].clone();
    c.view = c.call("contract", contract);
    assert_eq!(c.view["story"], accepted);
    for waited in 0.. {
        if let Some(sold) = c.trade("sell", produce, 40) {
            assert_eq!(sold, 40);
            break;
        }
        assert!(waited < 8, "produce never sold");
        c.advance();
    }
    assert_eq!(c.trade("buy", tools, 6), Some(6));
    c.hop("k0n0r1c0", false);
    assert_eq!(c.good(produce)["holding"], 0);
    assert_eq!(c.good(tools)["holding"], 6);
    c.hop("k0n0r1c4", true);
    c.advance();
    assert_eq!(c.view["story"]["contracts"][0]["delivered"], true);
    c.win(1);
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
    let mut c = Chapter::open(3);
    let good = "solith_jewellery@mid";
    let id = c.good(good)["good"].as_i64().unwrap() as i32;
    let trace_shelf = |c: &Chapter| {
        let sim = c.session.live_simulation();
        let market = sim.world().get::<fes_sim::economy::MarketStore>();
        let node = c.view["node"].as_u64().unwrap() as usize;
        let cell = market.try_find_cell(node, id).unwrap();
        eprintln!(
            "Turn {}, shelf {}, cash {}",
            sim.turn(),
            c.good(good),
            c.view["balance"]
        );
        for (_, lot) in market.titled_lots().filter(|(index, _)| *index == cell) {
            eprintln!("Seller {:?}, units {}", lot.owner, lot.units);
        }
    };

    // The licence takes a week. Other buyers can take the opening stock in that time.
    let turn = c.session.live_simulation().turn();
    trace_shelf(&c);
    c.licence("BuyTradeLicense", |args| args["kind"] == -1);
    trace_shelf(&c);
    for sale in c.session.live_simulation().world().journal.goods() {
        if sale.turn == turn && sale.good == id {
            eprintln!("Licence week {sale:?}");
        }
    }
    let offered = c.good(good)["stock"].as_i64().unwrap();
    assert!(offered > 0, "no jewellery after the trade licence");
    let bought = c.trade("buy", good, offered).unwrap();
    assert!((1..=offered).contains(&bought));
    assert_eq!(c.good(good)["holding"], bought);
    eprintln!(
        "Bought {bought} of {offered}, statement {}",
        c.view["story"]["statement"]
    );
    for to in ["k0n1r1c1", "k0n1r1c0", "k0n1r0c4", "k0n1r0c1"] {
        c.hop(to, true);
    }
    assert_eq!(
        c.good(good)["holding"],
        bought,
        "the protected cargo must reach the foreign market"
    );
    let jewellery: Vec<Value> = c.view["goods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| {
            row["name"]
                .as_str()
                .unwrap()
                .starts_with("solith_jewellery@")
        })
        .map(|row| row["good"].clone())
        .collect();
    c.licence("BuyLicense", |args| jewellery.contains(&args["good"]));
    eprintln!("Before sales {}", c.view["story"]["statement"]);
    let mut remaining = bought;
    while c.view["story"]["ended"] == false {
        if remaining > 0
            && let Some(sold) = c.trade("sell", good, remaining)
        {
            assert!((1..=remaining).contains(&sold));
            remaining -= sold;
            eprintln!(
                "Sold {} of {bought}, statement {}",
                bought - remaining,
                c.view["story"]["statement"]
            );
        } else {
            c.advance();
        }
    }
    eprintln!(
        "Final sold {} of {bought}, statement {}, objectives {}",
        bought - remaining,
        c.view["story"]["statement"],
        c.view["story"]["objectives"]
    );
    assert!(remaining < bought, "no licensed jewellery sold abroad");
    assert_eq!(c.good(good)["holding"], remaining);
    c.win(3);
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

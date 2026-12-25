//! Each playthrough makes decisions from its own previews and holdings.
use super::*;
use fes_sim::commands::bonds::BuyBond;
use fes_sim::commands::licenses::{BuyLicense, BuyTradeLicense};
use fes_sim::commands::securities::{BuyShare, SellShare};
use fes_sim::preview::CommandPreview;
use fes_sim::scenario::script::Keys;
use fes_sim::scenario::ObjectiveView;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{PlayerCommand, RejectReason};

#[derive(Debug, PartialEq, Eq)]
pub struct PlayedWeek {
    pub turn: i32,
    pub previews: Vec<(PlayerCommand, CommandPreview)>,
    pub queued: Vec<PlayerCommand>,
    pub events: Vec<E>,
    pub sections: Vec<(String, usize, u64)>,
    pub objectives: Vec<ObjectiveView>,
    pub statement: StatementView,
}

struct Play<'a> {
    sim: &'a mut Simulation,
    record: Option<&'a mut Vec<PlayedWeek>>,
    previews: Vec<(PlayerCommand, CommandPreview)>,
    events: Vec<E>,
}

#[test]
fn play_returns_the_preview_refusal() {
    let mut sim = crate::common::build_sample(&[]);
    let sale = SellGoods {
        good: 0,
        quantity: 0,
    };
    let refusal = sim.preview(&sale).reject().expect("refused");
    assert_eq!(Play::new(&mut sim, None).preview(&sale), Some(refusal));
}

impl<'a> Play<'a> {
    fn new(sim: &'a mut Simulation, record: Option<&'a mut Vec<PlayedWeek>>) -> Self {
        let mut play = Self {
            sim,
            record,
            previews: vec![],
            events: vec![],
        };
        play.capture(vec![], &[]);
        play
    }

    fn capture(&mut self, queued: Vec<PlayerCommand>, events: &[E]) {
        let Some(record) = &mut self.record else {
            return;
        };
        let (_, sections) = fes_save::read_save(&self.sim.save()).expect("scenario save");
        record.push(PlayedWeek {
            turn: self.sim.turn(),
            previews: std::mem::take(&mut self.previews),
            queued,
            events: events.to_vec(),
            sections: sections
                .into_iter()
                .map(|s| {
                    let hash = fes_save::section_hash(&s);
                    (s.key, s.bytes.len(), hash)
                })
                .collect(),
            objectives: self.sim.objectives(),
            statement: statement(self.sim),
        });
    }

    fn preview(&mut self, cmd: &dyn Command) -> Option<RejectReason> {
        let preview = self.sim.preview_queued(cmd);
        let error = preview.error.clone();
        if self.record.is_some() {
            self.previews.push((
                PlayerCommand::from_command(cmd).expect("preview command"),
                preview,
            ));
        }
        error
    }

    fn order(&mut self, cmd: impl Command) {
        assert_eq!(self.preview(&cmd), None, "command refused");
        self.sim.queue(Box::new(cmd));
    }

    fn step(&mut self) {
        let queued = if self.record.is_some() {
            self.sim
                .context()
                .commands
                .queued()
                .iter()
                .map(|c| PlayerCommand::from_command(c.as_ref()).expect("queued command"))
                .collect()
        } else {
            vec![]
        };
        let events = week(self.sim);
        self.capture(queued, &events);
        self.events.extend(events);
    }

    fn hop(&mut self, to: &str, protected: bool) {
        self.order(Travel {
            destination: node(self.sim, to),
            way: None,
            guards: protected,
            insurance: protected,
        });
        self.step();
        for _ in 0..8 {
            if !player(self.sim).is_travelling() {
                return;
            }
            self.step();
        }
        panic!("still travelling");
    }

    fn finish(mut self) -> Vec<E> {
        while !self.sim.scenario_ended() {
            self.step();
        }
        self.events
    }

    fn buy(&mut self, good: i32, quantity: i32) {
        self.order(BuyGoods {
            good,
            quantity,
            pay_from_deposit: false,
        });
    }

    fn wait_for_bid(&mut self, good: i32) {
        for _ in 0..8 {
            if self.preview(&SellGoods { good, quantity: 1 }).is_none() {
                return;
            }
            self.step();
        }
        panic!("no executable bid for good {good} in eight weeks");
    }

    fn contract(&mut self) {
        let produce = good(self.sim, "produce");
        let tools = good(self.sim, "hand_tools");
        self.buy(produce, PRODUCE);
        self.hop(TOWN, false);
        assert_eq!(held(self.sim, produce), PRODUCE);
        assert!(
            dialogs(&self.events).iter().any(|d| d.0 == "offer"),
            "offer at the town"
        );
        self.sim.accept_contract("order").expect("accept");
        self.wait_for_bid(produce);
        self.order(SellGoods {
            good: produce,
            quantity: PRODUCE,
        });
        self.buy(tools, ORDER);
        self.hop(REGION, false);
        assert_eq!(
            held(self.sim, produce),
            0,
            "the town accepted the full first load"
        );
        assert_eq!(held(self.sim, tools), ORDER);
    }

    fn abroad(&mut self, protected: bool) -> i32 {
        let g = good(self.sim, "solith_jewellery");
        self.order(BuyTradeLicense { kind: -1 });
        self.buy(g, CARGO);
        for to in ROUTE.into_iter().chain([MARKET]) {
            self.hop(to, protected);
        }
        g
    }
}

pub const TOWN: &str = "k0n0r0c1";
pub const REGION: &str = "k0n0r0";
pub const DEST: &str = "k0n0r0c0";
pub const ORDER: i32 = 6;
pub const PRODUCE: i32 = 40;

pub fn to_the_contract(sim: &mut Simulation) -> Vec<E> {
    let mut play = Play::new(sim, None);
    play.contract();
    play.events
}

pub struct Venture {
    pub events: Vec<E>,
    pub initial_payment: i64,
    pub returned: i64,
    pub encounter: E,
    pub delivered: bool,
    pub weeks_to_goal: i32,
    pub goal_coins: i64,
    pub delivery_end: usize,
}

pub fn golden_s1(sim: &mut Simulation, record: Option<&mut Vec<PlayedWeek>>) -> Venture {
    let opening_turn = sim.turn();
    let mut p = Play::new(sim, record);
    p.contract();
    let initial_payment = p
        .events
        .iter()
        .filter_map(|e| match e {
            E::GoodsTraded(t) if t.turn == opening_turn && t.bought => {
                Some(i64::from(t.filled) * i64::from(t.price))
            }
            _ => None,
        })
        .sum();
    let records = p.sim.world().journal.records();
    let last_purchase = records
        .iter()
        .rposition(|entry| {
            entry.payer == Account::Player(0)
                && entry.turn == opening_turn
                && entry.kind == TransferKind::Purchase
        })
        .expect("purchase cash posted");
    let buyer = Account::Group(0);
    let returned = records[last_purchase + 1..]
        .iter()
        .filter(|entry| {
            entry.payer == buyer
                && entry.payee == buyer
                && entry.turn == opening_turn
                && entry.kind == TransferKind::Withdraw
        })
        .map(|entry| entry.amount)
        .sum();
    let before = p.events.len();
    p.hop(DEST, true);
    let encounter = p.events[before..]
        .iter()
        .find(|e| matches!(e, E::TripEncounter(_)))
        .cloned()
        .expect("the scripted raid");
    p.step();
    Venture {
        initial_payment,
        returned,
        encounter,
        delivered: p.sim.scenario_contracts()[0].delivered,
        weeks_to_goal: statement(p.sim).weeks,
        goal_coins: coins(p.sim),
        delivery_end: p.events.len(),
        events: p.finish(),
    }
}

/// The row of the one company the scenario's effects are about.
pub fn workshop(sim: &Simulation) -> i32 {
    let events = def("s2_shares_and_bonds").events;
    let effects = events.iter().flat_map(|event| &event.effects);
    let mut keys: Vec<_> = effects.filter_map(|effect| effect.company()).collect();
    keys.dedup();
    let [key] = keys[..] else {
        panic!("one company: {keys:?}");
    };
    Keys(sim.context()).facility(key).expect("workshop")
}
pub const GOLDEN_SHARES: i32 = 20;
pub struct Investments {
    pub events: Vec<E>,
    pub face: i64,
    pub rumour_end: usize,
}
pub fn golden_s2(sim: &mut Simulation, record: Option<&mut Vec<PlayedWeek>>) -> Investments {
    let mut p = Play::new(sim, record);
    let facility = workshop(p.sim);
    p.order(BuyShare {
        facility,
        count: GOLDEN_SHARES,
    });
    while statement(p.sim).weeks < 7 {
        p.step();
    }
    let rumour_end = p.events.len();
    p.order(SellShare {
        facility,
        count: GOLDEN_SHARES,
    });
    while statement(p.sim).weeks < 9 {
        p.step();
    }
    let face = coins(p.sim) / 100 * 100;
    p.order(BuyBond {
        issuer: -1,
        amount: face,
    });
    Investments {
        face,
        rumour_end,
        events: p.finish(),
    }
}

pub const ROUTE: [&str; 5] = ["k0n0r0", "k0n0", "k0", "k0n1", "k0n1r0"];
const MARKET: &str = "k0n1r0c1";
pub const CARGO: i32 = 8;
pub fn abroad(sim: &mut Simulation, protected: bool, ev: &mut Vec<E>) -> i32 {
    let mut play = Play::new(sim, None);
    let g = play.abroad(protected);
    ev.extend(play.events);
    g
}
pub struct Abroad {
    pub events: Vec<E>,
    pub guarded: i32,
    pub units_sold: i32,
    pub at_sale: StatementView,
}
pub fn golden_s3(sim: &mut Simulation, record: Option<&mut Vec<PlayedWeek>>) -> Abroad {
    let mut p = Play::new(sim, record);
    let g = p.abroad(true);
    let guarded = held(p.sim, g);
    p.order(BuyLicense { good: g });
    while held(p.sim, g) > 0 && !p.sim.scenario_ended() {
        let sale = SellGoods {
            good: g,
            quantity: held(p.sim, g),
        };
        if p.preview(&sale).is_none() {
            p.sim.queue(Box::new(sale));
        }
        p.step();
    }
    let units_sold = p
        .events
        .iter()
        .filter_map(|e| match e {
            E::GoodsTraded(t) if !t.bought && t.good == g => Some(t.filled),
            _ => None,
        })
        .sum();
    Abroad {
        guarded,
        units_sold,
        at_sale: statement(p.sim),
        events: p.finish(),
    }
}

/// The missing-hold control can stop at a refused preview, unlike golden play.
pub fn opening_week(sim: &mut Simulation) -> Vec<PlayedWeek> {
    let mut record = Vec::new();
    let mut play = Play::new(sim, Some(&mut record));
    let purchase = BuyGoods {
        good: good(play.sim, "produce"),
        quantity: PRODUCE,
        pay_from_deposit: false,
    };
    if play.preview(&purchase).is_none() {
        play.sim.queue(Box::new(purchase));
    }
    play.step();
    record
}

//! The planned journey over the tiles to a settlement (tile territory, spec 7.4): three ways to
//! choose from, all paid at departure.
use super::support::player;
use super::travel::{pay_premium, TripRisk};
use super::walk::pay_bill;
use super::walk::rules::{Bill, Toll, WalkRules};
use crate::agents::player::{Journey, PlayerState, Walk};
use crate::agents::regional_guilds::names::carrying::MakersPart;
use crate::agents::trip_insurance::player_cover;
use crate::commands::{Command, CommandResult, RejectCode as Code, RejectReason};
use crate::context::SimContext;
use crate::economy::CurrencyState;
use crate::scenario::rules::{roads_only, stop_before, take_raid};
use crate::world::way_search::{recommend, Ground, Tolerance, WayMarks, WaySearch, WaySum};
use crate::world::{Criterion, NodeTable, WayCost};
use fes_core::Fx;
use std::collections::BTreeMap;

/// The player set off on a planned way; its tolls are told one by one in `TollPaid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct JourneyStarted {
    pub destination: i32,
    pub arrival_turn: i32,
    pub carriage: i64,
    pub base_fee: i64,
    pub guards: i64,
    pub insurance: i64,
    /// The continent whose coin the four are in.
    pub currency: i32,
    pub turn: i32,
}

/// One of the ways to a settlement, with all that is paid at departure.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlannedWay {
    /// It is the best by this.
    pub by: Criterion,
    /// From the settlement left to the destination, both included.
    pub tiles: Vec<i32>,
    pub weeks: i32,
    /// These four in the coin of `currency`.
    pub carriage: i64,
    pub base_fee: i64,
    pub guards: i64,
    pub insurance: i64,
    /// The merchant guild that insures; `None` for the people of the settlement left.
    pub insurer: Option<i32>,
    pub currency: i32,
    /// (node, coins in its coin): the regions entered by road in the order of the way, then the
    /// surcharge of the destination.
    pub tolls: Vec<(i32, i64)>,
    /// (tile, coins): the tolls of regions entered without a gate, which nobody asks for.
    pub untolled: Vec<(u32, i64)>,
    /// To the makers of named goods that leave their region, in the coin of `currency`.
    pub makers: Vec<MakersPart>,
    /// The danger of the tiles, raw `Fx`, and the chance of an encounter with this cart.
    pub danger: i64,
    pub encounter_chance: i64,
    /// Road from end to end; other ways are not insured.
    pub insurable: bool,
    /// (kind, nation node) of the trade licences the cart needs; the player has them all.
    pub licences: Vec<(i32, i32)>,
    pub affordable: bool,
}

impl PlannedWay {
    fn bill(&self) -> Bill {
        let toll = |&(node, coins): &(i32, i64)| Toll { node, coins };
        Bill {
            carriage: self.carriage,
            base_fee: self.base_fee,
            guards: self.guards,
            insurance: self.insurance,
            tolls: self.tolls.iter().map(toll).collect(),
            untolled: self.untolled.clone(),
            makers: self.makers.clone(),
        }
    }
}

fn refuse(code: Code, text: &str) -> RejectReason {
    RejectReason::new(code, &[], text)
}

/// The tiles as the search of a way sees them.
struct Tiles<'a> {
    planner: &'a Planner<'a>,
    /// Whether a border needs the licence of the nation left.
    licensed: bool,
    tolls: BTreeMap<i32, i64>,
}

impl Tiles<'_> {
    /// In the coin of the settlement left.
    fn toll(&mut self, region: i32) -> i64 {
        if let Some(&toll) = self.tolls.get(&region) {
            return toll;
        }
        let toll = self.planner.rules.toll(region);
        let toll = self.planner.at_home(region, toll);
        self.tolls.insert(region, toll);
        toll
    }

    /// A step of the way; `None` over water, where a licence is missing and off the road where the
    /// way must keep to it.
    fn step(&mut self, from: Walk, to: i32) -> Option<(Walk, WaySum)> {
        let Planner {
            rules, destination, ..
        } = self.planner;
        let stride = rules.stride(from, to)?;
        if self.planner.roads_only && !stride.by_road {
            return None;
        }
        let mut coins = stride.base_fee;
        if let Some(gate) = stride.gate {
            let open = !self.licensed || rules.check_licence(gate).is_ok();
            coins += open.then(|| self.toll(gate.region))?;
        }
        if to == self.planner.end && stride.by_road {
            let due = rules.surcharge(*destination);
            coins += self.planner.at_home(*destination, due);
        }
        let sum = WaySum {
            cost: stride.cost,
            danger: stride.danger,
            coins,
        };
        Some((stride.place, sum))
    }
}

impl Ground for Tiles<'_> {
    type Place = Walk;

    fn steps(&mut self, from: Walk) -> Vec<(Walk, WaySum)> {
        let near = self.planner.rules.neighbours(from.tile);
        near.filter_map(|to| self.step(from, to)).collect()
    }

    fn is_end(&self, place: Walk) -> bool {
        place.tile == self.planner.end
    }
}

/// What a planned journey from the player's settlement to `destination` offers.
pub(crate) struct Planner<'a> {
    ctx: &'a SimContext,
    rules: WalkRules<'a>,
    start: Walk,
    end: i32,
    destination: i32,
    order: [Criterion; 3],
    guards: bool,
    insurance: bool,
    roads_only: bool,
}

impl<'a> Planner<'a> {
    pub fn new(
        ctx: &'a SimContext,
        destination: i32,
        order: [Criterion; 3],
        guards: bool,
        insurance: bool,
    ) -> Result<Self, RejectReason> {
        let rules = WalkRules::new(ctx)
            .ok_or_else(|| refuse(Code::NotOffered, "This map has no tiles to walk on."))?;
        if !Criterion::ALL
            .iter()
            .all(|criterion| order.contains(criterion))
        {
            return Err(refuse(Code::Other, "The order names each criterion once."));
        }
        let start = rules.start(false)?.place;
        if player(ctx).walk.is_some() {
            let text = "A journey is planned in a settlement.";
            return Err(refuse(Code::Travelling, text));
        }
        if player(ctx).week.way.half_permille() > 0 {
            return Err(refuse(
                Code::WeekSpent,
                "A full week is needed to depart after walking.",
            ));
        }
        rules.check_load()?;
        let nodes = ctx.services.get::<NodeTable>();
        let known = (0..nodes.count() as i32).contains(&destination);
        let end = known.then(|| rules.settled(destination)).flatten();
        let Some(end) = end.map(|end| end.tile).filter(|&end| end != start.tile) else {
            return Err(refuse(Code::Other, "Unknown destination."));
        };
        if nodes.continent[destination as usize] != rules.currency {
            let text = "The destination is on another continent.";
            return Err(refuse(Code::Other, text));
        }
        Ok(Self {
            ctx,
            rules,
            start,
            end,
            destination,
            order,
            guards,
            insurance,
            roads_only: roads_only(&ctx.services),
        })
    }

    /// The best way by `first` among those the player has the licences for.
    pub fn way(&self, first: Criterion) -> Result<PlannedWay, RejectReason> {
        if let Some(way) = self.search(first, true) {
            let way = self.quote(first, &way);
            self.check_stop(&way.tiles)?;
            return Ok(way);
        }
        Err(match self.search(first, false) {
            Some(_) => {
                let text = "Every way there needs a trade license that is missing.";
                refuse(Code::NoLicence, text)
            }
            None => refuse(Code::Other, "No way over land to the destination."),
        })
    }

    /// A scripted warning of a raid on the way comes before the journey.
    fn check_stop(&self, way: &[i32]) -> Result<(), RejectReason> {
        let Some(stop) = stop_before(&self.ctx.services, way) else {
            return Ok(());
        };
        let key = self.ctx.services.get::<NodeTable>().key_of(stop);
        let text = format!("Stop at {key} first and ask about the road ahead.");
        let node = [("node", i64::from(stop))];
        Err(RejectReason::new(Code::ScenarioUnsupported, &node, text))
    }

    fn search(&self, first: Criterion, licensed: bool) -> Option<Vec<Walk>> {
        let mut tiles = Tiles {
            planner: self,
            licensed,
            tolls: BTreeMap::new(),
        };
        let search = WaySearch::by(first, self.order, self.rules.units());
        search.best(&mut tiles, self.start)
    }

    fn quote(&self, by: Criterion, way: &[Walk]) -> PlannedWay {
        let (rules, config) = (&self.rules, &self.ctx.services.database.config);
        let (mut cost, mut danger) = (WayCost::default(), Fx::ZERO);
        let (mut bill, mut licences) = (Bill::default(), Vec::new());
        let (mut insurable, mut by_road, mut insurer) = (true, false, None);
        for pair in way.windows(2) {
            let stride = rules.stride(pair[0], pair[1].tile);
            let stride = stride.expect("a step of the search");
            cost += stride.cost;
            danger = danger + stride.danger;
            bill.base_fee += stride.base_fee;
            by_road = stride.by_road;
            rules.charge_makers(&mut bill, (pair[0].region, stride.place.region));
            insurable &= by_road;
            if let Some(gate) = stride.gate {
                rules.charge(&mut bill, gate.region, rules.toll(gate.region));
                licences.extend(rules.licence(gate));
            }
            rules.note_untolled(&mut bill, &stride);
        }
        if by_road {
            let due = rules.surcharge(self.destination);
            rules.charge(&mut bill, self.destination, due);
        }
        licences.sort_unstable();
        licences.dedup();
        let sum = WaySum {
            cost,
            danger,
            coins: 0,
        };
        bill.carriage = sum.price(rules.units());
        let value = rules.value_at(self.destination);
        let value_here = self.at_home(self.destination, value);
        if self.guards {
            bill.guards = rules.guards_for(value_here);
        }
        if self.insurance && insurable {
            let SimContext {
                world, services, ..
            } = self.ctx;
            let standard = config.insurance_premium.mul_int(value_here);
            let ends = (rules.payee, self.destination);
            (insurer, bill.insurance) = player_cover(world, services, ends, standard);
        }
        PlannedWay {
            by,
            tiles: way.iter().map(|place| place.tile).collect(),
            weeks: cost.weeks(),
            carriage: bill.carriage,
            base_fee: bill.base_fee,
            guards: bill.guards,
            insurance: bill.insurance,
            insurer,
            currency: rules.currency,
            danger: danger.raw(),
            encounter_chance: rules.chance(danger, value, self.guards).raw(),
            insurable,
            licences,
            affordable: rules.affordable(&[&bill]),
            tolls: bill.tolls.iter().map(|t| (t.node, t.coins)).collect(),
            untolled: bill.untolled,
            makers: bill.makers,
        }
    }

    /// Coins of `node` in the coin of the settlement left.
    fn at_home(&self, node: i32, coins: i64) -> i64 {
        let there = self.ctx.services.get::<NodeTable>().continent[node as usize];
        let currencies = self.ctx.world.get::<CurrencyState>();
        currencies.convert(coins, there as usize, self.rules.currency as usize)
    }

    /// Which of `ways` the player's order recommends (spec 7.4).
    pub fn recommended(&self, ways: &[PlannedWay; 3]) -> Criterion {
        let config = &self.ctx.services.database.config;
        let marks = |way: &PlannedWay| {
            let tolls = way.tolls.iter();
            let tolls: i64 = tolls.map(|&(node, coins)| self.at_home(node, coins)).sum();
            WayMarks {
                price: way.carriage + way.base_fee + tolls,
                weeks: way.weeks,
                danger: Fx::from_raw(way.danger),
            }
        };
        let marks: Vec<WayMarks> = ways.iter().map(marks).collect();
        let danger = i64::from(config.journey_danger_tolerance_permille);
        let tolerance = Tolerance {
            price_permille: i64::from(config.journey_cost_tolerance_permille),
            danger: Fx::from_permille(danger),
        };
        let at = recommend(&marks, self.order, tolerance);
        ways[at.expect("three ways")].by
    }
}

/// Sets off to a settlement of the same land by one of the three ways, as quoted. No turning; all
/// is paid at departure and never refunded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedJourney {
    pub destination: i32,
    /// The cheapest, the fastest or the safest way.
    pub way: Criterion,
    /// The order the ways were quoted with: it chooses among equal ones.
    pub order: [Criterion; 3],
    pub guards: bool,
    pub insurance: bool,
}

impl PlannedJourney {
    fn plan(&self, ctx: &SimContext) -> Result<PlannedWay, RejectReason> {
        let planner = Planner::new(
            ctx,
            self.destination,
            self.order,
            self.guards,
            self.insurance,
        )?;
        let way = planner.way(self.way)?;
        if self.insurance && !way.insurable {
            let text = "Only a way by road from end to end is insured.";
            return Err(refuse(Code::Other, text));
        }
        if !way.affordable {
            return Err(refuse(Code::NoFunds, "Not enough coins for the journey."));
        }
        Ok(way)
    }
}

impl Command for PlannedJourney {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match self.plan(ctx) {
            Ok(_) => CommandResult::Ok,
            Err(reason) => CommandResult::Rejected(reason),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Ok(way) = self.plan(ctx) else {
            return;
        };
        let turn = ctx.turn();
        let arrival_turn = turn + way.weeks;
        ctx.events.publish(JourneyStarted {
            destination: self.destination,
            arrival_turn,
            carriage: way.carriage,
            base_fee: way.base_fee,
            guards: way.guards,
            insurance: way.insurance,
            currency: way.currency,
            turn,
        });
        pay_bill(ctx, &way.bill());
        let insured = self.insurance.then_some((way.insurer, way.insurance));
        let insurer = insured.and_then(|cover| pay_premium(ctx, cover));
        let player = ctx.world.get_mut::<PlayerState>();
        player.travel_destination = self.destination;
        player.arrival_turn = arrival_turn;
        player.week_spent = true;
        let risk = TripRisk {
            destination: self.destination,
            guards: self.guards,
            insurer,
            chance: way.encounter_chance,
            currency: way.currency,
        };
        let raid = take_raid(&mut ctx.services, |routes, raid| {
            raid.is_on(routes, &way.tiles)
        });
        let player = ctx.world.get_mut::<PlayerState>();
        player.journey = Some(Journey {
            tiles: way.tiles,
            weeks: way.weeks,
        });
        risk.meet(ctx, raid);
    }
}

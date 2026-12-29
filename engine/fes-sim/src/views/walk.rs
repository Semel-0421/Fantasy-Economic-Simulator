//! Where the player is on the tiles, and which tiles are in reach (tile territory, spec 7.11).
use crate::agents::player::PlayerState;
use crate::commands::walk::rules::{Bill, WalkRules, Walker};
use crate::commands::walk::{check_free_mode, QueuedWalk, WalkTiles};
use crate::commands::RejectReason;
use crate::world::{LastRegion, NodeTable};
use crate::SimContext;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerPlaceView {
    /// The settlement the player is in, or left or passed last.
    pub node: i32,
    /// The tile the player stands on; that of `node` during a trip, -1 without one.
    pub tile: i32,
    /// The node of the region the player was last in: the next gate asks for it.
    pub region: i32,
    /// On a tile without a settlement or on a trip.
    pub on_the_road: bool,
    /// The settlement the player is on the way to, -1 for none, and the turn of the arrival.
    pub destination: i32,
    pub arrival_turn: i32,
    /// The tiles of a planned journey, both settlements included; empty without one.
    pub way: Vec<i32>,
    /// How many weeks of the way are behind the player, and how many it has; a week waited is
    /// none.
    pub week: i32,
    pub weeks: i32,
    /// The time left for steps this week, in permille of a week: 1000 at its start, 0 when no
    /// order can walk (on a trip, the week decided, the cart overloaded).
    pub left_permille: i32,
    /// The tiles of the walks that wait for the week's advance, in order. A walk that would be
    /// refused now is not among them.
    pub queued_steps: Vec<i32>,
    /// What these steps leave of the time; 0 when they end in a settlement, which ends the week.
    pub queued_left_permille: i32,
}

/// None when the map data has no territory.
pub fn player_place(ctx: &SimContext) -> Option<PlayerPlaceView> {
    let tiles = ctx.services.map.tiles.as_ref()?;
    tiles.land.as_ref()?;
    let player = ctx.world.get::<PlayerState>();
    let nodes = ctx.services.get::<NodeTable>();
    let (tile, region) = player.walk.map_or_else(
        || {
            let key = nodes.key_of(player.node);
            let at = |of: &Option<String>| of.as_deref() == Some(key);
            let tile = tiles.node_key.iter().position(at);
            let region = LastRegion::at(nodes, player.node).0;
            (tile.map_or(-1, |tile| tile as i32), region)
        },
        |walk| (walk.tile, walk.region),
    );
    let journey = player.journey.as_ref();
    let weeks = journey.map_or(0, |journey| journey.weeks);
    let left = player.arrival_turn - ctx.turn();
    let queued = QueuedWalk::of(ctx);
    let time = |walker: &Option<Walker>| walker.as_ref().map_or(0, Walker::left_permille);
    Some(PlayerPlaceView {
        node: player.node,
        tile,
        region,
        on_the_road: player.is_travelling(),
        destination: player.travel_destination,
        arrival_turn: player.arrival_turn,
        way: journey.map_or_else(Vec::new, |journey| journey.tiles.clone()),
        week: (weeks - left).clamp(0, weeks),
        weeks,
        left_permille: time(&queued.start),
        queued_left_permille: if queued.arrives() {
            0
        } else {
            time(&queued.end)
        },
        queued_steps: queued.tiles,
    })
}

/// A tile the player can still reach this week, by the fastest way that is open to the cart.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TileInReach {
    /// The steps from the present tile, for `WalkTiles`; the last is this tile.
    pub way: Vec<i32>,
    /// The time of these steps and what the week leaves after them, in permille of a week.
    pub time_permille: i32,
    pub left_permille: i32,
    /// These three in the coin of `currency`.
    pub carriage: i64,
    pub base_fee: i64,
    pub guards: i64,
    pub currency: i32,
    /// (node, coins in its coin): regions entered by road, and the surcharge of a settlement.
    pub tolls: Vec<(i32, i64)>,
    /// To the makers of named goods that left their region, in the coin of `currency`.
    pub makers: i64,
    /// The chance of an encounter this week with these steps, raw `Fx`.
    pub danger: i64,
    pub affordable: bool,
}

/// The tiles in reach after the steps of `walked`, which this week's orders already hold: all
/// their tiles, and whether one of them hired guards. An order for a way, with guards if `guards`,
/// costs what its row says. Empty for a map without territory.
///
/// The cart is that of the running week: goods that a queued order buys, sells or leaves behind
/// are not counted.
pub fn tiles_in_reach(
    ctx: &SimContext,
    walked: &WalkTiles,
    guards: bool,
) -> Result<Vec<TileInReach>, RejectReason> {
    check_free_mode(ctx)?;
    let Some(rules) = WalkRules::new(ctx) else {
        return Ok(Vec::new());
    };
    rules.check_load()?;
    let mut start = rules.start(walked.guards && !walked.tiles.is_empty())?;
    for &tile in &walked.tiles {
        rules.step(&mut start, tile)?;
    }
    if !walked.tiles.is_empty() && start.settlement >= 0 {
        return Ok(Vec::new()); // The week ends in a settlement.
    }
    let before = std::mem::take(&mut start.bill);
    if guards {
        rules.hire_guards(&mut start);
    }
    let mut found: BTreeMap<i32, TileInReach> = BTreeMap::new();
    let mut open = BinaryHeap::from([Reverse((start.week.way, start.place.tile, Vec::new()))]);
    let mut walkers: BTreeMap<Vec<i32>, Walker> = BTreeMap::from([(Vec::new(), start.clone())]);
    while let Some(Reverse((_, tile, way))) = open.pop() {
        let walker = walkers.remove(&way).expect("an open way has its walker");
        if found.contains_key(&tile) {
            continue;
        }
        for next in rules.neighbours(tile) {
            let mut on = walker.clone();
            if !found.contains_key(&next) && rules.step(&mut on, next).is_ok() {
                let way: Vec<i32> = way.iter().copied().chain([next]).collect();
                open.push(Reverse((on.week.way, next, way.clone())));
                walkers.insert(way, on);
            }
        }
        found.insert(tile, row(&rules, (&start, &before), walker, way));
    }
    found.remove(&start.place.tile);
    Ok(found.into_values().collect())
}

fn row(
    rules: &WalkRules,
    (start, before): (&Walker, &Bill),
    mut walker: Walker,
    way: Vec<i32>,
) -> TileInReach {
    rules.arrive(&mut walker);
    let permille = |walker: &Walker| walker.week.way.half_permille();
    let bill = &walker.bill;
    TileInReach {
        way,
        time_permille: ((permille(&walker) - permille(start) + 1) / 2) as i32,
        left_permille: walker.left_permille(),
        carriage: bill.carriage,
        base_fee: bill.base_fee,
        guards: bill.guards,
        currency: rules.currency,
        tolls: bill.tolls.iter().map(|t| (t.node, t.coins)).collect(),
        makers: bill.makers.iter().map(|part| part.coins).sum(),
        danger: rules
            .encounter_chance(&walker.week, walker.place.region)
            .raw(),
        affordable: rules.affordable(&[before, bill]),
    }
}

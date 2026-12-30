//! What steps over the tiles need and cost, worked out without changing the world. The command,
//! the view and the close of the week read it.
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::development::DevelopmentState;
use crate::agents::licenses::{
    LicenseTable, TRADE_LICENSE_INTERCONTINENTAL, TRADE_LICENSE_INTERNATIONAL,
};
use crate::agents::player::{PlayerState, Walk, WalkWeek};
use crate::agents::production::lines::find_nearest_market;
use crate::agents::purses::PurseState;
use crate::agents::regional_guilds::names::carrying::{MakersPart, SealedCart};
use crate::commands::{RejectCode as Code, RejectReason};
use crate::context::SimContext;
use crate::economy::MarketStore;
use crate::world::{
    Gate, LastRegion, NodeSpecialties, NodeTable, NodeTolls, TileCosts, TileHolders, WayCost,
};
use fes_core::{Fx, GoodId, QualityGrade};
use fes_data::{SimulationConfig, TileMap};

/// A week of tile time in half permille.
const WEEK: i64 = 2000;

fn refuse(code: Code, text: &str) -> RejectReason {
    RejectReason::new(code, &[], text)
}

/// A toll due on the way: that of a region entered at a gate, or the surcharge of a settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Toll {
    pub node: i32,
    /// In the coin of the node's continent.
    pub coins: i64,
}

/// What the steps of one order cost, in the coin of the settlement last left where not said
/// otherwise.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bill {
    pub carriage: i64,
    pub base_fee: i64,
    pub guards: i64,
    /// For a planned journey only, which pays it apart.
    pub insurance: i64,
    pub tolls: Vec<Toll>,
    /// Nobody asks for these: the tolls of regions entered without a gate, by the tile.
    pub untolled: Vec<(u32, i64)>,
    /// To the makers of named goods that left their region.
    pub makers: Vec<MakersPart>,
}

/// One step over the tiles, whatever the week has left.
pub struct Stride {
    /// The place after the step; its base fee counts as paid from the first step by road.
    pub place: Walk,
    pub cost: WayCost,
    /// With what the army leaves of it.
    pub danger: Fx,
    pub by_road: bool,
    pub gate: Option<Gate>,
    /// The region entered without a gate.
    pub slips_into: Option<i32>,
    pub base_fee: i64,
}

/// The player after some steps, and what these cost.
#[derive(Clone, Debug)]
pub struct Walker {
    /// The settlement left or passed before the present tile.
    pub node: i32,
    pub place: Walk,
    pub week: WalkWeek,
    pub bill: Bill,
    /// The settlement on the present tile, -1 for none.
    pub settlement: i32,
    by_road: bool,
}

impl Walker {
    /// What the week has left, in permille of a week, rounded down.
    pub fn left_permille(&self) -> i32 {
        ((WEEK - self.week.way.half_permille()) / 2) as i32
    }
}

pub struct WalkRules<'a> {
    ctx: &'a SimContext,
    config: &'a SimulationConfig,
    nodes: &'a NodeTable,
    tiles: &'a TileMap,
    holders: &'a TileHolders,
    costs: &'a TileCosts,
    cart: Vec<(i32, i32)>,
    sealed: Option<SealedCart<'a>>,
    /// The settlement whose people are paid, and its coin.
    pub payee: i32,
    pub currency: i32,
}

impl<'a> WalkRules<'a> {
    /// None for a map whose tiles have no territory.
    pub fn new(ctx: &'a SimContext) -> Option<Self> {
        let nodes = ctx.services.get::<NodeTable>();
        let payee = ctx.world.get::<PlayerState>().node;
        Some(Self {
            ctx,
            config: &ctx.services.database.config,
            nodes,
            tiles: ctx.services.map.tiles.as_ref()?,
            holders: ctx.services.try_get::<TileHolders>()?,
            costs: ctx.services.try_get::<TileCosts>()?,
            cart: ctx.world.get::<CargoTable>().collect(PLAYER_CART),
            sealed: SealedCart::of(&ctx.world, &ctx.services),
            payee,
            currency: nodes.continent[payee as usize],
        })
    }

    /// The player where it stands, with what this week has used.
    pub fn start(&self, guards: bool) -> Result<Walker, RejectReason> {
        let player = self.ctx.world.get::<PlayerState>();
        if player.travel_destination >= 0 {
            return Err(refuse(Code::Travelling, "Already travelling."));
        }
        if player.week_spent {
            let text = "This week's travel is already decided.";
            return Err(refuse(Code::WeekSpent, text));
        }
        let Some(place) = player.walk.or_else(|| self.settled(player.node)) else {
            return Err(refuse(Code::Other, "The player stands on no tile."));
        };
        let mut walker = Walker {
            node: player.node,
            place,
            week: player.week,
            bill: Bill::default(),
            settlement: if player.walk.is_none() {
                player.node
            } else {
                -1
            },
            by_road: false,
        };
        if guards {
            self.hire_guards(&mut walker);
        }
        Ok(walker)
    }

    /// Guards for the rest of the week; free when this week already has them.
    pub fn hire_guards(&self, walker: &mut Walker) {
        if !walker.week.guards {
            walker.week.guards = true;
            walker.bill.guards += self.guard_price(walker.place.region);
        }
    }

    /// The place of a player in a settlement.
    pub fn settled(&self, node: i32) -> Option<Walk> {
        let key = self.nodes.key_of(node);
        let on = |of: &Option<String>| of.as_deref() == Some(key);
        Some(Walk {
            tile: self.tiles.node_key.iter().position(on)? as i32,
            region: LastRegion::at(self.nodes, node).0,
            fee_paid: false,
        })
    }

    /// The region a player was last in; on the way into a settlement, that of the settlement.
    pub(super) fn region_of(&self, player: &PlayerState) -> i32 {
        let to = player.travel_destination;
        let node = if to >= 0 { to } else { player.node };
        let settled = LastRegion::at(self.nodes, node).0;
        player.walk.map_or(settled, |walk| walk.region)
    }

    pub fn neighbours(&self, tile: i32) -> impl Iterator<Item = i32> + '_ {
        let near = self.tiles.neighbours(tile as usize);
        near.map(|tile| tile as i32)
    }

    /// One step to a tile beside the present one; a refused step leaves `walker` unusable.
    pub fn step(&self, walker: &mut Walker, to: i32) -> Result<(), RejectReason> {
        let from = walker.place.tile;
        if !self.neighbours(from).any(|tile| tile == to) {
            return Err(refuse(Code::Other, "The tile is not beside the last one."));
        }
        let Some(stride) = self.stride(walker.place, to) else {
            return Err(refuse(Code::Other, "There is water on the way."));
        };
        let cost = stride.cost;
        let left = WEEK - walker.week.way.half_permille();
        if cost.half_permille() > left {
            let args = [
                ("left_permille", left / 2),
                ("needed_permille", (cost.half_permille() + 1) / 2),
            ];
            let text = "The step is longer than what is left of the week.";
            return Err(RejectReason::new(Code::WeekSpent, &args, text));
        }
        if let Some(gate) = stride.gate {
            self.check_licence(gate)?;
            self.charge(&mut walker.bill, gate.region, self.toll(gate.region));
        }
        self.note_untolled(&mut walker.bill, &stride);
        self.charge_makers(&mut walker.bill, (walker.place.region, stride.place.region));
        walker.bill.base_fee += stride.base_fee;
        let before = walker.week.charge();
        walker.week.way += cost;
        walker.week.danger = walker.week.danger + stride.danger;
        walker.bill.carriage += self.units() * (walker.week.charge() - before);
        if walker.settlement >= 0 {
            walker.node = walker.settlement;
        }
        walker.place = stride.place;
        walker.by_road = stride.by_road;
        let key = self.tiles.node_key[to as usize].as_deref();
        let settlement = key.and_then(|key| self.nodes.try_find(key));
        walker.settlement = settlement.map_or(-1, |node| node.0);
        walker.place.fee_paid &= walker.settlement < 0;
        Ok(())
    }

    /// The step from `from` to the tile `to` beside it; `None` over water.
    pub fn stride(&self, from: Walk, to: i32) -> Option<Stride> {
        let (at, tile) = (from.tile as usize, to as usize);
        let cost = self.costs.step(at, tile)?;
        let by_road = self.costs.is_road(at, tile);
        let mut last = LastRegion(from.region);
        let border = last.enter(self.nodes, self.holders, tile);
        let has_gate = self.costs.has_gate(at, tile);
        let owes_fee = by_road && !from.fee_paid;
        Some(Stride {
            place: Walk {
                tile: to,
                region: last.0,
                fee_paid: from.fee_paid || by_road,
            },
            cost,
            danger: cost.danger() * self.army(tile),
            by_road,
            gate: border.filter(|_| has_gate),
            slips_into: border.filter(|_| !has_gate).map(|border| border.region),
            base_fee: i64::from(self.config.road_base_fee) * i64::from(owes_fee),
        })
    }

    /// Ends the order on the present tile: a settlement reached by road takes its surcharge.
    pub fn arrive(&self, walker: &mut Walker) {
        if walker.settlement >= 0 && walker.by_road {
            let due = self.surcharge(walker.settlement);
            self.charge(&mut walker.bill, walker.settlement, due);
        }
    }

    pub fn units(&self) -> i64 {
        self.cart.iter().map(|&(_, units)| i64::from(units)).sum()
    }

    /// The kind and the nation of the licence that the cart needs at `gate`.
    pub fn licence(&self, gate: Gate) -> Option<(i32, i32)> {
        let continent = |node: i32| self.nodes.continent[node as usize];
        let asked = gate.leaves >= 0 && self.units() > 0;
        asked.then(|| {
            let kind = if continent(gate.leaves) == continent(gate.region) {
                TRADE_LICENSE_INTERNATIONAL
            } else {
                TRADE_LICENSE_INTERCONTINENTAL
            };
            (kind, gate.leaves)
        })
    }

    pub fn check_licence(&self, gate: Gate) -> Result<(), RejectReason> {
        let licences = self.ctx.world.get::<LicenseTable>();
        let missing = self
            .licence(gate)
            .is_some_and(|(kind, nation)| !licences.is_valid(kind, nation, self.ctx.turn()));
        let text = "Carrying cargo out of this nation needs its trade license.";
        (!missing)
            .then_some(())
            .ok_or_else(|| refuse(Code::NoLicence, text))
    }

    /// The toll of a region on the cart, in the coin there.
    pub fn toll(&self, region: i32) -> i64 {
        let rate = self.ctx.services.get::<NodeTolls>().tariff[region as usize];
        let core = self.nodes.core[region as usize];
        self.priced(core).map(|(_, value)| share(rate, value)).sum()
    }

    /// What a settlement takes on goods it is known for when they come by road.
    pub fn surcharge(&self, node: i32) -> i64 {
        let services = &self.ctx.services;
        let rate = services.get::<NodeTolls>().specialty_surcharge[node as usize];
        let special = self.special_categories(node);
        let due = self.priced(node).filter(|&(good, _)| {
            let category = services.database.good(GoodId(good)).category_index;
            special.contains(&category)
        });
        due.map(|(_, value)| share(rate, value)).sum()
    }

    fn special_categories(&self, node: i32) -> Vec<i32> {
        let services = &self.ctx.services;
        let goods = services.get::<NodeSpecialties>();
        let start = goods.start[node as usize] as usize;
        let own = &goods.base_good[start..start + goods.count[node as usize] as usize];
        let category = |&base: &i32| {
            let good = GoodId::from(base, QualityGrade::Low);
            services.database.good(good).category_index
        };
        own.iter().map(category).collect()
    }

    /// What the named goods of the cart owe between two regions, by road or not.
    pub fn charge_makers(&self, bill: &mut Bill, (from, to): (i32, i32)) {
        let cart = self.sealed.as_ref().filter(|_| from != to && from >= 0);
        let parts = cart.map(|cart| cart.leaves((from, to), self.currency));
        bill.makers.extend(parts.into_iter().flatten());
    }

    /// The toll of a region entered without a gate.
    pub fn note_untolled(&self, bill: &mut Bill, stride: &Stride) {
        let entered = stride.slips_into.map(|region| self.toll(region));
        let tile = stride.place.tile as u32;
        bill.untolled.extend(entered.map(|coins| (tile, coins)));
    }

    pub fn charge(&self, bill: &mut Bill, node: i32, coins: i64) {
        if coins > 0 {
            bill.tolls.push(Toll { node, coins });
        }
    }

    /// The goods of the cart with their value at the prices of `town`; a good without a market
    /// there has none.
    fn priced(&self, town: i32) -> impl Iterator<Item = (i32, i64)> + '_ {
        let markets = self.ctx.world.get::<MarketStore>();
        self.cart.iter().filter_map(move |&(good, units)| {
            let (_, cell) = find_nearest_market(self.nodes, markets, town, good)?;
            Some((good, i64::from(units) * i64::from(markets.price[cell])))
        })
    }

    /// The cargo's value at the prices of the core town of `region`.
    pub(super) fn cargo_value(&self, region: i32) -> i64 {
        let town = if region >= 0 {
            self.nodes.core[region as usize]
        } else {
            self.payee
        };
        self.value_at(town)
    }

    /// The cargo's value at the prices of `town`.
    pub fn value_at(&self, town: i32) -> i64 {
        self.priced(town).map(|(_, value)| value).sum()
    }

    /// Guards for the week, at the price of a trip's guards.
    fn guard_price(&self, region: i32) -> i64 {
        self.guards_for(self.cargo_value(region))
    }

    /// Guards for a cargo of `value`.
    pub fn guards_for(&self, value: i64) -> i64 {
        self.config.guard_base_cost + self.config.guard_cost_share.mul_int(value)
    }

    /// What the army of the nation that holds the tile leaves of the danger.
    fn army(&self, tile: usize) -> Fx {
        let nation = self.holders.nation(tile);
        let world = &self.ctx.world;
        let index = world.get::<PurseState>().node_float[nation as usize];
        let security = &world.get::<DevelopmentState>().security;
        let security = usize::try_from(index).ok().and_then(|n| security.get(n));
        security.map_or(Fx::ONE, |&security| Fx::ONE - Fx::from_raw(security))
    }

    /// The chance of an encounter in a week of these steps.
    pub fn encounter_chance(&self, week: &WalkWeek, region: i32) -> Fx {
        self.chance(week.danger, self.cargo_value(region), week.guards)
    }

    /// The chance of an encounter on a way of `danger` with a cargo of `value`.
    pub fn chance(&self, danger: Fx, value: i64, guards: bool) -> Fx {
        let value = Fx::from_ratio(value, self.config.danger_value_scale);
        let mut chance = danger * (Fx::ONE + value);
        if guards {
            chance = chance * (Fx::ONE - self.config.guard_reduction);
        }
        chance.clamp(Fx::ZERO, Fx::ONE)
    }

    /// The cart carries what is in it.
    pub fn check_load(&self) -> Result<(), RejectReason> {
        let markets = self.ctx.world.get::<MarketStore>();
        let cargo = self.ctx.world.get::<CargoTable>();
        let load = cargo.load_of(PLAYER_CART, &markets.good_weight, &markets.good_size);
        let fits = load.0 <= self.config.cart_max_weight && load.1 <= self.config.cart_max_size;
        fits.then_some(())
            .ok_or_else(|| refuse(Code::CartFull, "The cargo does not fit the cart."))
    }

    /// The player has the coins of all the bills together.
    pub fn affordable(&self, bills: &[&Bill]) -> bool {
        let mut due = vec![0; self.ctx.world.get::<PlayerState>().coins.len()];
        for bill in bills {
            let makers: i64 = bill.makers.iter().map(|part| part.coins).sum();
            due[self.currency as usize] +=
                bill.carriage + bill.base_fee + bill.guards + bill.insurance + makers;
            for toll in &bill.tolls {
                due[self.nodes.continent[toll.node as usize] as usize] += toll.coins;
            }
        }
        let coins = &self.ctx.world.get::<PlayerState>().coins;
        coins.iter().zip(due).all(|(&had, due)| due <= had.max(0))
    }
}

fn share(rate: i64, value: i64) -> i64 {
    Fx::from_raw(rate).mul_int(value)
}

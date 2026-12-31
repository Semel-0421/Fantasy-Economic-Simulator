//! Player trips (C# `TravelCommands.cs`, the quote half of `TravelCosts` and `Encounters`).
use super::support::{fail_code, nodes, player};
use crate::agents::buildings::checkpoint::count_untolled;
use crate::agents::cargo::{CargoCapacity, CargoLot, CargoTable, PLAYER_CART};
use crate::agents::development::DevelopmentState;
use crate::agents::intermediation::arrears::record_job_debts;
use crate::agents::intermediation::tax_books::purse_currency;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::licenses::{
    LicenseTable, TRADE_LICENSE_INTERCONTINENTAL, TRADE_LICENSE_INTERNATIONAL,
};
use crate::agents::local_rule::toll::count_toll;
use crate::agents::money_ledger::{pay_from_group, state_account};
use crate::agents::player::PlayerState;
use crate::agents::production::lines::find_nearest_market;
use crate::agents::purses::PurseState;
use crate::agents::regional_guilds::names::carrying::{MakersPart, SealedCart};
use crate::agents::ship::PlayerShip;
use crate::agents::travel_costs::TravelCosts;
use crate::agents::trip_insurance::player_cover;
use crate::commands::RejectCode as Code;
use crate::commands::{Command, CommandResult, RejectReason};
use crate::context::{Services, SimContext};
use crate::economy::settlement::exchange::{
    principal_within, ExchangeBudget, ExchangeFill, ExchangePayment, FeePayer,
};
use crate::economy::{CurrencyState, MarketStore};
use crate::scenario::rules::take_raid;
use crate::scenario::ScenarioRules;
use crate::stats::losses::{CarryingLossCause, CarryingLossKey};
use crate::stats::{transfer, Account, Accrual, TransferKind};
use crate::world::{
    Levy, NodeBanks, NodeSpecialties, NodeTable, NodeTolls, RoadState, RouteHazards, RouteTable,
    Way, WorldState,
};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use std::collections::BTreeMap;

/// C# `EncounterLoss`.
pub const LOSS_NONE: u8 = 0;
pub const LOSS_CASH: u8 = 1;
pub const LOSS_CARGO: u8 = 2;

/// What a trip costs now (C# `TripQuote`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TripQuote {
    pub route: i32,
    /// Route fee in the departure coin.
    pub fee: i64,
    pub fee_continent: i32,
    /// Tolls of the places entered, in the coin there: a travel pass bought at departure, never
    /// refunded (DEC-151).
    pub toll: i64,
    pub toll_continent: i32,
    /// What the makers of named goods get as these leave their region, in the departure coin.
    pub makers: i64,
    pub cargo_units: i32,
    pub passage: i64,
    pub guards: i64,
    pub insurance: i64,
    /// The merchant guild that insures; `None` for the people of the place left, or no insurance.
    pub insurer: Option<i32>,
    /// The cargo's value at the destination's prices, in the toll's coin.
    pub cargo_value: i64,
    /// Raw Fx.
    pub encounter_chance: i64,
}

impl TripQuote {
    /// C# `DepartureCost`.
    pub fn departure_cost(&self) -> i64 {
        self.fee + self.passage + self.guards + self.insurance + self.makers
    }

    /// C# `AffordableWith`.
    pub fn affordable_with(&self, coins: &[i64]) -> bool {
        let (f, t) = (self.fee_continent as usize, self.toll_continent as usize);
        if f == t {
            coins[f] >= self.departure_cost() + self.toll
        } else {
            coins[f] >= self.departure_cost() && coins[t] >= self.toll
        }
    }
}

/// C# `TripOptions`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TripOptions {
    pub guards: bool,
    pub insurance: bool,
    pub own_ship: bool,
}

/// The trip started (C# `TripStarted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TripStarted {
    pub destination: i32,
    pub arrival_turn: i32,
    pub paid: TripQuote,
    pub turn: i32,
}

/// An encounter took cash or cargo, insurance paid some back (C# `TripEncounter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TripEncounter {
    pub destination: i32,
    pub loss: u8,
    pub loss_value: i64,
    pub refund: i64,
    pub turn: i32,
}

fn costs<'a>(world: &'a WorldState, ctx_services: &'a crate::context::Services) -> TravelCosts<'a> {
    TravelCosts {
        config: &ctx_services.database.config,
        routes: ctx_services.get::<RouteTable>(),
        hazards: ctx_services.get::<RouteHazards>(),
        roads: world.get::<RoadState>(),
        development: world.get::<DevelopmentState>(),
        purses: world.get::<PurseState>(),
    }
}

/// C# `TravelCosts.EncounterChance`.
fn encounter_chance(costs: &TravelCosts, route: usize, cargo_value: i64, guards: bool) -> Fx {
    let config = costs.config;
    let mut chance = costs.route_danger(route)
        * (Fx::ONE + Fx::from_ratio(cargo_value, config.danger_value_scale));
    if guards {
        chance = chance * (Fx::ONE - config.guard_reduction);
    }
    if chance.raw() > Fx::ONE_RAW {
        Fx::ONE
    } else if chance.raw() < 0 {
        Fx::ZERO
    } else {
        chance
    }
}

fn is_specialty_category(
    db: &GameDatabase,
    specialties: &NodeSpecialties,
    node: i32,
    category: i32,
) -> bool {
    let start = specialties.start[node as usize];
    let end = start + specialties.count[node as usize];
    (start..end).any(|k| {
        let good = GoodId::from(specialties.base_good[k as usize], QualityGrade::Low);
        db.good(good).category_index == category
    })
}

/// What the cargo owes over a route, by the place that takes it.
fn tolls(
    world: &WorldState,
    services: &crate::context::Services,
    route: usize,
    cargo: &[(i32, i32)],
) -> BTreeMap<i32, i64> {
    let mut due = BTreeMap::new();
    for levy in services.get::<RouteTable>().levies(route) {
        *due.entry(levy.market).or_insert(0) += levy_on(world, services, &levy, cargo);
    }
    due
}

/// What a levy takes of the cargo; of a good without a market near it nothing.
fn levy_on(world: &WorldState, services: &Services, levy: &Levy, cargo: &[(i32, i32)]) -> i64 {
    let db = &services.database;
    let nodes = services.get::<NodeTable>();
    let rates = services.get::<NodeTolls>();
    let specialties = services.get::<NodeSpecialties>();
    let markets = world.get::<MarketStore>();
    let due = |&(good, quantity): &(i32, i32)| {
        let (_, cell) = find_nearest_market(nodes, markets, levy.market, good)?;
        let category = db.good(GoodId(good)).category_index;
        let rate = levy.rate(&rates.tariff, &rates.specialty_surcharge, |node| {
            is_specialty_category(db, specialties, node, category)
        });
        let value = i64::from(quantity) * i64::from(markets.price[cell]);
        Some(Fx::from_raw(rate).mul_int(value))
    };
    cargo.iter().filter_map(due).sum()
}

/// The cargo's value at the prices of `town`; a good without a market there has none.
pub(crate) fn value_at(
    world: &WorldState,
    nodes: &NodeTable,
    town: i32,
    cargo: &[(i32, i32)],
) -> i64 {
    let markets = world.get::<MarketStore>();
    let value = |&(good, units): &(i32, i32)| {
        let (_, cell) = find_nearest_market(nodes, markets, town, good)?;
        Some(i64::from(units) * i64::from(markets.price[cell]))
    };
    cargo.iter().filter_map(value).sum()
}

/// C# `TravelCosts.Quote`.
pub fn quote(
    world: &WorldState,
    services: &crate::context::Services,
    route: usize,
    cargo: &[(i32, i32)],
    options: TripOptions,
) -> TripQuote {
    let db = &services.database;
    let config = &db.config;
    let nodes = services.get::<NodeTable>();
    let routes = services.get::<RouteTable>();
    let (from, to) = (routes.from[route], routes.to[route]);
    let from_continent = nodes.continent[from as usize];
    let to_continent = nodes.continent[to as usize];
    let units: i64 = cargo.iter().map(|&(_, units)| i64::from(units)).sum();
    let value = value_at(world, nodes, to, cargo);
    let toll = tolls(world, services, route, cargo).values().sum();
    let c = costs(world, services);
    let fee = i64::from(routes.base_fee[route]) + c.per_unit_charge(route).mul_int(units);
    let passage = if routes.is_water(route) && !options.own_ship {
        config.passage_base_fee + units * config.passage_per_unit
    } else {
        0
    };
    let value_here =
        world
            .get::<CurrencyState>()
            .convert(value, to_continent as usize, from_continent as usize);
    let guards = if options.guards {
        config.guard_base_cost + config.guard_cost_share.mul_int(value_here)
    } else {
        0
    };
    let (insurer, insurance) = if options.insurance && !routes.is_trail(route) {
        let standard = config.insurance_premium.mul_int(value_here);
        player_cover(world, services, (from, to), standard)
    } else {
        (None, 0)
    };
    TripQuote {
        route: route as i32,
        fee,
        fee_continent: from_continent,
        toll,
        toll_continent: to_continent,
        makers: 0,
        cargo_units: units.min(i64::from(i32::MAX)) as i32,
        passage,
        guards,
        insurance,
        insurer,
        cargo_value: value,
        encounter_chance: encounter_chance(&c, route, value, options.guards).raw(),
    }
}

/// C# `Encounters.Roll`.
pub fn roll_encounter(seed: u64, turn: i32, entity: i32, salt: u32, chance: i64) -> u8 {
    let mut rng = DetRandom::for_key(seed, turn, det_hash::of("agents.encounters"), entity, salt);
    if rng.next_fx01().raw() >= chance {
        return LOSS_NONE;
    }
    if rng.next_int(2) == 0 {
        LOSS_CASH
    } else {
        LOSS_CARGO
    }
}

/// C# `PlayerTrip.TryQuote`.
pub fn try_quote(
    ctx: &SimContext,
    destination: i32,
    way: Option<Way>,
    guards: bool,
    insurance: bool,
) -> Option<TripQuote> {
    let node = player(ctx).node;
    let route = ctx
        .services
        .get::<RouteTable>()
        .trip(node, destination, way)?;
    let cart = ctx.world.get::<CargoTable>().collect(PLAYER_CART);
    let options = TripOptions {
        guards,
        insurance,
        own_ship: ctx.world.get::<PlayerShip>().available_at(node),
    };
    let quote = quote(&ctx.world, &ctx.services, route, &cart, options);
    let makers = makers(ctx, (node, destination), quote.fee_continent);
    Some(TripQuote {
        makers: makers.iter().map(|part| part.coins).sum(),
        ..quote
    })
}

/// What the player owes the makers of the named goods in the cart on the way between two places.
fn makers(ctx: &SimContext, way: (i32, i32), currency: i32) -> Vec<MakersPart> {
    let cart = SealedCart::of(&ctx.world, &ctx.services);
    cart.map_or_else(Vec::new, |cart| cart.leaves(way, currency))
}

/// Pays the makers of named goods in coins of `currency`.
pub(crate) fn pay_makers(ctx: &mut SimContext, parts: &[MakersPart], currency: i32) {
    for part in parts {
        let parties = (Account::Player(currency), part.payee());
        pay_across(ctx, parties, part.coins, TransferKind::MakersPart);
    }
}

/// Why the trip may not have the insurance asked for.
pub(crate) fn no_cover(ctx: &SimContext, q: &TripQuote, insurance: bool) -> Option<RejectReason> {
    let trail = ctx.services.get::<RouteTable>().is_trail(q.route as usize);
    (insurance && trail).then(|| RejectReason::new(Code::Other, &[], "No insurance on a trail."))
}

/// C# `PlayerTrip.Carrier` (DEC-034).
fn carrier(ctx: &SimContext, route: usize) -> CargoCapacity {
    let config = &ctx.services.database.config;
    let ship = ctx.services.get::<RouteTable>().is_water(route)
        && ctx.world.get::<PlayerShip>().available_at(player(ctx).node);
    if ship {
        CargoCapacity {
            max_weight: config.ship_max_weight,
            max_size: config.ship_max_size,
        }
    } else {
        CargoCapacity {
            max_weight: config.cart_max_weight,
            max_size: config.cart_max_size,
        }
    }
}

fn cart_load(world: &WorldState) -> (i64, i64) {
    let markets = world.get::<MarketStore>();
    world
        .get::<CargoTable>()
        .load_of(PLAYER_CART, &markets.good_weight, &markets.good_size)
}

/// C# `PlayerTrip.CargoFits`.
pub fn cargo_fits(ctx: &SimContext, route: usize) -> bool {
    let load = cart_load(&ctx.world);
    let capacity = carrier(ctx, route);
    load.0 <= capacity.max_weight && load.1 <= capacity.max_size
}

/// C# `LicenseRules.TradeLicenseNeeded`: the kind and the nation node of each licence that cargo on
/// the route needs.
pub fn trade_licenses_needed<'a>(
    nodes: &'a NodeTable,
    routes: &'a RouteTable,
    route: usize,
) -> impl Iterator<Item = (i32, i32)> + 'a {
    let (from, to) = (routes.from[route] as usize, routes.to[route] as usize);
    let kind = if nodes.continent[from] != nodes.continent[to] {
        TRADE_LICENSE_INTERCONTINENTAL
    } else {
        TRADE_LICENSE_INTERNATIONAL
    };
    let posts = routes.border_posts(nodes, route);
    posts.map(move |nation| (kind, nation))
}

/// C# `PlayerTrip.CargoMayLeave` (DEC-116).
pub fn cargo_may_leave(ctx: &SimContext, route: usize) -> bool {
    let load = cart_load(&ctx.world);
    if load.0 <= 0 && load.1 <= 0 {
        return true;
    }
    let licenses = ctx.world.get::<LicenseTable>();
    trade_licenses_needed(nodes(ctx), ctx.services.get(), route)
        .all(|(kind, nation)| licenses.is_valid(kind, nation, ctx.turn()))
}

/// A scenario on tiles has planned journeys alone, so none by sea (spec 8.5). A set without tiles
/// has nothing else than trips.
pub(crate) fn check_trips(ctx: &SimContext) -> Result<(), RejectReason> {
    let scenario = ctx.services.try_get::<ScenarioRules>();
    if scenario.is_none_or(|r| !r.active) || !ctx.services.get::<RouteTable>().on_tiles() {
        return Ok(());
    }
    let text = "Scenarios travel by planned journeys over land.";
    Err(RejectReason::new(Code::ScenarioUnsupported, &[], text))
}

/// Sets the player off along a route (C# `TravelCommand`, DEC-026, DEC-061).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Travel {
    pub destination: i32,
    /// Over land or by water; `None` goes over land where it can.
    pub way: Option<Way>,
    pub guards: bool,
    pub insurance: bool,
}

impl Command for Travel {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if self.destination < 0 || self.destination as usize >= nodes(ctx).count() {
            return fail_code(Code::Other, &[], "Unknown destination.");
        }
        let p = player(ctx);
        if p.is_travelling() {
            return fail_code(Code::Travelling, &[], "Already travelling.");
        }
        if p.week.way.half_permille() > 0 {
            return fail_code(
                Code::WeekSpent,
                &[],
                "A full week is needed to depart after walking.",
            );
        }
        if let Err(refused) = check_trips(ctx) {
            return CommandResult::Rejected(refused);
        }
        let Some(q) = try_quote(ctx, self.destination, self.way, self.guards, self.insurance)
        else {
            return fail_code(Code::Other, &[], "No route to destination.");
        };
        if let Some(refused) = no_cover(ctx, &q, self.insurance) {
            return CommandResult::Rejected(refused);
        }
        if !cargo_fits(ctx, q.route as usize) {
            return fail_code(
                Code::Other,
                &[],
                "The cargo does not fit what carries it on this route.",
            );
        }
        if !cargo_may_leave(ctx, q.route as usize) {
            return fail_code(
                Code::NoLicence,
                &[],
                "Carrying cargo out of this nation needs its trade license.",
            );
        }
        if q.affordable_with(&p.coins) {
            CommandResult::Ok
        } else {
            fail_code(Code::NoFunds, &[], "Not enough coins for the trip.")
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let Some(q) = try_quote(ctx, self.destination, self.way, self.guards, self.insurance)
        else {
            return;
        };
        let node = player(ctx).node;
        let departure = Account::Player(q.fee_continent);
        let households = Account::Households(node);
        transfer(
            &mut ctx.world,
            departure,
            households,
            q.fee + q.passage + q.guards,
            TransferKind::Fee,
        );
        let insured = self.insurance.then_some((q.insurer, q.insurance));
        let insurer = insured.and_then(|cover| pay_premium(ctx, cover));
        let parts = makers(ctx, (node, self.destination), q.fee_continent);
        pay_makers(ctx, &parts, q.fee_continent);
        let n = ctx.services.get::<NodeTable>();
        let cart = ctx.world.get::<CargoTable>().collect(PLAYER_CART);
        for (place, toll) in tolls(&ctx.world, &ctx.services, q.route as usize, &cart) {
            let customs = state_account(n, ctx.services.get::<NodeBanks>(), place);
            let traveller = Account::Player(q.toll_continent);
            let kind = TransferKind::RoadToll;
            let paid = transfer(&mut ctx.world, traveller, customs, toll, kind);
            count_toll(&mut ctx.world, place, paid);
        }
        let routes = ctx.services.get::<RouteTable>();
        let slipped = routes.untolled(q.route as usize).iter();
        let missed = slipped
            .map(|(tile, levy)| (*tile, levy_on(&ctx.world, &ctx.services, levy, &cart)))
            .collect::<Vec<_>>();
        count_untolled(&mut ctx.world, missed);
        let route = q.route as usize;
        if q.passage == 0 && routes.is_water(route) {
            ctx.world.get_mut::<PlayerShip>().docked_at = self.destination;
        }
        let turn = ctx.turn();
        let arrival_turn = turn + routes.travel_turns[route];
        {
            let p = ctx.world.get_mut::<PlayerState>();
            p.travel_destination = self.destination;
            p.arrival_turn = arrival_turn;
            p.week_spent = true;
        }
        ctx.events.publish(TripStarted {
            destination: self.destination,
            arrival_turn,
            paid: q,
            turn,
        });
        let ends = (routes.from[route], routes.to[route]);
        let raid = take_raid(&mut ctx.services, |_, raid| (raid.from, raid.to) == ends);
        let risk = TripRisk {
            destination: self.destination,
            guards: self.guards,
            insurer,
            chance: q.encounter_chance,
            currency: q.fee_continent,
        };
        risk.meet(ctx, raid);
    }
}

/// Waits this week on the road: the player arrives one week later. A trip with goods in the cart
/// goes straight to the end (D12, DEC-151).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitOnRoad;

impl Command for WaitOnRoad {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        if ctx.services.try_get::<ScenarioRules>().is_some() {
            let text = "Scenarios do not wait on the road.";
            return fail_code(Code::ScenarioUnsupported, &[], text);
        }
        let p = player(ctx);
        if !p.is_travelling() {
            return fail_code(Code::NotTravelling, &[], "The player is not on the road.");
        }
        let cart = ctx.world.get::<CargoTable>().collect(PLAYER_CART);
        if !cart.is_empty() {
            let text = "A trip with goods to sell does not wait.";
            return fail_code(Code::CarryingGoods, &[], text);
        }
        if p.week_spent {
            let text = "This week's travel is already decided.";
            return fail_code(Code::WeekSpent, &[], text);
        }
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let p = ctx.world.get_mut::<PlayerState>();
        p.arrival_turn = p.arrival_turn.saturating_add(1);
        p.week_spent = true;
    }
}

/// Pays the quoted premium to the guild that insures or, without one, to the people of the place
/// left. Returns the insurer that took it.
pub(crate) fn pay_premium(
    ctx: &mut SimContext,
    (guild, coins): (Option<i32>, i64),
) -> Option<Account> {
    let node = player(ctx).node;
    let traveller = Account::Player(nodes(ctx).continent[node as usize]);
    let insurer = guild.map_or(Account::Households(node), Account::Group);
    let paid = pay_across(ctx, (traveller, insurer), coins, TransferKind::Premium);
    (paid.source > 0 || coins == 0).then_some(insurer)
}

/// Pays up to `coins` of the payer, with the exchange fee where the payee keeps another coin.
fn pay_across(
    ctx: &mut SimContext,
    (payer, payee): (Account, Account),
    coins: i64,
    kind: TransferKind,
) -> ExchangeFill {
    let nodes = ctx.services.get::<NodeTable>();
    let coin_of = |account| purse_currency(&ctx.world, nodes, account).expect("a purse of a coin");
    let (from, to) = (coin_of(payer), coin_of(payee));
    if from == to {
        let paid = transfer(&mut ctx.world, payer, payee, coins, kind);
        return ExchangeFill {
            source: paid,
            destination: paid,
            fee: 0,
        };
    }
    let fee_rate = ctx.services.database.config.exchange_fee;
    let payment = ExchangePayment {
        pair: (from, to),
        payer,
        payee,
        amount: principal_within(coins, fee_rate),
        destination_limit: i64::MAX,
        rate: ctx
            .world
            .get::<CurrencyState>()
            .rate(from as usize, to as usize),
        fee_rate,
        fee_payer: FeePayer::Payer,
        kind,
        turn: ctx.turn(),
    };
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let fill = budget.convert_and_pay(&mut ctx.world, payment);
    budget.put_back(&mut ctx.world);
    fill.unwrap_or_default()
}

/// What can happen on a trip: one roll at departure (DEC-026).
pub(crate) struct TripRisk {
    pub destination: i32,
    pub guards: bool,
    /// Who took the premium.
    pub insurer: Option<Account>,
    /// Raw Fx.
    pub chance: i64,
    /// The coin of the place left.
    pub currency: i32,
}

impl TripRisk {
    /// `raid`: the cargo loss of a scripted raid in permille.
    pub(crate) fn meet(&self, ctx: &mut SimContext, raid: Option<i32>) {
        let turn = ctx.turn();
        if raid.is_some() && self.guards {
            // A scripted raid that the guards beat off: an encounter that took nothing.
            ctx.events.publish(TripEncounter {
                destination: self.destination,
                loss: LOSS_NONE,
                loss_value: 0,
                refund: 0,
                turn,
            });
            return;
        }
        if raid.is_none() && crate::scenario::rules::encounters_off(&ctx.services) {
            return;
        }
        let config = &ctx.services.database.config;
        let (loss, cargo_share) = match raid {
            Some(permille) => (LOSS_CARGO, Fx::from_permille(i64::from(permille))),
            None => (
                roll_encounter(ctx.seed(), turn, 0, 0, self.chance),
                config.encounter_cargo_loss,
            ),
        };
        if loss == LOSS_NONE {
            return;
        }
        let config = &ctx.services.database.config;
        let node = player(ctx).node;
        let fc = self.currency as usize;
        let value = if loss == LOSS_CASH {
            let coins = ctx.world.get::<PlayerState>().coins[fc];
            let value = config.encounter_cash_loss.mul_int(coins.max(0));
            transfer(
                &mut ctx.world,
                Account::Player(fc as i32),
                Account::Households(node),
                value,
                TransferKind::Seizure,
            )
        } else {
            self.lose_cargo(ctx, node, cargo_share)
        };
        let promised = ctx.services.database.config.insurance_refund.mul_int(value);
        let insurer = self.insurer.filter(|_| loss == LOSS_CARGO);
        let refund = insurer.map_or(0, |insurer| {
            settle_trip_claim(ctx, insurer, self.currency, promised)
        });
        ctx.events.publish(TripEncounter {
            destination: self.destination,
            loss,
            loss_value: value,
            refund,
            turn,
        });
    }

    /// Takes `cargo_share` of the player's cart on the road; returns its value in the coin of the
    /// place left.
    fn lose_cargo(&self, ctx: &mut SimContext, node: i32, cargo_share: Fx) -> i64 {
        let mut write_offs = Vec::new();
        let lost = take_cargo_with(
            ctx.world.get_mut::<CargoTable>(),
            PLAYER_CART,
            cargo_share,
            |good, lot| {
                write_offs.push((good, lot));
            },
        );
        for (good, lot) in write_offs {
            crate::economy::metal_flows::destroy(&mut ctx.world, good, i64::from(lot.units));
            ctx.world.loss_evidence.carrying.record(
                CarryingLossKey {
                    group: None,
                    node,
                    good,
                    owner: Account::Player(self.currency),
                    currency: lot.basis_currency.unwrap_or(self.currency),
                    cause: CarryingLossCause::RoadTheft,
                },
                i64::from(lot.units),
                lot.basis,
            );
        }
        let nodes = ctx.services.get::<NodeTable>();
        let value = value_at(&ctx.world, nodes, self.destination, &lost);
        let there = nodes.continent[self.destination as usize] as usize;
        let currencies = ctx.world.get::<CurrencyState>();
        currencies.convert(value, there, self.currency as usize)
    }
}

/// The insurer pays what it can of the claim now and owes the rest, both in its own coin. Nobody
/// pays for a guild; the people of a place stand in for one another.
fn settle_trip_claim(ctx: &mut SimContext, insurer: Account, continent: i32, promised: i64) -> i64 {
    let (player, kind) = (Account::Player(continent), TransferKind::Claim);
    let (payer, currency) = match insurer {
        Account::Households(_) => {
            let home = insurer.node(&ctx.world);
            (Account::Households(home), continent)
        }
        guild => {
            let currency = purse_currency(&ctx.world, nodes(ctx), guild);
            (guild, currency.unwrap_or(continent))
        }
    };
    let currencies = ctx.world.get::<CurrencyState>();
    let due = currencies.convert(promised, continent as usize, currency as usize);
    let (paid, refund) = if let Account::Households(node) = insurer {
        let paid = pay_from_group(&mut ctx.world, -1, node, player, due, kind);
        (paid, paid)
    } else {
        let fill = pay_across(ctx, (payer, player), due, kind);
        (fill.source + fill.fee, fill.destination)
    };
    let (week, outstanding) = (ctx.turn(), due - paid);
    ctx.world.journal.accrue(Accrual {
        week,
        payer,
        payee: player,
        amount: outstanding,
        kind,
    });
    if outstanding > 0 {
        let debt = Debt {
            debtor: payer,
            creditor: player,
            currency,
            kind: DebtKind::Claim,
            accrual_turn: week,
            row: None,
            outstanding,
        };
        record_job_debts(&mut ctx.world, vec![debt]);
    }
    refund
}

/// C# `Encounters.TakeCargo`: takes `share` of every carried good; returns what was lost.
pub fn take_cargo(cargo: &mut CargoTable, holder: i32, share: Fx) -> Vec<(i32, i32)> {
    take_cargo_with(cargo, holder, share, |_, _| {})
}

fn take_cargo_with(
    cargo: &mut CargoTable,
    holder: i32,
    share: Fx,
    mut record: impl FnMut(i32, CargoLot),
) -> Vec<(i32, i32)> {
    let mut lost = cargo.collect(holder);
    for item in &mut lost {
        let quantity = share.mul_int(i64::from(item.1)) as i32;
        for lot in cargo.take_with_basis(holder, item.0, quantity) {
            record(item.0, lot);
        }
        item.1 = quantity;
    }
    lost.retain(|item| item.1 != 0);
    lost
}

#[cfg(test)]
#[path = "travel_claim_tests.rs"]
mod claim_tests;

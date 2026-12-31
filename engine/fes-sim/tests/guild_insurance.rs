//! Merchant guilds of both ends compete for a trip (dispositions design 7.7, U1 to U3; MG3).
use crate::common::fiscal::{systems_of, turn_records};
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::metals::set_turn;
use crate::common::{build_sample, coin_gap};
use crate::walk::Traveller;
use fes_core::{Fx, RouteTerrain, WorldLevel};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::groups::KIND_CLOSED_COMPANY;
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::licenses::{LicenseTable, TRADE_LICENSE_INTERCONTINENTAL};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::{guild_region, GuildIndex};
use fes_sim::agents::trade_books::{premium_move, TradeBooks};
use fes_sim::agents::trip_insurance::{trip_insurer, InsuredTrip, Membership};
use fes_sim::agents::{BankState, ContractTable, GroupTable, GuildMembershipTable};
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::travel::{
    roll_encounter, try_quote, Travel, TripEncounter, TripQuote, LOSS_CARGO,
};
use fes_sim::commands::Command;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::world::{node_currency, Criterion, NodeTable, RouteTable};
use fes_sim::{CommandResult, SimEventRecord as E, Simulation, WorldState};

const UNDERCUTTER: u8 = 0;
const CARTEL: u8 = 1;
const RICH: i64 = 10_000_000;
/// Every trip with goods meets robbers; a late claim does not grow.
const DANGER: &[&str] = &[
    "danger.value_scale,1",
    "statutory.insurance_claim_permille,0",
];

/// The player with goods in West City, and the merchant guilds of the West, the Middle and the East
/// Region, each with coins and the standard rate. Nobody else acts.
struct Land {
    walk: Traveller,
    guilds: [i32; 3],
}

impl Land {
    fn new() -> Self {
        Self::with(&["agents.contracts"])
    }

    /// `systems`: those that act.
    fn with(systems: &[&str]) -> Self {
        let sim = systems_of(&LandMap::new(DANGER), systems);
        let mut walk = Traveller { sim };
        let home = node(&walk.sim, WEST);
        arrive(&mut walk.sim, home);
        let good = walk.traded_good(false);
        walk.load(good, 10);
        let guilds = [WEST, MIDDLE, EAST].map(|key| guild_at(&walk.sim, node(&walk.sim, key)));
        assert!(guilds.is_sorted());
        for guild in guilds {
            world(&mut walk.sim).get_mut::<GroupTable>().cash[guild as usize] = RICH;
        }
        Self { walk, guilds }
    }

    fn world(&mut self) -> &mut WorldState {
        world(&mut self.walk.sim)
    }

    fn set_steps(&mut self, steps: [i8; 3]) {
        for (guild, step) in self.guilds.into_iter().zip(steps) {
            self.world().get_mut::<TradeBooks>().premium_step[guild as usize] = step;
        }
    }

    fn steps(&self) -> [i8; 3] {
        let books = self.walk.sim.world().get::<TradeBooks>();
        self.guilds.map(|guild| books.premium_step[guild as usize])
    }

    fn cash(&self, guild: i32) -> i64 {
        self.walk.sim.world().get::<GroupTable>().cash[guild as usize]
    }

    fn set_cash(&mut self, guild: i32, coins: i64) {
        self.world().get_mut::<GroupTable>().cash[guild as usize] = coins;
    }

    /// The guild a trip from West City is insured by, and its share of the standard premium.
    fn insurer(&self, to: &str, own: Option<Membership>) -> Option<(i32, i64)> {
        let ctx = self.walk.sim.context();
        let trip = InsuredTrip {
            from: node(&self.walk.sim, WEST),
            to: node(&self.walk.sim, to),
            own: own.as_slice(),
            premium: 100,
        };
        let insurer = trip_insurer(&ctx.world, &ctx.services, &trip)?;
        let Account::Group(guild) = insurer.account else {
            panic!("a guild");
        };
        Some((guild, insurer.premium_permille))
    }

    /// Sets off to Middle City with insurance, on foot or by the road, and loses goods to robbers.
    fn robbed(&mut self, on_foot: bool) -> Robbery {
        let destination = node(&self.walk.sim, MIDDLE);
        let coins = self.walk.money();
        let robbery = if on_foot {
            let order = PlannedJourney {
                destination,
                way: Criterion::Time,
                order: Criterion::ALL,
                guards: false,
                insurance: true,
            };
            Robbery::on(&mut self.walk.sim, &order)
        } else {
            Robbery::on(&mut self.walk.sim, &by_road(destination))
        };
        assert_eq!(self.walk.money(), coins, "coins are conserved");
        robbery
    }

    fn debts(&self) -> &[Debt] {
        let contracts = self.walk.sim.world().get::<ContractTable>();
        &contracts.intermediation.debts
    }

    /// The end of a week in which nobody makes or loses a coin.
    fn close_week(&mut self) -> Vec<Record> {
        let gap = coin_gap(&self.walk.sim);
        self.walk.sim.step().unwrap();
        assert_eq!(coin_gap(&self.walk.sim), gap, "coins are conserved");
        turn_records(&self.walk.sim)
    }
}

struct Robbery {
    met: TripEncounter,
    records: Vec<Record>,
}

impl Robbery {
    /// The order is given in the first week in which robbers take goods.
    fn on(sim: &mut Simulation, order: &impl Command) -> Self {
        let seed = sim.context().seed();
        let certain = |turn: &i32| roll_encounter(seed, *turn, 0, 0, Fx::ONE.raw()) == LOSS_CARGO;
        set_turn(sim, (1..).find(certain).unwrap());
        let start = sim.world().journal.records().len();
        assert_eq!(order.validate(sim.context()), CommandResult::Ok);
        order.apply(sim.context_mut());
        let records = sim.world().journal.records()[start..].to_vec();
        sim.context_mut().dispatch_events().unwrap();
        let events = sim.context().events.turn_log();
        let met = events.iter().find_map(|event| match E::of(event.as_ref()) {
            E::TripEncounter(met) => Some(met),
            _ => None,
        });
        let met = met.expect("a certain encounter");
        assert_eq!(met.loss, LOSS_CARGO);
        Self { met, records }
    }

    /// Who took the premium and who paid the claim, each with the coins.
    fn cover(&self) -> [(Account, i64); 2] {
        let one = |kind| {
            let mut of_kind = self.records.iter().filter(|r| r.kind == kind);
            let record = *of_kind.next().expect("a record");
            assert!(of_kind.next().is_none());
            record
        };
        let (premium, claim) = (one(TransferKind::Premium), one(TransferKind::Claim));
        [(premium.payee, premium.amount), (claim.payer, claim.amount)]
    }
}

fn world(sim: &mut Simulation) -> &mut WorldState {
    &mut sim.context_mut().world
}

fn nodes(sim: &Simulation) -> &NodeTable {
    sim.context().services.get::<NodeTable>()
}

/// The merchant guild of a place.
fn guild_at(sim: &Simulation, place: i32) -> i32 {
    let guilds = GuildIndex::of(sim.world().get::<GroupTable>());
    guilds.merchants(guild_region(nodes(sim), place)).unwrap()
}

fn member(guild: i32, pays_permille: i64) -> Option<Membership> {
    Some(Membership {
        guild,
        pays_permille,
    })
}

fn by_road(destination: i32) -> Travel {
    Travel {
        destination,
        way: None,
        guards: false,
        insurance: true,
    }
}

/// The player stands in a town with coins and an empty cart.
fn arrive(sim: &mut Simulation, town: i32) {
    let world = world(sim);
    let player = world.get_mut::<PlayerState>();
    (player.node, player.travel_destination) = (town, -1);
    player.coins.fill(1_000_000);
    world.get_mut::<CargoTable>().clear(PLAYER_CART);
}

fn quote(sim: &Simulation, destination: i32) -> TripQuote {
    try_quote(sim.context(), destination, None, false, true).unwrap()
}

#[test]
fn the_cheapest_of_start_end_and_own_insures() {
    let mut land = Land::new();
    let [start, end, own] = land.guilds;
    for (steps, membership, insurer) in [
        ([0, 0, 0], None, (start, 1_000)),
        ([0, 1, 0], None, (end, 900)),
        ([2, 1, 0], None, (start, 800)),
        ([2, 1, 3], member(own, 1_000), (own, 700)),
        ([2, 1, 1], member(own, 1_000), (start, 800)),
        ([2, 1, 1], member(own, 500), (own, 450)),
        ([2, 1, 0], member(end, 700), (end, 630)),
    ] {
        land.set_steps(steps);
        assert_eq!(land.insurer(MIDDLE, membership), Some(insurer), "{steps:?}");
    }
}

#[test]
fn a_guild_of_neither_end_does_not() {
    let mut land = Land::new();
    let [start, end, _] = land.guilds;
    land.set_steps([0, 1, 3]);
    assert_eq!(land.insurer(MIDDLE, None), Some((end, 900)));
    assert_eq!(land.insurer(VILLAGE, None), Some((start, 1_000)));
}

#[test]
fn a_member_stays_on_a_tie() {
    let mut land = Land::new();
    let [_, end, own] = land.guilds;
    land.set_steps([3, 3, 0]);
    let least = land.insurer(MIDDLE, member(own, 700));
    assert_eq!(least, Some((own, 700)));
    let least = land.insurer(MIDDLE, member(end, 1_000));
    assert_eq!(least, Some((end, 700)));
}

#[test]
fn a_poor_guild_is_passed_over() {
    let mut land = Land::new();
    let [start, end, own] = land.guilds;
    land.set_steps([0, 1, 2]);
    land.set_cash(end, 499);
    land.set_cash(own, 499);
    let owed_last_year = |land: &mut Land, coins| {
        for guild in [end, own] {
            land.world().get_mut::<TradeBooks>().claims_last[guild as usize] = coins;
        }
        land.insurer(MIDDLE, member(own, 1_000))
    };
    assert_eq!(owed_last_year(&mut land, 500), Some((start, 1_000)));
    assert_eq!(owed_last_year(&mut land, 499), Some((own, 800)));
}

#[test]
fn without_an_able_guild_the_households_insure() {
    let mut land = Land::new();
    let (home, to) = (node(&land.walk.sim, WEST), node(&land.walk.sim, MIDDLE));
    let full = quote(&land.walk.sim, to);
    assert_eq!(full.insurer, Some(land.guilds[0]));
    for guild in land.guilds {
        land.set_cash(guild, -1);
    }
    let turn = land.walk.sim.turn();
    let own = land.guilds[2];
    let memberships = land.world().get_mut::<GuildMembershipTable>();
    memberships.extend(own, turn);
    assert_eq!(land.insurer(MIDDLE, member(own, 700)), None);
    let without = quote(&land.walk.sim, to);
    assert_eq!((without.insurer, without.insurance), (None, full.insurance));
    for on_foot in [false, true] {
        let mut land = Land::new();
        for guild in land.guilds {
            land.set_cash(guild, -1);
        }
        let robbery = land.robbed(on_foot);
        let taken = robbery.records.iter();
        let taken = taken.filter(|r| r.kind == TransferKind::Premium);
        let taken: Vec<_> = taken.map(|r| (r.payee, r.amount)).collect();
        assert_eq!(taken, [(Account::Households(home), full.insurance)]);
        assert!(robbery.met.refund > 0);
        let claims = robbery.records.iter();
        let mut claims = claims.filter(|r| r.kind == TransferKind::Claim);
        assert!(claims.all(|r| matches!(r.payer, Account::Households(_))));
    }
}

#[test]
fn so_it_is_for_the_player_by_road_and_on_foot() {
    for on_foot in [false, true] {
        let mut land = Land::new();
        let [start, end, _] = land.guilds;
        land.set_steps([0, 3, 3]);
        let to = node(&land.walk.sim, MIDDLE);
        let asked = quote(&land.walk.sim, to);
        assert_eq!(asked.insurer, Some(end));
        let robbery = land.robbed(on_foot);
        let refund = robbery.met.refund;
        assert!(refund > asked.insurance && asked.insurance > 0);
        let insurer = Account::Group(end);
        let due = [(insurer, asked.insurance), (insurer, refund)];
        assert_eq!(robbery.cover(), due, "on foot: {on_foot}");
        assert_eq!(land.cash(start), RICH);
        assert_eq!(land.cash(end), RICH + asked.insurance - refund);
    }
}

#[test]
fn the_players_own_guild_insures_far_from_its_region() {
    let mut land = Land::new();
    let [start, end, own] = land.guilds;
    let to = node(&land.walk.sim, MIDDLE);
    let full = quote(&land.walk.sim, to).insurance;
    let turn = land.walk.sim.turn();
    for guild in [end, own] {
        let memberships = land.world().get_mut::<GuildMembershipTable>();
        memberships.extend(guild, turn);
    }
    let asked = |land: &Land| {
        let asked = quote(&land.walk.sim, to);
        (asked.insurer.unwrap(), asked.insurance)
    };
    let share = |permille: i64| full * permille / 1_000;
    assert_eq!(asked(&land), (end, share(700)));
    land.set_steps([0, 0, 1]);
    assert_eq!(asked(&land), (own, share(630)));
    land.set_steps([3, 0, 0]);
    assert_eq!(asked(&land), (end, share(700)), "a member stays on a tie");
    set_turn(&mut land.walk.sim, turn + 52);
    assert_eq!(asked(&land), (start, share(700)), "the year is over");
    let robbery = land.robbed(true);
    assert_eq!(robbery.cover()[0].0, Account::Group(end));
}

/// The claim is above what the guild has: it pays what it can and owes the rest, and nobody pays
/// in its place.
#[test]
fn a_guild_that_became_poor_owes_the_rest_of_the_claim() {
    for on_foot in [false, true] {
        let mut land = Land::new();
        let end = land.guilds[1];
        land.set_steps([0, 3, 0]);
        land.set_cash(end, 0);
        let robbery = land.robbed(on_foot);
        let insurer = Account::Group(end);
        let [(_, premium), claim] = robbery.cover();
        assert_eq!(claim, (insurer, premium));
        assert_eq!((land.cash(end), robbery.met.refund), (0, premium));
        let owed = land.debts()[0].clone();
        assert_eq!((owed.debtor, owed.kind), (insurer, DebtKind::Claim));
        assert!(owed.outstanding > 0 && land.debts().len() == 1);

        land.close_week();
        assert_eq!(land.debts(), std::slice::from_ref(&owed), "no coins");
        land.set_cash(end, owed.outstanding - 1);
        land.close_week();
        let rest = land.debts().iter().map(|debt| debt.outstanding);
        assert_eq!((rest.collect::<Vec<_>>(), land.cash(end)), (vec![1], 0));
    }
}

/// No rule closes a guild yet. A row that is closed insures nobody any more; what it owes stands
/// until it has coins again.
#[test]
fn a_guild_that_closed_still_owes_the_claim_and_insures_nobody() {
    let mut land = Land::new();
    let [start, end, _] = land.guilds;
    land.set_steps([0, 3, 0]);
    land.set_cash(end, 0);
    land.robbed(true);
    let owed = land.debts()[0].clone();
    assert_eq!(land.insurer(MIDDLE, None), Some((end, 700)));
    land.world().get_mut::<GroupTable>().kind[end as usize] = KIND_CLOSED_COMPANY;
    for membership in [None, member(end, 700)] {
        assert_eq!(land.insurer(MIDDLE, membership), Some((start, 1_000)));
    }
    land.close_week();
    assert_eq!(land.debts(), std::slice::from_ref(&owed));
    land.set_cash(end, owed.outstanding);
    land.close_week();
    assert!(land.debts().is_empty());
    assert_eq!(land.cash(end), 0);
}

#[test]
fn undercutter_and_cartel_move_by_the_year() {
    for (style, step, covered, undercut_by, next) in [
        (UNDERCUTTER, 0, true, None, 1),
        (UNDERCUTTER, 3, true, None, 3),
        (UNDERCUTTER, 2, false, None, 1),
        (UNDERCUTTER, 0, false, Some(3), 0),
        (CARTEL, 0, true, None, 0),
        (CARTEL, 0, false, Some(2), 2),
        (CARTEL, 3, true, Some(1), 1),
        (CARTEL, 2, true, None, 0),
    ] {
        let moved = premium_move(style, step, covered, undercut_by, 3);
        assert_eq!(moved, next, "{style} at {step}");
    }
}

/// The year's books of the three guilds: styles, premiums and claims.
fn close_year(land: &mut Land, styles: [u8; 3], coins: [(i64, i64); 3]) {
    for ((guild, style), (premiums, claims)) in land.guilds.into_iter().zip(styles).zip(coins) {
        let guild = guild as usize;
        let world = land.world();
        world.get_mut::<Dispositions>().style[guild] = style;
        let books = world.get_mut::<TradeBooks>();
        (books.premiums[guild], books.claims[guild]) = (premiums, claims);
    }
    let year = land.walk.sim.turn() / 52;
    set_turn(&mut land.walk.sim, year * 52 + 51);
    land.walk.sim.step().unwrap();
}

#[test]
fn every_guild_moves_by_the_year_that_ended() {
    const COVERED: (i64, i64) = (RICH, RICH);
    const LOST: (i64, i64) = (0, RICH);
    for (styles, coins, steps) in [
        (
            [UNDERCUTTER, CARTEL, UNDERCUTTER],
            [COVERED, COVERED, LOST],
            [[1, 0, 0], [2, 1, 0], [3, 2, 0]],
        ),
        (
            [CARTEL, UNDERCUTTER, UNDERCUTTER],
            [LOST, LOST, COVERED],
            [[0, 0, 1], [1, 0, 2], [2, 0, 3]],
        ),
    ] {
        let mut land = Land::with(&[]);
        for due in steps {
            close_year(&mut land, styles, coins);
            assert_eq!(land.steps(), due);
        }
    }
}

/// Two cartels keep to the standard premium, whatever one of them asked before.
#[test]
fn a_cartel_follows_no_other_cartel() {
    const COVERED: [(i64, i64); 3] = [(RICH, RICH); 3];
    let mut land = Land::with(&[]);
    land.set_steps([2, 0, 0]);
    close_year(&mut land, [CARTEL; 3], COVERED);
    assert_eq!(land.steps(), [0; 3]);

    // Without the way over the sea the East has only the Middle beside it.
    let routes = land.walk.sim.context_mut().services.get_mut::<RouteTable>();
    let sea = RouteTerrain::Sea as u8;
    let ways = routes.terrain.iter_mut().filter(|way| **way == sea);
    ways.for_each(|way| *way = RouteTerrain::Trail as u8);
    land.set_steps([1, 1, 0]);
    close_year(&mut land, [UNDERCUTTER, CARTEL, CARTEL], COVERED);
    assert_eq!(land.steps(), [2, 1, 0]);
}

#[test]
fn a_guild_keeps_the_years_claims_as_its_reserve() {
    let mut land = Land::new();
    let end = land.guilds[1] as usize;
    land.set_steps([0, 3, 0]);
    let [(_, premium), (_, claim)] = land.robbed(true).cover();
    land.close_week();
    let year = |land: &Land| {
        let books = land.walk.sim.world().get::<TradeBooks>();
        (
            books.premiums[end],
            books.claims[end],
            books.claims_last[end],
        )
    };
    assert_eq!(year(&land), (premium, claim, 0));
    let books = [(0, 0), (70, 80), (0, 0)];
    close_year(&mut land, [CARTEL; 3], books);
    assert_eq!(year(&land), (0, 0, 80));
}

#[test]
fn a_save_with_books_there_cannot_be_is_refused() {
    let land = Land::new();
    let load = |spoil: fn(&mut TradeBooks)| {
        let services = &land.walk.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let mut copy = Simulation::load(db.clone(), map.clone(), &land.walk.sim.save())?;
        spoil(world(&mut copy).get_mut::<TradeBooks>());
        Simulation::load(db, map, &copy.save())
    };
    assert!(load(|books| books.premium_step[0] = 3).is_ok());
    let spoiled: [fn(&mut TradeBooks); 4] = [
        |books| books.premium_step[0] = -1,
        |books| books.premiums[0] = -1,
        |books| books.claims[0] = -1,
        |books| books.claims_last[0] = -1,
    ];
    for (row, spoil) in spoiled.into_iter().enumerate() {
        assert!(load(spoil).is_err(), "row {row}");
    }
}

/// A sample world in which every second merchant guild is far under the standard rate.
fn uneven_world() -> Simulation {
    let mut sim = build_sample(&["terrain.road.danger_permille,1000"]);
    let groups = world(&mut sim).get_mut::<GroupTable>();
    let guilds = (0..groups.count()).filter(|&g| groups.is_merchant_guild(g));
    let guilds: Vec<usize> = guilds.collect();
    assert!(guilds.len() > 3);
    for &guild in &guilds {
        groups.cash[guild] = RICH;
    }
    let books = world(&mut sim).get_mut::<TradeBooks>();
    for &guild in guilds.iter().step_by(2) {
        books.premium_step[guild] = 3;
    }
    sim
}

#[test]
fn the_guild_that_took_the_premium_pays_the_claim() {
    let mut sim = uneven_world();
    let gap = coin_gap(&sim);
    let mut claims = 0;
    for _ in 0..12 {
        let debts = &sim.world().get::<ContractTable>().intermediation.debts;
        let late = debts.iter().map(|debt| (debt.debtor, debt.creditor));
        let late: Vec<_> = late.collect();
        sim.step().unwrap();
        let groups = sim.world().get::<GroupTable>();
        // Banks take premiums and pay claims too, for cover against a fall of the price.
        let is_guild = |party: Account| match party {
            Account::Group(group) => groups.is_merchant_guild(group as usize),
            _ => false,
        };
        let mut insurer = None;
        for record in turn_records(&sim) {
            let Record { payer, payee, .. } = record;
            match (record.kind, payer) {
                (TransferKind::Premium, Account::Merchant(_)) if is_guild(payee) => {
                    insurer = Some(payee);
                }
                (TransferKind::Claim, _) if is_guild(payer) && !late.contains(&(payer, payee)) => {
                    assert_eq!(Some(payer), insurer, "the insurer of the last trip begun");
                    claims += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(coin_gap(&sim), gap, "coins are conserved");
    assert!(claims > 0);
}

/// A trip with goods over the sea, whose end lies in another coin area and is far cheaper.
fn over_the_sea() -> (Simulation, i32, i32) {
    let mut sim = build_sample(DANGER);
    let routes = sim.context().services.get::<RouteTable>();
    let coin = |place: i32| node_currency(nodes(&sim), place);
    let ends = routes.from.iter().zip(&routes.to);
    let ends = ends.map(|(&from, &to)| (from, to));
    let mut abroad = ends.filter(|&(from, to)| coin(from) != coin(to));
    let (from, to) = abroad.next().expect("a way over the sea");
    arrive(&mut sim, from);
    let (turn, guild) = (sim.turn(), guild_at(&sim, to));
    let nation = nodes(&sim).ancestor_at(from, WorldLevel::Nation);
    let world = world(&mut sim);
    let licences = world.get_mut::<LicenseTable>();
    licences.extend(TRADE_LICENSE_INTERCONTINENTAL, nation, turn);
    world.get_mut::<CargoTable>().change(PLAYER_CART, 0, 10);
    world.get_mut::<GroupTable>().cash[guild as usize] = RICH;
    world.get_mut::<TradeBooks>().premium_step[guild as usize] = 3;
    let reserves = &mut world.get_mut::<BankState>().international_reserve;
    reserves.fill(RICH);
    (sim, to, guild)
}

#[test]
fn a_guild_abroad_is_paid_and_pays_through_the_exchange() {
    let (mut sim, to, guild) = over_the_sea();
    let asked = quote(&sim, to);
    assert_eq!(asked.insurer, Some(guild));
    let gap = coin_gap(&sim);
    let robbery = Robbery::on(&mut sim, &by_road(to));
    assert_eq!(coin_gap(&sim), gap, "coins are conserved");
    let of = |keep: &dyn Fn(&Record) -> bool| -> i64 {
        let records = robbery.records.iter().filter(|r| keep(r));
        records.map(|r| r.amount).sum()
    };
    let (player, insurer) = (Account::Player(asked.fee_continent), Account::Group(guild));
    let cover = |r: &Record| matches!(r.kind, TransferKind::Premium | TransferKind::FxFee);
    let paid = of(&|r| cover(r) && r.payer == player);
    assert!(paid > 0 && (asked.insurance - 1..=asked.insurance).contains(&paid));
    assert!(of(&|r| r.kind == TransferKind::Premium && r.payee == insurer) > 0);
    let claim = |r: &Record| r.kind == TransferKind::Claim;
    assert!(of(&|r| claim(r) && r.payer == insurer) > 0);
    assert_eq!(of(&|r| claim(r) && r.payee == player), robbery.met.refund);
    assert!(robbery.met.refund > 0);
}

#[test]
fn a_guild_abroad_that_no_coin_reaches_is_passed_over() {
    let (mut sim, to, guild) = over_the_sea();
    let home = sim.world().get::<PlayerState>().node;
    let there = node_currency(nodes(&sim), to) as usize;
    let near = guild_at(&sim, home);
    let reserves = &mut world(&mut sim).get_mut::<BankState>().international_reserve;
    reserves[there] = 0;
    assert_ne!(near, guild);
    assert_eq!(quote(&sim, to).insurer, Some(near));
}

#[test]
fn a_membership_no_coin_reaches_hides_no_other() {
    let (mut sim, to, guild) = over_the_sea();
    let home = sim.world().get::<PlayerState>().node;
    let there = node_currency(nodes(&sim), to) as usize;
    let (near, turn) = (guild_at(&sim, home), sim.turn());
    let reserves = &mut world(&mut sim).get_mut::<BankState>().international_reserve;
    reserves[there] = 0;
    let full = quote(&sim, to).insurance;
    for guild in [guild, near] {
        let memberships = world(&mut sim).get_mut::<GuildMembershipTable>();
        memberships.extend(guild, turn);
    }
    let asked = quote(&sim, to);
    let due = (Some(near), full * 700 / 1_000);
    assert_eq!((asked.insurer, asked.insurance), due);
}

#[test]
fn one_and_eight_workers_insure_the_same() {
    let run = |workers: usize| {
        let mut sim = uneven_world();
        sim.set_workers(workers);
        for _ in 0..8 {
            sim.step().unwrap();
        }
        let books = sim.world().get::<TradeBooks>();
        (books.premiums.clone(), sim.world_hash())
    };
    let (premiums, hash) = run(1);
    assert!(premiums.iter().sum::<i64>() > 0);
    assert_eq!((premiums, hash), run(8));
}

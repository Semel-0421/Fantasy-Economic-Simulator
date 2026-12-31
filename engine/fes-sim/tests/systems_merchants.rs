//! `agents.travel` and `agents.merchants` against the recorded C# turns, and the C# `MerchantTests`,
//! `MerchantInsuranceTests` and travel tests ported. The Burst-against-managed parity tests have no
//! Rust counterpart: the job runs as one plain loop.
use crate::common;

use common::{
    build, build_sample, continent_count, continent_money, sample_config, sample_with_config,
};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, QualityGrade, SimDetail, WorldLevel};
use fes_data::SimulationConfig;
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_CARRIER, KIND_GUILD, KIND_TRADING_COMPANY};
use fes_sim::agents::local_rule::toll::TollsTaken;
use fes_sim::agents::merchants::flow_job::{FlowJob, OwnedFlow};
use fes_sim::agents::merchants::traits::{
    trait_of, AGGRESSIVE, CAUTIOUS, EXPEDITION, LOCAL, PEDDLER,
};
use fes_sim::agents::merchants::MerchantBankrupt;
use fes_sim::agents::merchants::{capital_start, TRAIT_NEUTRAL};
use fes_sim::agents::requests::RequestBoard;
use fes_sim::agents::travel::PlayerArrived;
use fes_sim::agents::{
    AgentTable, CargoTable, ContractTable, GroupTable, LodState, MerchantSystem,
    MerchantTraitTable, MerchantTripStats, NodeMemory, PlayerState,
};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::{SimEventRecord, Simulation, SimulationBuilder, System};

const MERCHANT_HOLDER_BASE: i32 = 2 << 28;

fn agents(sim: &Simulation) -> &AgentTable {
    sim.world().get::<AgentTable>()
}

fn agents_mut(sim: &mut Simulation) -> &mut AgentTable {
    sim.context_mut().world.get_mut::<AgentTable>()
}

fn detailed(sim: &Simulation, node: i32) -> bool {
    sim.context().services.get::<LodState>().detail[node as usize] == SimDetail::Detailed as u8
}

fn step(sim: &mut Simulation) -> Vec<SimEventRecord> {
    sim.step().expect("step").events
}

fn load_of(sim: &Simulation, a: usize) -> Vec<(i32, i32)> {
    let cargo = sim.world().get::<CargoTable>();
    (0..cargo.count())
        .filter(|&r| cargo.holders()[r] == MERCHANT_HOLDER_BASE + a as i32)
        .map(|r| (cargo.goods()[r], cargo.quantities()[r]))
        .collect()
}

fn is_unbooked_ordinary_merchant(sim: &Simulation, a: usize) -> bool {
    let t = agents(sim);
    let row = a as i32;
    let world = sim.world();
    let contracts = world.get::<ContractTable>();
    let group_kind = world.get::<GroupTable>().kind.get(t.group[a] as usize);
    t.owner[a] == OWNER_NPC
        && t.mode[a] == MODE_AUTOMATED
        && !matches!(group_kind, Some(&KIND_CARRIER | &KIND_TRADING_COMPANY))
        && !contracts.intermediation.employment.contains_key(&row)
        && !contracts.detailed_carriage.values().any(|c| c.row == row)
        && !contracts
            .intermediation
            .shipments
            .values()
            .any(|s| s.carrying_row == row)
        && world.get::<RequestBoard>().lot_of(row).is_none()
}

fn own_trade_departures(sim: &Simulation, turn: i32) -> impl Iterator<Item = usize> + '_ {
    let t = agents(sim);
    (0..t.count()).filter(move |&a| {
        t.destination[a] >= 0
            && t.destination[a] != t.node[a]
            && is_unbooked_ordinary_merchant(sim, a)
            && sim.world().journal.goods().iter().any(|entry| {
                entry.turn == turn
                    && entry.buyer == Account::Merchant(a as i32)
                    && entry.qty > 0
                    && entry.value > 0
            })
    })
}

#[test]
fn player_arrives_on_the_arrival_turn() {
    let mut sim = build_sample(&[]);
    let destination = (sim.world().get::<PlayerState>().node + 1) % 5;
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.travel_destination = destination;
    player.arrival_turn = 1;
    assert!(step(&mut sim)
        .iter()
        .all(|e| !matches!(e, SimEventRecord::PlayerArrived(_))));
    assert!(sim.world().get::<PlayerState>().is_travelling());
    let events = step(&mut sim);
    let player = sim.world().get::<PlayerState>();
    assert_eq!(player.node, destination);
    assert!(!player.is_travelling());
    assert_eq!(player.arrival_turn, -1);
    assert!(
        events.contains(&SimEventRecord::PlayerArrived(PlayerArrived {
            node: destination,
            turn: 1
        }))
    );
}

#[test]
fn detailed_merchant_buys_travels_and_sells() {
    let mut sim = build_sample(&["merchants.must_act,0"]);
    step(&mut sim);
    let mut trader = None;
    for _ in 0..10 {
        let turn = sim.step().expect("step").turn;
        trader = own_trade_departures(&sim, turn)
            .find(|&a| detailed(&sim, agents(&sim).node[a]) && !load_of(&sim, a).is_empty());
        if trader.is_some() {
            break;
        }
    }
    let a = trader.expect("no detailed merchant set off with an own-account purchase");
    assert_eq!(load_of(&sim, a).len(), 1);
    let (destination, arrival, cash) = {
        let t = agents(&sim);
        (t.destination[a], t.arrival_turn[a], t.cash[a])
    };
    while sim.turn() <= arrival {
        step(&mut sim);
    }
    // It sold the load on arrival; it may already have set off again from there.
    assert_eq!(agents(&sim).node[a], destination);
    assert_ne!(agents(&sim).cash[a], cash);
}

fn holds_licenses(seed: u64, a: usize, permille: i32) -> bool {
    let stream = det_hash::of("agents.licenses.merchants");
    DetRandom::for_key(seed, 0, stream, a as i32, 0).chance_permille(permille)
}

#[test]
fn small_groups_stay_on_their_continent_and_carry_licensed_goods_only_with_licenses() {
    let mut sim = build_sample(&[]);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let mut trips = 0;
    // A facility's own cargo goes where the facility sells it, whoever carries it.
    let mut hired = std::collections::BTreeSet::new();
    for _ in 0..40 {
        step(&mut sim);
        let nodes = sim.context().services.get::<NodeTable>();
        let t = agents(&sim);
        let shipments = &sim.world().get::<ContractTable>().intermediation.shipments;
        let direct = shipments.values().filter(|s| s.facility_title.is_some());
        hired.extend(direct.map(|s| s.carrying_row as usize));
        for a in 0..t.count() {
            let crosses = i32::from(t.scale[a]) <= db.config.merchant_cross_level;
            let small = !crosses && !hired.contains(&a);
            let home = nodes.continent[t.home[a] as usize];
            if small {
                assert_eq!(home, nodes.continent[t.node[a] as usize]);
            }
            if t.destination[a] < 0 {
                continue;
            }
            trips += 1;
            if small {
                assert_eq!(home, nodes.continent[t.destination[a] as usize]);
            }
            let licensed = holds_licenses(42, a, db.config.licensed_merchant_permille);
            let load = load_of(&sim, a);
            assert!(
                licensed
                    || load
                        .iter()
                        .all(|(g, _)| !db.goods[*g as usize].traits.requires_license)
            );
        }
    }
    assert!(trips > 0);
}

#[test]
fn merchant_below_zero_cash_is_replaced_at_home() {
    let mut sim = build_sample(&["merchants.must_act,0", "merchants.join_permille,0"]);
    step(&mut sim); // LOD is set on the first turn
    let a = (0..agents(&sim).count())
        .filter(|&m| common::on_own_account(sim.world(), m))
        .find(|&m| detailed(&sim, agents(&sim).node[m]) && agents(&sim).destination[m] < 0)
        .expect("an idle detailed group");
    let group = agents(&sim).group[a];
    let node = agents(&sim).node[a];
    sim.context_mut()
        .world
        .get_mut::<CargoTable>()
        .clear(MERCHANT_HOLDER_BASE + a as i32);
    agents_mut(&mut sim).vehicle[a] = fes_sim::agents::merchant_vehicles::PACK;
    agents_mut(&mut sim).cash[a] = -1;
    if group >= 0 {
        sim.context_mut().world.get_mut::<GroupTable>().cash[group as usize] = 10_000_000;
    }
    let core = fes_sim::stats::Account::Households(node).node(sim.world()) as usize;
    sim.context_mut().world.get_mut::<HouseholdCash>().cash[core] = 10_000_000;
    let weeks = sim
        .context()
        .services
        .database
        .config
        .merchant_bankrupt_weeks;
    // The first unpaid upkeep reaches the limit `weeks` turns after it was made.
    let mut bankrupt = 0;
    for _ in 0..=weeks {
        bankrupt += step(&mut sim)
            .iter()
            .filter(|e| {
                matches!(e, SimEventRecord::MerchantBankrupt(MerchantBankrupt { merchant, .. }) if *merchant as usize == a)
            })
            .count();
        let household = |account| matches!(account, Account::Households(_));
        let mut paid = sim.world().journal.records().iter();
        assert!(
            !paid.any(|entry| entry.payee == Account::Merchant(a as i32)
                && household(entry.payer)
                && entry.kind == TransferKind::Transfer),
            "households pay nothing for a start"
        );
    }
    assert_eq!(bankrupt, 1);
    let t = agents(&sim);
    assert_eq!(t.home[a], t.node[a]);
    let config = &sim.context().services.database.config;
    assert_eq!(capital_start(config, 42, a as i32), t.cash[a]);
}

#[test]
fn traits_are_drawn_at_start_and_neutral_when_off() {
    let on = build_sample(&[]);
    let mut kinds = agents(&on).trait_id.clone();
    kinds.sort_unstable();
    kinds.dedup();
    assert!(kinds.len() > 5, "nine combinations, drawn at random");
    let mut off = build(&sample_with_config("key,value\nmerchants.traits,0\n"), 42);
    assert!(agents(&off).trait_id.iter().all(|&t| t == TRAIT_NEUTRAL));
    for _ in 0..54 {
        step(&mut off);
    }
    assert!(agents(&off).trait_id.iter().all(|&t| t == TRAIT_NEUTRAL));
}

#[test]
fn personality_limits_what_a_group_risks() {
    let table = MerchantTraitTable::new(&SimulationConfig::defaults());
    let cautious = usize::from(trait_of(CAUTIOUS, LOCAL));
    let aggressive = usize::from(trait_of(AGGRESSIVE, PEDDLER));
    assert!(table.spend_raw[cautious] < table.spend_raw[aggressive]);
    assert!(table.min_margin_raw[cautious] > table.min_margin_raw[aggressive]);
    assert!(table.distance_power[cautious] > table.distance_power[aggressive]);
    assert!(table.capacity_raw[aggressive] < table.capacity_raw[cautious]);
}

#[test]
fn unsold_cargo_is_sold_once_the_traders_can_pay() {
    let mut sim = build_sample(&[
        "merchants.must_act,0",
        "merchants.weigh_sales,0",
        "markets.trader_spread_permille,200",
    ]);
    step(&mut sim);
    sim.context_mut().schedule = fes_sim::TierSchedule::every_turn();
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let grain = db
        .try_get_good("grain", QualityGrade::Mid)
        .expect("grain")
        .0;
    let a = (0..agents(&sim).count())
        .find(|&i| {
            let n = agents(&sim).node[i];
            detailed(&sim, n)
                && agents(&sim).destination[i] < 0
                && is_unbooked_ordinary_merchant(&sim, i)
                && sim.world().get::<MarketStore>().carries(n as usize, grain)
        })
        .expect("an unbooked ordinary merchant at a detailed grain market");
    let holder = MERCHANT_HOLDER_BASE + a as i32;
    let node = agents(&sim).node[a] as usize;
    let w = &mut sim.context_mut().world;
    w.get_mut::<CargoTable>().clear(holder);
    w.get_mut::<CargoTable>().change(holder, grain, 10);
    let groups = w.get_mut::<GroupTable>();
    let dealer = (0..groups.count())
        .find(|&g| {
            groups.kind[g] == fes_sim::agents::groups::KIND_WHOLESALER
                && groups.node[g] == node as i32
        })
        .unwrap_or_else(|| groups.add_wholesaler(node as i32) as usize);
    groups.cash[dealer] = 100_000_000;
    let cell = w.get::<MarketStore>().try_find_cell(node, grain).unwrap();
    let payer = Account::Households(node as i32).node(w) as usize;
    w.get_mut::<HouseholdCash>().pending_units[cell] = 10_000;
    w.get_mut::<HouseholdCash>().cash[payer] = 100_000_000;
    let markets = w.get_mut::<MarketStore>();
    markets.price[cell] = 10_000;
    markets.weekly_demand[cell] = 10_000;
    w.get_mut::<AgentTable>().mode.fill(MODE_AUTOMATED + 1);
    w.get_mut::<AgentTable>().mode[a] = MODE_AUTOMATED;
    w.journal.clear();
    MerchantSystem::default().run_detailed(sim.context_mut());
    assert!(sim.world().journal.goods().iter().any(|entry| entry.seller
        == Account::Merchant(a as i32)
        && entry.buyer == Account::Group(dealer as i32)
        && entry.good == grain
        && entry.qty == 10
        && entry.value == 99_000));
}

#[test]
fn cautious_groups_stay_in_their_home_region() {
    let mut sim = build_sample(&[]);
    let cautious = trait_of(CAUTIOUS, EXPEDITION);
    agents_mut(&mut sim).trait_id.fill(cautious);
    let mut trips = 0;
    for _ in 0..30 {
        let turn = sim.step().expect("step").turn;
        let nodes = sim.context().services.get::<NodeTable>();
        let t = agents(&sim);
        for a in own_trade_departures(&sim, turn) {
            if t.trait_id[a] != cautious {
                continue; // a failed group's successor has its own
            }
            let (home, to) = (t.home[a], t.destination[a]);
            if nodes.level[home as usize] < WorldLevel::Region as u8
                || nodes.continent[to as usize] != nodes.continent[home as usize]
            {
                continue; // those based at a port may sail (DEC-096)
            }
            trips += 1;
            assert_eq!(
                nodes.ancestor_at(home, WorldLevel::Region),
                nodes.ancestor_at(to, WorldLevel::Region)
            );
        }
    }
    assert!(trips > 0, "no cautious merchant made an own-account trip");
}

#[test]
fn group_based_in_the_detailed_area_is_stepped_away_from_it() {
    let mut sim = build_sample(&["merchants.must_act,0", "lod.mode,0"]);
    step(&mut sim);
    let a = (0..agents(&sim).count())
        .find(|&i| detailed(&sim, agents(&sim).home[i]) && agents(&sim).destination[i] < 0)
        .expect("a group based in the detailed area");
    let nodes = sim.context().services.get::<NodeTable>();
    let home_continent = nodes.continent[agents(&sim).home[a] as usize];
    let away = (0..nodes.count() as i32)
        .find(|&n| !detailed(&sim, n) && nodes.continent[n as usize] == home_continent)
        .expect("an aggregate node");
    agents_mut(&mut sim).node[a] = away;
    let cash = agents(&sim).cash[a];
    step(&mut sim);
    assert_ne!(cash, agents(&sim).cash[a]);
}

#[test]
fn node_memory_keeps_the_last_four_nodes() {
    let mut memory = NodeMemory::EMPTY;
    assert!(!memory.knows(1));
    for n in 1..=5 {
        memory.learn(n);
    }
    assert!(!memory.knows(1), "the oldest went");
    for n in 2..=5 {
        assert!(memory.knows(n));
    }
    memory.learn(3); // already known: nothing moves
    memory.learn(6);
    assert!(!memory.knows(2));
    assert!(memory.knows(3));
}

/// C# `Rumors_ConserveMoney_AndTeachGroupsNodes`, with the money of the merchant step alone.
#[test]
fn rumors_conserve_money_and_teach_groups_nodes() {
    // The extra merchant step marks freight of the week ahead, which a hire rolled back at a
    // quarter's start refuses: the week before one gets no extra step.
    let config = "key,value\nmerchants.rumors,1\ntrail.max_per_place,0\n";
    let mut sim = build(&sample_with_config(config), 42);
    let mut merchants = MerchantSystem::default();
    let money = |sim: &Simulation| -> Vec<_> {
        (0..continent_count(sim))
            .map(|currency| continent_money(sim, currency))
            .collect()
    };
    for _ in 0..30 {
        step(&mut sim);
        if (sim.turn() + 1) % fes_sim::clock::WEEKS_PER_QUARTER == 0 {
            continue;
        }
        let before = money(&sim);
        merchants.execute(sim.context_mut()).expect("merchants");
        assert_eq!(before, money(&sim));
    }
    assert!(
        agents(&sim).memory.iter().any(|m| m.slots[1] >= 0),
        "someone knows more than one node"
    );
}

fn guilds(sim: &Simulation) -> i64 {
    let groups = sim.world().get::<GroupTable>();
    (0..groups.count())
        .filter(|&g| groups.kind[g] == KIND_GUILD)
        .map(|g| groups.cash[g])
        .sum()
}

/// C# `MerchantInsuranceTests.Premiums_ReachTheGuilds`: only the merchants' step runs.
#[test]
fn premiums_reach_the_guilds() {
    let mut sim = build(&sample_config(&["terrain.road.danger_permille,1000"]), 1);
    let mut merchants = MerchantSystem::default();
    let cover = |sim: &Simulation| {
        sim.context()
            .services
            .get::<MerchantTripStats>()
            .spent_cover
    };
    let (mut gained, mut last) = (0, cover(&sim));
    for _ in 0..60 {
        if cover(&sim) != last {
            break;
        }
        step(&mut sim);
        last = cover(&sim);
        let before = guilds(&sim);
        merchants.execute(sim.context_mut()).expect("merchants");
        gained = guilds(&sim) - before;
    }
    assert!(cover(&sim) > last, "someone bought cover");
    assert_ne!(gained, 0, "premiums less refunds moved through the guilds");
}

#[derive(Default)]
struct FlowResult {
    lots: fes_sim::economy::markets::LotBook,
    cash: [i64; 2],
    national: [i64; 2],
    international: [i64; 2],
    household_cash: [i64; 2],
    journal: fes_sim::stats::Journal,
    sold: [i32; 2],
    deposited: [i32; 2],
}

fn run_aggregate_flow(foreign: bool, reserve: i64, exchange_fee_raw: i64) -> FlowResult {
    let one = Fx::ONE_RAW;
    let mut result = FlowResult {
        international: [reserve, 0],
        cash: [1000, 1000],
        ..FlowResult::default()
    };
    let seller = fes_sim::stats::Account::Households(0);
    assert!(result.lots.consign_at(0, seller, 100, 10));
    FlowJob {
        category_count: 1,
        flow_share_raw: Fx::from_permille(500).raw(),
        licensed_share_raw: Fx::from_permille(200).raw(),
        base_good_count: 1,
        cross_flow_raw: one,
        continent_count: 2,
        coin_rate: &[one; 4],
        exchange_fee_raw,
        international: &mut result.international,
        national: &mut result.national,
        wage_raw: 0,
        household_cash: &mut result.household_cash,
        detail: &[0, 0],
        continent: &[0, i32::from(foreign)],
        parent: &[-1, -1],
        capacity: &[1000, 0],
        spend_raw: &[one, one],
        min_margin_raw: &[0, 0],
        vehicle_unit_raw: &[one, one],
        vehicle_danger_raw: &[one, one],
        category_specialty: &[0, 0],
        tariff: &[0, Fx::from_permille(if foreign { 100 } else { 0 }).raw()],
        surcharge: &[0, 0],
        out_start: &[0, 1],
        out_count: &[1, 0],
        route_index: &[0],
        routes: &RouteTable {
            to: vec![1],
            travel_turns: vec![1],
            terrain: vec![0],
            ..RouteTable::default()
        },
        route_cost_raw: &[one],
        route_budget: &mut [0],
        route_expected_loss: &[Fx::from_permille(100).raw()],
        cell_start: &[0, 1],
        cell_count: &[1, 1],
        cell_good: &[0, 0],
        good_category: &[0],
        good_weight: &[1],
        license_row: &[0, 0],
        licensed: &[0],
        price: &[10, 30],
        node_float: &[0, 1],
        imports: &mut [0; 2],
        tolls_taken: &mut TollsTaken::default(),
    }
    .execute_recording(
        &mut result.journal,
        1,
        None,
        OwnedFlow {
            cutoff: u64::MAX,
            lots: &mut result.lots,
            sold: &mut result.sold,
            deposited: &mut result.deposited,
            carriers: &mut [vec![(0, 1000)], vec![(1, 1000)]],
            merchant_cash: &mut result.cash,
            merchant_home: &[0, 1],
            facility_cash: &mut [],
            group_cash: &mut [],
            liens: &mut Default::default(),
            player_cash: &mut [],
            merchant_group: &[],
            facility_group: &[],
            sovereign: &mut Default::default(),
            names: &Default::default(),
        },
    );
    result
}

#[test]
fn aggregate_flow_moves_stock_toward_the_higher_price() {
    let result = run_aggregate_flow(false, 0, 0);
    let seller = fes_sim::stats::Account::Households(0);
    let buyer = fes_sim::stats::Account::Merchant(0);
    // Half the stock times the margin gives 31 units, of which 3 are lost in transit.
    assert_eq!(result.lots.owned_by(0, seller), 69);
    assert_eq!(result.lots.owned_by(1, buyer), 28);
    assert_eq!((result.sold[0], result.deposited[1]), (31, 28));
    assert_eq!((result.cash[0], result.household_cash[0]), (690, 310));
}

#[test]
fn aggregate_foreign_flow_settles_within_available_reserves() {
    let seller = fes_sim::stats::Account::Households(0);
    let buyer = fes_sim::stats::Account::Merchant(1);
    for reserve in [0, 66] {
        let result = run_aggregate_flow(true, reserve, 0);
        let shipped = (reserve / 11) as i32;
        let arrived = shipped - i32::from(shipped > 0);
        assert_eq!(result.lots.owned_by(0, seller), 100 - shipped);
        assert_eq!(result.lots.owned_by(1, buyer), arrived);
        assert_eq!(
            result.cash,
            [
                1000 + i64::from(shipped),
                1000 - reserve - i64::from(shipped) * 3
            ]
        );
        assert_eq!(result.international, [0, reserve]);
        assert_eq!(result.national, [0, i64::from(shipped) * 3]);
        assert_eq!(result.household_cash[0], i64::from(shipped) * 10);
        assert_eq!(
            result.journal.foreign_flows().len(),
            usize::from(shipped > 0)
        );
        if shipped > 0 {
            let goods = &result.journal.goods()[0];
            assert_eq!(
                (goods.seller, goods.buyer, goods.qty),
                (seller, buyer, i64::from(shipped))
            );
        }
    }
}

#[test]
fn aggregate_foreign_flow_records_freight_exchange_and_landed_cost() {
    use fes_sim::stats::{Account, TransferKind};

    let result = run_aggregate_flow(true, 66, Fx::from_permille(100).raw());
    let buyer = Account::Merchant(1);
    assert_eq!(result.cash, [1006, 909]);
    assert_eq!(result.international, [0, 73]);
    assert_eq!(result.national, [0, 18]);
    let payment =
        |kind| {
            result.journal.records().iter().find_map(|entry| {
                (entry.payer == buyer && entry.kind == kind).then_some(entry.amount)
            })
        };
    assert_eq!(payment(TransferKind::Purchase), Some(60));
    assert_eq!(payment(TransferKind::Fee), Some(6));
    assert_eq!(payment(TransferKind::FxFee), Some(7));
    assert_eq!(result.journal.foreign_flows()[0].paid.len(), 2);
    let lot = result.lots.quote(1, Account::Player(0), 5)[0];
    assert_eq!(lot.units, 5);
    assert_eq!(lot.basis.unwrap().book, 75);
}

/// C# `IdleMerchantBehavior`: merchant groups exist but never trade or travel.
#[test]
fn idle_merchants_keep_their_cash_and_place() {
    let mut sim = SimulationBuilder::from_data(&sample_config(&[]), 42)
        .expect("builder")
        .remove_system("agents.contracts")
        .replace_system(Box::new(MerchantSystem::idle()))
        .build()
        .expect("build");
    let before = (agents(&sim).cash.clone(), agents(&sim).node.clone());
    assert!(!before.0.is_empty());
    for _ in 0..3 {
        sim.step().expect("step");
    }
    assert_eq!(
        before,
        (agents(&sim).cash.clone(), agents(&sim).node.clone())
    );
}

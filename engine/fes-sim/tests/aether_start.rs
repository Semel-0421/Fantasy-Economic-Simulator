//! The nation opens a source of stone before ordinary building (era change A1 to A4).
use crate::common::eras::{build_in, db, know_one, open_rows};
use crate::site_week::Yard;
use fes_sim::agents::development::{DevelopmentState, StateProject};
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::places::project_kind as kind;
use fes_sim::agents::state_projects::StateProjectSystem;
use fes_sim::agents::{BankState, FacilityTable, PurseState};
use fes_sim::economy::HouseholdState;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};

fn rich_state() -> Simulation {
    let mut sim = prepared(build_in((2, 3), 42));
    know_one(&mut sim, 0, "power", 3);
    sim
}

fn prepared(mut sim: Simulation) -> Simulation {
    let world = &mut sim.context_mut().world;
    world.get_mut::<BankState>().reserve[0] = 100_000_000;
    world.get_mut::<HouseholdState>().necessity_wanted.fill(0);
    world.get_mut::<HouseholdState>().necessity_met.fill(0);
    world.get_mut::<DevelopmentState>().projects.clear();
    sim
}

fn plan(sim: &mut Simulation, turn: i32) {
    sim.context_mut().clock_mut().turn = turn;
    StateProjectSystem::default()
        .execute(sim.context_mut())
        .unwrap();
}

fn projects(sim: &Simulation) -> Vec<&StateProject> {
    sim.world()
        .get::<DevelopmentState>()
        .projects
        .iter()
        .filter(|p| p.nation == 0)
        .collect()
}

fn first(sim: &Simulation) -> &StateProject {
    let projects = projects(sim);
    assert_eq!(projects.len(), 1, "{projects:?}");
    let p = projects[0];
    assert_eq!(p.kind, kind::MINE);
    assert_eq!(db(sim).facilities[p.def_index as usize].key, "aether_mine");
    p
}

fn excess(sim: &Simulation) -> i64 {
    let services = &sim.context().services;
    state_excess(
        sim.world(),
        services.get(),
        services.get(),
        &services.database.config,
        0,
    )
}

fn mine_yard(mut sim: Simulation) -> Yard {
    plan(&mut sim, 52);
    let mine = first(&sim);
    assert!(mine.done_turn > 52);
    let place = mine.node;
    assert_ne!(
        sim.context().services.get::<NodeTable>().tag_mask[place as usize]
            & db(&sim).tag_bit("aether_vein").unwrap(),
        0
    );
    assert_eq!(mine.tiles.len(), 1);
    Yard {
        sim,
        place,
        account: Account::BankReserve(0),
    }
}

fn open_first(sim: Simulation) -> Simulation {
    let mut yard = mine_yard(sim);
    yard.stock();
    let weeks = db(&yard.sim).config.state_project_weeks;
    yard.weeks(weeks);
    yard.states();
    assert_eq!(open_rows(&yard.sim, "aether_mine").len(), 1);
    yard.sim
}

#[test]
fn a_site_that_waits_for_wood_keeps_its_turn() {
    let mut yard = mine_yard(rich_state());
    yard.dry();
    yard.weeks(51);
    yard.states();
    assert!(first(&yard.sim).done_turn > 0);
    yard.week();
    assert!(projects(&yard.sim).is_empty());
    assert_eq!(yard.sim.turn(), 104);
    yard.states();
    assert!(first(&yard.sim).done_turn > 104);
}

#[test]
fn the_other_projects_start_on_what_can_be_spent() {
    let mut sim = build_in((2, 3), 42);
    sim.context_mut().world.get_mut::<BankState>().reserve[0] = 100_000_000;
    plan(&mut sim, 52);
    let mut road = projects(&sim)
        .into_iter()
        .find(|p| p.kind == kind::ROAD)
        .expect("a road")
        .clone();
    road.done_turn = -1;
    let mut sim = build_in((2, 3), 42);
    sim.context_mut()
        .world
        .get_mut::<DevelopmentState>()
        .projects = vec![road];
    let take = excess(&sim);
    sim.context_mut().world.get_mut::<BankState>().reserve[0] -= take;
    assert_eq!(excess(&sim), 0);
    plan(&mut sim, 53);
    assert!(projects(&sim)[0].done_turn > 53);
}

#[test]
fn the_first_aether_mine_goes_before_roads_and_harbours() {
    let mut sim = open_first(rich_state());
    plan(&mut sim, 104);
    assert!(projects(&sim)
        .iter()
        .any(|p| matches!(p.kind, kind::HARBOR | kind::HIGHWAY | kind::ROAD)));
}

#[test]
fn farmland_goes_before_it_only_in_need() {
    let mut sim = rich_state();
    let node = sim.world().get::<PurseState>().nation_nodes[0][0] as usize;
    let people = sim.context_mut().world.get_mut::<HouseholdState>();
    people.necessity_wanted[node] = 10_000;
    people.necessity_met[node] = 0;
    plan(&mut sim, 52);
    let queue = projects(&sim);
    assert_eq!(
        queue.iter().map(|p| p.kind).collect::<Vec<_>>(),
        [kind::FARMLAND, kind::MINE]
    );
    assert_eq!(
        db(&sim).facilities[queue[1].def_index as usize].key,
        "aether_mine"
    );
    assert!(queue[0].done_turn > 52 && queue[1].done_turn == -1);
}

#[test]
fn nothing_else_starts_while_it_waits_for_money() {
    let mut sim = rich_state();
    let cost = db(&sim).config.state_mine_cost;
    let take = excess(&sim) - cost + 1;
    sim.context_mut().world.get_mut::<BankState>().reserve[0] -= take;
    assert_eq!(excess(&sim), cost - 1);
    plan(&mut sim, 52);
    assert_eq!(first(&sim).done_turn, -1);
    plan(&mut sim, 53);
    assert_eq!(first(&sim).done_turn, -1);
    sim.context_mut().world.get_mut::<BankState>().reserve[0] += 1;
    plan(&mut sim, 54);
    assert!(first(&sim).done_turn > 54);
    assert_eq!(excess(&sim), 0);
}

#[test]
fn the_kings_buildings_come_after_the_mine() {
    use fes_sim::agents::discontent::Discontent;
    use fes_sim::agents::dispositions::{Dispositions, Ruling};
    for power in [false, true] {
        let mut sim = prepared(build_in((2, 3), 42));
        if power {
            know_one(&mut sim, 0, "power", 3);
        }
        let world = &mut sim.context_mut().world;
        world
            .get_mut::<Dispositions>()
            .ruling
            .fill(Ruling::Improver as u8);
        world.get_mut::<Discontent>().figure.fill(999);
        plan(&mut sim, 52);
        if power {
            first(&sim);
        } else {
            assert!(projects(&sim).iter().any(|p| p.kind == kind::TEMPLE));
        }
    }
}

#[test]
fn a_nation_without_a_vein_can_still_build() {
    use crate::common::sample_config;
    use fes_data::{database::GameDatabase, EraSpan, MapDef};
    use fes_sim::SimulationBuilder;
    let source = sample_config(&[]);
    let db = GameDatabase::load_eras(&source, EraSpan { start: 2, last: 3 }).unwrap();
    let mut map = MapDef::load(&source).unwrap();
    for node in &mut map.nodes {
        node.tags.retain(|tag| tag != "aether_vein");
    }
    let sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let mut sim = prepared(sim);
    know_one(&mut sim, 0, "power", 3);
    plan(&mut sim, 52);
    let others = projects(&sim);
    assert!(!others.is_empty());
    assert!(others.iter().all(|p| p.kind != kind::MINE));
}

#[test]
fn without_a_vein_or_a_site_the_rule_rests() {
    let mut sim = rich_state();
    let limit = db(&sim).config.state_land_max;
    sim.context_mut()
        .world
        .get_mut::<DevelopmentState>()
        .land_level
        .fill(limit);
    plan(&mut sim, 52);
    let others = projects(&sim);
    assert!(!others.is_empty());
    assert!(others.iter().all(|p| p.kind != kind::MINE));
}

#[test]
fn a_hungrier_ore_village_does_not_hide_the_vein() {
    let mut sim = rich_state();
    let vein = db(&sim).tag_bit("aether_vein").unwrap();
    let nodes = sim.context().services.get::<NodeTable>();
    let mountain = db(&sim).tag_bit("mountain").unwrap();
    let nation = &sim.world().get::<PurseState>().nation_nodes[0];
    let village = nation
        .iter()
        .copied()
        .find(|&n| nodes.tag_mask[n as usize] & (vein | mountain) == mountain)
        .expect("an ore village without a vein");
    let people = sim.context_mut().world.get_mut::<HouseholdState>();
    people.necessity_wanted[village as usize] = 100;
    people.necessity_met[village as usize] = 0;
    plan(&mut sim, 52);
    let queue = projects(&sim);
    let mine = queue
        .iter()
        .find(|p| p.kind == kind::MINE)
        .expect("the first mine");
    assert_ne!(mine.node, village);
    assert_eq!(
        db(&sim).facilities[mine.def_index as usize].key,
        "aether_mine"
    );
}

#[test]
fn it_needs_no_gears() {
    let mut sim = rich_state();
    let gears = crate::common::eras::mid(&sim, "rune_gears").base_index();
    let markets = sim
        .context_mut()
        .world
        .get_mut::<fes_sim::economy::MarketStore>();
    for cell in 0..markets.cell_good.len() {
        if fes_core::GoodId(markets.cell_good[cell]).base_index() == gears {
            crate::common::clear_market_cell(markets, cell);
        }
    }
    let sim = open_first(sim);
    let mine = open_rows(&sim, "aether_mine")[0];
    assert_eq!(sim.world().get::<FacilityTable>().method[mine], 3);
}

mod chain {
    use super::{open_first, rich_state};
    use crate::common::eras::{db, fund, know_all, made, mid, open_rows, price_by_grade, shelve};
    use crate::common::place::Place;
    use crate::common::research::{grant, owners, tech, PLENTY};
    use crate::era_founding::Town;
    use fes_core::{Fx, GoodId};
    use fes_sim::agents::eras::EraSystem;
    use fes_sim::agents::groups::{HABIT_CALCULATING, KIND_STATE_ENTERPRISE};
    use fes_sim::agents::investment::{may_stand, InvestmentSystem};
    use fes_sim::agents::places::allowed;
    use fes_sim::agents::research::Giver;
    use fes_sim::agents::{
        DemandForecast, FacilityTable, GroupTable, PlayerState, ProductionSystem,
    };
    use fes_sim::commands::facility::BuyFacility;
    use fes_sim::economy::{clear_market_order, MarketOrder, MarketStore};
    use fes_sim::stats::{Account, TransferKind};
    use fes_sim::testing::run_alone;
    use fes_sim::world::NodeTable;
    use fes_sim::{Command, Simulation};

    fn dig(sim: &mut Simulation) -> (usize, usize) {
        let f = open_rows(sim, "aether_mine")[0];
        let forecast = sim.context_mut().world.get_mut::<DemandForecast>();
        forecast.by_recipe.clear();
        forecast.plan.fill(Fx::ONE_RAW);
        run_alone(&mut ProductionSystem, sim.context_mut()).expect("the first stone");
        run_alone(&mut EraSystem, sim.context_mut()).expect("open trade");
        let market = sim.world().get::<MarketStore>();
        let (cell, _) = market
            .titled_lots()
            .filter(|(_, lot)| lot.owner == Account::Facility(f as i32))
            .max_by_key(|(_, lot)| lot.units)
            .expect("stone on sale");
        assert_eq!(
            GoodId(market.cell_good[cell]).base_index(),
            mid(sim, "aether_stone").base_index()
        );
        (f, cell)
    }

    #[test]
    fn a_later_mine_follows_a_dear_stone() {
        let mut sim = open_first(rich_state());
        dig(&mut sim);
        let stone = mid(&sim, "aether_stone");
        let markets = sim.world().get::<MarketStore>();
        assert_eq!(markets.good_in_trade[stone.0 as usize], 1);
        fes_sim::testing::eras::make_dear(&mut sim.context_mut().world, stone, 50);
        super::plan(&mut sim, 104);
        let queue = super::projects(&sim);
        let mine = queue
            .iter()
            .find(|p| p.kind == super::kind::MINE)
            .expect("a later mine");
        assert_eq!(
            db(&sim).facilities[mine.def_index as usize].key,
            "aether_mine"
        );
        assert!(queue.len() > 1, "ordinary works can start again");
    }

    #[test]
    fn a_kept_power_right_does_not_stop_the_state() {
        let mut sim = rich_state();
        let power = tech(&sim, "power", 3);
        let holder = owners(&sim, 0)[0];
        grant(&mut sim, (0, power), (Giver::Group(holder), true), &[]);
        let mut sim = open_first(sim);
        let (f, _) = dig(&mut sim);
        let market = sim.world().get::<MarketStore>();
        let mine = Account::Facility(f as i32);
        let worth: i64 = market
            .titled_lots()
            .filter(|(_, lot)| lot.owner == mine)
            .map(|(cell, lot)| {
                let price = market.good_usual_price[market.cell_good[cell] as usize];
                i64::from(lot.units) * i64::from(price)
            })
            .sum();
        let due = worth / 20;
        assert!(due > 0);
        let paid = sim
            .world()
            .journal
            .records()
            .iter()
            .filter(|r| r.payer == mine && r.kind == TransferKind::Royalty);
        assert_eq!(
            paid.map(|r| (r.payee, r.amount)).collect::<Vec<_>>(),
            [(Account::Group(holder), due)]
        );
    }

    #[test]
    fn the_state_sells_its_stone_at_home_and_abroad() {
        let mut sim = open_first(rich_state());
        let (f, cell) = dig(&mut sim);
        let mine = Account::Facility(f as i32);
        for nation in [0, 1] {
            let buyer = owners(&sim, nation)[0];
            fund(&mut sim, buyer as usize, PLENTY);
            let before = sim.world().get::<FacilityTable>().cash[f];
            let order = MarketOrder {
                buyer: Account::Group(buyer),
                cell,
                units: 1,
                limit: i32::MAX,
            };
            let sale = clear_market_order(sim.context_mut(), order).expect("a purchase");
            assert_eq!(sale.unfilled, 0);
            assert_eq!(sale.fills[0].owner, mine);
            let revenue = sim.world().get::<FacilityTable>().cash[f] - before;
            assert!(revenue > 0);
            assert_eq!(revenue, sale.gross - sale.commission - sale.storage);
        }
    }

    #[test]
    fn no_private_owner_digs_aether() {
        let mut sim = open_first(rich_state());
        let f = open_rows(&sim, "aether_mine")[0];
        let table = sim.world().get::<FacilityTable>();
        let node = table.node[f];
        let db = db(&sim);
        let def = &db.facilities[table.def_index[f] as usize];
        let nodes = sim.context().services.get::<NodeTable>();
        assert!(allowed(def, nodes, node));
        assert!(!may_stand(def, nodes, node));
        assert_eq!(
            sim.world().get::<GroupTable>().kind[table.group[f] as usize],
            KIND_STATE_ENTERPRISE
        );
        sim.context_mut().world.get_mut::<PlayerState>().node = node;
        let offer = BuyFacility {
            facility: f as i32,
            price: PLENTY,
            axis: 0,
        };
        let reason = offer.validate(sim.context()).reject().expect("no sale");
        assert_eq!(reason.text, "The state does not sell this facility.");
    }

    #[test]
    fn then_a_refinery_then_a_workshop_on_fuel() {
        let mut town = Town::new(&["bakery"]);
        know_all(&mut town.sim, 3);
        let node = town.node as usize;
        let charcoal = mid(&town.sim, "charcoal");
        shelve(&mut town.sim, node, charcoal, 100);
        town.run(&mut InvestmentSystem::default());
        assert!(open_rows(&town.sim, "aether_refinery").is_empty());

        let stone = mid(&town.sim, "aether_stone");
        shelve(&mut town.sim, node, stone, 300);
        town.sim.context_mut().clock_mut().turn += 52;
        let founded = town.run(&mut InvestmentSystem::default());
        assert_eq!(founded.len(), 1);
        assert_eq!(open_rows(&town.sim, "aether_refinery"), founded);
        town.run(&mut ProductionSystem);
        assert!(made(&town.sim, ["aether_fuel"])[0] > 0);

        let rows = open_rows(&town.sim, "bakery");
        let bakery = rows[0];
        let mut place = Place {
            sim: town.sim,
            rows,
        };
        price_by_grade(&mut place.sim);
        place.ask("bread", 1_000);
        for key in ["flour", "produce", "rune_gears"] {
            place.shelve(key, 1_000);
        }
        place.set_owner(bakery, HABIT_CALCULATING, PLENTY);
        assert_eq!(place.look_at(bakery).0, 3);
        run_alone(&mut ProductionSystem, place.sim.context_mut()).expect("bake on fuel");
        assert!(made(&place.sim, ["bread"])[0] > 0);
    }
}

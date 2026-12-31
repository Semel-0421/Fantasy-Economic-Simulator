//! Whole-world checks for the building race, K11.
use crate::buildings::{finish, level, level_on};
use crate::common::fiscal::{cap_of, give_expected, push_player_state_bond};
use crate::common::land::{node, LandMap, MIDDLE, WEST};
use crate::common::metals::set_turn;
use crate::common::{assert_conserved, metals::move_coins, saved_and_loaded};
use crate::discontent::Land;
use crate::site_week::Yard;
use fes_core::{Fx, WorldLevel};
use fes_sim::agents::buildings::show::shown;
use fes_sim::agents::buildings::temple::around_the_market;
use fes_sim::agents::buildings::BuildingState;
use fes_sim::agents::credit_system::{state_service_due, state_spread};
use fes_sim::agents::discontent::{collected, collected_at, moved, target, Causes};
use fes_sim::agents::finance_system::base_rate;
use fes_sim::agents::intermediation::{Debt, DebtKind};
use fes_sim::agents::splendour::Host;
use fes_sim::agents::{
    buildings::may_stand,
    requests::{Poster, RequestBoard},
    sites::{open_site, SiteSystem},
    tile_works::TileWorksSystem,
};
use fes_sim::agents::{ContractTable, NobleState};
use fes_sim::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::coinage_system::{CoinageSystem, NationMinted};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::debasement::Debased;
use fes_sim::economy::{CurrencyState, HouseholdCash};
use fes_sim::pipeline::System;
use fes_sim::stats::Account;
use fes_sim::testing::households::{buy_bread, pay_nobody};
use fes_sim::testing::{dispatch_alone, run_alone};
use fes_sim::world::{NodeTable, TileWorks, WorkHolder, WorkKind};
use fes_sim::Simulation;
use WorkKind::{Castle, Checkpoint, Temple, Villa, Wall};

/// The land fixture's free border tile in the west.
const WEST_POST: u32 = 4;

/// Installs a single finished level at full condition, as if it already stood.
fn stand(sim: &mut Simulation, kind: WorkKind, place: i32, tile: Option<u32>) -> Host {
    let nodes = sim.context().services.get::<NodeTable>();
    let house = sim.world().get::<NobleState>().house_at(nodes, place);
    assert!(house >= 0);
    let holder = WorkHolder::House(house);
    let work = match tile {
        Some(tile) => level_on(sim, kind, holder, (place, tile)),
        None => level(sim, kind, holder, place),
    };
    finish(sim, work);
    assert_eq!(
        sim.world()
            .get::<TileWorks>()
            .iter()
            .last()
            .unwrap()
            .condition,
        1_000
    );
    Host::House(house)
}

fn year_books(map: &LandMap, build: bool) -> (Simulation, usize) {
    let mut sim = map.build();
    let west = node(&sim, WEST);
    let middle = node(&sim, MIDDLE);
    assert!(!sim
        .world()
        .get::<TileWorks>()
        .iter()
        .any(|work| work.kind.is_building()));
    if build {
        for kind in [Temple, Wall, Castle] {
            stand(&mut sim, kind, west, None);
        }
        stand(&mut sim, Checkpoint, west, Some(WEST_POST));
        stand(&mut sim, Villa, middle, Some(21));
    }

    give_expected(&mut sim, 0, 4_000_000);
    push_player_state_bond(&mut sim, 0, 10_400_000);
    let world = &mut sim.context_mut().world;
    let credibility = world.get_mut::<Credibility>();
    credibility.fiscal[0] = 500;
    credibility.national[0] = 0;
    credibility.year_end_target[0] = 1_000_000;
    credibility.year_end_excess[0] = -600_000;
    credibility.year_end_debt_ratio[0] = 900;
    credibility.deficit_years[0] = 1;
    let debts = &mut world.get_mut::<ContractTable>().intermediation.debts;
    let wage = Debt {
        debtor: Account::Noble(west),
        creditor: Account::Households(west),
        currency: 0,
        kind: DebtKind::Wage,
        accrual_turn: 0,
        row: None,
        outstanding: 10_000,
    };
    debts.push(wage);
    let debt = debts.len() - 1;
    (sim, debt)
}

#[test]
fn the_money_rules_read_no_building() {
    let map = LandMap::new(&[
        "bank.loan_interest_permille,200",
        "statutory.wage_permille,500",
        "fiscal.pledge_permille,250",
        "credibility.bond_spread_permille,100",
        "coinage.debase_deficit_years,2",
        "emergency.chance_permille,0",
    ]);
    let year = |build| {
        let (mut sim, debt) = year_books(&map, build);
        set_turn(&mut sim, 1);
        sim.open_week().unwrap().unwrap();
        let world = sim.world();
        let config = &sim.context().services.database.config;
        let statutory_interest =
            world.get::<ContractTable>().intermediation.debts[debt].outstanding - 10_000;
        let rates = (base_rate(config), statutory_interest);
        let bonds = (
            cap_of(&sim, 0),
            state_spread(world, config, 0),
            state_service_due(world, config, 0, &[]),
        );
        assert_eq!(rates.0, Fx::from_permille(200));
        assert!(rates.1 > 0);
        assert!(bonds.0 > 0 && bonds.1 > 0);
        assert!(bonds.2 > 0);

        // The annual mint reads the same year-end books without a week of upkeep or tax.
        set_turn(&mut sim, WEEKS_PER_YEAR);
        let ctx = sim.context_mut();
        run_alone(&mut CoinageSystem, ctx).unwrap();
        dispatch_alone(ctx).unwrap();
        let events = ctx.events.turn_log().iter().map(|event| (**event).as_any());
        let debasements: Vec<_> = events
            .clone()
            .filter_map(|event| event.downcast_ref::<Debased>().copied())
            .collect();
        let mints: Vec<_> = events
            .filter_map(|event| event.downcast_ref::<NationMinted>().copied())
            .collect();
        assert!(debasements.iter().any(|event| event.nation == 0));
        assert!(mints
            .iter()
            .any(|event| event.nation == 0 && event.coins > 0));
        let world = sim.world();
        (
            rates,
            bonds,
            debasements,
            mints,
            world.get::<Coinage>().clone(),
            world.get::<CurrencyState>().coin_supply.clone(),
        )
    };
    assert_eq!(year(false), year(true));
}

fn clear_weight(line: &str) -> String {
    let mut columns: Vec<_> = line.split(',').collect();
    if matches!(columns.first(), Some(&"temple" | &"wall" | &"checkpoint")) {
        columns[4] = "0";
    }
    columns.join(",")
}

fn land_with_effects_off(off: bool) -> Land {
    let mut config = vec!["households.budget_weeks,1"];
    if off {
        config.extend([
            "temple.calm_permille,0",
            "temple.gift_permille,0",
            "wall.keep_permille,0",
            "wall.burden,0",
            "checkpoint.burden,0",
            "checkpoint.safety_permille,0",
        ]);
    }
    let mut land = Land::with(&config);
    if off {
        let (db, _) = crate::common::on_tiles::load_changed(
            fes_core::testing::free_data_dir(),
            "buildings.csv",
            |text| {
                text.lines()
                    .map(clear_weight)
                    .collect::<Vec<_>>()
                    .join("\n")
            },
        );
        std::sync::Arc::make_mut(&mut land.sim.context_mut().services.database).buildings =
            db.buildings;
    }
    land
}

#[test]
fn without_temples_walls_and_checkpoints_the_week_is_that_of_package_b() {
    const FIGURE: i32 = 400;
    const TAX: i64 = 1_000;
    let week = |kinds: &[WorkKind], off: bool| {
        let mut land = land_with_effects_off(off);
        let place = land.at(WEST);
        let row = place as usize;
        let house = land
            .sim
            .world()
            .get::<NobleState>()
            .house_at(land.sim.context().services.get::<NodeTable>(), place);
        for &kind in kinds {
            let tile = (kind == Checkpoint).then_some(WEST_POST);
            stand(&mut land.sim, kind, place, tile);
        }
        land.hired(WEST, 0);
        land.set_figure(WEST, FIGURE);

        let homes = land.world().get_mut::<HouseholdCash>();
        homes.desired_necessity[row] = 1_250;
        homes.necessity_at_base[row] = 1_250;
        let fifths = [125, 125, 125, 125, 100_000];
        homes.cash[row] = fifths.iter().sum();
        homes.quintile_cash[row * fifths.len()..][..fifths.len()].copy_from_slice(&fifths);
        let ctx = land.sim.context_mut();
        buy_bread(&mut ctx.world, place, 1_250);
        around_the_market(ctx, |ctx| pay_nobody(&mut ctx.world));
        let world = &ctx.world;
        let rule = &ctx.services.database.config.regional;
        let causes = Causes {
            want: 0,
            burden: 0,
            work: 1_000,
        };
        let traditional = target(causes, 0, rule);
        let package_b = (
            moved(FIGURE, traditional),
            collected(TAX, FIGURE, rule.discontent_cut_permille, 0),
            0,
            0,
            0,
        );
        let kept = collected_at(world, &ctx.services, place, TAX);
        let gift = world.get::<BuildingState>().chest_given[row];
        let weight = shown(world, &ctx.services, Host::House(house));
        let burden = land.causes(WEST).burden;
        land.close(WEEKS_PER_QUARTER - 1);
        ((land.figure(WEST), kept, burden, gift, weight), package_b)
    };

    let (empty, package_b) = week(&[], false);
    let (disabled, _) = week(&[Temple, Wall, Checkpoint], true);
    assert_eq!(disabled, empty);
    assert_eq!(empty, package_b);
    let (temple, _) = week(&[Temple], false);
    let (wall, _) = week(&[Wall], false);
    let (checkpoint, _) = week(&[Checkpoint], false);
    assert!(temple.0 < empty.0, "a temple calms the quarter");
    assert!(temple.3 > 0, "a temple receives a weekly gift");
    assert!(wall.1 > empty.1, "a wall keeps part of the tax");
    assert!(wall.2 > empty.2, "a wall burdens its city");
    assert!(checkpoint.2 > empty.2, "a checkpoint burdens its territory");
    assert!(temple.4 > 0 && wall.4 > 0 && checkpoint.4 > 0);
}

/// A live house has the coins for a temple, but not the stone, and a watch on its border.
fn town() -> (Yard, i32) {
    let sim = LandMap::new(&["world.sized_start,1"]).build();
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let nobles = sim.world().get::<NobleState>();
    let town = (0..nodes.count() as i32).find_map(|place| {
        if nodes.level_of(place) != WorldLevel::City {
            return None;
        }
        let house = nobles.house_at(nodes, place);
        if house < 0 {
            return None;
        }
        let post = may_stand(sim.world(), &ctx.services, place, Checkpoint)?;
        let temple = may_stand(sim.world(), &ctx.services, place, Temple)?;
        Some((place, house, post, temple))
    });
    let (place, house, post, temple) = town.expect("a city with both sites");
    let mut yard = Yard {
        sim,
        place,
        account: Account::Noble(house),
    };
    fund(&mut yard);
    let holder = WorkHolder::House(house);
    let guard = level_on(&yard.sim, Checkpoint, holder, (place, post));
    finish(&mut yard.sim, guard);
    TileWorksSystem.execute(yard.sim.context_mut()).unwrap();
    let work = level_on(&yard.sim, Temple, holder, (place, temple));
    let ctx = yard.sim.context_mut();
    open_site(&mut ctx.world, &ctx.services, work);
    let id = ctx.world.get::<TileWorks>().sites().next().unwrap().1.id;
    for good in ["cut_stone", "brick", "lumber"] {
        yard.clear(good);
    }
    run_alone(&mut SiteSystem, yard.sim.context_mut()).expect("the first material orders");
    assert!(yard
        .sim
        .world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .any(|r| r.poster == Poster::Site(id)));
    (yard, id)
}

// Keep a full bill above the reserve even after the annual accounts close.
fn fund(yard: &mut Yard) {
    let Account::Noble(house) = yard.account else {
        unreachable!()
    };
    let world = yard.sim.world();
    let reserve = fes_sim::agents::local_rule::keep(
        world,
        &yard.sim.context().services.database.config,
        house,
    );
    let need = reserve + 500_000 - world.get::<NobleState>().cash[house as usize];
    if need > 0 {
        let nearby = yard.near();
        move_coins(&mut yard.sim, yard.account, nearby, need);
    }
}

fn supply(yard: &mut Yard) {
    fund(yard);
    for good in ["cut_stone", "brick", "lumber"] {
        yard.offer(good, 1_000, yard.base(good));
    }
}

fn state_equal(a: &Simulation, b: &Simulation) {
    assert!(a.save() == b.save(), "different save at week {}", a.turn());
}

fn site_boundary(one: &Simulation, id: i32, marks: &mut [bool; 3]) -> bool {
    let Some((_, s)) = one
        .world()
        .get::<TileWorks>()
        .sites()
        .find(|(work, s)| s.id == id && work.kind == Temple)
    else {
        return false;
    };
    let stages = [0, s.weeks / 2, s.weeks - 1];
    let Some(at) = stages.iter().position(|&step| s.steps == step) else {
        return false;
    };
    let first = !marks[at];
    marks[at] = true;
    first
}

#[test]
fn two_years_conserve_every_coin() {
    let (mut yard, id) = town();
    yard.sim.set_workers(1);
    let mut parallel = Yard {
        sim: saved_and_loaded(&yard.sim),
        ..yard
    };
    parallel.sim.set_workers(8);
    assert_eq!((yard.sim.workers(), parallel.sim.workers()), (1, 8));
    let mut marks = [false; 3];
    for week in 0..2 * WEEKS_PER_YEAR {
        if !marks[2] {
            supply(&mut yard);
            if week < 26 {
                supply(&mut parallel);
            }
        }
        let one = &mut yard.sim;
        let boundary = site_boundary(one, id, &mut marks);
        let reload = boundary || matches!(week, 6 | 12 | 13 | 51 | 52);
        let mut loaded = reload.then(|| saved_and_loaded(one));
        one.advance_week().unwrap();
        assert_conserved(one, &format!("week {week}"));
        crate::splendour_world::check_week(one);
        if let Some(other) = loaded.as_mut() {
            other.advance_week().unwrap();
            state_equal(one, other);
        }
        if week < 26 {
            parallel.sim.advance_week().unwrap();
            if week == 25 {
                state_equal(one, &parallel.sim);
                assert!(
                    one.world()
                        .get::<TileWorks>()
                        .iter()
                        .any(|work| work.kind == Temple
                            && work.from == yard.place
                            && work.is_standing()),
                    "the temple was finished during the parallel comparison"
                );
            }
        }
    }
    assert_eq!(
        marks, [true; 3],
        "save before start, halfway and before completion"
    );
}

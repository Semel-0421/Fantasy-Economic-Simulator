//! Plan 4m Task 5 (spec A1, A2): solith made without a vein by the transmutation works of era 4.
use crate::common;

use common::coinage::{assert_metal_identity, assert_on_or_under_path, SOUND};
use common::metals::{assert_physical_balance, move_coins, world_at_era, world_at_era_with};
use common::{assert_conserved, clear_market_cell};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{Fx, QualityGrade::Mid};
use fes_data::{database::GameDatabase, defs::RecipeLine, FileDataSource};
use fes_sim::agents::facilities::{NewFacility, MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::{
    BankState, DemandForecast, FacilityTable, InputStore, ProductionSystem, PurseState,
};
use fes_sim::economy::coinage::{Coinage, SOLITH};
use fes_sim::economy::metal_flows::MetalFlows;
use fes_sim::economy::mining_rights::{allowed_this_week, MiningRights};
use fes_sim::economy::MarketStore;
use fes_sim::pipeline::System;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::Simulation;

const WORKS: &str = "transmutation_works";

fn def_of(sim: &Simulation) -> Option<usize> {
    let db = &sim.context().services.database;
    db.facilities.iter().position(|d| d.key == WORKS)
}

fn works_of(sim: &Simulation) -> Vec<usize> {
    let def = def_of(sim).expect("era 4 has the works") as i32;
    let table = sim.world().get::<FacilityTable>();
    (0..table.count())
        .filter(|&f| table.def_index[f] == def && table.level[f] > 0)
        .collect()
}

fn item(sim: &Simulation, key: &str) -> i32 {
    let db = &sim.context().services.database;
    db.try_get_good(key, Mid).expect("a good").0
}

/// Fills the store of the works with the inputs of one week.
fn supply(sim: &mut Simulation, works: usize) {
    let inputs = [("alchemic_reagent", 40), ("copper", 10)].map(|(k, n)| (item(sim, k), n));
    let store = sim.context_mut().world.get_mut::<InputStore>();
    for (good, units) in inputs {
        store.set_cap(works, good, units);
        store.add(works, good, units);
    }
}

/// One works alone, with a week's inputs, coins, and a market that asks for all it makes.
fn one_works() -> (Simulation, usize) {
    let mut sim = world_at_era(4, 42);
    let works = works_of(&sim)[0];
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    table.level.fill(0);
    table.level[works] = 1;
    table.efficiency[works] = Fx::ONE_RAW;
    table.cash[works] = 10_000_000;
    let world = &mut sim.context_mut().world;
    world.get_mut::<DemandForecast>().plan.fill(Fx::ONE_RAW);
    let markets = world.get_mut::<MarketStore>();
    for cell in 0..markets.cell_count() {
        clear_market_cell(markets, cell);
    }
    supply(&mut sim, works);
    (sim, works)
}

fn nation_of(sim: &Simulation, works: usize) -> usize {
    let node = sim.world().get::<FacilityTable>().node[works] as usize;
    sim.world().get::<PurseState>().node_float[node] as usize
}

/// No nation lacks bullion, or every nation does and can pay for it.
fn set_need(sim: &mut Simulation, lacking: bool) {
    let world = &mut sim.context_mut().world;
    let target = if lacking { 100_000_000_000 } else { 0 };
    world.get_mut::<Coinage>().path_target.fill(target);
    if lacking {
        world.get_mut::<BankState>().reserve.fill(100_000_000_000);
    }
}

fn produce(sim: &mut Simulation) {
    ProductionSystem.execute(sim.context_mut()).unwrap();
}

fn on_the_market(sim: &Simulation, works: usize) -> i64 {
    let solith = item(sim, "solith");
    let markets = sim.world().get::<MarketStore>();
    (0..markets.cell_count())
        .filter(|&c| markets.cell_good[c] == solith)
        .map(|c| i64::from(markets.owned_by(c, Account::Facility(works as i32))))
        .sum()
}

/// The (good, grade, units) of a recipe's lines.
fn lines(db: &GameDatabase, lines: &[RecipeLine]) -> Vec<(String, u8, i32)> {
    let row = |l: &RecipeLine| {
        let good = db.good(l.good);
        (good.base_key.clone(), good.grade() as u8, l.quantity)
    };
    lines.iter().map(row).collect()
}

#[test]
fn transmutation_recipe_is_in_the_data() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let source = FileDataSource::new(dir);
        for era in 1..=4 {
            let db = GameDatabase::load_at_era(&source, era).unwrap();
            let recipe = db.recipes.iter().find(|r| r.key == "transmutation_e4");
            assert_eq!(recipe.is_some(), era == 4, "era {era}");
            let Some(recipe) = recipe else { continue };
            let mid = Mid as u8;
            assert_eq!(
                lines(&db, &recipe.inputs),
                [
                    ("alchemic_reagent".to_string(), mid, 40),
                    ("copper".to_string(), mid, 10)
                ]
            );
            assert_eq!(
                lines(&db, &recipe.outputs),
                [("solith".to_string(), mid, 40)]
            );
            assert!(recipe.aids.is_empty());
        }
    }
}

#[test]
fn works_runs_only_from_era_4() {
    assert_eq!(def_of(&world_at_era(3, 42)), None);
    let (mut sim, works) = one_works();
    set_need(&mut sim, false);
    produce(&mut sim);
    assert_eq!(on_the_market(&sim, works), 40);
}

#[test]
fn works_needs_no_mining_right() {
    let sim = world_at_era(4, 42);
    let works = works_of(&sim)[0];
    let services = &sim.context().services;
    assert_eq!(allowed_this_week(sim.world(), services, works), None);
    assert_eq!(sim.world().get::<MiningRights>().row(works), None);
}

#[test]
fn transmuted_solith_is_pre_empted() {
    let (mut sim, works) = one_works();
    set_need(&mut sim, true);
    let nation = nation_of(&sim, works);
    let bullion = |sim: &Simulation| sim.world().get::<Coinage>().bullion[SOLITH][nation];
    let before = bullion(&sim);
    produce(&mut sim);
    let paid: Vec<(Account, i64)> = sim
        .world()
        .journal
        .records()
        .iter()
        .filter(|r| r.kind == TransferKind::MetalPurchase)
        .map(|r| (r.payee, r.amount))
        .collect();
    assert_eq!(paid, [(Account::Facility(works as i32), 40 * 8_000)]);
    assert_eq!(bullion(&sim) - before, 40);
    assert_eq!(on_the_market(&sim, works), 0);

    // A crown that lacks only ten units leaves the rest to the market.
    let (mut sim, works) = one_works();
    set_need(&mut sim, true);
    let coins = 10 * 8_000;
    sim.context_mut().world.get_mut::<BankState>().reserve[nation] = coins;
    produce(&mut sim);
    let taken = bullion(&sim) - before;
    assert!((0..=10).contains(&taken), "{taken}");
    assert_eq!(on_the_market(&sim, works), 40 - taken);
}

#[test]
fn transmuted_solith_is_counted_as_made() {
    for lacking in [false, true] {
        let (mut sim, _) = one_works();
        set_need(&mut sim, lacking);
        let before = sim.world().get::<MetalFlows>().clone();
        produce(&mut sim);
        let flows = sim.world().get::<MetalFlows>();
        assert_eq!(flows.made[SOLITH] - before.made[SOLITH], 40_000);
        assert_eq!(flows.dug, before.dug);
        assert_eq!(flows.worked_in, before.worked_in);
    }
}

/// Twenty works in one nation, their inputs supplied. A debasement may pass the path, so none comes.
fn run_with_works(years: i32) {
    let mut sim = world_at_era_with(4, 42, &SOUND);
    let first = works_of(&sim)[0];
    let table = sim.context_mut().world.get_mut::<FacilityTable>();
    let mut works = vec![first];
    while works.len() < 20 {
        works.push(table.add(NewFacility {
            node: table.node[first],
            def_index: table.def_index[first],
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: table.method[first],
            method_turn: -1,
        }));
    }
    for &f in &works {
        move_coins(&mut sim, Account::Facility(f as i32), first, 200_000);
    }
    let end = sim.turn() + 52 * years;
    while sim.turn() < end {
        for &f in &works {
            if sim.world().get::<FacilityTable>().level[f] > 0 {
                supply(&mut sim, f);
            }
        }
        let report = sim.step().expect("step");
        let what = format!("turn {}", report.turn);
        assert_conserved(&sim, &what);
        assert_on_or_under_path(&sim, &what);
        if report.turn % 52 == 0 {
            assert_metal_identity(&sim, &what);
            assert_physical_balance(&sim, &what);
        }
    }
    let made = sim.world().get::<MetalFlows>().made[SOLITH];
    assert!(made > 0, "the works ran");
    println!("{years} years, solith made: {} units", made / 1000);
}

#[test]
fn path_bounds_coins_with_transmutation_for_a_year() {
    run_with_works(1);
}

#[test]
#[ignore = "long gate: 10 years"]
fn path_bounds_coins_with_transmutation() {
    run_with_works(10);
}

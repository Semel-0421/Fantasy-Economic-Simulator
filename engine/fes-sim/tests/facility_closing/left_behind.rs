use super::*;
use crate::common::place::Place;
use fes_core::Fx;
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::eras::EraSystem;
use fes_sim::agents::orders::RecipePlan;
use fes_sim::agents::production::lines_of;
use fes_sim::agents::{DemandForecast, ProductionSystem};
use fes_sim::stats::series::idle::Outcome;
use fes_sim::testing::run_alone;

const NEW_YEAR: i32 = 52;

fn marked_farm(standing: bool, loan: bool) -> Scene {
    let place = Place::new(&["grain_farm"]);
    let f = place.rows[0];
    let recipe = place.recipe(f, 1);
    let group = place.table().group[f];
    let mut scene = Scene {
        sim: place.sim,
        f,
        group,
    };
    scene.close(); // Open the books.
    let lines = lines_of(scene.sim.context());
    let output = (lines.start[f]..lines.start[f + 1])
        .find(|&k| lines.is_input[k] == 0)
        .unwrap();
    let ctx = scene.sim.context_mut();
    // Place switched the other farms off, but their opening crops remain.
    *ctx.world.get_mut::<StandingCrops>() = StandingCrops::default();
    let store = ctx.world.get_mut::<InputStore>();
    for line in &recipe.inputs {
        store.set_cap(f, line.good.0, 10_000);
        store.add(f, line.good.0, 10_000);
    }
    // Even with a full plan and seed in store, a marked farm must stop sowing.
    let forecast = ctx.world.get_mut::<DemandForecast>();
    forecast.by_recipe.insert(
        (lines.cell[output], recipe.index as u32),
        RecipePlan::new(Fx::ONE_RAW, 0),
    );
    run_alone(&mut ProductionSystem, ctx).unwrap();
    assert!(scene.crop().0 > 0, "the unmarked farm sows");
    if !standing {
        scene.empty_the_field();
    }
    scene.set_cash(1_000_000, 1_000_000);
    let nation = scene.nation();
    let ctx = scene.sim.context_mut();
    ctx.clock_mut().turn = NEW_YEAR;
    ctx.world.get_mut::<FacilityTable>().loss_years[f] = 2;
    if loan {
        ctx.world
            .get_mut::<NpcLoanTable>()
            .add(f as i32, nation, 30, 1);
    }
    let crop = scene.crop();
    scene.close();
    assert_eq!(scene.sim.world().get::<FacilityTable>().due[f], NEW_YEAR);
    assert_eq!(scene.crops().closing(f), Closing::AfterHarvest);
    assert_eq!(scene.crop(), crop);
    assert!(scene.level() > 0);
    scene
}

fn week(scene: &mut Scene) {
    let ctx = scene.sim.context_mut();
    ctx.clock_mut().advance();
    run_alone(&mut ProductionSystem, ctx).unwrap();
    // The only active workshop is seasonal, so shelf room cannot stop its sowing.
    let idle = &ctx.world.stats_series().idle.current.rows;
    let farm = idle.values().find(|row| row.run_weeks > 0).unwrap();
    let no_demand = Outcome::NoDemand as usize - Outcome::MissingInput as usize;
    assert_eq!(farm.idle_weeks[no_demand], i64::from(ctx.turn() - NEW_YEAR));
    run_alone(&mut BankSystem, ctx).unwrap();
    run_alone(&mut EraSystem, ctx).unwrap();
    scene.close();
}

#[test]
fn a_farm_brings_its_crop_in_first() {
    let mut scene = marked_farm(true, false);
    let units = |s: &Scene| s.goods().values().map(|v| v.0).sum::<i64>();
    let before = units(&scene);
    for _ in 1..=52 {
        week(&mut scene);
        if !scene.crops().is_standing(scene.f) {
            assert!(
                units(&scene) > before,
                "the harvest reached the store or market"
            );
            scene.assert_row_is_empty();
            assert_eq!(
                scene.sim.world().get::<FacilityTable>().closed[scene.f],
                scene.sim.turn()
            );
            return;
        }
        assert!(scene.level() > 0);
        assert_eq!(scene.crops().closing(scene.f), Closing::AfterHarvest);
    }
    panic!("the crop was never brought in");
}

fn wait_for_repayment(standing: bool) {
    let mut scene = marked_farm(standing, true);
    let f = scene.f;
    let mut harvested = !standing;
    for n in 1..30 {
        week(&mut scene);
        let loans = scene.sim.world().get::<NpcLoanTable>();
        let row = loans.find(f as i32).expect("the loan is still outstanding");
        assert_eq!(loans.balance[row], 30 - i64::from(n));
        assert!(scene.level() > 0);
        assert_eq!(scene.sim.world().get::<FacilityTable>().closed[f], -1);
        harvested |= !scene.crops().is_standing(f);
        if harvested {
            assert_eq!(scene.crop(), (0, 0), "nothing sown in week {n}");
            assert_eq!(scene.crops().closing(f), Closing::AtYearEnd);
        } else {
            assert_eq!(scene.crops().closing(f), Closing::AfterHarvest);
        }
    }
    assert!(harvested, "the crop came in before repayment");
    week(&mut scene);
    assert!(scene
        .sim
        .world()
        .get::<NpcLoanTable>()
        .find(f as i32)
        .is_none());
    assert_eq!(
        scene.sim.world().get::<FacilityTable>().closed[f],
        NEW_YEAR + 30
    );
    scene.assert_row_is_empty();
}

#[test]
fn a_farm_with_crop_and_loan_sows_no_more() {
    wait_for_repayment(true);
}

#[test]
fn a_farm_between_two_crops_with_a_loan_does_not_sow() {
    wait_for_repayment(false);
}

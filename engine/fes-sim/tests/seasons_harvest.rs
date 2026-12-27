//! A seasonal farm grows all year and brings its crop in over its season; nothing of the crop or
//! of its cost is lost on the way (seasons design G1 to G3, S1, S2).
use crate::common::seasons::{seed_data, Farmland};
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::groups::KIND_CLOSED_COMPANY;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::GroupTable;
use fes_sim::commands::facility::RepurposeFacility;
use fes_sim::economy::MarketStore;
use fes_sim::seasons::crops::StandingCrops;
use fes_sim::stats::production_accounts::ProductionClass;
use fes_sim::stats::Account;
use fes_sim::{Command, CommandResult, Simulation};

/// Cost of the crop that grows at farm `f`.
fn growing_cost(land: &Farmland, f: usize) -> i64 {
    let lines = land.crops().lines(f).iter();
    lines.map(|line| line.growing_cost.book).sum()
}

/// The weeks in which farm `f`'s crop grew, each checked to have gained cost.
fn weeks_that_added_cost(key: &str, nth: usize) -> i32 {
    let mut land = Farmland::new(key);
    let f = land.farms[nth];
    let mut grew = 0;
    for turn in 0..75 {
        let harvest = land.crops().harvest_begun(f);
        let (units, cost) = (land.growing(f), growing_cost(&land, f));
        land.step(1);
        if land.crops().harvest_begun(f) == harvest && land.growing(f) > units {
            grew += 1;
            assert!(growing_cost(&land, f) > cost, "{key} {f}, turn {turn}");
        }
    }
    grew
}

/// The lead's R-b: no input of a farm has an unknown cost, so no run's cost is lost to its crop.
#[test]
fn every_run_adds_its_cost_to_the_crop() {
    for key in ["grain_farm", "produce_farm"] {
        for nth in 0..2 {
            assert!(weeks_that_added_cost(key, nth) > 60, "{key}");
        }
    }
}

#[test]
fn a_farm_sells_nothing_of_a_crop_outside_its_season() {
    let mut land = Farmland::new("produce_farm");
    let f = land.farms[0];
    while land.left(f) > 0 || land.season(f).weeks_done < land.season(f).length {
        land.step(1);
    }
    let own = Account::Facility(f as i32);
    let shelf = |land: &Farmland| -> i64 {
        let markets = land.sim.world().get::<MarketStore>();
        (0..markets.cell_count())
            .map(|cell| i64::from(markets.owned_by(cell, own)))
            .sum()
    };
    let (mut last, mut weeks) = ((shelf(&land), land.growing(f)), 0);
    while land.season(f).weeks_done == land.season(f).length {
        land.step(1);
        let now = (shelf(&land), land.growing(f));
        assert!(now.0 <= last.0, "nothing new on the shelf");
        assert!(now.1 >= last.1);
        weeks += i32::from(now.1 > last.1);
        last = now;
    }
    assert!(weeks > 20, "it worked {weeks} weeks");
}

/// G3, and what grows in the season waits for the next harvest.
#[test]
fn the_harvest_is_the_crop_times_the_yield() {
    let mut land = Farmland::new("grain_farm");
    let farms = land.farms.clone();
    let mut begun = 0;
    for _ in 0..60 {
        let seasons: Vec<_> = farms.iter().map(|&f| land.season(f)).collect();
        let before: Vec<_> = farms
            .iter()
            .map(|&f| {
                (
                    land.crops().harvest_begun(f),
                    land.crops().lines(f).to_vec(),
                )
            })
            .collect();
        land.step(1);
        for ((&f, now), (harvest, lines)) in farms.iter().zip(&seasons).zip(before) {
            if harvest == Some(now.harvest) {
                let grown: i64 = lines.iter().map(|line| line.growing).sum();
                assert!(land.growing(f) >= grown, "the season takes none of it");
                continue;
            }
            for line in lines {
                let target =
                    line.target - line.taken + line.growing * i64::from(now.yield_permille) / 1000;
                let found = land.crops().lines(f).iter().find(|l| l.good == line.good);
                assert_eq!(found.map(|l| l.target), Some(target), "farm {f}");
                begun += 1;
            }
        }
    }
    assert!(begun >= farms.len());
}

/// Units of `class` the farms' own type posted so far this quarter.
fn posted(sim: &Simulation, def: i32, class: ProductionClass) -> i64 {
    let totals = &sim.world().production_evidence().current.totals;
    totals
        .iter()
        .filter(|((_, d, _, c), _)| *d == def && *c == class as u8)
        .map(|(_, total)| total.quantity)
        .sum()
}

#[test]
fn production_is_counted_in_the_week_of_release() {
    let mut land = Farmland::new("produce_farm");
    let def = {
        let f = land.farms[0];
        land.table().def_index[f]
    };
    let all: Vec<usize> = {
        let table = land.table();
        (0..table.count())
            .filter(|&f| table.def_index[f] == def)
            .collect()
    };
    let (mut quiet, mut busy) = (0, 0);
    for _ in 0..60 {
        let quarter = land.sim.turn() / 13;
        let before = posted(&land.sim, def, ProductionClass::FacilityOutput);
        let taken = |land: &Farmland| -> i64 { all.iter().map(|&f| land.left(f)).sum() };
        let (due, opens) = (
            taken(&land),
            all.iter()
                .any(|&f| land.crops().harvest_begun(f) != Some(land.season(f).harvest)),
        );
        land.step(1);
        if land.sim.turn() / 13 != quarter || opens {
            continue;
        }
        let made = posted(&land.sim, def, ProductionClass::FacilityOutput) - before;
        assert_eq!(made, due - taken(&land));
        *(if made == 0 { &mut quiet } else { &mut busy }) += 1;
    }
    assert!(
        quiet > 0 && busy > 0,
        "{quiet} quiet weeks, {busy} with a release"
    );
}

/// A crop is no stock: between harvests nobody's price, credit, spoilage or trade sees it.
#[test]
fn nobody_sees_a_growing_crop() {
    let mut plain = Farmland::new("grain_farm");
    let mut rich = Farmland::new("grain_farm");
    let f = plain.farms[0];
    let good = plain.crops().lines(f)[0].good;
    let world = &mut rich.sim.context_mut().world;
    world
        .get_mut::<StandingCrops>()
        .grow(f, good, 1_000_000, None);
    let mut weeks = 0;
    while plain.crops().harvest_begun(f) == Some(plain.season(f).harvest) && weeks < 20 {
        plain.step(1);
        rich.step(1);
        weeks += 1;
    }
    assert!(weeks > 4, "{weeks} weeks before the harvest");
    assert_eq!(rich.growing(f), plain.growing(f) + 1_000_000);
    let crops = plain.crops().clone();
    *rich.sim.context_mut().world.get_mut::<StandingCrops>() = crops;
    assert_eq!(rich.sim.world_hash(), plain.sim.world_hash());
}

fn close(land: &mut Farmland, f: usize) -> i32 {
    let groups = land.sim.context_mut().world.get_mut::<GroupTable>();
    let closed = groups.add_wholesaler(0);
    groups.kind[closed as usize] = KIND_CLOSED_COMPANY;
    std::mem::replace(&mut land.table().group[f], closed)
}

#[test]
fn a_blocked_season_is_opened_and_waits() {
    let mut land = Farmland::new("produce_farm");
    let f = land.farms[0];
    land.step(20);
    let own = close(&mut land, f);
    let began = land.crops().harvest_begun(f);
    assert!(land.growing(f) > 0);
    while land.crops().harvest_begun(f) == began {
        land.step(1);
    }
    land.step(14);
    assert!(land.left(f) > 0);
    assert_eq!(land.growing(f), 0, "a blocked farm grows nothing");
    land.table().group[f] = own;
    land.step(1);
    assert_eq!(land.left(f), 0, "it comes in on the first open week");
}

#[test]
fn a_blocked_week_is_caught_up() {
    let mut land = Farmland::new("produce_farm");
    let f = land.farms[0];
    land.until_mid_season(f);
    let before = land.left(f);
    let own = close(&mut land, f);
    land.step(1);
    assert_eq!(land.left(f), before);
    land.table().group[f] = own;
    land.step(1);
    assert!(land.left(f) < before);
}

#[test]
fn a_new_owner_brings_the_crop_in() {
    let mut land = Farmland::new("produce_farm");
    let f = land.farms[0];
    land.until_mid_season(f);
    let own = land.table().group[f];
    let groups = land.sim.world().get::<GroupTable>();
    let kind = groups.kind[own as usize];
    let other = (0..groups.count() as i32)
        .find(|&g| g != own && groups.kind[g as usize] == kind)
        .expect("another owner");
    land.table().group[f] = other;
    land.step(20);
    assert_eq!(land.left(f), 0);
}

/// The lead's R-a, for the player's command.
#[test]
fn a_change_of_use_waits_for_the_harvest() {
    let mut land = Farmland::new("produce_farm");
    let f = land.farms[0];
    land.table().owner[f] = OWNER_PLAYER;
    land.table().repurposable[f] = 1;
    let node = land.table().node[f];
    land.sim.context_mut().world.get_mut::<PlayerState>().node = node;
    let command = RepurposeFacility {
        facility: f as i32,
        def_key: "bakery".into(),
    };
    let reason = |land: &Farmland| match command.validate(land.sim.context()) {
        CommandResult::Error(text) => text,
        other => panic!("{other:?}"),
    };
    let waits = "The facility may not change its use before its harvest is in.";
    assert_eq!(reason(&land), waits);
    *land.sim.context_mut().world.get_mut::<StandingCrops>() = Default::default();
    assert_ne!(
        reason(&land),
        waits,
        "a bare field is refused for other reasons only"
    );
}

#[test]
fn a_crop_partly_brought_in_survives_a_save() {
    let mut land = Farmland::new("produce_farm");
    let f = land.farms[0];
    land.step(60);
    land.until_mid_season(f);
    let mut lines = land.crops().lines(f).iter();
    assert!(lines.any(|line| line.taken > 0 && line.cost.group.is_some()));
    assert!(growing_cost(&land, f) > 0);
    let (db, map) = seed_data();
    let mut loaded = Simulation::load(db, map, &land.sim.save()).expect("load");
    for _ in 0..8 {
        land.sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(land.sim.world_hash(), loaded.world_hash());
    }
}

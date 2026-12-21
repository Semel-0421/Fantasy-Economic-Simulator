//! Living-start sizing reaches the actual turn-0 facilities; the default keeps its fixture.
use crate::common;
use fes_core::testing::{fixture_json, free_data_dir, fullscale_data_dir};
use fes_core::{Fx, IndustryTier, QualityGrade, WorldLevel};
use fes_data::{DataError, DataSource, FileDataSource};
use fes_sim::agents::investment::output_scale;
use fes_sim::agents::places::allowed;
use fes_sim::agents::start::demand::{regions, solve};
use fes_sim::agents::FacilityTable;
use fes_sim::world::NodeTable;
use fes_sim::Simulation;
use std::path::PathBuf;

struct Source {
    inner: FileDataSource,
    rows: Vec<String>,
}
impl DataSource for Source {
    fn exists(&self, name: &str) -> bool {
        self.inner.exists(name)
    }
    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.inner.read_text(name)?;
        if name != "config.csv" {
            return Ok(text);
        }
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        for row in &self.rows {
            let key = row.split(',').next().unwrap();
            lines.retain(|l| !l.starts_with(&format!("{key},")));
            lines.push(row.clone());
        }
        Ok(lines.join("\n"))
    }
}
fn sized(dir: PathBuf, extra: &[&str]) -> Simulation {
    common::build(
        &Source {
            inner: FileDataSource::new(dir),
            rows: ["world.sized_start,1", "world.prehistory_weeks,0"]
                .into_iter()
                .chain(extra.iter().copied())
                .map(str::to_owned)
                .collect(),
        },
        1,
    )
}

fn can_make(sim: &Simulation, continent: i32, good: usize) -> bool {
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    db.facilities.iter().any(|def| {
        let level = if def.tier == IndustryTier::Primary {
            WorldLevel::Village
        } else {
            WorldLevel::City
        };
        db.recipes[def.recipe]
            .outputs
            .iter()
            .any(|l| l.good.base_index() as usize == good)
            && (0..nodes.count() as i32).any(|n| {
                nodes.continent[n as usize] == continent
                    && nodes.level_of(n) == level
                    && allowed(def, nodes, n)
            })
    })
}

fn capacity(sim: &Simulation, def: i32, continent: i32) -> i64 {
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let fs = sim.world().get::<FacilityTable>();
    (0..fs.count())
        .filter(|&f| fs.def_index[f] == def && nodes.continent[fs.node[f] as usize] == continent)
        .map(|f| output_scale(fs.level[f], &db.config).raw())
        .sum()
}

/// The seed-1 flat start matches the recorded run with both living-start switches off.
#[test]
fn sized_start_off_matches_today() {
    let sim = common::build(
        &Source {
            inner: FileDataSource::new(free_data_dir()),
            rows: vec![
                "world.sized_start,0".to_owned(),
                "world.prehistory_weeks,0".to_owned(),
            ],
        },
        1,
    );
    let turn0 = fixture_json("runs/Default_Seed1_ThirtyYears/turn0.json");
    let recorded_hash: u64 = turn0["world_hash"]
        .as_str()
        .expect("recorded turn-0 world hash")
        .parse()
        .expect("numeric turn-0 world hash");
    assert_eq!(sim.world_hash(), recorded_hash);
}

#[test]
#[ignore = "long gate: builds the full-scale sized start"]
fn hand_tools_supply_meets_primary_need() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let sim = sized(dir.clone(), &[]);
        let db = &sim.context().services.database;
        let nodes = sim.context().services.get::<NodeTable>();
        let (demand, _) = solve(db, nodes, sim.world(), 1);
        println!("world {}", dir.display());
        for c in 0..nodes.continent_count() {
            check_continent(&sim, c, &demand);
        }
    }
}

fn check_continent(sim: &Simulation, c: i32, demand: &fes_sim::agents::start::demand::StartDemand) {
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let fs = sim.world().get::<FacilityTable>();
    let rs = regions(nodes);
    let tools = db
        .try_get_good("hand_tools", QualityGrade::Mid)
        .unwrap()
        .base_index();
    let mut tiers = [0; 3];
    let (mut smiths, mut supply, mut need) = (0, 0, 0);
    let mut made = vec![false; db.good_count() / QualityGrade::COUNT];
    for f in 0..fs.count() {
        if nodes.continent[fs.node[f] as usize] != c {
            continue;
        }
        let def = &db.facilities[fs.def_index[f] as usize];
        tiers[def.tier as usize] += 1;
        smiths += i32::from(def.key == "toolsmith");
        let recipe = &db.recipes[def.recipe];
        for line in &recipe.outputs {
            made[line.good.base_index() as usize] = true;
            if line.good.base_index() == tools {
                supply += i64::from(line.quantity) * output_scale(fs.level[f], &db.config).raw()
                    / Fx::ONE_RAW;
            }
        }
        if def.tier == IndustryTier::Primary {
            need += recipe
                .aids
                .iter()
                .filter(|l| l.good.base_index() == tools)
                .map(|l| i64::from(l.quantity))
                .sum::<i64>();
        }
    }
    let missing: Vec<_> = made
        .iter()
        .enumerate()
        .filter(|&(g, &has)| {
            !has && rs.iter().enumerate().any(|(r, region)| {
                nodes.continent[region.city as usize] == c && demand.weekly(r, g as i32) > 0
            })
        })
        .map(|(g, _)| g)
        .collect();
    let feasible: Vec<_> = missing.iter().filter(|&&g| can_make(sim, c, g)).collect();
    let missing_names: Vec<_> = missing
        .iter()
        .map(|&g| db.goods[g * QualityGrade::COUNT].key())
        .collect();
    println!("{} goods, continent {c}: tiers {tiers:?}, toolsmiths {smiths}, tools {supply}, primary need {need}, no maker {missing_names:?}, terrain-eligible missing {}", db.good_count(), feasible.len());
    assert!(
        need > 0 && supply * 100 >= need * 80,
        "continent {c}: {supply}/{need}"
    );
    assert!(feasible.is_empty(), "continent {c}: {feasible:?}");
}

#[test]
fn importer_region_has_no_facility_without_terrain() {
    let sim = sized(free_data_dir(), &[]);
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let fs = sim.world().get::<FacilityTable>();
    let mut importers = 0;
    for region in regions(nodes) {
        for def in &db.facilities {
            if !region.nodes.iter().any(|&n| allowed(def, nodes, n)) {
                importers += 1;
                assert!(!(0..fs.count())
                    .any(|f| fs.def_index[f] == def.index && region.nodes.contains(&fs.node[f])));
            }
        }
    }
    assert!(importers > 0);
    for f in 0..fs.count() {
        let def = &db.facilities[fs.def_index[f] as usize];
        assert!(allowed(def, nodes, fs.node[f]));
        let expected = if def.tier == IndustryTier::Primary {
            WorldLevel::Village
        } else {
            WorldLevel::City
        };
        assert_eq!(nodes.level_of(fs.node[f]), expected, "{}", def.key);
    }
}

#[test]
fn levels_rise_before_slots_overflow() {
    let sim = sized(
        free_data_dir(),
        &[
            "facility.max_level,2",
            "producers.city.secondary,0",
            "producers.village.secondary,0",
            "demand.city.weight_permille,1430",
            "demand.village.weight_permille,1770",
            "currency.coin_supply,10000000000",
        ],
    );
    let fs = sim.world().get::<FacilityTable>();
    let db = &sim.context().services.database;
    assert_eq!(db.era_scale(1).facility_level_cap, 2);
    assert!(fs.level.contains(&2), "slots force expansion");
    assert!(fs.level.iter().all(|&l| l <= 2), "config caps era levels");
    let nodes = sim.context().services.get::<NodeTable>();
    let mut overflowed = 0;
    for region in regions(nodes) {
        for def in db
            .facilities
            .iter()
            .filter(|d| d.tier == IndustryTier::Secondary)
        {
            let found: Vec<_> = (0..fs.count())
                .filter(|&f| fs.def_index[f] == def.index && region.nodes.contains(&fs.node[f]))
                .collect();
            if found.len() > 1 {
                overflowed += 1;
                assert!(
                    found.iter().all(|&f| fs.level[f] == 2),
                    "{} overflows before cap",
                    def.key
                );
            }
        }
    }
    // Each counted group sits at the level cap with rows left over.
    assert!(overflowed > 0, "no secondary group overflowed past the cap");
}

#[test]
fn exclusive_specialties_sized_by_continent() {
    let small = sized(free_data_dir(), &[]);
    let large = sized(
        free_data_dir(),
        &[
            "demand.city.weight_permille,1430",
            "demand.village.weight_permille,1770",
            "currency.coin_supply,10000000000",
        ],
    );
    let db = &small.context().services.database;
    let nodes = small.context().services.get::<NodeTable>();
    let mut grew = false;
    for def in db
        .facilities
        .iter()
        .filter(|d| d.terrain_mask & db.exclusive_tag_mask() != 0)
    {
        for c in 0..nodes.continent_count() {
            let (a, b) = (
                capacity(&small, def.index, c),
                capacity(&large, def.index, c),
            );
            assert!(b >= a, "{} continent {c}: {a} -> {b}", def.key);
            grew |= b > a;
        }
    }
    assert!(grew, "exclusive supply must respond to continental demand");
}

#[test]
fn sized_start_is_deterministic_and_preserves_placements() {
    let sim = sized(free_data_dir(), &[]);
    assert_eq!(sim.world_hash(), sized(free_data_dir(), &[]).world_hash());
    let db = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let rs = regions(nodes);
    let (_, placements) = solve(db, nodes, sim.world(), 1);
    let fs = sim.world().get::<FacilityTable>();
    assert_eq!(
        fs.count(),
        placements.iter().map(|p| p.count as usize).sum::<usize>()
    );
    for p in placements {
        let found = (0..fs.count())
            .filter(|&f| {
                fs.def_index[f] == p.facility_def
                    && fs.level[f] == p.level
                    && rs[p.region].nodes.contains(&fs.node[f])
            })
            .count();
        assert_eq!(found, p.count as usize, "{p:?}");
    }
}

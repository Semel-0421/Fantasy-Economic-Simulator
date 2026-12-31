//! Economy-flow spec 12.3: a village's output sells at its own node only when something there
//! uses the good; otherwise it goes to the nearest ancestor that carries it, and the producer pays
//! the road's per-unit charge for the hops.
use crate::common;

use common::{assert_conserved, build, build_sample, build_written_roads, data_dir};
use fes_core::{Fx, GoodId, IndustryTier, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::{DataError, DataSource, FileDataSource};
use fes_sim::agents::facilities::{NewFacility, MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::production::lines::Lines;
use fes_sim::agents::production::{lines_of, ProductionSystem};
use fes_sim::agents::{DemandForecast, FacilityTable};
use fes_sim::economy::MarketStore;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::{Simulation, System};

/// The node whose market owns `cell`.
fn market_of(m: &MarketStore, cell: usize) -> usize {
    (0..m.market_count())
        .find(|&n| {
            let start = m.market_cell_start[n] as usize;
            (start..start + m.market_cell_count[n] as usize).contains(&cell)
        })
        .expect("a market owns the cell")
}

fn base_of(sim: &Simulation, key: &str) -> i32 {
    let db = &sim.context().services.database;
    db.goods
        .iter()
        .find(|g| g.base_key == key)
        .expect("a good")
        .id
        .base_index()
}

/// Output lines of facilities standing in villages: `(facility, line)`.
fn village_outputs(sim: &Simulation, lines: &Lines) -> Vec<(usize, usize)> {
    let nodes = sim.context().services.get::<NodeTable>();
    let facilities = sim.world().get::<FacilityTable>();
    let mut out = Vec::new();
    for f in 0..facilities.count() {
        if nodes.level_of(facilities.node[f]) != WorldLevel::Village {
            continue;
        }
        for k in lines.start[f]..lines.start[f + 1] {
            if lines.is_input[k] == 0 && lines.cell[k] >= 0 {
                out.push((f, k));
            }
        }
    }
    out
}

/// A village grain farm and its output line.
fn grain_farm(sim: &Simulation, lines: &Lines) -> (usize, usize) {
    let grain = base_of(sim, "grain");
    village_outputs(sim, lines)
        .into_iter()
        .find(|&(_, k)| GoodId(lines.good[k]).base_index() == grain)
        .expect("a village grain farm")
}

#[test]
fn village_grain_sells_at_the_parent_city() {
    let sim = build_sample(&[]);
    let lines = lines_of(sim.context());
    let nodes = sim.context().services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    let (f, k) = grain_farm(&sim, &lines);
    let village = sim.world().get::<FacilityTable>().node[f];
    let sells_at = market_of(markets, lines.cell[k] as usize);
    assert_ne!(village as usize, sells_at, "not at the village");
    assert_eq!(nodes.parent[village as usize] as usize, sells_at);
    assert_eq!(WorldLevel::City, nodes.level_of(sells_at as i32));
    assert!(lines.haul[k] > 0, "the hop costs something");
    let cost = sim
        .context()
        .services
        .get::<RoadDistances>()
        .cost(village, sells_at as i32);
    assert_eq!(cost, Some(lines.haul[k]));
}

#[test]
fn village_good_used_locally_stays_local() {
    let mut sim = build_sample(&[]);
    let lines = lines_of(sim.context());
    // Households there eat it: produce has household demand in a village.
    let produce = base_of(&sim, "produce");
    let local = village_outputs(&sim, &lines)
        .into_iter()
        .find(|&(_, k)| GoodId(lines.good[k]).base_index() == produce);
    if let Some((f, k)) = local {
        let village = sim.world().get::<FacilityTable>().node[f] as usize;
        let markets = sim.world().get::<MarketStore>();
        assert_eq!(village, market_of(markets, lines.cell[k] as usize));
        assert_eq!(0, lines.haul[k]);
    }
    // A facility at the village that takes grain as an input uses it: the farm's grain stays.
    let (farm, k) = grain_farm(&sim, &lines);
    let village = sim.world().get::<FacilityTable>().node[farm];
    let grain = base_of(&sim, "grain");
    let user = {
        let db = &sim.context().services.database;
        db.facilities
            .iter()
            .find(|d| {
                let r = &db.recipes[d.method(db.era()).recipe];
                let grain_line = |l: &fes_data::defs::RecipeLine| l.good.base_index() == grain;
                r.inputs.iter().any(grain_line) && !r.outputs.iter().any(grain_line)
            })
            .expect("a grain user")
            .index
    };
    sim.context_mut()
        .world
        .get_mut::<FacilityTable>()
        .add(NewFacility {
            node: village,
            def_index: user,
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: 1,
            method_turn: -1,
        });
    let lines = lines_of(sim.context());
    let markets = sim.world().get::<MarketStore>();
    assert_eq!(
        village as usize,
        market_of(markets, lines.cell[k] as usize),
        "a facility at the village uses grain"
    );
    assert_eq!(0, lines.haul[k]);
}

fn isolate_producer(sim: &mut Simulation, lines: &Lines, f: usize) {
    for (id, level) in sim
        .context_mut()
        .world
        .get_mut::<FacilityTable>()
        .level
        .iter_mut()
        .enumerate()
    {
        if f != id {
            *level = 0;
        }
    }
    {
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        for a in lines.start[f]..lines.start[f + 1] {
            if lines.is_input[a] != 0 && lines.cell[a] >= 0 {
                common::clear_market_cell(markets, lines.cell[a] as usize);
            }
        }
    }
}

#[test]
fn producer_pays_the_hop_charge() {
    // Isolate haul accounting from utilisation wages (covered by utilisation_wages.rs).
    let mut sim = build_written_roads(&[
        "facility.primary.upkeep,0",
        "facility.secondary.upkeep,0",
        "facility.tertiary.upkeep,0",
        "facility.dividend_permille,0",
        "facility.aided_grade_up_permille,0",
    ]);
    let lines = lines_of(sim.context());
    // A village facility whose output cells no other line feeds, so what it made is what the
    // cells gained; one of its outputs pays a hop charge.
    let feeders = |cell: i32| {
        (0..lines.cell.len())
            .filter(|&k| {
                lines.is_input[k] == 0
                    && (lines.cell[k] == cell
                        || (lines.specialty[k] != 0 && lines.up_cell[k] == cell))
            })
            .count()
    };
    let outputs = |f: usize| -> Vec<usize> {
        (lines.start[f]..lines.start[f + 1])
            .filter(|&a| lines.is_input[a] == 0)
            .collect()
    };
    let f = village_outputs(&sim, &lines)
        .into_iter()
        .map(|(f, _)| f)
        .find(|&f| {
            let ks = outputs(f);
            ks.iter().any(|&k| lines.haul[k] > 0)
                && ks.iter().all(|&k| {
                    lines.cell[k] >= 0 && lines.specialty[k] == 0 && feeders(lines.cell[k]) == 1
                })
        })
        .expect("a village facility nobody shares cells with");
    // Keep the deposit unfilled so the only outlays are its haul and payroll.
    isolate_producer(&mut sim, &lines, f);
    let (cash0, node) = {
        let t = sim.world().get::<FacilityTable>();
        (t.cash[f], t.node[f])
    };
    let before: Vec<(i64, i64)> = outputs(f)
        .iter()
        .map(|&k| {
            let m = sim.world().get::<MarketStore>();
            let cell = lines.cell[k] as usize;
            (
                i64::from(m.good_usual_price[lines.good[k] as usize]),
                sim.world().get::<DemandForecast>().produced[cell],
            )
        })
        .collect();
    ProductionSystem
        .execute(sim.context_mut())
        .expect("production");
    let db = &sim.context().services.database;
    let c = &db.config;
    let (mut haul, mut wages) = (0, 0);
    for (&k, &(base_price, produced0)) in outputs(f).iter().zip(&before) {
        let cell = lines.cell[k] as usize;
        let units = sim.world().get::<DemandForecast>().produced[cell] - produced0;
        assert_eq!(
            units,
            i64::from(
                sim.world()
                    .get::<MarketStore>()
                    .owned_by(cell, fes_sim::stats::Account::Facility(f as i32))
            )
        );
        wages += Fx::mul_int_raw(units * base_price, c.facility_output_wage.raw());
        haul += units * i64::from(lines.haul[k]);
    }
    assert!(haul > 0, "the producer delivered goods away from home");
    let upkeep = wages;
    let expected = cash0 - haul - upkeep;
    let cash = sim.world().get::<FacilityTable>().cash[f];
    assert_eq!(expected, cash, "node {node}: haul {haul}, upkeep {upkeep}");
    assert_conserved(&sim, "after production");
}

/// The shipped data with the city profile cut to consumer goods and tools.
struct LeanCities(FileDataSource);

impl DataSource for LeanCities {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        if name == "market_profiles.csv" {
            return Ok(text.replace("City,*,*,", "City,*,*,consumer\nCity,tools,*,"));
        }
        Ok(text)
    }
}

#[test]
fn city_carries_its_villages_sale_goods() {
    let source = LeanCities(FileDataSource::new(data_dir()));
    let sim = build(&source, 42);
    let db: &GameDatabase = &sim.context().services.database;
    let nodes = sim.context().services.get::<NodeTable>();
    let markets = sim.world().get::<MarketStore>();
    let mut checked = 0;
    for v in 0..nodes.count() {
        if nodes.level_of(v as i32) != WorldLevel::Village {
            continue;
        }
        let city = nodes.parent[v] as usize;
        for def in &db.facilities {
            let fits = def.terrain_mask == 0 || nodes.tag_mask[v] & def.terrain_mask != 0;
            if def.tier != IndustryTier::Primary || !fits {
                continue;
            }
            for line in &db.recipes[def.method(db.era()).recipe].outputs {
                let good = GoodId::from(line.good.base_index(), QualityGrade::Mid);
                assert!(
                    markets.carries(city, good.0),
                    "city {city} carries {} for village {v}",
                    db.goods[good.0 as usize].base_key
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
}

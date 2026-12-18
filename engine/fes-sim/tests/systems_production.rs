//! `agents.production` against the recorded C# turns, plus unit tests ported from the C#
//! `ProductionTests` (only the systems ported so far run in these worlds).
use crate::common;

use fes_core::testing::fixtures_dir;
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_core::{Fx, SimDetail};
use fes_core::{GoodId, IndustryTier};
use fes_data::database::{GameDatabase, CONFIG_FILE};
use fes_data::{DataError, DataSource, FileDataSource, MapDef};
use fes_sim::agents::cargo::warehouse_holder;
use fes_sim::agents::facilities::{OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::production::lines::{build_lines, Lines};
use fes_sim::agents::production::FacilityBankrupt;
use fes_sim::agents::ProductionSystem;
use fes_sim::agents::{
    CargoTable, DemandForecast, DevelopmentState, FacilityTable, InputStore, LodState,
};
use fes_sim::economy::MarketFlows;
use fes_sim::economy::MarketStore;
use fes_sim::replay::{replay_turn, StepFile, StepResult};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeSpecialties, NodeTable, RoadDistances};
use fes_sim::{Simulation, SimulationBuilder, System};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const TURNS: [i32; 8] = [0, 1, 3, 51, 52, 53, 103, 104];
const PORTED: [&str; 4] = [
    "agents.lod",
    "economy.world_events",
    "economy.modifier_fold",
    "agents.production",
];

fn data_dir() -> PathBuf {
    free_data_dir()
}

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(data_dir());
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

#[test]
fn production_matches_on_every_sampled_turn() {
    let (db, map) = definitions();
    for t in TURNS {
        let path = fixtures_dir().join(format!(
            "runs/Default_Seed1_ThirtyYears/steps/turn_{t}.bin.gz"
        ));
        let step = StepFile::read(&path).expect("step file");
        let report = replay_turn(&step, &db, &map, &PORTED).expect("replay");
        assert_eq!(report.first_difference(), None, "turn {t}");
        for id in PORTED {
            let label = format!("system:{id}");
            assert!(
                report
                    .steps
                    .iter()
                    .any(|s| matches!(s, StepResult::Equal { label: l } if *l == label)),
                "turn {t}: {label} did not run in Rust"
            );
        }
    }
}

/// The shipped data with some config keys replaced (C# `TestWorlds.SampleWith`).
struct With {
    inner: FileDataSource,
    config: Vec<(String, String)>,
    /// Leave the aid lines (tools, seed) out of every recipe.
    no_aids: bool,
}

impl DataSource for With {
    fn exists(&self, name: &str) -> bool {
        self.inner.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.inner.read_text(name)?;
        if self.no_aids && name == "recipes.csv" {
            let kept: Vec<&str> = text.lines().filter(|l| !l.contains(",aid,")).collect();
            return Ok(kept.join(
                "
",
            ));
        }
        if name != CONFIG_FILE || self.config.is_empty() {
            return Ok(text);
        }
        let mut lines: Vec<String> = text
            .lines()
            .filter(|l| {
                !self
                    .config
                    .iter()
                    .any(|(k, _)| l.starts_with(&format!("{k},")))
            })
            .map(str::to_string)
            .collect();
        lines.extend(self.config.iter().map(|(k, v)| format!("{k},{v}")));
        Ok(lines.join("\n"))
    }
}

fn sim_with(config: &[(&str, &str)]) -> Simulation {
    let source = With {
        inner: FileDataSource::new(data_dir()),
        config: config
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        no_aids: false,
    };
    SimulationBuilder::from_data(&source, 42)
        .expect("builder")
        .build()
        .expect("build")
}

fn facilities_of(sim: &Simulation, tier: IndustryTier) -> Vec<usize> {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| db.facilities[facilities.def_index[f] as usize].tier == tier)
        .collect()
}

fn start_cash(sim: &Simulation, tier: IndustryTier) -> i64 {
    sim.context().services.database.config.facility_start_cash[tier as usize]
}

fn collect_bankruptcies(sim: &mut Simulation) -> Arc<Mutex<Vec<FacilityBankrupt>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&seen);
    sim.context_mut()
        .events
        .subscribe::<FacilityBankrupt>(move |e, _| {
            into.lock().unwrap().push(*e);
            Ok(())
        });
    seen
}

#[test]
fn facilities_start_with_their_tiers_cash() {
    let sim = sim_with(&[]);
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    for f in 0..facilities.count() {
        let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
        assert_eq!(facilities.cash[f], db.config.facility_start_cash[tier]);
    }
}

#[test]
fn npc_output_stays_with_the_producer_until_a_buyer_pays() {
    let mut sim = sim_with(&[]);
    let farm = players_farm(&mut sim);
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.owner[farm] = OWNER_NPC;
    facilities.level.fill(0);
    facilities.level[farm] = 1;
    ProductionSystem.execute(sim.context_mut()).unwrap();

    let world = sim.world();
    let markets = world.get::<MarketStore>();
    let seller = Account::Facility(farm as i32);
    assert!((0..markets.cell_count()).any(|c| { markets.owned_by(c, seller) > 0 }));
    assert!(!world
        .journal
        .goods()
        .iter()
        .any(|sale| sale.seller == seller));
    assert!(!world
        .journal
        .records()
        .iter()
        .any(|r| r.kind == TransferKind::Purchase && r.payee == seller));
}

/// Give the incoming operator its own capital for the restart.
fn fund_replacement(sim: &mut Simulation, f: usize, player: bool) -> i32 {
    use fes_sim::agents::{groups::KIND_PRIVATE_ENTERPRISE, GroupTable};
    let world = &mut sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[f];
    let group = if player {
        world
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false)
    } else {
        world.get::<FacilityTable>().group[f]
    };
    assert!(group >= 0);
    world.get_mut::<GroupTable>().cash[group as usize] += 1_000_000;
    group
}

#[test]
fn an_unfunded_operator_cannot_recapitalize_the_facility() {
    use fes_sim::agents::{production::bankruptcy::go_bankrupt, GroupTable};
    let mut sim = sim_with(&[]);
    let f = facilities_of(&sim, IndustryTier::Tertiary)[0];
    let group = sim.world().get::<FacilityTable>().group[f] as usize;
    sim.context_mut().world.get_mut::<GroupTable>().cash[group] = 0;
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = -1;
    let before = sim
        .world()
        .get::<fes_sim::economy::HouseholdCash>()
        .cash
        .clone();
    go_bankrupt(sim.context_mut(), f);
    assert_eq!(sim.world().get::<FacilityTable>().cash[f], -1);
    assert_eq!(
        before,
        sim.world().get::<fes_sim::economy::HouseholdCash>().cash
    );
}

#[test]
fn facility_below_zero_cash_goes_bankrupt_after_the_grace_weeks() {
    // Without NPC loans or credit top-ups, which would cover the shortfall (the C# test runs on
    // the default config, where `credit.working_weeks` is 0).
    let mut sim = sim_with(&[
        ("bank.npc_max_reserve_share_permille", "0"),
        ("credit.working_weeks", "0"),
    ]);
    let bakeries = facilities_of(&sim, IndustryTier::Tertiary);
    for &f in &bakeries {
        fund_replacement(&mut sim, f, false);
        // An idle facility no longer pays fixed wages; start in arrears to test the grace period.
        sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = -1;
        // With no cash and an empty input store a bakery cannot make bread.
        let store = sim.context_mut().world.get_mut::<InputStore>();
        for slot in store.slots(f).to_vec() {
            store.take(f, slot.good, slot.qty);
        }
    }
    let weeks = sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    let seen = collect_bankruptcies(&mut sim);
    for _ in 0..weeks - 1 {
        sim.step().unwrap();
    }
    assert!(seen.lock().unwrap().is_empty());
    let facilities = sim.world().get::<FacilityTable>();
    assert!(bakeries
        .iter()
        .all(|&f| facilities.cash[f] < 0 && facilities.negative_cash_weeks[f] == weeks - 1));

    // Inspect the replacement before the request system spends its new working capital.
    ProductionSystem.execute(sim.context_mut()).unwrap();
    sim.context_mut().dispatch_events().unwrap();
    let seen = seen.lock().unwrap();
    let mut got: Vec<usize> = seen.iter().map(|b| b.facility as usize).collect();
    got.sort_unstable();
    assert_eq!(got, bakeries);
    assert!(seen
        .iter()
        .all(|b| !b.was_player_owned && b.warehouse_claim_until == -1));
    let start = start_cash(&sim, IndustryTier::Tertiary);
    let facilities = sim.world().get::<FacilityTable>();
    for f in bakeries {
        assert_eq!(
            (facilities.cash[f], facilities.negative_cash_weeks[f]),
            (start, 0),
            "facility {f}"
        );
    }
}

#[test]
fn a_new_operators_bankruptcy_keeps_the_players_claim_on_the_warehouse() {
    let mut sim = sim_with(&[]);
    let bakery = facilities_of(&sim, IndustryTier::Tertiary)[0];
    fund_replacement(&mut sim, bakery, false);
    let until = sim.turn() + 100;
    let weeks = sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.warehouse_claim_until[bakery] = until;
    facilities.owner[bakery] = OWNER_NPC;
    // The replacement must be able to cover both the deficit and its opening capital.
    facilities.cash[bakery] = -100;
    facilities.negative_cash_weeks[bakery] = weeks;
    let seen = collect_bankruptcies(&mut sim);
    sim.step().unwrap();
    let mine: Vec<FacilityBankrupt> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|b| b.facility as usize == bakery)
        .copied()
        .collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].warehouse_claim_until, until);
    assert_eq!(
        sim.world().get::<FacilityTable>().warehouse_claim_until[bakery],
        until
    );
}

#[test]
fn a_lost_player_facility_goes_to_a_family_and_its_warehouse_is_cleared_after_the_claim() {
    let mut sim = sim_with(&[]);
    let bakery = facilities_of(&sim, IndustryTier::Tertiary)[0];
    let weeks = sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    let replacement = fund_replacement(&mut sim, bakery, true);
    let lost_weeks = sim.context().services.database.config.lost_warehouse_weeks;
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.owner[bakery] = OWNER_PLAYER;
    facilities.cash[bakery] = -100;
    facilities.negative_cash_weeks[bakery] = weeks;
    let holder = warehouse_holder(bakery as i32);
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.add_with_basis(
        holder,
        0,
        2,
        Some(fes_sim::economy::markets::InventoryBasis {
            book: 12,
            group: None,
            tax: None,
        }),
    );
    cargo.change(holder, 0, 1);
    let seen = collect_bankruptcies(&mut sim);
    sim.step().unwrap();
    let b = *seen
        .lock()
        .unwrap()
        .iter()
        .find(|b| b.facility as usize == bakery)
        .expect("bankrupt");
    assert!(b.was_player_owned);
    assert_eq!(b.warehouse_claim_until, b.turn + lost_weeks);
    let facilities = sim.world().get::<FacilityTable>();
    assert_eq!(facilities.owner[bakery], OWNER_NPC);
    assert_eq!(facilities.group[bakery], replacement);
    assert_eq!(facilities.repurposable[bakery], 1);
    assert_eq!(sim.world().get::<CargoTable>().quantity_of(holder, 0), 3);
    while sim.turn() <= b.warehouse_claim_until {
        sim.step().unwrap();
    }
    assert_eq!(sim.world().get::<CargoTable>().quantity_of(holder, 0), 0);
    assert_eq!(
        sim.world().get::<FacilityTable>().warehouse_claim_until[bakery],
        -1
    );
    use fes_sim::stats::losses::{CarryingLossCause, CarryingLossKey};
    let node = sim.world().get::<FacilityTable>().node[bakery];
    let currency = sim.context().services.get::<NodeTable>().continent[node as usize];
    let key = CarryingLossKey {
        node,
        good: 0,
        owner: Account::Player(currency),
        group: None,
        currency,
        cause: CarryingLossCause::WarehouseClaimExpiry,
    };
    let evidence = sim.world().inventory_write_offs();
    let loss = evidence
        .current
        .get(&key)
        .or_else(|| evidence.quarters.values().find_map(|q| q.losses.get(&key)))
        .unwrap();
    assert_eq!(
        (loss.known_units, loss.unknown_units, loss.legal_cost),
        (2, 1, 12)
    );
}

/// A primary facility with a single output (C# `FarmForSale`), handed to the player.
fn players_farm(sim: &mut Simulation) -> usize {
    let db = Arc::clone(&sim.context().services.database);
    let farm = facilities_of(sim, IndustryTier::Primary)
        .into_iter()
        .find(|&f| {
            let def = &db.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize];
            !def.state_owned && db.recipes[def.recipe].outputs.len() == 1
        })
        .expect("a farm");
    sim.context_mut().world.get_mut::<FacilityTable>().owner[farm] = OWNER_PLAYER;
    farm
}

#[test]
fn player_output_goes_to_the_warehouse() {
    let mut sim = sim_with(&[("facility.output_wage_permille", "0")]);
    let farm = players_farm(&mut sim);
    let cash = sim.world().get::<FacilityTable>().cash[farm];
    sim.step().unwrap();
    let db = &sim.context().services.database;
    let cargo = sim.world().get::<CargoTable>();
    let rows: Vec<usize> = (0..cargo.count())
        .filter(|&r| cargo.holders()[r] == warehouse_holder(farm as i32))
        .collect();
    let facilities = sim.world().get::<FacilityTable>();
    let def = &db.facilities[facilities.def_index[farm] as usize];
    let output = db.recipes[def.recipe].outputs[0].good;
    assert_eq!(rows.len(), 1);
    // A specialty may come out a grade higher.
    assert_eq!(
        GoodId(cargo.goods()[rows[0]]).base_index(),
        output.base_index()
    );
    assert!(cargo.quantities()[rows[0]] > 0);
    // Nothing handed to a market: the warehouse had room, so fixed wages are zero (spec 13.4).
    assert_eq!(facilities.cash[farm], cash);
}

#[test]
fn player_output_overflow_is_consigned() {
    let mut sim = sim_with(&[
        ("cargo.warehouse.max_weight", "20"),
        ("cargo.warehouse.max_size", "20"),
    ]);
    let farm = players_farm(&mut sim);
    ProductionSystem.execute(sim.context_mut()).unwrap();
    let markets = sim.world().get::<MarketStore>();
    let (weight, size) = sim.world().get::<CargoTable>().load_of(
        warehouse_holder(farm as i32),
        &markets.good_weight,
        &markets.good_size,
    );
    assert!(weight <= 20 && size <= 20 && weight > 0);
    assert!((0..markets.cell_count())
        .any(|c| { markets.owned_by(c, Account::Facility(farm as i32)) > 0 }));
}

/// A world running only lod, world events, the fold and production (plus pricing when asked),
/// with every facility but `keep` idled at level 0 so the produced column is `keep`'s alone.
fn lod_world(mode: &str, with_pricing: bool) -> Simulation {
    let source = With {
        inner: FileDataSource::new(data_dir()),
        config: vec![("lod.mode".to_string(), mode.to_string())],
        no_aids: true,
    };
    let mut b = SimulationBuilder::from_data(&source, 42)
        .expect("builder")
        .remove_system("agents.household_spending")
        .remove_system("agents.home_surplus")
        .remove_system("agents.households")
        .remove_system("economy.currency");
    if !with_pricing {
        b = b.remove_system("economy.pricing");
    }
    b.build().expect("build")
}

fn lines_now(sim: &Simulation) -> Lines {
    let ctx = sim.context();
    let w = sim.world();
    build_lines(
        &ctx.services.database,
        ctx.services.get::<NodeTable>(),
        w.get::<MarketStore>(),
        ctx.services.get::<MarketFlows>(),
        ctx.services.get::<NodeSpecialties>(),
        ctx.services.get::<RoadDistances>(),
        w.get::<FacilityTable>(),
        w.get::<DevelopmentState>(),
    )
}

/// The first output line of `f`.
fn first_output(lines: &Lines, f: usize) -> usize {
    (lines.start[f]..lines.start[f + 1])
        .find(|&k| lines.is_input[k] == 0)
        .expect("an output line")
}

/// An NPC facility without aid lines, whose lines all have a market, on a node `lod` leaves
/// aggregate.
fn plain_aggregate_facility(sim: &Simulation, lines: &Lines) -> Option<usize> {
    let facilities = sim.world().get::<FacilityTable>();
    let detail = &sim.context().services.get::<LodState>().detail;
    (0..facilities.count()).find(|&f| {
        let mut r = lines.start[f]..lines.start[f + 1];
        facilities.owner[f] == OWNER_NPC
            && detail[facilities.node[f] as usize] == SimDetail::Aggregate as u8
            && r.clone().any(|k| lines.is_input[k] == 0)
            && r.all(|k| lines.is_input[k] <= 1 && lines.cell[k] >= 0)
    })
}

/// C# `ProductionJob.PlannedOutput` (ProductionJobs.cs:125-135, aggregate branch: no `NextSpread`)
/// and `MakeOutput`/`Emit` (ProductionJobs.cs:236-258, `upgraded = MulIntRaw(quantity,
/// GradeUpChanceRaw)` when not detailed): what `f` adds to each cell this week.
fn expected_aggregate_output(sim: &Simulation, lines: &Lines, f: usize) -> Vec<(usize, i64)> {
    let ctx = sim.context();
    let c = &ctx.services.database.config;
    let facilities = sim.world().get::<FacilityTable>();
    let plan = &sim.world().get::<DemandForecast>().plan;
    let mul = &ctx.services.get::<MarketFlows>().multipliers;
    let level = i64::from(facilities.level[f]);
    let r = lines.start[f]..lines.start[f + 1];
    let mut output = Fx::from_raw(facilities.efficiency[f])
        * Fx::from_int(level)
        * (Fx::ONE + c.facility_expansion_bonus * Fx::from_int(level - 1));
    output = output * Fx::from_raw(plan[lines.cell[first_output(lines, f)] as usize]);
    let mut out = Vec::new();
    for k in r.filter(|&k| lines.is_input[k] == 0) {
        let quantity = Fx::mul_int_raw(i64::from(lines.quantity[k]), output.raw());
        let quantity = Fx::mul_int_raw(quantity, lines.output_mul[k]);
        let mut upgraded = 0;
        if lines.up_good[k] >= 0 {
            upgraded = Fx::mul_int_raw(quantity, c.specialty_grade_up_chance.raw());
            if lines.up_cell[k] >= 0 {
                let q = Fx::mul_int_raw(upgraded, mul[lines.up_modifier[k] as usize]);
                out.push((
                    lines.up_cell[k] as usize,
                    i64::from(MarketStore::clamp_to_non_negative_int(q)),
                ));
            }
        }
        if lines.cell[k] >= 0 {
            let q = Fx::mul_int_raw(quantity - upgraded, mul[lines.modifier[k] as usize]);
            out.push((
                lines.cell[k] as usize,
                i64::from(MarketStore::clamp_to_non_negative_int(q)),
            ));
        }
    }
    out
}

/// Gives `keep` level 2 (so the expansion bonus counts), ample cash and every input in stock, idles
/// every other facility (level 0 makes the planned output zero), runs one turn and returns what the
/// turn added to each cell's produced count.
fn produce_alone(sim: &mut Simulation, lines: &Lines, keep: usize) -> Vec<i64> {
    let world = &mut sim.context_mut().world;
    let facilities = world.get_mut::<FacilityTable>();
    for f in 0..facilities.count() {
        facilities.level[f] = if f == keep { 2 } else { 0 };
    }
    if keep < facilities.count() {
        facilities.cash[keep] = 1 << 40;
        for k in lines.start[keep]..lines.start[keep + 1] {
            if lines.is_input[k] != 0 {
                common::set_market_offer(sim, lines.cell[k] as usize, 1 << 30);
            }
        }
    }
    let before = sim.world().get::<DemandForecast>().produced.clone();
    sim.step().unwrap();
    let after = &sim.world().get::<DemandForecast>().produced;
    after.iter().zip(&before).map(|(a, b)| a - b).collect()
}

fn check_aggregate_output(mode: &str) {
    let mut sim = lod_world(mode, false);
    // The first step evaluates lod and folds; the facility and lines are chosen from its result.
    sim.step().unwrap();
    let lines = lines_now(&sim);
    let f = plain_aggregate_facility(&sim, &lines).expect("a plain aggregate facility");
    sim.context_mut().world.get_mut::<FacilityTable>().level[f] = 2;
    let mut want = vec![0i64; sim.world().get::<DemandForecast>().produced.len()];
    for (cell, q) in expected_aggregate_output(&sim, &lines, f) {
        want[cell] += q;
    }
    assert!(want.iter().any(|&q| q > 0), "facility {f} makes nothing");
    let got = produce_alone(&mut sim, &lines, f);
    assert_eq!(got, want, "lod.mode {mode}, facility {f}");
}

#[test]
fn aggregate_output_matches_the_csharp_expected_value_in_lod_mode_2() {
    check_aggregate_output("2");
}

#[test]
fn aggregate_output_matches_the_csharp_expected_value_in_lod_mode_0() {
    check_aggregate_output("0");
}

#[test]
fn pricing_consumes_the_aggregate_output() {
    let run = |idle_all: bool| {
        let mut sim = lod_world("2", true);
        sim.step().unwrap();
        let lines = lines_now(&sim);
        let f = plain_aggregate_facility(&sim, &lines).expect("a plain aggregate facility");
        let cell = lines.cell[first_output(&lines, f)] as usize;
        let keep = if idle_all { usize::MAX } else { f };
        let produced = produce_alone(&mut sim, &lines, keep);
        let m = sim.world().get::<MarketStore>();
        (
            cell,
            produced[cell],
            i64::from(m.stock[cell]) + i64::from(m.owned_units(cell)),
            m.price[cell],
            (m.supply[cell], m.deposited_owned[cell]),
        )
    };
    let (cell, made, stock, price, supply) = run(false);
    let (idle_cell, idle_made, idle_stock, idle_price, _) = run(true);
    assert_eq!(cell, idle_cell);
    assert!(made > 0 && idle_made == 0);
    // Pricing settles the week's supply into stock and price; the aggregate output reached it.
    assert_eq!(supply, (0, 0), "pricing left the supply signal uncleared");
    assert!(
        (stock, price) != (idle_stock, idle_price),
        "pricing ignored {made} units of aggregate output"
    );
}

//! Agents trade, society and policy registration over all 4 runs; whole-save byte checks live in
//! `build.rs`.
use fes_core::testing::fixtures_dir;
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_data::database::{GameDatabase, CONFIG_FILE};
use fes_data::{DataError, DataSource, FileDataSource, MapDef};
use fes_save::{read_save, RawSection};
use fes_sim::agents::{AgentsModule, LodState, MerchantTripStats};
use fes_sim::economy::EconomyModule;
use fes_sim::world::WorldModule;
use fes_sim::{Module, Services, SimBuilder, SimClock, WorldState};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn data_dir() -> PathBuf {
    free_data_dir()
}

/// The shipped data with `config.csv` rows replaced the way C# `TestWorlds.SampleConfig` does.
struct Overridden {
    inner: FileDataSource,
    config: String,
}

impl DataSource for Overridden {
    fn exists(&self, name: &str) -> bool {
        self.inner.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        if name == CONFIG_FILE {
            Ok(self.config.clone())
        } else {
            self.inner.read_text(name)
        }
    }
}

fn overridden_source(run: &Path) -> Overridden {
    let text = std::fs::read_to_string(run.join("turns.json")).expect("turns.json");
    let json: serde_json::Value = serde_json::from_str(&text).expect("json");
    let lines: Vec<String> = json["config"]
        .as_array()
        .expect("config")
        .iter()
        .map(|v| v.as_str().expect("line").to_string())
        .collect();
    let inner = FileDataSource::new(data_dir());
    let base = inner.read_text(CONFIG_FILE).expect("config.csv");
    let mut kept: Vec<&str> = base.lines().collect();
    for line in &lines {
        let prefix = format!("{},", line.split(',').next().unwrap_or(""));
        kept.retain(|l| !l.starts_with(&prefix));
    }
    let mut config = kept.join("\n").trim_end().to_string();
    for line in &lines {
        config.push('\n');
        config.push_str(line);
    }
    config.push('\n');
    Overridden { inner, config }
}

/// A builder holding the world, economy and agents modules' registrations for `seed`.
fn registered(source: &dyn DataSource, seed: u64) -> SimBuilder {
    let db = GameDatabase::load(source).expect("database");
    let map = MapDef::load(source).expect("map");
    let mut world = WorldState::new();
    world.add(SimClock::new(seed)).expect("clock");
    let mut builder = SimBuilder::new(world, Services::new(Arc::new(db), Arc::new(map)));
    WorldModule.register(&mut builder).expect("world");
    EconomyModule.register(&mut builder).expect("economy");
    AgentsModule.register(&mut builder).expect("agents");
    builder
}

/// Supplies each recorded run's overrides, seed and `start.save` sections.
fn for_each_run(mut check: impl FnMut(&Path, &dyn DataSource, u64, &[RawSection])) {
    let runs = fixtures_dir().join("runs");
    let mut checked = 0;
    for entry in std::fs::read_dir(&runs).expect("runs dir") {
        let dir = entry.expect("entry").path();
        let Ok(data) = std::fs::read(dir.join("start.save")) else {
            continue;
        };
        let (header, saved) = read_save(&data).expect("save");
        check(&dir, &overridden_source(&dir), header.seed, &saved);
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn unsaved_state_is_allocated_and_not_a_section() {
    for_each_run(|_, source, seed, saved| {
        let builder = registered(source, seed);
        assert!(builder.services.try_get::<LodState>().is_some());
        assert!(builder.services.try_get::<MerchantTripStats>().is_some());
        assert!(saved
            .iter()
            .all(|s| !s.key.contains("lod") && !s.key.contains("trip")));
        let nodes = builder.services.get::<fes_sim::world::NodeTable>().count();
        assert_eq!(builder.services.get::<LodState>().detail.len(), nodes);
    });
}

#[test]
fn unknown_start_node_is_rejected_with_the_c_message() {
    use fes_data::{DataSource, FileDataSource};
    struct Named(FileDataSource);
    impl DataSource for Named {
        fn exists(&self, n: &str) -> bool {
            self.0.exists(n)
        }
        fn read_text(&self, n: &str) -> Result<String, fes_data::DataError> {
            let t = self.0.read_text(n)?;
            Ok(if n == fes_data::database::CONFIG_FILE {
                format!("{}\nplayer.start_node,nowhere\n", t.trim_end())
            } else {
                t
            })
        }
    }
    let db = fes_data::database::GameDatabase::load(&Named(FileDataSource::new(data_dir())))
        .expect("database");
    let map = fes_data::MapDef::load(&FileDataSource::new(data_dir())).expect("map");
    let mut world = fes_sim::WorldState::new();
    world.add(fes_sim::SimClock::new(1)).expect("clock");
    let mut b = SimBuilder::new(world, Services::new(Arc::new(db), Arc::new(map)));
    WorldModule.register(&mut b).expect("world");
    EconomyModule.register(&mut b).expect("economy");
    let err = AgentsModule.register(&mut b).expect_err("must fail");
    assert_eq!(
        err.to_string(),
        "player.start_node 'nowhere' is not on the map."
    );
}

/// 1,000 private enterprises with their habits drawn from `seed`.
fn drawn_habits(seed: u64) -> Vec<u8> {
    use fes_sim::agents::groups::KIND_PRIVATE_ENTERPRISE;
    let config = fes_data::SimulationConfig::defaults();
    let mut groups = fes_sim::agents::GroupTable::default();
    for node in 0..1_000 {
        groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 0, false);
    }
    groups.draw_habits(seed, &config);
    groups.aid_habit
}

#[test]
fn habits_follow_the_configured_shares() {
    use fes_sim::agents::groups::{HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL};
    // The default world's seed. The draw is unbiased (502, 298 and 200 permille over 100,000
    // groups), but one seed's 1,000 may stray past 30 permille by chance.
    let habits = drawn_habits(1);
    for (habit, permille) in [
        (HABIT_CALCULATING, 500),
        (HABIT_CUSTOMARY, 300),
        (HABIT_FRUGAL, 200),
    ] {
        let share = habits.iter().filter(|&&h| h == habit).count() as i64;
        assert!((share - permille).abs() <= 30, "habit {habit}: {share}‰");
    }
}

#[test]
fn the_same_seed_gives_the_same_habits() {
    assert_eq!(drawn_habits(11), drawn_habits(11));
    assert_ne!(drawn_habits(11), drawn_habits(12));
}

#[test]
fn state_groups_and_the_player_are_customary() {
    use fes_sim::agents::groups::{
        HABIT_CUSTOMARY, KIND_COMPANY, KIND_GUILD, KIND_STATE_ENTERPRISE,
    };
    let source = FileDataSource::new(data_dir());
    let builder = registered(&source, 1);
    let groups = builder.world.get::<fes_sim::agents::GroupTable>();
    let mut player = groups.clone();
    let row = player.add(KIND_COMPANY, 0, -1, 0, true) as usize;
    assert_eq!(player.aid_habit[row], HABIT_CUSTOMARY);
    let customary = (0..groups.count())
        .filter(|&g| matches!(groups.kind[g], KIND_STATE_ENTERPRISE | KIND_GUILD))
        .inspect(|&g| assert_eq!(groups.aid_habit[g], HABIT_CUSTOMARY, "group {g}"))
        .count();
    assert!(customary > 0);
    assert!(
        groups.aid_habit.iter().all(|&h| h <= 2),
        "every habit drawn"
    );
}

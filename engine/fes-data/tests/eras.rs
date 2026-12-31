use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
use fes_data::{
    CsvTable, DataError, EraSpan, FileDataSource, InMemoryDataSource, OverlaySource,
    SimulationConfig,
};

fn load(dir: std::path::PathBuf) -> GameDatabase {
    GameDatabase::load(&FileDataSource::new(dir)).expect("shipped data loads")
}

#[test]
fn era_one_row_reproduces_today() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = load(dir);
        let era = db.era_scale(1);
        assert_eq!(era.era, 1);
        assert_eq!(era.population_permille, 1000);
        assert_eq!(era.income_permille, 1000);
        assert_eq!(era.facility_level_cap, db.config.facility_max_level);
        assert_eq!(era.facility_level_cap, 5);
        assert_eq!(era.merchants_per_level, [2, 2, 8, 6, 2]);
        assert_eq!(era.merchants_per_level, db.config.merchants_per_node);
    }
}

#[test]
fn all_four_rows_load() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let db = load(dir);
        for era in 1..=4u8 {
            assert_eq!(db.era_scale(era).era, era);
        }
        assert_eq!(db.era_scale(4).merchants_per_level, [2, 2, 8, 6, 2]);
    }
}

const SCALES: &str = "era,population_permille,income_permille,facility_level_cap,merchants_continent,merchants_nation,merchants_region,merchants_city,merchants_village";

/// The free data with these machines (`good,units`) of eras 1 to 4.
fn with_machines(machines: [&str; 4], last: u8) -> Result<GameDatabase, DataError> {
    let mut eras = format!("{SCALES},machine_good,machine_units\n");
    for (era, machine) in (1..).zip(machines) {
        eras += &format!("{era},1000,1000,5,2,2,8,6,2,{machine}\n");
    }
    let mut top = InMemoryDataSource::new();
    top.add("eras.csv", &eras);
    let source = OverlaySource::new(top, FileDataSource::new(free_data_dir()));
    GameDatabase::load_eras(&source, EraSpan { start: 1, last })
}

#[test]
fn each_later_era_names_its_machines() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let source = FileDataSource::new(dir);
        let db = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 4 }).unwrap();
        let need = |era: u8| {
            let (good, units) = db.machine_need(era)?;
            assert_eq!(good.grade(), QualityGrade::Mid);
            Some((db.good(good).base_key.as_str(), units))
        };
        assert_eq!(need(1), None);
        assert_eq!(need(2), Some(("mill_gear", 26)));
        assert_eq!(need(3), Some(("rune_gears", 26)));
        assert_eq!(need(4), Some(("precision_runetools", 13)));
        let two = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 2 }).unwrap();
        assert!(two.machine_need(2).is_some());
        assert_eq!(two.machine_need(3), None);
    }
}

#[test]
fn no_recipe_of_era_one_makes_a_machine() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let source = FileDataSource::new(dir);
        let makers = |last| {
            let db = GameDatabase::load_eras(&source, EraSpan { start: 1, last }).unwrap();
            let machine = |def: &FacilityDef, era| {
                let method = def.method(era);
                Some((
                    db.machine_output(method.recipe)?,
                    def.key.clone(),
                    method.era,
                ))
            };
            let each = |era| {
                db.facilities
                    .iter()
                    .filter_map(move |def| machine(def, era))
            };
            each(last).collect::<Vec<_>>()
        };
        let named = |key: &str, era, output| (output, key.to_string(), era);
        assert_eq!(makers(1), []);
        assert_eq!(makers(2), [named("toolsmith", 2, 1)]);
        let of_three = [named("gear_foundry", 3, 0), named("toolsmith", 3, 1)];
        assert_eq!(makers(3), of_three);
    }
}

#[test]
fn an_unknown_machine_good_names_its_row() {
    let cases = [
        ([",0", "mill_gaer,26", ",0", ",0"], 2, "row 2", "mill_gaer"),
        // A good of a later era than its row, whether it is held or not.
        (
            [",0", "rune_gears,26", ",0", ",0"],
            2,
            "row 2",
            "rune_gears",
        ),
        (
            [",0", "rune_gears,26", ",0", ",0"],
            4,
            "row 2",
            "rune_gears",
        ),
        (
            [",0", "mill_gear,0", ",0", ",0"],
            2,
            "row 2",
            "machine_units",
        ),
        ([",0", ",26", ",0", ",0"], 2, "row 2", "machine_units"),
        (["cart,1", ",0", ",0", ",0"], 1, "row 1", "machine_good"),
    ];
    for (machines, last, row, key) in cases {
        let text = with_machines(machines, last).unwrap_err().to_string();
        assert!(
            text.contains("eras.csv") && text.contains(row) && text.contains(key),
            "{text}"
        );
    }
    // A row after the last era is not resolved.
    assert!(with_machines([",0", "mill_gear,26", "mill_gaer,26", ",0"], 2).is_ok());
}

/// What a maker of machines makes beside them is read from its first output.
#[test]
fn a_machine_before_what_else_a_recipe_makes_is_refused() {
    let machines = [",0", "hand_tools,26", ",0", ",0"];
    let text = with_machines(machines, 2).unwrap_err().to_string();
    assert!(
        text.contains("recipes.csv") && text.contains("toolsmith_e2"),
        "{text}"
    );
}

#[test]
fn shipped_data_loads_in_every_span() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let source = FileDataSource::new(dir);
        for start in 1..=4u8 {
            for last in start..=4 {
                let db = GameDatabase::load_eras(&source, EraSpan { start, last }).unwrap();
                assert_eq!((db.era(), db.last_era()), (start, last));
            }
        }
    }
}

#[test]
fn era_and_research_keys_have_defaults_and_validate() {
    let c = SimulationConfig::defaults();
    assert_eq!((c.eras.changes_per_place, c.eras.change_rest_years), (2, 3));
    assert_eq!(c.eras.figure_floor_permille, 100);
    assert_eq!(
        (c.research.extra_1y_permille, c.research.extra_8y_permille),
        (0, 300)
    );
    assert_eq!(
        (c.research.right_years, c.research.royalty_permille),
        (5, 50)
    );
    assert_eq!(
        (c.research.quality_points, c.research.state_houses),
        (25_000, 3)
    );
    let load = |rows: &str| {
        let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
        SimulationConfig::load(Some(&table))
    };
    let changed = load("research.right_years,7\n").unwrap();
    assert_eq!(changed.research.right_years, 7);
    assert_ne!(changed.compute_hash(), c.compute_hash());
    for rows in [
        "era.row_rest_years,1\n",
        "era.changes_per_place,-1\n",
        "era.customary_share_permille,1001\n",
        "era.figure_floor_permille,0\n",
        "era.left_loss_years,0\n",
        "research.pay_a_week,0\n",
        "research.adoption_years,0\n",
        "research.quality_points,0\n",
        "research.royalty_permille,1001\n",
        "research.extra_8y_permille,-1\n",
    ] {
        assert!(load(rows).is_err(), "{rows}");
    }
}

#[test]
fn new_config_keys_have_defaults_and_validate() {
    let c = SimulationConfig::defaults();
    assert!(!c.world_sized_start);
    assert_eq!(c.world_prehistory_weeks, 0);
    assert_eq!(c.start_facility_cash_weeks, 8);
    assert_eq!(c.start_stock_weeks, 2);
    assert_eq!(c.start_noble_purse_weeks, 52);
    assert_eq!(c.start_balance_spread_permille, 250);
    assert_eq!(c.start_history_events_min, 2);
    assert_eq!(c.start_history_events_max, 4);
    for rows in [
        "world.prehistory_weeks,-1\n",
        "world.prehistory_weeks,105\n",
        "start.facility_cash_weeks,-1\n",
        "start.stock_weeks,-1\n",
        "start.noble_purse_weeks,-1\n",
        "start.balance_spread_permille,-1\n",
        "start.balance_spread_permille,1001\n",
        "start.history_events_min,-1\n",
        "start.history_events_min,5\n",
        "start.history_events_max,17\n",
    ] {
        let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
        assert!(SimulationConfig::load(Some(&table)).is_err(), "{rows}");
    }
}

#[test]
fn prehistory_accepts_both_bounds() {
    for weeks in [0, 104] {
        let table = CsvTable::parse(
            "config.csv",
            &format!("key,value\nworld.prehistory_weeks,{weeks}\n"),
        )
        .unwrap();
        assert_eq!(
            SimulationConfig::load(Some(&table))
                .unwrap()
                .world_prehistory_weeks,
            weeks
        );
    }
}

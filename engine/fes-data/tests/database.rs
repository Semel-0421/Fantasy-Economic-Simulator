use fes_core::det::det_hash;
use fes_core::testing::free_data_dir;
use fes_core::QualityGrade;
use fes_data::database::{data_hash, hash_text, GameDatabase};
use fes_data::{DataError, DataSource, FileDataSource, InMemoryDataSource, MapDef};
use std::cell::RefCell;
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    free_data_dir()
}

fn shipped() -> FileDataSource {
    FileDataSource::new(data_dir())
}

#[test]
fn crlf_and_bom_do_not_change_hash() {
    assert_eq!(
        hash_text("goods.csv", "\u{FEFF}a\r\nb\r"),
        hash_text("goods.csv", "a\nb\n")
    );
    assert_ne!(hash_text("goods.csv", "a"), hash_text("recipes.csv", "a"));
}

struct Recording {
    inner: InMemoryDataSource,
    reads: RefCell<Vec<String>>,
}

impl DataSource for Recording {
    fn exists(&self, name: &str) -> bool {
        self.inner.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        self.reads.borrow_mut().push(name.to_string());
        self.inner.read_text(name)
    }
}

const DEFINITION_FILES: [&str; 9] = [
    "goods.csv",
    "recipes.csv",
    "facilities.csv",
    "events.csv",
    "market_profiles.csv",
    "specialties.csv",
    "eras.csv",
    "buildings.csv",
    "research.csv",
];

fn recording_with(config_text: Option<&str>) -> Recording {
    let mut inner = InMemoryDataSource::new();
    for file in DEFINITION_FILES {
        let text = std::fs::read_to_string(data_dir().join(file)).unwrap();
        inner.add(file, &text);
    }
    let config = std::fs::read_to_string(data_dir().join("config.csv")).unwrap();
    match config_text {
        Some(prefix) => inner.add("config.csv", &format!("{prefix}{config}")),
        None => inner.add("config.csv", &config),
    }
    Recording {
        inner,
        reads: RefCell::new(Vec::new()),
    }
}

#[test]
fn file_order_is_csharp_order() {
    let source = recording_with(None);
    GameDatabase::load(&source).unwrap();
    let mut expected = vec!["config.csv"];
    expected.extend(DEFINITION_FILES);
    assert_eq!(*source.reads.borrow(), expected);
}

#[test]
fn config_text_is_not_hashed_but_its_effective_values_are() {
    let source = recording_with(None);
    let db = GameDatabase::load(&source).unwrap();
    // A comment line changes the config text but not its effective values.
    let commented = recording_with(Some("# note\r\n"));
    let other = GameDatabase::load(&commented).unwrap();
    assert_eq!(db.content_hash(), other.content_hash());
    // Built by hand: the config's effective hash first, then each file in order.
    let mut hash = det_hash::combine(0, db.config.compute_hash());
    for file in DEFINITION_FILES {
        let text = source.inner.read_text(file).unwrap();
        hash = det_hash::combine(hash, hash_text(file, &text));
    }
    assert_eq!(db.content_hash(), hash);
}

#[test]
fn missing_required_file_is_not_found() {
    let source = InMemoryDataSource::new();
    let err = GameDatabase::load(&source).err().unwrap();
    assert_eq!(
        err,
        DataError::NotFound("Required data file 'goods.csv' is missing.".to_string())
    );
}

fn load_with(goods: &str, extra: &[(&str, &str)]) -> Result<GameDatabase, DataError> {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", goods);
    source.add("market_profiles.csv", "level,category,grades,tag\n");
    for (name, text) in extra {
        source.add(name, text);
    }
    GameDatabase::load(&source)
}

fn format_error(result: Result<GameDatabase, DataError>) -> String {
    match result.expect_err("load fails") {
        DataError::Format(m) => m,
        other => panic!("not a format error: {other:?}"),
    }
}

const GOODS: &str =
    "key,category,base_price,base_demand,stage,era,tags\nwheat,grain,10,4,raw,1,consumer\n";
const EVENT_HEADER: &str = "key,level,category,target,mul_permille,duration,chance_permille\n";

/// Goods text, extra files and the expected message.
type Case<'a> = (String, Vec<(&'a str, String)>, &'a str);

#[test]
fn validation_messages_match_csharp() {
    let cases: Vec<Case> = vec![
        (
            "key,category,base_price,base_demand,stage,era,tags\nwheat,grain,1,0,raw,1,\nwheat,grain,1,0,raw,1,\n".to_string(),
            vec![],
            "goods.csv: duplicate key 'wheat'.",
        ),
        (
            "key,category,base_price,class,stage,era,tags\nwheat,grain,1,royal,raw,1,\n".to_string(),
            vec![],
            "goods.csv row 1: class must be necessity, semi or luxury, not 'royal'.",
        ),
        (
            GOODS.to_string(),
            vec![(
                "recipes.csv",
                "recipe,role,good,grade,qty\nr,in,oats,Mid,1\n".to_string(),
            )],
            "recipes.csv row 1: unknown good 'oats'.",
        ),
        (
            GOODS.to_string(),
            vec![(
                "recipes.csv",
                "recipe,role,good,grade,qty\nr,in,wheat,Mid,1\nr,in,wheat,Mid,2\n".to_string(),
            )],
            "recipes.csv row 2: 'wheat' is listed twice as 'in' in recipe 'r'.",
        ),
        (
            GOODS.to_string(),
            vec![(
                "events.csv",
                format!("{EVENT_HEADER}e,Region,nope,Supply,500,3,1\n"),
            )],
            "events.csv row 1: unknown category 'nope'.",
        ),
        (
            GOODS.to_string(),
            vec![(
                "specialties.csv",
                "tag,good,kind\nt,rye,affinity\n".to_string(),
            )],
            "specialties.csv row 1: unknown good 'rye'.",
        ),
    ];
    for (goods, extra, message) in cases {
        let extra: Vec<(&str, &str)> = extra.iter().map(|(n, t)| (*n, t.as_str())).collect();
        assert_eq!(format_error(load_with(&goods, &extra)), message);
    }
}

#[test]
fn lookups_work() {
    let db = GameDatabase::load(&shipped()).unwrap();
    let id = db
        .try_get_good("grain", fes_core::QualityGrade::Mid)
        .unwrap();
    assert_eq!(id.0, 1);
    assert!(db
        .try_get_good("no_such", fes_core::QualityGrade::Mid)
        .is_none());
    assert!(db.specialty("plains").is_some());
    assert!(db.specialty("no_such_tag").is_none());
}

#[test]
fn map_without_routes_file_loads() {
    let mut source = InMemoryDataSource::new();
    source.add(
        "map_nodes.csv",
        "key,level,parent,climate,hemisphere\na,Continent,,temperate,north\n",
    );
    let map = MapDef::load(&source).unwrap();
    assert_eq!(map.nodes.len(), 1);
    assert!(map.routes.is_empty());
}

#[test]
fn crlf_bom_data_directory_hashes_like_lf() {
    let out = std::env::temp_dir().join(format!("fes-crlf-bom-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    for entry in std::fs::read_dir(data_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "csv") {
            let text = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            let converted = format!("\u{FEFF}{}", text.replace('\n', "\r\n"));
            std::fs::write(out.join(path.file_name().unwrap()), converted).unwrap();
        }
    }
    let source = FileDataSource::new(out.clone());
    let db = GameDatabase::load(&source).unwrap();
    let map = MapDef::load(&source).unwrap();
    let lf = GameDatabase::load(&shipped()).unwrap();
    let lf_map = MapDef::load(&shipped()).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
    assert_eq!(db.content_hash(), lf.content_hash());
    assert_eq!(data_hash(&db, &map), data_hash(&lf, &lf_map));
}

#[test]
fn invalid_utf8_reads_lossily() {
    let dir = std::env::temp_dir().join(format!("fes-bad-utf8-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("x.csv"), [b'a', 0xFF, b'b']).unwrap();
    let text = FileDataSource::new(dir.clone()).read_text("x.csv").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(text, "a\u{FFFD}b");
}

#[test]
fn unknown_market_profile_tag_is_an_error() {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GOODS);
    source.add(
        "market_profiles.csv",
        "level,category,grades,tag\nVillage,*,*,bogus\n",
    );
    let message = format_error(GameDatabase::load(&source));
    assert!(message.contains("unknown tag 'bogus'"), "{message}");
}

#[test]
fn market_profile_without_a_tag_column_matches_any_good() {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GOODS);
    source.add(
        "market_profiles.csv",
        "level,category,grades
Village,*,*
",
    );
    let db = GameDatabase::load(&source).expect("loads without a tag column");
    let id = db
        .try_get_good("wheat", fes_core::QualityGrade::Mid)
        .expect("good");
    assert_eq!(db.market_profiles.len(), 1);
    assert!(db.market_profiles[0].tag.is_none());
    assert!(db.market_profiles[0].matches(db.good(id)));
}

#[test]
fn a_recipe_with_two_aids_is_rejected() {
    let goods = "key,category,base_price,base_demand,stage,era,tags\nwheat,grain,10,4,raw,1,consumer\nhoe,tools,5,0,product,1,\nsaw,tools,5,0,product,1,\n";
    let recipes = "recipe,role,good,grade,qty\nfarm,aid,hoe,Mid,1\nfarm,aid,saw,Mid,1\nfarm,out,wheat,Mid,5\n";
    let message = format_error(load_with(goods, &[("recipes.csv", recipes)]));
    assert!(message.contains("has more than one aid"), "{message}");
    assert!(message.contains("'farm'"), "{message}");
}

#[test]
fn shipped_recipes_have_one_aid_at_most() {
    for dir in [data_dir(), fes_core::testing::fullscale_data_dir()] {
        let db = GameDatabase::load_at_era(&FileDataSource::new(dir), 4).unwrap();
        let aid_of = |base: &str| {
            db.recipes
                .iter()
                .filter(|r| r.aids.iter().any(|a| db.good(a.good).base_key == base))
                .count()
        };
        assert!(db.recipes.iter().all(|r| r.aids.len() <= 1));
        assert_eq!(
            db.recipes.iter().filter(|r| !r.aids.is_empty()).count(),
            232
        );
        assert_eq!(aid_of("mill_gear"), 60);
        assert_eq!(aid_of("hand_tools"), 21);
        for base in ["grain", "produce", "barrels"] {
            assert_eq!(aid_of(base), 0, "{base}");
        }
        let recipe = |key: &str| db.recipes.iter().find(|r| r.key == key).unwrap();
        let input = |key: &str, base: &str| {
            recipe(key)
                .inputs
                .iter()
                .find(|l| db.good(l.good).base_key == base)
                .map(|l| l.quantity)
        };
        assert_eq!(input("grain_farm_e1", "grain"), Some(15));
        assert!(input("pickler_e2", "barrels").is_some());
    }
}

#[test]
fn aid_kind_follows_the_first_output() {
    use fes_data::defs::AidKind;
    let db = GameDatabase::load_at_era(&shipped(), 4).unwrap();
    let kind = |key: &str| db.recipes.iter().find(|r| r.key == key).unwrap().aid_kind;
    assert_eq!(kind("bakery_e2"), AidKind::Quality);
    assert_eq!(kind("goldsmith_e2"), AidKind::Quantity);
    assert_eq!(kind("grain_farm_e1"), AidKind::Quantity);
    assert_eq!(kind("bakery_e1"), AidKind::None);
}

#[test]
fn an_order_asks_for_the_lowest_grade_made() {
    use fes_core::QualityGrade::{Best, High, Low, Mid};
    let goods = "key,category,base_price,base_demand,stage,era,tags\n\
        ale,drink,10,4,product,1,consumer\nfish,food,10,4,product,1,consumer\n\
        rune,food,10,4,product,1,consumer\n";
    let recipes = "recipe,role,good,grade,qty\nbrew,out,ale,Mid,2\nbrew,out,ale,Low,1\n\
        catch,out,fish,High,1\ncatch,out,fish,Mid,3\n";
    let db = load_with(goods, &[("recipes.csv", recipes)]).unwrap();
    let ordered = |key: &str, carried: &[QualityGrade]| {
        let good = |&grade| db.try_get_good(key, grade).unwrap();
        db.grade_to_order(carried.iter().map(good))
            .map(|good| good.grade())
    };
    let all = [Low, Mid, High, Best];
    assert_eq!(ordered("ale", &all), Some(Low));
    assert_eq!(ordered("fish", &all), Some(Mid));
    assert_eq!(
        ordered("fish", &[Low, High]),
        Some(High),
        "carried and made"
    );
    assert_eq!(ordered("fish", &[Low, Best]), Some(Low), "none of the made");
    assert_eq!(ordered("rune", &all), Some(Low), "nobody makes it");
    assert_eq!(ordered("ale", &[]), None);
}

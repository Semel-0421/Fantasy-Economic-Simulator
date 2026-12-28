//! `research.csv`: the tree of what a nation can find out, one node a trade and era.
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::research::{Tech, TechId};
use fes_data::{DataError, DataSource, EraSpan, FileDataSource, InMemoryDataSource, OverlaySource};

const GOODS: &str = "key,category,base_price,base_demand,stage,era,tags\n\
wheat,grain,10,0,raw,1,crop\n\
flour,grain,15,0,material,1,\n\
steel,metal,40,0,material,2,\n\
machine,tools,90,0,product,3,capital\n";

const RECIPES: &str = "recipe,role,good,grade,qty\n\
mill1,in,wheat,Mid,10\n\
mill1,out,flour,Mid,8\n\
mill2,in,wheat,Mid,10\n\
mill2,out,flour,Mid,12\n\
forge2,in,flour,Mid,1\n\
forge2,out,steel,Mid,2\n\
forge3,in,flour,Mid,1\n\
forge3,out,steel,Mid,3\n\
mill4,in,steel,Mid,1\n\
mill4,out,flour,Mid,20\n\
forge4,in,flour,Mid,1\n\
forge4,out,steel,Mid,4\n";

const FACILITIES: &str = "key,tier,recipe_e1,recipe_e2,recipe_e3,recipe_e4\n\
mill,Secondary,mill1,mill2,,mill4\n\
smelter,Secondary,,forge2,forge3,forge4\n";

/// Era 4 asks every change for steel, which the smelter makes from era 2 on.
const ERAS: &str = "era,population_permille,income_permille,facility_level_cap,\
merchants_continent,merchants_nation,merchants_region,merchants_city,merchants_village,\
machine_good,machine_units\n\
1,1000,1000,5,2,2,8,6,2,,0\n\
2,1000,1000,5,2,2,8,6,2,,0\n\
3,1000,1000,5,2,2,8,6,2,,0\n\
4,1000,1000,5,2,2,8,6,2,steel,1\n";

const TREE: &str = "grain,2,100,\nmetal,2,200,grain:2\nmetal,3,300,metal:2|grain:2\n";

fn small(tree: Option<&str>) -> InMemoryDataSource {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GOODS);
    source.add("recipes.csv", RECIPES);
    source.add("facilities.csv", FACILITIES);
    source.add("eras.csv", ERAS);
    source.add("market_profiles.csv", "level,category,grades,tag\n");
    if let Some(rows) = tree {
        source.add("research.csv", &format!("trade,era,points,before\n{rows}"));
    }
    source
}

fn load(tree: Option<&str>, last: u8) -> Result<GameDatabase, DataError> {
    GameDatabase::load_eras(&small(tree), EraSpan { start: 1, last })
}

fn shipped(last: u8) -> Vec<GameDatabase> {
    let span = EraSpan { start: 1, last };
    [free_data_dir(), fullscale_data_dir()]
        .map(|dir| GameDatabase::load_eras(&FileDataSource::new(dir), span).expect("data loads"))
        .into()
}

fn name(db: &GameDatabase, tech: &Tech) -> String {
    format!("{}:{}", db.categories[tech.trade as usize].key, tech.era)
}

#[test]
fn a_tree_is_read_in_the_order_of_its_file() {
    let db = load(Some(TREE), 3).unwrap();
    let names: Vec<String> = db.techs().iter().map(|t| name(&db, t)).collect();
    assert_eq!(names, ["grain:2", "metal:2", "metal:3"]);
    assert_eq!(db.techs()[2].points, 300);
    assert_eq!(db.techs()[2].before, [1, 0]);
    let [mill, smelter] = db.facilities.as_slice() else {
        panic!("two types")
    };
    assert_eq!(
        [1, 2, 3].map(|era| db.tech(mill, era)),
        [None, Some(0), None]
    );
    assert_eq!(
        [1, 2, 3].map(|era| db.tech(smelter, era)),
        [None, Some(1), Some(2)]
    );
}

#[test]
fn a_tree_is_needed_only_beyond_the_first_era() {
    assert!(load(None, 1).unwrap().techs().is_empty());
    assert!(load(Some(TREE), 1).unwrap().techs().is_empty());
    assert!(matches!(load(None, 2), Err(DataError::NotFound(_))));
    // Its text joins the hash whenever it is there.
    assert_ne!(
        load(None, 1).unwrap().content_hash(),
        load(Some(TREE), 1).unwrap().content_hash()
    );
    // A row after the last era is read, not resolved.
    let unknown = format!("{TREE}glass,4,100,sand:4\n");
    assert_eq!(load(Some(&unknown), 3).unwrap().techs().len(), 3);
    assert!(load(Some(&unknown), 4).is_err());
}

#[test]
fn the_tree_has_41_nodes() {
    let by_era =
        |db: &GameDatabase| [2, 3, 4].map(|era| db.techs().iter().filter(|t| t.era == era).count());
    for db in shipped(4) {
        assert_eq!(by_era(&db), [13, 14, 14]);
        for tech in db.techs() {
            let earlier = |t: &Tech| t.trade == tech.trade && t.era + 1 == tech.era;
            let earlier = db.techs().iter().position(earlier);
            let waits = earlier.is_none_or(|t| tech.before.contains(&(t as TechId)));
            assert!(waits, "{} skips its own trade", name(&db, tech));
        }
    }
    for db in shipped(2) {
        assert_eq!(by_era(&db), [13, 0, 0]);
    }
}

#[test]
fn a_bad_tree_is_refused() {
    let cases = [
        ("grain,2,100,metal:2\nmetal,2,200,grain:2\n", 2, "circle"),
        ("grain,2,100,grain:2\nmetal,2,200,\n", 2, "circle"),
        ("grain,2,100,\nmetal,2,200,\nwheat,2,100,\n", 2, "'wheat'"),
        (
            "grain,2,100,\nmetal,2,200,\ngrain,3,100,\nmetal,3,300,\n",
            3,
            "grain:3",
        ),
        ("grain,2,100,\n", 2, "smelter"),
        (
            "grain,2,100,metal:3\nmetal,2,200,\nmetal,3,300,\n",
            2,
            "metal:3",
        ),
        (
            "grain,2,100,metal:3\nmetal,2,200,\nmetal,3,300,\n",
            3,
            "metal:3",
        ),
        ("grain,2,100,\nmetal,2,200,tools:2\n", 2, "tools:2"),
        ("grain,2,100,\nmetal,2,200,grain\n", 2, "'grain'"),
        ("grain,2,100,\nmetal,2,200,\ngrain,2,100,\n", 2, "grain:2"),
        ("grain,2,0,\nmetal,2,200,\n", 2, "points"),
        ("grain,1,100,\n", 1, "era"),
        ("grain,5,100,\n", 1, "era"),
    ];
    // An input that comes from a node beside this one, and a machine that does.
    let of_four = |grain: &str, metal: &str| {
        let later = "metal,3,300,metal:2\n";
        format!("grain,2,100,\nmetal,2,200,\n{later}grain,4,400,{grain}\nmetal,4,400,{metal}\n")
    };
    load(Some(&of_four("metal:3", "metal:2")), 4).expect("each has steel before it");
    let input = of_four("grain:2", "metal:2");
    let machine = of_four("metal:2", "grain:2");
    let needs = [
        (
            input.as_str(),
            4,
            "'grain:4' opens 'mill', which needs 'steel'",
        ),
        (
            machine.as_str(),
            4,
            "'metal:4' opens 'smelter', which needs 'steel'",
        ),
    ];
    for (tree, last, part) in cases.into_iter().chain(needs) {
        let text = load(Some(tree), last).unwrap_err().to_string();
        assert!(text.contains(part), "{tree}: {text}");
    }
}

#[test]
fn a_type_that_changes_its_method_waits_for_nobody_where_another_is_new() {
    // The mill of era 4 needs steel, but its node also brings a bakery that needs flour alone.
    let mut source = small(Some(
        "grain,2,100,\nmetal,2,200,\nmetal,3,300,\ngrain,4,400,\nmetal,4,400,metal:2\n",
    ));
    let recipes = format!("{RECIPES}bake4,in,flour,Mid,1\nbake4,out,flour,Mid,2\n");
    source.add("recipes.csv", &recipes);
    let facilities = format!("{FACILITIES}bakery,Secondary,,,,bake4\n");
    source.add("facilities.csv", &facilities);
    GameDatabase::load_eras(&source, EraSpan { start: 1, last: 4 }).expect("the bakery can run");
}

#[test]
fn a_later_good_that_nobody_makes_is_missing() {
    let mut source = small(Some(TREE));
    let recipes = RECIPES.replace("forge3,in,flour", "forge3,in,machine");
    source.add("recipes.csv", &recipes);
    let error = GameDatabase::load_eras(&source, EraSpan { start: 1, last: 3 }).unwrap_err();
    let part = "'metal:3' opens 'smelter', which needs 'machine'";
    assert!(error.to_string().contains(part), "{error}");
}

/// `research::check` holds the rule; without the order of the shipped tree it is broken.
#[test]
fn the_first_workshops_of_a_node_can_get_what_they_need() {
    assert_eq!(shipped(4).len(), 2, "both load");
    let span = EraSpan { start: 1, last: 4 };
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let shipped = FileDataSource::new(dir);
        let tree = shipped.read_text("research.csv").unwrap();
        let cut = |line: &str| match line.rsplit_once(',') {
            Some((row, before)) if before.contains(':') => format!("{row},\n"),
            _ => format!("{line}\n"),
        };
        let mut top = InMemoryDataSource::new();
        top.add("research.csv", &tree.lines().map(cut).collect::<String>());
        let error = GameDatabase::load_eras(&OverlaySource::new(top, shipped), span).unwrap_err();
        assert!(error.to_string().contains("which needs"), "{error}");
    }
}

#[test]
fn a_goods_node_is_that_of_its_first_maker() {
    for db in shipped(4) {
        let node = |key: &str| {
            let good = db.try_get_good(key, QualityGrade::Mid).unwrap();
            let tech = db.tech_of_good(good.base_index())?;
            Some(name(&db, &db.techs()[usize::from(tech)]))
        };
        assert_eq!(node("millstone").as_deref(), Some("mineral:2"));
        assert_eq!(node("gear_cycle").as_deref(), Some("household:4"));
        assert_eq!(node("mill_gear").as_deref(), Some("tools:2"));
        assert_eq!(node("bread"), None);
    }
}

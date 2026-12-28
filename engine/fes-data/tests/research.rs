//! `research.csv`: the tree of what a nation can find out, one node a trade and era.
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
use fes_data::research::{Tech, TechId};
use fes_data::{DataError, EraSpan, FileDataSource, InMemoryDataSource};
use std::collections::BTreeSet;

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
forge3,out,steel,Mid,3\n";

const FACILITIES: &str = "key,tier,recipe_e1,recipe_e2,recipe_e3,recipe_e4\n\
mill,Secondary,mill1,mill2,,\n\
smelter,Secondary,,forge2,forge3,\n";

const TREE: &str = "grain,2,100,\nmetal,2,200,grain:2\nmetal,3,300,metal:2|grain:2\n";

fn small(tree: Option<&str>) -> InMemoryDataSource {
    let mut source = InMemoryDataSource::new();
    source.add("goods.csv", GOODS);
    source.add("recipes.csv", RECIPES);
    source.add("facilities.csv", FACILITIES);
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

/// The node and all that must come before it, directly or through others.
fn known_with(db: &GameDatabase, tech: TechId) -> BTreeSet<TechId> {
    let mut known = BTreeSet::from([tech]);
    let mut open = vec![tech];
    while let Some(next) = open.pop() {
        let before = &db.techs()[usize::from(next)].before;
        open.extend(before.iter().filter(|&&b| known.insert(b)));
    }
    known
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
    for (tree, last, part) in cases {
        let text = load(Some(tree), last).unwrap_err().to_string();
        assert!(text.contains(part), "{tree}: {text}");
    }
}

/// The types that appear first with the node; without any, all types that change with it.
fn first_types(db: &GameDatabase, tech: TechId) -> (bool, Vec<&FacilityDef>) {
    let era = db.techs()[usize::from(tech)].era;
    let of_node =
        |def: &&FacilityDef| def.method(era).era == era && db.tech(def, era) == Some(tech);
    let all: Vec<&FacilityDef> = db.facilities.iter().filter(of_node).collect();
    let new: Vec<&FacilityDef> = all.iter().copied().filter(|d| d.era == era).collect();
    if new.is_empty() {
        (false, all)
    } else {
        (true, new)
    }
}

#[test]
fn the_first_workshops_of_a_node_can_get_what_they_need() {
    for db in shipped(4) {
        for tech in 0..db.techs().len() as TechId {
            let node = &db.techs()[usize::from(tech)];
            let known = known_with(&db, tech);
            let (new, types) = first_types(&db, tech);
            assert!(!types.is_empty());
            let inputs = types
                .iter()
                .flat_map(|def| &db.recipes[def.method(node.era).recipe].inputs)
                .map(|line| line.good);
            let machine = db.machine_need(node.era).map(|(good, _)| good);
            for good in inputs.chain(machine.filter(|_| !new)) {
                let from = db.tech_of_good(good.base_index());
                assert!(
                    from.is_none_or(|t| known.contains(&t)),
                    "{} needs {}",
                    name(&db, node),
                    db.good(good).base_key
                );
            }
        }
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

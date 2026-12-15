use std::collections::BTreeMap;

use fes_core::QualityGrade;
use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::price_rules::{aid_effect, PriceRules};

fn float(v: fes_core::Fx) -> f64 {
    v.raw() as f64 / 65_536.0
}

fn main() {
    let data = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    let csv = std::fs::read_to_string(data.join("goods.csv")).unwrap();
    let class: BTreeMap<&str, &str> = csv
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("key,"))
        .filter_map(|l| {
            let f: Vec<_> = l.split(',').collect();
            Some((*f.first()?, *f.get(4)?))
        })
        .collect();
    let source = FileDataSource::new(data.clone());
    // group -> good -> (eras with an aid recipe, necessity elasticity, elasticity)
    let mut groups: BTreeMap<&str, BTreeMap<String, (Vec<u8>, bool, f64)>> = BTreeMap::new();
    let mut config = None;
    for era in 1..=4u8 {
        let db = GameDatabase::load_at_era(&source, era).unwrap();
        let mut demand = vec![0.0; db.base_good_count()];
        for g in &db.goods {
            demand[g.id.base_index() as usize] += f64::from(g.base_demand);
        }
        for recipe in db.recipes.iter().filter(|r| r.aids.iter().any(|l| l.quantity != 0)) {
            for line in recipe.outputs.iter().filter(|l| l.quantity != 0) {
                let key = db.good(line.good).base_key.clone();
                let id = db.try_get_good(&key, QualityGrade::Mid).unwrap();
                let good = db.good(id);
                let necessity = !good.traits.is_luxury
                    && !good.traits.is_semi
                    && demand[id.base_index() as usize] > 0.0;
                let elasticity = float(if necessity {
                    db.config.necessity_elasticity
                } else {
                    db.config.luxury_elasticity
                });
                let group = match class[key.as_str()] {
                    "" => "intermediate",
                    "necessity" => "necessity",
                    "luxury" => "luxury",
                    "semi" => "semi",
                    other => panic!("class {other}"),
                };
                let entry = groups
                    .entry(group)
                    .or_default()
                    .entry(key)
                    .or_insert((Vec::new(), necessity, elasticity));
                assert_eq!(entry.1, necessity);
                if !entry.0.contains(&era) {
                    entry.0.push(era);
                }
            }
        }
        config = Some(db.config);
    }
    let config = config.unwrap();
    let rules = PriceRules::from_config(&config);
    let unaided = float(config.facility_unaided_output);
    let choke = float(config.necessity_choke);
    println!("unaided {unaided:.6}, choke {choke}");
    for (group, goods) in &groups {
        println!("== {group}: {} goods", goods.len());
        for x in [1.0, 0.7] {
            let mut below = 0;
            let mut lines = BTreeMap::<String, usize>::new();
            for (_, _, elasticity) in goods.values() {
                let e = aid_effect(&rules, x, 1.0, unaided, *elasticity, choke).unwrap();
                below += usize::from(e.sector_revenue_factor < 1.0);
                *lines
                    .entry(format!(
                        "elasticity {elasticity:.4}: supply {:.6} price {:.6} revenue {:.6}",
                        e.supply_factor, e.price_factor, e.sector_revenue_factor
                    ))
                    .or_default() += 1;
            }
            println!("  x={x}: below 1: {below}; {lines:?}");
        }
        for (key, (eras, necessity, _)) in goods {
            println!("  {key} eras {eras:?} necessity_elasticity={necessity}");
        }
    }
}

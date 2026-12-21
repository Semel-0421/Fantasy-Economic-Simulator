//! Plan 4m Task 2 (spec G1): the sites of solith and argen on both maps. The nodes are the user's
//! decision U4m-2.
use crate::common::{build_sample, metals::mines};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_sim::agents::FacilityTable;
use fes_sim::economy::coinage::{ARGEN, SOLITH};
use fes_sim::economy::mining_rights::MiningRights;
use fes_sim::stats::TransferKind;
use fes_sim::world::NodeTable;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const TAGS: [&str; 2] = ["sp_solith", "sp_argen"];
const FREE_ADDED: [&[&str]; 2] = [
    &["bor_n1_r2_c1_v1"],
    &["aur_n1_r2_c1_v1", "aur_n1_r2_c2_v2"],
];
const FULL_ADDED: [&[&str]; 2] = [
    &[
        "k0n1r0c0v2",
        "k0n2r0c0v0",
        "k2n0r0c0v0",
        "k2n3r0c0v0",
        "k3n0r0c0v0",
        "k3n3r0c0v1",
        "k4n1r0c0v0",
        "k4n3r0c0v4",
    ],
    &[
        "k0n0r0c1v4",
        "k0n4r0c0v3",
        "k2n1r0c1v1",
        "k2n2r0c3v2",
        "k3n1r1c2v4",
        "k3n4r0c2v1",
    ],
];

/// Village key and its other tags, per metal.
fn sites(dir: PathBuf) -> [BTreeMap<String, String>; 2] {
    let text = std::fs::read_to_string(dir.join("map_nodes.csv")).unwrap();
    let mut lines = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| head.iter().position(|h| *h == name).unwrap();
    let (key, tags) = (at("key"), at("tags"));
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
    TAGS.map(|tag| {
        rows.iter()
            .filter(|r| r[tags].split('|').any(|t| t == tag))
            .map(|r| {
                let others: Vec<&str> = r[tags].split('|').filter(|t| *t != tag).collect();
                (r[key].to_string(), others.join("|"))
            })
            .collect()
    })
}

fn keys(sites: &BTreeMap<String, String>) -> BTreeSet<&str> {
    sites.keys().map(String::as_str).collect()
}

#[test]
fn every_continent_has_two_sites_of_each_metal() {
    for (metal, sites) in sites(fullscale_data_dir()).iter().enumerate() {
        assert_eq!(sites.len(), 28, "{}", TAGS[metal]);
        for continent in ["k0", "k1", "k2", "k3", "k4"] {
            let n = sites.keys().filter(|k| k.starts_with(continent)).count();
            assert!(n >= 2, "{continent} has {n} nodes of {}", TAGS[metal]);
        }
        for key in FULL_ADDED[metal] {
            let others = &sites[*key];
            assert!(others.contains("mountain"), "{key}");
            assert!(!others.contains("sp_"), "{key} has one speciality");
        }
    }
}

#[test]
fn free_map_has_the_approved_sites() {
    let [solith, argen] = sites(free_data_dir());
    assert_eq!(
        keys(&solith),
        BTreeSet::from(["aur_n1_r1_c1_v2", "bor_n1_r2_c1_v1"])
    );
    assert_eq!(
        keys(&argen),
        BTreeSet::from(["aur_n1_r2_c1_v1", "aur_n1_r2_c2_v2", "bor_n1_r1_c1_v1"])
    );
}

#[test]
fn added_sites_are_seeded_like_the_old_ones() {
    let sim = build_sample(&[]);
    let nodes = sim.context().services.get::<NodeTable>();
    let facilities = sim.world().get::<FacilityTable>();
    let rights = sim.world().get::<MiningRights>();
    let count = sites(free_data_dir());
    for metal in [SOLITH, ARGEN] {
        // The seeding rule spreads the mines of a metal evenly over its sites.
        let mut at_site: BTreeMap<i32, usize> = BTreeMap::new();
        for f in mines(&sim, metal) {
            assert_eq!(facilities.level[f], 1);
            let row = rights.row(f).expect("a right");
            assert!(rights.is_valid(row, 0) && rights.share[row] > 0);
            *at_site.entry(facilities.node[f]).or_default() += 1;
        }
        assert_eq!(at_site.len(), count[metal].len(), "every site has a mine");
        let (least, most) = (at_site.values().min(), at_site.values().max());
        assert!(most.unwrap() - least.unwrap() <= 1, "{at_site:?}");
        let continents: BTreeSet<i32> = at_site
            .keys()
            .map(|&n| nodes.continent[n as usize])
            .collect();
        assert_eq!(continents.len(), 2, "both continents dig {}", TAGS[metal]);
    }
    // The rights of world start came without a fee.
    let records = sim.world().journal.records();
    assert!(records.iter().all(|r| r.kind != TransferKind::MiningRight));
}

#[test]
fn old_sites_are_unchanged() {
    let full = sites(fullscale_data_dir());
    let free = sites(free_data_dir());
    for (metal, old) in [20, 22].into_iter().enumerate() {
        let left: BTreeSet<&str> = keys(&full[metal])
            .into_iter()
            .filter(|k| !FULL_ADDED[metal].contains(k))
            .collect();
        assert_eq!(left.len(), old);
        let homes: &[&str] = if metal == SOLITH {
            &["k1n1r0"]
        } else {
            &["k1n3r0", "k4n2r1"]
        };
        assert!(left
            .iter()
            .all(|k| homes.iter().any(|home| k.starts_with(home))));
        let left: Vec<&str> = keys(&free[metal])
            .into_iter()
            .filter(|k| !FREE_ADDED[metal].contains(k))
            .collect();
        let old = [("aur_n1_r1_c1_v2"), ("bor_n1_r1_c1_v1")][metal];
        assert_eq!(left, [old]);
        assert_eq!(free[metal][old], "mountain|hills");
    }
}

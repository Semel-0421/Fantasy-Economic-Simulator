use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::{technology::Technology, viability::viability};

#[test]
fn a_chain_that_uses_less_than_it_makes_is_viable() {
    let v = viability(&[vec![0.0, 0.5], vec![0.5, 0.0]]);
    assert!((v.radius - 0.5).abs() < 1e-9);
    assert!(v.viable);
}

#[test]
fn a_loop_that_eats_more_than_it_makes_is_not() {
    let v = viability(&[vec![0.0, 2.0], vec![1.0, 0.0]]);
    assert!((v.radius - 2f64.sqrt()).abs() < 1e-9);
    assert!(!v.viable);
    assert_eq!(v.heaviest.len(), 2);
}

#[test]
fn a_chain_with_no_loop_has_radius_zero() {
    let v = viability(&[vec![0.0, 3.0], vec![0.0, 0.0]]);
    assert!(v.radius.abs() < 1e-6, "radius {}", v.radius);
    assert!(v.viable);
}

#[test]
fn shipped_data_is_viable_in_every_era() {
    for (dataset, path) in [
        ("free", free_data_dir()),
        ("fullscale", fullscale_data_dir()),
    ] {
        let source = FileDataSource::new(path);
        for era in 1..=4 {
            let db = GameDatabase::load_at_era(&source, era).unwrap();
            let technology = Technology::from_database(&db, true).unwrap();
            let v = viability(&technology.coefficients().a);
            let goods: Vec<_> = v.heaviest.iter().map(|&i| &technology.goods[i]).collect();
            let detail = format!(
                "{dataset} era {era}: radius {:.12}, heaviest {goods:?}",
                v.radius
            );
            println!("{detail}");
            assert!(v.viable, "{detail}");
        }
    }
}

#[test]
fn a_transient_throughput_peak_does_not_block_a_viable_chain() {
    let v = viability(&[
        vec![0.0, 2.0, 0.0],
        vec![0.0, 0.0, 2.0],
        vec![0.0, 0.0, 0.25],
    ]);
    assert!(v.viable, "radius {}", v.radius);
    assert!((v.radius - 0.25).abs() < 1e-9);
}

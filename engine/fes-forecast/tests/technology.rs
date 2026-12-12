use fes_forecast::technology::{Activity, Technology};

fn two_goods() -> Technology {
    Technology {
        goods: vec!["wheat".into(), "bread".into()],
        base_price: vec![10.0, 12.0],
        activities: vec![Activity {
            key: "bakery".into(),
            inputs: vec![(0, 2.0)],
            outputs: vec![(1, 4.0)],
            upkeep: 8.0,
        }],
    }
}

#[test]
fn coefficient_is_input_per_unit_of_output() {
    let c = two_goods().coefficients();
    assert_eq!(c.a[0][1], 0.5);
    assert_eq!(c.upkeep[1], 2.0);
    assert_eq!(c.chosen, vec![None, Some(0)]);
}

#[test]
fn cheaper_activity_wins_and_the_other_is_left_out() {
    let mut t = two_goods();
    t.activities.push(Activity {
        key: "mill_bakery".into(),
        inputs: vec![(0, 1.0)],
        outputs: vec![(1, 4.0)],
        upkeep: 8.0,
    });
    let c = t.coefficients();
    assert_eq!(c.a[0][1], 0.25);
    assert_eq!(c.left_out, vec![0]);
}

#[test]
fn joint_outputs_share_inputs_by_value() {
    let mut t = two_goods();
    t.goods.push("bran".into());
    t.base_price.push(8.0);
    t.activities[0] = Activity {
        key: "bakery".into(),
        inputs: vec![(0, 6.0)],
        outputs: vec![(1, 2.0), (2, 1.0)],
        upkeep: 0.0,
    };
    let c = t.coefficients();
    assert_eq!(c.a[0][1], 2.25);
    assert_eq!(c.a[0][2], 1.5);
}

#[test]
fn free_data_loads_for_every_era() {
    for era in 1..=4u8 {
        let source = fes_data::FileDataSource::new(fes_core::testing::free_data_dir());
        let db = fes_data::database::GameDatabase::load_at_era(&source, era).unwrap();
        let t = Technology::from_database(&db, true).unwrap();
        assert_eq!(t.goods.len(), db.base_good_count());
        assert!(!t.activities.is_empty());
    }
}

#[test]
fn an_activity_with_no_output_value_is_left_out() {
    let mut t = two_goods();
    t.base_price[1] = 0.0;
    let c = t.coefficients();
    assert_eq!(c.chosen, vec![None, None]);
    assert_eq!(c.left_out, vec![0]);
    assert_eq!(c.a[0][1], 0.0);
}

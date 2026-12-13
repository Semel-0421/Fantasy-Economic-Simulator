use fes_forecast::{
    actuals::{Actuals, Slot},
    ForecastError,
};

#[test]
fn reads_values_and_goods() {
    let a = Actuals::parse(include_str!("fixtures/actuals_small.csv")).unwrap();
    let s = Slot {
        seed: 1,
        year: 1,
        continent: 0,
    };
    assert_eq!(a.slots().len(), 2);
    assert_eq!(a.value(&s, "price_index"), Some(1.10));
    assert_eq!(
        a.by_good(&s, "price_ratio"),
        vec![("bread".to_string(), 1.30)]
    );
    assert_eq!(
        a.value(
            &Slot {
                seed: 1,
                year: 2,
                continent: 0
            },
            "price_index"
        ),
        None
    );
}

#[test]
fn a_bad_header_names_line_1() {
    assert!(
        matches!(Actuals::parse("seed,year\n"), Err(ForecastError::Data(m)) if m.contains("line 1"))
    );
}

#[test]
fn a_bad_number_names_its_line() {
    let text = "seed,year,continent,metric,key,value\n1,1,0,price_index,,abc\n";
    assert!(matches!(Actuals::parse(text), Err(ForecastError::Data(m)) if m.contains("line 2")));
}

#[test]
fn infinite_and_nan_values_are_rejected() {
    for value in ["inf", "NaN"] {
        let text = format!("seed,year,continent,metric,key,value\n1,1,0,price_index,,{value}\n");
        assert!(
            matches!(Actuals::parse(&text), Err(ForecastError::Data(m)) if m.contains("line 2"))
        );
    }
}

#[test]
fn a_missing_field_names_its_line_including_blank_lines() {
    let text = "seed,year,continent,metric,key,value\n\n1,1,0,price_index,1.1\n";
    assert!(matches!(Actuals::parse(text), Err(ForecastError::Data(m)) if m.contains("line 3")));
}

#[test]
fn a_duplicate_measurement_is_an_error() {
    let text =
        "seed,year,continent,metric,key,value\n1,1,0,price_index,,1.1\n1,1,0,price_index,,1.2\n";
    assert!(matches!(Actuals::parse(text), Err(ForecastError::Data(m)) if m.contains("line 3")));
}

#[test]
fn an_aided_share_outside_0_to_1_names_its_line() {
    for value in ["1.2", "-0.1"] {
        let text =
            format!("seed,year,continent,metric,key,value\n1,1,0,aided_share,bread,{value}\n");
        assert!(
            matches!(Actuals::parse(&text), Err(ForecastError::Data(m)) if m.contains("line 2"))
        );
    }
}

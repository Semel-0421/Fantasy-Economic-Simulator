pub mod leontief;
pub mod money;
pub mod price_rules;
pub mod technology;
pub mod viability;

#[derive(Debug, PartialEq)]
pub enum ForecastError {
    ZeroOutput(String),
    Data(String),
    Domain(String),
}

fn as_float(value: fes_core::Fx) -> f64 {
    value.raw() as f64 / 65_536.0
}

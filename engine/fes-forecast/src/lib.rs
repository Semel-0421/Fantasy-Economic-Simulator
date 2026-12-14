pub mod actuals;
pub mod aid_choice;
pub mod compare;
pub mod fresh_share;
pub mod leontief;
pub mod money;
pub mod price_rules;
pub mod report;
pub mod standing;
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

impl std::fmt::Display for ForecastError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroOutput(key) => write!(f, "recipes.csv: recipe '{key}' has zero total output"),
            Self::Data(message) | Self::Domain(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ForecastError {}

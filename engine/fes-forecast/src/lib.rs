pub mod leontief;
pub mod technology;
pub mod viability;

#[derive(Debug, PartialEq)]
pub enum ForecastError {
    ZeroOutput(String),
    Data(String),
    Domain(String),
}

pub mod technology;

#[derive(Debug, PartialEq)]
pub enum ForecastError {
    ZeroOutput(String),
    Data(String),
    Domain(String),
}

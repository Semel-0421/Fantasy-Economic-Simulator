use std::collections::BTreeMap;

use crate::ForecastError;

const HEADER: &str = "seed,year,continent,metric,key,value";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub seed: u64,
    pub year: u32,
    pub continent: u32,
}

type Metrics = BTreeMap<String, BTreeMap<String, f64>>;

pub struct Actuals {
    slots: BTreeMap<Slot, Metrics>,
}

impl Actuals {
    pub fn parse(text: &str) -> Result<Self, ForecastError> {
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(ForecastError::Data(format!(
                "actuals line 1: expected {HEADER}"
            )));
        }
        let mut slots = BTreeMap::<Slot, Metrics>::new();
        for (index, line) in lines
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty())
        {
            let err =
                |message| ForecastError::Data(format!("actuals line {}: {message}", index + 2));
            let fields: Vec<_> = line.splitn(7, ',').map(str::trim).collect();
            let [seed, year, continent, metric, key, value] = fields.as_slice() else {
                return Err(err("expected six comma-separated fields"));
            };
            if metric.is_empty() || line.contains('"') {
                return Err(err("expected a metric and unquoted fields"));
            }
            let slot = Slot {
                seed: seed.parse().map_err(|_| err("invalid seed"))?,
                year: year.parse().map_err(|_| err("invalid year"))?,
                continent: continent.parse().map_err(|_| err("invalid continent"))?,
            };
            let value: f64 = value.parse().map_err(|_| err("invalid value"))?;
            if !value.is_finite() {
                return Err(err("value must be finite"));
            }
            if *metric == "aided_share" && !(0.0..=1.0).contains(&value) {
                return Err(err("aided_share must be between 0 and 1"));
            }
            let previous = slots
                .entry(slot)
                .or_default()
                .entry((*metric).into())
                .or_default()
                .insert((*key).into(), value);
            if previous.is_some() {
                return Err(err("duplicate measurement"));
            }
        }
        Ok(Self { slots })
    }

    pub fn slots(&self) -> Vec<Slot> {
        self.slots.keys().cloned().collect()
    }

    pub fn value(&self, slot: &Slot, metric: &str) -> Option<f64> {
        self.slots.get(slot)?.get(metric)?.get("").copied()
    }

    pub fn by_good(&self, slot: &Slot, metric: &str) -> Vec<(String, f64)> {
        self.slots
            .get(slot)
            .and_then(|metrics| metrics.get(metric))
            .into_iter()
            .flatten()
            .filter(|(key, _)| !key.is_empty())
            .map(|(key, &value)| (key.clone(), value))
            .collect()
    }
}

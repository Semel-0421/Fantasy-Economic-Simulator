//! Typed reads of `config.csv` values, recording each effective value like the C# reader.

use crate::DataError;
use fes_core::Fx;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::ops::RangeBounds;

/// Lower-case `WorldLevel` names, in enum order.
pub(super) const LEVELS: [&str; 5] = ["continent", "nation", "region", "city", "village"];
/// Lower-case `IndustryTier` names.
pub(super) const TIERS: [&str; 3] = ["primary", "secondary", "tertiary"];
/// Lower-case `QualityGrade` names.
pub(super) const GRADES: [&str; 4] = ["low", "mid", "high", "best"];
/// Lower-case `RouteTerrain` names.
pub(super) const TERRAINS: [&str; 5] = ["road", "mountain", "river", "sea", "trail"];

/// Permille of something taken off a whole: never more than the whole.
pub(super) const SHARE_TAKEN_OFF: (i64, i64) = (0, 1000);

/// A `FormatException` with the given text.
pub(super) fn bad(message: &str) -> DataError {
    DataError::Format(message.to_string())
}

/// Declares rules that are whole numbers, one line each: field, type, default, limits and key. With
/// a prefix for all of them the key is the prefix and the name of the field.
macro_rules! whole_number_rules {
    ($rules:ident, $prefix:literal;
     $($(#[$about:meta])* $field:ident: $type:ty = $default:literal, $limits:expr;)*) => {
        whole_number_rules! {
            $rules;
            $($(#[$about])* $field: $type = $default, $limits,
                concat!($prefix, ".", stringify!($field));)*
        }
    };
    ($rules:ident;
     $($(#[$about:meta])* $field:ident: $type:ty = $default:literal, $limits:expr, $key:expr;)*) => {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $rules {
            $($(#[$about])* pub $field: $type,)*
        }

        impl Default for $rules {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }

        impl $rules {
            pub(super) fn read(r: &mut super::reader::Reader) -> Result<Self, crate::DataError> {
                Ok(Self {
                    $($field: r.whole($key, $default, $limits)?,)*
                })
            }
        }
    };
}
pub(super) use whole_number_rules;

/// The file's key/value pairs plus the effective values recorded while the fields are applied.
pub(super) struct Reader {
    values: HashMap<String, String>,
    order: Vec<String>,
    effective: BTreeMap<String, String>,
    /// Known keys at their default, which stay out of the effective values.
    forgotten: Vec<String>,
}

/// `long.TryParse(s, NumberStyles.Integer, InvariantCulture)`: optional surrounding white space and sign.
fn parse(key: &str, s: &str) -> Result<i64, DataError> {
    s.trim()
        .parse::<i64>()
        .map_err(|_| DataError::Format(format!("config.csv: '{key}' = '{s}' is not an integer.")))
}

impl Reader {
    /// Pairs in file order; a repeated key keeps its first position and takes the last value.
    pub(super) fn new(pairs: Vec<(String, String)>) -> Self {
        let mut values = HashMap::new();
        let mut order = Vec::new();
        for (key, value) in pairs {
            if values.insert(key.clone(), value).is_none() {
                order.push(key);
            }
        }
        Self {
            values,
            order,
            effective: BTreeMap::new(),
            forgotten: Vec::new(),
        }
    }

    pub(super) fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub(super) fn record(&mut self, key: &str, value: &str) {
        self.effective.insert(key.to_string(), value.to_string());
    }

    /// Leaves an unchanged value out of the data hash.
    pub(super) fn forget_default(&mut self, key: &str, is_default: bool) {
        if is_default {
            self.forgotten.push(key.to_string());
        }
    }

    pub(super) fn long(&mut self, key: &str, fallback: i64) -> Result<i64, DataError> {
        let value = match self.get(key) {
            Some(s) => parse(key, s)?,
            None => fallback,
        };
        self.record(key, &value.to_string());
        Ok(value)
    }

    pub(super) fn int(&mut self, key: &str, fallback: i32) -> Result<i32, DataError> {
        let value = self.long(key, i64::from(fallback))?;
        i32::try_from(value).map_err(|_| {
            DataError::Format(format!(
                "config.csv: '{key}' = {value} is out of int range."
            ))
        })
    }

    pub(super) fn whole<T: TryFrom<i64>>(
        &mut self,
        key: &str,
        fallback: i64,
        limits: impl RangeBounds<i64> + Debug,
    ) -> Result<T, DataError> {
        let value = self.long(key, fallback)?;
        let kept = T::try_from(value).ok().filter(|_| limits.contains(&value));
        kept.ok_or_else(|| bad(&format!("config.csv: {key} must be in {limits:?}.")))
    }

    /// A list in one cell: `"26,52,104"`.
    pub(super) fn ints(&mut self, key: &str, fallback: &[i32]) -> Result<Vec<i32>, DataError> {
        let value = match self.get(key) {
            Some(s) => s
                .split(',')
                .map(|part| {
                    i32::try_from(parse(key, part)?).map_err(|_| {
                        DataError::Format(format!(
                            "config.csv: '{key}' = {part} is out of int range."
                        ))
                    })
                })
                .collect::<Result<_, _>>()?,
            None => fallback.to_vec(),
        };
        self.record(key, &format!("{value:?}"));
        Ok(value)
    }

    /// Recorded as the raw Fx value, so a file value of 1000 and the default `Fx::ONE` hash the same.
    pub(super) fn permille(&mut self, key: &str, fallback: Fx) -> Result<Fx, DataError> {
        let value = match self.get(key) {
            Some(s) => Fx::from_permille(parse(key, s)?),
            None => fallback,
        };
        self.record(key, &format!("fx:{}", value.raw()));
        Ok(value)
    }

    /// `permille` of a value from `least` to `most`, checked before it is converted.
    pub(super) fn permille_within(
        &mut self,
        key: &str,
        fallback: Fx,
        (least, most): (i64, i64),
    ) -> Result<Fx, DataError> {
        if let Some(s) = self.get(key) {
            if !(least..=most).contains(&parse(key, s)?) {
                return Err(bad(&format!(
                    "config.csv: {key} must be {least} to {most}."
                )));
            }
        }
        self.permille(key, fallback)
    }

    /// `Int(key, fallback ? 1 : 0) != 0`.
    pub(super) fn flag(&mut self, key: &str, fallback: bool) -> Result<bool, DataError> {
        Ok(self.int(key, i32::from(fallback))? != 0)
    }

    /// The first file key (in file order) that no field recorded.
    pub(super) fn unknown_key(&self) -> Option<&str> {
        self.order
            .iter()
            .find(|k| !self.effective.contains_key(*k))
            .map(String::as_str)
    }

    pub(super) fn into_effective(mut self) -> BTreeMap<String, String> {
        for key in &self.forgotten {
            self.effective.remove(key);
        }
        self.effective
    }
}

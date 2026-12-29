//! `buildings.csv`: price, weeks, levels and bill of each kind of work (building race design BM1).
use crate::database::GameDatabase;
use crate::{CsvTable, DataError};

pub const BUILDINGS_FILE: &str = "buildings.csv";
const WHOLE: i64 = 1000;

/// Each kind once; the price and weeks of the second lot stand in `config.csv`.
const PRICED: [&str; 5] = ["temple", "wall", "checkpoint", "villa", "castle"];
const OLDER: [&str; 6] = ["farmland", "mine", "harbour", "road", "paving", "highway"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingDef {
    pub key: String,
    /// Of a level; 0 for a kind whose price stands in `config.csv`, and so the weeks.
    pub price: i64,
    pub weeks: i32,
    /// Levels a place may have; 0: no limit.
    pub levels: i32,
    /// The part of its price that shows.
    pub weight_permille: i64,
    /// Base good and its permille of the material half.
    pub bill: Vec<(i32, i64)>,
    /// Every good of the bill is of the loaded eras; otherwise nobody can build it (K-j).
    pub is_known: bool,
}

/// Empty where the set has no such file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Buildings(Vec<BuildingDef>);

impl Buildings {
    pub fn get(&self, key: &str) -> &BuildingDef {
        let def = self.0.iter().find(|def| def.key == key);
        def.unwrap_or_else(|| panic!("{BUILDINGS_FILE} has no '{key}'"))
    }

    /// Asked of a set whose tiles hold the roads, for its works need their bills.
    pub fn check(&self) -> Result<(), DataError> {
        let mut kinds = PRICED.iter().chain(&OLDER);
        match kinds.find(|&&key| !self.0.iter().any(|def| def.key == key)) {
            Some(key) => Err(bad(key, "is missing")),
            None => Ok(()),
        }
    }

    pub(crate) fn load(table: Option<&CsvTable>, db: &GameDatabase) -> Result<Self, DataError> {
        let mut all = Self::default();
        let Some(t) = table else { return Ok(all) };
        for r in 0..t.row_count() {
            let def = BuildingDef::read(t, r, db)?;
            if all.0.iter().any(|other| other.key == def.key) {
                return Err(bad(&def.key, "is listed twice"));
            }
            all.0.push(def);
        }
        all.check()?;
        Ok(all)
    }
}

impl BuildingDef {
    fn read(t: &CsvTable, r: usize, db: &GameDatabase) -> Result<Self, DataError> {
        let key = t.get_string(r, "key")?;
        let is_priced = PRICED.contains(&key.as_str());
        if !is_priced && !OLDER.contains(&key.as_str()) {
            return Err(bad(&key, "is no kind of work"));
        }
        let mut def = Self {
            price: 0,
            weeks: 0,
            levels: t.get_int(r, "levels")?,
            weight_permille: t.get_long(r, "weight")?,
            bill: Vec::new(),
            is_known: true,
            key,
        };
        def.read_price(t, r, is_priced)?;
        if def.levels < 0 {
            return Err(bad(&def.key, "needs levels of 0 or more"));
        }
        if !(0..=WHOLE).contains(&def.weight_permille) {
            return Err(bad(&def.key, "needs a weight of 0 to 1000"));
        }
        def.read_bill(&t.get_string(r, "bill")?, db)?;
        Ok(def)
    }

    fn read_price(&mut self, t: &CsvTable, r: usize, is_priced: bool) -> Result<(), DataError> {
        if !is_priced {
            let is_empty = |column| t.get_string(r, column).map(|cell| cell.is_empty());
            return if is_empty("price")? && is_empty("weeks")? {
                Ok(())
            } else {
                Err(bad(&self.key, "has its price and weeks in config.csv"))
            };
        }
        self.price = t.get_long(r, "price")?;
        self.weeks = t.get_int(r, "weeks")?;
        if self.price < 1 {
            return Err(bad(&self.key, "needs a price of 1 or more"));
        }
        if self.weeks < 1 {
            return Err(bad(&self.key, "needs weeks of 1 or more"));
        }
        Ok(())
    }

    /// `good:permille|good:permille`.
    fn read_bill(&mut self, cell: &str, db: &GameDatabase) -> Result<(), DataError> {
        let mut named = Vec::new();
        let mut sum = 0;
        for part in cell.split('|').map(str::trim) {
            let share = part.split_once(':').and_then(|(good, share)| {
                let share = share.trim().parse::<i64>().ok()?;
                (1..=WHOLE).contains(&share).then_some((good.trim(), share))
            });
            let Some((good, share)) = share else {
                let what = format!("needs 'good:permille' in its bill, not '{part}'");
                return Err(bad(&self.key, &what));
            };
            if named.contains(&good) {
                return Err(bad(&self.key, &format!("lists '{good}' twice")));
            }
            named.push(good);
            sum += share;
            match db.good_or_later(BUILDINGS_FILE, good)? {
                Some(good) => self.bill.push((good.base_index(), share)),
                None => self.is_known = false,
            }
        }
        if sum == WHOLE {
            Ok(())
        } else {
            Err(bad(&self.key, "needs a bill that adds up to 1000"))
        }
    }
}

fn bad(key: &str, what: &str) -> DataError {
    DataError::Format(format!("{BUILDINGS_FILE}: '{key}' {what}."))
}

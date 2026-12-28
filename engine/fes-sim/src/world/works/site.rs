//! How a work is built: its bill of material and wages, and how far its site has come (building
//! race design, BM1).
use fes_core::{GoodId, QualityGrade};
use fes_data::buildings::BuildingDef;
use fes_data::database::GameDatabase;

/// What one work takes, over all its tiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bill {
    /// Base good and units.
    pub goods: Vec<(i32, i32)>,
    pub price: i64,
    pub wages: i64,
    /// Weeks of work, 1 or more.
    pub weeks: i32,
}

/// A work under way that buys its material and pays its hands week by week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub id: i32,
    /// The price and the weeks it was begun at; they stand until its end.
    pub price: i64,
    pub weeks: i32,
    /// Weeks of work done.
    pub steps: i32,
    /// Units delivered, in the order of the bill.
    pub got: Vec<i32>,
    /// Weeks in a row without a unit or a step.
    pub idle: i32,
}

/// Units count at the base price of the middle grade.
pub fn bill_of(db: &GameDatabase, def: &BuildingDef, price: i64, weeks: i32) -> Bill {
    let material = price * db.config.buildings.site_material_permille;
    let units = |&(good, share): &(i32, i64)| {
        let base = db.good(GoodId::from(good, QualityGrade::Mid)).base_price;
        let whole = i128::from(base) * 1_000_000;
        let units = (i128::from(material) * i128::from(share) + whole / 2) / whole;
        (good, units.clamp(1, i128::from(i32::MAX)) as i32)
    };
    Bill {
        goods: def.bill.iter().map(units).collect(),
        price,
        wages: price - material / 1000,
        weeks: weeks.max(1),
    }
}

impl Bill {
    /// Units of a good that lie there after so many weeks of work, rounded up.
    pub fn needed(&self, i: usize, steps: i32) -> i32 {
        let units = i64::from(self.goods[i].1) * i64::from(steps);
        ((units + i64::from(self.weeks) - 1) / i64::from(self.weeks)) as i32
    }

    /// The wages of one week of work, the first being 1; together they are `wages`.
    pub fn wage(&self, step: i32) -> i64 {
        part(self.wages, step, self.weeks) - part(self.wages, step - 1, self.weeks)
    }

    /// Whether the material for the next week of work lies there.
    pub fn can_step(&self, site: &Site) -> bool {
        let next = site.steps + 1;
        let is_there = |i: usize| site.got[i] >= self.needed(i, next);
        next <= self.weeks && (0..self.goods.len()).all(is_there)
    }
}

impl Site {
    /// What the rest of the work costs at base prices.
    pub fn promised(&self) -> i64 {
        part(self.price, self.weeks - self.steps, self.weeks)
    }
}

fn part(of: i64, weeks: i32, all: i32) -> i64 {
    (i128::from(of) * i128::from(weeks) / i128::from(all)) as i64
}

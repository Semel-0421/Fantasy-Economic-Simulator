//! Made-to-order tables (C# `MadeToOrder.cs`): `agents.orders`, `agents.demand_forecast`, and the
//! unsaved `MerchantTripStats`.
use super::columns::{read_col, read_items, read_list, write_col, write_items, Elem};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use std::collections::BTreeMap;

/// Orders for goods made on request and funded standing bids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrderTable {
    pub buyer: Vec<i32>,
    pub node: Vec<i32>,
    pub cell: Vec<i32>,
    pub quantity: Vec<i32>,
    pub placed_turn: Vec<i32>,
    pub ready_turn: Vec<i32>,
    pub vehicle: Vec<u8>,
    pub(super) funding: Vec<Funding>,
    next_id: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Funding {
    pub id: u64,
    pub limit: i32,
    pub expires: i32,
    pub amount: i64,
    pub standing: bool,
}

impl Elem for Funding {
    const SIZE: usize = 25;

    fn put(self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u64(self.id).unwrap();
        w.write_i32(self.limit).unwrap();
        w.write_i32(self.expires).unwrap();
        w.write_i64(self.amount).unwrap();
        w.write_u8(u8::from(self.standing)).unwrap();
    }

    fn get(r: &mut DotNetReader) -> Result<Self, IoError> {
        Ok(Self {
            id: r.read_u64()?,
            limit: r.read_i32()?,
            expires: r.read_i32()?,
            amount: r.read_i64()?,
            standing: match r.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(IoError::InvalidLength),
            },
        })
    }
}

impl OrderTable {
    pub fn count(&self) -> usize {
        self.buyer.len()
    }

    pub(super) fn can_fund(&self) -> bool {
        self.next_id < u64::MAX
    }

    /// Insert an unfunded intent in the legacy order format.
    pub fn add(&mut self, buyer: i32, node: i32, cell: i32, quantity: i32, turn: i32, vehicle: u8) {
        self.buyer.push(buyer);
        self.node.push(node);
        self.cell.push(cell);
        self.quantity.push(quantity);
        self.placed_turn.push(turn);
        self.ready_turn.push(-1);
        self.vehicle.push(vehicle);
        self.funding.push(Funding::default());
    }

    pub(crate) fn fund(&mut self, row: usize, mut funding: Funding) -> u64 {
        self.next_id += 1;
        funding.id = self.next_id;
        self.funding[row] = funding;
        self.next_id
    }

    pub(super) fn remove_row_swap_back(&mut self, row: usize) {
        self.buyer.swap_remove(row);
        self.node.swap_remove(row);
        self.cell.swap_remove(row);
        self.quantity.swap_remove(row);
        self.placed_turn.swap_remove(row);
        self.ready_turn.swap_remove(row);
        self.vehicle.swap_remove(row);
        self.funding.swap_remove(row);
    }
}

impl Component for OrderTable {
    fn key(&self) -> &'static str {
        "agents.orders"
    }

    fn version(&self) -> i32 {
        if self.next_id == 0 {
            1
        } else {
            2
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.buyer);
        write_col(w, &self.node);
        write_col(w, &self.cell);
        write_col(w, &self.quantity);
        write_col(w, &self.placed_turn);
        write_col(w, &self.ready_turn);
        write_col(w, &self.vehicle);
        if self.version() == 2 {
            w.write_u64(self.next_id).unwrap();
            write_col(w, &self.funding);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !matches!(version, 1 | 2) {
            return Err(IoError::InvalidLength);
        }
        read_list(r, &mut self.buyer)?;
        let count = self.count();
        self.node.resize(count, 0);
        self.cell.resize(count, 0);
        self.quantity.resize(count, 0);
        self.placed_turn.resize(count, 0);
        self.ready_turn.resize(count, 0);
        self.vehicle.resize(count, 0);
        self.funding = vec![Funding::default(); count];
        read_col(r, &mut self.node)?;
        read_col(r, &mut self.cell)?;
        read_col(r, &mut self.quantity)?;
        read_col(r, &mut self.placed_turn)?;
        read_col(r, &mut self.ready_turn)?;
        read_col(r, &mut self.vehicle)?;
        self.next_id = if version == 2 {
            let next = r.read_u64()?;
            read_col(r, &mut self.funding)?;
            next
        } else {
            0
        };
        let mut seen = std::collections::BTreeSet::new();
        for (row, funding) in self.funding.iter().enumerate() {
            if self.quantity[row] <= 0
                || self.ready_turn[row] < -1
                || (funding.id == 0 && *funding != Funding::default())
                || (funding.id > 0
                    && (funding.id > self.next_id
                        || !seen.insert(funding.id)
                        || funding.limit <= 0
                        || funding.expires <= self.placed_turn[row]
                        || funding.amount
                            != i64::from(funding.limit) * i64::from(self.quantity[row])
                        || funding.standing && self.ready_turn[row] != -1))
            {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(())
    }
}

/// What detailed merchants did on their trips (C# `MerchantTripStats`); not saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MerchantTripStats {
    pub trips: i64,
    pub guarded: i64,
    pub insured: i64,
    pub encounters: i64,
    pub loss_sales: i64,
    pub loss_amount: i64,
    pub carried_on: i64,
    pub forced_sales: i64,
    pub sold: i64,
    pub lost_with_groups: i64,
    pub spent_goods: i64,
    pub spent_fees: i64,
    pub spent_tolls: i64,
    pub spent_guards: i64,
    pub spent_cover: i64,
    pub spent_upkeep: i64,
    pub spent_stolen: i64,
    pub cover_refunds: i64,
    pub spent_discount: i64,
    pub spent_wages: i64,
    pub spent_tax: i64,
    pub spent_fees_to_associations: i64,
    pub spent_loans: i64,
    pub spent_vehicles: i64,
    pub spent_hedge: i64,
    pub hedge_paid: i64,
    pub forced_trips: i64,
}

/// What makers selling at each market plan to make (C# `DemandForecast`, `agents.demand_forecast`,
/// version 4); every column is per market cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandForecast {
    /// Raw Fx: the share of capacity the busiest makers selling there run at for the good sold.
    pub plan: Vec<i64>,
    /// Units factories made this quarter.
    pub produced: Vec<i64>,
    /// Units on offer that spoiled on the shelf this quarter.
    pub spoiled: Vec<i64>,
    pub forecast: Vec<i64>,
    pub stock_at_start: Vec<i64>,
    /// The makers of each recipe that sells its first output at a cell, by `(cell, recipe)`.
    pub by_recipe: BTreeMap<(i32, u32), RecipePlan>,
}

/// What the makers of one recipe at one market plan, raw Fx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecipePlan {
    /// The share of capacity planned for what a founder asks for: the machine alone where they
    /// make one, else all they make (era change N3).
    pub asked: i64,
    /// The share planned for the rest of what makers of a machine make; `asked` for others.
    pub rest: i64,
    /// The share they would sell, which the least plan does not lift.
    pub used: i64,
}

impl RecipePlan {
    /// A saved row of version 3: cell, recipe, plan, use.
    const ROW_BYTES: usize = 4 + 4 + 8 + 8;

    /// Makers that run for all they make.
    pub fn new(plan: i64, used: i64) -> Self {
        Self {
            asked: plan,
            rest: plan,
            used,
        }
    }

    /// Makers of a machine and of a rest.
    pub fn of_machine(machine: Self, rest: Self) -> Self {
        Self {
            asked: machine.asked,
            rest: rest.asked,
            used: machine.used.max(rest.used),
        }
    }

    /// The share of capacity they run at: for the machine or for the rest, whichever the market
    /// wants more.
    pub fn plan(&self) -> i64 {
        self.asked.max(self.rest)
    }
}

impl DemandForecast {
    /// The plan of a cell without a maker: full capacity.
    pub(crate) const START_PLAN: i64 = Fx::ONE_RAW;

    /// What a maker of `recipe` that sells at `cell` plans: the greater of what is asked for and of
    /// the rest it makes.
    pub fn plan_of(&self, db: &GameDatabase, cell: usize, recipe: usize) -> i64 {
        let makers = RecipePlan {
            asked: self.asked_plan(db, cell, recipe),
            rest: self.rest_plan(db, cell, recipe),
            ..RecipePlan::default()
        };
        makers.plan()
    }

    /// The plan a founder looks at: as the others there (`asked_there`), or as the busiest maker of
    /// the cell. One that makes machines does not wait for what else the cell sells (era change
    /// N3).
    pub fn asked_plan(&self, db: &GameDatabase, cell: usize, recipe: usize) -> i64 {
        let first = || match db.machine_made(recipe) {
            Some(_) => Self::START_PLAN,
            None => self.plan[cell],
        };
        self.asked_there(db, cell, recipe).unwrap_or_else(first)
    }

    /// The plan for what a maker of `recipe` sells beside a machine: as the others of its recipe,
    /// or that of `cell` unless the machine is sold there.
    pub(crate) fn rest_plan(&self, db: &GameDatabase, cell: usize, recipe: usize) -> i64 {
        let own = self.by_recipe.get(&(cell as i32, recipe as u32));
        own.map_or_else(
            || match db.machine_output(recipe) {
                Some(0) => 0,
                _ => self.plan[cell],
            },
            |own| own.rest,
        )
    }

    /// What the makers of `recipe` at `cell` plan of what is asked for, else the busiest who make
    /// the same machine by another; `None` where there are neither.
    pub(crate) fn asked_there(&self, db: &GameDatabase, cell: usize, recipe: usize) -> Option<i64> {
        let cell = cell as i32;
        if let Some(own) = self.by_recipe.get(&(cell, recipe as u32)) {
            return Some(own.asked);
        }
        let machine = db.machine_made(recipe)?;
        let rows = self.by_recipe.range((cell, 0)..=(cell, u32::MAX));
        let alike =
            rows.filter(|(&(_, other), _)| db.machine_made(other as usize) == Some(machine));
        alike.map(|(_, makers)| makers.asked).max()
    }

    /// Whether the rows by recipe are of these markets and of `recipes`, and every plan is between
    /// nothing and full capacity.
    pub(crate) fn rows_are_sound(&self, recipes: usize) -> bool {
        let is_row = |&(cell, recipe): &(i32, u32)| {
            let is_cell = usize::try_from(cell).is_ok_and(|cell| cell < self.plan.len());
            is_cell && (recipe as usize) < recipes
        };
        let is_share = |share: &i64| (0..=Fx::ONE_RAW).contains(share);
        let planned = |own: &RecipePlan| [own.asked, own.rest, own.used].iter().all(is_share);
        self.plan.iter().all(is_share)
            && self.by_recipe.keys().all(is_row)
            && self.by_recipe.values().all(planned)
    }

    pub fn new(cells: usize) -> Self {
        Self {
            plan: vec![Self::START_PLAN; cells],
            produced: vec![0; cells],
            spoiled: vec![0; cells],
            forecast: vec![0; cells],
            stock_at_start: vec![0; cells],
            by_recipe: BTreeMap::new(),
        }
    }
}

impl Component for DemandForecast {
    fn key(&self) -> &'static str {
        "agents.demand_forecast"
    }

    fn version(&self) -> i32 {
        4
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.plan);
        write_col(w, &self.produced);
        write_col(w, &self.spoiled);
        write_items(w, &self.forecast);
        write_items(w, &self.stock_at_start);
        w.write_u32(self.by_recipe.len() as u32).unwrap();
        for (&(cell, recipe), own) in &self.by_recipe {
            w.write_i32(cell).unwrap();
            w.write_u32(recipe).unwrap();
            w.write_i64(own.asked).unwrap();
            w.write_i64(own.used).unwrap();
            w.write_i64(own.rest).unwrap();
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !(1..=self.version()).contains(&version) {
            return Err(IoError::InvalidLength);
        }
        read_col(r, &mut self.plan)?;
        read_col(r, &mut self.produced)?;
        if version >= 2 {
            read_col(r, &mut self.spoiled)?;
        } else {
            self.spoiled = vec![0; self.plan.len()];
        }
        read_items(r, &mut self.forecast)?;
        read_items(r, &mut self.stock_at_start)?;
        self.by_recipe.clear();
        if version < 3 {
            return Ok(());
        }
        let count = r.read_u32()? as usize;
        if count > r.remaining() / RecipePlan::ROW_BYTES {
            return Err(IoError::InvalidLength);
        }
        for _ in 0..count {
            let key = (r.read_i32()?, r.read_u32()?);
            let mut own = RecipePlan::new(r.read_i64()?, r.read_i64()?);
            // Before version 4 makers of machines ran for them alone.
            if version >= 4 {
                own.rest = r.read_i64()?;
            }
            let last = self.by_recipe.last_key_value();
            if last.is_some_and(|(&last, _)| last >= key) {
                return Err(IoError::InvalidLength);
            }
            self.by_recipe.insert(key, own);
        }
        Ok(())
    }
}

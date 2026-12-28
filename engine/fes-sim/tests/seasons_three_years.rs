//! Three years of both data sets with seasons: the acceptance run of stage 1.
use crate::common;

use common::seasons::{database, Farmland};
use common::{continent_count, continent_money};
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::production::bankruptcy::Listed;
use fes_sim::agents::{FacilityTable, InputStore};
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::seasons::calendar::Calendar;
use fes_sim::seasons::crops::{SeasonNow, StandingCrops};
use fes_sim::seasons::sold_out::{longest_sold_out, WeekDemand};
use fes_sim::{Simulation, SimulationBuilder};

const YEARS: i32 = 3;
const SOLD_OUT_LIMIT: usize = 8;
const STAPLES: [&str; 4] = ["grain", "flour", "bread", "porridge"];

/// One staple in one market.
struct Shelf {
    staple: &'static str,
    market: usize,
    cells: Vec<usize>,
    weeks: Vec<bool>,
}

/// Who works a field and what it is.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Tenure {
    def: i32,
    owner: i32,
    group: i32,
}

/// The harvest year a farm is in.
struct FarmYear {
    tenure: Tenure,
    harvest: i32,
    /// Seen from its first week, under one tenure so far.
    eligible: bool,
    released: bool,
}

impl FarmYear {
    /// Takes in one more week; the harvest just closed when it had to bring units in and did not.
    fn follow(&mut self, harvest: i32, tenure: Tenure, released: bool) -> Option<i32> {
        let mut missed = None;
        if self.harvest != harvest {
            missed = (self.eligible && !self.released).then_some(self.harvest);
            (self.harvest, self.eligible, self.released) = (harvest, true, false);
        } else if self.tenure != tenure {
            self.eligible = false;
        }
        self.tenure = tenure;
        self.released |= released;
        missed
    }
}

/// What must hold every week and at the end of the run; faults are collected, so that one run
/// shows them all.
struct Watch {
    start: i32,
    shelves: Vec<Shelf>,
    /// Per facility.
    years: Vec<Option<FarmYear>>,
    faults: Vec<String>,
}

impl Watch {
    fn new(sim: &mut Simulation) -> Self {
        let services = &mut sim.context_mut().services;
        if let Some(listed) = services.try_get_mut::<Listed>() {
            listed.0.clear();
        }
        Self {
            start: sim.turn(),
            shelves: shelves(sim),
            years: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// Plays one week and looks at what it left.
    fn week(&mut self, sim: &mut Simulation) {
        let turn = sim.turn();
        let before = sim.world().get::<StandingCrops>().clone();
        sim.step().expect("step");
        let markets = sim.world().get::<MarketStore>();
        let demand = sim.world().get::<WeekDemand>();
        for shelf in &mut self.shelves {
            shelf.weeks.push(demand.sold_out(markets, &shelf.cells));
        }
        self.balance(sim, turn);
        self.farms(sim, &before, turn);
    }

    fn balance(&mut self, sim: &Simulation, turn: i32) {
        let supply = &sim.world().get::<CurrencyState>().coin_supply;
        for (c, &coins) in supply.iter().enumerate().take(continent_count(sim)) {
            let residual = continent_money(sim, c) - coins;
            if residual != 0 {
                self.faults
                    .push(format!("turn {turn}: continent {c} is off by {residual}"));
            }
        }
        let markets = sim.world().get::<MarketStore>();
        let crops = sim.world().get::<StandingCrops>();
        let stores = sim.world().get::<InputStore>();
        let shelf = (0..markets.cell_count()).any(|c| {
            markets.stock[c] < 0 || markets.owned_units(c) < 0 || markets.shelf_units(c) < 0
        });
        let farms = 0..sim.world().get::<FacilityTable>().count();
        let crop = farms.clone().any(|f| {
            let mut lines = crops.lines(f).iter();
            lines.any(|l| l.growing < 0 || l.taken < 0 || l.taken > l.target)
        });
        let store = farms.clone().any(|f| {
            let mut slots = stores.slots(f).iter();
            slots.any(|slot| slot.qty < 0)
        });
        for (name, negative) in [("stock", shelf), ("crop", crop), ("store", store)] {
            if negative {
                self.faults.push(format!("turn {turn}: a negative {name}"));
            }
        }
    }

    /// Follows every farm's harvest year.
    fn farms(&mut self, sim: &Simulation, before: &StandingCrops, turn: i32) {
        let crops = sim.world().get::<StandingCrops>();
        let table = sim.world().get::<FacilityTable>();
        for f in 0..table.count() {
            let Some(now) = season(sim, f, turn) else {
                continue;
            };
            let tenure = Tenure {
                def: table.def_index[f],
                owner: table.owner[f],
                group: table.group[f],
            };
            if self.years.len() <= f {
                self.years.resize_with(f + 1, || None);
            }
            let year = self.years[f].get_or_insert(FarmYear {
                tenure,
                harvest: now.harvest,
                eligible: false,
                released: false,
            });
            let missed = year.follow(now.harvest, tenure, released(before, crops, f));
            self.faults.extend(missed.map(|harvest| {
                format!("turn {turn}: farm {f} released nothing of harvest {harvest}")
            }));
        }
    }

    /// The bankruptcies of farms in weeks they bring nothing in.
    fn growing_bankruptcies(&mut self, sim: &Simulation) {
        let services = &sim.context().services;
        let listed = services.try_get::<Listed>().map_or(&[][..], |l| &l.0);
        for &(f, turn) in listed.iter().filter(|&&(_, turn)| turn >= self.start) {
            if is_growing(sim, f, turn) {
                self.faults
                    .push(format!("turn {turn}: farm {f} went bankrupt while growing"));
            }
        }
    }

    fn sold_out(&mut self) {
        for shelf in &self.shelves {
            let longest = longest_sold_out(&shelf.weeks);
            if longest > SOLD_OUT_LIMIT {
                let (staple, market) = (shelf.staple, shelf.market);
                self.faults.push(format!(
                    "{staple} was sold out {longest} weeks in market {market}"
                ));
            }
        }
    }

    fn close(mut self, sim: &Simulation) -> Vec<String> {
        self.growing_bankruptcies(sim);
        self.sold_out();
        self.faults
    }
}

fn shelves(sim: &Simulation) -> Vec<Shelf> {
    let db = &sim.context().services.database;
    let markets = sim.world().get::<MarketStore>();
    let staples = STAPLES.into_iter().filter_map(|staple| {
        let good = db.try_get_good(staple, QualityGrade::Low)?;
        Some((staple, good.base_index()))
    });
    let mut shelves = Vec::new();
    for (staple, base) in staples {
        for market in 0..markets.market_count() {
            let first = markets.market_cell_start[market] as usize;
            let cells: Vec<usize> = (first..first + markets.market_cell_count[market] as usize)
                .filter(|&c| GoodId(markets.cell_good[c]).base_index() == base)
                .collect();
            if !cells.is_empty() {
                shelves.push(Shelf {
                    staple,
                    market,
                    cells,
                    weeks: Vec::new(),
                });
            }
        }
    }
    shelves
}

fn season(sim: &Simulation, f: usize, turn: i32) -> Option<SeasonNow> {
    let ctx = sim.context();
    let db = &ctx.services.database;
    let table = ctx.world.get::<FacilityTable>();
    let recipe = &db.recipes[db.facilities[table.def_index[f] as usize]
        .method(db.era())
        .recipe];
    let mut goods = recipe.outputs.iter().map(|out| out.good.base_index());
    let good = goods.find(|&good| db.is_seasonal(good))?;
    SeasonNow::at(ctx.services.get::<Calendar>(), table.node[f], good, turn)
}

/// Whether `turn` is a week farm `f` brings nothing in.
fn is_growing(sim: &Simulation, f: usize, turn: i32) -> bool {
    let weeks = season(sim, f, turn).zip(season(sim, f, turn - 1));
    weeks.is_some_and(|(now, last)| now == last && now.weeks_done == now.length)
}

/// Whether farm `f` brought units in between two weeks. A line that is all in starts again at 0.
fn released(before: &StandingCrops, after: &StandingCrops, f: usize) -> bool {
    let of = |crops: &StandingCrops, good| {
        let mut lines = crops.lines(f).iter();
        let line = lines.find(|line| line.good == good);
        line.map_or((0, 0), |line| (line.taken, line.target - line.taken))
    };
    let began = before.harvest_begun(f) != after.harvest_begun(f);
    let more = after.lines(f).iter().any(|line| {
        let was = if began { 0 } else { of(before, line.good).0 };
        line.taken > was
    });
    more || before.lines(f).iter().any(|line| {
        let had = of(before, line.good).1 + if began { line.growing } else { 0 };
        had > 0 && of(after, line.good) == (0, 0)
    })
}

fn three_years(set: &str) {
    let (db, map) = database(set);
    let mut sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .expect("modules")
        .build()
        .expect("start");
    let mut watch = Watch::new(&mut sim);
    for _ in 0..YEARS * fes_sim::clock::WEEKS_PER_YEAR {
        watch.week(&mut sim);
    }
    let faults = watch.close(&sim);
    assert!(faults.is_empty(), "{set}:\n{}", faults.join("\n"));
}

#[test]
#[ignore = "long gate: three years of the free set"]
fn three_years_of_seasons_hold_together_free() {
    three_years("free");
}

#[test]
#[ignore = "long gate: three years of the full-scale set"]
fn three_years_of_seasons_hold_together_fullscale() {
    three_years("fullscale");
}

/// A farm out of its season, and the week it is in.
fn growing_farm() -> (Farmland, usize) {
    let mut land = Farmland::new("grain_farm");
    loop {
        let turn = land.sim.turn();
        let growing = land.farms.iter().find(|&&f| is_growing(&land.sim, f, turn));
        if let Some(&f) = growing {
            return (land, f);
        }
        land.step(1);
    }
}

#[test]
fn a_farm_restarted_in_the_week_it_failed_is_seen() {
    let (mut land, f) = growing_farm();
    let limit = land
        .sim
        .context()
        .services
        .database
        .config
        .facility_bankrupt_weeks;
    let mut watch = Watch::new(&mut land.sim);
    let table = land.table();
    let coins = std::mem::take(&mut table.cash[f]);
    let group = table.group[f] as usize;
    table.negative_cash_weeks[f] = limit - 1;
    let groups = land
        .sim
        .context_mut()
        .world
        .get_mut::<fes_sim::agents::GroupTable>();
    groups.cash[group] += coins;
    watch.week(&mut land.sim);
    assert_eq!(land.table().negative_cash_weeks[f], 0, "it started again");
    let faults = watch.close(&land.sim);
    assert!(
        faults
            .iter()
            .any(|fault| fault.ends_with(&format!("farm {f} went bankrupt while growing"))),
        "{faults:?}"
    );
}

#[test]
fn a_farm_that_brought_nothing_in_fails_the_run() {
    let mut land = Farmland::new("grain_farm");
    let f = land.farms[0];
    let mut watch = Watch::new(&mut land.sim);
    let mut seen = 0;
    let mut last = land.season(f).harvest;
    // The first harvest brings in what grew before the start; a closed farm grows nothing after.
    while seen < 3 {
        land.table().level[f] = 0;
        watch.week(&mut land.sim);
        let now = land.season(f).harvest;
        seen += i32::from(now != last);
        last = now;
    }
    watch.week(&mut land.sim);
    let nothing = format!("farm {f} released nothing");
    assert!(
        watch.faults.iter().any(|fault| fault.contains(&nothing)),
        "{:?}",
        watch.faults
    );
    let worked: Vec<_> = land.farms[1..]
        .iter()
        .filter(|&&g| land.crops().lines(g).iter().any(|l| l.taken > 0))
        .collect();
    assert!(!worked.is_empty());
    for g in worked {
        let nothing = format!("farm {g} released nothing");
        assert!(!watch.faults.iter().any(|fault| fault.contains(&nothing)));
    }
}

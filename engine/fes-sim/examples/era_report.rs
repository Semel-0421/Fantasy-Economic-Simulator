//! What the eras of a game cost (era change L3). `load` runs one world that starts in era 1 and
//! holds the eras up to `last`, and prints its size and its speed. One process a span: the
//! highest memory is that of the process.
//!
//! ```text
//! cargo run --release --example era_report --features testing -- load ../data/free 8 4
//! ```
//! With `testing` the weeks that open a quarter also copy and compare the whole world. The speed
//! of the game is that of a build without it, on all cores (`FES_WORKERS=0`, since cargo sets 1).
//! For the diagnostic rows only: era <data dir> <years> <start> <last> <seed>.
//! One JSON object per nation and completed year. Counts are flows except for the closing
//! stock, activity, quality and cumulative node/giver facts. Amounts use the named currency.
//! Report only direct pay on a node. Shared buildings and idle upkeep are not patent costs.

use fes_data::{EraSpan, FileDataSource};
use fes_sim::economy::MarketStore;
use fes_sim::{
    agents::{
        eras::{by_method, EraPosting, MethodChanged},
        income_tax::FacilityClosed,
        production::FacilityBankrupt,
        research::{Aim, Giver, NodeFinished, PatentKept, Purse, Research, RightSold},
        seeding::continent_money,
        FacilityTable,
    },
    clock::WEEKS_PER_YEAR,
    economy::{
        treasure::{kept_pieces, Holder},
        CurrencyState, HouseholdState,
    },
    stats::{
        aggregate::Scope, prices::annual_indices, production_accounts::ProductionClass, Account,
    },
    world::{NodeBanks, NodeTable},
    SimContext,
};
use fes_sim::{Simulation, SimulationBuilder};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Write;
use std::time::Instant;

const SEED: u64 = 1;
const USAGE: &str = "era_report load <data dir> <weeks> <last era> | era_report era <data dir> <years> <start> <last> <seed>";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["load", data, weeks, last] => load(data, weeks.parse()?, last.parse()?),
        ["era", data, years, start, last, seed] => era(
            data,
            years.parse()?,
            EraSpan {
                start: start.parse()?,
                last: last.parse()?,
            },
            seed.parse()?,
            &mut std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

fn load(data: &str, weeks: usize, last: u8) -> Result<(), Box<dyn Error>> {
    let span = EraSpan { start: 1, last };
    let mut sim =
        SimulationBuilder::from_data_in(&FileDataSource::new(data.into()), span, SEED)?.build()?;
    let times = (0..weeks)
        .map(|_| week_ms(&mut sim))
        .collect::<Result<Vec<_>, _>>()?;
    let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
    let longest = times.iter().copied().fold(0.0, f64::max);
    let weekly: Vec<String> = times.iter().map(|ms| format!("{ms:.0}")).collect();
    let cells = sim.world().get::<MarketStore>().cell_count();
    println!("market cells: {cells}");
    println!("save bytes: {}", sim.save().len());
    println!(
        "ms a week: mean {mean:.0}, longest {longest:.0} ({} workers; {})",
        sim.workers(),
        weekly.join(" ")
    );
    println!("highest memory: {}", peak_memory());
    Ok(())
}

fn week_ms(sim: &mut Simulation) -> Result<f64, Box<dyn Error>> {
    let began = Instant::now();
    sim.advance_week()?;
    Ok(began.elapsed().as_secs_f64() * 1000.0)
}

/// The most memory the process has held (Linux only).
fn peak_memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let peak = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    peak.map_or("unknown".into(), |kb| kb.trim().into())
}

#[derive(Default)]
struct Machine {
    produced: i64,
    bought: i64,
    cost: i64,
    wished: i64,
    stock: i64,
    purchased_aid: i64,
    aid_cost: i128,
    stored_aid: i64,
}

#[derive(Default)]
struct Year {
    closed: usize,
    bankrupt: usize,
    founded: usize,
    changed: usize,
    paid: i64,
    received: i64,
    exchange_fees: i64,
    node_pay: i64,
    quality_pay: i64,
    sold: Vec<u8>,
    kept: Vec<u8>,
    completed: Vec<Value>,
    machines: BTreeMap<String, Machine>,
    stock: BTreeMap<String, i64>,
    wanted: i64,
    met: i64,
    village_people: i64,
    people: i64,
    city_people: i64,
    pieces: BTreeMap<String, [i128; 2]>,
}

#[derive(Default)]
struct Return {
    direct_pay: i64,
    royalties: i64,
    fees: i64,
}

type Returns = BTreeMap<(i32, u8, Giver), Return>;

/// The scope of one market cell is the nation that contains its market.
struct Places {
    nation: Vec<Option<usize>>,
    cells: Vec<Option<usize>>,
    count: usize,
}

impl Places {
    fn new(ctx: &SimContext) -> Self {
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let count = banks.nation_count(nodes) as usize;
        let markets = ctx.world.get::<MarketStore>();
        let nation: Vec<_> = (0..nodes.count())
            .map(|n| usize::try_from(banks.nation_of(nodes, n as i32)).ok())
            .collect();
        let mut cells = vec![None; markets.cell_good.len()];
        for (n, &owner) in nation.iter().enumerate() {
            let count = markets.market_cell_count[n] as usize;
            if count == 0 {
                continue;
            }
            let start = markets.market_cell_start[n] as usize;
            cells[start..start + count].fill(owner);
        }
        Self {
            nation,
            cells,
            count,
        }
    }

    fn at(&self, node: i32) -> Option<usize> {
        self.nation
            .get(usize::try_from(node).ok()?)
            .copied()
            .flatten()
    }
}

fn post(place: &Places, ctx: &SimContext, rows: &mut [Year], returns: &mut Returns, p: EraPosting) {
    match p {
        EraPosting::Necessities { node, met, wanted } => {
            if let Some(n) = place.at(node) {
                rows[n].met += met;
                rows[n].wanted += wanted;
            }
        }
        EraPosting::Research {
            nation,
            giver,
            aim,
            paid,
        } => {
            let Some(row) = rows.get_mut(nation as usize) else {
                return;
            };
            match aim {
                Aim::Node(tech) => {
                    row.node_pay += paid;
                    returns.entry((nation, tech, giver)).or_default().direct_pay += paid;
                }
                Aim::Quality(_) => row.quality_pay += paid,
            }
        }
        EraPosting::Royalty {
            home,
            nation,
            tech,
            holder,
            paid,
            received,
            exchange_fee,
        } => {
            if let Some(row) = rows.get_mut(home as usize) {
                row.paid += paid;
                row.exchange_fees += exchange_fee;
            }
            rows[nation as usize].received += received;
            returns.entry((nation, tech, holder)).or_default().royalties += received;
        }
        EraPosting::EntryFee {
            nation,
            tech,
            holder,
            received,
        } => {
            returns.entry((nation, tech, holder)).or_default().fees += received;
        }
        EraPosting::Machines {
            node,
            good,
            units,
            paid,
        } => {
            if let Some(n) = place.at(node) {
                let key = ctx.services.database.goods[good as usize].base_key.clone();
                let m = rows[n].machines.entry(key).or_default();
                m.bought += units;
                m.cost += paid;
            }
        }
        EraPosting::Wish { cell, units } => {
            if let Some(n) = place.cells[cell] {
                let good = ctx.world.get::<MarketStore>().cell_good[cell];
                let key = &ctx.services.database.goods[good as usize].base_key;
                let m = rows[n].machines.entry(key.clone()).or_default();
                m.wished += units;
            }
        }
    }
}

fn workshop_events(ctx: &SimContext, place: &Places, rows: &mut [Year], active: &mut Vec<bool>) {
    let sites = ctx.world.get::<FacilityTable>();
    let at = |f: i32| place.at(sites.node[f as usize]);
    for event in ctx.events.turn_log() {
        let event = event.as_ref().as_any();
        if let Some(e) = event.downcast_ref::<NodeFinished>() {
            let right = ctx
                .world
                .get::<Research>()
                .rights
                .rows
                .get(&(e.nation, e.tech));
            rows[e.nation as usize]
                .completed
                .push(json!({"tech":e.tech,"turn":ctx.turn()-1,
                "holder":right.map(|r|giver(r.holder)),"kept":right.map(|r|r.kept)}));
        } else if let Some(e) = event.downcast_ref::<FacilityClosed>() {
            if let Some(n) = at(e.facility) {
                rows[n].closed += 1;
            }
        } else if let Some(e) = event.downcast_ref::<FacilityBankrupt>() {
            if let Some(n) = at(e.facility) {
                rows[n].bankrupt += 1;
            }
        } else if let Some(e) = event.downcast_ref::<MethodChanged>() {
            if let Some(n) = at(e.facility) {
                rows[n].changed += 1;
            }
        } else if let Some(e) = event.downcast_ref::<RightSold>() {
            rows[e.nation as usize].sold.push(e.tech);
        } else if let Some(e) = event.downcast_ref::<PatentKept>() {
            rows[e.nation as usize].kept.push(e.tech);
        }
    }
    // Foundings through all systems, including a newly used slot on the old table.
    active.resize(sites.count(), false);
    for (f, open) in active.iter_mut().enumerate() {
        let now = sites.level[f] > 0;
        if now && !*open {
            if let Some(n) = at(f as i32) {
                rows[n].founded += 1;
            }
        }
        *open = now;
    }
}

// Necessity counters reset in Finance after Markets has counted the first week.
// Closing minus opening plus the pre-reset posting gives exactly 52 weekly flows.
fn necessities(ctx: &SimContext, place: &Places, rows: &mut [Year], sign: i64) {
    let people = ctx.world.get::<HouseholdState>();
    for (node, &n) in place.nation.iter().enumerate() {
        if let Some(n) = n {
            rows[n].met += sign * people.necessity_met[node];
            rows[n].wanted += sign * people.necessity_wanted[node];
        }
    }
}

fn production(
    ctx: &SimContext,
    place: &Places,
    rows: &mut [Year],
    year: i32,
) -> Result<(), Box<dyn Error>> {
    let period = ctx
        .world
        .production_evidence()
        .yearly
        .back()
        .filter(|p| p.year == year && p.complete())
        .ok_or("no complete production evidence for the closing year")?;
    for (&(node, _, good, class), total) in &period.totals {
        let Some(n) = place.at(node) else { continue };
        if good < 0 {
            continue;
        }
        let key = &ctx.services.database.goods[good as usize].base_key;
        let Some(m) = rows[n].machines.get_mut(key) else {
            continue;
        };
        if class == ProductionClass::FacilityOutput as u8 {
            m.produced += total.quantity;
        }
        if class == ProductionClass::PurchasedAid as u8 {
            m.purchased_aid += total.quantity;
            m.aid_cost += total.local_value;
        }
        if class == ProductionClass::StoredAid as u8 {
            m.stored_aid += total.quantity;
        }
    }
    Ok(())
}

fn pieces(ctx: &SimContext, row: &mut Year, holder: Holder) {
    for (good, units, price) in kept_pieces(&ctx.world, holder) {
        let key = &ctx.services.database.goods[good as usize].base_key;
        let item = row.pieces.entry(key.clone()).or_default();
        item[0] += i128::from(units);
        item[1] += i128::from(units) * i128::from(price);
    }
}

fn year_end(ctx: &SimContext, place: &Places, rows: &mut [Year]) {
    let nodes = ctx.services.get::<NodeTable>();
    let people = ctx.world.get::<HouseholdState>();
    let markets = ctx.world.get::<MarketStore>();
    let db = &ctx.services.database;
    necessities(ctx, place, rows, 1);
    for (n, row) in rows.iter_mut().enumerate() {
        for (good, _) in (2..=db.last_era()).filter_map(|age| db.machine_need(age)) {
            row.machines
                .entry(db.good(good).base_key.clone())
                .or_default();
        }
        pieces(ctx, row, Holder::Crown(n as i32));
        pieces(ctx, row, Holder::State(n as i32));
    }
    for (node, &n) in place.nation.iter().enumerate() {
        let Some(n) = n else { continue };
        let row = &mut rows[n];
        row.people += people.population[node];
        pieces(ctx, row, Holder::Households(node as i32));
        pieces(ctx, row, Holder::Noble(node as i32));
        if nodes.level_of(node as i32) == fes_data::WorldLevel::City {
            row.city_people += people.population[node];
        }
        if nodes.level_of(node as i32) == fes_data::WorldLevel::Village {
            row.village_people += people.population[node];
        }
        let start = markets.market_cell_start[node] as usize;
        for c in start..start + markets.market_cell_count[node] as usize {
            let name = &db.goods[markets.cell_good[c] as usize].base_key;
            if name.starts_with("aether_") || name == "hand_tools" {
                *row.stock.entry(name.clone()).or_default() += i64::from(markets.shelf_units(c));
            }
            if let Some(m) = row.machines.get_mut(name) {
                m.stock += i64::from(markets.shelf_units(c));
            }
        }
    }
}

fn giver(g: Giver) -> String {
    match g {
        Giver::Group(id) => format!("group_{id}"),
        Giver::State => "state".into(),
    }
}

fn tech_rows(ctx: &SimContext, nation: i32) -> Vec<Value> {
    let research = ctx.world.get::<Research>();
    ctx.services.database.techs().iter().enumerate().map(|(i,t)|{
        let id=i as u8;
        let bar=research.tree.bar(nation,id);
        let right=research.rights.rows.get(&(nation,id));
        let contributors:BTreeMap<_,_>=bar.givers.iter().map(|(&g,&p)|(giver(g),p)).collect();
        json!({"tech":id,"era":t.era,"trade":ctx.services.database.categories[t.trade as usize].key,
            "finished_turn":bar.finished,"points":bar.points,"of":t.points,"givers":contributors,
            "holder":right.map(|r|giver(r.holder)),"kept":right.map(|r|r.kept),"until":right.map(|r|r.until)})
    }).collect()
}

fn return_rows(ctx: &SimContext, nation: i32, returns: &Returns) -> Vec<Value> {
    let rights = &ctx.world.get::<Research>().rights.rows;
    returns
        .iter()
        .filter(|((n, _, _), _)| *n == nation)
        .map(|(&(_, tech, g), r)| {
            let current = rights
                .get(&(nation, tech))
                .is_some_and(|right| right.holder == g);
            let account = match g {
                Giver::State => Account::BankReserve(nation),
                Giver::Group(i) => Account::Group(i),
            };
            json!({"tech":tech,"giver":giver(g),"direct_pay":r.direct_pay,"royalties":r.royalties,
        "entry_fees":r.fees,"current_holder":current,"coins":account.spendable(&ctx.world)})
        })
        .collect()
}

fn write_year(
    ctx: &SimContext,
    place: &Places,
    rows: &[Year],
    returns: &Returns,
    year: i32,
    max_coin_gap: &[i64],
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let money = ctx.world.get::<CurrencyState>();
    let books = &ctx.world.get::<Research>().rights.books;
    let totals = by_method(ctx);
    let indices = annual_indices(ctx, year);
    let mut slots = vec![0; place.count];
    for &node in &ctx.world.get::<FacilityTable>().node {
        if let Some(n) = place.at(node) {
            slots[n] += 1;
        }
    }
    for (n, row) in rows.iter().enumerate() {
        let nation = n as i32;
        let capital = banks.nation_node(nodes, nation);
        let currency = nodes.continent[capital as usize] as usize;
        let active = totals[n].iter().map(|r| r.workshops).sum::<i64>();
        let output = totals[n].iter().map(|r| r.output).sum::<i128>();
        let curve:Vec<_>=totals[n].iter().enumerate().map(|(i,r)|json!({"method":i+1,"workshops":r.workshops,
          "workshops_permille":r.workshops*1000/active.max(1),"output_permille":r.output*1000/output.max(1)})).collect();
        let book = books.of(year - 1, Purse::Nation(nation));
        let machines:BTreeMap<_,_>=row.machines.iter().map(|(k,m)|(k,json!({
            "made":m.produced,"bought":m.bought,"paid":m.cost,"wished":m.wished,"stock":m.stock,
            "bought_as_aid":m.purchased_aid,"aid_price_total":m.aid_cost,"stored_aid":m.stored_aid
        }))).collect();
        let issued = money.coin_supply[currency];
        let pieces: BTreeMap<_, _> = row
            .pieces
            .iter()
            .map(|(k, v)| (k, json!({"units":v[0],"market_value":v[1]})))
            .collect();
        let line = json!({
            "year":year,"closing_turn":ctx.turn(),"nation":n,"nation_count":place.count,"name":nodes.name_of(capital),"currency":currency,
            "curve":curve,"completed":row.completed,"techs":tech_rows(ctx,nation),"contributors":return_rows(ctx,nation,returns),
            "sold":row.sold,"kept":row.kept,"node_pay":row.node_pay,"quality_pay":row.quality_pay,
            "royalties":{"got":book.got,"paid":book.paid},
            "settled":{"got":row.received,"paid":row.paid,"exchange_fees":row.exchange_fees},
            "machines":machines,"stock":row.stock,"consumer_index":indices.get(&Scope::Nation(capital)),
            "world_index":indices.get(&Scope::World),"index_scale":10_000,"necessary_met":row.met,"necessary_wanted":row.wanted,
            "village_population":row.village_people,"city_population":row.city_people,"population":row.people,"treasure":pieces,
            "closed":row.closed,"bankrupt":row.bankrupt,"founded":row.founded,"changed":row.changed,
            "active":active,"rows":slots[n],"world_rows":ctx.world.get::<FacilityTable>().count(),
            "issued":issued,"coins_delta":continent_money(&ctx.world,nodes,currency)-issued,
            "max_abs_weekly_coin_gap":max_coin_gap[currency],
        });
        writeln!(out, "{line}")?;
    }
    Ok(())
}

fn era(
    data: &str,
    years: i32,
    span: EraSpan,
    seed: u64,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    if years <= 0 || years > i32::MAX / WEEKS_PER_YEAR {
        return Err("years must fit a positive number of weeks".into());
    }
    let paused = SimulationBuilder::from_data_in(&FileDataSource::new(data.into()), span, seed)?
        .pause_before_prehistory()?;
    let ctx = paused.context();
    let place = Places::new(ctx);
    let sites = ctx.world.get::<FacilityTable>();
    let mut active = (0..sites.count()).map(|f| sites.level[f] > 0).collect();
    let mut returns = Returns::new();
    let mut rows: Vec<_> = (0..place.count).map(|_| Year::default()).collect();
    let mut gaps = vec![0; ctx.world.get::<CurrencyState>().continent_count()];
    let last = years * WEEKS_PER_YEAR;
    // The free map already runs 26 weeks before arrival. Count them in calendar year one.
    let mut week = |sim: &mut Simulation| -> Result<(), Box<dyn Error>> {
        if sim.turn() >= last {
            return Err("prehistory exceeds the requested reporting period".into());
        }
        if sim.turn() % WEEKS_PER_YEAR == 0 {
            rows.fill_with(Year::default);
            gaps.fill(0);
            necessities(sim.context(), &place, &mut rows, -1);
        }
        for posting in sim.observe_era_week()? {
            post(&place, sim.context(), &mut rows, &mut returns, posting);
        }
        let ctx = sim.context();
        workshop_events(ctx, &place, &mut rows, &mut active);
        let nodes = ctx.services.get::<NodeTable>();
        for (c, &issued) in ctx
            .world
            .get::<CurrencyState>()
            .coin_supply
            .iter()
            .enumerate()
        {
            let gap = continent_money(&ctx.world, nodes, c) - issued;
            gaps[c] = gaps[c].max(gap.abs());
        }
        if sim.turn() % WEEKS_PER_YEAR == 0 {
            let year = sim.turn() / WEEKS_PER_YEAR;
            year_end(ctx, &place, &mut rows);
            production(ctx, &place, &mut rows, year)?;
            write_year(ctx, &place, &rows, &returns, year, &gaps, out)?;
            out.flush()?;
        }
        Ok(())
    };
    let mut sim = paused
        .warm_up_with(&mut |s| week(s).map_err(|e| fes_sim::SimError::Invalid(e.to_string())))?
        .arrive()?;
    while sim.turn() < last {
        week(&mut sim)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_a_week_preserves_the_world() {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/free");
        let span = EraSpan { start: 1, last: 4 };
        let build = || {
            SimulationBuilder::from_data_in(&FileDataSource::new(data.into()), span, 1)
                .unwrap()
                .build()
                .unwrap()
        };
        let mut plain = build();
        let mut watched = build();
        plain.advance_week().unwrap();
        let places = Places::new(watched.context());
        let mut rows: Vec<_> = (0..places.count).map(|_| Year::default()).collect();
        let mut returns = Returns::new();
        for posting in watched.observe_era_week().unwrap() {
            post(&places, watched.context(), &mut rows, &mut returns, posting);
        }
        year_end(watched.context(), &places, &mut rows);
        let mut out = Vec::new();
        write_year(
            watched.context(),
            &places,
            &rows,
            &returns,
            1,
            &vec![0; watched.world().get::<CurrencyState>().continent_count()],
            &mut out,
        )
        .unwrap();
        assert_eq!(out.iter().filter(|&&b| b == b'\n').count(), places.count);
        assert!(places.count > 0 && rows.iter().any(|r| r.wanted > 0));
        assert!(plain.save() == watched.save());
        let ctx = watched.context();
        let markets = ctx.world.get::<MarketStore>();
        let physical: i64 = markets
            .titled_lots()
            .filter(|(c, _)| {
                let good = markets.cell_good[*c] as usize;
                places.cells[*c].is_some()
                    && ctx.services.database.goods[good].base_key == "hand_tools"
            })
            .map(|(_, lot)| i64::from(lot.units))
            .sum();
        assert!(physical > 0, "exercise the titled stock");
        assert_eq!(
            rows.iter()
                .map(|r| r.stock.get("hand_tools").copied().unwrap_or_default())
                .sum::<i64>(),
            physical
        );
    }

    #[test]
    fn a_foreign_payment_keeps_both_currencies_and_the_entry_fee_separate() {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/free");
        let start = SimulationBuilder::from_data_in(
            &FileDataSource::new(data.into()),
            EraSpan { start: 1, last: 2 },
            1,
        )
        .unwrap()
        .pause_before_prehistory()
        .unwrap();
        let ctx = start.context();
        let place = Places::new(ctx);
        let mut rows = [Year::default(), Year::default()];
        let mut returns = Returns::new();
        let holder = Giver::Group(2);
        for posting in [
            EraPosting::Research {
                nation: 1,
                giver: holder,
                aim: Aim::Node(0),
                paid: 14,
            },
            EraPosting::Royalty {
                home: 0,
                nation: 1,
                tech: 0,
                holder,
                paid: 11,
                received: 17,
                exchange_fee: 2,
            },
            EraPosting::EntryFee {
                nation: 1,
                tech: 0,
                holder,
                received: 5,
            },
        ] {
            post(&place, ctx, &mut rows, &mut returns, posting);
        }
        assert_eq!(
            (rows[0].paid, rows[0].exchange_fees, rows[1].received),
            (11, 2, 17)
        );
        let r = &returns[&(1, 0, holder)];
        assert_eq!((r.direct_pay, r.royalties, r.fees), (14, 17, 5));
    }

    #[test]
    #[ignore = "requires an approved two-year small-world run"]
    fn two_complete_years_print_two_rows_for_each_nation() {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/free");
        let mut out = Vec::new();
        let span = EraSpan { start: 1, last: 2 };
        era(data, 2, span, 1, &mut out).unwrap();
        let mut rows = std::collections::BTreeMap::<i64, Vec<i64>>::new();
        let row_count = out.iter().filter(|&&b| b == b'\n').count() / 2;
        for line in std::str::from_utf8(&out).unwrap().lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let nation = row["nation"].as_i64().unwrap();
            rows.entry(nation)
                .or_default()
                .push(row["year"].as_i64().unwrap());
            assert_eq!(row["curve"].as_array().unwrap().len(), 2);
            assert_eq!(
                row["closing_turn"],
                row["year"].as_i64().unwrap() * i64::from(WEEKS_PER_YEAR)
            );
            assert_eq!(row["coins_delta"], 0);
            assert_eq!(row["max_abs_weekly_coin_gap"], 0);
            assert_eq!(row["nation_count"].as_u64(), Some(row_count as u64));
            assert_eq!(row["royalties"]["got"], row["settled"]["got"]);
            assert_eq!(row["royalties"]["paid"], row["settled"]["paid"]);
        }
        assert!(!rows.is_empty());
        assert!(rows.values().all(|years| years == &[1, 2]));
    }
}

//! Annual mining, mint, trade, treasure and smith accounts. Amounts are in the continent's
//! own coin. The weeks before the player arrives count toward year 0.
//!
//! ```text
//! cargo run --release --example metals_report -- --data ../data/fullscale --seeds 1,2,3 --years 30
//! ```
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::{BankState, FacilityTable, FinanceState, IncomeTaxState, PurseState};
use fes_sim::economy::coinage::{Coinage, CoinageRules};
use fes_sim::economy::metals_math::weekly_cap;
use fes_sim::economy::mining_rights::mined_metal;
use fes_sim::economy::mining_rights::MiningRights;
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::production_accounts::ProductionClass;
use fes_sim::stats::Account;
use fes_sim::views::{metals, MetalsView};
use fes_sim::world::{NodeBanks, NodeSpecialties, NodeTable};
use fes_sim::{SimError, Simulation, SimulationBuilder};
use std::collections::BTreeMap;
use std::path::PathBuf;

const WEEKS_PER_YEAR: i32 = 52;
const METALS: [&str; 2] = ["solith", "argen"];
const PIECES: [&str; 2] = ["solith_jewellery", "argen_plate"];
const GRADES: usize = QualityGrade::COUNT;

struct Args {
    data: PathBuf,
    seeds: Vec<u64>,
    years: i32,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        data: PathBuf::from("../data/fullscale"),
        seeds: vec![1, 2, 3],
        years: 30,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--data" => args.data = PathBuf::from(value),
            "--seeds" => {
                args.seeds = value
                    .split(',')
                    .map(|s| s.trim().parse().map_err(|_| format!("bad seed {s}")))
                    .collect::<Result<_, _>>()?;
            }
            "--years" => args.years = value.parse().map_err(|_| format!("bad years {value}"))?,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(args)
}

/// The base index of a good of the catalogue, or `None` when the era does not know it.
fn base_of(sim: &Simulation, key: &str) -> Option<i32> {
    let db = &sim.context().services.database;
    db.try_get_good(key, QualityGrade::Mid)
        .map(GoodId::base_index)
}

/// Which of `keys` a good is, whatever its grade.
fn position_of(bases: [Option<i32>; 2], good: i32) -> Option<usize> {
    let base = (good >= 0).then(|| GoodId(good).base_index())?;
    bases.iter().position(|&known| known == Some(base))
}

fn joined(values: &[i64]) -> String {
    let text: Vec<String> = values.iter().map(i64::to_string).collect();
    text.join("/")
}

/// One continent at the end of one year.
#[derive(Default, Clone)]
struct ContinentRow {
    year: i32,
    coin_supply: i64,
    path_target: i64,
    price_index: i64,
    average_price: [i64; 2],
    dug: [[i64; GRADES]; 2],
    raw_bought: [i64; 2],
    pieces_bought: [i64; 2],
}

/// One nation at the end of one year.
#[derive(Default, Clone)]
struct NationRow {
    year: i32,
    nation: usize,
    bullion_value: i64,
    wallet: i64,
    excess: i64,
    dug: [[i64; GRADES]; 2],
    pieces_melted: [i64; 2],
    quota: [i64; 2],
    /// Units the crown and the mint bought, by metal and grade.
    bought: [[i64; GRADES]; 2],
    spent_on_metal: i64,
    mint_gain: i64,
    mines_profit: i64,
    weeks: MineWeeks,
}

/// Weeks of a nation's mines: those that dug all they might, and all in which they might dig.
#[derive(Default, Clone, Copy)]
struct MineWeeks {
    full: i64,
    all: i64,
}

/// Mining sites and the mines on them at world start, per (continent, nation; -1 outside any).
type Sites = BTreeMap<(i32, i32), [(usize, usize); 2]>;

#[derive(Default)]
struct Recorder {
    sites: Sites,
    views: Vec<MetalsView>,
    melted: BTreeMap<i32, [i64; 2]>,
    smiths: Vec<Smiths>,
    listed: Vec<[[i64; 2]; 3]>,
    initial_works: usize,
    works_seen: usize,
    era: u8,
    continents: Vec<Vec<ContinentRow>>,
    nations: Vec<NationRow>,
    /// Per continent and metal: the sum and the number of the year's weekly mid-grade quotes.
    quotes: Vec<[(i64, i64); 2]>,
    /// Per nation, the metal it bought this year.
    bought: BTreeMap<i32, [[i64; GRADES]; 2]>,
    /// Per nation, this year's mine-weeks.
    weeks: BTreeMap<usize, MineWeeks>,
}

impl Recorder {
    fn set_up(&mut self, sim: &Simulation) {
        let count = sim.world().get::<CurrencyState>().continent_count();
        self.continents = vec![Vec::new(); count];
        self.quotes = vec![[(0, 0); 2]; count];
        self.sites = read_sites(sim);
        self.era = sim.context().services.database.era();
        self.initial_works = works(sim);
        self.works_seen = self.initial_works;
    }

    fn week(&mut self, sim: &mut Simulation) -> Result<(), SimError> {
        let before = sim.world().get::<MiningRights>().clone();
        let report = sim.step()?;
        self.read_mine_weeks(&before, sim.world().get::<MiningRights>(), report.turn);
        self.works_seen = self.works_seen.max(works(sim));
        self.read_quotes(sim);
        self.read_purchases(sim, report.turn)?;
        if report.turn % WEEKS_PER_YEAR == WEEKS_PER_YEAR - 1 {
            self.close_year(sim, report.turn / WEEKS_PER_YEAR);
        }
        Ok(())
    }

    fn read_mine_weeks(&mut self, before: &MiningRights, now: &MiningRights, turn: i32) {
        let week = turn % WEEKS_PER_YEAR;
        // The last week's step closes the year.
        let year = if week == WEEKS_PER_YEAR - 1 {
            &now.dug_last_year
        } else {
            &now.dug
        };
        for (row, &dug) in year.iter().enumerate() {
            let allowance = weekly_cap(
                now.share[row],
                i64::from(now.share_weeks[row]),
                i64::from(week - now.share_from_week[row]),
            );
            if allowance == 0 {
                continue;
            }
            let was = before.row(now.facility[row] as usize);
            let was = was.map_or(0, |r| before.dug[r]);
            let weeks = self.weeks.entry(now.nation[row] as usize).or_default();
            weeks.full += i64::from(dug - was >= allowance);
            weeks.all += 1;
        }
    }

    fn read_quotes(&mut self, sim: &Simulation) {
        let nodes = sim.context().services.get::<NodeTable>();
        let markets = sim.world().get::<MarketStore>();
        for (metal, key) in METALS.iter().enumerate() {
            let Some(base) = base_of(sim, key) else {
                continue;
            };
            let good = GoodId::from(base, QualityGrade::Mid).0;
            let cells = (0..markets.market_count())
                .filter_map(|market| Some((market, markets.try_find_cell(market, good)?)));
            for (market, cell) in cells {
                let quote = &mut self.quotes[nodes.continent[market] as usize][metal];
                quote.0 += i64::from(markets.price[cell]);
                quote.1 += 1;
            }
        }
    }

    /// The journal of a quarter is whole only once it has closed.
    fn read_purchases(&mut self, sim: &Simulation, turn: i32) -> Result<(), SimError> {
        let Some(period) = sim.world().journal_archive.read_period(turn)? else {
            return Ok(());
        };
        let bases = METALS.map(|key| base_of(sim, key));
        let pieces = PIECES.map(|key| base_of(sim, key));
        for sale in period.journal.goods() {
            if let (Account::BankReserve(n), Some(m)) = (sale.buyer, position_of(pieces, sale.good))
            {
                self.melted.entry(n).or_default()[m] += sale.qty;
            }
            let metal = position_of(bases, sale.good);
            if let (Account::BankReserve(nation), Some(metal)) = (sale.buyer, metal) {
                let grade = GoodId(sale.good).grade() as usize;
                self.bought.entry(nation).or_default()[metal][grade] += sale.qty;
            }
        }
        Ok(())
    }

    fn close_year(&mut self, sim: &Simulation, year: i32) {
        let world = sim.world();
        let currency = world.get::<CurrencyState>();
        let coinage = world.get::<Coinage>();
        let finance = world.get::<FinanceState>();
        let production = read_production(sim, year);
        self.smiths.push(production.smiths);
        let mut listed = [[0; 2]; 3];
        let markets = world.get::<MarketStore>();
        for (cell, lot) in markets.titled_lots() {
            let good = markets.cell_good[cell];
            let kind = match lot.owner {
                Account::Households(_) => 0,
                Account::Noble(_) => 1,
                Account::BankReserve(_) if fes_sim::economy::treasure::is_piece(world, good) => 2,
                _ => continue,
            };
            if let Some((metal, _)) = fes_sim::economy::treasure::metal_content(world, good) {
                listed[kind][metal] += i64::from(lot.units);
            }
        }
        self.listed.push(listed);
        let view = metals(sim.context());
        let services = &sim.context().services;
        let bought = read_bought(sim, year);
        for (c, rows) in self.continents.iter_mut().enumerate() {
            let quotes = std::mem::take(&mut self.quotes[c]);
            rows.push(ContinentRow {
                year,
                coin_supply: currency.coin_supply[c],
                path_target: coinage.path_target[c],
                price_index: finance.published_price_index[c],
                average_price: quotes.map(|(sum, count)| sum / count.max(1)),
                dug: production.continents[c],
                raw_bought: bought[c][0],
                pieces_bought: bought[c][1],
            });
        }
        let purses = world.get::<PurseState>();
        let par = CoinageRules::of(&sim.context().services.database.config).par;
        let rights = world.get::<MiningRights>();
        let metal_bought = std::mem::take(&mut self.bought);
        let weeks = std::mem::take(&mut self.weeks);
        let (books, facilities) = (world.get::<IncomeTaxState>(), world.get::<FacilityTable>());
        for nation in 0..purses.nation_count {
            self.nations.push(NationRow {
                year,
                nation,
                bullion_value: coinage.bullion_value(nation, par),
                wallet: world.get::<BankState>().reserve[nation],
                excess: state_excess(
                    world,
                    services.get::<NodeTable>(),
                    services.get::<NodeBanks>(),
                    &services.database.config,
                    nation as i32,
                ),
                dug: production.nations[nation],
                pieces_melted: self.melted.remove(&(nation as i32)).unwrap_or_default(),
                quota: view.nations[nation].quota,
                bought: metal_bought
                    .get(&(nation as i32))
                    .copied()
                    .unwrap_or_default(),
                spent_on_metal: view.nations[nation].spent_on_metal,
                mint_gain: view.nations[nation].mint_gain,
                mines_profit: (0..rights.facility.len())
                    .filter(|&row| rights.nation[row] as usize == nation)
                    .map(|row| rights.facility[row] as usize)
                    .map(|f| books.facility_profit(f, facilities.cash[f]))
                    .sum(),
                weeks: weeks.get(&nation).copied().unwrap_or_default(),
            });
        }
        self.views.push(view);
    }
}

fn works(sim: &Simulation) -> usize {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| {
            facilities.level[f] > 0
                && db.facilities[facilities.def_index[f] as usize].key == "transmutation_works"
        })
        .count()
}

fn read_sites(sim: &Simulation) -> Sites {
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    let banks = services.get::<NodeBanks>();
    let specialties = services.get::<NodeSpecialties>();
    let facilities = sim.world().get::<FacilityTable>();
    let mut sites = Sites::new();
    for (metal, key) in METALS.iter().enumerate() {
        let Some(base) = base_of(sim, key) else {
            continue;
        };
        let mine = format!("{key}_mine");
        for node in 0..nodes.count() as i32 {
            if !specialties.is_specialty(node, base) {
                continue;
            }
            let place = (nodes.continent[node as usize], banks.nation_of(nodes, node));
            let row = &mut sites.entry(place).or_default()[metal];
            row.0 += 1;
            row.1 += (0..facilities.count())
                .filter(|&f| facilities.node[f] == node)
                .filter(|&f| {
                    services.database.facilities[facilities.def_index[f] as usize].key == mine
                })
                .count();
        }
    }
    sites
}

#[derive(Default)]
struct Smiths {
    used: [i64; 2],
    pieces: [i64; 2],
}

struct Production {
    continents: Vec<[[i64; GRADES]; 2]>,
    nations: Vec<[[i64; GRADES]; 2]>,
    smiths: Smiths,
}

fn read_production(sim: &Simulation, year: i32) -> Production {
    let services = &sim.context().services;
    let nodes = services.get::<NodeTable>();
    let banks = services.get::<NodeBanks>();
    let db = &services.database;
    let mut production = Production {
        continents: vec![[[0; GRADES]; 2]; nodes.continent_count() as usize],
        nations: vec![[[0; GRADES]; 2]; banks.nation_count(nodes) as usize],
        smiths: Smiths::default(),
    };
    let period = sim
        .world()
        .production_evidence()
        .yearly
        .back()
        .expect("closed production year");
    assert_eq!(period.year, year + 1);
    let bases = METALS.map(|key| base_of(sim, key));
    let pieces = PIECES.map(|key| base_of(sim, key));
    for (&(node, def, good, class), row) in &period.totals {
        if def < 0 || good < 0 {
            continue;
        }
        let made = class == ProductionClass::FacilityListOutput as u8;
        let smith = matches!(
            db.facilities[def as usize].key.as_str(),
            "goldsmith" | "silversmith"
        );
        if let Some(m) =
            position_of(bases, good).filter(|&m| made && mined_metal(db, def) == Some(m))
        {
            let grade = GoodId(good).grade() as usize;
            production.continents[nodes.continent[node as usize] as usize][m][grade] +=
                row.quantity;
            if let Ok(n) = usize::try_from(banks.nation_of(nodes, node)) {
                production.nations[n][m][grade] += row.quantity;
            }
        }
        if made {
            if let Some(m) = position_of(pieces, good).filter(|_| smith) {
                production.smiths.pieces[m] += row.quantity;
            }
        } else if smith
            && (class == ProductionClass::PurchasedInput as u8
                || class == ProductionClass::StoredInput as u8)
        {
            if let Some(m) = position_of(bases, good) {
                production.smiths.used[m] += row.quantity;
            }
        }
    }
    production
}

/// Per continent, what its households received in the year: raw metal, then pieces, by metal.
fn read_bought(sim: &Simulation, year: i32) -> Vec<[[i64; 2]; 2]> {
    let nodes = sim.context().services.get::<NodeTable>();
    let mut bought = vec![[[0; 2]; 2]; nodes.continent_count() as usize];
    let evidence = sim.world().price_evidence();
    let Some(period) = evidence.yearly.back().filter(|p| p.year == year + 1) else {
        return bought;
    };
    for (kind, keys) in [METALS, PIECES].into_iter().enumerate() {
        let bases = keys.map(|key| base_of(sim, key));
        for (&(resident, _, good), units) in &period.deliveries {
            if let Some(metal) = position_of(bases, good) {
                bought[nodes.continent[resident as usize] as usize][kind][metal] += units;
            }
        }
    }
    bought
}

fn run_seed(source: &FileDataSource, seed: u64, years: i32) -> Result<Recorder, String> {
    let db = GameDatabase::load(source).map_err(|e| format!("{e:?}"))?;
    let map = MapDef::load(source).map_err(|e| format!("{e:?}"))?;
    let mut recorder = Recorder::default();
    let mut sim = SimulationBuilder::new(db, map, seed)
        .with_default_modules()
        .and_then(SimulationBuilder::pause_before_prehistory)
        .and_then(|paused| {
            paused.warm_up_with(&mut |sim| {
                if recorder.continents.is_empty() {
                    recorder.set_up(sim);
                }
                recorder.week(sim)
            })
        })
        .and_then(|warmed| warmed.arrive())
        .map_err(|e| format!("{e:?}"))?;
    if recorder.continents.is_empty() {
        recorder.set_up(&sim);
    }
    while sim.turn() < years * WEEKS_PER_YEAR {
        recorder.week(&mut sim).map_err(|e| format!("{e:?}"))?;
    }
    Ok(recorder)
}

fn print_sites(seed: u64, sites: &Sites) {
    println!("## seed {seed}, sites and the mines on them at world start");
    println!("| continent | nation | solith sites | mines | argen sites | mines |");
    println!("|{}", "---|".repeat(6));
    for ((continent, nation), [solith, argen]) in sites {
        println!(
            "| {continent} | {nation} | {} | {} | {} | {} |",
            solith.0, solith.1, argen.0, argen.1
        );
    }
    println!();
}

fn print_continents(seed: u64, tables: &[Vec<ContinentRow>]) {
    for (continent, rows) in tables.iter().enumerate() {
        println!("## seed {seed}, continent {continent} (amounts in its own coin)");
        let fall = rows
            .windows(4)
            .find(|w| w.windows(2).all(|p| p[1].price_index < p[0].price_index));
        println!(
            "First three annual price declines (first to third): {}\n",
            fall.map_or_else(
                || "none".into(),
                |w| format!("{} to {}", w[1].year, w[3].year)
            )
        );
        println!("| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |");
        println!("|{}", "---|".repeat(12));
        for r in rows {
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                r.year,
                r.coin_supply,
                r.path_target,
                r.price_index * 1000 / 65536,
                r.average_price[0],
                r.average_price[1],
                joined(&r.dug[0]),
                joined(&r.dug[1]),
                r.raw_bought[0],
                r.raw_bought[1],
                r.pieces_bought[0],
                r.pieces_bought[1],
            );
        }
        println!();
    }
}

fn print_nations(seed: u64, rows: &[NationRow]) {
    println!("## seed {seed}, nations at the year's end");
    println!("| year | nation | bullion value | wallet | excess | solith dug | argen dug | solith quota | argen quota | solith acquired incl. pre-emption (low/mid/high/best) | argen acquired | pieces melted (jewellery/plate) | spent on metal | mint gain | mines' profit | mine-weeks at the allowance |");
    println!("|{}", "---|".repeat(16));
    for r in rows {
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}/{} |",
            r.year,
            r.nation,
            r.bullion_value,
            r.wallet,
            r.excess,
            joined(&r.dug[0]),
            joined(&r.dug[1]),
            r.quota[0],
            r.quota[1],
            joined(&r.bought[0]),
            joined(&r.bought[1]),
            joined(&r.pieces_melted),
            r.spent_on_metal,
            r.mint_gain,
            r.mines_profit,
            r.weeks.full,
            r.weeks.all,
        );
    }
    println!();
}

fn average(sum: i64, weeks: i32) -> String {
    if weeks == 0 {
        "none".into()
    } else {
        format!("{:.2}", sum as f64 / f64::from(weeks))
    }
}

#[test]
fn missing_quotes_are_not_zero_prices() {
    assert_eq!(average(0, 0), "none");
    assert_eq!(average(11, 2), "5.50");
}

fn print_accounts(seed: u64, r: &Recorder) {
    println!(
        "## seed {seed}, era {}, transmutation works at start {}, peak {}, increase in open works observed {}\n",
        r.era,
        r.initial_works,
        r.works_seen,
        r.works_seen > r.initial_works
    );
    println!("Pairs are solith/argen. Fine amounts are in thousandths.\n");
    println!("| year | smith raw units used | jewellery/plate made |");
    println!("|---|---|---|");
    for (y, s) in r.smiths.iter().enumerate() {
        println!("| {y} | {} | {} |", joined(&s.used), joined(&s.pieces));
    }
    println!(
        "\n| year | continent | capital average | par | brought in (fine) | taken out (fine) |"
    );
    println!("|{}", "---|".repeat(6));
    for (y, v) in r.views.iter().enumerate() {
        for c in &v.continents {
            let prices = [0, 1].map(|m| average(c.price_sum[m], c.price_weeks[m]));
            println!(
                "| {y} | {} | {} | {} | {} | {} |",
                c.continent,
                prices.join("/"),
                joined(&c.par),
                joined(&c.brought_in),
                joined(&c.taken_out)
            );
        }
    }
    println!("\n| year | nation | quota changes since year 0 | opening fine | preempted fine | bought fine | melted fine | sold fine | struck fine | bullion units | listed bullion units at close | carry fine |");
    println!("|{}", "---|".repeat(12));
    let mut changes = BTreeMap::new();
    for (y, v) in r.views.iter().enumerate() {
        for n in &v.nations {
            let count = changes.entry(n.nation).or_insert([0i64; 2]);
            if y > 0 {
                let prev = &r.views[y - 1].nations[n.nation as usize];
                count[0] += i64::from(prev.quota[0] != n.quota[0]);
                count[1] += i64::from(prev.quota[1] != n.quota[1]);
            }
            println!(
                "| {y} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                n.nation,
                joined(count),
                joined(&n.opening),
                joined(&n.preempted),
                joined(&n.bought),
                joined(&n.melted),
                joined(&n.sold),
                joined(&n.struck),
                joined(&n.bullion),
                joined(&n.offered),
                joined(&n.carry)
            );
        }
    }
    print_treasure(r);
    print_world(r);
}

fn print_treasure(r: &Recorder) {
    println!(
        "\n| year | nation | holder | metal | units | annual change in units | fine | wealth |"
    );
    println!("|{}", "---|".repeat(8));
    let holders = ["households", "nobles", "crown", "state"];
    let mut last = BTreeMap::new();
    for (y, v) in r.views.iter().enumerate() {
        let mut stocks = BTreeMap::new();
        for t in &v.treasure {
            stocks.insert(
                (t.nation, t.holder_kind, t.metal),
                (t.units, t.fine, t.wealth),
            );
        }
        for &key in last.keys() {
            stocks.entry(key).or_default();
        }
        last = stocks
            .into_iter()
            .map(|(key, (units, fine, wealth))| {
                let (nation, kind, metal) = key;
                let old = last.get(&key).copied().unwrap_or(0i64);
                let change = if y == 0 {
                    "none".into()
                } else {
                    (units - old).to_string()
                };
                println!(
                    "| {y} | {nation} | {} | {} | {units} | {change} | {fine} | {wealth} |",
                    holders[kind as usize], METALS[metal as usize]
                );
                (key, units)
            })
            .collect();
    }
    println!("\n| year | household treasure listed at close | nobles | crown |");
    println!("|---|---|---|---|");
    for (y, stocks) in r.listed.iter().enumerate() {
        println!(
            "| {y} | {} | {} | {} |",
            joined(&stocks[0]),
            joined(&stocks[1]),
            joined(&stocks[2])
        );
    }
}
fn print_world(r: &Recorder) {
    println!("\nWorld balance since start (fine)\n");
    println!("| year | metal | start | dug | made | working loss | melt loss | other out | struck | outside coins | residual |");
    println!("|{}", "---|".repeat(11));
    for (y, v) in r.views.iter().enumerate() {
        for w in &v.world {
            let residual = w.start + w.dug + w.made
                - w.working_loss
                - w.melt_loss
                - w.other_out
                - w.struck
                - w.outside_coins;
            println!(
                "| {y} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {residual} |",
                METALS[w.metal as usize],
                w.start,
                w.dug,
                w.made,
                w.working_loss,
                w.melt_loss,
                w.other_out,
                w.struck,
                w.outside_coins
            );
        }
    }
    println!();
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("metals_report: {e}");
            std::process::exit(2);
        }
    };
    let source = FileDataSource::new(args.data.clone());
    for &seed in &args.seeds {
        match run_seed(&source, seed, args.years) {
            Ok(recorder) => {
                print_sites(seed, &recorder.sites);
                print_continents(seed, &recorder.continents);
                print_nations(seed, &recorder.nations);
                print_accounts(seed, &recorder);
            }
            Err(e) => {
                eprintln!("metals_report: seed {seed}: {e}");
                std::process::exit(1);
            }
        }
    }
}

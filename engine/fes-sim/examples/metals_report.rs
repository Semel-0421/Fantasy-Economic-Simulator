//! Plan 4m measurement report (4m Task 0): where metal comes from and where it goes, read from
//! existing state only. Per seed it prints the mining sites with the mines that stand on them at
//! world start, then per continent and year the coin supply, the path target, the price index, the
//! year's average price of mid-grade solith and argen over the continent's markets, the units dug
//! by grade (low/mid/high/best) and the raw metal and pieces households bought, then per nation and
//! year the value of its bullion, its wallet, quotas, the metal it bought by grade, what it paid
//! for it, the mint's gain, what its mines earned and the mine-weeks that dug the whole allowance,
//! at the year's end. Amounts are in the continent's
//! own coin. The weeks before the player arrives count toward year 0.
//!
//! ```text
//! cargo run --release --example metals_report -- --data ../data/fullscale --seeds 1,2,3 --years 30
//! ```
use fes_core::{GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::agents::{BankState, FacilityTable, FinanceState, IncomeTaxState, PurseState};
use fes_sim::economy::coinage::{Coinage, CoinageRules};
use fes_sim::economy::metals_math::weekly_cap;
use fes_sim::economy::mining_rights::MiningRights;
use fes_sim::economy::{CurrencyState, MarketStore};
use fes_sim::stats::production_accounts::ProductionClass;
use fes_sim::stats::Account;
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
    price_index_permille: i64,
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
    }

    fn week(&mut self, sim: &mut Simulation) -> Result<(), SimError> {
        let before = sim.world().get::<MiningRights>().clone();
        let report = sim.step()?;
        self.read_mine_weeks(&before, sim.world().get::<MiningRights>(), report.turn);
        self.read_quotes(sim);
        self.read_purchases(sim, report.turn)?;
        if report.turn % WEEKS_PER_YEAR == WEEKS_PER_YEAR - 1 {
            self.close_year(sim, report.turn / WEEKS_PER_YEAR);
        }
        Ok(())
    }

    fn read_mine_weeks(&mut self, before: &MiningRights, now: &MiningRights, turn: i32) {
        let week = turn % WEEKS_PER_YEAR;
        for row in 0..now.facility.len() {
            let allowance = weekly_cap(
                now.share[row],
                i64::from(now.share_weeks[row]),
                i64::from(week - now.share_from_week[row]),
            );
            if allowance == 0 {
                continue;
            }
            // The year's count starts at zero in its first week.
            let was = before.row(now.facility[row] as usize);
            let was = was.filter(|_| week > 0).map_or(0, |r| before.dug[r]);
            let weeks = self.weeks.entry(now.nation[row] as usize).or_default();
            weeks.full += i64::from(now.dug[row] - was >= allowance);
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
        for sale in period.journal.goods() {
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
        let dug = read_dug(sim, year);
        let bought = read_bought(sim, year);
        for (c, rows) in self.continents.iter_mut().enumerate() {
            let quotes = std::mem::take(&mut self.quotes[c]);
            rows.push(ContinentRow {
                year,
                coin_supply: currency.coin_supply[c],
                path_target: coinage.path_target[c],
                price_index_permille: finance.published_price_index[c] * 1000 / 65536,
                average_price: quotes.map(|(sum, count)| sum / count.max(1)),
                dug: dug[c],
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
                quota: [0, 1].map(|metal| rights.quota[MiningRights::key(nation, metal)]),
                bought: metal_bought
                    .get(&(nation as i32))
                    .copied()
                    .unwrap_or_default(),
                spent_on_metal: coinage.spent_on_metal[nation],
                mint_gain: coinage.mint_gain[nation],
                mines_profit: (0..rights.facility.len())
                    .filter(|&row| rights.nation[row] as usize == nation)
                    .map(|row| rights.facility[row] as usize)
                    .map(|f| books.facility_profit(f, facilities.cash[f]))
                    .sum(),
                weeks: weeks.get(&nation).copied().unwrap_or_default(),
            });
        }
    }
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

/// Units each continent's facilities made of each metal in the year, by grade.
fn read_dug(sim: &Simulation, year: i32) -> Vec<[[i64; GRADES]; 2]> {
    let nodes = sim.context().services.get::<NodeTable>();
    let mut dug = vec![[[0; GRADES]; 2]; nodes.continent_count() as usize];
    let evidence = sim.world().production_evidence();
    let Some(period) = evidence.yearly.back().filter(|p| p.year == year + 1) else {
        return dug;
    };
    let bases = METALS.map(|key| base_of(sim, key));
    for (&(node, _, good, class), row) in &period.totals {
        let made = class == ProductionClass::FacilityListOutput as u8;
        if let Some(metal) = position_of(bases, good).filter(|_| made) {
            let continent = nodes.continent[node as usize] as usize;
            dug[continent][metal][GoodId(good).grade() as usize] += row.quantity;
        }
    }
    dug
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
        println!("| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |");
        println!("|{}", "---|".repeat(12));
        for r in rows {
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                r.year,
                r.coin_supply,
                r.path_target,
                r.price_index_permille,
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
    println!("| year | nation | bullion value | wallet | solith quota | argen quota | solith bought (low/mid/high/best) | argen bought | spent on metal | mint gain | mines' profit | mine-weeks at the allowance |");
    println!("|{}", "---|".repeat(12));
    for r in rows {
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}/{} |",
            r.year,
            r.nation,
            r.bullion_value,
            r.wallet,
            r.quota[0],
            r.quota[1],
            joined(&r.bought[0]),
            joined(&r.bought[1]),
            r.spent_on_metal,
            r.mint_gain,
            r.mines_profit,
            r.weeks.full,
            r.weeks.all,
        );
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
            }
            Err(e) => {
                eprintln!("metals_report: seed {seed}: {e}");
                std::process::exit(1);
            }
        }
    }
}

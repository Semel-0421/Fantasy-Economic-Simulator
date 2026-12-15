use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::price_rules::PriceRules;

fn f(v: fes_core::Fx) -> f64 {
    v.raw() as f64 / 65_536.0
}

const WEEKS: usize = 52;

struct Crop {
    name: &'static str,
    elasticity: f64,
    choke: f64,
    start: usize,  // first harvest week (0 = first week of the year)
    length: usize, // harvest weeks; 52 = flat
    loss: f64,     // weekly loss of stock above cover
    cover: f64,    // weeks of anchor demand safe from loss
}

#[derive(Default, Debug)]
struct Year {
    min: f64,
    max: f64,
    at_harvest_end: f64,
    before_harvest: f64,
    revenue: f64,
    sold: f64,
    unmet: f64,
    lost: f64,
    empty_weeks: usize,
}

// Harvest shape: a triangle over the window (thin start, peak, thin end), total = `annual`.
fn profile(c: &Crop, annual: f64) -> Vec<f64> {
    let mut p = vec![0.0; WEEKS];
    if c.length >= WEEKS {
        return vec![annual / WEEKS as f64; WEEKS];
    }
    let mid = (c.length as f64 - 1.0) / 2.0;
    let mut sum = 0.0;
    for i in 0..c.length {
        let w = 1.0 + mid - (i as f64 - mid).abs();
        p[(c.start + i) % WEEKS] = w;
        sum += w;
    }
    p.iter().map(|w| w * annual / sum).collect()
}

fn run(rules: &PriceRules, c: &Crop, annual: f64, max_cheap: f64, pressure: f64) -> Year {
    let supply = profile(c, annual);
    let (mut ratio, mut stock) = (1.0_f64, 0.0_f64);
    let mut y = Year::default();
    for year in 0..40 {
        y = Year { min: f64::MAX, ..Year::default() };
        for (w, s) in supply.iter().enumerate() {
            let demand = if ratio < c.choke { ratio.powf(-c.elasticity).min(max_cheap) } else { 0.0 };
            let offered = stock + s;
            let sold = demand.min(offered);
            let p = {
                let eff = s + pressure * stock;
                let t = demand + eff;
                if t == 0.0 { 0.0 } else { (demand - eff) / t }
            };
            let step = (rules.adjust * p).clamp(-rules.max_step, rules.max_step);
            y.revenue += ratio * sold;
            y.sold += sold;
            y.unmet += demand - sold;
            y.empty_weeks += usize::from(sold < demand * 0.999);
            stock = offered - sold;
            let spoil = (stock - c.cover).max(0.0) * c.loss;
            stock -= spoil;
            y.lost += spoil;
            ratio += ratio * step + rules.anchor * (1.0 - ratio);
            y.min = y.min.min(ratio);
            y.max = y.max.max(ratio);
            if c.length < WEEKS {
                if w == (c.start + c.length - 1) % WEEKS { y.at_harvest_end = ratio }
                if w == (c.start + WEEKS - 1) % WEEKS { y.before_harvest = ratio }
            }
        }
        let _ = year;
    }
    y
}

fn main() {
    let data = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    let db = GameDatabase::load_at_era(&FileDataSource::new(data), 4).unwrap();
    let c = &db.config;
    let rules = PriceRules::from_config(c);
    let u = f(c.facility_unaided_output);
    let max_cheap = f(c.max_cheap_demand);
    let (en, el, choke) = (f(c.necessity_elasticity), f(c.luxury_elasticity), f(c.necessity_choke));
    println!("adjust {} max_step {} anchor {} stock_pressure {} max_cheap {max_cheap} u {u:.3}",
        rules.adjust, rules.max_step, rules.anchor, rules.stock_pressure);
    let crops = [
        Crop { name: "grain", elasticity: en, choke, start: 26, length: 6, loss: 0.003, cover: 8.0 },
        Crop { name: "produce", elasticity: en, choke, start: 22, length: 16, loss: 0.05, cover: 2.0 },
        Crop { name: "specialty", elasticity: el, choke, start: 40, length: 3, loss: 0.001, cover: 8.0 },
    ];
    for crop in &crops {
        println!("== {} (e {:.1}, harvest {} weeks, loss {}/week above {} weeks)", crop.name, crop.elasticity, crop.length, crop.loss, crop.cover);
        let flat = Crop { length: WEEKS, loss: 0.0, ..Crop { name: "", elasticity: crop.elasticity, choke: crop.choke, start: 0, length: 0, loss: 0.0, cover: 0.0 } };
        for (label, pressure) in [("stock pressure as shipped", rules.stock_pressure), ("no stock pressure", 0.0), ("stock pressure 0.05", 0.05)] {
            println!(" -- {label}");
            for mult in [1.0, 1.15, 1.0 / u, 1.15 / u] {
                let annual = WEEKS as f64 * mult;
                let y = run(&rules, crop, annual, max_cheap, pressure);
                let fl = run(&rules, &flat, annual, max_cheap, pressure);
                println!("  supply x{mult:.3}: price min {:.3} max {:.3} | after harvest {:.3}, before next {:.3} | revenue {:.2} (flat {:.2}) sold {:.1} unmet {:.1} lost {:.1} short weeks {}",
                    y.min, y.max, y.at_harvest_end, y.before_harvest, y.revenue, fl.revenue, y.sold, y.unmet, y.lost, y.empty_weeks);
            }
        }
    }
}

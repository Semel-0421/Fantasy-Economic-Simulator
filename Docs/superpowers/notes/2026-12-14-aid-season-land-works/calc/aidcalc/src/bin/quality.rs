use fes_data::{database::GameDatabase, FileDataSource};
use fes_forecast::price_rules::{floor_ratio, PriceRules};

fn f(v: fes_core::Fx) -> f64 {
    v.raw() as f64 / 65_536.0
}

struct Curve {
    lux: f64,
    en: f64,
    el: f64,
    choke: f64,
}
impl Curve {
    fn at(&self, r: f64) -> f64 {
        let n = if r >= self.choke { 0.0 } else { r.powf(-self.en) };
        (1.0 - self.lux) * n + self.lux * r.powf(-self.el)
    }
}

fn resting(rules: &PriceRules, c: &Curve, d0: f64, s: f64) -> f64 {
    let floor = floor_ratio(rules);
    if d0 <= s {
        let (mut lo, mut hi) = (1e-6, 1.0);
        for _ in 0..80 {
            let m = (lo + hi) / 2.0;
            if d0 * c.at(m) > s { lo = m } else { hi = m }
        }
        return hi.max(floor);
    }
    let res = |r: f64| {
        let d = d0 * c.at(r);
        let p = if d + s == 0.0 { 0.0 } else { (d - s) / (d + s) };
        let step = (rules.adjust * p).clamp(-rules.max_step, rules.max_step);
        r * (rules.anchor - step) - rules.anchor
    };
    let top = c.choke * 0.999_999;
    if res(top) < 0.0 {
        return c.choke;
    }
    let (mut lo, mut hi) = (1.0, top);
    for _ in 0..80 {
        let m = (lo + hi) / 2.0;
        if res(m) < 0.0 { lo = m } else { hi = m }
    }
    hi
}

fn main() {
    let data = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    let db = GameDatabase::load_at_era(&FileDataSource::new(data), 4).unwrap();
    let c = &db.config;
    let rules = PriceRules::from_config(c);
    let u = f(c.facility_unaided_output);
    let (en, el, choke) = (f(c.necessity_elasticity), f(c.luxury_elasticity), f(c.necessity_choke));
    let lux: Vec<f64> = c.grade_luxury_share.iter().map(|v| f(*v)).collect();
    let classes = [
        ("food", c.food_grade_price.map(f), c.food_grade_demand.map(f)),
        ("non-food", c.grade_price_multiplier.map(f), [1.0; 4]),
    ];
    println!("u {u:.4} en {en} el {el} choke {choke} lux {lux:?} floor {:.4}", floor_ratio(&rules));
    for (name, price, demand) in classes {
        println!("== {name}: price {price:?} demand {demand:?}");
        for x0 in [1.0, 1.0 / u] {
            let base: Vec<f64> = demand.iter().map(|d| d / x0).collect();
            let run = |supply: &[f64], show: bool| -> f64 {
                let mut total = 0.0;
                for g in 0..4 {
                    let cv = Curve { lux: lux[g], en, el, choke };
                    let r = resting(&rules, &cv, demand[g], supply[g]);
                    let sold = supply[g].min(demand[g] * cv.at(r));
                    if show { print!(" g{g}: r {r:.3} rev {:.4};", price[g] * r * sold) }
                    total += price[g] * r * sold;
                }
                total
            };
            print!("  x0 {x0:.3} none:");
            let none = run(&base, true);
            println!(" total {none:.4}");
            let out: Vec<f64> = base.iter().map(|s| s / u).collect();
            print!("    output-type:");
            let a = run(&out, true);
            println!(" => {:.4}", a / none);
            // per-grade output-type factors
            for g in 0..4 {
                let cv = Curve { lux: lux[g], en, el, choke };
                let r0 = resting(&rules, &cv, demand[g], base[g]);
                let r1 = resting(&rules, &cv, demand[g], out[g]);
                let s0 = base[g].min(demand[g] * cv.at(r0));
                let s1 = out[g].min(demand[g] * cv.at(r1));
                println!("      grade {g}: price {:.4} revenue {:.4}", r1 / r0, r1 * s1 / (r0 * s0));
            }
            let anchor_value = |s: &[f64]| (0..4).map(|g| price[g] * s[g]).sum::<f64>();
            let shift = |q: f64| -> Vec<f64> {
                let mut s = base.clone();
                for g in 0..3 {
                    s[g] -= q * base[g];
                    s[g + 1] += q * base[g];
                }
                s
            };
            let gain1 = anchor_value(&shift(1.0)) / anchor_value(&base);
            let q_eq = (1.0 / u - 1.0) / (gain1 - 1.0);
            println!("    q with the same private gain as output-type: {q_eq:.3}");
            for q in [0.2, 0.5, q_eq.min(1.0)] {
                let s = shift(q);
                print!("    quality q {q:.3} (private {:.3}):", anchor_value(&s) / anchor_value(&base));
                let b = run(&s, true);
                println!(" => {:.4}", b / none);
            }
        }
    }
}

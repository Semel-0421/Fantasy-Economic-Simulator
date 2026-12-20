//! Latest closed year and the counters needed to close the next one.
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::coinage::Coinage;
use crate::economy::mining_rights::mined_metal;
use crate::economy::treasure::{is_piece, metal_content};
use crate::stats::production_accounts::ProductionClass;
use crate::views::{current_metals, current_supply, ContinentCoinage, MetalsView, NationMetals};
use crate::world::{NodeBanks, NodeTable};
use crate::SimContext;
use std::collections::BTreeMap;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct MetalYears {
    pub(crate) preempted: BTreeMap<usize, [i64; 2]>,
    pub(crate) baseline: Vec<NationMetals>,
    pub(crate) published: MetalsView,
    pub(crate) supply: Vec<ContinentCoinage>,
}

fn valid_publication(v: &MetalsView) -> bool {
    v.nations.iter().all(|n| {
        n.bullion_target >= 0
            && n.spent_on_metal >= 0
            && n.minted_coins >= 0
            && n.mint_gain >= 0
            && n.rights.iter().all(|&r| r >= 0)
            && n.carry.iter().all(|&x| (0..1000).contains(&x))
            && [
                n.quota,
                n.dug,
                n.dug_fine,
                n.preempted,
                n.released,
                n.bought,
                n.melted,
                n.sold,
                n.struck,
                n.opening,
                n.bullion,
                n.offered,
            ]
            .into_iter()
            .flatten()
            .all(|x| x >= 0)
    }) && v.continents.iter().all(|c| {
        c.price_weeks.iter().all(|&w| w >= 0)
            && [c.price_sum, c.par, c.brought_in, c.taken_out]
                .into_iter()
                .flatten()
                .all(|x| x >= 0)
    }) && v
        .treasure
        .iter()
        .all(|t| t.units >= 0 && t.fine >= 0 && t.wealth >= 0)
        && v.world.iter().all(|w| {
            [
                w.start,
                w.outside_coins,
                w.dug,
                w.made,
                w.working_loss,
                w.melt_loss,
                w.other_out,
                w.struck,
            ]
            .into_iter()
            .all(|x| x >= 0)
        })
}

impl MetalYears {
    pub(crate) fn valid_for(&self, world: &crate::WorldState) -> bool {
        let Some(c) = world.try_get::<Coinage>() else {
            return self == &Self::default();
        };
        let nations = c.nation_count();
        let continents = c.path_target.len();
        if self
            .preempted
            .iter()
            .any(|(&n, p)| n >= nations || (0..2).any(|m| !(0..=c.bought[m][n]).contains(&p[m])))
        {
            return false;
        }
        if self.supply.is_empty() {
            return self.baseline.is_empty() && self.published == MetalsView::default();
        }
        let v = &self.published;
        valid_publication(v)
            && self.supply.len() == continents
            && v.continents.len() == continents
            && v.nations.len() == nations
            && self.baseline.len() == nations
            && v.world.len() == 2
            && v.world
                .iter()
                .enumerate()
                .all(|(m, r)| r.metal as usize == m)
            && v.treasure.iter().all(|r| {
                r.nation >= -1 && r.nation < nations as i32 && r.metal < 2 && r.holder_kind < 3
            })
            && self.supply.iter().enumerate().all(|(i, r)| {
                r.continent == i as i32
                    && v.continents[i].continent == r.continent
                    && r.path_target >= 0
                    && r.coin_supply >= 0
                    && r.gap >= 0
                    && r.issued.iter().all(|x| x.coins >= 0 && x.fineness >= 0)
                    && r.path_target.checked_sub(r.coin_supply) == Some(r.gap)
                    && r.issued.iter().map(|x| i128::from(x.coins)).sum::<i128>()
                        == i128::from(r.coin_supply)
            })
            && self.baseline.iter().enumerate().all(|(n, r)| {
                r.nation == n as i32
                    && v.nations[n].nation == r.nation
                    && (r.continent as usize) < continents
                    && v.nations[n].continent == r.continent
                    && r.spent_on_metal >= 0
                    && r.minted_coins >= 0
                    && (0..2).all(|m| {
                        (0..=c.bought[m][n]).contains(&r.bought[m])
                            && (0..=c.melted[m][n]).contains(&r.melted[m])
                            && (0..=c.sold[m][n] * 1000).contains(&r.sold[m])
                            && (0..=c.struck[m][n] * 1000).contains(&r.struck[m])
                            && (0..=crate::economy::coinage::METAL_LIMIT).contains(&r.bullion[m])
                            && (0..=crate::economy::coinage::METAL_LIMIT).contains(&r.offered[m])
                            && (0..1000).contains(&r.carry[m])
                    })
            })
    }
}

pub fn close_metal_year(ctx: &mut SimContext) {
    if ctx.clock().week() != WEEKS_PER_YEAR - 1 || ctx.world.try_get::<Coinage>().is_none() {
        return;
    }
    let mut published = current_metals(ctx);
    let supply = current_supply(ctx);
    let baseline = published.nations.clone();
    let previous = &ctx.world.metal_years;
    for (n, row) in published.nations.iter_mut().enumerate() {
        row.preempted = previous.preempted.get(&n).copied().unwrap_or_default();
        if let Some(last) = previous.baseline.get(n) {
            // Struck metal is cumulative. Spending and gain reset at week zero.
            row.minted_coins -= last.minted_coins;
            for m in 0..2 {
                row.opening[m] = 1000 * (last.bullion[m] + last.offered[m]) + last.carry[m];
                row.bought[m] -= last.bought[m];
                row.melted[m] -= last.melted[m];
                row.sold[m] -= last.sold[m];
                row.struck[m] -= last.struck[m];
            }
        }
        for m in 0..2 {
            row.bought[m] -= row.preempted[m];
        }
    }
    add_metal_evidence(ctx, &mut published);
    ctx.world.metal_years = MetalYears {
        baseline,
        published,
        supply,
        preempted: Default::default(),
    };
}

pub(crate) fn add_metal_evidence(ctx: &SimContext, published: &mut MetalsView) {
    let year = ctx.clock().year() + 1;
    shipments(ctx, year, published);
    let evidence = &ctx.world.production_evidence;
    if let Some(closed) = evidence.yearly.back().filter(|o| o.year == year) {
        production(ctx, closed, published);
    } else {
        for period in evidence
            .quarters
            .iter()
            .chain([&evidence.current])
            .filter(|o| o.year == year)
        {
            production(ctx, period, published);
        }
    }
}

fn production(
    ctx: &SimContext,
    output: &crate::stats::production_accounts::ProductionPeriod,
    published: &mut MetalsView,
) {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let db = &ctx.services.database;
    for (&(node, industry, good, class), total) in &output.totals {
        if industry < 0 || good < 0 || is_piece(&ctx.world, good) {
            continue;
        }
        let Some((m, fine)) = metal_content(&ctx.world, good) else {
            continue;
        };
        let Some(row) = published
            .nations
            .get_mut(banks.nation_of(nodes, node) as usize)
        else {
            continue;
        };
        let amount = total.quantity * fine;
        if class == ProductionClass::ConsignedOutput as u8 {
            row.released[m] += amount;
        } else if class == ProductionClass::FacilityListOutput as u8
            && (industry as usize) < db.facilities.len()
            && mined_metal(db, industry) == Some(m)
        {
            row.dug_fine[m] += amount;
        }
    }
}

fn shipments(ctx: &SimContext, year: i32, published: &mut MetalsView) {
    let nodes = ctx.services.get::<NodeTable>();
    let channels = [
        &ctx.world.freight_evidence,
        &ctx.world.merchant_freight,
        &ctx.world.venture_freight,
    ];
    for data in channels
        .into_iter()
        .flat_map(|e| (1..=4).filter_map(move |q| e.quarter(year, q)))
    {
        for (&(from, to, good), &units) in &data.delivered {
            if from < 0 {
                continue;
            }
            let (a, b) = (nodes.continent[from as usize], nodes.continent[to as usize]);
            if a == b {
                continue;
            }
            if let Some((m, fine)) = metal_content(&ctx.world, good) {
                published.continents[a as usize].taken_out[m] += units * fine;
                published.continents[b as usize].brought_in[m] += units * fine;
            }
        }
    }
}

#[test]
fn annual_metal_evidence_separates_output_consignments_and_border_crossings() {
    use crate::economy::metal_purchases::metal_goods;
    use crate::stats::production_accounts::{ProductionPeriod, ProductionTotals};
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let db = &ctx.services.database;
    let goods = metal_goods(db);
    let (&item, _) = goods
        .iter()
        .find(|(_, g)| g.metal == 0 && g.grade == 1000)
        .unwrap();
    let mine = (0..db.facilities.len() as i32)
        .find(|&i| mined_metal(db, i) == Some(0))
        .unwrap();
    let nodes = ctx.services.get::<NodeTable>();
    let from = nodes.level_start(fes_core::WorldLevel::Nation);
    let to = nodes
        .continent
        .iter()
        .position(|&c| c != nodes.continent[from as usize])
        .unwrap() as i32;
    let mut period = ProductionPeriod {
        year: 1,
        ..Default::default()
    };
    for (class, quantity) in [
        (ProductionClass::FacilityListOutput, 7),
        (ProductionClass::ConsignedOutput, 3),
    ] {
        period.totals.insert(
            (from, mine, item, class as u8),
            ProductionTotals {
                quantity,
                ..Default::default()
            },
        );
    }
    ctx.world
        .production_evidence
        .quarters
        .push_back(period.clone());
    ctx.world.production_evidence.current = period.clone();
    ctx.world.freight_evidence.record(0, from, to, item, 2);
    ctx.world.merchant_freight.record(17, from, to, item, 1);
    ctx.world.venture_freight.record(51, to, from, item, 4);
    ctx.world.freight_evidence.record(0, from, from, item, 10);
    let live = crate::views::metals(ctx);
    assert_eq!(live.nations[0].dug_fine[0], 14000);
    assert_eq!(live.nations[0].released[0], 6000);
    assert_eq!(live.continents[0].taken_out[0], 3000);
    assert_eq!(live.continents[0].brought_in[0], 4000);
    ctx.world.production_evidence.yearly.push_back(period);
    ctx.world.get_mut::<crate::SimClock>().turn = 51;
    close_metal_year(ctx);
    let v = &ctx.world.metal_years.published;
    assert_eq!(
        (v.nations[0].dug_fine[0], v.nations[0].released[0]),
        (7000, 3000)
    );
    assert_eq!(
        (v.continents[0].taken_out[0], v.continents[1].brought_in[0]),
        (3000, 3000)
    );
    assert_eq!(
        (v.continents[1].taken_out[0], v.continents[0].brought_in[0]),
        (4000, 4000)
    );
    assert!(ctx.world.metal_years.valid_for(&ctx.world));
    ctx.world.metal_years.supply[0].gap += 1;
    assert!(!ctx.world.metal_years.valid_for(&ctx.world));
}

#[test]
fn negative_published_amounts_are_invalid() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    ctx.world.get_mut::<crate::SimClock>().turn = 51;
    close_metal_year(ctx);
    let mut years = std::mem::take(&mut ctx.world.metal_years);
    assert!(years.valid_for(&ctx.world));
    for corrupt in [
        |v: &mut MetalsView| v.nations[0].spent_on_metal = -1,
        |v: &mut MetalsView| v.nations[0].mint_gain = -1,
        |v: &mut MetalsView| v.nations[0].minted_coins = -1,
        |v: &mut MetalsView| v.nations[0].bought[0] = -1,
        |v: &mut MetalsView| v.continents[0].brought_in[0] = -1,
        |v: &mut MetalsView| v.world[0].dug = -1,
    ] {
        let good = years.published.clone();
        corrupt(&mut years.published);
        assert!(!years.valid_for(&ctx.world));
        years.published = good;
    }
}

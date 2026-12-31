//! Research as known to the owner, using the home nation of the company.
use crate::agents::eras::base_output;
use crate::agents::private_banks::postal::nation_at;
use crate::agents::research::{prospects, Aim, Giver, QualityLevels, Research, Right};
use crate::agents::{FacilityTable, GroupTable, PlayerState};
use crate::commands::facility::player_company;
use crate::world::{NodeBanks, NodeTable};
use crate::SimContext;
use fes_data::research::TechId;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ResearchView {
    pub nation: i32,
    pub techs: Vec<TechLine>,
    pub levels: Vec<LevelLine>,
    pub houses: Vec<HouseLine>,
    pub nations: Vec<NationQuality>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TechLine {
    pub tech: TechId,
    pub era: u8,
    pub trade: i32,
    pub before: Vec<TechId>,
    pub open: bool,
    pub finished: i32,
    pub points: i64,
    pub of: i64,
    pub givers: Vec<(Giver, i64)>,
    pub right: Option<Right>,
    pub opens: Vec<i32>,
    pub worth_a_year: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LevelLine {
    pub trade: i32,
    pub permille: i64,
    pub best: i32,
    pub limit: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HouseLine {
    pub slot: u8,
    pub node: i32,
    pub level: i32,
    pub aim: Option<Aim>,
    pub years: u8,
    pub paid_weeks: i32,
    pub given: i64,
    pub unpaid: i32,
    pub idle_since: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NationQuality {
    pub nation: i32,
    pub trade: i32,
    pub permille: i64,
}

fn by_trade(ctx: &SimContext, quality: &QualityLevels) -> Vec<NationQuality> {
    let db = &ctx.services.database;
    let t = ctx.world.get::<FacilityTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let nodes = ctx.services.get::<NodeTable>();
    let mut sums = BTreeMap::new();
    for f in (0..t.count()).filter(|&f| t.level[f] > 0) {
        let nation = banks.nation_of(nodes, t.node[f]);
        let Some(trade) = db.trade(&db.facilities[t.def_index[f] as usize]) else {
            continue;
        };
        let output = i128::from(base_output(db, t, f));
        if nation < 0 || output <= 0 {
            continue;
        }
        let (total, value) = sums.entry((nation, trade)).or_insert((0i128, 0i128));
        *total += output;
        *value += output * i128::from(quality.permille(t.group[f], trade));
    }
    sums.into_iter()
        .map(|((nation, trade), (total, value))| NationQuality {
            nation,
            trade,
            permille: (value / total) as i64,
        })
        .collect()
}

fn projects(research: &Research, group: i32) -> Vec<HouseLine> {
    research
        .houses
        .rows
        .iter()
        .filter(|((g, _), _)| *g == group)
        .map(|(&(_, slot), house)| {
            let work = house.project.as_ref();
            HouseLine {
                slot,
                node: house.node,
                level: house.level,
                aim: work.map(|p| p.aim),
                years: work.map_or(0, |p| p.years),
                paid_weeks: work.map_or(0, |p| p.paid_weeks),
                given: work.map_or(0, |p| p.given),
                unpaid: work.map_or(0, |p| p.unpaid),
                idle_since: house.idle_since,
            }
        })
        .collect()
}

fn techs(ctx: &SimContext, research: &Research, group: i32, nation: i32) -> Vec<TechLine> {
    if !(0..research.tree.nations()).contains(&nation) {
        return Vec::new();
    }
    let db = &ctx.services.database;
    let gains = prospects(&ctx.world, &ctx.services, group, nation);
    db.techs()
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let tech = index as TechId;
            let bar = research.tree.bar(nation, tech);
            let opens = db
                .facilities
                .iter()
                .filter(|def| db.method_of(def, tech).is_some())
                .map(|def| def.index)
                .collect();
            TechLine {
                tech,
                era: node.era,
                trade: node.trade,
                before: node.before.clone(),
                open: research.tree.open(db, nation, tech),
                finished: bar.finished,
                points: bar.points,
                of: node.points,
                givers: bar.givers.iter().map(|(&g, &n)| (g, n)).collect(),
                right: research.rights.rows.get(&(nation, tech)).cloned(),
                opens,
                worth_a_year: gains[index],
            }
        })
        .collect()
}

pub fn research_view(ctx: &SimContext) -> ResearchView {
    let db = &ctx.services.database;
    let research = ctx.world.get::<Research>();
    let groups = ctx.world.get::<GroupTable>();
    let group = player_company(groups);
    let node = if group >= 0 {
        groups.node[group as usize]
    } else {
        ctx.world.get::<PlayerState>().node
    };
    let nation = nation_at(&ctx.world, node);
    let quality = &research.quality;
    let levels = quality
        .best
        .iter()
        .enumerate()
        .map(|(i, &best)| {
            let trade = i as i32;
            LevelLine {
                trade,
                best,
                permille: quality.permille(group, trade),
                limit: QualityLevels::limit(db, &research.tree, nation, trade),
            }
        })
        .collect();
    ResearchView {
        nation,
        techs: techs(ctx, research, group, nation),
        levels,
        houses: projects(research, group),
        nations: by_trade(ctx, quality),
    }
}

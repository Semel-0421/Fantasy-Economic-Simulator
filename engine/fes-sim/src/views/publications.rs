//! The web reader sees contacted issuers and only the claims printed in accessible editions.
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::share_capital::{quarterly_share_changes, ShareChangeRecord};
use crate::agents::{FacilityTable, GroupTable, PlayerState};
use crate::stats::aggregate::IntragroupReconciliation;
use crate::stats::disclosure::Statement;
use crate::stats::news::{ArticleKind, Paper};
use crate::stats::statement_history::statement_for_contact;
use crate::world::NodeTable;
use crate::SimContext;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CompanyFilingView<'a> {
    pub group: usize,
    pub owned: bool,
    pub can_adjust: bool,
    pub quarterly: Option<&'a Statement>,
    pub annual: Option<&'a Statement>,
    pub quarterly_inventory: Option<Vec<InventoryFilingRow>>,
    pub quarterly_inventory_losses: Option<Vec<InventoryLossFilingRow>>,
    pub quarterly_intragroup_reconciliation: Option<IntragroupReconciliation>,
    /// The changes of the group's share counts in the quarter filed (K11).
    pub quarterly_share_changes: Option<Vec<ShareChangeRecord>>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InventoryFilingRow {
    pub continent: i32,
    pub known_units: i64,
    pub unknown_units: i64,
    pub group_cost: String,
    pub internal_margin: String,
    pub evidenced_sale_units: i64,
    pub evidenced_cost_of_sales: String,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InventoryLossFilingRow {
    pub continent: i32,
    pub known_units: i64,
    pub unknown_units: i64,
    pub group_cost: String,
}

fn quarter_end(statement: &Statement) -> Option<i32> {
    use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
    if statement.year < 1 || !(1..=4).contains(&statement.quarter) {
        return None;
    }
    (statement.year - 1)
        .checked_mul(WEEKS_PER_YEAR)?
        .checked_add(i32::from(statement.quarter) * WEEKS_PER_QUARTER - 1)
}

fn quarterly_inventory(
    ctx: &SimContext,
    group: usize,
    turn: i32,
) -> Option<Vec<InventoryFilingRow>> {
    let notes = ctx.world.inventory_notes.get(&turn)?;
    let rows = notes.get(&(group as i32)).map_or(&[][..], Vec::as_slice);
    Some(
        rows.iter()
            .map(|row| InventoryFilingRow {
                continent: row.continent,
                known_units: row.inventory.known_units,
                unknown_units: row.inventory.unknown_units,
                group_cost: row.inventory.group_cost.to_string(),
                internal_margin: (row.inventory.legal_cost - row.inventory.group_cost).to_string(),
                evidenced_sale_units: row.evidenced_sale_units,
                evidenced_cost_of_sales: row.evidenced_cost_of_sales.to_string(),
            })
            .collect(),
    )
}

fn quarterly_inventory_losses(
    ctx: &SimContext,
    group: usize,
    turn: i32,
) -> Option<Vec<InventoryLossFilingRow>> {
    let quarter = ctx.world.loss_evidence.carrying.quarters.get(&turn)?;
    if !quarter.complete() {
        return None;
    }
    let mut totals = BTreeMap::<_, (i64, i64, i128)>::new();
    for (key, row) in quarter.for_group(group as i32) {
        let (known, unknown, cost) = totals.entry(key.currency).or_default();
        *known += row.known_units;
        *unknown += row.unknown_units;
        *cost += row.group_cost;
    }
    Some(
        totals
            .into_iter()
            .map(
                |(continent, (known_units, unknown_units, cost))| InventoryLossFilingRow {
                    continent,
                    known_units,
                    unknown_units,
                    group_cost: cost.to_string(),
                },
            )
            .collect(),
    )
}

pub fn company_filings(ctx: &SimContext) -> Vec<CompanyFilingView<'_>> {
    let groups = ctx.world.get::<GroupTable>();
    crate::stats::disclosure::contacted_groups(ctx)
        .into_iter()
        .enumerate()
        .filter(|(_, contacted)| *contacted)
        .filter_map(|(group, _)| {
            let owned = groups.is_player[group] != 0;
            let quarterly = statement_for_contact(ctx, group, false);
            let annual = statement_for_contact(ctx, group, true);
            let quarter_turn = quarterly.and_then(quarter_end);

            (owned || quarterly.is_some() || annual.is_some()).then_some(CompanyFilingView {
                group,
                owned,
                can_adjust: owned && ctx.services.database.config.statistics_fraud_enabled,
                quarterly,
                annual,
                quarterly_inventory: quarter_turn
                    .and_then(|turn| quarterly_inventory(ctx, group, turn)),
                quarterly_inventory_losses: quarter_turn
                    .and_then(|turn| quarterly_inventory_losses(ctx, group, turn)),
                quarterly_intragroup_reconciliation: quarter_turn
                    .and_then(|turn| ctx.world.journal_archive.reconciliation(turn, group)),
                quarterly_share_changes: quarter_turn
                    .map(|turn| quarterly_share_changes(&ctx.world, group as i32, turn)),
            })
        })
        .collect()
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PrintedArticle {
    pub subject: Option<i32>,
    pub kind: ArticleKind,
    pub tone: &'static str,
    pub nation: Option<i32>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NewspaperView {
    pub continent: i32,
    pub paper: Paper,
    pub turn: i32,
    pub articles: Vec<PrintedArticle>,
}

pub fn newspapers(ctx: &SimContext) -> Vec<NewspaperView> {
    let player = ctx.world.get::<PlayerState>();
    let facilities = ctx.world.get::<FacilityTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let mut local = std::collections::BTreeSet::new();
    if !player.is_travelling() {
        local.extend(nodes.continent.get(player.node as usize).copied());
    }
    for f in 0..facilities.count() {
        if facilities.owner[f] == OWNER_PLAYER && facilities.level[f] > 0 {
            local.extend(nodes.continent.get(facilities.node[f] as usize).copied());
        }
    }
    ctx.world
        .newspapers
        .issues
        .iter()
        .filter(|((continent, _), _)| local.contains(continent))
        .map(|(&(continent, paper), issue)| NewspaperView {
            continent,
            paper,
            turn: issue.turn,
            articles: issue
                .articles
                .iter()
                .map(|a| PrintedArticle {
                    subject: a.subject,
                    kind: a.kind,
                    tone: match a.sentiment.cmp(&0) {
                        std::cmp::Ordering::Less => "negative",
                        std::cmp::Ordering::Equal => "neutral",
                        std::cmp::Ordering::Greater => "positive",
                    },
                    nation: a.nation,
                })
                .collect(),
        })
        .collect()
}

/// Until the first close the office shows the opening economy.
pub fn coinage(ctx: &SimContext) -> super::CoinageView {
    let years = &ctx.world.metal_years;
    if years.supply.is_empty() {
        super::coinage::publication(super::current_supply(ctx), &metals(ctx).nations)
    } else {
        super::coinage::publication(years.supply.clone(), &years.published.nations)
    }
}

/// Each nation's fiscal figures of the last close, and what its accounts hold now (spec A10).
pub fn fiscal(ctx: &SimContext) -> super::FiscalView {
    super::fiscal::current(ctx)
}

pub fn metals(ctx: &SimContext) -> super::MetalsView {
    let years = &ctx.world.metal_years;
    if years.supply.is_empty() {
        let mut opening = super::current_metals(ctx);
        crate::stats::office::add_metal_evidence(ctx, &mut opening);
        for (&n, &taken) in &years.preempted {
            let row = &mut opening.nations[n];
            row.preempted = taken;
            for (bought, amount) in row.bought.iter_mut().zip(taken) {
                *bought -= amount;
            }
        }
        opening
    } else {
        years.published.clone()
    }
}

//! Time and cash dimensions shared by the statistics-office tables.
//! Historical lanes retain counterparty sectors, including both sides of an internal
//! payment. They do not retain the originating system or each party's settlement.

mod metal_year;
pub(crate) use metal_year::add_metal_evidence;
#[path = "price_index.rs"]
pub(super) mod price_index;
pub use metal_year::{close_metal_year, MetalYears};
mod region_orders;
#[cfg(feature = "testing")]
pub(crate) use price_index::world_index as world_price_index;
pub(crate) use region_orders::by_region;
pub use region_orders::RegionOrders;

use super::aggregate::{Flows, QuarterStats, Scope, StatsHistory};
use super::macro_accounts::{self, release};
use super::visibility::{can_receive_scope, EconomicActor};
use super::Sector;
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::world::NodeTable;
use crate::SimContext;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Quarter(i32, u8),
    Year(i32),
}

impl Period {
    /// The year and the quarter, 0 for the year; none for a period that cannot exist.
    pub(crate) fn key(self) -> Option<(i32, u8)> {
        match self {
            Self::Quarter(year, q @ 1..=4) if year > 0 => Some((year, q)),
            Self::Year(year) if year > 0 => Some((year, 0)),
            _ => None,
        }
    }

    /// The completed weeks at the period's end. The clock counts them, including prehistory.
    pub(crate) fn end_week(self) -> Option<i64> {
        let (year, quarter) = self.key()?;
        let weeks = if quarter == 0 {
            WEEKS_PER_YEAR
        } else {
            i32::from(quarter) * WEEKS_PER_QUARTER
        };
        Some(i64::from(year - 1) * i64::from(WEEKS_PER_YEAR) + i64::from(weeks))
    }

    /// The completed weeks at which the office releases the period.
    pub(crate) fn release_week(self, lag_weeks: u32) -> Option<i64> {
        Some(self.end_week()? + i64::from(lag_weeks))
    }

    pub(crate) fn released(self, completed_weeks: i32, lag_weeks: u32) -> bool {
        self.release_week(lag_weeks)
            .is_some_and(|release| i64::from(completed_weeks) >= release)
    }

    /// A year and its fourth quarter close together but correspond to different retained
    /// observations.
    pub fn published(
        self,
        history: &StatsHistory,
        completed_weeks: i32,
        lag_weeks: u32,
    ) -> Option<&QuarterStats> {
        let (year, quarter) = self.key()?;
        let observations = if quarter == 0 {
            &history.yearly
        } else {
            &history.quarters
        };
        self.released(completed_weeks, lag_weeks).then_some(())?;
        observations
            .iter()
            .find(|stats| stats.year == year && stats.quarter == quarter)
    }
}

/// The kinds the office counts as compensation of labour.
pub fn is_wage(kind: super::TransferKind) -> bool {
    matches!(
        kind,
        super::TransferKind::Wage
            | super::TransferKind::WeeklyWage
            | super::TransferKind::Upkeep
            | super::TransferKind::SurplusLevy
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CashTurnover {
    pub received: i128,
    pub paid: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    SectorCashFlow,
    SectorFinancial,
    Sfc,
    ExternalBalance,
    GovernmentBalance,
    Employment,
    CoinStock,
    InventoryLosses,
    AggregateFreight,
    MerchantFreight,
    VentureFreight,
    PriceIndices,
    BondPrincipal,
    PlayerDeposits,
    NpcBankLoans,
    PlayerBankLoans,
    /// What the depositors of the private banks are owed on time deposits.
    TermDeposits,
    FundUnits,
    /// The player's deposits in national custody alone.
    CustodyDeposits,
    /// Loans to the player and to facilities and merchants, of every lender.
    LoansByLender,
    /// The face of the bills the trade banks guarantee.
    Guarantees,
    /// GDP by production and by income, its memo lines and the real figures.
    Gdp,
    /// Money, its velocity and the interest rates.
    MoneyVelocity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableView {
    pub columns: Vec<&'static str>,
    pub rows: Vec<(String, Vec<i128>)>,
}

/// Internal macroeconomic data may be requested only for a recipient's operating scope.
pub fn office_table(
    ctx: &SimContext,
    actor: EconomicActor,
    scope: Scope,
    period: Period,
    table: Table,
) -> Option<TableView> {
    let nodes = ctx.services.try_get::<NodeTable>()?;
    if !can_receive_scope(&ctx.world, nodes, actor, scope) {
        return None;
    }
    let lag = ctx.services.database.config.statistics_publish_lag_weeks;
    let observation = period.published(&ctx.world.stats_history, ctx.turn(), lag)?;
    match table {
        Table::BondPrincipal
        | Table::PlayerDeposits
        | Table::PlayerBankLoans
        | Table::NpcBankLoans
        | Table::TermDeposits
        | Table::FundUnits
        | Table::CustodyDeposits
        | Table::LoansByLender
        | Table::Guarantees => super::bond_evidence::table(ctx, nodes, scope, observation, table),
        Table::Gdp | Table::MoneyVelocity => macro_accounts::published(ctx, scope, period)
            .map(|figures| release::table(figures, scope, table)),
        Table::PriceIndices => price_index::table(ctx, nodes, scope, observation),
        Table::InventoryLosses => loss_table(ctx, nodes, scope, period, observation),
        Table::AggregateFreight | Table::MerchantFreight | Table::VentureFreight => {
            let evidence = match table {
                Table::MerchantFreight => &ctx.world.merchant_freight,
                Table::VentureFreight => &ctx.world.venture_freight,
                _ => &ctx.world.freight_evidence,
            };
            let quarters = if observation.quarter == 0 {
                1..=4
            } else {
                observation.quarter..=observation.quarter
            };
            let in_scope = |destination: i32| match scope {
                Scope::World => true,
                Scope::Continent(id) => nodes.continent[destination as usize] == id,
                Scope::Nation(id) => {
                    nodes.ancestor_at(destination, fes_core::WorldLevel::Nation) == id
                }
                Scope::Region(id) => {
                    nodes.ancestor_at(destination, fes_core::WorldLevel::Region) == id
                }
            };
            let mut delivered = BTreeMap::<_, i128>::new();
            for quarter in quarters {
                let quarter = evidence.quarter(observation.year, quarter)?;
                if !quarter.complete() {
                    return None;
                }
                for (&key, &qty) in quarter
                    .delivered
                    .iter()
                    .filter(|&(&(_, destination, _), _)| in_scope(destination))
                {
                    *delivered.entry(key).or_default() += i128::from(qty);
                }
            }
            let rows = delivered
                .into_iter()
                .map(|((source, destination, good), qty)| {
                    let loading = if source == super::freight::UNKNOWN_SOURCE {
                        "출발지 미확인"
                    } else {
                        nodes.key_of(source)
                    };
                    (
                        format!("{loading} → {}", nodes.key_of(destination)),
                        vec![i128::from(good), qty],
                    )
                })
                .collect();
            Some(TableView {
                columns: vec!["품목·등급 ID", "실제 하역 수량"],
                rows,
            })
        }
        Table::CoinStock | Table::Employment => {
            regional_table(ctx, scope, period, observation, table)
        }
        _ => cash_table(observation.by_scope.get(&scope)?, table),
    }
}

fn loss_table(
    ctx: &SimContext,
    nodes: &NodeTable,
    scope: Scope,
    period: Period,
    observation: &QuarterStats,
) -> Option<TableView> {
    use super::losses::LossClass::*;
    let losses = &ctx.world.loss_evidence;
    let records = match period {
        Period::Quarter(..) => &losses.quarters,
        Period::Year(_) => &losses.yearly,
    };
    let p = records
        .iter()
        .find(|p| p.year == observation.year && p.quarter == observation.quarter)?;
    let expected = if p.quarter == 0 {
        WEEKS_PER_YEAR
    } else {
        WEEKS_PER_QUARTER
    };
    if p.weeks != expected as u32 {
        return None;
    }
    let rows = [
        (ProducerSpoilage, "확인된 생산자 재고 손실"),
        (UnverifiedConsignment, "생산 주체 미확인 위탁재고 손실"),
        (TraderSpoilage, "상인 소유 재고 손실"),
        (UnclassifiedHomeSurplus, "용도 미상 가계 잉여품"),
        (StoreSpoilage, "시설 창고 투입재 손실"),
    ]
    .into_iter()
    .map(|(class, label)| {
        let value = p
            .by_good(nodes, scope, class)
            .values()
            .map(|(_, v)| i128::from(*v))
            .sum();
        (label.to_string(), vec![value])
    })
    .collect();
    Some(TableView {
        columns: vec!["발생 시점 평가액(주화)"],
        rows,
    })
}

fn regional_table(
    ctx: &SimContext,
    scope: Scope,
    period: Period,
    observation: &QuarterStats,
    table: Table,
) -> Option<TableView> {
    let evidence = &ctx.world.regional_evidence;
    let records = match period {
        Period::Quarter(..) => &evidence.quarters,
        Period::Year(_) => &evidence.yearly,
    };
    let p = records
        .iter()
        .find(|p| p.year == observation.year && p.quarter == observation.quarter && p.complete())?;
    let totals = p.by_scope.get(&scope)?;
    let (columns, rows) = if table == Table::Employment {
        let employment = totals.employment_bps()?;
        let wage = |lanes: &BTreeMap<_, i64>| {
            lanes
                .iter()
                .filter(|((_, _, kind), _)| is_wage(*kind))
                .map(|(_, value)| i128::from(*value))
                .sum()
        };
        let mut rows = vec![("인구 가중 모형 고용률(만분율)".into(), vec![employment])];
        if let Some(flows) = observation.by_scope.get(&scope) {
            rows.push(("관측 임금 지급액(주화)".into(), vec![wage(&flows.cash)]));
            rows.push((
                "관측 임금 미지급 발생액(주화)".into(),
                vec![wage(&flows.accruals)],
            ));
        }
        (vec!["값"], rows)
    } else {
        let mut rows = vec![(
            "해당 범위 계정의 보유 주화".into(),
            vec![
                totals.held_close_q16,
                totals.held_sum_q16 / i128::from(p.weeks),
            ],
        )];
        if matches!(scope, Scope::World | Scope::Continent(_)) {
            rows.push((
                "발행된 주화".into(),
                vec![
                    totals.issued_close_q16,
                    totals.issued_sum_q16 / i128::from(p.weeks),
                ],
            ));
        }
        (vec!["기말(Q16 주화)", "주간 평균(Q16 주화)"], rows)
    };
    Some(TableView { columns, rows })
}

fn cash_table(flows: &Flows, table: Table) -> Option<TableView> {
    use super::cash_tables as tables;
    let sectors = vec!["S.11", "S.12", "S.13", "S.14", "S.15", "S.2"];
    let balance = vec!["수납", "지급", "순현금흐름"];
    let (columns, rows) = match table {
        Table::SectorCashFlow => {
            let cash = cash_by_counterparty(flows);
            let values: Vec<_> = tables::SECTORS
                .iter()
                .map(|s| cash.get(s).copied().unwrap_or_default())
                .collect();
            (
                sectors,
                vec![
                    ("수납".into(), values.iter().map(|v| v.received).collect()),
                    ("지급".into(), values.iter().map(|v| v.paid).collect()),
                    (
                        "순현금흐름".into(),
                        values.iter().map(|v| v.received - v.paid).collect(),
                    ),
                ],
            )
        }
        Table::SectorFinancial => (sectors, tables::sector_financial(flows)),
        Table::Sfc => (sectors, tables::sfc(flows)),
        Table::ExternalBalance => (balance, tables::external_balance(flows)),
        Table::GovernmentBalance => (balance, tables::government_balance(flows)),
        Table::Employment
        | Table::CoinStock
        | Table::InventoryLosses
        | Table::AggregateFreight
        | Table::MerchantFreight
        | Table::VentureFreight
        | Table::Gdp
        | Table::MoneyVelocity
        | Table::PriceIndices
        | Table::PlayerDeposits
        | Table::PlayerBankLoans
        | Table::NpcBankLoans
        | Table::TermDeposits
        | Table::FundUnits
        | Table::CustodyDeposits
        | Table::LoansByLender
        | Table::Guarantees
        | Table::BondPrincipal => return None,
    };
    Some(TableView { columns, rows })
}

/// Gross cash posted on the observed lanes, grouped by the sector on each side.
/// For subcontinental scopes a domestic counterparty can lie outside the scope.
fn cash_by_counterparty(flows: &Flows) -> BTreeMap<Sector, CashTurnover> {
    let mut sectors = BTreeMap::<Sector, CashTurnover>::new();
    for (&(payer, payee, _), &amount) in &flows.cash {
        sectors.entry(payer).or_default().paid += i128::from(amount);
        sectors.entry(payee).or_default().received += i128::from(amount);
    }
    sectors
}

/// Returns no observation for an unreleased period or an unrecorded scope.
pub fn published_cash_by_counterparty(
    history: &StatsHistory,
    scope: Scope,
    period: Period,
    completed_weeks: i32,
    lag_weeks: u32,
) -> Option<BTreeMap<Sector, CashTurnover>> {
    let observation = period.published(history, completed_weeks, lag_weeks)?;
    observation.by_scope.get(&scope).map(cash_by_counterparty)
}

/// The recipient's latest released quarter, restricted to its operating geography.
/// Economic decision systems can read this at their normal cadence without player contact.
pub struct ActorQuarterCash {
    pub period: Period,
    pub by_scope: BTreeMap<Scope, BTreeMap<Sector, CashTurnover>>,
}

pub fn latest_actor_cash(ctx: &SimContext, actor: EconomicActor) -> Option<ActorQuarterCash> {
    let history = &ctx.world.stats_history;
    let lag = ctx.services.database.config.statistics_publish_lag_weeks;
    let quarter = history.quarters.iter().rev().find(|row| {
        Period::Quarter(row.year, row.quarter)
            .published(history, ctx.turn(), lag)
            .is_some()
    })?;
    let nodes = ctx.services.try_get::<NodeTable>()?;
    let tables = quarter
        .by_scope
        .iter()
        .filter(|(scope, _)| can_receive_scope(&ctx.world, nodes, actor, **scope))
        .map(|(scope, flows)| (*scope, cash_by_counterparty(flows)))
        .collect();
    Some(ActorQuarterCash {
        period: Period::Quarter(quarter.year, quarter.quarter),
        by_scope: tables,
    })
}

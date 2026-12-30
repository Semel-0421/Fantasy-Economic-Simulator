//! Monthly qualitative reporting. News draws have their own keyed simulation stream.
#[path = "news_hook.rs"]
mod hook;
pub(crate) use hook::finish_week;

use super::{aggregate::Scope, office::Period};
use crate::{agents::GroupTable, world::NodeTable, SimClock, SimContext};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Paper {
    Gazette,
    Optimist,
    Pessimist,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ArticleKind {
    StateDecision,
    Contract,
    Bankruptcy,
    FraudDetected,
    OfficeRelease,
    Disclosure,
    RedFlag,
    FraudRumour,
    ContractBroken,
    Debasement,
    RecoinageStarted,
    RecoinageCompleted,
    StandardCoinChanged,
    EmergencyStarted,
    EmergencyEnded,
    NodeFinished,
    PatentKept,
    RightSold,
    EraEntered,
}

impl ArticleKind {
    /// N2: news of a nation's money or research, which names the nation.
    pub(crate) fn of_nation(self) -> bool {
        self >= Self::Debasement
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct NewsSignal {
    pub continent: i32,
    pub subject: Option<i32>,
    pub kind: ArticleKind,
    pub nation: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Article {
    pub paper: Paper,
    pub continent: i32,
    pub subject: Option<i32>,
    pub kind: ArticleKind,
    pub sentiment: i32,
    /// The nation of an article about money or research: the issuer where a standard coin changed.
    pub nation: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Issue {
    pub turn: i32,
    pub articles: Vec<Article>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Newspapers {
    pub issues: BTreeMap<(i32, Paper), Issue>,
    pub(crate) pending: Vec<NewsSignal>,
}

pub fn is_month_end(clock: &SimClock) -> bool {
    matches!(clock.turn % 13, 3 | 7 | 12)
}

fn rumour_chance(gap: i128, basis: i64, rate: i32) -> i32 {
    (gap * i128::from(rate) / i128::from(basis).abs().max(1)).clamp(0, 1000) as i32
}

fn release_signals(ctx: &SimContext, signals: &mut Vec<NewsSignal>) {
    let lag = ctx.services.database.config.statistics_publish_lag_weeks;
    let completed = ctx.turn().saturating_add(1);
    let prior = completed - if ctx.turn() % 13 == 12 { 5 } else { 4 };
    let history = &ctx.world.stats_history;
    for row in &history.quarters {
        let period = Period::Quarter(row.year, row.quarter);
        if period.published(history, completed, lag).is_none()
            || period.published(history, prior, lag).is_some()
        {
            continue;
        }
        for &scope in row.by_scope.keys() {
            if let Scope::Continent(continent) = scope {
                signals.push(NewsSignal {
                    continent,
                    subject: None,
                    kind: ArticleKind::OfficeRelease,
                    nation: None,
                });
            }
        }
    }
    let (Some(groups), Some(nodes)) = (
        ctx.world.try_get::<GroupTable>(),
        ctx.services.try_get::<NodeTable>(),
    ) else {
        return;
    };
    for (group, &node) in groups.node.iter().enumerate() {
        let Some(&continent) = nodes.continent.get(node as usize) else {
            continue;
        };
        let filings = &ctx.world.group_statements;
        let public = filings.latest_public(group, false, completed, lag);
        let signal = |kind| NewsSignal {
            continent,
            subject: Some(group as i32),
            kind,
            nation: None,
        };
        if let Some(filing) = public.filter(|filing| {
            let old = filings.latest_public(group, false, prior, lag);
            old.map(|s| (s.year, s.quarter)) != Some((filing.year, filing.quarter))
        }) {
            signals.push(signal(ArticleKind::Disclosure));
            let flags = &filing.flags;
            if [
                flags.receivables_outrun_revenue,
                flags.input_turnover_falling,
                flags.quarter_end_spike,
            ]
            .contains(&Some(true))
            {
                signals.push(signal(ArticleKind::RedFlag));
            }
        }
        if let (Some(row), Some(filing)) = (ctx.world.fraud.rows.get(&group), public) {
            let chance = rumour_chance(
                i128::from(row.reserve_gap) + i128::from(row.financing_exposure),
                filing.balance.equity.unwrap_or(filing.balance.cash),
                ctx.services.database.config.news_rumour_per_gap_permille,
            );
            if ctx
                .random_for("news.fraud_rumour", group as i32, 0)
                .chance_permille(chance)
            {
                signals.push(signal(ArticleKind::FraudRumour));
            }
        }
    }
}

pub(crate) fn publish_month(ctx: &mut SimContext) {
    if !is_month_end(ctx.world.get::<SimClock>()) {
        return;
    }
    let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
        return;
    };
    let count = nodes.continent_count();
    let mut signals = std::mem::take(&mut ctx.world.newspapers.pending);
    release_signals(ctx, &mut signals);
    signals.sort_unstable();
    signals.dedup();
    let turn = ctx.turn();
    let mut issues = BTreeMap::new();
    for continent in 0..count {
        for paper in [Paper::Gazette, Paper::Optimist, Paper::Pessimist] {
            let articles = edition_articles(ctx, continent, paper, &signals);
            issues.insert((continent, paper), Issue { turn, articles });
        }
    }
    ctx.world.newspapers.issues = issues;
}

fn edition_articles(
    ctx: &SimContext,
    continent: i32,
    paper: Paper,
    signals: &[NewsSignal],
) -> Vec<Article> {
    let config = &ctx.services.database.config;
    let mut articles = Vec::new();
    let mut rng = ctx.random_for("news.editorial", continent, paper as u32);
    for signal in signals.iter().filter(|s| s.continent == continent) {
        use ArticleKind::*;
        let official = signal.kind.of_nation()
            || matches!(
                signal.kind,
                StateDecision | FraudDetected | OfficeRelease | Disclosure
            );
        if (paper == Paper::Gazette) != official {
            continue;
        }
        let mut sentiment = match signal.kind {
            FraudDetected | Bankruptcy | Debasement | EmergencyStarted => -600,
            RedFlag | FraudRumour => -350,
            Contract | RecoinageStarted | RecoinageCompleted | EmergencyEnded => 350,
            ContractBroken => -350,
            _ => 0,
        };
        if paper != Paper::Gazette {
            if rng.chance_permille(config.news_tabloid_error_permille) {
                sentiment = -sentiment;
            }
            let skew = config.news_leaning_skew_permille.clamp(0, 1000);
            sentiment += if paper == Paper::Optimist {
                skew
            } else {
                -skew
            };
        }
        articles.push(Article {
            paper,
            continent,
            subject: signal.subject,
            kind: signal.kind,
            sentiment: sentiment.clamp(-1000, 1000),
            nation: signal.nation,
        });
    }
    articles
}

#[cfg(test)]
#[path = "news_tests.rs"]
mod tests;

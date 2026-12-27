use super::*;
use crate::stats::journal_tests::fixture;
use std::sync::Arc;

#[test]
fn months_align_with_quarters_4_4_5() {
    let ends: Vec<_> = (0..52)
        .filter(|&turn| is_month_end(&SimClock { seed: 0, turn }))
        .collect();
    assert_eq!(ends, [3, 7, 12, 16, 20, 25, 29, 33, 38, 42, 46, 51]);
}

#[test]
fn rumour_chance_rises_with_gap() {
    assert_eq!(rumour_chance(0, 100, 50), 0);
    assert_eq!(rumour_chance(10, 100, 50), 5);
    assert_eq!(rumour_chance(20, 100, 50), 10);
    assert_eq!(rumour_chance(i128::from(i64::MAX), 0, 1000), 1000);
}

#[test]
fn month_end_filters_sources_and_skews_deterministically() {
    let mut sim = fixture();
    let ctx = sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.news_tabloid_error_permille = 0;
    config.news_leaning_skew_permille = 200;
    ctx.world.get_mut::<SimClock>().turn = 3;
    let pending: Vec<_> = [ArticleKind::FraudDetected, ArticleKind::Contract]
        .into_iter()
        .map(|kind| NewsSignal {
            continent: 0,
            subject: Some(0),
            kind,
            nation: None,
        })
        .collect();
    ctx.world.newspapers.pending = pending.clone();
    publish_month(ctx);
    let first = ctx.world.newspapers.clone();
    let gazette = &first.issues[&(0, Paper::Gazette)].articles;
    assert!(gazette.iter().any(|a| a.kind == ArticleKind::FraudDetected));
    assert!(gazette.iter().all(|a| matches!(
        a.kind,
        ArticleKind::FraudDetected | ArticleKind::Disclosure | ArticleKind::OfficeRelease
    )));
    let sentiment = |paper| {
        first.issues[&(0, paper)]
            .articles
            .iter()
            .find(|a| a.kind == ArticleKind::Contract)
            .unwrap()
            .sentiment
    };
    assert_eq!(
        sentiment(Paper::Optimist) - sentiment(Paper::Pessimist),
        400
    );
    let score =
        |weight| super::super::news_access::market_sentiment(&ctx.world, 0, Some(0), weight);
    let official = score(0);
    assert_eq!(score(100) - official, 35);
    ctx.world
        .newspapers
        .issues
        .get_mut(&(0, Paper::Pessimist))
        .unwrap()
        .articles
        .push(Article {
            paper: Paper::Pessimist,
            continent: 0,
            subject: Some(0),
            kind: ArticleKind::RedFlag,
            sentiment: -1000,
            nation: None,
        });
    assert_eq!(
        super::super::news_access::market_sentiment(&ctx.world, 0, Some(0), 100),
        official + 35
    );
    ctx.world.newspapers.pending = pending;
    publish_month(ctx);
    assert_eq!(first, ctx.world.newspapers);
}

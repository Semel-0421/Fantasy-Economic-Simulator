use super::*;
use crate::agents::PurseState;
use crate::stats::news::{Article, ArticleKind, Issue, NewsSignal, Newspapers, Paper};

wire_enum!(Paper { 0 => Gazette, 1 => Optimist, 2 => Pessimist });
wire_enum!(ArticleKind {
    0 => StateDecision, 1 => Contract, 2 => Bankruptcy, 3 => FraudDetected,
    4 => OfficeRelease, 5 => Disclosure, 6 => RedFlag, 7 => FraudRumour, 8 => ContractBroken,
    9 => Debasement, 10 => RecoinageStarted, 11 => RecoinageCompleted, 12 => StandardCoinChanged,
    13 => EmergencyStarted, 14 => EmergencyEnded, 15 => NodeFinished, 16 => PatentKept,
    17 => RightSold, 18 => EraEntered,
});
wire_struct!(NewsSignal { continent: i32, subject: Option<i32>, kind: ArticleKind, nation: Option<i32> });
wire_struct!(Article {
    paper: Paper, continent: i32, subject: Option<i32>, kind: ArticleKind, sentiment: i32,
    nation: Option<i32>
});
wire_struct!(Issue { turn: i32, articles: Vec<Article> });
wire_struct!(Newspapers { issues: BTreeMap<(i32, Paper), Issue>, pending: Vec<NewsSignal> });

pub(super) fn read_press(r: &mut Reader, world: &WorldState) -> Result<Newspapers, SimError> {
    let press = Newspapers::read(r)?;
    let continents = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
    let nations = world.try_get::<PurseState>().map_or(0, |p| p.nation_count);
    let nation_valid = |kind: ArticleKind, nation: Option<i32>| match nation {
        Some(n) => kind.of_nation() && in_range(n, nations),
        None => !kind.of_nation() || kind == ArticleKind::StandardCoinChanged,
    };
    let subject_valid = |g: Option<i32>| g.is_none_or(|g| in_range(g, groups));
    if press.pending.iter().any(|s| {
        !in_range(s.continent, continents)
            || !subject_valid(s.subject)
            || !nation_valid(s.kind, s.nation)
    }) || press.issues.iter().any(|(&(c, paper), issue)| {
        !in_range(c, continents)
            || issue.turn < 0
            || !issue.articles.is_sorted_by_key(|a| a.subject)
            || issue.articles.iter().any(|a| {
                a.continent != c
                    || a.paper != paper
                    || !subject_valid(a.subject)
                    || !nation_valid(a.kind, a.nation)
                    || !(-1000..=1000).contains(&a.sentiment)
            })
    }) {
        return Err(invalid("invalid newspaper issue or pending event"));
    }
    Ok(press)
}

#[cfg(test)]
#[test]
fn news_reload_keeps_last_issue_and_unprinted_events() {
    use crate::agents::migration_system::EmancipationEnacted;
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = 3;
    crate::pipeline::finish_turn(ctx).unwrap();
    let nodes = ctx.services.get::<crate::world::NodeTable>();
    let nation = nodes.level_start(fes_core::WorldLevel::Nation);
    ctx.events.publish(EmancipationEnacted { nation, year: 0 });
    crate::pipeline::finish_turn(ctx).unwrap();
    let before = ctx.world.newspapers.clone();
    assert_eq!(before.issues[&(0, Paper::Gazette)].turn, 3);
    assert!(before
        .pending
        .iter()
        .any(|s| s.kind == ArticleKind::StateDecision));
    let saved = save_section(&ctx.world);
    ctx.world.newspapers = Newspapers::default();
    load_section(
        &mut ctx.world,
        &RawSection {
            key: saved.key,
            version: saved.version,
            bytes: saved.bytes.as_slice(),
        },
    )
    .unwrap();
    assert_eq!(ctx.world.newspapers, before);
}

#[cfg(test)]
#[test]
fn article_kinds_keep_their_wire_numbers() {
    use ArticleKind::*;
    let kinds = [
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
    ];
    let bytes = |write: &dyn Fn(&mut Writer) -> io::Result<()>| {
        let mut w = Writer::new(Vec::new());
        write(&mut w).unwrap();
        w.into_inner()
    };
    for (number, kind) in kinds.into_iter().enumerate() {
        let expected = bytes(&|w| (number as u8).write(w));
        assert_eq!(bytes(&|w| kind.write(w)), expected, "{kind:?}");
    }
}

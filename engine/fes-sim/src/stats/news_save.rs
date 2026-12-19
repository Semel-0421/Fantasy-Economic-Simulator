use super::*;
use crate::stats::news::{Article, ArticleKind, Issue, NewsSignal, Newspapers, Paper};

wire_enum!(Paper { 0 => Gazette, 1 => Optimist, 2 => Pessimist });
wire_enum!(ArticleKind {
    0 => StateDecision, 1 => Contract, 2 => Bankruptcy, 3 => FraudDetected,
    4 => OfficeRelease, 5 => Disclosure, 6 => RedFlag, 7 => FraudRumour, 8 => ContractBroken,
});
wire_struct!(NewsSignal { continent: i32, subject: Option<i32>, kind: ArticleKind });
wire_struct!(Article {
    paper: Paper, continent: i32, subject: Option<i32>, kind: ArticleKind, sentiment: i32
});
wire_struct!(Issue { turn: i32, articles: Vec<Article> });
wire_struct!(Newspapers { issues: BTreeMap<(i32, Paper), Issue>, pending: Vec<NewsSignal> });

impl Wire for (i32, Paper) {
    const MIN_BYTES: usize = i32::MIN_BYTES + Paper::MIN_BYTES;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.0.write(w)?;
        self.1.write(w)
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok((i32::read(r)?, Paper::read(r)?))
    }
}

pub(super) fn read_press(
    r: &mut Reader,
    version: i32,
    world: &WorldState,
) -> Result<Newspapers, SimError> {
    if version < 5 {
        return Ok(Newspapers::default());
    }
    let press = Newspapers::read(r)?;
    let continents = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let groups = world.try_get::<GroupTable>().map_or(0, GroupTable::count);
    let subject_valid = |g: Option<i32>| g.is_none_or(|g| in_range(g, groups));
    if press
        .pending
        .iter()
        .any(|s| !in_range(s.continent, continents) || !subject_valid(s.subject))
        || press.issues.iter().any(|(&(c, paper), issue)| {
            !in_range(c, continents)
                || issue.turn < 0
                || !issue.articles.is_sorted_by_key(|a| a.subject)
                || issue.articles.iter().any(|a| {
                    a.continent != c
                        || a.paper != paper
                        || !subject_valid(a.subject)
                        || !(-1000..=1000).contains(&a.sentiment)
                })
        })
    {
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

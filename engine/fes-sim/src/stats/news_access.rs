//! Readable monthly editions follow the simulated reader's operating geography.
use super::news::{ArticleKind, Issue, Paper};
use super::visibility::{any_operating_node, EconomicActor};
use crate::world::{NodeTable, WorldState};
use fes_core::WorldLevel;

pub fn can_read_edition(
    world: &WorldState,
    nodes: &NodeTable,
    reader: EconomicActor,
    continent: i32,
) -> bool {
    if !(0..nodes.continent_count()).contains(&continent) {
        return false;
    }
    match reader {
        EconomicActor::Government(nation) | EconomicActor::Bank(nation) => {
            (0..nodes.level_count(WorldLevel::Nation)).contains(&nation)
                && nodes.continent[(nodes.level_start(WorldLevel::Nation) + nation) as usize]
                    == continent
        }
        EconomicActor::InternationalBank(seat) => (0..nodes.continent_count()).contains(&seat),
        _ => any_operating_node(world, nodes, reader, |node| {
            nodes.continent[node as usize] == continent
        }),
    }
}

/// Publication date, outlet and claims as printed in the current edition.
pub fn latest_issues_for<'a>(
    world: &'a WorldState,
    nodes: &'a NodeTable,
    reader: EconomicActor,
) -> impl Iterator<Item = (i32, Paper, &'a Issue)> + 'a {
    let mut last = None;
    world
        .newspapers
        .issues
        .iter()
        .filter_map(move |(&(continent, paper), issue)| {
            if last.map(|(c, _)| c) != Some(continent) {
                last = Some((continent, can_read_edition(world, nodes, reader, continent)));
            }
            last.is_some_and(|(_, readable)| readable)
                .then_some((continent, paper, issue))
        })
}

/// Latest market-wide and issuer-specific reporting in the reader's local edition.
pub(crate) fn market_sentiment(
    world: &WorldState,
    continent: i32,
    subject: Option<i32>,
    tabloid_weight: i32,
) -> i32 {
    let opinion = |paper| {
        let Some(issue) = world.newspapers.issues.get(&(continent, paper)) else {
            return 0;
        };
        let mut sum = 0_i64;
        let mut count = 0;
        for target in std::iter::once(None).chain(subject.map(Some)) {
            let start = issue.articles.partition_point(|a| a.subject < target);
            for a in issue.articles[start..]
                .iter()
                .take_while(|a| a.subject == target)
                // Disclosure warnings remain observation-only pending the pricing experiment.
                .filter(|a| a.kind != ArticleKind::RedFlag)
            {
                sum += i64::from(a.sentiment);
                count += 1;
            }
        }
        sum / count.max(1)
    };
    let mut result = opinion(Paper::Gazette);
    if tabloid_weight > 0 {
        result += (opinion(Paper::Optimist) + opinion(Paper::Pessimist))
            * i64::from(tabloid_weight)
            / 2000;
    }
    result.clamp(-1000, 1000) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_papers_follow_actual_activity_across_borders() {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let nodes = ctx.services.get::<NodeTable>();
        let home = nodes.level_start(WorldLevel::Village);
        let local = nodes.continent[home as usize];
        let foreign = (home..nodes.count() as i32)
            .find(|&node| nodes.continent[node as usize] != local)
            .unwrap();
        let abroad = nodes.continent[foreign as usize];
        let nation =
            nodes.ancestor_at(home, WorldLevel::Nation) - nodes.level_start(WorldLevel::Nation);
        for reader in [
            EconomicActor::Household(home),
            EconomicActor::Government(nation),
            EconomicActor::Bank(nation),
        ] {
            assert!(can_read_edition(&ctx.world, nodes, reader, local));
            assert!(!can_read_edition(&ctx.world, nodes, reader, abroad));
        }
        let bank = EconomicActor::InternationalBank(local);
        assert!(can_read_edition(&ctx.world, nodes, bank, abroad));
        assert!(!can_read_edition(
            &ctx.world,
            nodes,
            EconomicActor::InternationalBank(-1),
            local
        ));
        let ventures = ctx.world.get_mut::<crate::agents::VentureTable>();
        let v = ventures.count();
        ventures.add(local, home, foreign);
        let reader = EconomicActor::Venture(v as i32);
        assert!(can_read_edition(&ctx.world, nodes, reader, local));
        assert!(!can_read_edition(&ctx.world, nodes, reader, abroad));
        ctx.world
            .get_mut::<crate::agents::VentureTable>()
            .sail_until[v] = 3;
        assert!(can_read_edition(&ctx.world, nodes, reader, abroad));
    }
}

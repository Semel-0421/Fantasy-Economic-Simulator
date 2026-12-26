use super::*;
use crate::agents::groups::KIND_GUILD;
use crate::agents::intermediation::arrears::collect_arrears;
use crate::agents::intermediation::hiring::Conversion;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::HouseholdCash;
use crate::stats::aggregate::QuarterStats;
use crate::stats::disclosure::true_statement;
use crate::SimClock;

/// Row D5: a claim of 100 with 30 in the insurer's cash, then 50 and 90 taken in.
#[test]
fn the_players_unpaid_claim_is_a_debt_that_the_guild_pays_later() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let node = player(ctx).node;
    let currency = nodes(ctx).continent[node as usize];
    let city = city_of(nodes(ctx), node);
    let mut guild = insurance_guild(ctx.world.get::<GroupTable>(), nodes(ctx), node);
    if guild < 0 {
        let groups = ctx.world.get_mut::<GroupTable>();
        guild = groups.add(KIND_GUILD, city, -1, 0, false);
    }
    let guild = guild as usize;
    ctx.world.get_mut::<GroupTable>().cash[guild] = 30;
    ctx.world.get_mut::<HouseholdCash>().cash.fill(0);
    let coins = |ctx: &SimContext| ctx.world.get::<PlayerState>().coins[currency as usize];
    let claims_due = |ctx: &SimContext| {
        let filed = true_statement(ctx, guild, &QuarterStats::default(), None, None);
        filed.unwrap().balance.claims_due
    };
    let before = coins(ctx);

    assert_eq!(settle_trip_claim(ctx, node, currency, 100), 30);
    assert_eq!((claims_due(ctx), coins(ctx) - before), (70, 30));

    for (taken_in, due) in [(50, 20), (90, 0)] {
        ctx.world.get_mut::<SimClock>().turn += 1;
        ctx.world.get_mut::<GroupTable>().cash[guild] += taken_in;
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        let mut conversion = Conversion {
            budget: &mut budget,
            fee_rate: Fx::ZERO,
        };
        let nodes = ctx.services.get::<NodeTable>();
        collect_arrears(&mut ctx.world, nodes, &mut conversion);
        budget.put_back(&mut ctx.world);
        assert_eq!((claims_due(ctx), coins(ctx) - before), (due, 100 - due));
    }
}

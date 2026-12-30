//! A maker's own load meets an order of its guild where it arrives (regional guilds design 8.3).
use super::employment_tests::SentByFacility;
use super::*;
use crate::agents::cargo::warehouse_holder;
use crate::agents::groups::KIND_GUILD;
use crate::agents::intermediation::tax_books::accrue_week;
use crate::agents::regional_guilds::{guild_region, member_of, trade_of};
use crate::agents::requests::least::enter;
use crate::agents::requests::{request_id, NewRequest, Poster, RequestBoard};
use crate::agents::FacilityTable;
use crate::economy::treasure::Treasure;
use crate::stats::transfer;
use crate::testing::company_tax::{put_under_company, revenue_and_fees};
use crate::testing::requests::{bought_on_shelf, make_semi, make_treasure};
use fes_core::GoodId;

const MAKER: Account = SentByFacility::OWNER;
const REWARD: i64 = 50;
/// All is brought, and a tenth of the reward is luxury tax.
const ANSWERED: (i64, i64, i64) = (0, 45, 5);

/// The guild of facility 0, which its region may lack.
fn guild_of_maker(ctx: &mut SimContext) -> i32 {
    let facilities = ctx.world.get::<FacilityTable>();
    let region = guild_region(ctx.services.get(), facilities.node[0]);
    let trade = trade_of(&ctx.services.database, facilities.def_index[0]);
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.add(KIND_GUILD, region, trade, 0, false);
    member_of(&ctx.world, &ctx.services, 0).expect("a member")
}

/// The households of a place order one unit from `guild`.
fn order(ctx: &mut SimContext, (node, good): (i32, i32), guild: i32) {
    let payer = Account::Households(ctx.world.household_account_node(node));
    let (world, kind) = (&mut ctx.world, TransferKind::Seeding);
    assert_eq!(
        transfer(world, Account::Genesis, payer, REWARD, kind),
        REWARD
    );
    let new = NewRequest {
        poster: Poster::Town(node),
        node,
        good,
        min_grade: GoodId(good).grade(),
        quantity: 1,
        reward: REWARD,
        posted: 0,
        deadline: 50,
    };
    enter(world, new, guild, &[(payer, REWARD)]).expect("a paid order");
    make_semi(&mut ctx.services, good);
}

/// The units still wanted, the coins facility 0 got for the others, and the luxury tax on them.
fn answer(rig: &DispatchRig) -> (i64, i64, i64) {
    let world = rig.sim.world();
    let q = world.get::<RequestBoard>().requests()[0];
    let escrow = Account::RequestEscrow(request_id(q.poster, q.good));
    let entries = world.journal.records().iter();
    let paid = entries.filter(|entry| entry.payer == escrow);
    let of = |kind| {
        let entries = paid.clone().filter(move |entry| entry.kind == kind);
        entries.map(|entry| entry.amount).sum()
    };
    (q.open, of(TransferKind::Purchase), of(TransferKind::Tax))
}

#[test]
fn a_makers_own_load_fills_the_entry_where_it_arrives() {
    for detail in [SimDetail::Detailed, SimDetail::Aggregate] {
        for (is_its_guild, answered, shelf) in [(true, ANSWERED, 1), (false, (1, 0, 0), 2)] {
            let mut sent = SentByFacility::new(detail);
            let place = sent.rig.destinations[0];
            let ctx = sent.rig.sim.context_mut();
            let guild = guild_of_maker(ctx);
            order(ctx, place, if is_its_guild { guild } else { -1 });
            for turn in 1..=3 {
                sent.rig.run(turn);
            }
            assert_eq!(answer(&sent.rig), answered, "{detail:?} {is_its_guild}");
            assert_eq!(sent.delivered(), shelf, "{detail:?} {is_its_guild}");
        }
    }
}

/// The other unit of the load is for the shelf.
#[test]
fn treasure_of_a_load_that_fills_the_entry_is_laid_by() {
    let mut sent = SentByFacility::new(SimDetail::Detailed);
    let ((node, good), cell) = (sent.rig.destinations[0], sent.cell());
    let ctx = sent.rig.sim.context_mut();
    make_treasure(&mut ctx.world, good);
    let guild = guild_of_maker(ctx);
    order(ctx, (node, good), guild);
    let homes = Account::Households(ctx.world.household_account_node(node));
    let markets = ctx.world.get_mut::<MarketStore>();
    let (held, put) = (markets.owned_by(cell, homes), markets.deposited_owned[cell]);
    for turn in 1..=3 {
        sent.rig.run(turn);
    }
    assert_eq!(answer(&sent.rig), ANSWERED);
    assert_eq!(sent.delivered(), 1);
    let world = sent.rig.sim.world();
    let (markets, treasure) = (world.get::<MarketStore>(), world.get::<Treasure>());
    let i = treasure.items.binary_search(&good).unwrap();
    let laid_by = treasure.household[node as usize * treasure.items.len() + i];
    assert_eq!((laid_by, markets.owned_by(cell, homes)), (1, held));
    assert_eq!(markets.deposited_owned[cell], put + 1, "the maker's");
    assert_eq!(bought_on_shelf(world, cell), None);
}

/// The order books what is left after the luxury tax, so company tax deducts nothing more for it.
#[test]
fn company_tax_of_a_load_counts_the_luxury_tax_once() {
    let mut sent = SentByFacility::new(SimDetail::Detailed);
    let place = sent.rig.destinations[0];
    let ctx = sent.rig.sim.context_mut();
    put_under_company(ctx, MAKER);
    let guild = guild_of_maker(ctx);
    order(ctx, place, guild);
    let mut booked = (0, 0);
    for turn in 1..=3 {
        sent.rig.run(turn);
        let ctx = sent.rig.sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = turn;
        accrue_week(&mut ctx.world, ctx.services.get::<NodeTable>());
        let week = revenue_and_fees(&ctx.world, MAKER, turn);
        booked = (booked.0 + week.0, booked.1 + week.1);
    }
    assert_eq!(answer(&sent.rig), ANSWERED);
    assert_eq!(booked, (ANSWERED.1, 0));
}

/// The same with a carrier that carries for a fee.
#[test]
fn a_makers_carried_load_fills_the_entry_where_it_arrives() {
    let mut rig = DispatchRig::new();
    let (destination, good) = rig.destinations[0];
    let ctx = rig.sim.context_mut();
    let facilities = ctx.world.get_mut::<FacilityTable>();
    facilities.node[0] = rig.origin;
    facilities.cash[0] = 1_000;
    let guild = guild_of_maker(ctx);
    order(ctx, (destination, good), guild);
    let source_holder = warehouse_holder(0);
    let lot = CargoLot::loaded(2, None, rig.origin).with_delivery_title(MAKER);
    ctx.world
        .get_mut::<CargoTable>()
        .add_lot(source_holder, good, lot);
    sign_aggregate(
        ctx,
        DetailedOrder {
            shipper: MAKER,
            carrier: rig.carrier,
            row: rig.row,
            source_holder,
            destination,
            intake: CarriageIntake::MarketShelf,
            good,
            units: 2,
            unit_price: 10,
            freight: 10,
            risk: RiskTerms::default(),
        },
    )
    .unwrap();
    for turn in 1..=4 {
        rig.run(turn);
    }
    assert_eq!(answer(&rig), ANSWERED);
    let markets = rig.sim.world().get::<MarketStore>();
    let cell = markets.try_find_cell(destination as usize, good).unwrap();
    assert_eq!(markets.owned_by(cell, MAKER), 1);
}

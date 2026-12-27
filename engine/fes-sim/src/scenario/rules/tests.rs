use super::{
    authorize_opening, opening_bid, opening_purchase_limit, release_opening, OpeningReserve,
};
use crate::agents::places::state_enterprise_of;
use crate::agents::seeding::continent_money;
use crate::agents::{GroupTable, NobleState, PlayerState};
use crate::commands::{Command, CommandResult};
use crate::scenario::defs::OpeningBuyerHold;
use crate::scenario::ScenarioDef;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::NodeTable;
use crate::{SimContext, Simulation, SimulationBuilder};
use fes_core::{testing::flat_free_data_dir, WorldLevel};
use fes_data::FileDataSource;

const HOLD: i64 = 160;

fn start(coins: Option<i64>) -> Simulation {
    let source = FileDataSource::new(flat_free_data_dir());
    let def = ScenarioDef {
        seed: 42,
        start_node: "aur_n1_r1_c1_v1".into(),
        protected_opening: true,
        opening_buyer_hold: coins.map(|coins| OpeningBuyerHold { coins, currency: 0 }),
        ..Default::default()
    };
    SimulationBuilder::from_data(&source, def.seed)
        .unwrap()
        .scenario(def)
        .build()
        .unwrap()
}

fn money(sim: &Simulation) -> i64 {
    let ctx = sim.context();
    continent_money(&ctx.world, ctx.services.get::<NodeTable>(), 0)
}

#[derive(Debug)]
struct PreviewOpeningPurchase;

impl Command for PreviewOpeningPurchase {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        assert_eq!(opening_purchase_limit(ctx, 3, 40), 40);
        CommandResult::Ok
    }

    fn apply(&self, ctx: &mut SimContext) {
        let (buyer, unused) = authorize_opening(ctx, 7, 3, 40).unwrap();
        crate::stats::refund_opening_buyer_cash(&mut ctx.world, buyer, unused);
    }
}

fn drain_buyer_hold_and_square_the_sponsor(ctx: &mut SimContext, node: i32, account: Account) {
    let households = Account::Households(node);
    let free_cash = account.spendable(&ctx.world).unwrap();
    assert_eq!(
        transfer(
            &mut ctx.world,
            account,
            households,
            free_cash,
            TransferKind::Transfer,
        ),
        free_cash
    );
    let sponsor = Account::Noble(node);
    let difference = 100 - sponsor.spendable(&ctx.world).unwrap();
    let (payer, payee) = if difference >= 0 {
        (households, sponsor)
    } else {
        (sponsor, households)
    };
    assert_eq!(
        transfer(
            &mut ctx.world,
            payer,
            payee,
            difference.abs(),
            TransferKind::Transfer,
        ),
        difference.abs()
    );
}

fn assert_authorize_refund_and_release(ctx: &mut SimContext, node: i32, account: Account) {
    assert_eq!(opening_purchase_limit(ctx, 3, 40), 40);
    let (buyer, unused) = authorize_opening(ctx, 7, 3, 40).unwrap();
    assert_eq!((buyer, unused), (account, 40));
    assert_eq!(account.spendable(&ctx.world), Some(0));
    crate::stats::refund_opening_buyer_cash(&mut ctx.world, buyer, unused);
    assert_eq!(account.spendable(&ctx.world), Some(40));
    assert_eq!(ctx.world.get::<NobleState>().cash[node as usize], 60);
    let bid = opening_bid(ctx, 7).unwrap();
    assert_eq!(bid.balances(), [(account, 120), (Account::Noble(node), 40)]);
    assert_eq!(
        ctx.world
            .journal
            .records()
            .iter()
            .filter(|post| post.payer == account && post.payee == account)
            .map(|post| (post.kind, post.amount))
            .collect::<Vec<_>>(),
        [(TransferKind::Deposit, HOLD), (TransferKind::Withdraw, 40)]
    );
    release_opening(ctx);
    release_opening(ctx);
    assert_eq!(account.spendable(&ctx.world), Some(HOLD));
    assert_eq!(ctx.world.get::<NobleState>().cash[node as usize], 100);
}

#[test]
fn authored_buyer_hold_funds_purchase_and_returns_unused_coins() {
    let baseline = start(None);
    let mut sim = start(Some(HOLD));
    let ctx = sim.context_mut();
    let node = ctx.world.get::<PlayerState>().node;
    let nation = ctx
        .services
        .get::<NodeTable>()
        .ancestor_at(node, WorldLevel::Nation);
    let buyer = state_enterprise_of(ctx.world.get::<GroupTable>(), nation);
    let account = Account::Group(buyer);
    assert_eq!(
        account.spendable(&ctx.world),
        account.spendable(baseline.world()).map(|cash| cash - HOLD)
    );
    assert_eq!(
        Account::Noble(node).spendable(&ctx.world),
        Account::Noble(node).spendable(baseline.world())
    );
    assert_eq!(money(&sim), money(&baseline));

    let ctx = sim.context_mut();
    drain_buyer_hold_and_square_the_sponsor(ctx, node, account);
    assert_eq!(opening_purchase_limit(ctx, 4, 41), 40);
    assert_eq!(account.spendable(&ctx.world), Some(0));
    assert_eq!(money(&sim), money(&baseline));
    let before = sim.world_hash();
    let hold = sim.world().opening_reserve;
    let records = sim.world().journal.records().to_vec();
    assert_eq!(sim.preview_queued(&PreviewOpeningPurchase).error, None);
    assert_eq!(sim.world_hash(), before);
    assert_eq!(sim.world().opening_reserve, hold);
    assert_eq!(sim.world().journal.records(), records);

    assert_authorize_refund_and_release(sim.context_mut(), node, account);
}

#[test]
fn unspent_buyer_hold_returns_in_full_at_expiry() {
    let mut sim = start(Some(HOLD));
    let before = money(&sim);
    let ctx = sim.context_mut();
    let Some(OpeningReserve::Hold { buyer, .. }) = ctx.world.opening_reserve else {
        panic!("expected an opening buyer hold");
    };
    let spendable = buyer.spendable(&ctx.world).unwrap();
    release_opening(ctx);
    release_opening(ctx);
    assert_eq!(buyer.spendable(&ctx.world), Some(spendable + HOLD));
    assert_eq!(ctx.world.opening_reserve, None);
    let refund = ctx.world.journal.records().last().unwrap();
    assert_eq!(
        (refund.payer, refund.payee, refund.kind, refund.amount),
        (buyer, buyer, TransferKind::Withdraw, HOLD)
    );
    assert_eq!(money(&sim), before);
}

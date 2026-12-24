//! Where the player may trade a share (DEC-152: U4, U5, M3, M4): at any bank branch on the
//! share's continent, or, for a share of another continent, at a nation's unified exchange, paid
//! in the far coin through the international banks.
use crate::agents::{BankState, PlayerState};
use crate::commands::{CommandResult, RejectCode, RejectReason};
use crate::context::SimContext;
use crate::economy::settlement::exchange::source_to_cover;
use crate::economy::CurrencyState;
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_data::SimulationConfig;

/// Where the player stands for a share of some continent (continents in `Unified`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradePlace {
    Local,
    Unified { home: i32, far: i32 },
}

/// The node of `nation`'s unified exchange: its capital, if a bank branch stands there; else -1
/// (M3).
pub fn unified_exchange(nodes: &NodeTable, banks: &NodeBanks, nation: i32) -> i32 {
    if nation < 0 || nation >= banks.nation_count(nodes) {
        return -1;
    }
    let capital = nodes.core[banks.nation_node(nodes, nation) as usize];
    if capital >= 0 && banks.is_branch(nodes, capital) {
        capital
    } else {
        -1
    }
}

fn refused(code: RejectCode, text: &str) -> CommandResult {
    CommandResult::Rejected(RejectReason::new(code, &[], text))
}

/// Where the player stands, for a share of `continent` (U4, U5).
pub fn trade_place(ctx: &SimContext, continent: i32) -> Result<TradePlace, CommandResult> {
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let p = ctx.world.get::<PlayerState>();
    let here = nodes.continent[p.node as usize];
    if here == continent {
        if !p.is_travelling()
            && banks.is_branch(nodes, p.node)
            && banks.nation_of(nodes, p.node) >= 0
        {
            return Ok(TradePlace::Local);
        }
        return Err(refused(
            RejectCode::TradeOnContinent,
            "Shares of this continent trade at a bank on the continent.",
        ));
    }
    let nation = banks.nation_of(nodes, p.node);
    if !p.is_travelling() && nation >= 0 && unified_exchange(nodes, banks, nation) == p.node {
        return Ok(TradePlace::Unified {
            home: here,
            far: continent,
        });
    }
    Err(refused(
        RejectCode::UnifiedExchangeOnly,
        "Shares of another continent trade at a unified exchange.",
    ))
}

/// What `amount` of `far` coin costs in `home` coin: the week's rate rounded up, so that the sum
/// converted back reaches `amount`, plus the exchange fee on it. Never 0 for a positive amount
/// (M4).
pub fn cost_across(
    world: &WorldState,
    config: &SimulationConfig,
    amount: i64,
    far: i32,
    home: i32,
) -> i64 {
    if amount <= 0 {
        return 0;
    }
    let rate = world
        .get::<CurrencyState>()
        .rate(home as usize, far as usize);
    let need = source_to_cover(amount, rate).max(fes_data::money::LEAST_EXCHANGE_COST.min(amount));
    need.saturating_add(config.exchange_fee.mul_int(need))
}

/// The exchange before a far payment: `cost_across` from the player's home coins to the home
/// international reserve, and `amount` from the far reserve to the player's far coins, linked in
/// the journal. False, and nothing moved, when either side is short. Nothing to pay is no exchange
/// and succeeds, as `far_purchase_check` lets it through.
pub fn bring_across(
    world: &mut WorldState,
    config: &SimulationConfig,
    (home, far): (i32, i32),
    amount: i64,
) -> bool {
    if amount == 0 {
        return true;
    }
    let cost = cost_across(world, config, amount, far, home);
    if amount <= 0
        || world.get::<PlayerState>().coins[home as usize] < cost
        || world.get::<BankState>().international_reserve[far as usize] < amount
    {
        return false;
    }
    let first = world.journal.records().len();
    transfer(
        world,
        Account::Player(home),
        Account::InternationalReserve(home),
        cost,
        TransferKind::Transfer,
    );
    transfer(
        world,
        Account::InternationalReserve(far),
        Account::Player(far),
        amount,
        TransferKind::Transfer,
    );
    world.journal.link_foreign(home, far, first);
    true
}

/// The refusals of a purchase of `price` far coins at a unified exchange, before anything moves.
pub fn far_purchase_check(
    ctx: &SimContext,
    place: TradePlace,
    price: i64,
) -> Result<(), CommandResult> {
    let TradePlace::Unified { home, far } = place else {
        return Ok(());
    };
    let config = &ctx.services.database.config;
    if ctx.world.get::<PlayerState>().coins[home as usize]
        < cost_across(&ctx.world, config, price, far, home)
    {
        return Err(refused(RejectCode::NoFunds, "Not enough cash."));
    }
    if ctx.world.get::<BankState>().international_reserve[far as usize] < price {
        return Err(refused(
            RejectCode::Other,
            "The international banks hold too few of those coins now.",
        ));
    }
    Ok(())
}

//! W2a, W4a and W5 on a capital's market.
use crate::common::{
    build_sample,
    fiscal::{
        crown_of, drain_wallet, fill_purse, fiscal, pay_tax, push_player_state_bond, raw_excess_of,
        serve, take_from_wallet,
    },
    metals::{mines, move_coins, rights},
};
use fes_core::QualityGrade::Mid;
use fes_sim::agents::{money_ledger::state_excess, BankState, NobleState};
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::CurrencyState;
use fes_sim::economy::{
    coinage::{Coinage, ARGEN, SOLITH},
    markets::consign_sovereign,
    metal_flows::{fine_outside_coins, MetalFlows},
    treasure::{keep, Holder, Treasure},
    treasure_demand::{crown_purchases, noble_purchases},
    MarketStore, MintBidSystem,
};
use fes_sim::pipeline::System;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;

struct Market {
    sim: Simulation,
    nation: usize,
    node: usize,
    plate: i32,
    cell: usize,
}

fn market(short: bool, price: i32) -> Market {
    let mut sim = build_sample(&[]);
    let mine = mines(&sim, SOLITH)[0];
    let rights = rights(&mut sim);
    let nation = rights.nation[rights.row(mine).unwrap()] as usize;
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let node = banks.nation_node(nodes, nation as i32) as usize;
    let core = nodes.core[node] as usize;
    let db = &ctx.services.database;
    let plate = db.try_get_good("argen_plate", Mid).unwrap().0;
    let items = ctx.world.get::<Treasure>().items.clone();
    let markets = ctx.world.get_mut::<MarketStore>();
    for item in items {
        if let Some(cell) = markets.try_find_cell(core, item) {
            let all = markets.quote_owned(cell, Account::Genesis, i32::MAX);
            assert!(markets.consume_owned(cell, &all));
        }
    }
    let cell = markets.try_find_cell(core, plate).unwrap();
    markets.price[cell] = price;
    // Short: the path a tenth over the coin supply, so the bullion target is over the bullion held
    // while the wallet target (T1 of Plan 4c reads the path) stays within the households' coins.
    let continent = nodes.continent[node] as usize;
    let supply = ctx.world.get::<CurrencyState>().coin_supply[continent];
    let c = ctx.world.get_mut::<Coinage>();
    c.path_target[continent] = if short { supply + supply / 10 } else { 0 };
    let excess = state_excess(&ctx.world, nodes, banks, &db.config, nation as i32);
    move_coins(&mut sim, Account::Noble(node as i32), mine, 10_000);
    move_coins(
        &mut sim,
        Account::BankReserve(nation as i32),
        mine,
        200_000 - excess,
    );
    move_coins(&mut sim, Account::CrownPurse(nation as i32), mine, 200_000);
    Market {
        sim,
        nation,
        node,
        plate,
        cell,
    }
}

impl Market {
    fn offer(&mut self, seller: Account) {
        let price = self.sim.world().get::<MarketStore>().price[self.cell];
        assert!(consign_sovereign(
            self.sim.context_mut(),
            self.cell,
            seller,
            1,
            price
        ));
    }
    /// Puts the coin path at the supply, which gives the wallet a target, gives the nation bullion
    /// enough for it, and fills the wallet to 200,000 over that target.
    fn with_target(&mut self) {
        let nodes = self.sim.context().services.get::<NodeTable>();
        let continent = nodes.continent[self.node] as usize;
        let world = &mut self.sim.context_mut().world;
        let supply = world.get::<CurrencyState>().coin_supply[continent];
        let c = world.get_mut::<Coinage>();
        c.path_target[continent] = supply;
        c.bullion[ARGEN][self.nation] += supply;
        let short = 200_000 - raw_excess_of(&self.sim, self.nation);
        pay_tax(&mut self.sim, self.nation, short);
        assert!(self.wallet() > 200_000, "the wallet has a target");
    }
    fn crown(&mut self) {
        let ctx = self.sim.context_mut();
        crown_purchases(&mut ctx.world, &ctx.services, self.nation);
    }
    fn noble(&mut self) {
        let ctx = self.sim.context_mut();
        noble_purchases(&mut ctx.world, &ctx.services, self.node, 100_000);
    }
    fn wallet(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation]
    }
    /// The crown's purse.
    fn court(&self) -> i64 {
        crown_of(&self.sim, self.nation)
    }
    /// What the court paid sellers, as the journal has it.
    fn court_paid(&self) -> i64 {
        let crown = Account::CrownPurse(self.nation as i32);
        let records = self.sim.world().journal.records().iter();
        records
            .filter(|r| r.kind == TransferKind::Purchase && r.payer == crown)
            .map(|r| r.amount)
            .sum()
    }
    /// The plates in the stocks of the crown and of the state.
    fn stocks(&self) -> (i64, i64) {
        let t = self.sim.world().get::<Treasure>();
        let row = self.nation * t.items.len() + t.items.binary_search(&self.plate).unwrap();
        (t.crown[row], t.state[row])
    }
    fn purse(&self) -> i64 {
        self.sim.world().get::<NobleState>().cash[self.node]
    }
}

#[test]
fn noble_spends_a_tenth_of_its_outflow_on_pieces() {
    let mut m = market(false, 10_000);
    let seller = Account::BankReserve(m.nation as i32);
    m.offer(seller);
    m.offer(seller);
    let ctx = m.sim.context_mut();
    let raw = ctx.services.database.try_get_good("argen", Mid).unwrap().0;
    let core = ctx.services.get::<NodeTable>().core[m.node] as usize;
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(core, raw).unwrap();
    markets.price[cell] = 100;
    assert!(consign_sovereign(ctx, cell, seller, 1, 100));
    let purse = m.purse();
    m.noble();
    let markets = m.sim.world().get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, seller), 1);
    assert_eq!(markets.owned_by(m.cell, seller), 1);
    assert_eq!(m.purse(), purse - 10_000);
}

#[test]
fn noble_and_crown_buy_each_others_pieces_only_once() {
    let mut m = market(false, 10_000);
    let noble = Account::Noble(m.node as i32);
    let state = Account::BankReserve(m.nation as i32);
    let crown = Account::CrownPurse(m.nation as i32);
    m.offer(noble);
    let purse = m.purse();
    let wallet = m.wallet();
    assert!(purse >= 10_000);
    m.noble();
    assert_eq!(m.purse(), purse);
    m.offer(state);
    m.noble();
    assert_eq!((m.purse(), m.wallet()), (purse - 10_000, wallet + 10_000));
    m.crown();
    assert_eq!((m.purse(), m.wallet()), (purse, wallet + 10_000));
    assert_eq!(m.court(), 200_000 - 10_000);
    let world = m.sim.world();
    let t = world.get::<Treasure>();
    let item = t.items.binary_search(&m.plate).unwrap();
    assert_eq!(t.noble[m.node * t.items.len() + item], 1);
    assert_eq!(t.crown[m.nation * t.items.len() + item], 1);
    assert_eq!(
        world
            .journal
            .records()
            .iter()
            .filter(|r| r.kind == TransferKind::Purchase && (r.payer == noble || r.payer == crown))
            .map(|r| r.amount)
            .sum::<i64>(),
        20_000
    );
}

#[test]
fn crown_buys_pieces_only_at_its_bullion_target() {
    let mut m = market(true, 10_000);
    m.offer(Account::BankReserve(m.nation as i32));
    m.offer(Account::Noble(m.node as i32));
    let wallet = m.wallet();
    m.crown();
    assert_eq!(m.court(), 200_000);
    let c = m.sim.context_mut().world.get_mut::<Coinage>();
    c.path_target.fill(0);
    let suspend = |m: &mut Market, flag| {
        let world = &mut m.sim.context_mut().world;
        world.get_mut::<Credibility>().in_emergency_this_week[m.nation] = flag;
    };
    suspend(&mut m, 1);
    m.crown();
    assert_eq!((m.wallet(), m.court()), (wallet, 200_000));
    suspend(&mut m, 0);
    m.crown();
    assert_eq!((m.wallet(), m.court()), (wallet, 200_000 - 10_000));
    assert_eq!(
        m.sim
            .world()
            .get::<MarketStore>()
            .owned_by(m.cell, Account::BankReserve(m.nation as i32)),
        1
    );
}

#[test]
fn mint_buys_and_melts_a_cheap_piece() {
    for (short, price, paid) in [
        (false, 10_000, 11_520),
        (false, 11_520, 11_520),
        (false, 11_521, 0),
        (true, 13_680, 13_680),
        (true, 13_681, 0),
    ] {
        let mut m = market(short, price);
        m.offer(Account::Noble(m.node as i32));
        let wallet = m.wallet();
        let initial = m.sim.world().get::<Coinage>();
        let start = initial.bullion[ARGEN][m.nation] * 1000 + initial.carry[ARGEN][m.nation];
        MintBidSystem.execute(m.sim.context_mut()).unwrap();
        let world = m.sim.world();
        let n = m.nation;
        let c = world.get::<Coinage>();
        let bought = i64::from(paid > 0);
        assert_eq!(wallet - m.wallet(), paid);
        assert_eq!(c.spent_on_metal[n], paid);
        assert_eq!(c.melted[ARGEN][n], 1800 * bought);
        assert_eq!(
            c.bullion[ARGEN][n] * 1000 + c.carry[ARGEN][n] - start,
            1800 * bought
        );
        assert_eq!(world.get::<MetalFlows>().melt_loss[ARGEN], 200 * bought);
    }
}

#[test]
fn the_court_is_paid_from_the_purse() {
    let mut m = market(false, 10_000);
    m.with_target();
    // A budget of 20,000: room for both pieces on offer.
    fill_purse(&mut m.sim, m.nation, 200_000);
    let state = Account::BankReserve(m.nation as i32);
    m.offer(state);
    m.offer(Account::Noble(m.node as i32));
    let wallet = m.wallet();
    let over = raw_excess_of(&m.sim, m.nation);
    assert!(over >= 0);
    take_from_wallet(&mut m.sim, m.nation, over + 1);
    m.crown();
    assert_eq!(m.court_paid(), 0, "one coin under the target");
    pay_tax(&mut m.sim, m.nation, over + 1);
    m.crown();
    assert_eq!(m.court_paid(), 10_000);
    assert_eq!((m.wallet(), m.court()), (wallet, 390_000));
    assert_eq!(fiscal(&m.sim).crown_spent[m.nation], 10_000);
    // The nation's own piece is left.
    let left = m.sim.world().get::<MarketStore>().owned_by(m.cell, state);
    assert_eq!(left, 1);
}

#[test]
fn a_court_purchase_lands_in_the_crowns_stock() {
    let mut m = market(false, 10_000);
    let state = Holder::State(m.nation as i32);
    keep(&mut m.sim.context_mut().world, state, m.plate, 3);
    m.offer(Account::Noble(m.node as i32));
    let metal = |m: &Market| [SOLITH, ARGEN].map(|i| fine_outside_coins(m.sim.world(), i));
    let (before, fine) = (m.sim.world().get::<Treasure>().clone(), metal(&m));
    assert_eq!(m.stocks(), (0, 3));
    m.crown();
    assert_eq!(m.stocks(), (1, 3));
    let mut expected = before;
    let row = m.nation * expected.items.len() + expected.items.binary_search(&m.plate).unwrap();
    expected.crown[row] += 1;
    assert_eq!(m.sim.world().get::<Treasure>(), &expected);
    assert_eq!(metal(&m), fine);
}

#[test]
fn the_court_buys_nothing_while_the_nation_is_behind() {
    for behind in [true, false] {
        let mut m = market(false, 10_000);
        m.with_target();
        let n = m.nation;
        m.offer(Account::Noble(m.node as i32));
        if behind {
            push_player_state_bond(&mut m.sim, n, 10_400_000);
        }
        drain_wallet(&mut m.sim, n);
        serve(&mut m.sim);
        assert_eq!(fiscal(&m.sim).arrears[n] > 0, behind);
        let short = -raw_excess_of(&m.sim, n);
        assert!(short > 0);
        pay_tax(&mut m.sim, n, short + 200_000);
        assert!(raw_excess_of(&m.sim, n) >= 0);
        m.crown();
        let paid = if behind { 0 } else { 10_000 };
        assert_eq!(m.court_paid(), paid);
        assert_eq!(fiscal(&m.sim).crown_spent[n], paid);
    }
}

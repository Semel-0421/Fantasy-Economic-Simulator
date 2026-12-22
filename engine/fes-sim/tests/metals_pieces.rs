//! W2a, W4a and W5 on a capital's market.
use crate::common::{
    build_sample,
    metals::{mines, move_coins, rights},
};
use fes_core::QualityGrade::Mid;
use fes_sim::agents::{money_ledger::state_excess, BankState, NobleState};
use fes_sim::economy::CurrencyState;
use fes_sim::economy::{
    coinage::{Coinage, ARGEN, SOLITH},
    markets::consign_sovereign,
    metal_flows::MetalFlows,
    treasure::Treasure,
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
    move_coins(&mut sim, Account::Noble(node as i32), mine, 100);
    move_coins(
        &mut sim,
        Account::BankReserve(nation as i32),
        mine,
        2000 - excess,
    );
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
    fn crown(&mut self) {
        let ctx = self.sim.context_mut();
        crown_purchases(&mut ctx.world, &ctx.services, self.nation);
    }
    fn noble(&mut self) {
        let ctx = self.sim.context_mut();
        noble_purchases(&mut ctx.world, &ctx.services, self.node, 1000);
    }
    fn wallet(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation]
    }
    fn purse(&self) -> i64 {
        self.sim.world().get::<NobleState>().cash[self.node]
    }
}

#[test]
fn noble_spends_a_tenth_of_its_outflow_on_pieces() {
    let mut m = market(false, 100);
    let seller = Account::BankReserve(m.nation as i32);
    m.offer(seller);
    m.offer(seller);
    let ctx = m.sim.context_mut();
    let raw = ctx.services.database.try_get_good("argen", Mid).unwrap().0;
    let core = ctx.services.get::<NodeTable>().core[m.node] as usize;
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(core, raw).unwrap();
    markets.price[cell] = 1;
    assert!(consign_sovereign(ctx, cell, seller, 1, 1));
    let purse = m.purse();
    m.noble();
    let markets = m.sim.world().get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, seller), 1);
    assert_eq!(markets.owned_by(m.cell, seller), 1);
    assert_eq!(m.purse(), purse - 100);
}

#[test]
fn noble_and_crown_buy_each_others_pieces_only_once() {
    let mut m = market(false, 100);
    let noble = Account::Noble(m.node as i32);
    let crown = Account::BankReserve(m.nation as i32);
    m.offer(noble);
    let purse = m.purse();
    let wallet = m.wallet();
    assert!(purse >= 100);
    m.noble();
    assert_eq!(m.purse(), purse);
    m.offer(crown);
    m.noble();
    assert_eq!((m.purse(), m.wallet()), (purse - 100, wallet + 100));
    m.crown();
    assert_eq!((m.purse(), m.wallet()), (purse, wallet));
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
        200
    );
}

#[test]
fn crown_buys_pieces_only_at_its_bullion_target() {
    let mut m = market(true, 100);
    m.offer(Account::BankReserve(m.nation as i32));
    m.offer(Account::Noble(m.node as i32));
    let wallet = m.wallet();
    m.crown();
    let c = m.sim.context_mut().world.get_mut::<Coinage>();
    c.path_target.fill(0);
    c.suspended[m.nation] = true;
    m.crown();
    assert_eq!(m.wallet(), wallet);
    m.sim.context_mut().world.get_mut::<Coinage>().suspended[m.nation] = false;
    m.crown();
    assert_eq!(m.wallet(), wallet - 100);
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
        (false, 100, 115),
        (false, 115, 115),
        (false, 116, 0),
        (true, 136, 136),
        (true, 137, 0),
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

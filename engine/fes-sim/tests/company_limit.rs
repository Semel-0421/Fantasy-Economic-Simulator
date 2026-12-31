//! The sale period of a stopped company and the auction of a workshop under a hold (NC26).
use crate::common::companies::{add_workshop, families, plant, Plant, WORKSHOP};
use crate::common::credibility::records_since;
use crate::common::metals::set_turn;
use crate::common::{build_sample, clear_market_cell, coin_gap, market_seller};
use crate::company_bankruptcy::carriage;
use fes_sim::agents::companies::{Companies, CompanyState::Bankrupt};
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::groups::KIND_CLOSED_COMPANY;
use fes_sim::agents::intermediation::SettlementStatus;
use fes_sim::agents::{AuctionTable, BondTable, ContractTable, FacilityTable, GroupTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::companies::set_state;
use fes_sim::world::node_currency;
use fes_sim::{Simulation, TurnPipeline};

const STOP: i32 = 8;
const LIMIT: i32 = STOP + 52;

fn stopped(coins: i64) -> (Simulation, i32, i32) {
    let mut sim = build_sample(&[
        "company.sale_years,1",
        "market.storage_permille_per_week,100",
    ]);
    let family = families(&sim).next().unwrap();
    let seat = sim.world().get::<GroupTable>().node[family as usize];
    let group = plant(
        &mut sim,
        seat,
        Plant {
            cash: coins,
            ..Plant::default()
        },
    );
    set_turn(&mut sim, STOP);
    set_state(&mut sim.context_mut().world, group, Bankrupt, STOP);
    (sim, group, seat)
}

fn step(sim: &mut Simulation) {
    let gap = coin_gap(sim);
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
    assert_eq!(coin_gap(sim), gap);
}

fn closed(sim: &Simulation, group: i32) {
    assert!(sim.world().get::<Companies>().get(group).is_none());
    assert_eq!(
        sim.world().get::<GroupTable>().kind[group as usize],
        KIND_CLOSED_COMPANY
    );
    assert_eq!(Account::Group(group).spendable(sim.world()), Some(0));
}

#[test]
fn a_facility_nobody_buys_ends_the_wait_after_its_years() {
    let (mut sim, group, seat) = stopped(80);
    let shop = add_workshop(&mut sim, seat, group, WORKSHOP);
    step(&mut sim);
    let shop_title = |sim: &Simulation| {
        let f = sim.world().get::<FacilityTable>();
        (f.owner[shop], f.group[shop])
    };
    assert_eq!(shop_title(&sim), (OWNER_BANK, group));
    set_turn(&mut sim, LIMIT - 1);
    step(&mut sim);
    assert_eq!(shop_title(&sim), (OWNER_BANK, group));
    step(&mut sim);
    assert_eq!(shop_title(&sim), (OWNER_BANK, -1));
    assert!(sim
        .world()
        .get::<AuctionTable>()
        .facility
        .contains(&(shop as i32)));
    closed(&sim, group);
}

#[test]
fn a_workshop_freed_after_the_limit_has_one_whole_auction() {
    let (mut sim, group, seat) = stopped(0);
    let shop = add_workshop(&mut sim, seat, group, WORKSHOP);
    let work = Account::Facility(shop as i32);
    let currency = node_currency(sim.context().services.get(), seat);
    let terms = carriage(work, currency);
    sim.context_mut()
        .world
        .get_mut::<ContractTable>()
        .intermediation
        .carriage
        .insert(11, terms);
    set_turn(&mut sim, LIMIT);
    step(&mut sim);
    assert_eq!(sim.world().get::<FacilityTable>().owner[shop], OWNER_NPC);
    let release = sim.turn();
    let terms = sim
        .context_mut()
        .world
        .get_mut::<ContractTable>()
        .intermediation
        .carriage
        .get_mut(&11)
        .unwrap();
    terms.closed_turn = Some(release);
    terms.status = SettlementStatus::Closed;
    terms.delivered_units = terms.signed_units;
    step(&mut sim);
    let due = release + sim.context().services.database.config.auction_weeks;
    let shops = sim.world().get::<FacilityTable>();
    assert_eq!((shops.owner[shop], shops.group[shop]), (OWNER_BANK, group));
    set_turn(&mut sim, due - 1);
    step(&mut sim);
    assert_eq!(sim.world().get::<FacilityTable>().group[shop], group);
    step(&mut sim);
    assert_eq!(sim.world().get::<FacilityTable>().group[shop], -1);
    closed(&sim, group);
}

#[test]
fn unsold_stock_owes_storage_before_bonds_and_leaves_no_fee_account() {
    let (mut sim, group, seat) = stopped(40);
    let seller = Account::Group(group);
    let keeper = market_seller(&mut sim, seat as usize);
    set_turn(&mut sim, LIMIT);
    let world = &mut sim.context_mut().world;
    let market = world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[seat as usize] as usize;
    clear_market_cell(market, cell);
    market.price[cell] = 20;
    assert!(market.consign_owned(cell, seller, 10));
    world.get_mut::<BondTable>().add(group, seat, 50);
    let start = world.journal.records().len();
    step(&mut sim);
    closed(&sim, group);
    let transfers = records_since(&sim, start);
    let sent = transfers
        .into_iter()
        .filter(|r| r.0 == seller)
        .collect::<Vec<_>>();
    assert_eq!(
        sent,
        [
            (seller, keeper, 20, TransferKind::StorageFee),
            (
                seller,
                Account::Households(seat),
                20,
                TransferKind::BondRedeem
            )
        ]
    );
    let losses = sim
        .world()
        .journal
        .accruals()
        .iter()
        .filter(|a| a.payer == keeper && a.payee == seller && a.kind == TransferKind::WriteOff);
    assert_eq!(losses.count(), 0);
}

#[test]
fn an_unsold_plot_follows_the_other_goods_at_the_limit() {
    use fes_sim::agents::land::{ClosedPlot, LandState};
    let (mut sim, group, seat) = stopped(40);
    let n = seat as usize;
    let land = sim.context_mut().world.get_mut::<LandState>();
    land.used[n] += 1;
    land.plots[n] += 1;
    land.closed.push(ClosedPlot {
        node: seat,
        since: STOP,
        owner: Account::Group(group),
        facility: -1,
        reserved: false,
        estate_week: -1,
    });
    step(&mut sim);
    assert!(sim.world().get::<Companies>().get(group).is_some());
    set_turn(&mut sim, LIMIT);
    step(&mut sim);
    closed(&sim, group);
    assert_eq!(
        sim.world().get::<LandState>().closed[0].owner,
        Account::Households(seat)
    );
}

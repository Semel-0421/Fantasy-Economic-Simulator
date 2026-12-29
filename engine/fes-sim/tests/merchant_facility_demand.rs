//! Merchants count the input demand of production facilities (user, 2026-12-22): grain cheap in
//! one market, a facility short of grain in the next one with only its own demand for it and no
//! dealer that can buy. A merchant carries the grain, consigns it on the shelf under its title
//! (lead's answer 1), and the facility buys it there in its weekly run, paying the merchant;
//! coins stay conserved and no grain is made on the way. The merchant never loads or leaves more
//! than the facilities lack, with or without a dealer at the facilities' market, and adds nothing
//! to stock that already lies there unsold.
use crate::common;

use common::{build_written_roads, coin_gap};
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::credit::issue_bill;
use fes_sim::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_GUILD, KIND_WHOLESALER};
use fes_sim::agents::production::demand::FacilityDemand;
use fes_sim::agents::{
    AgentTable, BillRoom, CargoTable, ContractTable, FacilityTable, GroupTable, InputStore,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, GoodsRecord, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable, RouteTable};
use fes_sim::Simulation;

const PLENTY: i64 = 1_000_000;
const MODE_MANUAL: u8 = 0;
const MERCHANT_HOLDER_BASE: i32 = 2 << 28;

/// What a scene differs in.
#[derive(Clone, Copy)]
struct Setup {
    /// The cash of every grain-using facility.
    facility_cash: i64,
    /// A funded dealer at the facilities' market.
    dealer_there: bool,
    /// Mid grain lying unsold at the facilities' market under another merchant's title.
    unsold_there: i32,
    /// The merchant starts at the facilities' market with this much Mid grain aboard.
    aboard_there: i32,
}

const PAYING: Setup = Setup {
    facility_cash: PLENTY,
    dealer_there: false,
    unsold_there: 0,
    aboard_there: 0,
};

/// Grain units of one turn.
#[derive(Clone, Copy, Debug, Default)]
struct Turn {
    /// The merchant bought.
    bought: i64,
    /// Facilities bought from the merchant.
    used: i64,
    /// The merchant sold to anyone else.
    sold: i64,
    /// The merchant left on the shelf of the facilities' market.
    consigned: i64,
    /// The facilities lacked at their market when the merchants weighed the week.
    lacked: i64,
    /// The merchant sold to the dealer of the facilities' market.
    to_dealer: i64,
    /// Facilities bought from that dealer.
    from_dealer: i64,
}

impl Turn {
    fn count(&mut self, g: &GoodsRecord, merchant: Account, dealer: Option<Account>) {
        if g.buyer == merchant {
            self.bought += g.qty;
        }
        let by_facility = matches!(g.buyer, Account::Facility(_));
        if g.seller != merchant {
            self.from_dealer += i64::from(by_facility && Some(g.seller) == dealer) * g.qty;
            return;
        }
        if by_facility {
            self.used += g.qty;
        } else {
            self.sold += g.qty;
            self.to_dealer += i64::from(Some(g.buyer) == dealer) * g.qty;
        }
    }
}

struct Scene {
    sim: Simulation,
    /// Grain, every grade.
    grain: [i32; QualityGrade::COUNT],
    a: usize,
    here: i32,
    there: i32,
}

fn grain_ids(sim: &Simulation) -> [i32; QualityGrade::COUNT] {
    let db = &sim.context().services.database;
    let mid = db
        .try_get_good("grain", QualityGrade::Mid)
        .expect("grain")
        .0;
    let base = mid - mid % QualityGrade::COUNT as i32;
    std::array::from_fn(|g| base + g as i32)
}

/// `node` and the markets above it: where a facility at `node` may buy.
fn reach_of(nodes: &NodeTable, node: i32) -> Vec<i32> {
    let mut up = vec![node];
    let mut n = nodes.parent[node as usize];
    while n >= 0 {
        up.push(n);
        n = nodes.parent[n as usize];
    }
    up
}

/// Takes every lot off `cell`'s shelf.
fn empty_cell(markets: &mut MarketStore, cell: usize) {
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
}

impl Scene {
    /// A grain-using facility, a market one short road away that sells grain, and one merchant
    /// row there; every other row stands still.
    fn new(setup: Setup) -> Self {
        let mut sim = build_written_roads(&[
            "lod.mode,1",
            "trail.max_per_place,0", // the scene is laid out along the roads
            "merchants.must_act,0",
            // No facility request is posted, so only the shelf carries the facility's demand.
            "request.facility_upkeep_floor_weeks,1000000",
        ]);
        sim.step().expect("step"); // LOD is set on the first turn
        let grain = grain_ids(&sim);
        let ctx = sim.context();
        let db = &ctx.services.database;
        let (nodes, routes) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<RouteTable>(),
        );
        let markets = ctx.world.get::<MarketStore>();
        let facilities = ctx.world.get::<FacilityTable>();
        let uses_grain = |f: usize| {
            let recipe = &db.recipes[db.facilities[facilities.def_index[f] as usize]
                .method(db.era())
                .recipe];
            recipe
                .inputs
                .iter()
                .any(|line| GoodId(line.good.0).base_index() == GoodId(grain[0]).base_index())
        };
        let (facility, route) = (0..facilities.count())
            .filter(|&f| uses_grain(f) && facilities.level[f] > 0)
            .find_map(|f| {
                let there = facilities.node[f];
                (0..routes.count())
                    .find(|&r| {
                        let from = routes.from[r] as usize;
                        // Facilities buy in their own node and the markets above it.
                        routes.to[r] == there
                            && !reach_of(nodes, there).contains(&(from as i32))
                            && nodes.continent[from] == nodes.continent[there as usize]
                            && routes.travel_turns[r] <= 2
                            && markets.carries(from, grain[QualityGrade::Mid as usize])
                    })
                    .map(|r| (f, r))
            })
            .expect("a grain-using facility one short road from a grain market");
        let (here, there) = (routes.from[route], routes.to[route]);
        let agents = ctx.world.get::<AgentTable>();
        let groups = ctx.world.get::<GroupTable>();
        let contracts = ctx.world.get::<ContractTable>();
        let state = &contracts.intermediation;
        let a = (0..agents.count())
            .find(|&a| {
                let row = a as i32;
                let group = agents.group[a];
                agents.owner[a] == OWNER_NPC
                    && (group < 0 || groups.kind[group as usize] == KIND_COMPANY)
                    && !state.employment.contains_key(&row)
                    && !state.loads.contains_key(&row)
                    && !state.shipments.values().any(|s| s.carrying_row == row)
                    && !contracts.detailed_carriage.values().any(|c| c.row == row)
                    && !state
                        .carriage
                        .values()
                        .any(|c| c.carrier == Account::Merchant(row))
                    && !state.agencies.values().any(|c| c.agent_row == row)
                    && !contracts.seller.contains(&row)
                    && !contracts.buyer.contains(&row)
            })
            .expect("an unbooked NPC row trading on its own account");
        let _ = facility;
        let mut scene = Self {
            sim,
            grain,
            a,
            here,
            there,
        };
        scene.stage(setup);
        scene
    }

    fn stage(&mut self, setup: Setup) {
        self.sim.context_mut().schedule = fes_sim::schedule::TierSchedule::every_turn();
        let there = self.there;
        let parents = reach_of(self.sim.context().services.get::<NodeTable>(), there);
        assert!(
            !parents.contains(&self.here),
            "the grain market is outside the facility's reach"
        );
        self.stage_merchant(setup);
        self.stage_facilities(setup);
        self.stage_shelves(setup, &parents);
        let groups = self.sim.context_mut().world.get_mut::<GroupTable>();
        let dealer_at = |groups: &GroupTable, g: usize, node: i32| {
            groups.kind[g] == KIND_WHOLESALER && groups.node[g] == node
        };
        if setup.dealer_there && !(0..groups.count()).any(|g| dealer_at(groups, g, there)) {
            groups.add_wholesaler(there);
        }
        for g in (0..groups.count()).filter(|&g| groups.kind[g] == KIND_WHOLESALER) {
            // No dealer that can buy at the facilities' market, unless the scene asks for one.
            let dealer = setup.dealer_there && groups.node[g] == there;
            let funded = dealer || !parents.contains(&groups.node[g]);
            groups.cash[g] = if funded { PLENTY } else { 0 };
        }
    }

    /// Only row `a` acts: at `here` with coins and no cargo, or at `there` with grain aboard.
    fn stage_merchant(&mut self, setup: Setup) {
        let (a, here, there) = (self.a, self.here, self.there);
        let mid = self.grain[QualityGrade::Mid as usize];
        let w = &mut self.sim.context_mut().world;
        let agents = w.get_mut::<AgentTable>();
        agents.mode.fill(MODE_MANUAL);
        agents.mode[a] = MODE_AUTOMATED;
        agents.node[a] = if setup.aboard_there > 0 { there } else { here };
        agents.home[a] = here;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.cash[a] = PLENTY;
        let cargo = w.get_mut::<CargoTable>();
        cargo.clear(MERCHANT_HOLDER_BASE + a as i32);
        if setup.aboard_there > 0 {
            cargo.change(MERCHANT_HOLDER_BASE + a as i32, mid, setup.aboard_there);
        }
    }

    /// No farm feeds the facilities (every grain maker is closed), and the grain users hold no
    /// grain and the scene's cash.
    fn stage_facilities(&mut self, setup: Setup) {
        let grain = self.grain;
        let (farms, users): (Vec<usize>, Vec<usize>) = {
            let ctx = self.sim.context();
            let db = &ctx.services.database;
            let facilities = ctx.world.get::<FacilityTable>();
            let is_grain = |good: i32| GoodId(good).base_index() == GoodId(grain[0]).base_index();
            let recipe = |i: usize| {
                &db.recipes[db.facilities[facilities.def_index[i] as usize]
                    .method(db.era())
                    .recipe]
            };
            let makes = |i: &usize| recipe(*i).outputs.iter().any(|line| is_grain(line.good.0));
            let uses = |i: &usize| recipe(*i).inputs.iter().any(|line| is_grain(line.good.0));
            (
                (0..facilities.count()).filter(makes).collect(),
                (0..facilities.count()).filter(uses).collect(),
            )
        };
        let w = &mut self.sim.context_mut().world;
        let store = w.get_mut::<InputStore>();
        for (&f, good) in users
            .iter()
            .flat_map(|f| grain.iter().map(move |&g| (f, g)))
        {
            store.clear(f, good);
        }
        let facilities = w.get_mut::<FacilityTable>();
        for farm in farms {
            facilities.level[farm] = 0;
        }
        for f in users {
            facilities.cash[f] = setup.facility_cash;
        }
    }

    /// No grain anywhere the facilities may buy, but the scene's unsold lot; cheap grain at
    /// `here`, sold by a dealer founded for the test.
    fn stage_shelves(&mut self, setup: Setup, parents: &[i32]) {
        let (a, here, there) = (self.a, self.here, self.there);
        let (grain, mid) = (self.grain, self.grain[QualityGrade::Mid as usize]);
        let w = &mut self.sim.context_mut().world;
        let seller = Account::Group(w.get_mut::<GroupTable>().add_wholesaler(here));
        let markets = w.get_mut::<MarketStore>();
        let cells = parents
            .iter()
            .flat_map(|&node| grain.map(|good| (node, good)));
        for (node, good) in cells {
            if let Some(cell) = markets.try_find_cell(node as usize, good) {
                empty_cell(markets, cell);
                markets.price[cell] = 10;
            }
        }
        let cell = markets
            .try_find_cell(here as usize, mid)
            .expect("grain at here");
        markets.price[cell] = 3;
        assert!(markets.consign_owned(cell, seller, 400));
        if setup.unsold_there > 0 {
            let cell = markets
                .try_find_cell(there as usize, mid)
                .expect("grain at there");
            let other = Account::Merchant(i32::from(a == 0));
            assert!(markets.consign_owned(cell, other, setup.unsold_there));
        }
    }

    /// Units the facilities lack of grain in the cells of their market this week.
    fn lacked_there(&self) -> i64 {
        let ctx = self.sim.context();
        let markets = ctx.world.get::<MarketStore>();
        let Some(demand) = ctx.services.try_get::<FacilityDemand>() else {
            return 0;
        };
        self.grain
            .iter()
            .filter_map(|&good| markets.try_find_cell(self.there as usize, good))
            .map(|cell| demand.lacked(cell))
            .sum()
    }

    /// Pledges `units` of the owner's grain at `node` for each face, all due now, with a guild made
    /// for it, and leaves the owner without a coin.
    fn pledge_grain(&mut self, owner: Account, node: i32, units: i32, faces: &[i64]) -> Account {
        let mid = self.grain[QualityGrade::Mid as usize];
        let ctx = self.sim.context_mut();
        let banks = ctx.services.get::<NodeBanks>();
        let nation = banks.nation_of(ctx.services.get::<NodeTable>(), node);
        ctx.world.get_mut::<BillRoom>().room[nation as usize] = 1_000;
        let groups = ctx.world.get_mut::<GroupTable>();
        let guild = groups.add(KIND_GUILD, node, -1, 1_000, false);
        let Account::Merchant(row) = owner else {
            unreachable!()
        };
        ctx.world.get_mut::<AgentTable>().group[row as usize] = guild;
        let lender = Account::Group(guild);
        let markets = ctx.world.get::<MarketStore>();
        let cell = markets.try_find_cell(node as usize, mid).unwrap();
        for &face in faces {
            assert!(issue_bill(ctx, cell, owner, lender, units, face, true).is_some());
        }
        let turn = ctx.turn();
        for bill in &mut ctx.world.get_mut::<BillRoom>().secured {
            bill.due = turn;
        }
        ctx.world.get_mut::<AgentTable>().cash[row as usize] = 0;
        lender
    }

    fn paid_on_bills(&self, borrower: Account, lender: Account) -> i64 {
        let legs = self.sim.world().journal.records().iter();
        legs.filter(|r| (r.payer, r.payee) == (borrower, lender))
            .filter(|r| matches!(r.kind, TransferKind::Repay | TransferKind::Interest))
            .map(|r| r.amount)
            .sum()
    }

    fn dealer_there(&self) -> Option<Account> {
        let groups = self.sim.world().get::<GroupTable>();
        (0..groups.count())
            .find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == self.there)
            .map(|g| Account::Group(g as i32))
    }

    /// The owner of the scene's unsold grain.
    fn other_merchant(&self) -> Account {
        Account::Merchant(i32::from(self.a == 0))
    }

    /// What the merchant has on the shelf there, the grain it pledged for a bill included:
    /// facilities buy that too.
    fn merchant_units_there(&self) -> i64 {
        let markets = self.sim.world().get::<MarketStore>();
        let merchant = Account::Merchant(self.a as i32);
        let there = |good| markets.try_find_cell(self.there as usize, good);
        let cells = self.grain.map(there);
        markets
            .titled_lots()
            .filter(|(cell, lot)| lot.owner == merchant && cells.contains(&Some(*cell)))
            .map(|(_, lot)| i64::from(lot.units))
            .sum()
    }

    fn carried(&self) -> i64 {
        let cargo = self.sim.world().get::<CargoTable>();
        let holder = MERCHANT_HOLDER_BASE + self.a as i32;
        (0..cargo.count())
            .filter(|&r| cargo.holders()[r] == holder && self.is_grain(cargo.goods()[r]))
            .map(|r| i64::from(cargo.quantities()[r]))
            .sum()
    }

    fn is_grain(&self, good: i32) -> bool {
        self.grain.contains(&good)
    }

    /// Plays `turns` turns and returns each one's grain units, checking every turn that coins are
    /// kept and that the merchant neither loads nor leaves at the facilities' market more than
    /// the facilities lack.
    fn play(&mut self, turns: i32) -> Vec<Turn> {
        let merchant = Account::Merchant(self.a as i32);
        let dealer = self.dealer_there();
        let gap = coin_gap(&self.sim);
        let mut out = Vec::new();
        for t in 0..turns {
            let start = self.sim.world().journal.goods().len();
            let shelf = self.merchant_units_there();
            self.sim.step().expect("step");
            assert_eq!(coin_gap(&self.sim), gap, "coins kept, turn {t}");
            let mut turn = Turn {
                lacked: self.lacked_there(),
                ..Turn::default()
            };
            let goods = &self.sim.world().journal.goods()[start..];
            for g in goods.iter().filter(|g| self.is_grain(g.good)) {
                turn.count(g, merchant, dealer);
            }
            // Facilities buy before the merchants act, so what left the shelf was there before.
            turn.consigned = (self.merchant_units_there() - (shelf - turn.used)).max(0);
            assert!(
                turn.bought <= turn.lacked,
                "turn {t}: loaded no more than the lack: {turn:?}"
            );
            assert!(
                turn.consigned + turn.to_dealer <= turn.lacked,
                "turn {t}: left no more than the lack: {turn:?}"
            );
            out.push(turn);
        }
        out
    }
}

fn total(turns: &[Turn], of: impl Fn(&Turn) -> i64) -> i64 {
    turns.iter().map(of).sum()
}

#[test]
fn a_merchant_consigns_grain_for_a_facility_without_a_dealer() {
    let mut scene = Scene::new(PAYING);
    let turns = scene.play(10);
    let (bought, used) = (total(&turns, |t| t.bought), total(&turns, |t| t.used));
    assert!(total(&turns, |t| t.consigned) > 0, "grain was consigned");
    assert!(used > 0, "the facilities bought the consigned grain");
    let left = scene.merchant_units_there() + scene.carried();
    let sold = total(&turns, |t| t.sold);
    assert!(
        used + sold + left <= bought,
        "no grain is made on the way: {used} + {sold} + {left} > {bought}"
    );
}

#[test]
fn with_a_dealer_there_the_facilities_still_get_no_more_than_they_lack() {
    let mut scene = Scene::new(Setup {
        dealer_there: true,
        aboard_there: 300,
        ..PAYING
    });
    assert!(scene.dealer_there().is_some());
    // `play` holds consigned units plus units sold to the dealer within the lack every turn.
    let turns = scene.play(3);
    let delivered = total(&turns, |t| t.consigned + t.sold);
    assert!(delivered > 0, "the merchant left grain there: {turns:?}");
    assert!(
        total(&turns, |t| t.used + t.from_dealer) > 0 || scene.merchant_units_there() > 0,
        "the facilities find the grain on the shelf: {turns:?}"
    );
}

#[test]
fn no_trip_for_facilities_that_cannot_pay() {
    let mut scene = Scene::new(Setup {
        facility_cash: 0,
        ..PAYING
    });
    let turns = scene.play(1);
    assert_eq!(
        (
            turns[0].lacked,
            turns[0].bought,
            scene.merchant_units_there()
        ),
        (0, 0, 0),
        "no lack is counted without the cash to pay, and nothing is carried"
    );
}

#[test]
fn a_merchant_adds_nothing_to_grain_lying_unsold_there() {
    let mut scene = Scene::new(Setup {
        unsold_there: 300,
        ..PAYING
    });
    let turns = scene.play(2);
    assert_eq!(
        (total(&turns, |t| t.bought), scene.merchant_units_there()),
        (0, 0),
        "the unsold grain covers the facilities' need: {turns:?}"
    );
}

#[test]
fn a_unit_on_the_shelf_covers_the_lack_of_one_facility_only() {
    let lacked = |unsold_there| {
        let mut scene = Scene::new(Setup {
            unsold_there,
            ..PAYING
        });
        scene.play(1)[0].lacked
    };
    let (bare, some) = (lacked(0), lacked(9));
    assert!(
        bare > 9,
        "the facilities lack more than the shelf holds: {bare}"
    );
    assert_eq!(bare - some, 9, "nine units on offer take nine off the lack");
}

/// The review's scene in small: a carrier without a coin whose grain lies pledged behind two bills
/// that are due, no dealer there, and a facility short of grain.
#[test]
fn a_facility_buys_pledged_grain_and_the_bills_of_a_penniless_carrier_close() {
    let mut scene = Scene::new(Setup {
        unsold_there: 20,
        ..PAYING
    });
    let carrier = scene.other_merchant();
    let lender = scene.pledge_grain(carrier, scene.there, 10, &[40, 30]);
    let gap = coin_gap(&scene.sim);
    // The mill buys once the shelf, with the other merchant's grain, covers a whole batch.
    for turn in 0..4 {
        scene.sim.step().unwrap();
        assert_eq!(coin_gap(&scene.sim), gap, "coins kept, turn {turn}");
    }
    let world = scene.sim.world();
    let sold = |g: &&GoodsRecord| g.seller == carrier && matches!(g.buyer, Account::Facility(_));
    let units: i64 = world
        .journal
        .goods()
        .iter()
        .filter(sold)
        .map(|g| g.qty)
        .sum();
    assert_eq!(units, 20, "the facilities took the pledged lot");
    let paid = scene.paid_on_bills(carrier, lender);
    assert_eq!(paid, 70, "the faces, to the coin");
    let bills = &world.get::<BillRoom>().secured;
    assert!(bills.iter().all(|bill| bill.borrower != carrier));
}

#[test]
fn a_merchant_that_loads_pledged_grain_pays_the_bill_on_it() {
    let mut scene = Scene::new(PAYING);
    let (here, mid) = (scene.here, scene.grain[QualityGrade::Mid as usize]);
    let owner = scene.other_merchant();
    let Account::Merchant(row) = owner else {
        unreachable!()
    };
    let world = &mut scene.sim.context_mut().world;
    world.get_mut::<AgentTable>().home[row as usize] = here;
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(here as usize, mid).unwrap();
    empty_cell(markets, cell);
    assert!(markets.consign_owned(cell, owner, 400));
    let lender = scene.pledge_grain(owner, here, 400, &[500]);
    let gap = coin_gap(&scene.sim);
    scene.sim.step().unwrap();
    assert_eq!(coin_gap(&scene.sim), gap, "coins kept");
    let world = scene.sim.world();
    let loaded = |g: &&GoodsRecord| {
        (g.seller, g.buyer, g.good) == (owner, Account::Merchant(scene.a as i32), mid)
    };
    let price: i64 = world
        .journal
        .goods()
        .iter()
        .filter(loaded)
        .map(|g| g.value)
        .sum();
    assert!(price > 0, "the merchant loaded the pledged grain");
    let paid = scene.paid_on_bills(owner, lender);
    assert!(paid >= price.min(500), "{paid} of {price} reached the bill");
}

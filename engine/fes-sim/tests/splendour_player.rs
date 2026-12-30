//! The player puts goods on show (splendour design SR5).
use crate::common::land::{node, EAST, MIDDLE, WEST};
use crate::common::metals::assert_physical_balance;
use crate::common::splendour::Show;
use crate::common::{build_sample, clear_market_cell, market_seller, trade_market};
use crate::systems_banks::{borrow, of, own_city_facility, place_at, refs, run_until, CITY, QUIET};
use fes_core::QualityGrade::{self, Best, High, Low, Mid};
use fes_core::{GoodId, WorldLevel};
use fes_sim::agents::balance_sheet::collateral_value;
use fes_sim::agents::bank_system::{CollateralKind, CollateralSeized};
use fes_sim::agents::cargo::{show_holder, show_place_of, PLAYER_CART};
use fes_sim::agents::groups::KIND_WHOLESALER;
use fes_sim::agents::player::{PlayerState, Walk};
use fes_sim::agents::splendour::{figure, worth, Host, Splendour};
use fes_sim::agents::{CargoTable, GroupTable};
use fes_sim::commands::show::{GoodsShown, ShowGoods, TakeBackTreasure};
use fes_sim::economy::markets::LotMark;
use fes_sim::economy::metal_flows::MetalFlows;
use fes_sim::economy::pricing::luxury_share;
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::losses::CarryingLossCause;
use fes_sim::stats::Account;
use fes_sim::testing::{eras::set_base_price, names};
use fes_sim::views::{on_show, OnShow};
use fes_sim::world::NodeTable;
use fes_sim::{Command, PlayerCommand, RejectCode, SimEventRecord as E, Simulation};

const SILK: &str = "luneth_silk";
const PLATE: &str = "argen_plate";
const SOLITH: &str = "solith";

/// The player in West City with an empty cart, in a land where no system runs.
struct Stage {
    show: Show,
}

impl Stage {
    fn new() -> Self {
        Self::with(&[])
    }

    fn with(rows: &[&str]) -> Self {
        let mut show = Show::with(rows);
        show.world().get_mut::<CargoTable>().clear(PLAYER_CART);
        let mut stage = Self { show };
        stage.stand(WEST);
        stage
    }

    fn stand(&mut self, place: &str) {
        let at = self.show.at(place);
        self.show.world().get_mut::<PlayerState>().node = at;
    }

    /// Loads units bought at 7 coins each; the good.
    fn load(&mut self, key: &str, grade: QualityGrade, units: i32) -> i32 {
        let good = self.show.good(key, grade).id.0;
        names::load(self.show.world(), (PLAYER_CART, good), (units, None), 7);
        good
    }

    fn order(&mut self, command: &dyn Command) -> Result<(), RejectCode> {
        obey(&mut self.show.sim, command)
    }

    fn show(&mut self, good: i32, quantity: i32) -> Result<(), RejectCode> {
        self.order(&ShowGoods { good, quantity })
    }

    fn take_back(&mut self, good: i32, quantity: i32) -> Result<(), RejectCode> {
        self.order(&TakeBackTreasure { good, quantity })
    }

    fn held(&self, holder: i32, good: i32) -> i32 {
        held(&self.show.sim, holder, good)
    }

    fn on_show(&self, place: &str, good: i32) -> i32 {
        self.held(show_holder(self.show.at(place)), good)
    }

    /// What the player shows in the West and in the East Kingdom.
    fn figures(&self) -> [i64; 2] {
        [0, 1].map(|nation| self.show.figure(Host::Player(nation)))
    }

    fn price(&self, key: &str, grade: QualityGrade) -> i64 {
        i64::from(self.show.good(key, grade).base_price)
    }

    /// What units of a fine good show at so much a thousand of their worth.
    fn shown(&self, key: &str, grade: QualityGrade, units: i64, permille: i64) -> i64 {
        let config = &self.show.sim.context().services.database.config;
        let share = luxury_share(config, self.show.good(key, grade));
        worth(units, self.price(key, grade), share, permille)
    }
}

/// Runs a command at once, if it is allowed.
fn obey(sim: &mut Simulation, command: &dyn Command) -> Result<(), RejectCode> {
    if let Some(reason) = command.validate(sim.context()).reject() {
        return Err(reason.code);
    }
    command.apply(sim.context_mut());
    Ok(())
}

fn held(sim: &Simulation, holder: i32, good: i32) -> i32 {
    let cargo = sim.world().get::<CargoTable>();
    cargo.quantity_of(holder, good)
}

fn loaded(sim: &Simulation) -> Result<Simulation, fes_sim::SimError> {
    let services = &sim.context().services;
    let (db, map) = (&services.database, &services.map);
    Simulation::load((**db).clone(), (**map).clone(), &sim.save())
}

/// The units and the known cost of what `holder` has of a good.
fn costs(sim: &Simulation, holder: i32, good: i32) -> (i32, i64) {
    let lots = sim.world().get::<CargoTable>().basis_lots();
    let own = lots.filter(|&(by, held, _)| (by, held) == (holder, good));
    own.fold((0, 0), |(units, book), (.., lot)| {
        let cost = lot.basis.expect("a known cost").book;
        (units + lot.units, book + cost)
    })
}

#[test]
fn no_other_store_is_a_show() {
    for place in [0, 7, (1 << 28) - 1] {
        assert_eq!(show_place_of(show_holder(place)), Some(place));
    }
    let others = [PLAYER_CART, -1, i32::MIN, i32::MAX, 7 << 28];
    let below = show_holder(0) - 1;
    for holder in others.into_iter().chain([below]) {
        assert_eq!(show_place_of(holder), None, "{holder}");
    }
}

#[test]
fn silk_is_used_up_and_counts_at_once() {
    let mut stage = Stage::new();
    let silk = stage.load(SILK, High, 5);
    let counted = stage.shown(SILK, High, 3, 1000);
    assert!(counted > 0);
    assert_eq!(stage.show(silk, 3), Ok(()));
    assert_eq!(stage.held(PLAYER_CART, silk), 2);
    assert_eq!(stage.on_show(WEST, silk), 0, "nothing is left of it");
    assert_eq!(stage.figures(), [counted, 0]);
    let losses = &stage.show.sim.world().inventory_write_offs().current;
    let booked: Vec<_> = losses.iter().collect();
    let [(key, row)] = booked[..] else {
        panic!("{losses:?}");
    };
    assert_eq!((key.cause, key.good), (CarryingLossCause::Shown, silk));
    assert_eq!(key.node, stage.show.at(WEST));
    assert!(matches!(key.owner, Account::Player(_)) && key.group.is_none());
    assert_eq!((row.known_units, row.legal_cost), (3, 21));
}

/// A name counts for the units under its seal alone, and only while it is held.
#[test]
fn a_sealed_lot_counts_as_named() {
    let mut stage = Stage::new();
    let silk = stage.load(SILK, High, 2);
    let region = stage.show.at("x_n1_r1");
    let base = GoodId(silk).base_index();
    let name = names::grant(stage.show.world(), (region, 0), base);
    let seal = Some(LotMark { name, maker: 0 });
    names::load(stage.show.world(), (PLAYER_CART, silk), (3, seal), 7);
    let config = &stage.show.sim.context().services.database.config;
    let named = config.splendour.named_permille;
    assert!(named > 1000);
    let due = stage.shown(SILK, High, 2, 1000) + stage.shown(SILK, High, 3, named);
    assert_eq!(stage.show(silk, 5), Ok(()));
    assert_eq!(stage.figures(), [due, 0]);
}

#[test]
fn plate_stays_his_and_counts_a_quarter() {
    let mut stage = Stage::new();
    let plate = stage.load(PLATE, Low, 4);
    assert_eq!(stage.show(plate, 3), Ok(()));
    let show = show_holder(stage.show.at(WEST));
    assert_eq!(costs(&stage.show.sim, PLAYER_CART, plate), (1, 7));
    assert_eq!(costs(&stage.show.sim, show, plate), (3, 21));
    let worth = 3 * stage.price(PLATE, Low);
    assert_eq!(stage.figures(), [(worth + 2) / 4, 0]);
    let row = stage.show.row(Host::Player(0));
    assert_eq!((row.used, row.lasting), (0, 0), "it is no purchase");
    let losses = stage.show.sim.world().inventory_write_offs();
    assert!(losses.current.is_empty());
}

#[test]
fn taken_back_it_no_longer_counts() {
    let mut stage = Stage::new();
    let plate = stage.load(PLATE, High, 4);
    assert_eq!(stage.show(plate, 4), Ok(()));
    assert_eq!(stage.take_back(plate, 3), Ok(()));
    let one = stage.price(PLATE, High);
    assert_eq!(stage.figures(), [(one + 2) / 4, 0]);
    assert_eq!(stage.take_back(plate, 9), Ok(()), "all there is");
    assert_eq!(stage.figures(), [0, 0]);
    assert_eq!(costs(&stage.show.sim, PLAYER_CART, plate), (4, 28));
    assert_eq!(stage.take_back(plate, 1), Err(RejectCode::NoStock));
}

#[test]
fn only_where_it_stands_and_only_what_the_cart_holds() {
    let mut stage = Stage::with(&["cargo.cart.max_weight,10", "cargo.cart.max_size,10"]);
    let plate = stage.load(PLATE, Mid, 2);
    assert_eq!(stage.show(plate, 2), Ok(()));
    stage.stand(MIDDLE);
    assert_eq!(stage.take_back(plate, 2), Err(RejectCode::NoStock));
    stage.stand(WEST);
    let others = stage.load(PLATE, High, 3);
    assert_eq!(stage.take_back(plate, 2), Err(RejectCode::CartFull));
    let cargo = stage.show.world().get_mut::<CargoTable>();
    cargo.change(PLAYER_CART, others, -1);
    assert_eq!(stage.take_back(plate, 2), Ok(()));
    assert_eq!(stage.held(PLAYER_CART, plate), 1, "room for one more");
    assert_eq!(stage.on_show(WEST, plate), 1);
}

#[test]
fn a_show_that_can_take_no_more_is_refused() {
    let mut stage = Stage::new();
    let plate = stage.load(PLATE, Mid, 1);
    let full = show_holder(stage.show.at(WEST));
    let cargo = stage.show.world().get_mut::<CargoTable>();
    cargo.change(full, plate, i32::MAX);
    assert_eq!(stage.show(plate, 1), Err(RejectCode::Other));
    assert_eq!(stage.held(PLAYER_CART, plate), 1);
}

#[test]
fn goods_of_this_turn_and_goods_of_others_are_refused() {
    let mut m = trade_market::market(0, 0);
    let fine = |key| {
        let db = &m.sim.context().services.database;
        db.try_get_good(key, High).unwrap().0
    };
    let (silk, plate) = (fine(SILK), fine(PLATE));
    for good in [silk, plate] {
        let seller = market_seller(&mut m.sim, m.node as usize);
        let world = &mut m.sim.context_mut().world;
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(m.node as usize, good).unwrap();
        markets.price[cell] = 1_000;
        clear_market_cell(markets, cell);
        assert!(markets.consign_owned(cell, seller, 3));
        let cargo = world.get_mut::<CargoTable>();
        cargo.change(PLAYER_CART, good, 5);
        for lot in cargo.take_for_owner(PLAYER_CART, good, Account::Player(0), 5) {
            cargo.add_titled_lot(PLAYER_CART, good, Account::Merchant(0), None, lot);
        }
        let show = |quantity| ShowGoods { good, quantity };
        assert_eq!(obey(&mut m.sim, &show(1)), Err(RejectCode::NoStock));

        m.good = good;
        let coins = m.coins();
        let bought = m.buy(3);
        assert_eq!(obey(&mut m.sim, &show(1)), Err(RejectCode::CancelInstead));
        let cargo = m.sim.context_mut().world.get_mut::<CargoTable>();
        cargo.change(PLAYER_CART, good, 2);
        assert_eq!(obey(&mut m.sim, &show(9)), Ok(()), "the two older ones");
        assert_eq!(held(&m.sim, PLAYER_CART, good), 3 + 5);
        assert_eq!(obey(&mut m.sim, &show(1)), Err(RejectCode::CancelInstead));
        let cancel = PlayerCommand::CancelPurchase { receipt: bought };
        assert_eq!(m.now(cancel), Ok(None));
        assert_eq!((held(&m.sim, PLAYER_CART, good), m.coins()), (5, coins));
        assert_eq!(obey(&mut m.sim, &show(1)), Err(RejectCode::NoStock));
    }
    let stands = held(&m.sim, show_holder(m.node), plate);
    assert_eq!(stands, 2);
}

#[test]
fn mid_silk_and_bricks_are_refused_with_the_reason() {
    let mut stage = Stage::new();
    for (key, grade) in [(SILK, Mid), ("brick", Best)] {
        let good = stage.load(key, grade, 2);
        let order = ShowGoods { good, quantity: 1 };
        let reason = order.validate(stage.show.sim.context()).reject().unwrap();
        assert_eq!(reason.text, "Only fine goods and treasure are shown.");
        assert_eq!(stage.held(PLAYER_CART, good), 2);
    }
}

#[test]
fn no_good_and_no_quantity_are_refused() {
    let mut stage = Stage::new();
    let plate = stage.load(PLATE, High, 2);
    assert_eq!(stage.show(plate, 1), Ok(()));
    let goods = stage.show.sim.context().services.database.goods.len();
    for good in [-1, goods as i32] {
        assert_eq!(stage.show(good, 1), Err(RejectCode::Other));
        assert_eq!(stage.take_back(good, 1), Err(RejectCode::Other));
    }
    for quantity in [0, -1, i32::MIN] {
        let refused = Err(RejectCode::InvalidQuantity);
        assert_eq!(stage.show(plate, quantity), refused);
        assert_eq!(stage.take_back(plate, quantity), refused);
    }
    let silk = stage.show.good(SILK, High).id.0;
    assert_eq!(stage.show(silk, 1), Err(RejectCode::NoStock));
}

#[test]
fn not_on_the_way() {
    let mut stage = Stage::new();
    let plate = stage.load(PLATE, High, 2);
    assert_eq!(stage.show(plate, 1), Ok(()));
    let walk = Walk {
        tile: 0,
        region: stage.show.at("x_n1_r1"),
        fee_paid: true,
    };
    let to = stage.show.at(MIDDLE);
    for (walk, destination) in [(Some(walk), -1), (None, to)] {
        let player = stage.show.world().get_mut::<PlayerState>();
        (player.walk, player.travel_destination) = (walk, destination);
        assert_eq!(stage.show(plate, 1), Err(RejectCode::Travelling));
        assert_eq!(stage.take_back(plate, 1), Err(RejectCode::Travelling));
    }
}

#[test]
fn a_show_abroad_counts_abroad() {
    let mut stage = Stage::new();
    let (silk, plate) = (stage.load(SILK, Best, 1), stage.load(PLATE, Mid, 2));
    stage.stand(EAST);
    assert_eq!(stage.show(silk, 1), Ok(()));
    let used = stage.shown(SILK, Best, 1, 1000);
    assert_eq!(stage.figures(), [0, used]);
    assert_eq!(stage.show(plate, 2), Ok(()));
    let kept = (2 * stage.price(PLATE, Mid) + 2) / 4;
    assert_eq!(stage.figures(), [0, used + kept]);
}

#[test]
fn the_view_lists_what_stands_where() {
    let mut stage = Stage::new();
    let (plate, lumps) = (stage.load(PLATE, High, 5), stage.load(SOLITH, Mid, 3));
    let [west, east] = [WEST, EAST].map(|place| stage.show.at(place));
    stage.stand(EAST);
    assert_eq!(stage.show(plate, 4), Ok(()));
    stage.stand(WEST);
    assert_eq!(stage.show(plate, 1), Ok(()));
    assert_eq!(stage.show(lumps, 3), Ok(()));
    let mut due = [(west, lumps, 3), (west, plate, 1), (east, plate, 4)];
    due.sort_unstable();
    let due = due.map(|(place, good, quantity)| OnShow {
        place,
        good,
        quantity,
    });
    assert_eq!(on_show(stage.show.sim.world()), due);
}

/// A town of the sample whose market trades the good, the player there with units of it.
fn exhibitor(config: &[&str], key: &str, units: i32) -> (Simulation, i32) {
    let mut sim = build_sample(config);
    place_at(&mut sim, CITY, 0);
    let db = &sim.context().services.database;
    let good = db.try_get_good(key, High).unwrap().0;
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.clear(PLAYER_CART);
    cargo.change(PLAYER_CART, good, units);
    (sim, good)
}

#[test]
fn the_show_stays_when_he_leaves_and_after_loading() {
    let (mut sim, plate) = exhibitor(QUIET, PLATE, 5);
    let home = node(&sim, CITY);
    let good = plate;
    for quantity in [3, 1] {
        sim.queue(PlayerCommand::ShowGoods { good, quantity }.into_command());
    }
    let turn = sim.turn();
    let events = sim.step().unwrap().events;
    let db = &sim.context().services.database;
    let price = i64::from(db.good(GoodId(plate)).base_price);
    let worth = |units: i64| (units * price + 2) / 4;
    for (quantity, counted) in [(3, worth(3)), (1, worth(4) - worth(3))] {
        let shown = E::GoodsShown(GoodsShown {
            node: home,
            good,
            quantity,
            counted,
            turn,
        });
        assert!(events.contains(&shown), "{shown:?} of {events:?}");
    }

    place_at(&mut sim, "aur_n1_r1_c1_v1", 0);
    let mut again = loaded(&sim).unwrap();
    assert_eq!(again.world_hash(), sim.world_hash());
    for sim in [&mut sim, &mut again] {
        sim.step().unwrap();
        assert_eq!(held(sim, show_holder(home), plate), 4);
        assert_eq!(held(sim, PLAYER_CART, plate), 1);
        let ctx = sim.context();
        let host = Host::Player(0);
        assert_eq!(figure(&ctx.world, &ctx.services, host), worth(4));
        assert_eq!(ctx.world.get::<Splendour>().row(host).sum, 2 * worth(4));
    }
    assert_eq!(again.world_hash(), sim.world_hash());
}

#[test]
fn a_show_of_other_goods_or_at_no_place_is_refused_at_load() {
    let (mut sim, plate) = exhibitor(&[], PLATE, 0);
    let nodes = sim.context().services.get::<NodeTable>();
    let ends = [
        WorldLevel::Continent,
        WorldLevel::Nation,
        WorldLevel::Region,
    ];
    let mut nowhere = ends.map(|level| nodes.level_start(level)).to_vec();
    nowhere.push(nodes.count() as i32);
    let home = node(&sim, CITY);
    let silk = {
        let db = &sim.context().services.database;
        db.try_get_good(SILK, High).unwrap().0
    };
    let mut put = |place: i32, good: i32| {
        let holder = show_holder(place);
        let change = |sim: &mut Simulation, units| {
            let world = &mut sim.context_mut().world;
            world.get_mut::<CargoTable>().change(holder, good, units);
        };
        change(&mut sim, 1);
        let is_sound = loaded(&sim).is_ok();
        change(&mut sim, -1);
        is_sound
    };
    assert!(put(home, plate));
    assert!(!put(home, silk), "fine goods are used up");
    for place in nowhere {
        assert!(!put(place, plate), "{place}");
    }
}

/// A dealer who has the coins for the good and homes to sell it to.
fn dealer_in(sim: &mut Simulation, market: i32, good: i32) -> i32 {
    let world = &mut sim.context_mut().world;
    let groups = world.get_mut::<GroupTable>();
    let dealer = groups.add_wholesaler(market);
    for group in 0..groups.count() {
        let is_dealer = (groups.kind[group], groups.node[group]) == (KIND_WHOLESALER, market);
        if is_dealer {
            groups.cash[group] = 1_000_000 * i64::from(group as i32 == dealer);
        }
    }
    world.get_mut::<HouseholdCash>().cash.fill(50_000);
    let markets = world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(market as usize, good).unwrap();
    markets.good_base_demand[good as usize] = 400;
    set_base_price(markets, good, 1_000);
    markets.price[cell] = 1_000;
    clear_market_cell(markets, cell);
    dealer
}

#[test]
fn the_lender_can_take_it() {
    let (mut sim, plate) = exhibitor(QUIET, PLATE, 2);
    let home = node(&sim, CITY);
    own_city_facility(&mut sim);
    borrow(&mut sim, 2_000);
    let show = ShowGoods {
        good: plate,
        quantity: 2,
    };
    assert_eq!(obey(&mut sim, &show), Ok(()));
    place_at(&mut sim, "aur_n1_r1_c1_v1", 0);
    let dealer = dealer_in(&mut sim, home, plate);
    let own = |sim: &Simulation| {
        let ctx = sim.context();
        let markets = ctx.world.get::<MarketStore>();
        let cell = markets.try_find_cell(home as usize, plate).unwrap();
        let shelf = markets.owned_by(cell, Account::Group(dealer));
        let shown = figure(&ctx.world, &ctx.services, Host::Player(0));
        (held(sim, show_holder(home), plate), shelf, shown > 0)
    };
    assert_eq!(own(&sim), (2, 0, true));
    let grace = sim.context().services.database.config.loan_grace_weeks;
    let mut taken = 0;
    for _ in 0..3 {
        let events = run_until::<CollateralSeized>(&mut sim, grace + 3);
        let seized = of::<CollateralSeized>(&events).into_iter();
        let shows = seized.filter(|s| (s.kind, s.facility) == (CollateralKind::WarehouseCargo, -1));
        taken += shows.count();
        let (left, shelf, _) = own(&sim);
        assert_eq!(left + shelf, 2, "none lost, none sold twice");
    }
    assert!(taken > 0);
    let (left, _, still_shows) = own(&sim);
    assert_eq!((left, still_shows), (0, false));
}

#[test]
fn his_wealth_does_not_change_by_showing_treasure() {
    let (mut sim, plate) = exhibitor(QUIET, PLATE, 3);
    let continent = sim.context().services.get::<NodeTable>().continent[node(&sim, CITY) as usize];
    let wealth = |sim: &Simulation| collateral_value(sim.world(), refs(sim), continent);
    let before = wealth(&sim);
    let show = ShowGoods {
        good: plate,
        quantity: 2,
    };
    assert_eq!(obey(&mut sim, &show), Ok(()));
    assert_eq!(wealth(&sim), before);
    let home = node(&sim, CITY);
    let cargo = sim.context_mut().world.get_mut::<CargoTable>();
    cargo.change(show_holder(home), plate, -2);
    assert!(wealth(&sim) < before, "it is a part of his wealth");
}

#[test]
fn coin_metal_on_show_is_still_counted() {
    let mut stage = Stage::new();
    let lumps = stage.load(SOLITH, High, 10);
    stage.show.world().get_mut::<MetalFlows>().start[0] += 18_000;
    assert_physical_balance(&stage.show.sim, "in the cart");
    let flows = stage.show.sim.world().get::<MetalFlows>().clone();
    assert_eq!(stage.show(lumps, 7), Ok(()));
    assert_eq!(stage.on_show(WEST, lumps), 7);
    assert_physical_balance(&stage.show.sim, "on show");
    assert_eq!(stage.take_back(lumps, 4), Ok(()));
    assert_physical_balance(&stage.show.sim, "in part taken back");
    assert_eq!(*stage.show.sim.world().get::<MetalFlows>(), flows);
}

#[test]
fn the_commands_round_trip() {
    let (good, quantity) = (3, 5);
    for command in [
        PlayerCommand::ShowGoods { good, quantity },
        PlayerCommand::TakeBackTreasure { good, quantity },
    ] {
        let object = command.clone().into_command();
        let back = PlayerCommand::from_command(object.as_ref());
        assert_eq!(back, Some(command));
    }
}

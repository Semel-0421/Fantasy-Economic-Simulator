//! An auction nobody won: who buys, and at which reserve (order S2-C part 3).
use super::auction_title_tests::{map, Rig};
use super::*;
use crate::agents::asset_prices::{households_holder, share_price, short_required, PLAYER_HOLDER};
use crate::agents::banks::pay_into_deposit;
use crate::agents::groups::{KIND_GUILD, KIND_PRIVATE_ENTERPRISE};
use crate::agents::private_banks::deposits::deposit;
use crate::agents::private_banks::fund::fund_holder;
use crate::agents::private_banks::PrivateBanks;
use crate::agents::share_capital::ShareCapital;
use crate::agents::shorts::purse_of_bank;
use crate::agents::{ShareTable, ShortTable};
use crate::commands::bank::Bid;
use crate::commands::{Command, CommandResult};
use crate::SimClock;
use fes_core::WorldLevel;
use fes_data::{MapDef, SimulationConfig};

/// Where a family sits, seen from the rigged facility.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seat {
    Node,
    Nation,
    Continent,
    Abroad,
}

/// The free map with the second region of its first nation as a nation of its own.
pub(crate) fn two_nations() -> MapDef {
    let mut map = map();
    let at = |map: &MapDef, key: &str| map.nodes.iter().position(|node| node.key == key).unwrap();
    let mut nation = map.nodes[at(&map, "aur_n1")].clone();
    nation.key = "aur_n2".into();
    nation.core_key = "aur_n1_r2_c1".into();
    let region = at(&map, "aur_n1_r2");
    map.nodes[region].parent_key = nation.key.clone();
    map.nodes.push(nation);
    map
}

impl Rig {
    /// No family has a coin but those the test founds.
    fn without_buyers() -> Self {
        let mut rig = Self::on(two_nations(), |_| {});
        let world = &mut rig.sim.context_mut().world;
        world.get_mut::<GroupTable>().cash.fill(0);
        rig
    }

    fn seat(&self, seat: Seat) -> i32 {
        let ctx = self.sim.context();
        let (nodes, banks) = (
            ctx.services.get::<NodeTable>(),
            ctx.services.get::<NodeBanks>(),
        );
        let home = ctx.world.get::<FacilityTable>().node[self.f];
        let at = |node: i32| {
            if node == home {
                Seat::Node
            } else if nodes.continent[node as usize] != nodes.continent[home as usize] {
                Seat::Abroad
            } else if banks.nation_of(nodes, node) != banks.nation_of(nodes, home) {
                Seat::Continent
            } else {
                Seat::Nation
            }
        };
        let cities = nodes.level_start(WorldLevel::City)..nodes.count() as i32;
        [home]
            .into_iter()
            .chain(cities)
            .find(|&n| at(n) == seat)
            .unwrap()
    }

    fn group(&mut self, kind: u8, seat: Seat, cash: i64) -> i32 {
        let node = self.seat(seat);
        let world = &mut self.sim.context_mut().world;
        world
            .get_mut::<GroupTable>()
            .add(kind, node, -1, cash, false)
    }

    fn family(&mut self, seat: Seat, cash: i64) -> i32 {
        self.group(KIND_PRIVATE_ENTERPRISE, seat, cash)
    }

    fn auctions(&mut self) -> &mut AuctionTable {
        self.sim.context_mut().world.get_mut::<AuctionTable>()
    }

    /// The auction has been open for `weeks` past its closing turn.
    fn open_for(&mut self, first: i64, weeks: i32) {
        let turn = self.sim.turn();
        let auctions = self.auctions();
        (auctions.reserve_price[0], auctions.closes_turn[0]) = (first, turn - weeks);
    }

    fn buyer(&mut self) -> i32 {
        self.close_due();
        assert!(self.sold());
        self.sim.world().get::<FacilityTable>().group[self.f]
    }

    fn cash(&self, group: i32) -> i64 {
        self.sim.world().get::<GroupTable>().cash[group as usize]
    }
}

fn reserves(first: i64, change: impl FnOnce(&mut SimulationConfig), weeks: &[i32]) -> Vec<i64> {
    let mut config = SimulationConfig::defaults();
    (config.auction_cut_weeks, config.auction_cut_permille) = (4, 100);
    config.auction_floor_permille = 300;
    change(&mut config);
    let mut auctions = AuctionTable::default();
    auctions.closes_turn.push(50);
    auctions.reserve_price.push(first);
    let at = |week: &i32| auctions.reserve_at(0, &config, 50 + week);
    weeks.iter().map(at).collect()
}

#[test]
fn the_reserve_falls_by_steps_to_its_floor() {
    let weeks = [-2, 0, 3, 4, 7, 8, 12, 44, 48, 10_000];
    assert_eq!(
        reserves(1_000, |_| {}, &weeks),
        [1_000, 1_000, 1_000, 900, 900, 810, 729, 312, 300, 300]
    );
    // It never falls below 1 and never rises.
    assert_eq!(reserves(2, |_| {}, &weeks[2..5]), [2, 1, 1]);
    assert_eq!(reserves(1, |_| {}, &weeks[2..5]), [1, 1, 1]);
    assert_eq!(reserves(0, |_| {}, &weeks[2..5]), [0, 0, 0]);
    let flat = |c: &mut SimulationConfig| c.auction_cut_permille = 0;
    // A step of nothing ends the steps.
    assert_eq!(reserves(1_000, flat, &[4, i32::MAX - 50]), [1_000, 1_000]);
    let whole = |c: &mut SimulationConfig| c.auction_cut_permille = 1_000;
    assert_eq!(reserves(1_000, whole, &[3, 4]), [1_000, 300]);
    let nothing = |c: &mut SimulationConfig| {
        (c.auction_cut_permille, c.auction_floor_permille) = (1_000, 0);
    };
    assert_eq!(reserves(1_000, nothing, &[4]), [1]);
    let fixed = |c: &mut SimulationConfig| c.auction_floor_permille = 1_000;
    assert_eq!(reserves(1_000, fixed, &[4, 400]), [1_000, 1_000]);
}

#[test]
fn the_reserve_can_be_read_at_any_turn() {
    let mut auctions = AuctionTable::default();
    auctions.closes_turn.push(-10);
    auctions.reserve_price.push(1_000);
    let config = SimulationConfig::defaults();
    let floor = auctions.reserve_at(0, &config, 1_000_000);
    assert_eq!(auctions.reserve_at(0, &config, i32::MAX), floor);
    assert_eq!(auctions.reserve_at(0, &config, i32::MIN), 1_000);
}

#[test]
fn the_nearer_family_buys_before_a_richer_one_farther_away() {
    let seats = [Seat::Node, Seat::Nation, Seat::Continent];
    for nearest in 0..seats.len() {
        let mut rig = Rig::without_buyers();
        let families: Vec<_> = (nearest..seats.len())
            .map(|i| rig.family(seats[i], 100 * (i as i64 + 1)))
            .collect();
        assert_eq!(rig.buyer(), families[0], "{:?}", seats[nearest]);
    }
}

#[test]
fn the_richest_family_of_a_tier_buys_and_a_tie_goes_to_the_first() {
    for seat in [Seat::Nation, Seat::Continent] {
        let mut rig = Rig::without_buyers();
        rig.family(seat, 100);
        let richest = rig.family(seat, 300);
        rig.family(seat, 300);
        assert_eq!(rig.buyer(), richest, "{seat:?}");
    }
}

#[test]
fn a_tier_that_cannot_pay_passes_to_the_next() {
    let mut rig = Rig::without_buyers();
    rig.family(Seat::Node, 4);
    rig.family(Seat::Nation, 4);
    let able = rig.family(Seat::Continent, 5);
    assert_eq!(rig.buyer(), able);
    assert_eq!(rig.cash(able), 0);
}

#[test]
fn an_auction_without_an_able_family_leaves_the_world_as_it_was() {
    let mut rig = Rig::without_buyers();
    for seat in [Seat::Node, Seat::Nation, Seat::Continent] {
        rig.family(seat, 4);
    }
    rig.family(Seat::Abroad, 1_000);
    rig.group(KIND_GUILD, Seat::Node, 1_000);
    let players = rig.family(Seat::Node, 1_000) as usize;
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<GroupTable>().is_player[players] = 1;
    rig.assert_held();
}

#[test]
fn a_family_from_afar_pays_the_reserve_and_the_start_cash() {
    for seat in [Seat::Nation, Seat::Continent] {
        let mut rig = Rig::without_buyers();
        let (f, short) = (rig.f, 30);
        let far = rig.family(seat, 1_000);
        let world = &mut rig.sim.context_mut().world;
        let facilities = world.get_mut::<FacilityTable>();
        let start = facilities.cash[f];
        facilities.cash[f] = start - short;
        rig.open_for(20, 8);
        let coins = rig.coins();

        assert_eq!(rig.buyer(), far, "{seat:?}");

        assert_eq!(rig.coins(), coins);
        assert_eq!(rig.cash(far), 1_000 - 16 - short);
        let facilities = rig.sim.world().get::<FacilityTable>();
        assert_eq!(facilities.cash[f], start);
        assert_eq!(facilities.mode[f], MODE_AUTOMATED);
        rig.sim.step().unwrap();
        assert_eq!(rig.sim.world().get::<FacilityTable>().group[f], far);
    }
}

#[test]
fn a_family_buys_once_the_reserve_has_fallen_to_its_cash() {
    let mut rig = Rig::without_buyers();
    let family = rig.family(Seat::Node, 90);
    rig.open_for(100, 3);
    rig.assert_held();
    rig.open_for(100, 4);
    assert_eq!(rig.buyer(), family);
    assert_eq!(rig.cash(family), 0);
}

#[test]
fn a_bid_must_reach_the_lowered_reserve_and_wins_with_it() {
    let mut rig = Rig::without_buyers();
    rig.family(Seat::Node, 1_000);
    rig.open_for(100, 4);
    let (f, bid) = (rig.f, 90);
    let world = &mut rig.sim.context_mut().world;
    let node = world.get::<FacilityTable>().node[f];
    let player = world.get_mut::<PlayerState>();
    player.node = node;
    player.coins.fill(bid);
    let at = |amount| Bid {
        facility: f as i32,
        amount,
    };
    let ctx = rig.sim.context();
    assert!(!matches!(at(bid - 1).validate(ctx), CommandResult::Ok));
    assert!(matches!(at(bid).validate(ctx), CommandResult::Ok));
    at(bid).apply(rig.sim.context_mut());

    rig.close_due();

    let world = rig.sim.world();
    assert_eq!(world.get::<FacilityTable>().owner[f], OWNER_PLAYER);
    let nodes = rig.sim.context().services.get::<NodeTable>();
    let coins = &world.get::<PlayerState>().coins;
    assert_eq!(coins[nodes.continent[node as usize] as usize], 0);
}

/// The player has the coins for the bid of 8 and a part of the arrears of 40.
fn rig_with_arrears(coins: i64, deposit: i64) -> Rig {
    let mut rig = Rig::without_buyers();
    let f = rig.f;
    let ctx = rig.sim.context();
    let (nodes, banks) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
    );
    let node = ctx.world.get::<FacilityTable>().node[f];
    let nation = banks.nation_of(nodes, node);
    let purse = Account::Player(nodes.continent[node as usize]);
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<FacilityTable>().cash[f] = -40;
    world.get_mut::<PlayerState>().coins.fill(coins + deposit);
    world.get_mut::<AuctionTable>().player_bid[0] = 8;
    let kind = TransferKind::Transfer;
    assert_eq!(
        pay_into_deposit(world, nation, purse, deposit, kind),
        deposit
    );
    world.journal.clear();
    rig
}

#[test]
fn the_player_settles_the_arrears_from_coins_and_then_deposits() {
    let mut rig = rig_with_arrears(20, 28);
    let coins = rig.coins();
    rig.close_due();
    assert_eq!(rig.coins(), coins);
    let facilities = rig.sim.world().get::<FacilityTable>();
    assert_eq!(
        (facilities.owner[rig.f], facilities.cash[rig.f]),
        (OWNER_PLAYER, 0)
    );
}

#[test]
fn a_bid_without_the_coins_for_the_arrears_does_not_win() {
    let mut rig = rig_with_arrears(20, 27);
    rig.assert_held();
    assert_eq!(rig.auctions().player_bid[0], 8);
    let family = rig.family(Seat::Continent, 1_000_000);
    assert_eq!(rig.buyer(), family);
    let facilities = rig.sim.world().get::<FacilityTable>();
    assert_eq!(facilities.owner[rig.f], OWNER_NPC);
}

/// The facility has one share, sold short at the trade bank of its nation by `seller`; returns the
/// bank.
fn sell_the_share_short(rig: &mut Rig, seller: impl Fn(i32) -> i32) -> i32 {
    let f = rig.f;
    let ctx = rig.sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[f];
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get::<NodeTable>(), node);
    let config = &ctx.services.database.config;
    let world = &mut ctx.world;
    let rows = world.get::<FacilityTable>().count();
    let capital = world.get_mut::<ShareCapital>();
    capital.fit(rows, 0, config);
    capital.facility_shares[f] = 1;
    let [_, bank] = world.get::<PrivateBanks>().of_nation(nation);
    let shares = world.get_mut::<ShareTable>();
    shares.add(f as i32, households_holder(nation), 1);
    let shorts = world.get_mut::<ShortTable>();
    shorts.add(seller(bank), false, f as i32, bank, 1);
    bank
}

/// The write-off pays the bid out of the deposit that covers the short's margin and the arrears.
#[test]
fn the_arrears_leave_the_players_hands_before_the_write_off_closes_their_short() {
    for carried in [0, 25, -5] {
        let mut rig = Rig::without_buyers();
        let f = rig.f;
        rig.sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = -40;
        let bank = sell_the_share_short(&mut rig, |_| PLAYER_HOLDER);
        let vault = Account::BankVault(bank);
        let margin =
            rig.with_bank(|b| short_required(b.world, b.r, bank, b.r.db.config.short_open_share));
        let bid = margin + 10;
        let world = &mut rig.sim.context_mut().world;
        let purse = purse_of_bank(world, bank);
        let held = margin + bid + 40 - carried;
        world.get_mut::<PlayerState>().coins.fill(held);
        assert_eq!(deposit(world, purse, bank, held), held);
        world.get_mut::<PlayerState>().coins.fill(carried);
        world.get_mut::<AuctionTable>().player_bid[0] = bid;
        let coins = rig.coins();

        rig.close_due();

        assert_eq!(rig.coins(), coins);
        let world = rig.sim.world();
        let facilities = world.get::<FacilityTable>();
        assert_eq!((facilities.owner[f], facilities.cash[f]), (OWNER_PLAYER, 0));
        assert_eq!(player_deposit_in(world, vault), 0);
        assert_eq!(purse.spendable(world), Some(0));
        assert_eq!(world.get::<ShortTable>().count(), 0);
    }
}

/// The fund that is short of the facility offers the buyer a share of another facility of theirs.
#[test]
fn a_familys_payment_leaves_its_hands_before_a_fund_offers_it_its_own_share() {
    let mut rig = Rig::without_buyers();
    let (f, family) = (rig.f, rig.family as i32);
    let bank = sell_the_share_short(&mut rig, fund_holder);
    let other = usize::from(f == 0);
    let world = &mut rig.sim.context_mut().world;
    let facilities = world.get_mut::<FacilityTable>();
    (facilities.owner[other], facilities.group[other]) = (OWNER_NPC, family);
    let shares = world.get_mut::<ShareTable>();
    shares.add(other as i32, fund_holder(bank), 1);
    let (price, start) = rig.with_bank(|b| {
        let start = b.buyers_contribution(f, false) + b.world.get::<FacilityTable>().cash[f];
        (share_price(b.world, b.r, other), start)
    });
    let world = &mut rig.sim.context_mut().world;
    world.get_mut::<FacilityTable>().cash[f] = start - price;
    let reserve = world.get::<AuctionTable>().reserve_price[0];
    world.get_mut::<GroupTable>().cash[family as usize] = reserve + price;
    let coins = rig.coins();

    assert_eq!(rig.buyer(), family);

    assert_eq!(rig.coins(), coins);
    let world = rig.sim.world();
    assert_eq!(world.get::<FacilityTable>().cash[f], start);
    assert_eq!(rig.cash(family), 0);
    let held = world
        .get::<ShareTable>()
        .held(other as i32, fund_holder(bank));
    assert_eq!(held, 1);
}

#[test]
fn a_loan_counts_on_the_lowered_reserve_only() {
    let mut rig = Rig::without_buyers();
    rig.auctions().for_player_loan[0] = 1;
    let expected = |rig: &mut Rig, weeks| {
        rig.open_for(100, weeks);
        rig.with_bank(|bank| {
            let continent = nation_continent(bank.r, 0);
            bank.pending_auctions(0, continent)
        })
    };
    assert_eq!(
        [0, 4, 8].map(|weeks| expected(&mut rig, weeks)),
        [100, 90, 81]
    );
}

#[test]
fn a_save_between_two_cuts_keeps_the_reserve() {
    let mut rig = Rig::new();
    rig.open_for(100, 6);
    let turn = rig.sim.turn();
    let ahead = |rig: &Rig| {
        let ctx = rig.sim.context();
        let auctions = ctx.world.get::<AuctionTable>();
        let config = &ctx.services.database.config;
        [0, 1, 2, 6].map(|week| auctions.reserve_at(0, config, turn + week))
    };
    let before = ahead(&rig);
    assert_eq!(before, [90, 90, 81, 72]);
    rig.reload();
    assert_eq!(rig.sim.world().get::<SimClock>().turn, turn);
    assert_eq!(ahead(&rig), before);
}

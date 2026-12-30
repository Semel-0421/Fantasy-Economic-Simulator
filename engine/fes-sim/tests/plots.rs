//! Plot sales after closing (X2). The count in use includes the sites awaiting a sale.
use crate::common::credibility::add_supply;
use crate::common::research::{Lab, PLENTY};
use crate::common::{assert_conserved, saved_and_loaded};
use fes_sim::agents::land::{ClosedPlot, LandState};
use fes_sim::agents::{GroupTable, PlayerState};
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::PlayerCommand;

const BUILD: PlayerCommand = PlayerCommand::FoundResearchHouse;

fn town() -> (Lab, i32, usize) {
    let mut lab = Lab::new();
    let buyer = lab.players_company_in(0);
    let node = lab.sim.world().get::<GroupTable>().node[buyer as usize] as usize;
    let land = lab.sim.context_mut().world.get_mut::<LandState>();
    land.plots[node] = land.used[node] + land.player_plots[node];
    (lab, buyer, node)
}

fn offer(lab: &mut Lab, n: usize, owner: i32) {
    let ctx = lab.sim.context_mut();
    let plot = ClosedPlot {
        node: n as i32,
        since: ctx.turn(),
        owner: Account::Group(owner),
        facility: -1,
        reserved: false,
        estate_week: -1,
    };
    let land = ctx.world.get_mut::<LandState>();
    land.plots[n] += 1;
    land.used[n] += 1;
    land.closed.push(plot);
}

#[test]
fn the_next_founder_pays_the_former_owner() {
    let (mut lab, buyer, n) = town();
    let seller = lab.owners(0)[0];
    let before = lab.cash(Account::Group(seller));
    lab.fund(buyer, PLENTY);
    assert!(lab.refuses(&BUILD), "a full town");
    offer(&mut lab, n, seller);
    let land = lab.sim.world().get::<LandState>();
    let counts = (land.plots[n], land.used[n]);
    assert_eq!((land.free(n), land.offered(n)), (0, 1));
    let price = lab.price_of_land(buyer);
    let cash = lab.cash(Account::Group(buyer));
    let home = Account::Households(n as i32);
    let local = lab.cash(home);
    lab.run(&BUILD);
    let land = lab.sim.world().get::<LandState>();
    assert_eq!((land.plots[n], land.used[n]), counts);
    assert_eq!(land.offered(n), 0);
    assert_eq!(lab.cash(Account::Group(seller)), before + price);
    assert_eq!(lab.cash(Account::Group(buyer)), cash - price - 500_000);
    assert_eq!(lab.cash(home), local + 500_000);
    assert_conserved(&lab.sim, "a full town can be built on again");
}

#[test]
fn the_former_owner_pays_the_building_only() {
    let (mut lab, buyer, n) = town();
    let other = lab.owners(0)[0];
    offer(&mut lab, n, other);
    offer(&mut lab, n, buyer);
    lab.fund(buyer, 500_000);
    lab.run(&BUILD);
    let land = lab.sim.world().get::<LandState>();
    assert_eq!(land.closed.len(), 1);
    assert_eq!(land.closed[0].owner, Account::Group(other));
    assert_eq!(lab.cash(Account::Group(buyer)), 0);
}

#[test]
fn the_one_closed_longest_goes_first_and_before_a_free_plot() {
    let (mut lab, buyer, n) = town();
    let owners = lab.owners(0);
    offer(&mut lab, n, owners[0]);
    lab.set_turn(1);
    offer(&mut lab, n, owners[1]);
    let land = lab.sim.context_mut().world.get_mut::<LandState>();
    land.plots[n] += 1;
    lab.fund(buyer, PLENTY);
    let price = lab.price_of_land(buyer);
    let first = Account::Group(owners[0]);
    let held = lab.cash(first);
    lab.run(&BUILD);
    let land = lab.sim.world().get::<LandState>();
    assert_eq!(lab.cash(first), held + price);
    assert_eq!(land.closed[0].owner, Account::Group(owners[1]));
    assert_eq!((land.free(n), land.offered(n)), (1, 2));
}

#[test]
fn the_players_purchase_takes_it_too() {
    let (mut lab, buyer, n) = town();
    let seller = lab.owners(0)[0];
    offer(&mut lab, n, seller);
    let price = lab.price_of_land(buyer);
    let owner = Account::Group(seller);
    let cash = lab.cash(owner);
    let ctx = lab.sim.context_mut();
    let continent = ctx.services.get::<NodeTable>().continent[n] as usize;
    let player = ctx.world.get_mut::<PlayerState>();
    player.coins[continent] += price;
    add_supply(&mut ctx.world, continent, price);
    let land = ctx.world.get::<LandState>();
    let (used, held) = (land.used[n], land.player_plots[n]);
    lab.run(&PlayerCommand::BuyPlot);
    let land = lab.sim.world().get::<LandState>();
    assert_eq!((land.used[n], land.player_plots[n]), (used - 1, held + 1));
    assert_eq!(land.offered(n), 0);
    assert_eq!(lab.cash(owner), cash + price);
    assert_conserved(&lab.sim, "player buys the old site");
}

#[test]
fn plots_come_back_from_a_save() {
    let (mut lab, buyer, n) = town();
    let other = lab.owners(0)[0];
    offer(&mut lab, n, other);
    offer(&mut lab, n, buyer);
    let again = saved_and_loaded(&lab.sim);
    assert_eq!(
        again.world().get::<LandState>(),
        lab.sim.world().get::<LandState>()
    );
}

#[test]
fn a_plot_cannot_outlive_its_title_or_name_an_unrelated_row() {
    let (mut lab, owner, n) = town();
    offer(&mut lab, n, owner);
    let sim = &mut lab.sim;
    let original = sim.world().get::<LandState>().closed[0];
    let changes: [fn(&mut ClosedPlot); 4] = [
        |p| p.owner = Account::Group(i32::MAX),
        |p| p.facility = i32::MAX,
        |p| p.since = i32::MAX,
        |p| p.estate_week = 1,
    ];
    for (i, damage) in changes.into_iter().enumerate() {
        let plot = &mut sim.context_mut().world.get_mut::<LandState>().closed[0];
        *plot = original;
        damage(plot);
        let s = &sim.context().services;
        let loaded =
            fes_sim::Simulation::load((*s.database).clone(), (*s.map).clone(), &sim.save());
        assert!(loaded.is_err(), "damaged plot {i}");
    }
}

//! What a house and the king spend because a rival is close (splendour design SR4, SB1).
use super::{Host, Splendour, CALM};
use crate::agents::local_rule::{keep, LocalRule};
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::sites::promised;
use crate::agents::NobleState;
use crate::context::Services;
use crate::economy::house_demand::{buy_for_table, Table};
use crate::world::{NodeBanks, NodeTable, WorkHolder, WorldState};
use fes_core::WorldLevel;

/// What a pace adds to `spent` coins, as far as `cash_after` them goes beyond the reserve.
pub fn extra(spent: i64, cash_after: i64, reserve: i64, pace: i32) -> i64 {
    let more = i128::from(spent) * i128::from(pace - CALM) / 1000;
    let spare = i128::from(cash_after) - i128::from(reserve);
    more.min(spare).max(0) as i64
}

/// `extra` of a house by the last close: beyond its keep and what its works still take. The king
/// adds nothing while the treasury is under its target (S-h).
pub(crate) fn race_extra(world: &WorldState, services: &Services, house: i32, spent: i64) -> i64 {
    let pace = world.get::<Splendour>().row(Host::House(house)).pace;
    if pace == CALM || waits_for_treasury(world, services, house) {
        return 0;
    }
    let aside = world.get::<LocalRule>().set_aside[house as usize];
    let works = aside.max(promised(world, WorkHolder::House(house)));
    let reserve = keep(world, &services.database.config, house) + works;
    let cash = world.get::<NobleState>().cash[house as usize];
    extra(spent, cash, reserve, pace)
}

/// `race_extra` of the week a house has before it.
pub(crate) fn coming_extra(world: &WorldState, services: &Services, house: i32) -> i64 {
    let cash = world.get::<NobleState>().cash[house as usize];
    let spent = services
        .database
        .config
        .noble_spend_share
        .mul_int(cash.max(0));
    race_extra(world, services, house, spent)
}

/// Whether the house is a king's whose treasury is under its target.
pub(crate) fn waits_for_treasury(world: &WorldState, services: &Services, house: i32) -> bool {
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    if nodes.level_of(house) != WorldLevel::Nation {
        return false;
    }
    let nation = banks.nation_index(nodes, house);
    raw_state_excess(world, nodes, banks, &services.database.config, nation) < 0
}

/// A house's week after it spent `spent` as usual: the extra goes for fine goods. No treasure is
/// bought on its account later (S-j).
pub(crate) fn show_off(world: &mut WorldState, services: &Services, house: i32, spent: i64) {
    let table = Table {
        budget: race_extra(world, services, house, spent),
        fine_only: true,
        ..Table::of_house(world, house)
    };
    let paid = buy_for_table(world, services, &table);
    world.get_mut::<Splendour>().race[house as usize] = paid;
}

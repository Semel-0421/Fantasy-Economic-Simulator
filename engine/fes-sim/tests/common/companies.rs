//! A founded company in the sample world.
use fes_core::Fx;
use fes_sim::agents::companies::{CompanyKind, CompanyState, Member};
use fes_sim::agents::facilities::{founding::found, NewFacility, MODE_AUTOMATED, OWNER_NPC};
use fes_sim::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::intermediation::partnership::Liability;
use fes_sim::agents::{AgentTable, FacilityTable, GroupTable};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::companies::{enter, open, Standing};
use fes_sim::Simulation;

/// The workshop a planted company owns.
pub const WORKSHOP: &str = "mill";

pub struct Plant {
    pub kind: CompanyKind,
    /// Holder, stake and how it answers.
    pub members: Vec<(Account, i64, Liability)>,
    pub cash: i64,
    pub facilities: usize,
}

impl Default for Plant {
    /// Without owners, coins or workshops.
    fn default() -> Self {
        Self {
            kind: CompanyKind::General,
            members: Vec::new(),
            cash: 0,
            facilities: 0,
        }
    }
}

/// Open, behind, winding up and bankrupt.
pub const STANDINGS: [Standing; 4] = [
    (CompanyState::Open, false),
    (CompanyState::Open, true),
    (CompanyState::WindingUp, false),
    (CompanyState::Bankrupt, false),
];

/// An open company at `node`, its coins those of the households there; its group.
pub fn plant(sim: &mut Simulation, node: i32, plant: Plant) -> i32 {
    let ctx = sim.context_mut();
    let (world, services) = (&mut ctx.world, &ctx.services);
    let seed = world.get::<fes_sim::SimClock>().seed;
    let groups = world.get_mut::<GroupTable>();
    let group = groups.add(KIND_COMPANY, node, -1, 0, false);
    groups.draw_habits(seed, &services.database.config);
    let member = |(holder, stake, liability)| Member {
        holder,
        stake,
        base: stake,
        liability,
        estate_since: -1,
    };
    let members = plant.members.into_iter().map(member).collect();
    enter(world, group, open(plant.kind, members));
    let (from, to) = (Account::Households(node), Account::Group(group));
    let paid = transfer(world, from, to, plant.cash, TransferKind::Transfer);
    assert_eq!(paid, plant.cash, "the households have the coins");
    for _ in 0..plant.facilities {
        add_workshop(sim, node, group, WORKSHOP);
    }
    group
}

/// Another workshop of `group`, of type `key` and without coins.
pub fn add_workshop(sim: &mut Simulation, node: i32, group: i32, key: &str) -> usize {
    let ctx = sim.context_mut();
    let database = &ctx.services.database;
    let def = database.facilities.iter().position(|def| def.key == key);
    let def = def.expect("the workshop");
    let new = NewFacility {
        node,
        def_index: def as i32,
        owner: OWNER_NPC,
        mode: MODE_AUTOMATED,
        level: 1,
        efficiency: Fx::ONE,
        cash: 0,
        method: database.facilities[def].method(database.era()).era,
        method_turn: -1,
    };
    let row = found(&mut ctx.world, &ctx.services, new);
    ctx.world.get_mut::<FacilityTable>().group[row] = group;
    row
}

/// The first families of the world, by group.
pub fn families(sim: &Simulation) -> impl Iterator<Item = i32> + '_ {
    let groups = sim.world().get::<GroupTable>();
    let is_family =
        |&g: &usize| groups.kind[g] == KIND_PRIVATE_ENTERPRISE && groups.is_player[g] == 0;
    (0..groups.count()).filter(is_family).map(|g| g as i32)
}

/// The first merchants of NPCs, by row.
pub fn merchants(sim: &Simulation) -> impl Iterator<Item = i32> + '_ {
    let agents = sim.world().get::<AgentTable>();
    let is_npc = |&a: &usize| agents.owner[a] == OWNER_NPC;
    (0..agents.count()).filter(is_npc).map(|a| a as i32)
}

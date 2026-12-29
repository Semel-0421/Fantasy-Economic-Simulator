use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::regional_guilds::types::OPEN;
use fes_sim::agents::GroupTable;
use fes_sim::Simulation;

/// Every craft guild leaves its orders to all at once, whatever it drew.
pub fn open_guilds(sim: &mut Simulation) {
    let world = &mut sim.context_mut().world;
    let groups = world.get::<GroupTable>();
    let crafts = (0..groups.count()).filter(|&g| groups.is_craft_guild(g));
    let crafts: Vec<i32> = crafts.map(|g| g as i32).collect();
    let types = world.get_mut::<Dispositions>();
    crafts.into_iter().for_each(|g| types.set_style(g, OPEN));
}

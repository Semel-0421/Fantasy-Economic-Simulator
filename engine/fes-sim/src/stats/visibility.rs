//! Private macroeconomic inputs for simulated decision makers. Public investment
//! disclosures have a separate audience and do not use these permissions.

use super::aggregate::Scope;
use crate::agents::{AgentTable, FacilityTable, GroupTable, VentureTable};
use crate::world::{NodeTable, WorldState};
use fes_core::WorldLevel;

/// Household identifiers are node IDs. Businesses use their component row,
/// governments and banks use nation ordinals, and international banks use continent ordinals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicActor {
    Household(i32),
    Facility(i32),
    Merchant(i32),
    Group(i32),
    Venture(i32),
    Government(i32),
    Bank(i32),
    InternationalBank(i32),
}

fn settlement(nodes: &NodeTable, node: i32) -> Option<i32> {
    let core = *nodes.core.get(node as usize)?;
    Some(if nodes.absorbed() { core } else { node })
}

/// Merchants retain their home, current location and underway destination. Their
/// node memory includes hearsay, so it cannot establish previous operations.
fn merchant_nodes(agents: &AgentTable, a: usize) -> [i32; 3] {
    [agents.home[a], agents.node[a], agents.destination[a]]
}

/// Visits actual business locations until the predicate succeeds.
pub(super) fn any_operating_node(
    world: &WorldState,
    nodes: &NodeTable,
    actor: EconomicActor,
    mut predicate: impl FnMut(i32) -> bool,
) -> bool {
    let mut matches = |node| settlement(nodes, node).is_some_and(&mut predicate);
    match actor {
        EconomicActor::Household(node) => matches(node),
        EconomicActor::Facility(id) => {
            let f = id as usize;
            let facilities = world.get::<FacilityTable>();
            facilities.level.get(f).is_some_and(|&level| level > 0) && matches(facilities.node[f])
        }
        EconomicActor::Merchant(id) => {
            let agents = world.get::<AgentTable>();
            let a = id as usize;
            a < agents.count() && merchant_nodes(agents, a).into_iter().any(matches)
        }
        EconomicActor::Group(id) => {
            let groups = world.get::<GroupTable>();
            let Some(&seat) = groups.node.get(id as usize) else {
                return false;
            };
            let facilities = world.get::<FacilityTable>();
            let agents = world.get::<AgentTable>();
            let producers = (0..facilities.count())
                .filter(|&f| facilities.group[f] == id && facilities.level[f] > 0)
                .map(|f| facilities.node[f]);
            let traders = (0..agents.count())
                .filter(|&a| agents.group[a] == id || agents.association[a] == id)
                .flat_map(|a| merchant_nodes(agents, a));
            std::iter::once(seat)
                .chain(producers)
                .chain(traders)
                .any(matches)
        }
        EconomicActor::Venture(id) => {
            let ventures = world.get::<VentureTable>();
            let v = id as usize;
            let Some(&port) = ventures.port.get(v) else {
                return false;
            };
            // The charter names a far port even before the first funded voyage.
            let sailing = ventures.sail_until[v] >= 0 || ventures.voyages[v] > 0;
            let mut locations = std::iter::once(port).chain(sailing.then_some(ventures.far[v]));
            locations.any(matches)
        }

        EconomicActor::Government(_)
        | EconomicActor::Bank(_)
        | EconomicActor::InternationalBank(_) => false,
    }
}

/// Eligibility follows the actor's operations at decision time, independently of the player.
pub fn can_receive_scope(
    world: &WorldState,
    nodes: &NodeTable,
    actor: EconomicActor,
    scope: Scope,
) -> bool {
    match actor {
        EconomicActor::Government(nation) | EconomicActor::Bank(nation) => {
            (0..nodes.level_count(WorldLevel::Nation)).contains(&nation)
                && scope == Scope::Nation(nodes.level_start(WorldLevel::Nation) + nation)
        }
        EconomicActor::InternationalBank(continent) => {
            (0..nodes.continent_count()).contains(&continent) && scope == Scope::World
        }
        _ => match scope {
            Scope::Region(region) if region >= 0 => {
                any_operating_node(world, nodes, actor, |node| {
                    nodes.ancestor_at(node, WorldLevel::Region) == region
                })
            }
            Scope::Continent(continent) if (0..nodes.continent_count()).contains(&continent) => {
                let (mut inside, mut outside) = (false, false);
                any_operating_node(world, nodes, actor, |node| {
                    let local = nodes.continent[node as usize] == continent;
                    inside |= local;
                    outside |= !local;
                    inside && outside
                })
            }
            _ => false,
        },
    }
}

//! What the weekly loads of a supply contract go for (T1).
use super::*;
use crate::agents::dispositions::Dispositions;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::KIND_CARRIER;
use crate::agents::intermediation::carriage::marked_up;
use crate::agents::intermediation::DeliveryTerm;
use crate::agents::merchants::AgentTable;

const CAUTIOUS: u8 = 0;
const BOLD: u8 = 2;
const WEEKLY: i32 = 8;

/// A supplier with a week's goods on the shelf, and one carrier at its market.
struct Week {
    sim: crate::Simulation,
    seller: i32,
    carrier: i32,
    from: usize,
    id: i32,
    unit: i64,
}

impl Week {
    fn new(delivery: DeliveryTerm) -> Self {
        let mut sim = delivery_world();
        let ctx = sim.context_mut();
        let markets = ctx.world.get::<MarketStore>();
        let nodes = ctx.services.get::<NodeTable>();
        let lane = |from: usize| {
            let node = markets.market_for_cell(from);
            let parent = nodes.parent[node as usize];
            let to = markets.try_find_cell(parent as usize, markets.cell_good[from])?;
            (parent >= 0 && parent != node).then_some((from, to))
        };
        let (from, to) = (0..markets.cell_count()).find_map(lane).unwrap();
        let end = ctx.turn() + 2;
        let (seller, buyer, id) = supply_between(ctx, (from, to), WEEKLY, end, 0);
        let node = ctx.world.get::<MarketStore>().market_for_cell(from);
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.cash[buyer as usize] = 100_000_000;
        let carrier = groups.add(KIND_CARRIER, node, -1, 100_000_000, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let row = agents.add(node, OWNER_NPC, 1, MODE_AUTOMATED, 0);
        agents.group[row] = carrier;
        let markets = ctx.world.get_mut::<MarketStore>();
        assert!(markets.consign_owned(from, Account::Group(seller), WEEKLY));
        let unit = 100_000;
        let table = ctx.world.get_mut::<ContractTable>();
        *table.unit_price.last_mut().unwrap() = unit;
        table.intermediation.supply.get_mut(&id).unwrap().term = Some(delivery);
        Self {
            sim,
            seller,
            carrier,
            from,
            id,
            unit,
        }
    }

    /// The units sent and their freight: `style` of the carrier, `cash` of the supplier and what it
    /// gains on a unit before the freight.
    fn sent(style: u8, cash: i64, margin: i64) -> (i32, i64) {
        let mut week = Self::new(DeliveryTerm::SupplierCarries);
        let world = &mut week.sim.context_mut().world;
        let types = world.get_mut::<Dispositions>();
        types.set_style(week.carrier, style);
        world.get_mut::<GroupTable>().cash[week.seller as usize] = cash;
        world.get_mut::<MarketStore>().price[week.from] = (week.unit - margin) as i32;
        supply_week::run_week(week.sim.context_mut());
        let table = week.sim.world().get::<ContractTable>();
        let sent = &table.intermediation.supply[&week.id].dispatch_schedule;
        let Some(sent) = sent.first() else {
            return (0, 0);
        };
        let terms = &table.intermediation.carriage[&sent.shipment];
        (sent.units, terms.freight)
    }
}

#[test]
fn a_load_under_contract_goes_at_what_the_supplier_can_give() {
    const RICH: i64 = 100_000_000;
    let (units, least) = Week::sent(BOLD, RICH, 50_000);
    let rules = &delivery_world()
        .context()
        .services
        .database
        .config
        .dispositions
        .clone();
    let asked = marked_up(least, Some(CAUTIOUS), rules);
    assert_eq!(units, WEEKLY);
    let step = i64::from(WEEKLY);
    let margin = (least + asked) / 2 / step;
    let worth = margin * step - 1;
    assert!(least < worth && worth < asked);
    for (cash, margin, freight) in [
        (RICH, 50_000, asked),
        (asked - 1, 50_000, asked - 1),
        (least, 50_000, least),
        (RICH, margin, worth),
        (RICH, 0, least),
    ] {
        let sent = Week::sent(CAUTIOUS, cash, margin);
        assert_eq!(sent, (WEEKLY, freight), "{cash} {margin}");
    }
    let short = Week::sent(BOLD, least - 1, 50_000);
    assert!(short.0 < WEEKLY);
    assert_eq!(Week::sent(CAUTIOUS, least - 1, 50_000).0, short.0);
}

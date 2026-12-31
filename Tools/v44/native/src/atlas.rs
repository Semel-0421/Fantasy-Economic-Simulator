//! Keep the legacy diagram for recovery and provide the full hierarchy to the hex worker.
use fes_sim::{context::SimContext, views};
use serde_json::{Value, json};

// Partition only land already assigned to a region. The engine's distance handles world wrap.
fn settlement_tiles(
    ctx: &SimContext,
    nodes: &[views::MapNodeView],
    tiles: &views::MapTilesView,
) -> Option<Vec<Vec<usize>>> {
    let land = tiles.land.as_ref()?;
    let map = ctx.services.map.tiles.as_ref()?;
    let config = &ctx.services.database.config;
    let mut seats = vec![Vec::new(); nodes.len()];
    for (at, &id) in tiles.node.iter().enumerate() {
        if id < 0 || land.holder[at] < 0 {
            continue;
        }
        let radius = match nodes[id as usize].level {
            3 => config.tile_city_range,
            4 => config.tile_village_range,
            _ => continue,
        };
        seats[land.holder[at] as usize].push((at, id, radius));
    }
    let mut result = vec![Vec::new(); nodes.len()];
    for (tile, &owner) in land.holder.iter().enumerate() {
        if owner < 0 || nodes[owner as usize].level != 2 {
            continue;
        }
        let nearest = seats[owner as usize]
            .iter()
            .filter_map(|&(at, id, radius)| {
                let distance = map.distance(tile, at);
                (distance <= radius).then_some((distance, id))
            })
            .min();
        if let Some((_, id)) = nearest {
            result[id as usize].push(tile);
        }
    }
    Some(result)
}

// Saved stops omit the edge index. Resolve parallel routes just as travel does.
fn non_default_routes(routes: &fes_sim::world::RouteTable) -> Vec<usize> {
    (0..routes.count())
        .filter(|&i| routes.trip(routes.from[i], routes.to[i], None) != Some(i))
        .collect()
}

// Sent separately so map presentation never changes the saved scenario replay digest.
pub fn geography(ctx: &SimContext) -> Value {
    use fes_sim::world::{NodeBanks, NodePorts, NodeSpecialties, NodeTable, RouteTable};
    let table = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let exchanges = views::unified_exchanges(ctx);
    let ports = ctx.services.get::<NodePorts>();
    let specialties = ctx.services.get::<NodeSpecialties>();
    let routes = ctx.services.get::<RouteTable>();
    let db = &ctx.services.database;
    let mut bases = vec![""; db.base_good_count()];
    for g in &db.goods {
        bases[g.id.base_index() as usize] = g.base_key.as_str();
    }
    let mines: Vec<_> = db
        .facilities
        .iter()
        .filter(|def| fes_sim::economy::mining_rights::mined_metal(db, def.index).is_some())
        .map(|def| &def.key)
        .collect();
    let goods: Vec<_> = db.goods.iter().map(|g| g.key()).collect();
    let map = views::map(ctx);
    let tiles = views::map_tiles(ctx);
    let by_settlement = tiles
        .as_ref()
        .and_then(|t| settlement_tiles(ctx, &map.nodes, t));
    let route_tiles: Vec<_> = map.routes.into_iter().map(|route| route.tiles).collect();
    let nodes: Vec<_> = map
        .nodes
        .into_iter()
        .map(|n| {
            let i = n.id as usize;
            let start = specialties.start[i] as usize;
            let end = start + specialties.count[i] as usize;
            let products: Vec<_> = specialties.base_good[start..end]
                .iter()
                .map(|&id| bases[id as usize])
                .collect();
            json!({"id":n.id,"parent":n.parent,"level":n.level,"tags":n.tags,
            "name":n.name,"key":n.key,"specialties":products,"continent":n.continent,
            "port":ports.is_port[i],"branch":banks.is_branch(table,n.id),
            "international":banks.is_international_bank(table,n.id),
            "unifiedExchange":exchanges.contains(&n.id)})
        })
        .collect();
    // Same directed edge order as views::map. Variable charges require a live trip quote.
    json!({"nodes":nodes,"goods":goods,"baseFees":routes.base_fee,"mines":mines,
        "reach":{"city":db.config.tile_city_range,"village":db.config.tile_village_range,"bySettlement":by_settlement},
        "nonDefaultRoutes":non_default_routes(routes),
        "map_tiles":tiles,"route_tiles":route_tiles,
        "player_place":views::player_place(ctx),"seed":ctx.world.get::<fes_sim::SimClock>().seed.to_string()})
}

pub fn state(ctx: &SimContext) -> Value {
    let routes = ctx.services.get::<fes_sim::world::RouteTable>();
    let route_tiles: Vec<_> = views::map(ctx)
        .routes
        .into_iter()
        .map(|route| route.tiles)
        .collect();
    json!({
        "baseFees": routes.base_fee,
        "route_tiles": route_tiles,
        "land": views::map_tiles(ctx).and_then(|tiles| tiles.land),
        "player_place": views::player_place(ctx),
        "harvest": crate::insights::local_harvest(ctx),
    })
}

pub fn listings(ctx: &SimContext) -> Value {
    Value::Array(
        views::stock_markets(ctx)
            .into_iter()
            .filter(|market| market.tradable != 0)
            .flat_map(|market| views::exchange_of(ctx, market.continent))
            .map(|f| {
                json!({"id":f.facility,"key":f.name,"node":f.node,
                "continent":f.continent,"price":f.price.to_string(),"held":f.held,"room":f.room})
            })
            .collect(),
    )
}

// Quote the current cart at today's prices and ship locations. Only return itinerary
// totals, never the destination valuations, encounter probabilities or market stocks.
pub fn plans(ctx: &SimContext, payload: &Value) -> Value {
    use fes_sim::{
        agents::ship::PlayerShip,
        commands::travel,
        economy::CurrencyState,
        scenario::ScenarioRules,
        world::{NodeTable, RouteTable, Way},
    };
    let purse = views::purse(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let routes = ctx.services.get::<RouteTable>();
    let Some(goal) = payload["destination"]
        .as_u64()
        .filter(|&n| n < nodes.count() as u64)
    else {
        return json!([]);
    };
    if purse.on_the_road || goal == purse.node as u64 {
        return json!([]);
    }
    let way = ctx
        .services
        .try_get::<ScenarioRules>()
        .is_some_and(|rules| rules.active)
        .then_some(Way::Land);
    let cart = views::cargo(ctx).cart;
    let fx = ctx.world.get::<CurrencyState>();
    let ship = ctx.world.get::<PlayerShip>();
    let mut costs = vec![None; routes.count()];
    let mut price = |r: usize| {
        *costs[r].get_or_insert_with(|| {
            let from = routes.from[r];
            let options = travel::TripOptions {
                guards: payload["guards"] == true,
                insurance: payload["insurance"] == true,
                own_ship: ship.available_at(from),
            };
            let q = travel::quote(&ctx.world, &ctx.services, r, &cart, options);
            let convert = |amount, currency: i32| {
                i128::from(fx.convert(amount, currency as usize, purse.local_continent as usize))
            };
            convert(q.departure_cost(), q.fee_continent) + convert(q.toll, q.toll_continent)
        })
    };
    let mut results = Vec::new();
    for criterion in 0..3 {
        let Some(edges) = best_path(
            routes,
            purse.node as usize,
            goal as usize,
            criterion,
            way,
            &mut price,
        ) else {
            return json!([]);
        };
        results.push(edges);
    }
    // Reprice the exact saved suffix even when it no longer wins any objective.
    if let Some(stops) = payload["stops"].as_array()
        && (2..=nodes.count()).contains(&stops.len())
        && stops[0] == purse.node
        && stops.last().and_then(Value::as_u64) == Some(goal)
    {
        let edges: Option<Vec<usize>> = stops
            .windows(2)
            .map(|pair| {
                let node = |v: &Value| {
                    v.as_u64()
                        .filter(|&n| n < nodes.count() as u64)
                        .map(|n| n as i32)
                };
                routes.trip(node(&pair[0])?, node(&pair[1])?, way)
            })
            .collect();
        if let Some(edges) = edges
            && !results.contains(&edges)
        {
            results.push(edges);
        }
    }
    Value::Array(
        results
            .into_iter()
            .map(|edges| {
                let total: i128 = edges.iter().map(|&r| price(r)).sum();
                let next = price(edges[0]);
                json!({"edges":edges,"cost":total.to_string(),"nextCost":next.to_string()})
            })
            .collect(),
    )
}

fn best_path(
    routes: &fes_sim::world::RouteTable,
    start: usize,
    goal: usize,
    criterion: usize,
    way: Option<fes_sim::world::Way>,
    price: &mut impl FnMut(usize) -> i128,
) -> Option<Vec<usize>> {
    use std::{cmp::Reverse, collections::BinaryHeap};
    let mut best = vec![[i128::MAX; 3]; routes.out_count.len()];
    let mut previous = vec![None; best.len()];
    best[start] = [0; 3];
    let mut queue = BinaryHeap::from([Reverse((best[start], start))]);
    while let Some(Reverse((score, u))) = queue.pop() {
        if score != best[u] {
            continue;
        }
        if u == goal {
            let mut path = Vec::new();
            let mut v = goal;
            while v != start {
                let r: usize = previous[v]?;
                path.push(r);
                v = routes.from[r] as usize;
            }
            path.reverse();
            return Some(path);
        }
        let first = routes.out_start[u] as usize;
        for &index in &routes.route_index[first..first + routes.out_count[u] as usize] {
            let r = index as usize;
            let v = routes.to[r] as usize;
            // Price both modes in free play. The player confirms the mode before departure.
            let mode = way.unwrap_or_else(|| {
                if routes.is_water(r) {
                    fes_sim::world::Way::Water
                } else {
                    fes_sim::world::Way::Land
                }
            });
            if routes.between(u as i32, v as i32, mode) != Some(r) {
                continue;
            }
            let weeks = i128::from(routes.travel_turns[r]);
            let cost = price(r);
            let delta = match criterion {
                0 => [1, weeks, cost],
                1 => [weeks, cost, 1],
                _ => [cost, weeks, 1],
            };
            let next = std::array::from_fn(|i| score[i] + delta[i]);
            if next < best[v] {
                best[v] = next;
                previous[v] = Some(r);
                queue.push(Reverse((next, v)));
            }
        }
    }
    None
}

// Keep the two ports adjacent and the inter-region roads clear of villages.
fn city_cell(key: &str) -> (i32, i32) {
    match key {
        "aur_n1_r1_c2" => (1, 2),
        "aur_n1_r1_c1" => (5, 2),
        "aur_n1_r2_c2" => (1, 4),
        "aur_n1_r2_c1" => (5, 4),
        "bor_n1_r1_c2" => (8, 4),
        "bor_n1_r1_c1" => (12, 4),
        "bor_n1_r2_c1" => (8, 2),
        "bor_n1_r2_c2" => (12, 2),
        _ => (7, 3),
    }
}

pub fn view(ctx: &SimContext, large: bool) -> Value {
    let map = views::map(ctx);
    let current = views::purse(ctx).node;
    let mut nodes = Vec::new();
    if map.nodes.iter().any(|n| n.key == "k0") {
        let banks = ctx.services.get::<fes_sim::world::NodeBanks>();
        let nodes_table = ctx.services.get::<fes_sim::world::NodeTable>();
        for node in &map.nodes {
            nodes.push(json!({"id":node.id,"name":node.key,"kind":(["continent","nation","region","city","village"][node.level as usize]),"x":50,"y":50,"continent":node.continent,"nation":"","region":"","terrain":node.tags.first()}));
            if large && banks.is_international_bank(nodes_table, node.id) {
                nodes.last_mut().unwrap()["internationalBank"] = json!(true);
            }
        }
    } else {
        for node in map.nodes.iter().filter(|n| matches!(n.level, 3 | 4)) {
            let village = node.level == 4;
            let city = if village {
                &map.nodes[node.parent as usize]
            } else {
                node
            };
            let region = &map.nodes[city.parent as usize];
            let nation = &map.nodes[region.parent as usize];
            let continent = &map.nodes[nation.parent as usize];
            let (mut col, mut row) = city_cell(&city.key);
            if village {
                let direction = if row < 3 { -1 } else { 1 };
                let offset = match node.key.rsplit('_').next() {
                    Some("v1") => -1,
                    Some("v2") => 1,
                    _ => 0,
                };
                col += offset;
                row += direction * if offset == 0 { 2 } else { 1 };
            }
            let terrain = node.tags.iter().find(|tag| {
                matches!(
                    tag.as_str(),
                    "plains" | "mountain" | "coast" | "forest" | "pasture" | "hills"
                )
            });
            nodes.push(json!({
                "id": node.id, "name": node.name, "kind": if village { "village" } else { "city" },
                "x": (f64::from(col) + 0.5) * 100.0 / 14.0,
                "y": (f64::from(row) + 0.5) * 100.0 / 7.0,
                "region": region.name, "nation": nation.name, "continent": continent.name,
                "terrain": terrain
            }));
        }
    }
    let routes: Vec<_> = map
        .routes
        .iter()
        .map(|r| {
            json!({
                "from": r.from, "to": r.to, "turns": r.turns, "terrain": r.terrain
            })
        })
        .collect();
    let listings: Vec<_> = views::exchange(ctx)
        .into_iter()
        .filter(|listing| listing.node == current)
        .map(|listing| json!({"facility": listing.facility, "name": listing.name}))
        .collect();
    json!({"current": current, "nodes": nodes, "routes": routes, "localListings": listings})
}

#[cfg(test)]
mod tests {
    use super::{json, views};
    use crate::trade::Game;
    use std::collections::HashSet;

    #[test]
    fn alternatives_follow_directed_edges_and_different_objectives() {
        use fes_sim::world::{RouteTable, Way};
        let (road, sea, trail) = (0, 3, 4);
        let routes = RouteTable {
            from: vec![0, 0, 0, 1, 2],
            to: vec![3, 1, 2, 3, 3],
            travel_turns: vec![6, 1, 2, 1, 2],
            cost_per_unit: vec![0; 5],
            base_fee: vec![20, 5, 1, 5, 1],
            terrain: vec![sea, trail, road, road, road],
            out_start: vec![0, 3, 4, 5],
            out_count: vec![3, 1, 1, 0],
            route_index: vec![0, 1, 2, 3, 4],
            ..RouteTable::default()
        };
        let mut fare = |r: usize| i128::from(routes.base_fee[r]);
        for (mode, expected) in [vec![0], vec![1, 3], vec![2, 4]].into_iter().enumerate() {
            assert_eq!(
                super::best_path(&routes, 0, 3, mode, None, &mut fare),
                Some(expected)
            );
        }
        assert_eq!(
            super::best_path(&routes, 0, 3, 0, Some(Way::Land), &mut fare),
            Some(vec![1, 3])
        );
        assert_eq!(super::best_path(&routes, 3, 0, 0, None, &mut fare), None);
    }

    #[test]
    fn the_cheaper_of_parallel_land_and_water_edges_can_win() {
        let routes = fes_sim::world::RouteTable {
            from: vec![0, 0],
            to: vec![1, 1],
            travel_turns: vec![1, 2],
            terrain: vec![0, 3],
            route_index: vec![0, 1],
            out_start: vec![0, 2],
            out_count: vec![2, 0],
            ..Default::default()
        };
        assert_eq!(
            super::best_path(&routes, 0, 1, 2, None, &mut |i| [80, 30][i]),
            Some(vec![1])
        );
        assert_eq!(
            super::best_path(&routes, 0, 1, 1, None, &mut |i| [80, 30][i]),
            Some(vec![0])
        );
    }

    #[test]
    fn restoring_a_leg_uses_the_same_edge_as_travel() {
        let routes = fes_sim::world::RouteTable {
            from: vec![0, 0, 0],
            to: vec![1, 1, 2],
            terrain: vec![3, 0, 2],
            out_start: vec![0, 3, 3],
            out_count: vec![3, 0, 0],
            route_index: vec![0, 1, 2],
            ..Default::default()
        };
        assert_eq!(super::non_default_routes(&routes), vec![0]);
    }

    #[test]
    fn free_map_has_distinct_sites_and_directed_routes() -> Result<(), String> {
        let game = Game::new()?;
        let graph = super::geography(game.0.context());
        let graph_nodes = graph["nodes"].as_array().unwrap();
        assert_eq!(graph["seed"], "1");
        assert_eq!(graph["nonDefaultRoutes"], json!([]));
        assert_eq!(graph_nodes.iter().filter(|n| n["parent"] == -1).count(), 2);
        let snapshot = game.view()?;
        let atlas = &snapshot["atlas"];
        let nodes = atlas["nodes"].as_array().unwrap();
        let routes = atlas["routes"].as_array().unwrap();
        assert_eq!(graph["baseFees"].as_array().unwrap().len(), routes.len());
        let state = super::state(game.0.context());
        assert!(snapshot["insights"].get("harvest").is_none());
        assert!(!state["harvest"].as_array().unwrap().is_empty());
        assert_eq!(state["baseFees"], graph["baseFees"]);
        assert_eq!(state["route_tiles"], graph["route_tiles"]);
        assert_eq!(state["route_tiles"].as_array().unwrap().len(), routes.len());
        assert_eq!(state["land"], graph["map_tiles"]["land"]);
        let tiles = views::map_tiles(game.0.context()).unwrap();
        let land = tiles.land.unwrap();
        let assigned = graph["reach"]["bySettlement"].as_array().unwrap();
        let mut claimed = HashSet::new();
        for (id, cells) in assigned.iter().enumerate() {
            let cells = cells.as_array().unwrap();
            if cells.is_empty() {
                continue;
            }
            let at = tiles.node.iter().position(|&v| v == id as i32).unwrap();
            assert!(cells.contains(&json!(at)));
            for index in cells {
                let tile = index.as_u64().unwrap() as usize;
                assert!(claimed.insert(tile));
                assert_eq!(land.holder[tile], land.holder[at]);
            }
        }
        let district_tiles = land
            .holder
            .iter()
            .filter(|&&id| id >= 0 && graph_nodes[id as usize]["level"] == 2);
        assert_eq!(claimed.len(), district_tiles.count());
        assert_eq!(state["land"]["road_joins"], json!(land.road_joins));
        assert_eq!(state["land"]["water"], json!(land.water));
        assert!(snapshot["atlas"].get("route_tiles").is_none());
        assert_eq!(nodes.len(), 28);
        assert_eq!(nodes.iter().filter(|n| n["kind"] == "city").count(), 8);
        let mut positions = HashSet::new();
        for node in nodes {
            let source = &graph_nodes[node["id"].as_u64().unwrap() as usize];
            assert_eq!(source["id"], node["id"]);
            assert!(source["tags"].is_array());
            assert_eq!(source["name"], node["name"]);
            assert!(source["specialties"].is_array());
            let x = node["x"].as_f64().unwrap();
            let y = node["y"].as_f64().unwrap();
            assert!((0.0..100.0).contains(&x) && (0.0..100.0).contains(&y));
            assert!(positions.insert((x as u32, y as u32)));
            assert!(node.get("tags").is_none());
        }
        assert!(
            nodes
                .iter()
                .any(|n| n["id"] == atlas["current"] && n["name"] == snapshot["city"])
        );
        let source_routes = fes_sim::views::map(game.0.context()).routes;
        assert_eq!(routes.len(), source_routes.len());
        for (index, (route, source)) in routes.iter().zip(source_routes).enumerate() {
            assert_eq!(route["from"], source.from);
            assert_eq!(route["to"], source.to);
            assert_eq!(route["turns"], source.turns);
            assert_eq!(graph["route_tiles"][index], json!(source.tiles));
            for endpoint in ["from", "to"] {
                assert!(nodes.iter().any(|n| n["id"] == route[endpoint]));
            }
            assert!(route["turns"].as_i64().unwrap() > 0);
        }
        Ok(())
    }
}

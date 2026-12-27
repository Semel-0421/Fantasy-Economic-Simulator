//! Pick up to the configured count, with an intervening region between any two event regions.
use super::*;
use fes_core::{det::det_hash, DetRandom};

pub(super) fn plan(ctx: &SimContext) -> HistoryLog {
    let c = &ctx.services.database.config;
    if c.world_prehistory_weeks <= 0 {
        return HistoryLog::default();
    }
    let nodes = ctx.services.get::<NodeTable>();
    let regions = regions(nodes);
    let mut region_of = vec![None; nodes.count()];
    for (r, region) in regions.iter().enumerate() {
        for &n in &region.nodes {
            region_of[n as usize] = Some(r);
        }
    }
    let routes = ctx.services.get::<RouteTable>();
    let mut adjacent = vec![Vec::new(); regions.len()];
    for r in (0..routes.count()).filter(|&r| !routes.is_trail(r)) {
        if let (Some(a), Some(b)) = (
            region_of[routes.from[r] as usize],
            region_of[routes.to[r] as usize],
        ) {
            if a != b {
                adjacent[a].push(b);
                adjacent[b].push(a);
            }
        }
    }
    let mut events = Vec::new();
    let mut occupied: Vec<usize> = Vec::new();
    for continent in 0..nodes.continent_count() {
        let mut rng = DetRandom::for_key(ctx.seed(), 0, det_hash::of("history"), continent, 0);
        let count =
            rng.next_int_range(c.start_history_events_min, c.start_history_events_max + 1) as usize;
        let mut candidates: Vec<_> = (0..regions.len())
            .filter(|&r| {
                nodes.continent[regions[r].city as usize] == continent
                    && occupied.iter().all(|other| !adjacent[r].contains(other))
            })
            .collect();
        // Seeded search order, then a bounded independent-set search: do not underfill just because
        // a greedy first choice blocks more regions than a different choice would.
        for i in (1..candidates.len()).rev() {
            let j = rng.next_int(i as i32 + 1) as usize;
            candidates.swap(i, j);
        }
        let mut selected = Vec::new();
        select(
            &candidates,
            &adjacent,
            count,
            &mut Vec::new(),
            &mut selected,
        );
        // Direct sea links obey the same spacing rule across continent boundaries.
        occupied.extend_from_slice(&selected);
        for region in selected {
            let place = &regions[region];
            let kinds: Vec<_> = HistoryKind::ALL
                .into_iter()
                .filter(|&kind| effects::can_apply(ctx, kind, place))
                .collect();
            if kinds.is_empty() {
                continue;
            }
            events.push(HistoryEvent {
                kind: kinds[rng.next_int(kinds.len() as i32) as usize],
                region,
                node: place.city,
                turn: rng.next_int(c.world_prehistory_weeks),
            });
        }
    }
    events.sort_by_key(|e| (e.turn, e.region));
    HistoryLog::new(events)
}
fn select(
    candidates: &[usize],
    adjacent: &[Vec<usize>],
    limit: usize,
    chosen: &mut Vec<usize>,
    best: &mut Vec<usize>,
) {
    if chosen.len() > best.len() {
        best.clone_from(chosen);
    }
    if best.len() >= limit || chosen.len() + candidates.len() <= best.len() {
        return;
    }
    for (i, &r) in candidates.iter().enumerate() {
        if chosen.iter().any(|&other| adjacent[r].contains(&other)) {
            continue;
        }
        chosen.push(r);
        select(&candidates[i + 1..], adjacent, limit, chosen, best);
        chosen.pop();
        if best.len() >= limit {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::select;
    #[test]
    fn a_central_region_does_not_hide_a_larger_nonadjacent_set() {
        let adjacent = vec![vec![1, 2, 3], vec![0], vec![0], vec![0]];
        let mut best = Vec::new();
        select(&[0, 1, 2, 3], &adjacent, 4, &mut Vec::new(), &mut best);
        assert_eq!(best, vec![1, 2, 3]);
        best.clear();
        select(&[0, 1, 2, 3], &adjacent, 2, &mut Vec::new(), &mut best);
        assert_eq!(best.len(), 2);
    }
}

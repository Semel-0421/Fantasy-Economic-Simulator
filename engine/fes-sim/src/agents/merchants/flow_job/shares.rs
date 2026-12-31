//! Which goods of a place are worth carrying on which way, and how its capacity is shared over the
//! ways by what each would carry (capacity share design, 2026-12-25).
use super::{u, FlowJob, OwnedFlow};
use fes_core::Fx;

/// A good of a place that pays on one of its ways. Prices and tolls hold for the whole week, so
/// the move uses it again; only the stock and the budget are asked anew.
pub(super) struct Outlet {
    pub cell: i32,
    pub to_cell: i32,
    pub route: i32,
    pub from: i32,
    pub to: i32,
    pub cross: bool,
    /// The price there in the coin of the place.
    pub sell: i64,
    pub per_unit_raw: i64,
    pub margin_raw: i64,
}

/// Turns the wants of the ways into their parts of `capacity`: whole when all fit, else cut in the
/// same proportion and rounded down.
fn share_by_want(capacity: i64, wants: &mut [i64]) {
    let total: i128 = wants.iter().map(|&want| i128::from(want)).sum();
    if total <= i128::from(capacity) {
        return;
    }
    for want in wants {
        *want = (i128::from(capacity) * i128::from(*want) / total) as i64;
    }
}

impl Outlet {
    /// Units on offer to this way, of which `domestic` to a buyer of the place's own continent.
    pub fn held(&self, domestic: i32, owners: &OwnedFlow) -> i64 {
        i64::from(if self.cross {
            owners.lots.units_before(u(self.cell), owners.cutoff)
        } else {
            domestic
        })
    }
}

impl FlowJob<'_> {
    /// Gives every way out of place `n` its budget and returns what is worth carrying, in the
    /// order it is served: by good, then by way.
    pub(super) fn share_capacity(&mut self, n: usize, owners: &OwnedFlow) -> Vec<Outlet> {
        let first = u(self.out_start[n]);
        let ways = &self.route_index[first..first + u(self.out_count[n])];
        let mut wants = vec![0i64; ways.len()];
        let mut outlets = Vec::new();
        for cell in self.cell_start[n]..self.cell_start[n] + self.cell_count[n] {
            let domestic = owners.domestic_units(u(cell), self.continent[n]);
            if domestic > 0 {
                outlets.extend(self.good_outlets((n, cell), domestic, ways, &mut wants, owners));
            }
        }
        share_by_want(self.capacity[n], &mut wants);
        for (part, &route) in wants.iter().zip(ways) {
            self.route_budget[u(route)] = part / self.weeks(route);
        }
        outlets
    }

    /// The ways the good of a cell wants to take, each want added to those of its way.
    fn good_outlets<'b>(
        &'b self,
        (n, cell): (usize, i32),
        domestic: i32,
        ways: &'b [i32],
        wants: &'b mut [i64],
        owners: &'b OwnedFlow,
    ) -> impl Iterator<Item = Outlet> + 'b {
        let weight = i64::from(self.good_weight[u(self.cell_good[u(cell)])]);
        ways.iter().zip(wants).filter_map(move |(&route, want)| {
            let outlet = self.outlet(n as i32, cell, route)?;
            let units = self.flow_quantity(&outlet, i64::MAX, outlet.held(domestic, owners));
            let load = units
                .saturating_mul(weight)
                .saturating_mul(self.weeks(route));
            *want = want.saturating_add(load);
            (units > 0).then_some(outlet)
        })
    }

    fn weeks(&self, route: i32) -> i64 {
        i64::from(self.routes.travel_turns[u(route)].max(1))
    }

    /// The good of `cell` on `route`, when both ends trade it and the price there pays the way.
    fn outlet(&self, from: i32, cell: i32, route: i32) -> Option<Outlet> {
        let to = self.routes.to[u(route)];
        let cross = self.continent[u(from)] != self.continent[u(to)];
        if cross && self.cross_flow_raw <= 0 {
            return None;
        }
        let good = self.cell_good[u(cell)];
        let to_cell = self.find_cell(to, good);
        if to_cell < 0 || to_cell == cell {
            return None;
        }
        let sell = self.in_origin_coin(from, to, i64::from(self.price[u(to_cell)]));
        let buy = i64::from(self.price[u(cell)]);
        if buy <= 0 || (cross && sell <= 0) {
            return None;
        }
        let vehicle = self.vehicle_unit_raw[u(from)];
        let per_unit_raw = Fx::round_shift(self.route_cost_raw[u(route)].wrapping_mul(vehicle));
        let tolls = self.dues(route, good).tolls;
        let tolls = tolls.iter();
        let toll: i64 = tolls
            .map(|&(_, toll)| self.in_origin_coin(from, to, toll))
            .sum();
        let margin_raw = ((sell - buy - toll) << Fx::FRACTION_BITS) - per_unit_raw;
        if margin_raw <= 0 || margin_raw < self.min_margin_raw[u(from)] * buy {
            return None;
        }
        Some(Outlet {
            cell,
            to_cell,
            route,
            from,
            to,
            cross,
            sell,
            per_unit_raw,
            margin_raw,
        })
    }
}

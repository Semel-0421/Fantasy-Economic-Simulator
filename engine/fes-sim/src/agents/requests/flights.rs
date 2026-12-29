//! Units in flight (economy-flow spec 6.5): an aggregate region fills a request by flow. The units
//! leave the source market when the flow sets off, the escrow pays for them then (the source gets
//! its price, the rest of the reward stays with the flow), and they arrive after the road travel
//! time. Until then they are reserved on the request, so merchants and the next week's flow do not
//! fill them twice. A flight carries what it needs to land even when its request has been closed
//! or swept away meanwhile.
use super::tally::FILLED;
use super::{Poster, RequestBoard};
use crate::agents::input_store::{read_origin, write_origin, Origin};
use crate::economy::markets::{unseal, InventoryBasis, LotMark};
use crate::world::{EditLog, SettlementEdits};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// Goods an aggregate flow has on the road to a request's node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flight {
    /// Index of the request while it lives on the board (remapped by the sweep), -1 once swept.
    pub request: i32,
    pub poster: Poster,
    /// Where the goods go.
    pub node: i32,
    pub good: i32,
    /// The market they came out of (the last place they can go back to).
    pub source: i32,
    pub qty: i64,
    /// Coins the escrow already paid out for these units.
    pub paid: i64,
    pub basis: Option<InventoryBasis>,
    pub arrives: i32,
    /// Bought from a workshop of the poster's region.
    pub regional: bool,
    pub mark: Option<LotMark>,
}

pub(super) type BasisLog = EditLog<usize, Option<InventoryBasis>>;

impl SettlementEdits for RequestBoard {
    type Place = usize;
    type Value = Option<InventoryBasis>;

    fn edit_log(&self) -> &BasisLog {
        &self.basis_log
    }

    fn edit_log_mut(&mut self) -> &mut BasisLog {
        &mut self.basis_log
    }

    fn edited_mut(&mut self, flight: usize) -> &mut Option<InventoryBasis> {
        &mut self.flights[flight].basis
    }
}

impl RequestBoard {
    pub fn flights(&self) -> &[Flight] {
        &self.flights
    }

    /// The basis of each flight to a facility, with the facility.
    pub(crate) fn facility_flight_bases(
        &self,
    ) -> impl Iterator<Item = (i32, Option<InventoryBasis>)> + '_ {
        self.flights
            .iter()
            .filter_map(|flight| match flight.poster {
                Poster::Facility(id) => Some((id, flight.basis)),
                Poster::Town(_) | Poster::Site(_) => None,
            })
    }

    pub(crate) fn for_each_facility_flight_basis(
        &mut self,
        mut visit: impl FnMut(i32, &mut Option<InventoryBasis>),
    ) {
        for (position, flight) in self.flights.iter_mut().enumerate() {
            if let Poster::Facility(id) = flight.poster {
                let basis = &mut flight.basis;
                self.basis_log
                    .edit(position, basis, |basis| visit(id, basis));
            }
        }
    }

    /// Units of `good` in flight to `poster`.
    pub fn in_flight_to(&self, poster: Poster, good: i32) -> i64 {
        self.flights
            .iter()
            .filter(|f| f.poster == poster && f.good == good)
            .map(|f| f.qty)
            .sum()
    }

    /// Units of `good` that takers of the live entry hold for `poster` or that are on the road to
    /// it, also those of an entry that has ended.
    pub(crate) fn coming_to(&self, poster: Poster, good: i32) -> i64 {
        let live = self.find(poster, good);
        let reserved = live.map_or(0, |r| self.requests[r].reserved);
        let is_loose = |f: &&Flight| {
            let of_live = live.is_some_and(|r| f.request == r as i32);
            f.poster == poster && f.good == good && !of_live
        };
        let loose = self.flights.iter().filter(is_loose);
        reserved + loose.map(|f| f.qty).sum::<i64>()
    }

    /// Sends `qty` open units of request `r` on their way from `source`: they are reserved and the
    /// escrow of their reward is paid out. Returns the coins paid (the caller moves them), or
    /// `None` when the request cannot give that many units.
    pub fn send_flight(&mut self, r: usize, qty: i64, source: i32, arrives: i32) -> Option<i64> {
        self.send_flight_with_basis(r, qty, (source, arrives), None, (false, None))
    }

    pub(crate) fn send_flight_with_basis(
        &mut self,
        r: usize,
        qty: i64,
        (source, arrives): (i32, i32),
        basis: Option<InventoryBasis>,
        (regional, mark): Origin,
    ) -> Option<i64> {
        let q = self.requests.get_mut(r).filter(|q| !q.closed)?;
        if qty <= 0 || q.open < qty {
            return None;
        }
        let before = *q;
        let coins = (q.reward * qty).min(q.escrow);
        q.open -= qty;
        q.reserved += qty;
        q.take_out(coins);
        self.tally.units(q.guild, FILLED, qty);
        let flight = Flight {
            request: r as i32,
            poster: q.poster,
            node: q.node,
            good: q.good,
            source,
            qty,
            paid: coins,
            basis,
            arrives,
            regional,
            mark,
        };
        self.index.update(r, Some(before), Some(*q));
        self.flights.push(flight);
        Some(coins)
    }

    /// Takes the flights due by `turn` off the board, in the order they were sent. A live request
    /// gives up the reservation of their units; the caller lands the goods.
    pub(crate) fn take_arrived(&mut self, turn: i32) -> Vec<Flight> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.flights.len() {
            if self.flights[i].arrives > turn {
                i += 1;
                continue;
            }
            let f = self.flights.remove(i);
            let alive = usize::try_from(f.request)
                .ok()
                .and_then(|r| self.requests.get_mut(r))
                .filter(|q| {
                    !q.closed && q.poster == f.poster && q.node == f.node && q.good == f.good
                });
            if let Some(q) = alive {
                let before = *q;
                q.reserved -= f.qty.min(q.reserved);
                self.index
                    .update(f.request as usize, Some(before), Some(*q));
            }
            out.push(f);
        }
        out
    }

    /// Already-paid goods with no storage room stay with their purchaser until the next landing.
    pub(super) fn hold_undelivered(&mut self, flight: Flight, turn: i32) {
        self.flights.push(Flight {
            request: -1,
            arrives: turn.saturating_add(1),
            ..flight
        });
    }

    /// Every seal on the road, with the good it is on.
    pub(crate) fn seals(&self) -> impl Iterator<Item = (i32, LotMark)> + '_ {
        let marks = self.flights.iter();
        marks.filter_map(|flight| flight.mark.map(|mark| (flight.good, mark)))
    }

    pub(crate) fn unseal(&mut self, lost: impl Fn(u16) -> bool) {
        let marks = self.flights.iter_mut().map(|flight| &mut flight.mark);
        marks.for_each(|mark| unseal(mark, &lost));
    }

    /// Flights follow their requests when the sweep removes entries.
    pub(super) fn remap_flights(&mut self, keep: &[bool]) {
        let mut new_index = Vec::with_capacity(keep.len());
        let mut next = 0;
        for &k in keep {
            new_index.push(if k { next } else { -1 });
            next += i32::from(k);
        }
        for f in &mut self.flights {
            f.request = usize::try_from(f.request)
                .ok()
                .and_then(|r| new_index.get(r).copied())
                .unwrap_or(-1);
        }
    }

    pub(super) fn write_flights(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.flights.len() as i32);
        for f in &self.flights {
            let (kind, id) = f.poster.parts();
            let _ = w.write_i32(f.request);
            let _ = w.write_i32(kind);
            let _ = w.write_i32(id);
            let _ = w.write_i32(f.node);
            let _ = w.write_i32(f.good);
            let _ = w.write_i32(f.source);
            let _ = w.write_i64(f.qty);
            let _ = w.write_i64(f.paid);
            let _ = w.write_i32(f.arrives);
            InventoryBasis::write(f.basis, w);
            write_origin((f.regional, f.mark), w);
        }
    }

    pub(super) fn read_flights(
        &mut self,
        r: &mut DotNetReader,
        version: i32,
    ) -> Result<(), IoError> {
        let count = r.read_i32()?;
        if count < 0 {
            return Err(IoError::InvalidLength);
        }
        self.flights.clear();
        for _ in 0..count {
            let request = r.read_i32()?;
            let poster = super::read_poster(r, version)?;
            let mut flight = Flight {
                request,
                poster,
                node: r.read_i32()?,
                good: r.read_i32()?,
                source: r.read_i32()?,
                qty: r.read_i64()?,
                paid: r.read_i64()?,
                arrives: r.read_i32()?,
                basis: if version >= 5 {
                    InventoryBasis::read(r)?
                } else {
                    None
                },
                regional: false,
                mark: None,
            };
            if version >= 7 {
                (flight.regional, flight.mark) = read_origin(r)?;
            }
            self.flights.push(flight);
        }
        Ok(())
    }
}

impl Flight {
    /// Costs move proportionally with units while the remainder stays in flight.
    pub(super) fn unload(&mut self, units: i64) {
        if units == 0 {
            return;
        }
        if let Some(cost) = &mut self.basis {
            cost.subtract(cost.allocate_quantity(units, self.qty));
        }
        self.paid -= (i128::from(self.paid) * i128::from(units) / i128::from(self.qty)) as i64;
        self.qty -= units;
    }
}

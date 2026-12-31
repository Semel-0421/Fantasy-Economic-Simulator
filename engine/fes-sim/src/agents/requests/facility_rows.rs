use super::{Flight, Owed, Payee, Poster, Request, RequestBoard};
use crate::agents::facilities::rows::mark;

fn facility_poster(poster: Poster) -> Option<i32> {
    match poster {
        Poster::Facility(f) => Some(f),
        Poster::Town(_) | Poster::Site(_) => None,
    }
}

fn request_facility(request: &Request) -> Option<i32> {
    let Request {
        poster,
        node: _,
        good: _,
        min_grade: _,
        open: _,
        reserved: _,
        reward: _,
        posted: _,
        deadline: _,
        escrow,
        payer: _,
        purse_part: _,
        chest_part: _,
        guild: _,
        members_until: _,
        closed: _,
    } = request;
    // A settled entry remains in board order until the weekly sweep.
    if request.is_live() || *escrow != 0 {
        facility_poster(*poster)
    } else {
        None
    }
}

fn owed_facility(owed: &Owed) -> Option<i32> {
    let Owed {
        to,
        coins: _,
        node: _,
    } = owed;
    match *to {
        Payee::Poster { poster, payer: _ } => facility_poster(poster),
        Payee::Group(_) | Payee::Player(_) | Payee::Chest => None,
    }
}

fn flight_facilities(flight: &Flight) -> [Option<i32>; 2] {
    let Flight {
        request: _,
        poster,
        node: _,
        good: _,
        source: _,
        qty: _,
        paid: _,
        basis: _,
        arrives: _,
        regional: _,
        mark,
    } = flight;
    [facility_poster(*poster), mark.map(|seal| seal.maker)]
}

impl RequestBoard {
    fn request_facilities(&self) -> impl Iterator<Item = i32> + '_ {
        let Self {
            requests,
            index: _,
            opted_in,
            short_streaks: _,
            lots: _, // Reference board entries by index, with their quantities held in reserved.
            owed,
            flights,
            tally: _,
            basis_log: _,
        } = self;
        requests
            .iter()
            .filter_map(request_facility)
            .chain(owed.iter().filter_map(owed_facility))
            .chain(flights.iter().flat_map(flight_facilities).flatten())
            .chain(opted_in.iter().copied())
    }

    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        self.request_facilities().for_each(|f| mark(used, f));
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        debug_assert!(
            self.request_facilities().all(|n| n != f as i32),
            "request board still names facility {f}"
        );
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        use std::fmt::Write;

        let f = f as i32;
        let mut dump = String::new();
        for (row, request) in self
            .requests
            .iter()
            .enumerate()
            .filter(|(_, r)| request_facility(r) == Some(f))
        {
            writeln!(dump, "request {row}: {request:?}").unwrap();
            for lot in self.lots.iter().filter(|lot| lot.request == row) {
                writeln!(dump, "reserved lot: {lot:?}").unwrap();
            }
        }
        for owed in self
            .owed
            .iter()
            .filter(|owed| owed_facility(owed) == Some(f))
        {
            writeln!(dump, "owed: {owed:?}").unwrap();
        }
        for flight in &self.flights {
            if flight_facilities(flight).contains(&Some(f)) {
                writeln!(dump, "flight: {flight:?}").unwrap();
            }
        }
        if self.is_opted_in(f) {
            writeln!(dump, "opted in: f").unwrap();
        }
        dump.replace(&format!("Facility({f})"), "Facility(f)")
            .replace(&format!("maker: {f} }}"), "maker: f }")
    }
}

#[cfg(test)]
mod tests {
    use super::super::NewRequest;
    use super::*;
    use fes_core::QualityGrade;

    #[test]
    fn board_keeps_live_requests_flights_payees_and_opt_ins() {
        let mut board = RequestBoard::default();
        let request = |facility| {
            Request::new(NewRequest {
                poster: Poster::Facility(facility),
                node: 0,
                good: 0,
                min_grade: QualityGrade::Low,
                quantity: 2,
                reward: 3,
                posted: 1,
                deadline: 3,
            })
        };
        board.push(request(1));
        let flying = board.push(request(2));
        assert_eq!(board.send_flight(flying, 1, 1, 9), Some(3));
        assert_eq!(board.withdraw(Poster::Facility(2)).len(), 1);
        board.compact();
        assert_eq!(board.flights[0].request, -1);
        board.owed.push(Owed {
            to: Payee::Poster {
                poster: Poster::Facility(3),
                payer: -1,
            },
            coins: 1,
            node: 0,
        });
        board.set_opted_in(4, true);

        let mut used = [false; 5];
        board.referred_facilities(&mut used);
        assert_eq!(used, [false, true, true, true, true]);
        for f in 1..5 {
            assert_ne!(board.facility_dump(f), board.facility_dump(0));
        }

        board.withdraw(Poster::Facility(1));
        board.flights.clear();
        board.owed.clear();
        board.set_opted_in(4, false);
        used.fill(false);
        board.referred_facilities(&mut used);
        assert_eq!(used, [false; 5]);
        for f in 1..5 {
            board.clear_facility(f);
            assert_eq!(
                board.facility_dump(f),
                RequestBoard::default().facility_dump(f)
            );
        }
    }
}

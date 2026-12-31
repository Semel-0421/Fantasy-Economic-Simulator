//! Lots and bonds (economy-flow spec 6.4): a taker reserves a lot of a request and pledges a bond of
//! `request.bond_permille` of the lot's reward. The board holds the bond as money (the ledger counts
//! it at the request's node, like the escrow). It goes back to the taker with the payment, or to the
//! poster when the lot is not delivered; coins that cannot reach their owner inside the board wait
//! in `owed` until `settle::pay_owed` credits them.
use super::purse::split_back;
use super::{poster_of_save, PlayerRequestStatus, Poster, RequestBoard};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// The lot a merchant group holds on a request. A group holds at most one. The player holds lots
/// under group `player::PLAYER_GROUP` (-1), which sorts before every merchant group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
    /// Index of the request (valid until the next sweep, which remaps it).
    pub request: usize,
    pub group: i32,
    pub units: i64,
    /// Coins pledged; held by the board.
    pub bond: i64,
    /// The market the group still has to buy at, or -1 once it holds the goods. For the player's
    /// lot: the continent whose coins pledged the bond (the coins go back there).
    pub source: i32,
}

/// How a save names who is owed: a group is 0; the posters by their kind.
const OWED_PLAYER: i32 = 3;
const OWED_POSTERS: [i32; 3] = [1, 2, 4];
const OWED_CHEST: i32 = 5;

/// Who coins held by the board are owed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payee {
    /// A merchant group (by row): its bond back.
    Group(i32),
    /// The player: the bond back, in the coins of this continent.
    Player(i32),
    /// A poster: a forfeited bond. `payer` is the paying house of a town's request, -1 for its
    /// households.
    Poster { poster: Poster, payer: i32 },
    /// The chest for the poor of the place: its part of a forfeited bond.
    Chest,
}

/// Coins the board holds for someone, counted at `node` (the request's) by the money ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owed {
    pub to: Payee,
    pub coins: i64,
    pub node: i32,
}

/// What ending a lot did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LotEnd {
    pub lot: Lot,
    /// Bond coins that go back to the group.
    pub back: i64,
    /// Bond coins that go to the poster.
    pub forfeit: i64,
}

impl RequestBoard {
    pub fn lots(&self) -> &[Lot] {
        &self.lots
    }

    /// The lot `group` holds, if any.
    pub fn lot_of(&self, group: i32) -> Option<&Lot> {
        self.lots
            .binary_search_by_key(&group, |l| l.group)
            .ok()
            .map(|i| &self.lots[i])
    }

    /// Coins the board holds for someone until they can be credited.
    pub fn owed(&self) -> &[Owed] {
        &self.owed
    }

    /// The posters among them, with the node.
    pub(crate) fn owed_posters(&self) -> impl Iterator<Item = (Poster, i32)> + '_ {
        self.owed.iter().filter_map(|owed| match owed.to {
            Payee::Poster { poster, .. } => Some((poster, owed.node)),
            Payee::Group(_) | Payee::Player(_) | Payee::Chest => None,
        })
    }

    /// Coins the board holds as bonds and owed payments (the money ledger counts them).
    pub fn bond_coins(&self) -> i64 {
        self.lots.iter().map(|l| l.bond).sum::<i64>()
            + self.owed.iter().map(|o| o.coins).sum::<i64>()
    }

    /// The bond of a lot of `units` at `reward` a unit, rounded up so a bond is never nothing.
    pub fn bond_for(permille: i32, reward: i64, units: i64) -> i64 {
        if permille <= 0 {
            return 0;
        }
        (reward * units * i64::from(permille) + 999) / 1000
    }

    /// Reserves a lot of `units` for `group` that has pledged `bond` (the caller took the coins out
    /// of its cash). Returns false, changing nothing, when the group holds a lot already or the
    /// request cannot give that many units.
    pub fn take_lot(
        &mut self,
        request: usize,
        group: i32,
        units: i64,
        bond: i64,
        source: i32,
    ) -> bool {
        let Err(at) = self.lots.binary_search_by_key(&group, |l| l.group) else {
            return false;
        };
        let open = self
            .requests
            .get(request)
            .filter(|q| !q.closed)
            .map(|q| q.open);
        if units <= 0 || open.is_none_or(|open| open < units) {
            return false;
        }
        self.reserve(request, units);
        self.lots.insert(
            at,
            Lot {
                request,
                group,
                units,
                bond,
                source,
            },
        );
        true
    }

    /// The group bought what it holds: from now on the lot is carried to the poster.
    pub fn set_bought(&mut self, group: i32) {
        if let Ok(i) = self.lots.binary_search_by_key(&group, |l| l.group) {
            self.lots[i].source = -1;
        }
    }

    /// The group could only get `units` of its lot: the rest goes back to open, and its share of
    /// the bond back to the group. Returns the bond coins that go back.
    pub fn shrink_lot(&mut self, group: i32, units: i64) -> i64 {
        let Ok(i) = self.lots.binary_search_by_key(&group, |l| l.group) else {
            return 0;
        };
        let lot = self.lots[i];
        if units >= lot.units {
            return 0;
        }
        let units = units.max(0);
        self.release(lot.request, lot.units - units);
        let back = lot.bond * (lot.units - units) / lot.units;
        self.lots[i].units = units;
        self.lots[i].bond -= back;
        back
    }

    /// Ends the lot of `group`: its undelivered units go back to open. `lost` of the lot's units
    /// are the group's fault (goods lost or not bought): that share of the bond is forfeited, the
    /// rest comes back. The caller credits both.
    pub fn end_lot(&mut self, group: i32, delivered: i64, lost: i64) -> Option<LotEnd> {
        let i = self.lots.binary_search_by_key(&group, |l| l.group).ok()?;
        let lot = self.lots.remove(i);
        self.release(lot.request, lot.units - delivered);
        let forfeit = if lot.units > 0 {
            lot.bond * lost.clamp(0, lot.units) / lot.units
        } else {
            0
        };
        Some(LotEnd {
            lot,
            back: lot.bond - forfeit,
            forfeit,
        })
    }

    /// Credits the poster of a request with forfeited bond coins (they wait in `owed`): those who
    /// pay for it by their parts of its account.
    pub fn forfeit_to_poster(&mut self, request: usize, coins: i64) {
        let q = self.requests[request];
        let poster = q.poster;
        let to = |payer: i32| Payee::Poster { poster, payer };
        let payees = [to(-1), Payee::Chest, to(q.payer)];
        for (to, coins) in payees.into_iter().zip(split_back(coins, q.parts())) {
            if coins > 0 {
                let node = q.node;
                self.owed.push(Owed { to, coins, node });
            }
        }
    }

    /// Takes the coins the board owes out of the queue.
    pub(crate) fn take_owed(&mut self) -> Vec<Owed> {
        std::mem::take(&mut self.owed)
    }

    pub(crate) fn set_lot_bond(&mut self, group: i32, amount: i64) {
        let i = self
            .lots
            .binary_search_by_key(&group, |lot| lot.group)
            .expect("reserved lot");
        self.lots[i].bond = amount;
    }

    /// Ends every lot on request `r` with the bond going to the poster (`forfeit`) or back to the
    /// groups; the units are not released (the caller is ending the request).
    pub(super) fn drop_lots_of(
        &mut self,
        r: usize,
        forfeit: bool,
    ) -> Option<(Lot, PlayerRequestStatus)> {
        let q = self.requests[r];
        let mut player_lot = None;
        let status = if forfeit {
            PlayerRequestStatus::Expired
        } else {
            PlayerRequestStatus::Withdrawn
        };
        let mut i = 0;
        while i < self.lots.len() {
            if self.lots[i].request != r {
                i += 1;
                continue;
            }
            let lot = self.lots.remove(i);
            if lot.group == super::player::PLAYER_GROUP {
                player_lot = Some((lot, status));
            }
            if forfeit {
                self.forfeit_to_poster(r, lot.bond);
                continue;
            }
            let to = if lot.group == super::player::PLAYER_GROUP {
                Payee::Player(lot.source.max(0))
            } else {
                Payee::Group(lot.group)
            };
            if lot.bond > 0 {
                self.owed.push(Owed {
                    to,
                    coins: lot.bond,
                    node: q.node,
                });
            }
        }
        player_lot
    }

    /// Lots follow their requests when the sweep removes entries.
    pub(super) fn remap_lots(&mut self, keep: &[bool]) {
        let mut new_index = Vec::with_capacity(keep.len());
        let mut next = 0;
        for &k in keep {
            new_index.push(next);
            next += usize::from(k);
        }
        for lot in &mut self.lots {
            lot.request = new_index[lot.request];
        }
    }

    pub(super) fn write_lots(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.lots.len() as i32);
        for l in &self.lots {
            let _ = w.write_i32(l.request as i32);
            let _ = w.write_i32(l.group);
            let _ = w.write_i64(l.units);
            let _ = w.write_i64(l.bond);
            let _ = w.write_i32(l.source);
        }
        let _ = w.write_i32(self.owed.len() as i32);
        for o in &self.owed {
            match o.to {
                Payee::Group(g) => {
                    let _ = w.write_i32(0);
                    let _ = w.write_i32(g);
                    let _ = w.write_i32(-1);
                }
                Payee::Player(continent) => {
                    let _ = w.write_i32(OWED_PLAYER);
                    let _ = w.write_i32(continent);
                    let _ = w.write_i32(-1);
                }
                Payee::Chest => {
                    let _ = w.write_i32(OWED_CHEST);
                    let _ = w.write_i32(-1);
                    let _ = w.write_i32(-1);
                }
                Payee::Poster { poster, payer } => {
                    let (kind, id) = poster.parts();
                    let _ = w.write_i32(OWED_POSTERS[kind as usize]);
                    let _ = w.write_i32(id);
                    let _ = w.write_i32(payer);
                }
            }
            let _ = w.write_i64(o.coins);
            let _ = w.write_i32(o.node);
        }
    }

    pub(super) fn read_lots(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let count = r.read_i32()?;
        if count < 0 {
            return Err(IoError::InvalidLength);
        }
        self.lots.clear();
        for _ in 0..count {
            self.lots.push(Lot {
                request: usize::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?,
                group: r.read_i32()?,
                units: r.read_i64()?,
                bond: r.read_i64()?,
                source: r.read_i32()?,
            });
        }
        let count = r.read_i32()?;
        if count < 0 {
            return Err(IoError::InvalidLength);
        }
        self.owed.clear();
        for _ in 0..count {
            let kind = r.read_i32()?;
            let id = r.read_i32()?;
            let payer = r.read_i32()?;
            let to = match kind {
                0 => Payee::Group(id),
                OWED_PLAYER => Payee::Player(id),
                OWED_CHEST => Payee::Chest,
                _ => {
                    let kind = OWED_POSTERS.iter().position(|&of| of == kind);
                    let kind = kind.ok_or(IoError::InvalidLength)? as i32;
                    let poster = poster_of_save(kind, id, version)?;
                    Payee::Poster { poster, payer }
                }
            };
            self.owed.push(Owed {
                to,
                coins: r.read_i64()?,
                node: r.read_i32()?,
            });
        }
        Ok(())
    }
}

// A reservation names a board entry by index, and its units are included in the entry's reserved.
const _: fn(&Lot) = |Lot {
                         request: _,
                         group: _,
                         units: _,
                         bond: _,
                         source: _,
                     }| {};

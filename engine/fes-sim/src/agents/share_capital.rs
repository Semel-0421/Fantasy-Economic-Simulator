//! The number of shares an issuer has, and the one event that tells of a change in it (Plan 4a
//! Tasks 10 and 10A, spec O6–O9, K1–K11).
mod companies;
mod write_off;

use super::asset_prices::Refs;
use super::columns::{read_list, write_col, Elem};
use super::credit::BondOffers;
use crate::context::SimContext;
use crate::events::EventBus;
use crate::world::{Component, NodeBanks, NodeTable, WorldState};
pub use companies::{
    facility_debt, lent_share_limit, listing_room, outside_cap, outside_equity, outstanding,
    own_shares, quarterly_share_changes, wrote_off_lately,
};
pub(crate) use companies::{pay_for_short, pay_share_holder};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
pub(crate) use write_off::note_bankruptcy_price;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareIssuer {
    /// A bank's group.
    Bank(i32),
    Facility(i32),
    Venture(i32),
    Company(i32),
}

impl ShareIssuer {
    /// The kind and the row an event names: 0 bank, 1 facility, 2 venture, 3 company.
    pub fn code(self) -> (u8, i32) {
        match self {
            Self::Bank(group) => (0, group),
            Self::Facility(row) => (1, row),
            Self::Venture(row) => (2, row),
            Self::Company(group) => (3, group),
        }
    }

    pub fn from_code(kind: u8, issuer: i32) -> Option<Self> {
        match kind {
            0 => Some(Self::Bank(issuer)),
            1 => Some(Self::Facility(issuer)),
            2 => Some(Self::Venture(issuer)),
            3 => Some(Self::Company(issuer)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ShareChange {
    PaidIssue = 1,
    BonusIssue = 2,
    Consolidation = 3,
    BuyBack = 4,
    WriteOff = 5,
}

/// An issuer has more or fewer shares than before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShareCountChanged {
    /// With `issuer`, a `ShareIssuer::code`.
    pub issuer_kind: u8,
    pub issuer: i32,
    /// A `ShareChange`.
    pub change: u8,
    /// Shares added; negative when removed.
    pub count: i64,
    /// Coins the change paid the player; negative when the player paid.
    pub player_coins: i64,
    pub turn: i32,
}

/// The player's part of a paid issue, set aside at the issue price until it lapses (spec K4a).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IssueRight {
    pub issuer_kind: u8,
    pub issuer: i32,
    pub count: i64,
    pub price: Fx,
    pub lapses_turn: i32,
}

/// One change of a facility's or venture's share count, as its group's filing lists it (K11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShareChangeRecord {
    pub issuer_kind: u8,
    pub issuer: i32,
    pub group: i32,
    pub change: u8,
    pub turn: i32,
    /// Added; negative when removed.
    pub shares: i64,
    /// Raised by the company; negative when it paid.
    pub coins: i64,
    pub proceeds: i64,
    pub loan_repaid: i64,
    pub residual: i64,
    /// The price at the start of the week of the seizure or takeover.
    pub price_before: i64,
    /// (price_before − residual per share) × (shares outstanding + short_shares).
    pub holders_loss: i64,
    pub short_shares: i64,
    pub short_gain: i64,
    /// The coins the short sale brought in, less what was paid to close it.
    pub short_realised: i64,
}

/// Share counts of facilities and ventures, their changes and the player's open rights
/// (`agents.share_capital`, version 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareCapital {
    /// Per facility: shares outstanding.
    pub facility_shares: Vec<i32>,
    /// Per facility: the price without the premium when its shares were first counted (K3); 0
    /// until the first week sets it.
    pub facility_reference: Vec<i64>,
    /// Per facility: the latest `ShareChange` (0 none) and its turn.
    pub facility_change: Vec<(u8, i32)>,
    pub venture_shares: Vec<i32>,
    pub venture_change: Vec<(u8, i32)>,
    pub records: Vec<ShareChangeRecord>,
    /// Per facility: the price at the start of the turn of its seizure or takeover, kept until the
    /// write-off; 0 when there is none.
    pub bankruptcy_price: Vec<i64>,
    pub rights: Vec<IssueRight>,
}

fn put<T: Elem>(w: &mut DotNetWriter<Vec<u8>>, v: T) {
    v.put(w);
}

fn write_pairs(w: &mut DotNetWriter<Vec<u8>>, pairs: &[(u8, i32)]) {
    write_col(w, &pairs.iter().map(|p| p.0).collect::<Vec<_>>());
    write_col(w, &pairs.iter().map(|p| p.1).collect::<Vec<_>>());
}

fn read_pairs(r: &mut DotNetReader) -> Result<Vec<(u8, i32)>, IoError> {
    let (mut kinds, mut turns) = (Vec::<u8>::new(), Vec::<i32>::new());
    read_list(r, &mut kinds)?;
    read_list(r, &mut turns)?;
    if kinds.len() != turns.len() {
        return Err(IoError::InvalidLength);
    }
    Ok(kinds.into_iter().zip(turns).collect())
}

fn read_count(r: &mut DotNetReader, size: usize) -> Result<usize, IoError> {
    let count = usize::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?;
    if count.saturating_mul(size) > r.remaining() {
        return Err(IoError::UnexpectedEof);
    }
    Ok(count)
}

impl ShareChangeRecord {
    const BYTES: usize = 1 + 4 + 4 + 1 + 4 + 8 * 10;

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        put(w, self.issuer_kind);
        put(w, self.issuer);
        put(w, self.group);
        put(w, self.change);
        put(w, self.turn);
        for v in self.longs() {
            put(w, v);
        }
    }

    /// A known change of a known kind of issuer, its amounts with room to be added up.
    fn valid(&self) -> bool {
        const MOST: i64 = i64::MAX / 4;
        ShareIssuer::from_code(self.issuer_kind, self.issuer).is_some()
            && self.issuer >= 0
            && (ShareChange::PaidIssue as u8..=ShareChange::WriteOff as u8).contains(&self.change)
            && self.longs().iter().all(|v| (-MOST..=MOST).contains(v))
    }

    fn longs(&self) -> [i64; 10] {
        [
            self.shares,
            self.coins,
            self.proceeds,
            self.loan_repaid,
            self.residual,
            self.price_before,
            self.holders_loss,
            self.short_shares,
            self.short_gain,
            self.short_realised,
        ]
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let (issuer_kind, issuer, group) = (r.read_u8()?, r.read_i32()?, r.read_i32()?);
        let (change, turn) = (r.read_u8()?, r.read_i32()?);
        let mut v = [0i64; 10];
        for x in &mut v {
            *x = r.read_i64()?;
        }
        let [shares, coins, proceeds, loan_repaid, residual, price_before, holders_loss, short_shares, short_gain, short_realised] =
            v;
        Ok(Self {
            issuer_kind,
            issuer,
            group,
            change,
            turn,
            shares,
            coins,
            proceeds,
            loan_repaid,
            residual,
            price_before,
            holders_loss,
            short_shares,
            short_gain,
            short_realised,
        })
    }
}

impl IssueRight {
    const BYTES: usize = 1 + 4 + 8 + 8 + 4;

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        put(w, self.issuer_kind);
        put(w, self.issuer);
        put(w, self.count);
        put(w, self.price.raw());
        put(w, self.lapses_turn);
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        Ok(Self {
            issuer_kind: r.read_u8()?,
            issuer: r.read_i32()?,
            count: r.read_i64()?,
            price: Fx::from_raw(r.read_i64()?),
            lapses_turn: r.read_i32()?,
        })
    }
}

impl Component for ShareCapital {
    fn key(&self) -> &'static str {
        "agents.share_capital"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.facility_shares);
        write_col(w, &self.facility_reference);
        write_pairs(w, &self.facility_change);
        write_col(w, &self.venture_shares);
        write_pairs(w, &self.venture_change);
        write_col(w, &self.bankruptcy_price);
        put(w, self.records.len() as i32);
        for record in &self.records {
            record.write(w);
        }
        put(w, self.rights.len() as i32);
        for right in &self.rights {
            right.write(w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.facility_shares)?;
        read_list(r, &mut self.facility_reference)?;
        self.facility_change = read_pairs(r)?;
        read_list(r, &mut self.venture_shares)?;
        self.venture_change = read_pairs(r)?;
        read_list(r, &mut self.bankruptcy_price)?;
        let facilities = self.facility_shares.len();
        if self.facility_reference.len() != facilities
            || self.facility_change.len() != facilities
            || self.bankruptcy_price.len() != facilities
            || self.venture_change.len() != self.venture_shares.len()
        {
            return Err(IoError::InvalidLength);
        }
        let records = read_count(r, ShareChangeRecord::BYTES)?;
        self.records = (0..records)
            .map(|_| ShareChangeRecord::read(r))
            .collect::<Result<_, _>>()?;
        if !self.records.iter().all(ShareChangeRecord::valid) {
            return Err(IoError::InvalidLength);
        }
        let rights = read_count(r, IssueRight::BYTES)?;
        self.rights = (0..rights)
            .map(|_| IssueRight::read(r))
            .collect::<Result<_, _>>()?;
        Ok(())
    }
}

impl ShareCapital {
    /// The player's open right in `issuer`, if any.
    /// Keeps the records of the filings kept: four quarters and the open one (K11).
    pub(crate) fn push_record(&mut self, record: ShareChangeRecord) {
        let oldest = record.turn - 5 * crate::clock::WEEKS_PER_QUARTER;
        self.records.retain(|r| r.turn > oldest);
        self.records.push(record);
    }

    /// The player's right in `issuer` that lapses first; a later issue's right stands behind it.
    pub fn right(&self, issuer: ShareIssuer) -> Option<&IssueRight> {
        let (kind, id) = issuer.code();
        self.rights
            .iter()
            .find(|r| r.issuer_kind == kind && r.issuer == id)
    }
}

/// What every change of a share count works with: the world, the events, the static tables and
/// this week's security offers.
pub struct Desk<'a> {
    pub world: &'a mut WorldState,
    pub events: &'a mut EventBus,
    pub r: Refs<'a>,
    pub offers: &'a mut BondOffers,
    pub turn: i32,
}

/// Runs `f` on a desk over `ctx`, with this week's offers taken out of the services and put back.
pub fn with_desk<R>(ctx: &mut SimContext, f: impl FnOnce(&mut Desk) -> R) -> R {
    let turn = ctx.turn();
    let mut offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
    let services = &ctx.services;
    let mut desk = Desk {
        world: &mut ctx.world,
        events: &mut ctx.events,
        r: Refs {
            db: &services.database,
            nodes: services.get::<NodeTable>(),
            banks: services.get::<NodeBanks>(),
        },
        offers: &mut offers,
        turn,
    };
    let out = f(&mut desk);
    *ctx.services.get_mut::<BondOffers>() = offers;
    out
}

impl Desk<'_> {
    /// Tells of a change of `issuer`'s count by `count` that paid the player `player_coins`; a
    /// bank's is also kept for its screen.
    pub(crate) fn announce(
        &mut self,
        issuer: ShareIssuer,
        change: ShareChange,
        count: i64,
        player_coins: i64,
    ) {
        if count == 0 {
            return;
        }
        if let ShareIssuer::Bank(bank) = issuer {
            let banks = self.world.get_mut::<super::PrivateBanks>();
            banks.share_change[bank as usize] = (change as u8, self.turn);
        }
        let (issuer_kind, issuer) = issuer.code();
        self.events.publish(ShareCountChanged {
            issuer_kind,
            issuer,
            change: change as u8,
            count,
            player_coins,
            turn: self.turn,
        });
    }

    /// Sets aside the player's part of a paid issue of `count` new shares when they hold `held` of
    /// `outstanding` (K4a); returns the shares set aside.
    pub(crate) fn set_aside_right(
        &mut self,
        issuer: ShareIssuer,
        (held, outstanding): (i64, i64),
        count: i64,
        price: Fx,
    ) -> i64 {
        if held <= 0 || outstanding <= 0 || count <= 0 {
            return 0;
        }
        let part = (i128::from(count) * i128::from(held) / i128::from(outstanding)) as i64;
        if part <= 0 {
            return 0;
        }
        // An earlier right in the same issuer keeps its own term and price beside this one.
        let (issuer_kind, id) = issuer.code();
        self.world
            .get_mut::<ShareCapital>()
            .rights
            .push(IssueRight {
                issuer_kind,
                issuer: id,
                count: part,
                price,
                lapses_turn: self.turn + 1,
            });
        part
    }

    /// Rights past their turn become a paid issue to the funds at this week's price (K4a).
    pub fn lapse_rights(&mut self) {
        let turn = self.turn;
        let capital = self.world.get_mut::<ShareCapital>();
        let (due, kept): (Vec<_>, Vec<_>) =
            capital.rights.iter().partition(|r| r.lapses_turn <= turn);
        capital.rights = kept;
        due.into_iter().for_each(|r| self.sell_lapsed_right(r));
    }

    fn sell_lapsed_right(&mut self, right: IssueRight) {
        match ShareIssuer::from_code(right.issuer_kind, right.issuer) {
            Some(ShareIssuer::Bank(bank)) => self.sell_lapsed_bank_right(bank, right.count),
            Some(issuer) => self.sell_lapsed_company_right(issuer, right.count),
            None => {}
        }
    }

    /// Scales the player's open right in `issuer` with a bonus issue (`up`) or a consolidation
    /// of `ratio`, its value kept (K6, O7a, O8).
    pub(crate) fn scale_rights(&mut self, issuer: ShareIssuer, up: bool, ratio: i64) {
        let (times, over) = if up { (ratio, 1) } else { (1, ratio) };
        let rights = &mut self.world.get_mut::<ShareCapital>().rights;
        for right in rights
            .iter_mut()
            .filter(|r| (r.issuer_kind, r.issuer) == issuer.code())
        {
            right.count = right.count * times / over;
            right.price = Fx::from_raw(right.price.raw() * over / times);
        }
        rights.retain(|r| r.count > 0);
    }
}

/// The weekly changes of the share counts that are not a bank's own: lapsed rights, regroupings
/// and, at a quarter's end, the facilities' buy-backs.
pub(super) fn step(ctx: &mut SimContext) {
    if ctx.world.try_get::<ShareCapital>().is_none() {
        return;
    }
    let quarter_end = ctx.turn() % crate::clock::WEEKS_PER_QUARTER == 0;
    with_desk(ctx, |desk| {
        desk.fit();
        desk.lapse_rights();
        desk.regroup_due();
        if quarter_end {
            desk.buy_back_facilities();
        }
    });
}

impl ShareCapital {
    pub(crate) fn clear_facility(&mut self, f: usize) {
        let Self {
            facility_shares,
            facility_reference,
            facility_change,
            venture_shares: _,
            venture_change: _,
            records,
            bankruptcy_price,
            rights,
        } = self;
        if f < facility_shares.len() {
            // The founding path restores the configured initial count.
            facility_shares[f] = 0;
            facility_reference[f] = 0;
            facility_change[f] = (0, 0);
            bankruptcy_price[f] = 0;
        }
        let key = ShareIssuer::Facility(f as i32).code();
        records.retain(
            |ShareChangeRecord {
                 issuer_kind,
                 issuer,
                 group: _,
                 change: _,
                 turn: _,
                 shares: _,
                 coins: _,
                 proceeds: _,
                 loan_repaid: _,
                 residual: _,
                 price_before: _,
                 holders_loss: _,
                 short_shares: _,
                 short_gain: _,
                 short_realised: _,
             }| (*issuer_kind, *issuer) != key,
        );
        rights.retain(
            |IssueRight {
                 issuer_kind,
                 issuer,
                 count: _,
                 price: _,
                 lapses_turn: _,
             }| (*issuer_kind, *issuer) != key,
        );
    }

    pub(crate) fn reset_facility_shares(&mut self, f: usize, initial_shares: i32) {
        if let Some(shares) = self.facility_shares.get_mut(f) {
            *shares = initial_shares;
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let Self {
            facility_shares,
            facility_reference,
            facility_change,
            venture_shares: _,
            venture_change: _,
            records,
            bankruptcy_price,
            rights,
        } = self;
        let key = ShareIssuer::Facility(f as i32).code();
        let records: Vec<_> = records
            .iter()
            .filter_map(|record| {
                let ShareChangeRecord {
                    issuer_kind,
                    issuer,
                    group,
                    change,
                    turn,
                    shares,
                    coins,
                    proceeds,
                    loan_repaid,
                    residual,
                    price_before,
                    holders_loss,
                    short_shares,
                    short_gain,
                    short_realised,
                } = record;
                ((*issuer_kind, *issuer) == key).then_some((
                    "f",
                    issuer_kind,
                    group,
                    change,
                    turn,
                    shares,
                    coins,
                    (
                        proceeds,
                        loan_repaid,
                        residual,
                        price_before,
                        holders_loss,
                        short_shares,
                        short_gain,
                        short_realised,
                    ),
                ))
            })
            .collect();
        let rights: Vec<_> = rights
            .iter()
            .filter_map(|right| {
                let IssueRight {
                    issuer_kind,
                    issuer,
                    count,
                    price,
                    lapses_turn,
                } = right;
                ((*issuer_kind, *issuer) == key).then_some((
                    "f",
                    issuer_kind,
                    count,
                    price,
                    lapses_turn,
                ))
            })
            .collect();
        let values = (
            facility_shares.get(f),
            facility_reference.get(f),
            facility_change.get(f),
            bankruptcy_price.get(f),
        );
        format!("{values:?} {records:?} {rights:?}")
    }
}

#[cfg(test)]
mod facility_reuse_tests {
    use super::{IssueRight, ShareCapital, ShareChange, ShareChangeRecord, ShareIssuer};
    use fes_data::SimulationConfig;

    #[test]
    fn share_capital_agrees_with_a_new_row_at_the_configured_count() {
        let mut config = SimulationConfig::defaults();
        config.facility_shares = 137;
        let mut capital = ShareCapital::default();
        capital.fit(3, 1, &config);
        let (issuer_kind, issuer) = ShareIssuer::Facility(1).code();
        let (venture_kind, _) = ShareIssuer::Venture(1).code();
        let record = ShareChangeRecord {
            issuer_kind,
            issuer,
            shares: 50,
            group: 2,
            change: ShareChange::PaidIssue as u8,
            ..Default::default()
        };
        let right = IssueRight {
            issuer_kind,
            issuer,
            count: 5,
            lapses_turn: 1,
            ..Default::default()
        };
        let venture_record = ShareChangeRecord {
            issuer_kind: venture_kind,
            ..record
        };
        let venture_right = IssueRight {
            issuer_kind: venture_kind,
            ..right
        };
        capital.facility_shares[1] = 187;
        capital.facility_reference[1] = 40;
        capital.facility_change[1] = (ShareChange::PaidIssue as u8, 0);
        capital.bankruptcy_price[1] = 53;
        capital.records.extend([record, venture_record]);
        capital.rights.extend([right, venture_right]);

        capital.clear_facility(1);
        capital.reset_facility_shares(1, config.facility_shares);
        assert_eq!(capital.facility_dump(1), capital.facility_dump(2));
        assert_eq!(capital.facility_shares[1], 137);
        assert_eq!(capital.records, [venture_record]);
        assert_eq!(capital.rights, [venture_right]);
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;

    fn loads(change: impl FnOnce(ShareChangeRecord) -> ShareChangeRecord) -> bool {
        let record = ShareChangeRecord {
            issuer_kind: 1,
            change: ShareChange::WriteOff as u8,
            shares: -100,
            ..Default::default()
        };
        let capital = ShareCapital {
            records: vec![change(record)],
            ..Default::default()
        };
        let mut w = DotNetWriter::new(Vec::new());
        capital.write(&mut w);
        let bytes = w.into_inner();
        let mut read = ShareCapital::default();
        let loaded = read.read(&mut DotNetReader::new(&bytes), 1).is_ok();
        assert!(!loaded || read == capital);
        loaded
    }

    #[test]
    fn a_record_no_desk_wrote_is_refused() {
        assert!(loads(|r| r));
        assert!(loads(|r| ShareChangeRecord { coins: -5, ..r }));
        assert!(!loads(|r| ShareChangeRecord {
            issuer_kind: 4,
            ..r
        }));
        assert!(!loads(|r| ShareChangeRecord { issuer: -1, ..r }));
        assert!(!loads(|r| ShareChangeRecord { change: 0, ..r }));
        assert!(!loads(|r| ShareChangeRecord { change: 6, ..r }));
        assert!(!loads(|r| ShareChangeRecord {
            shares: i64::MIN,
            ..r
        }));
        assert!(!loads(|r| ShareChangeRecord {
            coins: i64::MAX,
            ..r
        }));
    }
}

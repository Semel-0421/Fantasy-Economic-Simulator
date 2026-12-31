//! Section `world.works`.
use super::*;
use crate::world::roads::{NO_OWNER, PLAYER_OWNER};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// The house of node 0; those of the others count down from here.
const FIRST_HOUSE: i32 = -1000;

impl WorkHolder {
    /// The nation index, `PLAYER_OWNER`, `NO_OWNER`, or the code of a house.
    pub fn code(self) -> i32 {
        match self {
            Self::Nation(nation) => nation,
            Self::House(node) => FIRST_HOUSE - node,
            Self::Player => PLAYER_OWNER,
            Self::Nobody => NO_OWNER,
        }
    }

    fn from_code(code: i32) -> Option<Self> {
        match code {
            PLAYER_OWNER => Some(Self::Player),
            NO_OWNER => Some(Self::Nobody),
            nation if nation >= 0 => Some(Self::Nation(nation)),
            house if house <= FIRST_HOUSE => FIRST_HOUSE.checked_sub(house).map(Self::House),
            _ => None,
        }
    }
}

/// A count that the rest of the section can hold.
fn read_count(r: &mut DotNetReader, bytes_each: usize) -> Result<usize, IoError> {
    let count = usize::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?;
    if count.saturating_mul(bytes_each) > r.remaining() {
        return Err(IoError::UnexpectedEof);
    }
    Ok(count)
}

/// Tiles in the order given, each of a map of `size` and none twice.
pub fn read_tiles(r: &mut DotNetReader, size: usize) -> Result<Vec<u32>, IoError> {
    let mut seen = BTreeSet::new();
    (0..read_count(r, 4)?)
        .map(|_| {
            let tile = u32::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?;
            let fits = (tile as usize) < size && seen.insert(tile);
            fits.then_some(tile).ok_or(IoError::InvalidLength)
        })
        .collect()
}

pub fn write_tiles(w: &mut DotNetWriter<Vec<u8>>, tiles: &[u32]) {
    let _ = w.write_i32(tiles.len() as i32);
    for &tile in tiles {
        let _ = w.write_i32(tile as i32);
    }
}

/// The most that all sites of a save may cost together; what is worked out of a price fits.
const MAX_PRICES: i64 = i64::MAX / 1_000_000;

impl Site {
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.id);
        let _ = w.write_i64(self.price);
        for value in [self.weeks, self.steps, self.idle, self.got.len() as i32] {
            let _ = w.write_i32(value);
        }
        for &units in &self.got {
            let _ = w.write_i32(units);
        }
    }

    /// Whether its goods are those of its bill is asked where the data are at hand.
    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let site = Self {
            id: r.read_i32()?,
            price: r.read_i64()?,
            weeks: r.read_i32()?,
            steps: r.read_i32()?,
            idle: r.read_i32()?,
            got: (0..read_count(r, 4)?)
                .map(|_| r.read_i32())
                .collect::<Result<_, _>>()?,
        };
        let fits = site.id >= 0
            && (0..=MAX_PRICES).contains(&site.price)
            && site.weeks >= 1
            && (0..=site.weeks).contains(&site.steps)
            && site.idle >= 0
            && site.got.iter().all(|&units| units >= 0);
        fits.then_some(site).ok_or(IoError::InvalidLength)
    }
}

fn read_flag(r: &mut DotNetReader) -> Result<bool, IoError> {
    match r.read_u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(IoError::InvalidLength),
    }
}

impl Work {
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_u8(self.kind as u8);
        write_tiles(w, &self.tiles);
        let _ = w.write_i32(self.granted_by.len() as i32);
        for &node in &self.granted_by {
            let _ = w.write_i32(node);
        }
        for value in [self.holder.code(), self.from, self.to, self.finished_by] {
            let _ = w.write_i32(value);
        }
        let _ = w.write_u8(u8::from(self.finished));
        let _ = w.write_i32(self.condition);
        let _ = w.write_u8(u8::from(self.site.is_some()));
        self.site.iter().for_each(|site| site.write(w));
        let _ = w.write_i32(self.facility);
    }

    fn read(r: &mut DotNetReader, size: usize, version: i32) -> Result<Self, IoError> {
        let wrong = || IoError::InvalidLength;
        let kind = usize::from(r.read_u8()?);
        let work = Self {
            kind: *WorkKind::ALL.get(kind).ok_or_else(wrong)?,
            tiles: read_tiles(r, size)?,
            granted_by: (0..read_count(r, 4)?)
                .map(|_| r.read_i32())
                .collect::<Result<_, _>>()?,
            holder: WorkHolder::from_code(r.read_i32()?).ok_or_else(wrong)?,
            from: r.read_i32()?,
            to: r.read_i32()?,
            finished_by: r.read_i32()?,
            finished: read_flag(r)?,
            condition: r.read_i32()?,
            site: if version >= 2 && read_flag(r)? {
                Some(Site::read(r)?)
            } else {
                None
            },
            facility: if version >= 3 { r.read_i32()? } else { -1 },
        };
        let one_tile = work.kind.is_on_road() || work.tiles.len() == 1;
        let whole = work.is_stretch() || work.is_standing() || work.condition == MAX_CONDITION;
        let fits = !work.tiles.is_empty()
            && (work.facility == -1
                || work.facility >= 0 && work.finished && work.kind.is_on_land())
            && one_tile
            && whole
            && (work.is_stretch() || work.holder != WorkHolder::Nobody)
            && !(work.finished && work.site.is_some())
            && (1..=MAX_CONDITION).contains(&work.condition)
            && work.finished_by >= BEFORE_START;
        fits.then_some(work).ok_or_else(wrong)
    }
}

impl TileWorks {
    /// No two sites of one id, and all prices in reach of the sums.
    fn sites_are_sound(&self) -> bool {
        let mut seen = BTreeSet::new();
        let mut sum = self.sites().map(|(_, site)| site.price);
        self.sites().all(|(_, site)| seen.insert(site.id))
            && sum
                .try_fold(0i64, |sum, price| sum.checked_add(price))
                .is_some_and(|sum| sum <= MAX_PRICES)
    }
}

impl Component for TileWorks {
    fn key(&self) -> &'static str {
        "world.works"
    }

    fn version(&self) -> i32 {
        3
    }

    /// An open work of version 1 was paid whole: it has no site and ends in its week (K-m).
    fn reads_version(&self, version: i32) -> bool {
        (1..=self.version()).contains(&version)
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.size as i32);
        let _ = w.write_i32(self.works.len() as i32);
        self.works.iter().for_each(|work| work.write(w));
    }

    /// Another tile count than this map's is `IoError::InvalidLength`.
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if usize::try_from(r.read_i32()?) != Ok(self.size) {
            return Err(IoError::InvalidLength);
        }
        // Kind, a tile, a grantor, holder, both places, the week, finished, condition, site and facility.
        let bytes_each = match version {
            1 => 38,
            2 => 39,
            _ => 43,
        };
        self.works = (0..read_count(r, bytes_each)?)
            .map(|_| Work::read(r, self.size, version))
            .collect::<Result<_, _>>()?;
        if r.remaining() != 0 || !self.sites_are_sound() {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

//! Section `world.works`.
use super::*;
use crate::world::roads::{NO_OWNER, PLAYER_OWNER};
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

impl WorkHolder {
    /// The nation index, `PLAYER_OWNER` or `NO_OWNER`.
    pub fn code(self) -> i32 {
        match self {
            Self::Nation(nation) => nation,
            Self::Player => PLAYER_OWNER,
            Self::Nobody => NO_OWNER,
        }
    }

    fn from_code(code: i32) -> Option<Self> {
        match code {
            PLAYER_OWNER => Some(Self::Player),
            NO_OWNER => Some(Self::Nobody),
            nation if nation >= 0 => Some(Self::Nation(nation)),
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
    }

    fn read(r: &mut DotNetReader, size: usize) -> Result<Self, IoError> {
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
            finished: match r.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(wrong()),
            },
            condition: r.read_i32()?,
        };
        let one_tile = work.kind.is_on_road() || work.tiles.len() == 1;
        let whole = work.is_stretch() || work.condition == MAX_CONDITION;
        let fits = !work.tiles.is_empty()
            && one_tile
            && whole
            && (work.is_stretch() || work.holder != WorkHolder::Nobody)
            && (1..=MAX_CONDITION).contains(&work.condition)
            && work.finished_by >= BEFORE_START;
        fits.then_some(work).ok_or_else(wrong)
    }
}

impl Component for TileWorks {
    fn key(&self) -> &'static str {
        "world.works"
    }

    fn version(&self) -> i32 {
        1
    }

    fn reads_version(&self, version: i32) -> bool {
        version == self.version()
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.size as i32);
        let _ = w.write_i32(self.works.len() as i32);
        self.works.iter().for_each(|work| work.write(w));
    }

    /// Another tile count than this map's is `IoError::InvalidLength`.
    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        if usize::try_from(r.read_i32()?) != Ok(self.size) {
            return Err(IoError::InvalidLength);
        }
        // Kind, a tile, a grantor, holder, both places, the week, finished and condition.
        self.works = (0..read_count(r, 38)?)
            .map(|_| Work::read(r, self.size))
            .collect::<Result<_, _>>()?;
        if r.remaining() != 0 {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

//! V1: little-endian body length, header, then map and table sections.
//! Each section has a u16 ID, u32 row count and u32 byte length.
//! Rows contain map coordinates or monetary values only, never live remote stock.

use crate::clock::WEEKS_PER_YEAR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    Invalid,
    Version,
    Session,
    Request,
    Refresh,
    StaleRevision,
}
type Result<T> = std::result::Result<T, WireError>;
use WireError::Invalid;

#[derive(Debug, PartialEq, Eq)]
pub struct Batch {
    pub session: u32,
    pub request: u32,
    pub state_turn: i32,
    pub revision: u32,
    pub base: Option<u32>,
    pub seed: u64,
    /// Node ID, x, y.
    pub map: Vec<(u32, i32, i32)>,
    /// Row ID, signed amount, currency.
    pub table: Vec<(u32, i64, String)>,
}

/// Single pending transport call. Order identity lives outside this object.
pub struct Reply {
    session: u32,
    request: Option<u32>,
}
impl Reply {
    pub fn new(session: u32, request: u32) -> Self {
        Self {
            session,
            request: Some(request),
        }
    }
    pub fn receive(&mut self, bytes: &[u8], current: Option<u32>) -> Result<Batch> {
        let mut r = Reader(bytes);
        let len = r.u32()? as usize;
        if len != r.0.len() {
            return Err(Invalid);
        }
        if r.u16()? != 1 {
            return Err(WireError::Version);
        }
        let session = r.u32()?;
        let request = r.u32()?;
        if session != self.session {
            return Err(WireError::Session);
        }
        if Some(request) != self.request {
            return Err(WireError::Request);
        }
        let state_turn = r.i32()?;
        let revision = r.u32()?;
        let raw = r.u32()?;
        let base = (raw != u32::MAX).then_some(raw);
        validate(state_turn, revision, base)?;
        let seed = u64::from_le_bytes(r.array()?);
        if r.u16()? != 2 {
            return Err(Invalid);
        }
        let (count, mut rows) = r.section(1, 12)?;
        if rows.0.len() != count * 12 {
            return Err(Invalid);
        }
        let mut map = Vec::with_capacity(count);
        for _ in 0..count {
            map.push((rows.u32()?, rows.i32()?, rows.i32()?));
        }
        let (count, mut rows) = r.section(2, 15)?;
        let mut table = Vec::with_capacity(count);
        for _ in 0..count {
            let id = rows.u32()?;
            let amount = i64::from_le_bytes(rows.array()?);
            let n = rows.u16()? as usize;
            if n == 0 {
                return Err(Invalid);
            }
            let currency = std::str::from_utf8(rows.take(n)?).map_err(|_| Invalid)?;
            table.push((id, amount, currency.to_owned()));
        }
        if !rows.0.is_empty() || !r.0.is_empty() {
            return Err(Invalid);
        }
        self.request = None;
        if base.is_some() && base != current {
            return Err(WireError::Refresh);
        }
        if base.is_none() && current.is_some_and(|known| revision < known) {
            return Err(WireError::StaleRevision);
        }
        Ok(Batch {
            session,
            request,
            state_turn,
            revision,
            base,
            seed,
            map,
            table,
        })
    }
}

fn validate(turn: i32, revision: u32, base: Option<u32>) -> Result<()> {
    if turn < 0 || base.is_some_and(|b| b >= revision) {
        return Err(Invalid);
    }
    Ok(())
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n).ok_or(Invalid)?;
        self.0 = rest;
        Ok(head)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Invalid)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.array()?))
    }
    fn section(&mut self, id: u16, min: usize) -> Result<(usize, Reader<'a>)> {
        if self.u16()? != id {
            return Err(Invalid);
        }
        let count = self.u32()? as usize;
        let len = self.u32()? as usize;
        if count > len / min {
            return Err(Invalid);
        }
        Ok((count, Reader(self.take(len)?)))
    }
}

fn size(n: usize) -> Result<[u8; 4]> {
    Ok(u32::try_from(n).map_err(|_| Invalid)?.to_le_bytes())
}

impl Batch {
    pub fn encode(&self) -> Result<Vec<u8>> {
        validate(self.state_turn, self.revision, self.base)?;
        let mut out = vec![0; 4];
        out.extend(1u16.to_le_bytes());
        out.extend(self.session.to_le_bytes());
        out.extend(self.request.to_le_bytes());
        out.extend(self.state_turn.to_le_bytes());
        out.extend(self.revision.to_le_bytes());
        out.extend(self.base.unwrap_or(u32::MAX).to_le_bytes());
        out.extend(self.seed.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(size(self.map.len())?);
        out.extend(size(self.map.len().checked_mul(12).ok_or(Invalid)?)?);
        for (id, x, y) in &self.map {
            out.extend(id.to_le_bytes());
            out.extend(x.to_le_bytes());
            out.extend(y.to_le_bytes());
        }
        out.extend(2u16.to_le_bytes());
        out.extend(size(self.table.len())?);
        let at = out.len();
        out.extend([0; 4]);
        for (id, amount, currency) in &self.table {
            let n = u16::try_from(currency.len()).map_err(|_| Invalid)?;
            if n == 0 {
                return Err(Invalid);
            }
            out.extend(id.to_le_bytes());
            out.extend(amount.to_le_bytes());
            out.extend(n.to_le_bytes());
            out.extend(currency.as_bytes());
        }
        let end = out.len();
        out[at..at + 4].copy_from_slice(&size(end - at - 4)?);
        out[..4].copy_from_slice(&size(end - 4)?);
        Ok(out)
    }
}

pub fn decimal_i64(s: &str) -> Result<i64> {
    canonical(s)
}
pub fn decimal_u64(s: &str) -> Result<u64> {
    canonical(s)
}
fn canonical<T: std::str::FromStr + ToString>(s: &str) -> Result<T> {
    let value = s.parse::<T>().map_err(|_| Invalid)?;
    if value.to_string() != s {
        return Err(Invalid);
    }
    Ok(value)
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReceiptDate {
    pub execution: (i32, i32),
    pub close_turn: i32,
    pub current: (i32, i32),
    pub scenario_week: Option<i32>,
}

pub fn receipt_date(turn: i32, start: Option<i32>) -> Result<ReceiptDate> {
    if turn < 0 || start.is_some_and(|s| s < 0 || s > turn) {
        return Err(Invalid);
    }
    let close_turn = turn.checked_add(1).ok_or(Invalid)?;
    let calendar = |t| (t / WEEKS_PER_YEAR + 1, t % WEEKS_PER_YEAR + 1);
    Ok(ReceiptDate {
        execution: calendar(turn),
        close_turn,
        current: calendar(close_turn),
        scenario_week: start.map(|s| close_turn - s),
    })
}

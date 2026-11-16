//! Versioned chronicle plus the road values needed to reconstruct unsaved routes.
use super::*;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
fn count(r: &mut DotNetReader) -> Result<usize, IoError> {
    usize::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)
}
fn write_event(w: &mut DotNetWriter<Vec<u8>>, e: &HistoryEvent) {
    let _ = w.write_u8(e.kind as u8);
    let _ = w.write_i32(e.region as i32);
    let _ = w.write_i32(e.node);
    let _ = w.write_i32(e.turn);
}
fn read_event(r: &mut DotNetReader) -> Result<HistoryEvent, IoError> {
    let kind = HistoryKind::from_byte(r.read_u8()?).ok_or(IoError::InvalidLength)?;
    let region = count(r)?;
    let node = r.read_i32()?;
    let turn = r.read_i32()?;
    if node < 0 || turn < 0 {
        return Err(IoError::InvalidLength);
    }
    Ok(HistoryEvent {
        kind,
        region,
        node,
        turn,
    })
}
impl Component for HistoryLog {
    fn key(&self) -> &'static str {
        "world.history"
    }
    fn version(&self) -> i32 {
        1
    }
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.events.len() as i32);
        for e in &self.events {
            write_event(w, e);
        }
        let _ = w.write_i32(self.applied.len() as i32);
        for a in &self.applied {
            write_event(w, &a.event);
            let _ = w.write_i32(a.turn);
            let _ = w.write_i32(a.multiplier_permille);
            let _ = w.write_i32(a.duration_weeks);
            let _ = w.write_i32(a.facilities.len() as i32);
            for &f in &a.facilities {
                let _ = w.write_i32(f);
            }
            let _ = w.write_i32(a.roads.len() as i32);
            for road in &a.roads {
                let _ = w.write_i32(road.route as i32);
                let _ = w.write_i32(road.cost);
                let _ = w.write_i32(road.turns);
            }
        }
    }
    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 1 {
            return Err(IoError::InvalidLength);
        }
        let mut log = Self::default();
        for _ in 0..count(r)? {
            log.events.push(read_event(r)?);
        }
        for _ in 0..count(r)? {
            let applied = read_applied(r)?;
            if !log.events.contains(&applied.event)
                || log.applied.iter().any(|a| a.event == applied.event)
            {
                return Err(IoError::InvalidLength);
            }
            log.applied.push(applied);
        }
        *self = log;
        Ok(())
    }
}

fn read_applied(r: &mut DotNetReader) -> Result<AppliedHistoryEvent, IoError> {
    let event = read_event(r)?;
    let turn = r.read_i32()?;
    let multiplier_permille = r.read_i32()?;
    let duration_weeks = r.read_i32()?;
    if turn != event.turn || !(0..=1000).contains(&multiplier_permille) || duration_weeks < 0 {
        return Err(IoError::InvalidLength);
    }
    let mut facilities = Vec::new();
    for _ in 0..count(r)? {
        facilities.push(count(r)? as i32);
    }
    let mut roads = Vec::new();
    for _ in 0..count(r)? {
        let route = count(r)?;
        let cost = r.read_i32()?;
        let turns = r.read_i32()?;
        if cost < 0 || turns < 1 {
            return Err(IoError::InvalidLength);
        }
        roads.push(RoadChange { route, cost, turns });
    }
    Ok(AppliedHistoryEvent {
        event,
        turn,
        facilities,
        roads,
        multiplier_permille,
        duration_weeks,
    })
}

//! Active market modifiers (C# `MarketModifierTable`, section `economy.modifiers`, version 1).
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::defs::ModifierTarget;

/// A temporary multiplier on supply, demand or value for a node's subtree and one or all categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketModifier {
    pub node: i32,
    /// Category index, or -1 for all categories.
    pub category: i32,
    pub target: ModifierTarget,
    pub multiplier: Fx,
    /// The modifier is removed at the start of this turn.
    pub expires_turn: i32,
    /// Source event definition index, or -1 when created by code.
    pub source_event: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketModifierTable {
    active: Vec<MarketModifier>,
}

impl MarketModifierTable {
    /// Bytes of a saved modifier.
    const ROW_BYTES: usize = 25;

    pub fn active(&self) -> &[MarketModifier] {
        &self.active
    }

    pub fn add(&mut self, modifier: MarketModifier) {
        self.active.push(modifier);
    }

    /// Removes expired modifiers, preserving the order of the rest.
    pub fn remove_expired(&mut self, turn: i32) {
        self.active.retain(|m| m.expires_turn > turn);
    }
}

/// C# casts the saved byte without checking it; a value outside the enum is rejected here.
fn target_of(byte: u8) -> Result<ModifierTarget, IoError> {
    match byte {
        0 => Ok(ModifierTarget::Supply),
        1 => Ok(ModifierTarget::Demand),
        2 => Ok(ModifierTarget::Value),
        _ => Err(IoError::InvalidLength),
    }
}

impl Component for MarketModifierTable {
    fn key(&self) -> &'static str {
        "economy.modifiers"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.active.len() as i32);
        for m in &self.active {
            let _ = w.write_i32(m.node);
            let _ = w.write_i32(m.category);
            let _ = w.write_u8(m.target as u8);
            let _ = w.write_i64(m.multiplier.raw());
            let _ = w.write_i32(m.expires_turn);
            let _ = w.write_i32(m.source_event);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        self.active.clear();
        let count = r.read_i32()?;
        if usize::try_from(count).map_or(true, |n| n > r.remaining() / Self::ROW_BYTES) {
            return Err(IoError::InvalidLength);
        }
        for _ in 0..count {
            self.active.push(MarketModifier {
                node: r.read_i32()?,
                category: r.read_i32()?,
                target: target_of(r.read_u8()?)?,
                multiplier: Fx::from_raw(r.read_i64()?),
                expires_turn: r.read_i32()?,
                source_event: r.read_i32()?,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_impossible_number_of_modifiers_is_refused() {
        let saved = MarketModifierTable {
            active: vec![MarketModifier {
                node: 1,
                category: 2,
                target: target_of(0).unwrap(),
                multiplier: Fx::ONE,
                expires_turn: 9,
                source_event: 3,
            }],
        };
        let mut w = DotNetWriter::new(Vec::new());
        saved.write(&mut w);
        let bytes = w.into_inner();
        let read = |bytes: &[u8]| {
            let mut table = MarketModifierTable::default();
            table.read(&mut DotNetReader::new(bytes), 1).map(|()| table)
        };
        assert_eq!(read(&bytes).unwrap().active, saved.active);
        for count in [-1, i32::MIN, 2, i32::MAX] {
            let mut bad = bytes.clone();
            bad[..4].copy_from_slice(&count.to_le_bytes());
            assert!(
                matches!(read(&bad), Err(IoError::InvalidLength)),
                "{count} modifiers"
            );
        }
    }
}

//! Land at each place, including the sites of former workshops and research houses.
use super::columns::read_len;
use super::intermediation::state::{read_count, Wire};
use crate::stats::Account;
use crate::world::{Component, NodeTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;
use std::collections::BTreeSet;

/// The plot stays in use and belongs to the old owner up to the next founding or purchase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosedPlot {
    pub node: i32,
    pub since: i32,
    pub owner: Account,
    /// -1 for a research house, which has no tile.
    pub facility: i32,
    /// A state farm is already planned on this farm's tile.
    pub reserved: bool,
    /// Which bankruptcy owns the sale, even for multiple houses with no facility number.
    pub estate_week: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandState {
    /// Per node: plots in all.
    pub plots: Vec<i32>,
    /// Per node: plots with a facility on them.
    pub used: Vec<i32>,
    pub player_plots: Vec<i32>,
    /// In order of closing, including ties within a week.
    pub closed: Vec<ClosedPlot>,
    /// Levels of developed land whose original farm or mine has gone to another use.
    pub(crate) redeveloped: Vec<i32>,
}

impl LandState {
    pub fn offered(&self, n: usize) -> i32 {
        self.free(n)
            + self
                .closed
                .iter()
                .filter(|p| p.node as usize == n && !p.reserved)
                .count() as i32
    }

    /// `facility_nodes` lists the node of every facility, so each node's plots cover its facilities.
    pub fn new(nodes: &NodeTable, config: &SimulationConfig, facility_nodes: &[i32]) -> Self {
        let mut used = vec![0i32; nodes.count()];
        for node in facility_nodes {
            used[*node as usize] += 1;
        }
        let plots = (0..nodes.count())
            .map(|n| config.land_plots[usize::from(nodes.level[n])].max(used[n]))
            .collect();
        Self {
            plots,
            used,
            player_plots: vec![0; nodes.count()],
            closed: Vec::new(),
            redeveloped: vec![0; nodes.count()],
        }
    }
}

impl Component for LandState {
    fn key(&self) -> &'static str {
        "agents.land"
    }

    fn version(&self) -> i32 {
        2
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.plots.len() as i32);
        for n in 0..self.plots.len() {
            let _ = w.write_i32(self.plots[n]);
            let _ = w.write_i32(self.used[n]);
            let _ = w.write_i32(self.player_plots[n]);
            self.redeveloped[n].write(w);
        }
        (self.closed.len() as i32).write(w);
        for p in &self.closed {
            p.node.write(w);
            p.since.write(w);
            p.owner.write(w);
            p.facility.write(w);
            p.reserved.write(w);
            p.estate_week.write(w);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_len(r, self.plots.len())?;
        for n in 0..self.plots.len() {
            self.plots[n] = r.read_i32()?;
            self.used[n] = r.read_i32()?;
            self.player_plots[n] = r.read_i32()?;
            self.redeveloped[n] = if version < 2 { 0 } else { r.read_i32()? };
            if self.redeveloped[n] < 0 {
                return Err(IoError::InvalidLength);
            }
        }
        self.closed.clear();
        if version < 2 {
            return Ok(());
        }
        let mut remaining = self.used.clone();
        let mut seen = BTreeSet::new();
        for _ in 0..read_count(r)? {
            let p = ClosedPlot {
                node: r.read_i32()?,
                since: r.read_i32()?,
                owner: Account::read(r)?,
                facility: r.read_i32()?,
                reserved: bool::read(r)?,
                estate_week: r.read_i32()?,
            };
            let used = remaining
                .get_mut(p.node as usize)
                .ok_or(IoError::InvalidLength)?;
            if *used <= 0
                || p.estate_week < -1
                || p.facility < -1
                || p.facility == -1 && p.reserved
                || p.facility >= 0 && !seen.insert(p.facility)
                || !matches!(p.owner,Account::Group(id) | Account::Merchant(id) | Account::Households(id) if id >= 0)
            {
                return Err(IoError::InvalidLength);
            }
            *used -= 1;
            self.closed.push(p);
        }
        Ok(())
    }
}

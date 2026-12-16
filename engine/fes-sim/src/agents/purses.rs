//! Trading jurisdictions. The version-two wallet column is read only to identify unsupported saves.
use super::columns::{read_col, write_col};
use crate::world::{Component, NodeBanks, NodeTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::WorldLevel;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurseState {
    pub nation_count: usize,
    pub continent_count: usize,
    /// Historical pooled balances. New games never issue or settle coins in this column.
    pub float: Vec<i64>,
    /// Per node: its nation, or a continent jurisdiction for places outside a nation.
    pub node_float: Vec<i32>,
    /// Per nation: its nodes, in node order.
    pub nation_nodes: Vec<Vec<i32>>,
    continent_of_float: Vec<i32>,
}

impl PurseState {
    pub fn new(nodes: &NodeTable, banks: &NodeBanks) -> Self {
        let nation_count = banks.nation_count(nodes) as usize;
        let continent_count = nodes.continent_count() as usize;
        let mut continent_of_float = vec![0i32; nation_count + continent_count];
        for (n, slot) in continent_of_float.iter_mut().enumerate().take(nation_count) {
            *slot = nodes.continent[banks.nation_node(nodes, n as i32) as usize];
        }
        for c in 0..continent_count {
            continent_of_float[nation_count + c] = c as i32;
        }
        let mut node_float = vec![0i32; nodes.count()];
        let mut nation_nodes = vec![Vec::new(); nation_count];
        for (node, slot) in node_float.iter_mut().enumerate() {
            let nation_node = nodes.ancestor_at(node as i32, WorldLevel::Nation);
            *slot = if nation_node >= 0 {
                banks.nation_index(nodes, nation_node)
            } else {
                nation_count as i32 + nodes.continent[node]
            };
            if (*slot as usize) < nation_count {
                nation_nodes[*slot as usize].push(node as i32);
            }
        }
        Self {
            nation_count,
            continent_count,
            float: vec![0; nation_count + continent_count],
            node_float,
            nation_nodes,
            continent_of_float,
        }
    }

    /// Number of purses.
    pub fn count(&self) -> usize {
        self.nation_count + self.continent_count
    }

    /// The continent a purse's coins belong to.
    pub fn continent_of(&self, purse: usize) -> i32 {
        self.continent_of_float[purse]
    }
}

impl Component for PurseState {
    fn key(&self) -> &'static str {
        "agents.purses"
    }

    fn version(&self) -> i32 {
        if self.float.iter().any(|&cash| cash != 0) {
            2
        } else {
            3
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        if self.version() == 2 {
            write_col(w, &self.float);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        match version {
            1 | 2 => read_col(r, &mut self.float),
            3 => {
                self.float.fill(0);
                Ok(())
            }
            _ => Err(IoError::InvalidLength),
        }
    }
}

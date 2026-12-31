//! Shares, shorts, asset-market state and ventures (C# `Shares.cs`, `Shorts.cs`, `AssetMarkets.cs`,
//! `Ventures.cs`; sections `agents.shares`, `agents.shorts`, `agents.short_licences`,
//! `agents.asset_markets`, `agents.ventures`). Turn-0 state; the market systems come later.
use super::columns::{native_table, read_items, read_len, read_list, write_col, write_items};
use crate::world::{Component, NodeBanks, NodeTable, RouteTable};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;
use fes_data::SimulationConfig;

native_table! {
    /// Facility shares held outside the owner (C# `ShareTable`, `agents.shares`, version 1).
    ShareTable, "agents.shares", 1,
    {
        facility: i32,
        holder: i32,
        count: i32,
    }
}

/// Short positions (C# `ShortTable`, `agents.shorts`). Version 3 (DEC-152): `bank` is the private
/// bank (its group) that holds the short's margin, `seller` the player (`PLAYER_HOLDER`) or a fund
/// (`fund::fund_holder(bank)`); older sections are refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShortTable {
    pub asset: Vec<i32>,
    /// 1 for a venture share, 0 for a facility.
    pub venture: Vec<u8>,
    pub shares: Vec<i32>,
    pub bank: Vec<i32>,
    /// What the sales brought.
    pub proceeds: Vec<i64>,
    pub seller: Vec<i32>,
}

const SHORTS_VERSION: i32 = 3;

impl ShortTable {
    /// Number of rows.
    pub fn count(&self) -> usize {
        self.asset.len()
    }

    /// Moves the last row into `row`.
    pub fn remove_row_swap_back(&mut self, row: usize) {
        self.asset.swap_remove(row);
        self.venture.swap_remove(row);
        self.shares.swap_remove(row);
        self.bank.swap_remove(row);
        self.proceeds.swap_remove(row);
        self.seller.swap_remove(row);
    }
}

impl Component for ShortTable {
    fn key(&self) -> &'static str {
        "agents.shorts"
    }

    fn version(&self) -> i32 {
        SHORTS_VERSION
    }

    fn reads_version(&self, version: i32) -> bool {
        version == SHORTS_VERSION
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.asset);
        write_col(w, &self.venture);
        write_col(w, &self.shares);
        write_col(w, &self.bank);
        write_col(w, &self.proceeds);
        write_col(w, &self.seller);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.asset)?;
        read_list(r, &mut self.venture)?;
        read_list(r, &mut self.shares)?;
        read_list(r, &mut self.bank)?;
        read_list(r, &mut self.proceeds)?;
        read_list(r, &mut self.seller)?;
        let count = self.count();
        if [
            self.venture.len(),
            self.shares.len(),
            self.bank.len(),
            self.proceeds.len(),
            self.seller.len(),
        ]
        .iter()
        .any(|&n| n != count)
        {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}

native_table! {
    /// Ventures: sea-trade companies, one row each (`agents.ventures`).
    VentureTable, "agents.ventures", 2,
    {
        continent: i32,
        port: i32,
        far: i32,
        cash: i64,
        stake: i64,
        proceeds: i64,
        sail_until: i32,
        good: i32,
        units: i32,
        lost: u8,
        player_shares: i32,
        profit_year: i64,
        voyages: i32,
        wrecks: i32,
    }
    since 2 { cargo_source: i32 }
}

impl VentureTable {
    /// C# `VentureTable.Add`: a venture at rest.
    pub fn add(&mut self, continent: i32, port: i32, far: i32) {
        self.continent.push(continent);
        self.port.push(port);
        self.far.push(far);
        self.cash.push(0);
        self.stake.push(0);
        self.proceeds.push(0);
        self.sail_until.push(-1);
        self.good.push(-1);
        self.units.push(0);
        self.lost.push(0);
        self.player_shares.push(0);
        self.profit_year.push(0);
        self.voyages.push(0);
        self.wrecks.push(0);
        self.cargo_source.push(0);
    }

    /// C# `VentureTable.Found`: each continent's first routes that leave it from a nation's node.
    pub fn found(
        &mut self,
        nodes: &NodeTable,
        routes: &RouteTable,
        banks: &NodeBanks,
        config: &SimulationConfig,
    ) {
        for c in 0..nodes.continent_count() {
            let leaving = (0..routes.count()).filter(|&r| {
                let (from, to) = (routes.from[r], routes.to[r]);
                nodes.continent[from as usize] == c
                    && nodes.continent[to as usize] != c
                    && banks.nation_of(nodes, from) >= 0
            });
            let per_continent = config.ventures_per_continent.max(0) as usize;
            for r in leaving.take(per_continent) {
                self.add(c, routes.from[r], routes.to[r]);
            }
        }
    }
}

/// Short-selling licences per continent's stock market (S1) and the margin call of each private
/// bank, two a nation in the order of `PrivateBanks` (`agents.short_licences`, version 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortLicences {
    pub first_trade: Vec<i32>,
    pub licensed: Vec<u8>,
    pub called_turn: Vec<i32>,
}

impl ShortLicences {
    pub fn new(continents: usize, nations: usize) -> Self {
        Self {
            first_trade: vec![-1; continents],
            licensed: vec![0; continents],
            called_turn: vec![-1; 2 * nations],
        }
    }
}

impl Component for ShortLicences {
    fn key(&self) -> &'static str {
        "agents.short_licences"
    }

    fn version(&self) -> i32 {
        2
    }

    fn reads_version(&self, version: i32) -> bool {
        version == 2
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.first_trade.len() as i32);
        for (trade, licensed) in self.first_trade.iter().zip(&self.licensed) {
            let _ = w.write_i32(*trade);
            let _ = w.write_u8(*licensed);
        }
        let _ = w.write_i32(self.called_turn.len() as i32);
        write_items(w, &self.called_turn);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_len(r, self.first_trade.len())?;
        for (trade, licensed) in self.first_trade.iter_mut().zip(self.licensed.iter_mut()) {
            *trade = r.read_i32()?;
            *licensed = r.read_u8()?;
        }
        read_len(r, self.called_turn.len())?;
        read_items(r, &mut self.called_turn)
    }
}

/// How many saved turns of debt an asset market keeps (C# `AssetMarkets.History`).
pub const HISTORY: usize = 4;

/// DEC-131 as amended by DEC-152: each market's price over its fundamental and phase, and each
/// margin book's debt. Markets run continents (stock), then nodes (property); books run nations
/// (the shares their households hold), then nodes (land) (`agents.asset_markets`, version 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetMarkets {
    pub nation_count: usize,
    pub node_count: usize,
    pub continent_count: usize,
    /// Per nation, the continent of its node; set at construction, not saved.
    pub nation_continent: Vec<i32>,
    /// Per market.
    pub premium: Vec<i64>,
    pub expectation: Vec<i64>,
    pub quarter_premium: Vec<i64>,
    pub debt_history: Vec<i64>,
    pub history_index: i32,
    pub phase: Vec<u8>,
    pub bursts: Vec<i32>,
    pub published_premium: Vec<i64>,
    pub published_leverage: Vec<i64>,
    pub published_credit_growth: Vec<i64>,
    pub published_short_interest: Vec<i64>,
    pub idle: Vec<i64>,
    /// Per stock market: the coins of the week's new short sales (negative) and buy-backs.
    pub short_flow: Vec<i64>,
    /// Per stock market: the weighed coins that households, houses and the crown put into fund
    /// units since the market's last step, which uses them up, less what they took out. What the
    /// crown takes out at a week's close waits for the next week's step.
    pub invest_flow: Vec<i64>,
    /// Per stock market: what its funds' units were worth before the week's buying and selling,
    /// by which `invest_flow` is weighed. Used up in the same week, so not saved.
    pub fund_worth: Vec<i64>,
    /// Per book.
    pub debt: Vec<i64>,
    /// Per book, what the postal and the trade bank of its nation lent; `debt` is their sum
    /// (Plan 4a L3).
    pub debt_by_bank: Vec<[i64; 2]>,
    /// Per nation.
    pub written_off: Vec<i64>,
    /// Per nation; not saved.
    pub burst_nation: Vec<bool>,
}

impl AssetMarkets {
    pub fn new(nodes: &NodeTable, banks: &NodeBanks, nation_count: usize) -> Self {
        let node_count = nodes.count();
        let continent_count = nodes.continent_count() as usize;
        let count = continent_count + node_count;
        let books = nation_count + node_count;
        let nation_continent = (0..nation_count as i32)
            .map(|n| {
                let node = banks.nation_node(nodes, n);
                if node < 0 {
                    -1
                } else {
                    nodes.continent[node as usize]
                }
            })
            .collect();
        Self {
            nation_count,
            node_count,
            continent_count,
            nation_continent,
            premium: vec![Fx::ONE_RAW; count],
            expectation: vec![0; count],
            quarter_premium: vec![Fx::ONE_RAW; count],
            debt_history: vec![0; count * HISTORY],
            history_index: 0,
            phase: vec![0; count],
            bursts: vec![0; count],
            published_premium: vec![Fx::ONE_RAW; count],
            published_leverage: vec![0; count],
            published_credit_growth: vec![0; count],
            published_short_interest: vec![0; count],
            idle: vec![0; count],
            short_flow: vec![0; continent_count],
            invest_flow: vec![0; continent_count],
            fund_worth: vec![0; continent_count],
            debt: vec![0; books],
            debt_by_bank: vec![[0; 2]; books],
            written_off: vec![0; nation_count],
            burst_nation: vec![false; nation_count],
        }
    }

    /// Number of markets: continents, then nodes.
    pub fn count(&self) -> usize {
        self.premium.len()
    }

    /// Number of margin books: nations, then nodes.
    pub fn books(&self) -> usize {
        self.debt.len()
    }

    /// Whether each book's margin debt is what its two banks lent, none of it negative.
    pub(crate) fn margin_debt_is_sound(&self) -> bool {
        self.debt_by_bank.len() == self.debt.len()
            && self
                .debt
                .iter()
                .zip(&self.debt_by_bank)
                .all(|(&debt, by_bank)| {
                    by_bank.iter().all(|&d| d >= 0) && debt == by_bank[0] + by_bank[1]
                })
    }

    fn longs(&self) -> [&Vec<i64>; 8] {
        [
            &self.premium,
            &self.expectation,
            &self.quarter_premium,
            &self.published_premium,
            &self.published_leverage,
            &self.published_credit_growth,
            &self.published_short_interest,
            &self.idle,
        ]
    }

    fn longs_mut(&mut self) -> [&mut Vec<i64>; 8] {
        [
            &mut self.premium,
            &mut self.expectation,
            &mut self.quarter_premium,
            &mut self.published_premium,
            &mut self.published_leverage,
            &mut self.published_credit_growth,
            &mut self.published_short_interest,
            &mut self.idle,
        ]
    }
}

/// The section version of `AssetMarkets`; older layouts are refused (no converter).
const ASSET_MARKETS_VERSION: i32 = 5;

impl Component for AssetMarkets {
    fn key(&self) -> &'static str {
        "agents.asset_markets"
    }

    fn version(&self) -> i32 {
        ASSET_MARKETS_VERSION
    }

    fn reads_version(&self, version: i32) -> bool {
        version == ASSET_MARKETS_VERSION
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.count() as i32);
        let _ = w.write_i32(self.continent_count as i32);
        let _ = w.write_i32(self.books() as i32);
        let _ = w.write_i32(self.history_index);
        for values in self.longs() {
            write_items(w, values);
        }
        write_items(w, &self.debt_history);
        for m in 0..self.count() {
            let _ = w.write_u8(self.phase[m]);
            let _ = w.write_i32(self.bursts[m]);
        }
        write_items(w, &self.short_flow);
        write_items(w, &self.invest_flow);
        write_items(w, &self.debt);
        write_items(w, self.debt_by_bank.as_flattened());
        let _ = w.write_i32(self.written_off.len() as i32);
        write_items(w, &self.written_off);
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        read_len(r, self.count())?;
        read_len(r, self.continent_count)?;
        read_len(r, self.books())?;
        self.history_index = r.read_i32()?;
        if !(0..HISTORY as i32).contains(&self.history_index) {
            return Err(IoError::InvalidLength);
        }
        for values in self.longs_mut() {
            read_items(r, values)?;
        }
        read_items(r, &mut self.debt_history)?;
        for m in 0..self.count() {
            self.phase[m] = r.read_u8()?;
            self.bursts[m] = r.read_i32()?;
        }
        read_items(r, &mut self.short_flow)?;
        read_items(r, &mut self.invest_flow)?;
        read_items(r, &mut self.debt)?;
        read_items(r, self.debt_by_bank.as_flattened_mut())?;
        read_len(r, self.written_off.len())?;
        read_items(r, &mut self.written_off)
    }
}

impl ShareTable {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self {
            facility,
            holder: _,
            count,
        } = self;
        for (&f, &shares) in facility.iter().zip(count) {
            if shares != 0 {
                crate::agents::facilities::rows::mark(used, f);
            }
        }
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let Self {
            facility,
            holder: _,
            count: _,
        } = self;
        for row in (0..facility.len()).rev() {
            if self.facility[row] == f as i32 {
                assert_eq!(
                    self.count[row], 0,
                    "facility still has shares outside its owner"
                );
                self.remove_row_swap_back(row);
            }
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let Self {
            facility,
            holder,
            count,
        } = self;
        let rows: Vec<_> = facility
            .iter()
            .enumerate()
            .filter_map(|(row, &id)| (id == f as i32).then_some(("f", holder[row], count[row])))
            .collect();
        format!("{rows:?}")
    }
}

impl ShortTable {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        let Self {
            asset,
            venture,
            shares,
            bank: _,
            proceeds: _,
            seller: _,
        } = self;
        for ((&asset, &venture), &shares) in asset.iter().zip(venture).zip(shares) {
            if venture == 0 && shares != 0 {
                crate::agents::facilities::rows::mark(used, asset);
            }
        }
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let Self {
            asset,
            venture: _,
            shares: _,
            bank: _,
            proceeds: _,
            seller: _,
        } = self;
        for row in (0..asset.len()).rev() {
            if self.asset[row] == f as i32 && self.venture[row] == 0 {
                assert_eq!(self.shares[row], 0, "facility still has shorts");
                self.remove_row_swap_back(row);
            }
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let Self {
            asset,
            venture,
            shares,
            bank,
            proceeds,
            seller,
        } = self;
        let rows: Vec<_> = asset
            .iter()
            .enumerate()
            .filter_map(|(row, &id)| {
                (id == f as i32 && venture[row] == 0).then_some((
                    "f",
                    venture[row],
                    shares[row],
                    bank[row],
                    proceeds[row],
                    seller[row],
                ))
            })
            .collect();
        format!("{rows:?}")
    }
}

#[cfg(test)]
mod facility_share_reuse_tests {
    use super::{ShareTable, ShortTable};
    use crate::agents::asset_prices::PLAYER_HOLDER;
    use crate::agents::investing::house_holder;
    use crate::agents::private_banks::fund::fund_holder;

    #[test]
    fn every_holder_of_facility_shares_blocks_reuse() {
        for holder in [PLAYER_HOLDER, fund_holder(7), house_holder(8)] {
            let mut table = ShareTable::default();
            table.add(1, holder, 1);
            let mut used = [false; 3];
            table.referred_facilities(&mut used);
            assert_eq!(used, [false, true, false]);

            // An old save can retain a zero-share row.
            table.count[0] = 0;
            used.fill(false);
            table.referred_facilities(&mut used);
            assert_eq!(used, [false; 3]);
            table.clear_facility(1);
            assert_eq!(table.facility_dump(1), table.facility_dump(2));
        }
    }

    #[test]
    fn facility_shorts_block_but_venture_shorts_with_the_same_id_do_not() {
        let mut table = ShortTable::default();
        table.add(PLAYER_HOLDER, false, 1, 2, 1);
        table.add(PLAYER_HOLDER, true, 1, 2, 1);
        let mut used = [false; 3];
        table.referred_facilities(&mut used);
        assert_eq!(used, [false, true, false]);

        table.shares[0] = 0;
        used.fill(false);
        table.referred_facilities(&mut used);
        assert_eq!(used, [false; 3]);
        table.clear_facility(1);
        assert_eq!(table.facility_dump(1), table.facility_dump(2));
        assert_eq!(table.held(PLAYER_HOLDER, true, 1), 1);
    }
}

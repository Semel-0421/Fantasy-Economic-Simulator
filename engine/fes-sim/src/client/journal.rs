//! Optional presentation history. Good IDs include the quality grade.
use super::orders::Outcome;
use crate::world::NodeTable;
use crate::{PlayerCommand as P, SimContext, SimError};
use fes_core::io::DotNetReader;
use fes_save::{BorrowedSection, RawSection, MERCHANT_HISTORY_KEY};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, SimError>;
fn invalid() -> SimError {
    SimError::Invalid("Invalid merchant history".into())
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Direction {
    Buy = 0,
    Sell = 1,
    Consign = 2,
    Withdraw = 3,
}
use Direction::*;
impl Direction {
    fn read(r: &mut DotNetReader) -> Result<Self> {
        [Buy, Sell, Consign, Withdraw]
            .get(r.read_u8()? as usize)
            .copied()
            .ok_or_else(invalid)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct QuoteKey {
    pub site: i32,
    pub good: i32,
    pub side: Direction,
    pub currency: i32,
}
impl QuoteKey {
    fn validate(self, ctx: &SimContext) -> Result<()> {
        validate_ids(ctx, self.site, self.good)?;
        require(
            matches!(self.side, Buy | Sell)
                && ctx.services.get::<NodeTable>().continent[self.site as usize] == self.currency,
        )
    }
}
fn validate_ids(ctx: &SimContext, site: i32, good: i32) -> Result<()> {
    require(
        (site as usize) < ctx.services.get::<NodeTable>().count()
            && (good as usize) < ctx.services.database.goods.len(),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub branch: u64,
    pub reference: u64,
    pub execution_turn: i32,
    pub close_turn: i32,
    pub site: i32,
    pub good: i32,
    pub direction: Direction,
    pub requested: i32,
    pub filled: i32,
    /// None denotes success. A rejection always carries its reason.
    pub rejection: Option<String>,
    pub cash: Vec<(i32, i64)>,
    /// Branch bank, currency, signed movement.
    pub deposit: Option<(usize, i32, i64)>,
    /// Market lot sequences and units consigned or withdrawn.
    pub lots: Vec<(u64, i32)>,
}

impl Receipt {
    fn from_outcome(branch: u64, close_turn: i32, o: &Outcome) -> Result<Option<Self>> {
        let (direction, good, requested) = match o.order.command {
            P::BuyGoods { good, quantity, .. } => (Buy, good, quantity),
            P::SellGoods { good, quantity } => (Sell, good, quantity),
            P::ConsignGoods { good, quantity } => (Consign, good, quantity),
            P::WithdrawConsignment { good, quantity } => (Withdraw, good, quantity),
            _ => return Ok(None),
        };
        let mut filled = 0i32;
        for t in &o.trades {
            require(
                matches!(direction, Buy | Sell)
                    && t.bought == (direction == Buy)
                    && t.good == good
                    && t.market == o.order.site
                    && t.filled > 0,
            )?;
            filled = filled.checked_add(t.filled).ok_or_else(invalid)?;
        }
        for c in &o.consignments {
            require(
                matches!(
                    (direction, c.change.signum()),
                    (Consign, 1) | (Withdraw, -1)
                ) && c.good == good
                    && c.market == o.order.site,
            )?;
            filled = filled
                .checked_add(c.change.checked_abs().ok_or_else(invalid)?)
                .ok_or_else(invalid)?;
        }
        let deposit = match o.deposit {
            Some((bank, amount)) => {
                Some((bank, o.order.funding.ok_or_else(invalid)?.currency, amount))
            }
            None => None,
        };
        Ok(Some(Self {
            branch,
            close_turn,
            execution_turn: o.execution_turn,
            reference: o.order.reference,
            site: o.order.site,
            good,
            requested,
            direction,
            filled,
            rejection: o.error.clone(),
            cash: o.cash.clone(),
            deposit,
            lots: o.lots.clone(),
        }))
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct MerchantHistory {
    lineage: Vec<u64>,
    receipts: Vec<Receipt>,
    seen: BTreeSet<u64>,
    // Unknown entries retain the anomaly, never the future price or date.
    quotes: BTreeMap<QuoteKey, Option<(i32, i32)>>,
}
impl MerchantHistory {
    pub fn branch(&self) -> u64 {
        self.lineage.last().copied().unwrap_or(0)
    }
    pub fn lineage(&self) -> &[u64] {
        &self.lineage
    }
    pub fn contains(&self, reference: u64) -> bool {
        self.seen.contains(&reference)
    }
    /// Oldest first, including ancestors up to each fork point.
    pub fn page(&self, start: usize, size: usize) -> &[Receipt] {
        let n = self.receipts.len();
        &self.receipts[start.min(n)..start.saturating_add(size).min(n)]
    }
    /// Last confirmed (observation turn, unit price).
    pub fn quote(&self, key: QuoteKey) -> Option<(i32, i32)> {
        self.quotes.get(&key).copied().flatten()
    }
    /// Distinct keys including scrubbed anomalies.
    pub fn observation_count(&self) -> usize {
        self.quotes.len()
    }
    pub fn anomalous(&self, key: QuoteKey) -> bool {
        self.quotes.get(&key) == Some(&None)
    }
    pub(crate) fn confirm(&mut self, ctx: &SimContext, key: QuoteKey, price: i32) -> Result<()> {
        key.validate(ctx)?;
        require(price > 0 && key.site == crate::commands::support::player(ctx).node)?;
        self.quotes.insert(key, Some((ctx.turn(), price)));
        Ok(())
    }
    pub(crate) fn fork(&mut self, id: u64) -> Result<()> {
        require(id != 0 && !self.lineage.contains(&id))?;
        self.lineage.push(id);
        Ok(())
    }
    pub(crate) fn close(&mut self, ctx: &SimContext) -> Result<()> {
        self.append(ctx, ctx.commands.outcomes())
    }
    // The economic turn has committed. Validate the entire batch before publishing any row.
    fn append(&mut self, ctx: &SimContext, outcomes: &[Outcome]) -> Result<()> {
        let mut pending = Vec::new();
        let mut refs = BTreeSet::new();
        for outcome in outcomes {
            let failure = SimError::HistoryAfterCommit {
                turn: ctx.turn(),
                reference: outcome.order.reference,
            };
            let Some(row) = Receipt::from_outcome(self.branch(), ctx.turn(), outcome)
                .map_err(|_| failure.clone())?
            else {
                continue;
            };
            if self.contains(row.reference)
                || !refs.insert(row.reference)
                || row.validate(ctx).is_err()
            {
                return Err(failure);
            }
            pending.push(row);
        }
        self.seen.extend(refs);
        self.receipts.extend(pending);
        Ok(())
    }
}

// All counts are u32. Fixed-width scalars are little endian.
fn count(bytes: &mut Vec<u8>, n: usize) {
    bytes.extend(u32::try_from(n).expect("section count").to_le_bytes())
}
impl MerchantHistory {
    pub(crate) fn section(&self) -> Option<RawSection> {
        if self.lineage.is_empty() && self.receipts.is_empty() && self.quotes.is_empty() {
            return None;
        }
        let mut b = Vec::new();
        count(&mut b, self.lineage.len());
        for id in &self.lineage {
            b.extend(id.to_le_bytes())
        }
        count(&mut b, self.receipts.len());
        for row in &self.receipts {
            row.write(&mut b)
        }
        count(&mut b, self.quotes.len());
        for (k, value) in &self.quotes {
            for v in [k.site, k.good, k.currency] {
                b.extend(v.to_le_bytes())
            }
            b.push(k.side as u8);
            let (turn, price) = value.unwrap_or((-1, 0));
            b.extend(turn.to_le_bytes());
            b.extend(price.to_le_bytes());
        }
        Some(RawSection {
            key: MERCHANT_HISTORY_KEY.into(),
            version: 1,
            bytes: b,
        })
    }
}
impl Receipt {
    fn write(&self, b: &mut Vec<u8>) {
        b.extend(self.branch.to_le_bytes());
        b.extend(self.reference.to_le_bytes());
        for v in [
            self.execution_turn,
            self.close_turn,
            self.site,
            self.good,
            self.requested,
            self.filled,
        ] {
            b.extend(v.to_le_bytes())
        }
        b.push(self.direction as u8);
        let reason = self.rejection.as_deref().unwrap_or("");
        count(b, reason.len());
        b.extend(reason.as_bytes());
        count(b, self.cash.len());
        for (currency, amount) in &self.cash {
            b.extend(currency.to_le_bytes());
            b.extend(amount.to_le_bytes())
        }
        b.push(self.deposit.is_some() as u8);
        if let Some((bank, currency, amount)) = self.deposit {
            count(b, bank);
            b.extend(currency.to_le_bytes());
            b.extend(amount.to_le_bytes());
        }
        count(b, self.lots.len());
        for (sequence, units) in &self.lots {
            b.extend(sequence.to_le_bytes());
            b.extend(units.to_le_bytes())
        }
    }
}
/// Bound each count by the remaining payload and minimum encoded row size.
fn bounded(r: &mut DotNetReader, width: usize) -> Result<usize> {
    let n = r.read_u32()? as usize;
    require(n <= r.remaining() / width)?;
    Ok(n)
}
impl MerchantHistory {
    pub(crate) fn decode(ctx: &SimContext, section: &BorrowedSection) -> Result<Self> {
        require(section.version == 1)?;
        let mut r = DotNetReader::new(section.bytes);
        let mut h = Self::default();
        let mut ranks = BTreeMap::from([(0, 0)]);
        for index in 0..bounded(&mut r, 8)? {
            let id = r.read_u64()?;
            require(ranks.insert(id, index + 1).is_none())?;
            h.lineage.push(id);
        }
        let mut last = (0, 0);
        for _ in 0..bounded(&mut r, 54)? {
            let row = Receipt::read(ctx, &mut r)?;
            let rank = *ranks.get(&row.branch).ok_or_else(invalid)?;
            require(rank >= last.0 && row.close_turn >= last.1 && h.seen.insert(row.reference))?;
            last = (rank, row.close_turn);
            h.receipts.push(row);
        }
        for _ in 0..bounded(&mut r, 21)? {
            let site = r.read_i32()?;
            let good = r.read_i32()?;
            let currency = r.read_i32()?;
            let key = QuoteKey {
                site,
                good,
                currency,
                side: Direction::read(&mut r)?,
            };
            key.validate(ctx)?;
            let t = r.read_i32()?;
            let price = r.read_i32()?;
            require((t == -1 && price == 0) || (t >= 0 && price > 0))?;
            let value = (0..=ctx.turn()).contains(&t).then_some((t, price));
            require(h.quotes.insert(key, value).is_none())?;
        }
        require(r.remaining() == 0)?;
        Ok(h)
    }
}
impl Receipt {
    fn read(ctx: &SimContext, r: &mut DotNetReader) -> Result<Self> {
        let branch = r.read_u64()?;
        let reference = r.read_u64()?;
        let execution_turn = r.read_i32()?;
        let close_turn = r.read_i32()?;
        let site = r.read_i32()?;
        let good = r.read_i32()?;
        let requested = r.read_i32()?;
        let filled = r.read_i32()?;
        let direction = Direction::read(r)?;
        let n = bounded(r, 1)?;
        let reason = std::str::from_utf8(r.read_bytes(n)?).map_err(|_| invalid())?;
        let rejection = (!reason.is_empty()).then(|| reason.to_owned());
        let mut receipt_rows = Vec::new();
        for _ in 0..bounded(r, 12)? {
            receipt_rows.push((r.read_i32()?, r.read_i64()?));
        }
        let deposit = match r.read_u8()? {
            0 => None,
            1 => Some((r.read_u32()? as usize, r.read_i32()?, r.read_i64()?)),
            _ => return Err(invalid()),
        };
        let mut lots = Vec::new();
        for _ in 0..bounded(r, 12)? {
            lots.push((r.read_u64()?, r.read_i32()?));
        }
        let row = Self {
            branch,
            reference,
            execution_turn,
            close_turn,
            site,
            good,
            requested,
            filled,
            direction,
            rejection,
            cash: receipt_rows,
            deposit,
            lots,
        };
        row.validate(ctx)?;
        Ok(row)
    }

    fn validate(&self, ctx: &SimContext) -> Result<()> {
        require(
            self.reference != 0
                && self.execution_turn >= 0
                && self.execution_turn.checked_add(1) == Some(self.close_turn)
                && self.close_turn <= ctx.turn(),
        )?;
        validate_ids(ctx, self.site, self.good)?;
        require(self.requested > 0 && (0..=self.requested).contains(&self.filled))?;
        if let Some(reason) = &self.rejection {
            return require(
                !reason.is_empty()
                    && self.filled == 0
                    && self.lots.is_empty()
                    && self.cash.is_empty()
                    && self.deposit.is_none(),
            );
        }
        require(self.filled > 0)?;
        if matches!(self.direction, Consign | Withdraw) {
            require(self.cash.is_empty() && self.deposit.is_none())?;
            require(self.lots.windows(2).all(|w| w[0].0 < w[1].0))?;
            let mut total = 0i32;
            for &(_, n) in &self.lots {
                require(n > 0)?;
                total = total.checked_add(n).ok_or_else(invalid)?;
            }
            return require(total == self.filled);
        }
        self.validate_payment(ctx)
    }
    fn validate_payment(&self, ctx: &SimContext) -> Result<()> {
        let nodes = ctx.services.get::<NodeTable>();
        let local = nodes.continent[self.site as usize];
        require(self.lots.is_empty() && (!self.cash.is_empty() || self.deposit.is_some()))?;
        require(self.cash.windows(2).all(|w| w[0].0 < w[1].0))?;
        for &(currency, amount) in &self.cash {
            require((0..nodes.continent_count()).contains(&currency))?;
            require(match self.direction {
                Buy => currency == local && amount < 0,
                Sell => amount > 0,
                _ => false,
            })?;
        }
        if let Some((bank, currency, amount)) = self.deposit {
            let branch = ctx
                .services
                .get::<crate::world::NodeBanks>()
                .branch_nation(nodes, self.site);
            require(
                self.direction == Buy
                    && currency == local
                    && amount < 0
                    && usize::try_from(branch) == Ok(bank)
                    && bank < ctx.world.get::<crate::agents::BankState>().reserve.len(),
            )?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::orders::Order;
    use crate::commands::trade::{ConsignmentChanged, GoodsTraded};
    fn sale(ctx: &SimContext) -> Outcome {
        let site = crate::commands::support::player(ctx).node;
        let currency = ctx.services.get::<NodeTable>().continent[site as usize];
        let good = 0;
        let turn = ctx.turn() - 1;
        Outcome {
            order: Order {
                site,
                session: 1,
                actor: 1,
                turn,
                revision: 0,
                reference: 7,
                command: P::SellGoods { good, quantity: 2 },
                funding: None,
            },
            execution_turn: turn,
            error: None,
            cash: vec![(currency, 10)],
            deposit: None,
            trades: vec![GoodsTraded {
                market: site,
                good,
                bought: false,
                requested: 2,
                filled: 1,
                price: 10,
                price_continent: None,
                turn,
            }],
            consignments: vec![],
            lots: vec![],
        }
    }
    #[test]
    fn invalid_outcomes_fail_after_commit_without_partial_history() {
        let source = fes_data::FileDataSource::new(fes_core::testing::flat_free_data_dir());
        let mut sim = crate::SimulationBuilder::from_data(&source, 42)
            .unwrap()
            .build()
            .unwrap();
        sim.ctx.clock_mut().turn = 26;
        let ctx = sim.context();
        let valid = sale(ctx);
        let mut first = valid.clone();
        first.order.reference = 6;
        let mut zero = valid.clone();
        zero.trades[0].filled = 0;
        let mut unpaid = valid.clone();
        unpaid.cash.clear();
        let mut missing = valid.clone();
        missing.order.command = P::BuyGoods {
            good: 0,
            quantity: 2,
            pay_from_deposit: true,
        };
        missing.trades[0].bought = true;
        missing.cash.clear();
        missing.deposit = Some((0, -10));
        let mut consign = valid.clone();
        consign.order.command = P::ConsignGoods {
            good: 0,
            quantity: 2,
        };
        consign.trades.clear();
        consign.consignments.push(ConsignmentChanged {
            market: consign.order.site,
            good: 0,
            requested: 2,
            change: 1,
            pending: 1,
        });
        consign.lots.push((2, 1));
        let mut withdraw = consign.clone();
        withdraw.order.command = P::WithdrawConsignment {
            good: 0,
            quantity: 2,
        };
        withdraw.consignments[0].change = -1;
        let mut history = MerchantHistory::default();
        for bad in [zero, unpaid, missing, consign, withdraw, first.clone()] {
            let reference = bad.order.reference;
            assert_eq!(
                history.append(ctx, &[first.clone(), bad]),
                Err(SimError::HistoryAfterCommit {
                    turn: 26,
                    reference
                })
            );
            assert_eq!(history, MerchantHistory::default());
        }
        history.append(ctx, std::slice::from_ref(&valid)).unwrap();
        assert_eq!(
            history.append(ctx, &[valid]),
            Err(SimError::HistoryAfterCommit {
                turn: 26,
                reference: 7
            })
        );
        assert_eq!(history.page(0, 2).len(), 1);
    }
}

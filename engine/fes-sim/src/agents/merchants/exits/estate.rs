//! What a bankrupt merchant left: goods for sale and the claims their price pays, by lien and rank
//! (merchant exits, design 6.3 to 6.5).
use super::PayRank;
use crate::agents::cargo::{CargoLot, CargoTable};
use crate::agents::credit::PaidLot;
use crate::agents::groups::KIND_MERCHANT_ESTATE;
use crate::agents::intermediation::carriage::dispatch::holder_node;
use crate::agents::intermediation::state::{saved_record, Reader, Wire, Writer};
use crate::agents::intermediation::{custody, Debt};
use crate::agents::production::lines::find_nearest_market;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::markets::{unseal, LotMark};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::economy::{CurrencyState, MarketStore};
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use crate::{SimClock, SimContext};
use fes_core::io::IoError;
use payout::Payout;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

mod payout;

/// A shelf lot: its cell and its arrival sequence, which no other lot ever has.
type LotKey = (i32, u64);

saved_record!(
    /// The units of a lot whose price pays one claim first.
    Lien {
        cell: i32,
        sequence: u64,
        units: i32,
    }
);

saved_record!(
    /// What a creditor has lost and may recover.
    EstateClaim {
        rank: PayRank,
        creditor: Account,
        /// Who bore the loss and is still owed how much of `open`, where that is not the creditor
        /// alone.
        bearers: Vec<(Account, i64)>,
        liens: Vec<Lien>,
        open: i64,
        currency: i32,
    }
);

saved_record!(
    /// One bankruptcy: what it left and what it owed, the claims of a rank in the order they are
    /// paid.
    EstateBatch {
        /// The group that owned the row, or -1.
        owner: i32,
        week: i32,
        lots: Vec<LotKey>,
        claims: Vec<EstateClaim>;
        plots: Vec<i32>
    }
);

saved_record!(
    /// Goods of the batch of that week that wait for shelf room.
    StoredGoods {
        batch: i32,
        node: i32,
        good: i32,
        lot: CargoLot,
        /// The lender whose claim their price pays first.
        pledged_to: Option<Account>,
    }
);

saved_record!(
    /// Goods of a client the row carried: never sold here.
    ClientGoods {
        contract: i32,
        owner: Account,
        node: i32,
        good: i32,
        lot: CargoLot,
    }
);

/// Lot keys keep their old encoding. A sale without a cell names the plot and its batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sold {
    Lot { cell: i32, sequence: u64 },
    Plot { facility: i32, week: i32 },
}

impl Wire for Sold {
    fn write(&self, w: &mut Writer) {
        match *self {
            Self::Lot { cell, sequence } => (cell, sequence).write(w),
            Self::Plot { facility, week } => {
                (-1i32).write(w);
                (facility, week).write(w);
            }
        }
    }

    fn read(r: &mut Reader) -> Result<Self, IoError> {
        match i32::read(r)? {
            -1 => Ok(Self::Plot {
                facility: i32::read(r)?,
                week: i32::read(r)?,
            }),
            cell if cell >= 0 => Ok(Self::Lot {
                cell,
                sequence: u64::read(r)?,
            }),
            _ => Err(IoError::InvalidLength),
        }
    }
}

saved_record!(
    /// Coins a sale brought since the last payout: `net` of the price `value`.
    Receipt {
        sold: Sold,
        units: i32,
        value: i64,
        net: i64,
    }
);

saved_record!(
    /// The group and its open batches, oldest first. Without a batch the estate has ended, and the
    /// row's next bankruptcy uses the group again.
    MerchantEstate {
        group: i32,
        batches: Vec<EstateBatch>,
        stored: Vec<StoredGoods>,
        client: Vec<ClientGoods>,
        receipts: Vec<Receipt>,
    }
);

impl ClientGoods {
    pub(crate) fn new(
        contract: i32,
        owner: Account,
        (node, good): (i32, i32),
        lot: CargoLot,
    ) -> Self {
        Self {
            contract,
            owner,
            node,
            good,
            lot: lot.without_title(),
        }
    }
}

pub(crate) fn plot_batch(world: &WorldState, to: Account) -> Option<(i32, i32)> {
    let Account::Group(group) = to else {
        return None;
    };
    let estates = &world.try_get::<ContractTable>()?.exits.estates;
    let row = estates.merchant_of(group)?;
    Some((row, estates[&row].batches.last()?.week))
}

pub(crate) fn inherit_plots(world: &mut WorldState, row: i32, plots: Vec<i32>) {
    estate_mut(world, row)
        .batches
        .last_mut()
        .expect("an open batch")
        .plots
        .extend(plots);
}

pub(crate) fn plot_sold(world: &mut WorldState, p: crate::agents::land::ClosedPlot, price: i64) {
    if p.estate_week < 0 {
        return;
    }
    let (row, _) = plot_batch(world, p.owner).expect("a plot held by an estate");
    let week = p.estate_week;
    let batch = estate_mut(world, row)
        .batches
        .iter_mut()
        .find(|b| b.week == week)
        .expect("a plot's batch");
    let i = batch
        .plots
        .iter()
        .position(|&f| f == p.facility)
        .expect("a plot of that batch");
    batch.plots.remove(i);
    let sold = Sold::Plot {
        facility: p.facility,
        week,
    };
    note_receipt(
        world,
        p.owner,
        Receipt {
            sold,
            units: 0,
            value: price,
            net: price,
        },
    );
}

impl Wire for PayRank {
    fn write(&self, writer: &mut Writer) {
        (*self as u8).write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        let tag = u8::read(reader)?;
        let rank = Self::ALL.into_iter().find(|&rank| rank as u8 == tag);
        rank.ok_or(IoError::InvalidLength)
    }
}

impl From<PaidLot> for Receipt {
    fn from(lot: PaidLot) -> Self {
        Self {
            sold: Sold::Lot {
                cell: lot.cell as i32,
                sequence: lot.sequence,
            },
            units: lot.units,
            value: lot.value,
            net: lot.net,
        }
    }
}

impl Receipt {
    /// A sale in another currency: what it brought in the estate's.
    pub(crate) fn converted((cell, sequence): (usize, u64), units: i32, net: i64) -> Self {
        Self {
            sold: Sold::Lot {
                cell: cell as i32,
                sequence,
            },
            units,
            value: net,
            net,
        }
    }

    fn lot(&self) -> Option<LotKey> {
        match self.sold {
            Sold::Lot { cell, sequence } => Some((cell, sequence)),
            Sold::Plot { .. } => None,
        }
    }

    /// `units` of it, whose `price` waits.
    fn for_pledged(&self, units: i32, price: i64) -> Self {
        Self {
            units,
            value: price,
            net: price,
            ..self.clone()
        }
    }
}

impl EstateClaim {
    pub(crate) fn new(rank: PayRank, creditor: Account, (open, currency): (i64, i32)) -> Self {
        Self {
            rank,
            creditor,
            bearers: Vec::new(),
            liens: Vec::new(),
            open,
            currency,
        }
    }

    /// Those who bore the loss, with what each is owed of the claim: together the whole.
    pub(super) fn borne_by(mut self, bearers: Vec<(Account, i64)>) -> Self {
        let mut owed = BTreeMap::<Account, i64>::new();
        for (bearer, part) in bearers {
            *owed.entry(bearer).or_default() += part;
        }
        let alone = owed.len() == 1 && owed.contains_key(&self.creditor);
        if !alone {
            self.bearers = owed.into_iter().collect();
        }
        debug_assert!(self.bearers_valid());
        self
    }

    pub(crate) fn of(rank: PayRank, debt: &Debt) -> Self {
        Self::new(rank, debt.creditor, (debt.outstanding, debt.currency))
    }

    /// Whether `other` only adds to what this claim asks for.
    pub(super) fn takes(&self, other: &Self) -> bool {
        let plain = |claim: &Self| claim.bearers.is_empty() && claim.liens.is_empty();
        (self.rank, self.creditor, self.currency) == (other.rank, other.creditor, other.currency)
            && plain(self)
            && plain(other)
    }

    /// Who is paid for the claim, and how much of it each is still owed.
    fn payees(&self) -> Vec<(Account, i64)> {
        match self.bearers.as_slice() {
            [] => vec![(self.creditor, self.open)],
            bearers => bearers.to_vec(),
        }
    }

    /// Books what each of the `payees` got.
    fn discharge(&mut self, parts: &[i64]) {
        self.open -= parts.iter().sum::<i64>();
        for ((_, owed), part) in self.bearers.iter_mut().zip(parts) {
            *owed -= part;
        }
        self.bearers.retain(|&(_, owed)| owed > 0);
    }

    /// Drops what is owed to `who`; whether anything is left.
    fn release(&mut self, who: Account) -> bool {
        let owed = self.payees().into_iter();
        let ended: Vec<i64> = owed
            .map(|(payee, owed)| if payee == who { owed } else { 0 })
            .collect();
        self.discharge(&ended);
        self.open > 0
    }

    /// `to` takes the place of `from`, or adds it to its own.
    fn pass(&mut self, from: Account, to: Account) {
        if self.creditor == from {
            self.creditor = to;
        }
        let Some(at) = self.bearers.iter().position(|&(who, _)| who == from) else {
            return;
        };
        match self.bearers.iter().position(|&(who, _)| who == to) {
            Some(place) if place != at => {
                self.bearers[place].1 += self.bearers[at].1;
                self.bearers.remove(at);
            }
            _ => self.bearers[at].0 = to,
        }
    }

    /// Each bearer has one place, and together they are owed what is open.
    fn bearers_valid(&self) -> bool {
        let who: BTreeSet<_> = self.bearers.iter().map(|&(who, _)| who).collect();
        let owed = self.bearers.iter().map(|&(_, owed)| i128::from(owed));
        self.bearers.is_empty()
            || who.len() == self.bearers.len()
                && self.bearers.iter().all(|&(_, owed)| owed > 0)
                && owed.sum::<i128>() == i128::from(self.open)
    }
}

impl Lien {
    fn lot(&self) -> LotKey {
        (self.cell, self.sequence)
    }
}

impl EstateBatch {
    /// Whether the batch has all units new claims have a lien on.
    fn covers_liens(&self, claims: &[EstateClaim], markets: &MarketStore) -> bool {
        let mut pledged = BTreeMap::<LotKey, i32>::new();
        for lien in claims.iter().flat_map(|claim| &claim.liens) {
            *pledged.entry(lien.lot()).or_default() += lien.units;
        }
        let there = |lot: &LotKey| match self.lots.contains(lot) {
            true => markets.lot_units(lot.0 as usize, lot.1),
            false => 0,
        };
        pledged.iter().all(|(lot, &units)| units <= there(lot))
    }

    fn liens_valid(&self) -> bool {
        let lots: BTreeSet<&LotKey> = self.lots.iter().collect();
        let mut liens = self.claims.iter().flat_map(|claim| &claim.liens);
        liens.all(|lien| lien.units > 0 && lots.contains(&lien.lot()))
    }

    /// The price of a lot pays the lender's first claim first, while that is open.
    fn pledge(&mut self, lender: Account, (cell, sequence): LotKey, units: i32) {
        let mut claims = self.claims.iter_mut();
        let secured =
            |claim: &&mut EstateClaim| claim.rank == PayRank::Credit && claim.creditor == lender;
        if let Some(claim) = claims.find(secured) {
            claim.liens.push(Lien {
                cell,
                sequence,
                units,
            });
        }
    }
}

impl MerchantEstate {
    pub(crate) fn exists(&self) -> bool {
        !self.batches.is_empty()
    }

    fn holds_goods(&self) -> bool {
        !self.stored.is_empty()
            || !self.client.is_empty()
            || self
                .batches
                .iter()
                .any(|batch| !batch.lots.is_empty() || !batch.plots.is_empty())
    }

    /// Who may still get coins or goods from it.
    fn payees(&self) -> BTreeSet<Account> {
        let claims = self.batches.iter().flat_map(|batch| &batch.claims);
        let owed = claims.flat_map(|claim| claim.payees().into_iter().map(|(who, _)| who));
        owed.chain(self.client.iter().map(|held| held.owner))
            .collect()
    }

    /// What may still come to `from` comes to `to`: claims, borne losses and goods kept for it.
    fn pass_rights(&mut self, from: Account, to: Account) {
        // A lien on goods still waiting for a shelf is attached by lender when shelved.
        for held in &mut self.stored {
            if held.pledged_to == Some(from) {
                held.pledged_to = Some(to);
            }
        }
        for held in self.client.iter_mut().filter(|held| held.owner == from) {
            held.owner = to;
        }
        let claims = self.batches.iter_mut().flat_map(|batch| &mut batch.claims);
        claims.for_each(|claim| claim.pass(from, to));
    }

    /// Stored and client goods: owner, node, good and lot.
    fn goods(&self) -> impl Iterator<Item = (Account, i32, i32, &CargoLot)> {
        let own = self.stored.iter();
        let own = own.map(|held| (Account::Group(self.group), held.node, held.good, &held.lot));
        let client = self.client.iter();
        own.chain(client.map(|held| (held.owner, held.node, held.good, &held.lot)))
    }

    fn valid(&self, world: &WorldState, (turn, currencies): (i32, usize)) -> bool {
        let groups = world.try_get::<GroupTable>();
        let group_known = |group: i32| groups.is_some_and(|table| (group as usize) < table.count());
        let currency_known = |currency: i32| (currency as usize) < currencies;
        let kind = groups.and_then(|table| table.kind.get(self.group as usize));
        let markets = world.try_get::<MarketStore>();
        let own_lot = |&(cell, sequence): &LotKey| {
            markets.is_some_and(|markets| {
                (cell as usize) < markets.cell_count()
                    && markets
                        .lot_owner(cell as usize, sequence)
                        .is_none_or(|owner| owner == Account::Group(self.group))
            })
        };
        let claim_valid = |claim: &EstateClaim| {
            claim.open > 0 && currency_known(claim.currency) && claim.bearers_valid()
        };
        let lots: BTreeSet<&LotKey> = self.batches.iter().flat_map(|batch| &batch.lots).collect();
        kind == Some(&KIND_MERCHANT_ESTATE)
            && self
                .batches
                .windows(2)
                .all(|pair| pair[0].week < pair[1].week)
            && self.batches.iter().all(|batch| {
                (batch.owner == -1 || group_known(batch.owner))
                    && (0..=turn).contains(&batch.week)
                    && batch.lots.iter().all(own_lot)
                    && batch.claims.iter().all(claim_valid)
                    && batch.liens_valid()
            })
            && (self.exists() || !self.holds_goods() && self.receipts.is_empty())
            && self
                .stored
                .iter()
                .all(|held| self.batches.iter().any(|batch| batch.week == held.batch))
            && self.receipts.iter().all(|receipt| {
                let known = match receipt.sold {
                    Sold::Lot { cell, sequence } => lots.contains(&(cell, sequence)),
                    Sold::Plot { facility, week } => {
                        receipt.units == 0
                            && facility >= -1
                            && self.batches.iter().any(|b| b.week == week)
                    }
                };
                known && receipt.units >= 0 && receipt.net >= 0 && receipt.value >= receipt.net
            })
    }
}

/// The estates by row, with the row of each estate's group. Only the estates are saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Estates {
    by_row: BTreeMap<i32, MerchantEstate>,
    row_of: BTreeMap<i32, i32>,
}

impl Estates {
    /// Appended to the contract books after the tax parts, in the same order as the batches.
    pub(crate) fn write_plots(&self, w: &mut Writer) {
        for batch in self.by_row.values().flat_map(|e| &e.batches) {
            batch.plots.write(w);
        }
    }

    pub(crate) fn read_plots(&mut self, r: &mut Reader) -> Result<(), IoError> {
        for batch in self.by_row.values_mut().flat_map(|e| &mut e.batches) {
            batch.plots = Vec::<i32>::read(r)?;
        }
        Ok(())
    }

    /// A row's estate keeps the group it was opened with.
    fn put(&mut self, row: i32, estate: MerchantEstate) {
        self.row_of.insert(estate.group, row);
        self.by_row.insert(row, estate);
    }

    pub(crate) fn get_mut(&mut self, row: &i32) -> Option<&mut MerchantEstate> {
        self.by_row.get_mut(row)
    }

    pub(crate) fn merchant_of(&self, group: i32) -> Option<i32> {
        self.row_of.get(&group).copied()
    }

    fn of_group(&mut self, group: i32) -> Option<&mut MerchantEstate> {
        self.by_row.get_mut(self.row_of.get(&group)?)
    }

    /// Every seal on goods that wait for shelf room or for their client, with the good.
    pub(crate) fn seals(&self) -> impl Iterator<Item = (i32, LotMark)> + '_ {
        self.by_row.values().flat_map(|estate| {
            let stored = estate.stored.iter().map(|goods| (goods.good, goods.lot));
            let client = estate.client.iter().map(|goods| (goods.good, goods.lot));
            let lots = stored.chain(client);
            lots.filter_map(|(good, lot)| lot.mark.map(|mark| (good, mark)))
        })
    }

    pub(crate) fn unseal(&mut self, lost: impl Fn(u16) -> bool) {
        for estate in self.by_row.values_mut() {
            let stored = estate.stored.iter_mut().map(|goods| &mut goods.lot);
            let client = estate.client.iter_mut().map(|goods| &mut goods.lot);
            stored
                .chain(client)
                .for_each(|lot| unseal(&mut lot.mark, &lost));
        }
    }
}

impl Deref for Estates {
    type Target = BTreeMap<i32, MerchantEstate>;

    fn deref(&self) -> &Self::Target {
        &self.by_row
    }
}

impl Wire for Estates {
    fn write(&self, writer: &mut Writer) {
        self.by_row.write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        let by_row = BTreeMap::<i32, MerchantEstate>::read(reader)?;
        let row_of = by_row.iter().map(|(&row, own)| (own.group, row)).collect();
        Ok(Self { by_row, row_of })
    }
}

/// The estates' records are known rows, each with a group of its own.
pub(super) fn estates_valid(world: &WorldState, book: &super::ExitBook, rows: usize) -> bool {
    let turn = world.try_get::<SimClock>().map_or(0, |clock| clock.turn);
    let currencies = world
        .try_get::<CurrencyState>()
        .map_or(0, CurrencyState::continent_count);
    let mut groups = BTreeSet::new();
    book.estates.iter().all(|(&row, estate)| {
        (row as usize) < rows
            && groups.insert(estate.group)
            && estate.valid(world, (turn, currencies))
    })
}

fn estate(world: &WorldState, row: i32) -> Option<&MerchantEstate> {
    let table = world.try_get::<ContractTable>()?;
    table.exits.estates.get(&row)
}

fn estate_mut(world: &mut WorldState, row: i32) -> &mut MerchantEstate {
    let estates = &mut world.get_mut::<ContractTable>().exits.estates;
    estates.get_mut(&row).expect("an opened estate")
}

pub(super) fn is_estate(world: &WorldState, group: i32) -> bool {
    let groups = world.get::<GroupTable>();
    groups.kind.get(group as usize) == Some(&KIND_MERCHANT_ESTATE)
}

/// The groups of the estates that exist.
pub(crate) fn estate_groups(world: &WorldState) -> BTreeSet<i32> {
    let table = world.try_get::<ContractTable>();
    let estates = table
        .into_iter()
        .flat_map(|table| table.exits.estates.values());
    let open = estates.filter(|estate| estate.exists());
    open.map(|estate| estate.group).collect()
}

/// The goods the estates keep off the shelf: owner, node, good and lot.
pub(crate) fn estate_goods(
    world: &WorldState,
) -> impl Iterator<Item = (Account, i32, i32, &CargoLot)> {
    let table = world.try_get::<ContractTable>();
    let estates = table
        .into_iter()
        .flat_map(|table| table.exits.estates.values());
    estates.flat_map(MerchantEstate::goods)
}

/// Opens the batch of this week's bankruptcy of `row`; the group of its estate.
pub(crate) fn open_batch(ctx: &mut SimContext, row: i32) -> i32 {
    let week = ctx.turn();
    let world = &mut ctx.world;
    let agents = world.get::<AgentTable>();
    let (owner, home) = (agents.group[row as usize], agents.home[row as usize]);
    let (group, open) = match estate(world, row) {
        Some(estate) => (estate.group, estate.exists()),
        None => {
            let groups = world.get_mut::<GroupTable>();
            let group = groups.add(KIND_MERCHANT_ESTATE, home, -1, 0, false);
            let estate = MerchantEstate {
                group,
                batches: Vec::new(),
                stored: Vec::new(),
                client: Vec::new(),
                receipts: Vec::new(),
            };
            let estates = &mut world.get_mut::<ContractTable>().exits.estates;
            estates.put(row, estate);
            (group, false)
        }
    };
    if !open {
        world.get_mut::<GroupTable>().node[group as usize] = home;
    }
    let batches = &mut estate_mut(world, row).batches;
    if batches.last().is_none_or(|batch| batch.week < week) {
        batches.push(EstateBatch {
            owner,
            week,
            lots: Vec::new(),
            claims: Vec::new(),
            plots: Vec::new(),
        });
    }
    crate::agents::plots::pass_on(world, Account::Merchant(row), Account::Group(group));
    group
}

/// The row's shelf lots, with what it owes for their storage, pass to its open batch. No bill may
/// hold them any more.
pub(crate) fn take_shelf_lots(ctx: &mut SimContext, row: i32) {
    let group = estate(&ctx.world, row).expect("an opened estate").group;
    let nodes = ctx.services.get::<NodeTable>();
    let home = ctx.world.get::<GroupTable>().node[group as usize];
    let currency = node_currency(nodes, home);
    let markets = ctx.world.get_mut::<MarketStore>();
    let lots = markets.transfer_to_estate(row, group);
    for &(cell, _) in &lots {
        settle_abroad(markets, nodes, cell, (group, currency));
    }
    let batch = estate_mut(&mut ctx.world, row).batches.last_mut();
    let keys = lots.iter().map(|&(cell, sequence)| (cell as i32, sequence));
    batch.expect("an open batch").lots.extend(keys);
}

/// A lot in another currency area than its estate is sold through the exchange.
fn settle_abroad(
    markets: &mut MarketStore,
    nodes: &NodeTable,
    cell: usize,
    (group, currency): (i32, i32),
) {
    if node_currency(nodes, markets.market_for_cell(cell)) != currency {
        let owner = Account::Group(group);
        markets.lots.reserve_for_foreign_settlement(cell, owner);
    }
}

/// Passes what the bankrupt row leaves to its estate: the claims, in the order they are paid, the
/// goods, and the capital others owe the row.
pub(super) fn fill_batch(
    ctx: &mut SimContext,
    row: i32,
    claims: Vec<EstateClaim>,
    goods: Vec<StoredGoods>,
) {
    let group = open_batch(ctx, row);
    let owed = &mut ctx.world.get_mut::<ContractTable>().partnership;
    for debt in &mut owed.capital_debts {
        if debt.creditor == Account::Merchant(row) {
            debt.creditor = Account::Group(group);
        }
    }
    take_shelf_lots(ctx, row);
    let mut estate = take_estate(&mut ctx.world, row);
    let batch = estate.batches.last_mut().expect("an open batch");
    assert!(
        batch.covers_liens(&claims, ctx.world.get::<MarketStore>()),
        "nobody but the lender's sale takes a pledged lot before the estate"
    );
    batch.claims.extend(claims);
    estate.stored.extend(goods);
    shelve(ctx, &mut estate);
    put_estate(&mut ctx.world, row, estate);
    ctx.world.probe().count(Counter::BankruptAssets, 1);
}

/// The debts of a closed company join the open batch of its bankrupt last member, by rank and age.
pub(crate) fn inherit_claims(world: &mut WorldState, row: i32, claims: Vec<EstateClaim>) {
    let batch = estate_mut(world, row).batches.last_mut();
    batch.expect("an open batch").claims.extend(claims);
}

/// The goods of a closed company join the same batch: its shelf lots, and what lies elsewhere in
/// its name waits for a shelf near there.
pub(crate) fn inherit_goods(ctx: &mut SimContext, company: i32, row: i32) {
    crate::agents::research::houses_ended(&mut ctx.world, company);
    let group = estate(&ctx.world, row).expect("an open estate").group;
    crate::agents::plots::pass_on(
        &mut ctx.world,
        Account::Group(company),
        Account::Group(group),
    );
    let mut estate = take_estate(&mut ctx.world, row);
    let nodes = ctx.services.get::<NodeTable>();
    let currency_of = |ctx: &SimContext, group: i32| {
        node_currency(nodes, ctx.world.get::<GroupTable>().node[group as usize])
    };
    let (bought_in, currency) = (currency_of(ctx, company), currency_of(ctx, estate.group));
    let (from, to) = (Account::Group(company), Account::Group(estate.group));
    MarketStore::index_shelf_owners(ctx);
    let cells = MarketStore::shelf_cells(ctx, from);
    let lots = ctx
        .world
        .get::<MarketStore>()
        .free_lots(from, cells.as_ref());
    let lots: Vec<_> = lots
        .map(|(cell, lot)| (cell, lot.sequence, lot.units))
        .collect();
    MarketStore::move_titled(ctx, from, to, &lots);
    MarketStore::close_market_fee_account(&mut ctx.world, from);
    let nodes = ctx.services.get::<NodeTable>();
    let batch = estate.batches.last_mut().expect("an open batch");
    for (cell, sequence, _) in lots {
        let markets = ctx.world.get_mut::<MarketStore>();
        settle_abroad(markets, nodes, cell, (estate.group, currency));
        batch.lots.push((cell as i32, sequence));
    }
    let (week, home) = (
        batch.week,
        ctx.world.get::<GroupTable>().node[company as usize],
    );
    for (holder, good, mut lot) in CargoTable::take_company_stock(ctx, company) {
        lot.basis_currency = lot.basis_currency.or(lot.basis.map(|_| bought_in));
        estate.stored.push(StoredGoods {
            batch: week,
            node: holder_node(&ctx.world, holder).unwrap_or(home),
            good,
            lot,
            pledged_to: None,
        });
    }
    shelve(ctx, &mut estate);
    put_estate(&mut ctx.world, row, estate);
}

/// Goods of a closed company that estates keep for it join the same batch: it is no client any more.
pub(crate) fn inherit_client_goods(ctx: &mut SimContext, company: i32, row: i32) {
    let owner = Account::Group(company);
    let node = ctx.world.get::<GroupTable>().node[company as usize];
    let bought_in = node_currency(ctx.services.get::<NodeTable>(), node);
    let estates = &mut ctx.world.get_mut::<ContractTable>().exits.estates;
    let mut goods = vec![];
    for estate in estates.by_row.values_mut() {
        let held = std::mem::take(&mut estate.client).into_iter();
        let (own, others): (Vec<_>, _) = held.partition(|held| held.owner == owner);
        estate.client = others;
        goods.extend(own);
    }
    let estate = estates.get_mut(&row).expect("an opened estate");
    let batch = estate.batches.last().expect("an open batch").week;
    estate.stored.extend(goods.into_iter().map(|held| {
        let mut lot = held.lot;
        lot.basis_currency = lot.basis_currency.or(lot.basis.map(|_| bought_in));
        StoredGoods {
            batch,
            node: held.node,
            good: held.good,
            lot,
            pledged_to: None,
        }
    }));
}

/// What the row's estate owes `creditor` ends, because the row is its heir.
pub(crate) fn end_debts_to(world: &mut WorldState, row: i32, creditor: Account) {
    let estates = &mut world.get_mut::<ContractTable>().exits.estates;
    if let Some(estate) = estates.get_mut(&row) {
        for batch in &mut estate.batches {
            batch.claims.retain_mut(|claim| claim.release(creditor));
        }
    }
}

/// A former owner may still receive the surplus after the claims are paid.
pub(crate) fn awaits_estate(table: &ContractTable, group: i32) -> bool {
    let owner = Account::Group(group);
    table.exits.estates.values().any(|estate| {
        estate.batches.iter().any(|batch| batch.owner == group) || estate.payees().contains(&owner)
    })
}

/// What the estates may still pay or return to an account that ends goes to its heir.
pub(crate) fn pass_estate_rights(world: &mut WorldState, from: Account, to: Account) {
    let estates = &mut world.get_mut::<ContractTable>().exits.estates;
    let estates = estates.by_row.values_mut();
    estates.for_each(|estate| estate.pass_rights(from, to));
}

/// The row's estate keeps goods of clients for their owners; it opens for them if it had ended.
pub(crate) fn hold_for_clients(ctx: &mut SimContext, row: i32, goods: Vec<ClientGoods>) {
    if goods.is_empty() {
        return;
    }
    if !estate(&ctx.world, row).is_some_and(MerchantEstate::exists) {
        open_batch(ctx, row);
    }
    estate_mut(&mut ctx.world, row).client.extend(goods);
}

/// Goods of the row's open batch that wait for room on a shelf near them.
#[cfg(test)]
fn store_goods(ctx: &mut SimContext, row: i32, goods: StoredGoods) {
    estate_mut(&mut ctx.world, row).stored.push(goods);
}

fn take_estate(world: &mut WorldState, row: i32) -> MerchantEstate {
    let estates = &mut world.get_mut::<ContractTable>().exits.estates;
    estates.by_row.remove(&row).expect("an opened estate")
}

fn put_estate(world: &mut WorldState, row: i32, estate: MerchantEstate) {
    let estates = &mut world.get_mut::<ContractTable>().exits.estates;
    estates.put(row, estate);
}

/// An estate's creditors are paid from what its lots sell for, so every sale is told here.
pub(crate) fn note_receipt(world: &mut WorldState, seller: Account, receipt: Receipt) {
    let Account::Group(group) = seller else {
        return;
    };
    if !is_estate(world, group) {
        return;
    }
    let estates = &mut world.get_mut::<ContractTable>().exits.estates;
    let estate = estates.of_group(group).expect("an estate's group");
    estate.receipts.push(receipt);
}

/// The week of the estates, in row order: goods go on the shelf where there is room, the coins
/// received are paid out, and an estate that holds nothing ends.
pub(crate) fn pay_estates(ctx: &mut SimContext, budget: &mut ExchangeBudget) {
    let estates = &ctx.world.get::<ContractTable>().exits.estates;
    let open: Vec<i32> = estates
        .iter()
        .filter(|(_, estate)| estate.exists())
        .map(|(&row, _)| row)
        .collect();
    if open.is_empty() {
        return;
    }
    // What each has left that no exchange waits for: too little to be paid out.
    let years = ctx.services.database.config.company.estate_years;
    let through = i64::from(ctx.turn()) - years * i64::from(crate::clock::WEEKS_PER_YEAR);
    let mut idle = BTreeMap::new();
    for row in open {
        crate::agents::companies::estates::sell_stock(ctx, row, through);
        let mut estate = take_estate(&mut ctx.world, row);
        let coins_wait = Payout::new(ctx, budget, (row, &mut estate)).run();
        shelve(ctx, &mut estate);
        return_to_clients(ctx, &mut estate);
        if !coins_wait {
            idle.insert(row, cash_of(&ctx.world, &estate));
        }
        put_estate(&mut ctx.world, row, estate);
    }
    let kept = crate::agents::companies::estates::pass_on(&mut ctx.world, through);
    end_idle(&mut ctx.world, &idle, kept);
}

fn cash_of(world: &WorldState, estate: &MerchantEstate) -> i64 {
    world.get::<GroupTable>().cash[estate.group as usize]
}

/// Clients get their goods back where a shelf or a warehouse has room.
fn return_to_clients(ctx: &mut SimContext, estate: &mut MerchantEstate) {
    for goods in &mut estate.client {
        custody::return_goods(ctx, goods);
    }
    estate.client.retain(|goods| goods.lot.units > 0);
}

fn shelve(ctx: &mut SimContext, estate: &mut MerchantEstate) {
    let nodes = ctx.services.get::<NodeTable>();
    let home = ctx.world.get::<GroupTable>().node[estate.group as usize];
    let account = (estate.group, node_currency(nodes, home));
    for mut goods in std::mem::take(&mut estate.stored) {
        let mut batches = estate.batches.iter_mut();
        let batch = batches.rfind(|batch| batch.week == goods.batch);
        let batch = batch.expect("stored goods have their batch");
        let before = goods.lot.units;
        if let Some(lot) = shelve_lot(ctx, account, &mut goods) {
            batch.lots.push(lot);
            if let Some(lender) = goods.pledged_to {
                batch.pledge(lender, lot, before - goods.lot.units);
            }
        }
        if goods.lot.units > 0 {
            estate.stored.push(goods);
        }
    }
}

/// Puts what fits of the goods on the nearest shelf and leaves the rest in them.
pub(crate) fn shelve_lot(
    ctx: &mut SimContext,
    account: (i32, i32),
    goods: &mut StoredGoods,
) -> Option<LotKey> {
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let (market, cell) = find_nearest_market(nodes, markets, goods.node, goods.good)?;
    let units = goods.lot.units.min(markets.consign_room(cell));
    if units <= 0 {
        return None;
    }
    let lot = goods.lot.allocate(units);
    let currency = lot.basis_currency.unwrap_or(account.1);
    let currency = lot.basis.map(|_| currency);
    let sequence = markets.lots.arrival_cutoff();
    let source = lot.freight_source().filter(|&source| {
        source == crate::stats::freight::UNKNOWN_SOURCE
            || (source as usize) < markets.market_count()
    });
    let markets = ctx.world.get_mut::<MarketStore>();
    let owner = Account::Group(account.0);
    if !markets.consign_owned_at(cell, owner, units, lot.basis, currency) {
        return None;
    }
    markets.seal_last(cell, lot.mark);
    settle_abroad(markets, nodes, cell, account);
    if let Some(source) = source {
        let (turn, units) = (ctx.world.get::<SimClock>().turn, i64::from(units));
        let freight = &mut ctx.world.merchant_freight;
        freight.record(turn, source, market as i32, goods.good, units);
    }
    goods.lot = goods.lot.without(lot);
    Some((cell as i32, sequence))
}

/// Ends the estates that have nothing left to sell, to collect or to pay out, and that no estate
/// which lives on may pay or return goods to. Two that only owe each other end together. Their open
/// claims end with them, because their loss is booked, and so does what they still owe for storage.
/// Coins too few to buy one abroad stay with the group for the row's next batch.
fn end_idle(world: &mut WorldState, idle: &BTreeMap<i32, i64>, mut collects: BTreeSet<Account>) {
    let table = world.get::<ContractTable>();
    let debts = table.partnership.capital_debts.iter();
    collects.extend(debts.map(|debt| debt.creditor));
    let live = table.exits.estates.iter().filter(|(_, own)| own.exists());
    let (ending, mut living): (Vec<_>, Vec<_>) = live.partition(|(row, own)| {
        !own.holds_goods()
            && own.receipts.is_empty()
            && !collects.contains(&Account::Group(own.group))
            && idle.get(row) == Some(&cash_of(world, own))
    });
    let by_account = ending
        .into_iter()
        .map(|(row, own)| (Account::Group(own.group), (row, own)));
    let mut ending: BTreeMap<Account, _> = by_account.collect();
    while let Some((_, payer)) = living.pop() {
        let kept = payer.payees().into_iter();
        living.extend(kept.filter_map(|payee| ending.remove(&payee)));
    }
    let mut ended: Vec<_> = ending
        .into_values()
        .map(|(&row, own)| (row, own.group))
        .collect();
    ended.sort_unstable();
    for (row, group) in ended {
        estate_mut(world, row).batches.clear();
        MarketStore::close_market_fee_account(world, Account::Group(group));
    }
}

use crate::agents::contracts::FacilityRefs;

fn estate_refs(estate: &MerchantEstate, refs: &mut FacilityRefs<'_>) {
    let MerchantEstate {
        group: _,
        batches,
        stored,
        client,
        receipts: _,
    } = estate;
    // Sale receipts, including plot sales, are history. Only unsold plots are in a batch.
    for batch in batches {
        batch_refs(batch, refs);
    }
    for StoredGoods {
        batch: _,
        node: _,
        good: _,
        lot,
        pledged_to,
    } in stored
    {
        if lot.units > 0 {
            if let Some(lender) = pledged_to {
                refs.account(*lender, "exits.estates.stored.pledged_to");
            }
            if let Some(owner) = lot.title() {
                refs.account(owner, "exits.estates.stored.lot.owner");
            }
            if let Some(seal) = lot.mark {
                refs.row(seal.maker, "exits.estates.stored.lot.maker");
            }
        }
    }
    for ClientGoods {
        contract: _,
        owner,
        node: _,
        good: _,
        lot,
    } in client
    {
        if lot.units > 0 {
            refs.account(*owner, "exits.estates.client.owner");
            if let Some(seal) = lot.mark {
                refs.row(seal.maker, "exits.estates.client.lot.maker");
            }
        }
    }
}

fn batch_refs(batch: &EstateBatch, refs: &mut FacilityRefs<'_>) {
    let EstateBatch {
        owner: _,
        week: _,
        lots: _,
        claims,
        plots,
    } = batch;
    for &plot in plots {
        refs.row(plot, "exits.estates.batches.plots");
    }
    for EstateClaim {
        rank: _,
        creditor,
        bearers,
        liens: _,
        open,
        currency: _,
    } in claims
    {
        if *open <= 0 {
            continue;
        }
        refs.account(*creditor, "exits.estates.claims.creditor");
        for &(bearer, owed) in bearers {
            if owed > 0 {
                refs.account(bearer, "exits.estates.claims.bearers");
            }
        }
    }
}

impl Estates {
    pub(crate) fn visit_facility_refs(&self, refs: &mut FacilityRefs<'_>) {
        let Self {
            by_row,
            row_of: _, // Derived merchant row by estate group.
        } = self;
        for estate in by_row.values() {
            estate_refs(estate, refs);
        }
    }
}

#[cfg(test)]
mod facility_rows_tests {
    use super::*;

    #[test]
    fn unsold_plots_claims_and_client_stock_are_facility_references() {
        let mut table = ContractTable::default();
        table.exits.estates.put(
            0,
            MerchantEstate {
                group: 0,
                batches: vec![EstateBatch {
                    owner: 1,
                    week: 2,
                    lots: vec![],
                    claims: vec![
                        EstateClaim::new(PayRank::Client, Account::Facility(0), (4, 0))
                            .borne_by(vec![(Account::Facility(1), 4)]),
                        EstateClaim::new(PayRank::Client, Account::Facility(2), (0, 0)),
                    ],
                    plots: vec![3],
                }],
                stored: vec![],
                client: vec![ClientGoods::new(
                    0,
                    Account::Facility(4),
                    (0, 0),
                    CargoLot::new(2, None),
                )],
                receipts: vec![Receipt {
                    sold: Sold::Plot {
                        facility: 5,
                        week: 2,
                    },
                    units: 1,
                    value: 10,
                    net: 10,
                }],
            },
        );
        let mut used = [false; 6];
        table.referred_facilities(&mut used);
        assert_eq!(used, [true, true, false, true, true, false]);
        let receipt = table.exits.estates[&0].receipts[0].clone();
        table.clear_facility(5);
        assert_eq!(table.exits.estates[&0].receipts, [receipt]);
    }
}

#[cfg(test)]
pub(crate) mod tests;

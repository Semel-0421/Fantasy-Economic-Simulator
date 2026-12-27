//! Existing coins advanced against identified consignment units, which stay on sale (`liens`).
use super::liens::Liens;
use super::{BillRoom, CreditStats};
use crate::agents::bank_seizure::{dealer_bid, DealerBid};
use crate::agents::finance::event_kind::CREDIT_CRUNCH;
use crate::agents::groups::KIND_GUILD;
use crate::agents::merchants::exits::credit::{may_take_credit, note_credit_loss, Refusals};
use crate::agents::merchants::exits::estate::Lien;
use crate::agents::private_banks::lender::{lendable_bill_coins, LenderId};
use crate::agents::private_banks::resolution::resting;
use crate::agents::private_banks::{guarantee, postal, PrivateBanks};
use crate::agents::receipts::ReceiptBook;
use crate::agents::{AgentTable, FacilityTable, FinanceState, GroupTable};
use crate::context::SimContext;
use crate::economy::settlement::{charges_seller, record_shelf_sale};
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::probe::Counter;
use crate::stats::{distribute_sale_proceeds, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecuredBill {
    pub id: u64,
    pub borrower: Account,
    pub lender: Account,
    pub cell: usize,
    pub face: i64,
    pub advance: i64,
    pub balance: i64,
    pub due: i32,
    pub recourse: bool,
    /// The trade bank that pays the bill if its issuer does not, or -1.
    pub guarantor: i32,
    /// The node of the post office that collects the bill, or -1.
    pub payable_at: i32,
}

/// A saved bill.
pub(super) const BILL_BYTES: usize = 57;

impl SecuredBill {
    pub(super) fn write(self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u64(self.id).unwrap();
        w.write_i32(match self.borrower {
            Account::Merchant(a) => !a,
            Account::Facility(f) => f,
            _ => unreachable!(),
        })
        .unwrap();
        w.write_i32(match self.lender {
            Account::Group(g) => g,
            _ => unreachable!(),
        })
        .unwrap();
        w.write_u32(self.cell as u32).unwrap();
        for value in [self.face, self.advance, self.balance] {
            w.write_i64(value).unwrap();
        }
        w.write_i32(self.due).unwrap();
        w.write_bool(self.recourse).unwrap();
        w.write_i32(self.guarantor).unwrap();
        w.write_i32(self.payable_at).unwrap();
    }

    pub(super) fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let id = r.read_u64()?;
        let b = r.read_i32()?;
        let lender = Account::Group(r.read_i32()?);
        let bill = Self {
            id,
            borrower: if b < 0 {
                Account::Merchant(!b)
            } else {
                Account::Facility(b)
            },
            lender,
            cell: r.read_u32()? as usize,
            face: r.read_i64()?,
            advance: r.read_i64()?,
            balance: r.read_i64()?,
            due: r.read_i32()?,
            recourse: match r.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(IoError::InvalidLength),
            },
            guarantor: r.read_i32()?,
            payable_at: r.read_i32()?,
        };
        if bill.face <= 0
            || !(1..=bill.face).contains(&bill.advance)
            || !(1..=bill.face).contains(&bill.balance)
        {
            return Err(IoError::InvalidLength);
        }
        Ok(bill)
    }
}

fn borrower_group(world: &WorldState, borrower: Account) -> Option<i32> {
    match borrower {
        Account::Facility(f) => world.get::<FacilityTable>().group.get(f as usize).copied(),
        Account::Merchant(a) => world.get::<AgentTable>().group.get(a as usize).copied(),
        _ => None,
    }
}

fn market_of(markets: &MarketStore, cell: usize) -> Option<usize> {
    if cell >= markets.cell_count() {
        return None;
    }
    markets
        .market_cell_start
        .partition_point(|&start| start as usize <= cell)
        .checked_sub(1)
}

fn jurisdiction(ctx: &SimContext, cell: usize, borrower: Account) -> Option<(i32, i32)> {
    let markets = ctx.world.get::<MarketStore>();
    let market = market_of(markets, cell)?;
    let group = borrower_group(&ctx.world, borrower)?;
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let home = borrower.node(&ctx.world);
    let nation = banks.nation_of(nodes, market as i32);
    (nation >= 0 && nation == banks.nation_of(nodes, home)).then_some((nation, group))
}

pub fn validate_secured_bills(ctx: &SimContext) -> Result<(), SimError> {
    if let Some(bank) = ctx.world.try_get::<crate::agents::BankState>() {
        bank.validate_custody(ctx)?;
    }
    let Some(room) = ctx.world.try_get::<BillRoom>() else {
        return Ok(());
    };
    let markets = ctx.world.get::<MarketStore>();
    let banks = ctx.world.get::<PrivateBanks>();
    let mut guaranteed = vec![0; banks.trade.len()];
    let mut pledges: std::collections::BTreeMap<_, _> =
        markets.pledges().map(|(id, c, o)| (id, (c, o))).collect();
    for bill in &room.secured {
        let jurisdiction = jurisdiction(ctx, bill.cell, bill.borrower);
        let eligible = jurisdiction.is_some_and(|(nation, _)| {
            lends_bills_in(ctx, bill.lender, nation)
                && (bill.guarantor == -1
                    || bill.guarantor == banks.trade[nation as usize]
                        && bill.lender != Account::Group(bill.guarantor))
                && (bill.payable_at == -1
                    || postal::nation_at(&ctx.world, bill.payable_at) == nation)
        });
        if let Some(nation) = banks.trade.iter().position(|&bank| bank == bill.guarantor) {
            guaranteed[nation] = bill.face.saturating_add(guaranteed[nation]);
        }
        if !eligible
            || guaranteed.contains(&i64::MAX)
            || bill.id == 0
            || bill.id >= room.next_id
            || pledges.remove(&bill.id) != Some((bill.cell, bill.borrower))
        {
            return Err(SimError::Invalid(
                "Invalid secured bill counterparty or collateral.".into(),
            ));
        }
    }
    guaranteed.resize(room.reserve.len().max(guaranteed.len()), 0);
    let groups = ctx.world.get::<GroupTable>().count() as i32;
    let counted = |(&group, &times): (&i32, &i32)| (0..groups).contains(&group) && times > 0;
    if room.reserve != guaranteed || !room.defaults.iter().all(counted) {
        return Err(SimError::Invalid(
            "A guarantee reserve or a default count is wrong.".into(),
        ));
    }
    if !pledges.is_empty() {
        return Err(SimError::Invalid(
            "Market pledge has no matching bill.".into(),
        ));
    }
    Ok(())
}

/// Whether `lender` is a private bank or a guild of the nation.
fn lends_bills_in(ctx: &SimContext, lender: Account, nation: i32) -> bool {
    let Account::Group(g) = lender else {
        return false;
    };
    let nodes = ctx.services.get::<NodeTable>();
    ctx.world
        .get::<PrivateBanks>()
        .of_nation(nation)
        .contains(&g)
        || ctx.world.get::<GroupTable>().kind.get(g as usize) == Some(&KIND_GUILD)
            && ctx
                .services
                .get::<NodeBanks>()
                .nation_of(nodes, lender.node(&ctx.world))
                == nation
}

fn available_lender_cash(
    ctx: &SimContext,
    cell: usize,
    group: i32,
    nation: i32,
    lender: Account,
) -> Option<i64> {
    let groups = ctx.world.get::<GroupTable>();
    let nodes = ctx.services.get::<NodeTable>();
    let market = market_of(ctx.world.get::<MarketStore>(), cell)? as i32;
    let eligible_guild = |g: i32| {
        if g < 0 || groups.kind.get(g as usize) != Some(&KIND_GUILD) {
            return false;
        }
        let collateral = ctx.world.get::<MarketStore>();
        let good = collateral.cell_good[cell] as usize;
        let guild_node = groups.node[g as usize];
        (group == g
            || (guild_node == super::super::groups::city_of(nodes, market)
                && groups.category[g as usize] == collateral.good_category[good]))
            && ctx.services.get::<NodeBanks>().nation_of(nodes, guild_node) == nation
    };
    Some(match lender {
        Account::Group(g)
            if group >= 0 && ctx.world.get::<PrivateBanks>().nation_of(g) == nation =>
        {
            lendable_bill_coins(&ctx.world, &ctx.services.database.config, LenderId::bank(g))
        }
        Account::Group(g) if eligible_guild(g) => groups.cash[g as usize],
        _ => return None,
    })
}

/// What a bill is drawn for and who stands behind it.
#[derive(Clone, Copy, Debug)]
pub struct BillTerms {
    /// Goods pledged.
    pub units: i32,
    pub face: i64,
    pub recourse: bool,
    /// The trade bank asked to guarantee the bill, or -1.
    pub guarantor: i32,
    /// The node of the post office that collects the bill, or -1.
    pub payable_at: i32,
}

/// Issue the requested face in full, without a guarantee, payable to the lender itself.
pub fn issue_bill(
    ctx: &mut SimContext,
    cell: usize,
    borrower: Account,
    lender: Account,
    units: i32,
    face: i64,
    recourse: bool,
) -> Option<u64> {
    let terms = BillTerms {
        units,
        face,
        recourse,
        guarantor: -1,
        payable_at: -1,
    };
    draw_bill(ctx, cell, borrower, lender, terms)
}

/// What the lender pays for a bill on these terms and what its guarantee costs, or `None` when
/// nobody would take it. A guarantee stands in place of the collateral check (rule G6); a large
/// bill needs one (rule G5).
fn bill_price(
    ctx: &SimContext,
    cell: usize,
    (borrower, nation): (Account, i32),
    lender: Account,
    terms: BillTerms,
) -> Option<(i64, i64)> {
    let config = &ctx.services.database.config;
    let BillTerms { units, face, .. } = terms;
    let n = nation as usize;
    if config.bill_cap_weeks <= 0
        || units <= 0
        || face <= 0
        || face > ctx.world.get::<BillRoom>().room[n]
        || ctx.world.get::<FinanceState>().event_of(n) == CREDIT_CRUNCH
        || terms.payable_at != -1 && postal::office_nation(&ctx.world, terms.payable_at) != nation
    {
        return None;
    }
    let advance = face.checked_sub(config.bill_discount.mul_int(face))?;
    if !(1..=face).contains(&advance) {
        return None;
    }
    let cover = ctx
        .world
        .get::<MarketStore>()
        .collateral_value(cell, borrower, units);
    if terms.guarantor == -1 {
        let allowed = (cover / 2).min(i64::from(config.bills_guarantee_required_face));
        return (face <= allowed).then_some((advance, 0));
    }
    if terms.guarantor != ctx.world.get::<PrivateBanks>().trade[n]
        || lender == Account::Group(terms.guarantor)
        || ctx.world.get::<GroupTable>().cash[terms.guarantor as usize] < face
        || resting(&ctx.world, terms.guarantor)
    {
        return None;
    }
    let group = borrower_group(&ctx.world, borrower)?;
    let defaults = ctx.world.get::<BillRoom>().defaults_of(group);
    let fee = guarantee::fee(config, defaults, cover, face);
    (borrower.spendable(&ctx.world)?.saturating_add(advance) >= fee).then_some((advance, fee))
}

/// Issue a bill on `terms` in full, or not at all.
pub fn draw_bill(
    ctx: &mut SimContext,
    cell: usize,
    borrower: Account,
    lender: Account,
    terms: BillTerms,
) -> Option<u64> {
    let BillTerms { units, face, .. } = terms;
    let (nation, group) = jurisdiction(ctx, cell, borrower)?;
    let n = nation as usize;
    let (advance, fee) = bill_price(ctx, cell, (borrower, nation), lender, terms)?;
    let config = &ctx.services.database.config;
    let cash = available_lender_cash(ctx, cell, group, nation, lender)?;
    if cash < advance {
        return None;
    }
    if let Account::Merchant(row) = borrower {
        if !may_take_credit(&ctx.world, config, row) {
            return None;
        }
    }
    let id = ctx.world.get::<BillRoom>().next_id;
    let next = id.checked_add(1)?;
    let due = ctx.turn().checked_add(config.bill_weeks)?;
    if !ctx
        .world
        .get_mut::<MarketStore>()
        .pledge(cell, borrower, units, id)
    {
        return None;
    }
    let paid = transfer(
        &mut ctx.world,
        lender,
        borrower,
        advance,
        TransferKind::Loan,
    );
    assert_eq!(paid, advance);
    move_capital(&mut ctx.world, borrower, advance);
    if terms.guarantor >= 0 {
        guarantee::set_aside(&mut ctx.world, terms.guarantor, borrower, face, fee);
    }
    let room = ctx.world.get_mut::<BillRoom>();
    room.next_id = next;
    room.room[n] -= face;
    room.secured.push(SecuredBill {
        id,
        borrower,
        lender,
        cell,
        face,
        advance,
        balance: face,
        due,
        recourse: terms.recourse,
        guarantor: terms.guarantor,
        payable_at: terms.payable_at,
    });
    let stats = ctx.services.get_mut::<CreditStats>();
    stats.bills_issued += face;
    stats.bills_discounted += advance;
    Some(id)
}

pub(super) fn principal_due(bill: SecuredBill, amount: i64) -> i64 {
    (bill.balance - (bill.face - bill.advance))
        .max(0)
        .min(amount)
}

pub(crate) fn pay_bill(
    world: &mut WorldState,
    payer: Account,
    bill: SecuredBill,
    amount: i64,
) -> i64 {
    let principal = principal_due(bill, amount);
    let paid = transfer(world, payer, bill.lender, principal, TransferKind::Repay);
    paid + transfer(
        world,
        payer,
        bill.lender,
        amount - principal,
        TransferKind::Interest,
    )
}

pub(super) fn move_capital(world: &mut WorldState, borrower: Account, delta: i64) {
    let books = world.get_mut::<crate::agents::IncomeTaxState>();
    match borrower {
        Account::Facility(f) => books.move_facility_capital(f as usize, delta),
        Account::Merchant(a) => books.move_merchant_capital(a as usize, delta),
        _ => unreachable!(),
    }
}

/// A bill unpaid after its date bears its agreed interest, the discount over the term, on all that
/// is owed: one week of it is added to the bill, and no coin moves. A guarantor pays at the date,
/// so a bill with a guarantee has nothing to grow.
fn grow_overdue(ctx: &mut SimContext, row: usize) {
    let turn = ctx.turn();
    let config = &ctx.services.database.config;
    let bill = &mut ctx.world.get_mut::<BillRoom>().secured[row];
    if turn > bill.due && bill.guarantor < 0 {
        let late = config.bill_discount.mul_int(bill.balance) / i64::from(config.bill_weeks);
        bill.face += late;
        bill.balance += late;
    }
}

fn record_payment(ctx: &mut SimContext, row: usize, paid: i64) {
    let bill = ctx.world.get::<BillRoom>().secured[row];
    move_capital(&mut ctx.world, bill.borrower, -principal_due(bill, paid));
    ctx.world.get_mut::<BillRoom>().secured[row].balance -= paid;
    ctx.services.get_mut::<CreditStats>().bills_paid += paid;
}

fn funded_local_buyer(ctx: &SimContext, buyer: Account, gross: i64, market: i32) -> bool {
    let groups = ctx.world.get::<GroupTable>();
    let cash = match buyer {
        Account::Group(g) => groups.cash.get(g as usize).copied(),
        Account::Facility(f) => ctx
            .world
            .get::<FacilityTable>()
            .cash
            .get(f as usize)
            .copied(),
        Account::Merchant(a) => ctx.world.get::<AgentTable>().cash.get(a as usize).copied(),
        _ => None,
    };
    if cash.is_none_or(|coins| coins < gross) {
        return false;
    }
    let at = match buyer {
        Account::Merchant(a) => {
            let agents = ctx.world.get::<AgentTable>();
            if agents.destination[a as usize] >= 0 {
                return false;
            }
            agents.node[a as usize]
        }
        _ => buyer.node(&ctx.world),
    };
    let nodes = ctx.services.get::<NodeTable>();
    if at != market
        || nodes.continent[buyer.node(&ctx.world) as usize] != nodes.continent[market as usize]
    {
        return false;
    }
    true
}

/// Execute a buyer's order against identified collateral. Fees are the agreed charges on this fill.
#[derive(Clone, Copy, Debug)]
pub struct CollateralOrder {
    pub buyer: Account,
    pub units: i32,
    pub price: i64,
    pub commission: i64,
    pub storage: i64,
}

pub fn fill_pledged(ctx: &mut SimContext, id: u64, order: CollateralOrder) -> bool {
    fill_collateral(
        ctx,
        id,
        DealerBid {
            buyer: order.buyer,
            units: order.units,
            price: order.price,
        },
        Some((order.commission, order.storage)),
    )
}

fn market_operator(
    ctx: &SimContext,
    market: i32,
    borrower: Account,
    charges_agreed: bool,
) -> Option<Account> {
    let operator = ctx.world.get::<GroupTable>().market_operator(market);
    operator
        .map(Account::Group)
        .filter(|&operator| charges_agreed || charges_seller(&ctx.world, operator, borrower))
}

fn operator_legs(
    operator: Option<Account>,
    (commission, storage): (i64, i64),
) -> Vec<(Account, i64, TransferKind)> {
    operator.map_or_else(Vec::new, |operator| {
        vec![
            (operator, commission, TransferKind::MarketCommission),
            (operator, storage, TransferKind::StorageFee),
        ]
    })
}

/// The commission and storage charges on a collateral sale and their sum, or `None` when they
/// are invalid or an agreed charge would go to the buyer.
fn collateral_charges(
    markets: &MarketStore,
    bill: SecuredBill,
    buyer: Account,
    gross: i64,
    (operator, agreed_charges): (Option<Account>, Option<(i64, i64)>),
) -> Option<(i64, i64, i64)> {
    let (commission, storage) = agreed_charges.unwrap_or_else(|| {
        if operator.is_none() {
            return (0, 0);
        }
        let fee = markets.preview_commission(bill.cell, bill.borrower, gross);
        let rent = markets
            .storage_owed(bill.cell, bill.borrower)
            .min(gross - fee);
        (fee, rent)
    });
    let charges = commission.checked_add(storage)?;
    let invalid = commission < 0
        || storage < 0
        || charges > gross
        || (charges > 0 && operator.is_none_or(|g| agreed_charges.is_some() && g == buyer));
    (!invalid).then_some((commission, storage, charges))
}

fn fill_collateral(
    ctx: &mut SimContext,
    id: u64,
    bid: DealerBid,
    agreed_charges: Option<(i64, i64)>,
) -> bool {
    let bills = &ctx.world.get::<BillRoom>().secured;
    let Some(bill) = bills.iter().find(|bill| bill.id == id).copied() else {
        return false;
    };
    let markets = ctx.world.get::<MarketStore>();
    let market = market_of(markets, bill.cell).expect("valid secured market") as i32;
    let Some(gross) = bid.price.checked_mul(i64::from(bid.units)) else {
        return false;
    };
    if bid.price <= 0
        || bid.units <= 0
        || markets.pledged_on_offer(id) < bid.units
        || bid.buyer == bill.borrower
        || bid.buyer == bill.lender
        || !funded_local_buyer(ctx, bid.buyer, gross, market)
    {
        return false;
    }
    let operator = market_operator(ctx, market, bill.borrower, agreed_charges.is_some());
    let Some((commission, storage, charges)) =
        collateral_charges(markets, bill, bid.buyer, gross, (operator, agreed_charges))
    else {
        return false;
    };
    let good = markets.cell_good[bill.cell];
    let turn = ctx.turn();
    let markets = ctx.world.get_mut::<MarketStore>();
    let Some(lots) = markets.consume_pledge_with_basis(bill.id, bid.units) else {
        return false;
    };
    let mut liens = Liens::take(&mut ctx.world);
    let mut legs = operator_legs(operator, (commission, storage));
    legs.extend(liens.pay(bill.id, gross - charges));
    let sale = GoodsRecord {
        seller: bill.borrower,
        buyer: bid.buyer,
        good,
        qty: i64::from(bid.units),
        value: gross,
        turn,
    };
    distribute_sale_proceeds(&mut ctx.world, sale, &legs, None);
    if agreed_charges.is_none() && operator.is_some() {
        let markets = ctx.world.get_mut::<MarketStore>();
        assert_eq!(
            markets.charge_commission(bill.cell, bill.borrower, gross),
            commission
        );
        markets.record_storage_payment(bill.cell, bill.borrower, storage);
    }
    for lot in lots {
        record_shelf_sale(
            &mut ctx.world,
            bill.cell,
            bill.cell,
            GoodsRecord {
                qty: i64::from(lot.units),
                value: bid.price * i64::from(lot.units),
                ..sale
            },
            lot,
        );
    }
    liens.restore(&mut ctx.world);
    true
}

/// A bill is past due and not paid in full: that counts against its issuer once, and its guarantor
/// pays the holder.
fn miss_payment(world: &mut WorldState, row: usize, turn: i32) {
    let bill = world.get::<BillRoom>().secured[row];
    let issuer = borrower_group(world, bill.borrower);
    if let Some(group) = issuer.filter(|_| bill.guarantor >= 0 || turn == bill.due) {
        world.get_mut::<BillRoom>().note_default(group);
    }
    guarantee::settle(world, row);
}

/// Takes a bill off the books: its collateral and what was set aside for it are free again.
pub(super) fn close_bill(world: &mut WorldState, row: usize) {
    let bill = remove_bill(world, row);
    world.get_mut::<MarketStore>().release_pledge(bill.id);
}

fn remove_bill(world: &mut WorldState, row: usize) -> SecuredBill {
    let bill = world.get_mut::<BillRoom>().secured.remove(row);
    guarantee::release(world, bill, bill.face);
    bill
}

/// A bill taken off the books of a bankrupt: who holds it now, what is owed on it and its claim on
/// the lots it was drawn on.
pub(crate) struct EndedBill {
    pub bill: SecuredBill,
    pub liens: Vec<Lien>,
}

/// Bankruptcy makes every bill of the borrower due: the dealer may buy the collateral, a guarantor
/// pays the holder and takes its place, and what is still owed leaves the books. The rest of the
/// collateral stays pledged until `free_collateral`.
pub(crate) fn end_bills_of(ctx: &mut SimContext, borrower: Account) -> Vec<EndedBill> {
    let bills = &ctx.world.get::<BillRoom>().secured;
    let own = bills.iter().filter(|bill| bill.borrower == borrower);
    let own: Vec<u64> = own.map(|bill| bill.id).collect();
    let turn = ctx.turn();
    let mut ended = Vec::new();
    for id in own {
        settle_collateral(ctx, row_of(&ctx.world, id).expect("a bill just read"));
        // Paid in full by its collateral.
        let Some(row) = row_of(&ctx.world, id) else {
            continue;
        };
        let bill = ctx.world.get::<BillRoom>().secured[row];
        // One that was due earlier has counted as a default then.
        let missed = bill.guarantor >= 0 || turn <= bill.due;
        let issuer = borrower_group(&ctx.world, borrower);
        if let Some(group) = issuer.filter(|_| missed) {
            ctx.world.get_mut::<BillRoom>().note_default(group);
        }
        guarantee::settle(&mut ctx.world, row);
        let bill = ctx.world.get::<BillRoom>().secured[row];
        let pledged = ctx.world.get::<MarketStore>().pledged_lots(id);
        let liens = pledged.map(|(cell, sequence, units)| Lien {
            cell: cell as i32,
            sequence,
            units,
        });
        let liens = liens.collect();
        ended.push(EndedBill { bill, liens });
        remove_bill(&mut ctx.world, row);
    }
    ended
}

/// The lots of ended bills are free for the estate, which keeps the liens on them.
pub(crate) fn free_collateral(world: &mut WorldState, bills: &[EndedBill]) {
    let markets = world.get_mut::<MarketStore>();
    for ended in bills {
        markets.release_pledge(ended.bill.id);
    }
}

fn row_of(world: &WorldState, id: u64) -> Option<usize> {
    let bills = &world.get::<BillRoom>().secured;
    bills.iter().position(|bill| bill.id == id)
}

pub(crate) fn pay_ended_bill(ctx: &mut SimContext, bill: &mut SecuredBill, amount: i64) {
    let paid = pay_bill(&mut ctx.world, bill.borrower, *bill, amount);
    move_capital(&mut ctx.world, bill.borrower, -principal_due(*bill, paid));
    bill.balance -= paid;
    ctx.services.get_mut::<CreditStats>().bills_paid += paid;
}

/// The holder gives up what is still owed. No coin moves.
pub(crate) fn write_off_bill(ctx: &mut SimContext, bill: SecuredBill) {
    let week = ctx.turn();
    ctx.world.journal.accrue(crate::stats::Accrual {
        week,
        payer: bill.lender,
        payee: bill.borrower,
        amount: bill.balance,
        kind: TransferKind::WriteOff,
    });
    ctx.services.get_mut::<CreditStats>().bills_lost += bill.balance;
    if let Account::Merchant(row) = bill.borrower {
        note_credit_loss(&mut ctx.world, row);
    }
}

fn settle_collateral(ctx: &mut SimContext, row: usize) {
    let bill = ctx.world.get::<BillRoom>().secured[row];
    let markets = ctx.world.get::<MarketStore>();
    let market = market_of(markets, bill.cell).expect("valid secured market") as i32;
    let quantity = markets.pledged_on_offer(bill.id);
    if let Some(bid) = dealer_bid(
        &ctx.world,
        &ctx.services,
        &ctx.schedule,
        market,
        bill.cell,
        quantity,
    ) {
        assert!(fill_collateral(ctx, bill.id, bid, None));
    }
}

/// Mature paper has recourse to the original debtor until the deficiency is actually paid.
/// Whether the price of a sold pledged unit is still to come: a sale in the making or an open
/// purchase of the player.
fn has_unpaid_sales(world: &WorldState) -> bool {
    let receipts = world.try_get::<ReceiptBook>();
    world.get::<MarketStore>().lots.has_unpaid_liens()
        || receipts.is_some_and(|book| book.held_liens().next().is_some())
}

pub(crate) fn service_bills(ctx: &mut SimContext) {
    assert!(
        !has_unpaid_sales(&ctx.world),
        "sold pledged units are paid before the bills are serviced"
    );
    for row in (0..ctx.world.get::<BillRoom>().secured.len()).rev() {
        grow_overdue(ctx, row);
        let bill = ctx.world.get::<BillRoom>().secured[row];
        if bill.recourse && ctx.turn() >= bill.due {
            let paid = pay_bill(&mut ctx.world, bill.borrower, bill, bill.balance);
            record_payment(ctx, row, paid);
            let config = &ctx.services.database.config;
            postal::charge_collection(&mut ctx.world, config, bill, paid);
        }
        if ctx.world.get::<BillRoom>().secured[row].balance > 0 {
            settle_collateral(ctx, row);
        }
        let open = ctx.world.get::<BillRoom>().secured.get(row).copied();
        let Some(current) = open.filter(|current| current.id == bill.id) else {
            continue;
        };
        let remaining = current.balance;
        let turn = ctx.turn();
        if remaining > 0 && turn >= bill.due {
            miss_payment(&mut ctx.world, row, turn);
        }
        let written_off = !bill.recourse
            && ctx.turn() >= bill.due
            && ctx.world.get::<MarketStore>().pledged_units(bill.id) == 0;
        if remaining == 0 || written_off {
            if written_off {
                let unpaid = ctx.world.get::<BillRoom>().secured[row];
                write_off_bill(ctx, unpaid);
            }
            close_bill(&mut ctx.world, row);
        }
    }
    let by_sales = std::mem::take(&mut ctx.world.get_mut::<BillRoom>().paid_by_sales);
    ctx.services.get_mut::<CreditStats>().bills_paid += by_sales;
}

fn cash_short_consignors(
    world: &WorldState,
    config: &SimulationConfig,
    turn: i32,
) -> std::collections::BTreeMap<Account, i64> {
    let merchants = world.get::<AgentTable>();
    let facilities = world.get::<FacilityTable>();
    let wages = world.journal.wage_shortfalls(turn);
    let refusals = Refusals::of(world, config);
    let shortfall = |account, cash| {
        let need = super::working_cash_shortfall(cash, account, &wages);
        (need > 0).then_some((account, need))
    };
    let mut borrowers: std::collections::BTreeMap<Account, i64> = (0..merchants.count())
        .filter(|&a| merchants.owner[a] == crate::agents::facilities::OWNER_NPC)
        .filter_map(|a| shortfall(Account::Merchant(a as i32), merchants.cash[a]))
        .filter(|&(account, _)| match account {
            Account::Merchant(row) => !refusals.contain(world, row),
            _ => true,
        })
        .collect();
    if config.bill_producers {
        borrowers.extend(
            (0..facilities.count())
                .filter(|&f| facilities.owner[f] == crate::agents::facilities::OWNER_NPC)
                .filter_map(|f| shortfall(Account::Facility(f as i32), facilities.cash[f])),
        );
    }
    borrowers
}

/// The cash-short merchants and facilities by row: `cash_short_consignors` keys, read per lot.
struct ShortRows {
    merchants: Vec<bool>,
    facilities: Vec<bool>,
}

impl ShortRows {
    fn of(world: &WorldState, borrowers: &std::collections::BTreeMap<Account, i64>) -> Self {
        let mut rows = Self {
            merchants: vec![false; world.get::<AgentTable>().count()],
            facilities: vec![false; world.get::<FacilityTable>().count()],
        };
        for &borrower in borrowers.keys() {
            match borrower {
                Account::Merchant(row) => rows.merchants[row as usize] = true,
                Account::Facility(row) => rows.facilities[row as usize] = true,
                _ => unreachable!("a cash-short consignor is a merchant or a facility"),
            }
        }
        rows
    }

    fn contains(&self, account: Account) -> bool {
        let (rows, row) = match account {
            Account::Merchant(row) => (&self.merchants, row),
            Account::Facility(row) => (&self.facilities, row),
            _ => return false,
        };
        usize::try_from(row).is_ok_and(|row| rows.get(row) == Some(&true))
    }
}

/// The first guild of each `(city, trade)` in row order, read once per pass.
fn first_guilds(groups: &GroupTable) -> std::collections::BTreeMap<(i32, i32), i32> {
    let mut first = std::collections::BTreeMap::new();
    for g in (0..groups.count()).filter(|&g| groups.kind[g] == KIND_GUILD) {
        first
            .entry((groups.node[g], groups.category[g]))
            .or_insert(g as i32);
    }
    first
}

/// The guild lookup `first_guilds` replaces, kept to check it.
#[cfg(feature = "testing")]
fn first_guild_by_scan(groups: &GroupTable, city: i32, category: i32) -> Option<Account> {
    (0..groups.count())
        .find(|&g| {
            groups.kind[g] == KIND_GUILD && groups.node[g] == city && groups.category[g] == category
        })
        .map(|g| Account::Group(g as i32))
}

/// Cells per chunk of the candidate walk.
const CANDIDATE_CHUNK: usize = 4096;

/// `finance_candidates` of the cash-short rows, walked in cell chunks on several threads
/// (read-only) and joined in cell order: the serial list for any worker count.
fn parallel_candidates(
    ctx: &SimContext,
    markets: &MarketStore,
    short: &ShortRows,
) -> Vec<(usize, Account, i32)> {
    let cells = markets.cell_count();
    let probe = ctx.world.probe();
    let chunks = cells.div_ceil(CANDIDATE_CHUNK);
    probe.count(Counter::FinanceCandidateChunks, chunks as u64);
    let mut entries =
        ctx.services
            .fork_join
            .flat_map_ranges(probe, 0..cells, CANDIDATE_CHUNK, |range| {
                markets.finance_candidates_in(range, |account| short.contains(account))
            });
    // Lots outside the cell table (none expected) keep the serial walk's place: last.
    entries.extend(markets.finance_candidates_in(cells.., |account| short.contains(account)));
    entries
}

/// When enabled, a cash-short trader tenders only its own available domestic lots.
pub(crate) fn finance_consignments(ctx: &mut SimContext) {
    let config = &ctx.services.database.config;
    if config.bill_cap_weeks <= 0 {
        return;
    }
    let world = &ctx.world;
    let mut borrowers = cash_short_consignors(world, config, ctx.turn());
    if borrowers.is_empty() {
        return;
    }
    let markets = world.get::<MarketStore>();
    let short = ShortRows::of(world, &borrowers);
    let mark = world.probe().timer();
    let entries = parallel_candidates(ctx, markets, &short);
    #[cfg(feature = "testing")]
    assert_eq!(
        entries,
        markets.finance_candidates(|account| {
            let listed = short.contains(account);
            assert_eq!(listed, borrowers.contains_key(&account));
            listed
        }),
        "the chunked candidates must match the serial walk"
    );
    world
        .probe()
        .stop("credit/finance_consignments/candidates", mark);
    world
        .probe()
        .count(Counter::FinanceEntries, entries.len() as u64);
    let guilds = first_guilds(world.get::<GroupTable>());
    for (cell, borrower, units) in entries {
        let Some(&need) = borrowers.get(&borrower) else {
            continue;
        };
        let Some((nation, group)) = jurisdiction(ctx, cell, borrower) else {
            continue;
        };
        let value = ctx
            .world
            .get::<MarketStore>()
            .collateral_value(cell, borrower, units);
        let want = need.min(ctx.world.get::<BillRoom>().room[nation as usize]);
        if want.min(value) <= 0 {
            continue;
        }
        let markets = ctx.world.get::<MarketStore>();
        let city = super::super::groups::city_of(
            ctx.services.get::<NodeTable>(),
            market_of(markets, cell).unwrap() as i32,
        );
        let category = markets.good_category[markets.cell_good[cell] as usize];
        ctx.world.probe().count(Counter::FinanceGuildLookups, 1);
        let guild = guilds.get(&(city, category)).map(|&g| Account::Group(g));
        #[cfg(feature = "testing")]
        assert_eq!(
            guild,
            first_guild_by_scan(ctx.world.get::<GroupTable>(), city, category)
        );
        let own = (group >= 0).then_some(Account::Group(group));
        let guilds = [own, guild];
        if finance_lot(ctx, (cell, borrower, units), nation, guilds, (want, value)) {
            ctx.world.probe().count(Counter::FinanceBills, 1);
            borrowers.remove(&borrower);
        }
    }
}

/// Draws a bill on one lot for `want` coins. Half the lot's `value` carries a small bill by itself;
/// for more, up to all of the value, the issuer asks the trade bank for its guarantee first.
fn finance_lot(
    ctx: &mut SimContext,
    (cell, borrower, units): (usize, Account, i32),
    nation: i32,
    guilds: [Option<Account>; 2],
    (want, value): (i64, i64),
) -> bool {
    let [post, trade] = ctx.world.get::<PrivateBanks>().of_nation(nation);
    let largest = i64::from(ctx.services.database.config.bills_guarantee_required_face);
    let plain = want.min(value / 2).min(largest);
    let guaranteed = want.min(value);
    for (face, guarantor) in [(guaranteed, trade), (plain, -1)] {
        if guarantor >= 0 && face <= plain {
            continue;
        }
        let banks = [post, trade].map(|bank| Some(Account::Group(bank)));
        for lender in banks.into_iter().chain(guilds).flatten() {
            let terms = BillTerms {
                units,
                face,
                recourse: true,
                guarantor,
                payable_at: payment_place(ctx, borrower, lender),
            };
            if draw_bill(ctx, cell, borrower, lender, terms).is_some() {
                return true;
            }
        }
    }
    false
}

/// A bill names the issuer's post office when its holder is not at the issuer's place: a guild of
/// another place, or a trade bank without a branch there.
fn payment_place(ctx: &SimContext, issuer: Account, holder: Account) -> i32 {
    let Account::Group(group) = holder else {
        return -1;
    };
    let world = &ctx.world;
    let banks = world.get::<PrivateBanks>();
    let nodes = ctx.services.get::<NodeTable>();
    let seats = ctx.services.get::<NodeBanks>();
    let place = issuer.node(world);
    let nation = postal::office_nation(world, place);
    let holder_is_there = banks.postal.contains(&group)
        || banks.has_branch(nodes, seats, group, place)
        || holder.node(world) == place;
    if nation < 0 || holder_is_there {
        -1
    } else {
        place
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::agents::groups::KIND_COMPANY;

    #[test]
    fn first_guilds_match_the_row_scan() {
        let mut groups = GroupTable::default();
        for (kind, node, category) in [
            (KIND_COMPANY, 3, 1),
            (KIND_GUILD, 3, 1),
            (KIND_GUILD, 3, 1),
            (KIND_GUILD, 3, 2),
            (KIND_GUILD, 4, 1),
        ] {
            groups.add(kind, node, category, 0, false);
        }
        let first = first_guilds(&groups);
        for city in 2..=4 {
            for category in 0..=2 {
                assert_eq!(
                    first.get(&(city, category)).map(|&g| Account::Group(g)),
                    first_guild_by_scan(&groups, city, category)
                );
            }
        }
        assert_eq!(first[&(3, 1)], 1);
    }
}

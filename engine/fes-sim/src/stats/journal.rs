use super::freight::FreightDelivery;
use super::Account;
use crate::agents::buildings::BuildingState;
use crate::agents::private_banks::fund::FundTable;
use crate::agents::private_banks::term::TermBuckets;
use crate::agents::sites::PlayerRoadWeek;
use crate::agents::{
    AgentTable, BankState, BillRoom, ContractTable, CustodyTable, FacilityTable, GroupTable,
    MoneyOrders, NobleState, PlayerState, PrivateBanks, RequestBoard, VentureTable,
};
use crate::economy::fiscal::Fiscal;
use crate::economy::hoards::{HouseholdHoards, PlayerHoards};
use crate::economy::{HouseholdCash, MarketStore};
use crate::scenario::rules::{OpeningBid, OpeningReserve};
use crate::seasons::crops::{Closing, StandingCrops};
use crate::{SimClock, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;
use std::ops::Range;

mod relocation;
pub(crate) use relocation::relocation_transfer;
pub(super) use relocation::RelocationLocation;
mod week;
pub(crate) use week::WeekStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TransferKind {
    /// Purchases of goods and services.
    Purchase,
    /// Compensation of employees.
    Wage,
    Rent,
    /// Taxes and compulsory levies.
    Tax,
    Subsidy,
    Interest,
    Dividend,
    /// Issuance of shares.
    ShareIssue,
    /// Issuance of bonds.
    BondIssue,
    /// Redemption of bonds.
    BondRedeem,
    /// Loan principal advanced.
    Loan,
    /// Loan principal repaid.
    Repay,
    /// Cash deposited.
    Deposit,
    /// Deposits withdrawn.
    Withdraw,
    /// Insurance premiums.
    Premium,
    /// Insurance claims paid.
    Claim,
    /// Fees and commissions.
    Fee,
    /// Proceeds from seizure.
    Seizure,
    /// Other transfers.
    Transfer,
    /// Opening capital.
    Seeding,
    /// Coin issuance.
    Mint,
    /// Cash write-offs in the cash ledger, or debt relief in the accrual ledger.
    WriteOff,
    /// Payments for facility construction, expansion or conversion, including its plot.
    Construction,
    /// Payment to the custodian for storage.
    StorageFee,
    /// Commission earned by the market operator on a funded consignment sale.
    MarketCommission,
    /// Explicit fee paid to the currency-clearing counterparty.
    FxFee,
    ShipperToll,
    LobbyFee,
    RouteFee,
    EscortFee,
    Upkeep,
    SurplusLevy,
    WeeklyWage,
    StolenCash,
    CollateralSeizure,
    InternalFunding,
    CarriageFreight,
    CarriageDamages,
    DelayPenalty,
    /// Actual company-tax advances and payments to the national treasury.
    CompanyTax,
    /// The original treasury's return of prepaid company tax.
    CompanyTaxRefund,
    /// Commission paid by the consignor to the named sales agent.
    AgencyCommission,
    /// Expiry shortfall paid by the sales agent to the consignor.
    AgencyPenalty,
    /// Agency storage already paid to the market by withholding the consignor's cash.
    StorageReimbursement,
    /// Final company tax released from the treasury's hold to the state or noble houses.
    CompanyTaxDistribution,
    /// The fee of a mining right, from the mine's owner to the nation.
    MiningRight,
    /// Coin metal a nation pre-empted at a mine or its mint bought on a market.
    MetalPurchase,
    /// What the crown's purse gives the state's wallet, free (Plan 4c package C1b, 8a).
    CrownGrant,
    /// A merchant's toll at a road's end, and that of a request's goods.
    RoadToll,
    /// A settled working account: the company's part of a member's profit, or the member's back.
    ProfitShare,
    /// A company's profit or capital paid to a partner.
    PartnerDistribution,
    /// What the estate of a bankrupt merchant pays on a claim already written off.
    EstateRecovery,
    /// What a house or the crown pays another holder for a bond.
    BondSale,
    /// What a king or a noble lends the state outside the bonds, and its principal coming back.
    CrownLoan,
    /// The part of a territory's tolls that the state passes on to the noble who sets them.
    TollPart,
    /// Material that a work under way bought.
    SiteGoods,
    /// What the workshop gets when others carry its named goods out of the region.
    MakersPart,
    /// What a workshop pays for its method to the holder of the right.
    Royalty,
    /// What the owner of a private firm uses up himself (splendour design SR4).
    OwnerConsumption,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub payer: Account,
    pub payee: Account,
    pub amount: i64,
    pub kind: TransferKind,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodsRecord {
    pub seller: Account,
    pub buyer: Account,
    pub good: i32,
    pub qty: i64,
    pub value: i64,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayerConsignmentSettled {
    pub market: i32,
    pub good: i32,
    pub filled: i64,
    pub proceeds: i64,
    pub operator_fee: i64,
    pub continent: i32,
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accrual {
    pub week: i32,
    pub payer: Account,
    pub payee: Account,
    pub amount: i64,
    pub kind: TransferKind,
}

/// The cash legs of a cross-border payment. Indices refer to `Journal::records`.
/// Each side remains in its own currency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignFlow {
    pub origin: i32,
    pub destination: i32,
    pub paid: Vec<usize>,
    pub received: Vec<usize>,
}

/// A gross goods sale and its local deductions, linked to a principal-only foreign flow.
#[derive(Clone)]
pub(super) struct ForeignHouseholdSale {
    pub(super) goods: usize,
    pub(super) first_charge: usize,
    /// A positive fee is the separate cash record immediately after the destination principal.
    pub(super) fee: i64,
}

/// Exclusive record positions immediately before the engine changed its exchange rates.
#[derive(Clone)]
pub(super) struct RateSpan {
    pub cash: usize,
    pub goods: usize,
    pub accruals: usize,
    pub rates: Vec<Fx>,
}

/// One of the journal's three lists of postings, each with its own indices.
#[derive(Clone, Copy)]
pub(crate) enum Lane {
    Cash,
    Goods,
    Accrual,
}

/// The prior owning group for records before this facility changed hands.
#[derive(Clone)]
pub(super) struct OwnerChange {
    pub facility: i32,
    pub previous: i32,
    pub cash: usize,
    pub accruals: usize,
    pub goods: usize,
}

/// Who held a facility before it changed hands in `turn`, and the first posting after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TitleChange {
    pub turn: i32,
    pub facility: i32,
    pub owner: i32,
    pub group: i32,
    pub(super) cash: usize,
    pub(super) accruals: usize,
    pub(super) goods: usize,
}

impl TitleChange {
    /// Whether the posting at `index` of `lane` was made before the change.
    pub(crate) fn follows(&self, lane: Lane, index: usize) -> bool {
        index
            < match lane {
                Lane::Cash => self.cash,
                Lane::Goods => self.goods,
                Lane::Accrual => self.accruals,
            }
    }
}

/// First posting index for the receiving group in each lane.
#[derive(Clone)]
pub(super) struct MerchantOwnerChange {
    pub merchant: i32,
    pub turn: i32,
    pub previous: i32,
    pub receiving: i32,
    pub cash: usize,
    pub accruals: usize,
    pub goods: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerSaleCost {
    pub units: i64,
    /// Original acquisition currency and allocated book cost. Missing valuation retains the units.
    pub valuation: Option<(i32, i64)>,
}

/// Active source postings and their audit metadata, kept outside determinism hashes.
#[derive(Clone, Default)]
pub struct Journal {
    pub(crate) external_inventory_costs: Vec<super::inventory::ExternalInventoryCost>,
    pub(super) player_sale_costs: BTreeMap<usize, Vec<PlayerSaleCost>>,
    pub(crate) player_consignments: Vec<PlayerConsignmentSettled>,
    /// Construction site ID to opening escrow and work done, pending request settlement.
    pub(crate) player_roads: BTreeMap<i32, (i64, PlayerRoadWeek)>,
    pub(super) records: Vec<Record>,
    pub(super) carriage_links: BTreeMap<usize, Vec<(i32, i32)>>,
    pub(super) goods: Vec<GoodsRecord>,
    pub(super) accruals: Vec<Accrual>,
    pub(super) freight_services: BTreeMap<usize, FreightDelivery>,
    pub(super) foreign: Vec<ForeignFlow>,
    /// Foreign flow indexes priced from the destination's purchase consideration.
    pub(super) quoted_purchases: Vec<usize>,
    /// Home-currency fee retained from a linked foreign sale's gross proceeds.
    pub(super) withheld_resale_fees: BTreeMap<usize, i64>,
    pub(super) foreign_household_sales: BTreeMap<usize, ForeignHouseholdSale>,
    pub(super) rate_spans: Vec<RateSpan>,
    pub(super) ownership: Vec<OwnerChange>,
    pub(super) merchant_ownership: Vec<MerchantOwnerChange>,
    /// The facilities that changed hands in the newest turn with such a change. Not saved: the
    /// week's tax books are read before a save.
    pub(super) titles: Vec<TitleChange>,
    pub(super) relocation_locations: BTreeMap<Account, Vec<RelocationLocation>>,
    pub(super) relocation_cash_posted: bool,
    pub(super) goods_currencies: BTreeMap<usize, i32>,
    /// Luxury tax the shop withheld from the sales of the newest turn with one, by goods row. Not
    /// saved: the week's tax books are read before a save.
    pub(super) withheld_taxes: BTreeMap<usize, i64>,
    pub(super) week: week::WeekLanes,
}

impl Journal {
    pub(crate) fn note_merchant_owner(
        &mut self,
        merchant: i32,
        turn: i32,
        previous: i32,
        receiving: i32,
    ) {
        self.merchant_ownership.push(MerchantOwnerChange {
            merchant,
            turn,
            previous,
            receiving,
            cash: self.records.len(),
            accruals: self.accruals.len(),
            goods: self.goods.len(),
        });
    }

    /// Keys index the actual goods postings in this journal, including on an archived quarter.
    pub fn player_sale_costs(&self) -> &BTreeMap<usize, Vec<PlayerSaleCost>> {
        &self.player_sale_costs
    }

    pub(crate) fn note_player_sale_costs(
        &mut self,
        costs: impl IntoIterator<Item = (i64, Option<(i32, i64)>)>,
    ) {
        let index = self
            .goods
            .len()
            .checked_sub(1)
            .expect("actual player goods posting");
        let sale = &self.goods[index];
        assert!(matches!(sale.seller, Account::Player(_)) && sale.value > 0);
        let costs: Vec<_> = costs
            .into_iter()
            .map(|(units, valuation)| PlayerSaleCost { units, valuation })
            .collect();
        assert!(costs.iter().all(|line| line.units > 0));
        assert_eq!(costs.iter().map(|line| line.units).sum::<i64>(), sale.qty);
        assert!(self.player_sale_costs.insert(index, costs).is_none());
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// Cash record indices and their sorted (contract ID, dispatch ID) links.
    pub fn carriage_links(&self) -> &BTreeMap<usize, Vec<(i32, i32)>> {
        &self.carriage_links
    }

    pub(crate) fn link_carriage(&mut self, postings: Range<usize>, links: &[(i32, i32)]) {
        assert!(postings.start <= postings.end && postings.end <= self.records.len());
        if links.is_empty() {
            return;
        }
        assert!(links
            .iter()
            .all(|&(contract, dispatch)| contract >= 0 && dispatch >= 0));
        for posting in postings {
            let tagged = self.carriage_links.entry(posting).or_default();
            tagged.extend_from_slice(links);
            tagged.sort_unstable();
            tagged.dedup();
        }
    }

    pub fn goods(&self) -> &[GoodsRecord] {
        &self.goods
    }

    /// Currency explicitly recorded for a goods posting whose value uses market units.
    pub(crate) fn goods_currency(&self, index: usize) -> Option<i32> {
        self.goods_currencies.get(&index).copied()
    }

    /// Luxury tax withheld from the sale at `index`, in the currency of the sale.
    pub(crate) fn withheld_tax(&self, index: usize) -> Option<i64> {
        self.withheld_taxes.get(&index).copied()
    }

    /// Notes what the shop withheld from the sale at `index`. Only the latest turn's are kept.
    pub(crate) fn note_withheld_tax(&mut self, index: usize, tax: i64) {
        let sale = self.goods[index];
        assert!((1..=sale.value).contains(&tax), "a tax beyond its sale");
        let first = self.withheld_taxes.keys().next();
        let earlier = |&at: &usize| self.goods.get(at).is_none_or(|old| old.turn != sale.turn);
        if first.is_some_and(earlier) {
            self.withheld_taxes.clear();
        }
        self.withheld_taxes.insert(index, tax);
    }

    /// Commission withheld in market currency on behalf of a foreign lot owner.
    pub(crate) fn foreign_household_commissions(
        &self,
    ) -> impl Iterator<Item = (usize, i32, i64)> + '_ {
        self.foreign_household_sales
            .iter()
            .filter_map(|(&index, sale)| {
                let flow = &self.foreign[index];
                let commission = self.records[sale.first_charge..flow.paid[0]]
                    .iter()
                    .find(|entry| entry.kind == TransferKind::MarketCommission)?;
                Some((sale.goods, flow.origin, commission.amount))
            })
    }

    pub fn external_inventory_costs(&self) -> &[super::inventory::ExternalInventoryCost] {
        &self.external_inventory_costs
    }

    pub(crate) fn note_external_inventory(
        &mut self,
        group: i32,
        continent: i32,
        basis: Option<crate::economy::markets::InventoryBasis>,
    ) {
        if let Some(mut basis) = basis {
            basis.group = basis.group.filter(|&(owner, _)| owner == group);
            self.external_inventory_costs
                .push(super::inventory::ExternalInventoryCost {
                    goods_index: self.goods.len(),
                    group,
                    continent,
                    basis: Some(basis),
                });
        }
    }

    pub fn accruals(&self) -> &[Accrual] {
        &self.accruals
    }

    /// The exchange rates a posting was made at; `closing` holds those of the running span.
    pub(crate) fn rates<'a>(&'a self, lane: Lane, index: usize, closing: &'a [Fx]) -> &'a [Fx] {
        let end = |span: &RateSpan| match lane {
            Lane::Cash => span.cash,
            Lane::Goods => span.goods,
            Lane::Accrual => span.accruals,
        };
        self.rate_spans
            .get(self.rate_spans.partition_point(|span| end(span) <= index))
            .map_or(closing, |span| span.rates.as_slice())
    }

    pub fn foreign_flows(&self) -> &[ForeignFlow] {
        &self.foreign
    }

    pub(crate) fn link_foreign(&mut self, origin: i32, destination: i32, start: usize) {
        debug_assert_ne!(origin, destination);
        let mut flow = ForeignFlow {
            origin,
            destination,
            paid: Vec::new(),
            received: Vec::new(),
        };
        for (offset, entry) in self.records[start..].iter().enumerate() {
            if entry.payee == Account::InternationalReserve(origin) {
                flow.paid.push(start + offset);
            }
            if entry.payer == Account::InternationalReserve(destination) {
                flow.received.push(start + offset);
            }
        }
        if !flow.paid.is_empty() || !flow.received.is_empty() {
            self.foreign.push(flow);
        }
    }

    pub(crate) fn link_quoted_purchase(&mut self, origin: i32, destination: i32, start: usize) {
        let index = self.foreign.len();
        self.link_foreign(origin, destination, start);
        if index < self.foreign.len() {
            self.quoted_purchases.push(index);
        }
    }

    pub(crate) fn link_resale(&mut self, origin: i32, destination: i32, start: usize, fee: i64) {
        let index = self.foreign.len();
        self.link_foreign(origin, destination, start);
        if index < self.foreign.len() {
            self.withheld_resale_fees.insert(index, fee);
        }
    }

    pub fn accrue(&mut self, entry: Accrual) {
        if entry.amount > 0 {
            self.accruals.push(entry);
        }
    }

    /// Book freight when earned. The shipper purchases the service from the carrier group
    /// in the contract currency. Cash transfers from escrow remain separate records.
    pub fn accrue_freight(&mut self, entry: Accrual, delivery: FreightDelivery) {
        assert_eq!(entry.kind, TransferKind::CarriageFreight);
        assert!(matches!(entry.payee, Account::Group(_)) && entry.payer != entry.payee);
        if entry.amount > 0 {
            assert!((0..=entry.amount).contains(&delivery.unallocated_fee));
            self.freight_services.insert(self.accruals.len(), delivery);
            self.accrue(entry);
        }
    }

    /// The changes of title of `turn`, in order.
    pub(crate) fn title_changes(&self, turn: i32) -> impl Iterator<Item = &TitleChange> {
        self.titles.iter().filter(move |change| change.turn == turn)
    }

    /// Only the changes of the latest turn are kept.
    pub(super) fn change_title(&mut self, change: TitleChange) {
        self.titles.retain(|earlier| earlier.turn == change.turn);
        self.titles.push(change);
    }

    /// Earned freight in posting order, including original currency and dispatch evidence.
    pub fn freight_services(&self) -> impl Iterator<Item = (usize, &Accrual, &FreightDelivery)> {
        self.freight_services
            .iter()
            .map(|(&index, delivery)| (index, &self.accruals[index], delivery))
    }

    /// Transfer between actual cash slots borrowed by a simulation job.
    pub(crate) fn transfer_buffered(
        &mut self,
        mut entry: Record,
        payer_balance: &mut i64,
        payee_balance: &mut i64,
    ) -> i64 {
        if entry.payer == entry.payee
            || entry.payer.is_relocation_cash()
            || entry.payee.is_relocation_cash()
        {
            return 0;
        }
        entry.amount = payable(entry.amount, *payer_balance);
        if entry.amount == 0 {
            return 0;
        }
        credit(payee_balance, entry.amount);
        *payer_balance -= entry.amount;
        self.records.push(entry);
        entry.amount
    }

    pub(crate) fn append(&mut self, mut other: Self) {
        self.player_consignments
            .append(&mut other.player_consignments);
        self.player_roads.append(&mut other.player_roads);
        let offset = self.records.len();
        let goods_offset = self.goods.len();
        let accrual_offset = self.accruals.len();
        self.freight_services.extend(
            other
                .freight_services
                .into_iter()
                .map(|(index, delivery)| (index + accrual_offset, delivery)),
        );
        self.carriage_links.extend(
            other
                .carriage_links
                .into_iter()
                .map(|(posting, links)| (posting + offset, links)),
        );
        self.player_sale_costs.extend(
            other
                .player_sale_costs
                .into_iter()
                .map(|(index, costs)| (index + goods_offset, costs)),
        );
        for cost in &mut other.external_inventory_costs {
            cost.goods_index += goods_offset;
        }
        self.external_inventory_costs
            .append(&mut other.external_inventory_costs);
        for flow in &mut other.foreign {
            for index in flow.paid.iter_mut().chain(&mut flow.received) {
                *index += offset;
            }
        }
        self.records.append(&mut other.records);
        self.goods.append(&mut other.goods);
        self.accruals.append(&mut other.accruals);
        let foreign_offset = self.foreign.len();
        self.foreign_household_sales
            .extend(
                other
                    .foreign_household_sales
                    .into_iter()
                    .map(|(flow, mut sale)| {
                        sale.goods += goods_offset;
                        sale.first_charge += offset;
                        (flow + foreign_offset, sale)
                    }),
            );
        self.withheld_resale_fees.extend(
            other
                .withheld_resale_fees
                .into_iter()
                .map(|(i, fee)| (i + foreign_offset, fee)),
        );
        self.quoted_purchases.extend(
            other
                .quoted_purchases
                .into_iter()
                .map(|i| i + foreign_offset),
        );
        self.foreign.append(&mut other.foreign);
        self.goods_currencies.extend(
            other
                .goods_currencies
                .into_iter()
                .map(|(index, currency)| (goods_offset + index, currency)),
        );
        // Buffered jobs run at a fixed ownership and exchange-rate boundary.
        debug_assert!(
            other.ownership.is_empty()
                && other.merchant_ownership.is_empty()
                && other.titles.is_empty()
                && other.withheld_taxes.is_empty()
                && other.relocation_locations.is_empty()
                && !other.relocation_cash_posted
                && other.rate_spans.is_empty()
        );
    }

    pub(crate) fn record_goods(&mut self, record: GoodsRecord) {
        if record.qty > 0 {
            self.goods.push(record);
        }
    }

    pub(crate) fn record_goods_in_currency(&mut self, record: GoodsRecord, currency: i32) {
        if record.qty > 0 {
            self.goods_currencies.insert(self.goods.len(), currency);
            self.goods.push(record);
        }
    }

    pub(crate) fn record_foreign_household_sale(
        &mut self,
        goods: GoodsRecord,
        currency: i32,
        first_charge: usize,
        fee: i64,
    ) {
        let flow = self.foreign.len() - 1;
        let index = self.goods.len();
        self.record_goods_in_currency(goods, currency);
        let previous = self.foreign_household_sales.insert(
            flow,
            ForeignHouseholdSale {
                goods: index,
                first_charge,
                fee,
            },
        );
        assert!(previous.is_none());
    }

    pub(crate) fn close_rate_span(&mut self, rates: &[Fx]) {
        let (cash, goods, accruals) = (self.records.len(), self.goods.len(), self.accruals.len());
        if self
            .rate_spans
            .last()
            .map_or((0, 0, 0), |span| (span.cash, span.goods, span.accruals))
            != (cash, goods, accruals)
        {
            self.rate_spans.push(RateSpan {
                cash,
                goods,
                accruals,
                rates: rates.to_vec(),
            });
        }
    }

    pub fn clear(&mut self) {
        self.player_sale_costs.clear();
        self.external_inventory_costs.clear();
        self.player_consignments.clear();
        self.player_roads.clear();
        self.records.clear();
        self.carriage_links.clear();
        self.goods.clear();
        self.accruals.clear();
        self.freight_services.clear();
        self.foreign.clear();
        self.quoted_purchases.clear();
        self.withheld_resale_fees.clear();
        self.foreign_household_sales.clear();
        self.rate_spans.clear();
        self.ownership.clear();
        self.merchant_ownership.clear();
        self.titles.clear();
        self.relocation_locations.clear();
        self.relocation_cash_posted = false;
        self.goods_currencies.clear();
        self.withheld_taxes.clear();
        self.week = week::WeekLanes::default();
    }

    pub(crate) fn record_consignment_sale(
        &mut self,
        market: i32,
        sale: GoodsRecord,
        proceeds: i64,
        operator_fee: i64,
    ) {
        if let Account::Player(continent) = sale.seller {
            self.player_consignments.push(PlayerConsignmentSettled {
                market,
                good: sale.good,
                filled: sale.qty,
                proceeds,
                operator_fee,
                continent,
                turn: sale.turn,
            });
        }
    }
}

/// Gives a facility to `owner` (its owner kind) and `group`.
pub(crate) fn set_facility_title(world: &mut WorldState, facility: usize, owner: i32, group: i32) {
    let turn = world.get::<SimClock>().turn;
    let facilities = world.get_mut::<FacilityTable>();
    let previous = std::mem::replace(&mut facilities.owner[facility], owner);
    let held_by = facilities.group[facility];
    if (previous, held_by) != (owner, group) {
        let journal = &mut world.journal;
        journal.change_title(TitleChange {
            turn,
            facility: facility as i32,
            owner: previous,
            group: held_by,
            cash: journal.records.len(),
            accruals: journal.accruals.len(),
            goods: journal.goods.len(),
        });
    }
    if previous != owner && held_by == group {
        if let Some(crops) = world.try_get_mut::<StandingCrops>() {
            crops.set_closing(facility, Closing::NotDue);
        }
    }
    set_facility_group(world, facility, group);
}

/// The facility's crops and shelf lots go over to another group at their book cost.
pub(crate) fn set_facility_group(world: &mut WorldState, facility: usize, group: i32) {
    let current = &mut world.get_mut::<FacilityTable>().group[facility];
    if *current != group {
        let previous = std::mem::replace(current, group);
        let journal = &mut world.journal;
        journal.ownership.push(OwnerChange {
            facility: facility as i32,
            previous,
            cash: journal.records.len(),
            accruals: journal.accruals.len(),
            goods: journal.goods.len(),
        });
        if let Some(crops) = world.try_get_mut::<StandingCrops>() {
            crops.hand_over(facility);
        }
        if let Some(markets) = world.try_get_mut::<MarketStore>() {
            markets.hand_over(Account::Facility(facility as i32));
        }
    }
}

fn payable(want: i64, cash: i64) -> i64 {
    want.max(0).min(cash.max(0))
}

fn credit(balance: &mut i64, amount: i64) {
    *balance = balance.checked_add(amount).expect("cash balance overflow");
}

/// The payer is cash held temporarily by the caller on behalf of the named account.
pub(crate) fn transfer_from_buffer(
    world: &mut WorldState,
    mut entry: Record,
    payer_balance: &mut i64,
) -> i64 {
    if entry.payer.is_relocation_cash() || entry.payee.is_relocation_cash() {
        return 0;
    }
    entry.payer = entry.payer.canonical(world);
    entry.payee = entry.payee.canonical(world);
    let mut journal = std::mem::take(&mut world.journal);
    let paid = journal.transfer_buffered(entry, payer_balance, balance_mut(world, entry.payee));
    world.journal = journal;
    paid
}

/// The payee is cash held temporarily by the caller on behalf of the named account.
pub(crate) fn transfer_to_buffer(
    world: &mut WorldState,
    mut entry: Record,
    payee_balance: &mut i64,
) -> i64 {
    if entry.payer.is_relocation_cash() || entry.payee.is_relocation_cash() {
        return 0;
    }
    entry.payer = entry.payer.canonical(world);
    entry.payee = entry.payee.canonical(world);
    let mut journal = std::mem::take(&mut world.journal);
    let paid = journal.transfer_buffered(entry, balance_mut(world, entry.payer), payee_balance);
    world.journal = journal;
    paid
}

/// Restrict the named buyer's existing coins to an accepted scenario contract.
pub(crate) fn reserve_contract_cash(world: &mut WorldState, node: i32, amount: i64) -> bool {
    let held = balance_mut(world, Account::Households(node));
    if amount < 0 || *held < amount {
        return false;
    }
    if amount > 0 {
        *held -= amount;
        *world.contract_cash.entry(node).or_default() += amount;
    }
    true
}

pub(crate) fn release_contract_cash(world: &mut WorldState, node: i32, amount: i64) {
    if amount == 0 {
        return;
    }
    let held = world
        .contract_cash
        .get_mut(&node)
        .expect("accepted contract reserve");
    assert!((0..=*held).contains(&amount));
    *held -= amount;
    if *held == 0 {
        world.contract_cash.remove(&node);
    }
    credit(balance_mut(world, Account::Households(node)), amount);
}

/// Move spendable cash into the same enterprise's restricted opening balance.
pub(crate) fn hold_opening_buyer_cash(
    world: &mut WorldState,
    buyer: Account,
    currency: i32,
    coins: i64,
) -> bool {
    if world.opening_reserve.is_some() || !reserve_order_cash(world, buyer, coins) {
        return false;
    }
    world.opening_reserve = Some(OpeningReserve::Hold {
        buyer,
        currency,
        coins,
    });
    record_opening_cash_move(world, buyer, coins, TransferKind::Deposit);
    true
}

/// Earmarking funds changes neither ownership nor the account's net balance.
pub(crate) fn reserve_opening_cash(
    world: &mut WorldState,
    bid: OpeningBid,
) -> Option<(Account, i64)> {
    let [(buyer, cost), (sponsor, premium)] = bid.balances();
    let (held, unused) = match world.opening_reserve.take() {
        Some(OpeningReserve::Hold {
            buyer: owner,
            currency,
            coins,
        }) => {
            let used = if owner == buyer && currency == bid.continent {
                assert!(coins >= cost);
                cost
            } else {
                0
            };
            (used, Some((owner, coins - used)))
        }
        None => (0, None),
        Some(OpeningReserve::Bid(_)) => unreachable!("the opening bid is already funded"),
    };
    for (payer, amount) in [(buyer, cost - held), (sponsor, premium)] {
        let cash = balance_mut(world, payer);
        assert!(amount <= (*cash).max(0));
        *cash -= amount;
    }
    world.opening_reserve = Some(OpeningReserve::Bid(bid));
    unused
}

pub(crate) fn refund_opening_cash(world: &mut WorldState) -> bool {
    match world.opening_reserve.take() {
        Some(OpeningReserve::Hold { buyer, coins, .. }) => {
            refund_opening_buyer_cash(world, buyer, coins);
        }
        Some(OpeningReserve::Bid(bid)) => {
            for (payer, amount) in bid.balances() {
                credit(balance_mut(world, payer), amount);
            }
        }
        None => return false,
    }
    true
}

pub(crate) fn refund_opening_buyer_cash(world: &mut WorldState, buyer: Account, coins: i64) {
    if coins > 0 {
        credit(balance_mut(world, buyer), coins);
        record_opening_cash_move(world, buyer, coins, TransferKind::Withdraw);
    }
}

fn record_opening_cash_move(
    world: &mut WorldState,
    owner: Account,
    coins: i64,
    kind: TransferKind,
) {
    // Deposit and withdrawal distinguish the restricted and spendable slots of the same owner.
    let turn = world.get::<SimClock>().turn;
    world.journal.records.push(Record {
        payer: owner,
        payee: owner,
        amount: coins,
        kind,
        turn,
    });
}

fn balance_mut(world: &mut WorldState, account: Account) -> &mut i64 {
    match account {
        Account::Households(id) => world.get_mut::<HouseholdCash>().balance_mut(id as usize),
        Account::Merchant(id) => &mut world.get_mut::<AgentTable>().cash[id as usize],
        Account::Facility(id) => &mut world.get_mut::<FacilityTable>().cash[id as usize],
        Account::Group(id) => &mut world.get_mut::<GroupTable>().cash[id as usize],
        Account::ContractEscrow(id) => {
            &mut world
                .get_mut::<ContractTable>()
                .intermediation
                .escrows
                .get_mut(&id)
                .expect("existing contract escrow")
                .balance
        }
        Account::Venture(id) => &mut world.get_mut::<VentureTable>().cash[id as usize],
        Account::Noble(id) => &mut world.get_mut::<NobleState>().cash[id as usize],
        Account::Player(id) => &mut world.get_mut::<PlayerState>().coins[id as usize],
        Account::Float(_) => unreachable!("historical pooled accounts cannot settle trades"),
        Account::BankReserve(id) => &mut world.get_mut::<BankState>().reserve[id as usize],
        Account::NationalCustody(id) => {
            &mut world.get_mut::<BankState>().national_custody[id as usize]
        }
        Account::DebtFund(id) => &mut world.get_mut::<Fiscal>().fund[id as usize],
        Account::CrownPurse(id) => &mut world.get_mut::<Fiscal>().crown[id as usize],
        Account::HouseholdHoard(id) => {
            &mut world.get_mut::<HouseholdHoards>().hoards.balance[id as usize]
        }
        Account::PlayerHoard(id) => {
            &mut world.get_mut::<PlayerHoards>().hoards.balance[id as usize]
        }
        Account::PoorChest(id) => &mut world.get_mut::<BuildingState>().chest[id as usize],
        Account::BankVault(id) => &mut world.get_mut::<CustodyTable>().vault[id as usize],
        Account::BankGuarantee(id) => {
            let nation = world.get::<PrivateBanks>().nation_of(id);
            &mut world.get_mut::<BillRoom>().reserve[nation as usize]
        }
        Account::PostalTransit(id) => {
            let nation = world.get::<PrivateBanks>().nation_of(id);
            &mut world.get_mut::<MoneyOrders>().transit[nation as usize]
        }
        Account::BankTerm(id) => &mut world.get_mut::<TermBuckets>().coins[id as usize],
        Account::BankFund(id) => &mut world.get_mut::<FundTable>().coins[id as usize],
        Account::CompanyTaxHold(id) => world
            .get_mut::<ContractTable>()
            .company_tax
            .hold_cash_mut(id),
        Account::InternationalReserve(id) => {
            &mut world.get_mut::<BankState>().international_reserve[id as usize]
        }
        Account::RequestEscrow(id) => world.get_mut::<RequestBoard>().reward_escrow_mut(id),
        Account::RelocationCash(_) => {
            unreachable!("relocation cash requires controlled settlement")
        }
        Account::Genesis => unreachable!("Genesis holds no balance"),
    }
}

impl crate::economy::settlement::exchange::ExchangeLedger for WorldState {
    fn balance(&mut self, account: Account) -> Option<i64> {
        let account = account.canonical(self);
        match account {
            Account::Genesis | Account::Float(_) | Account::RelocationCash(_) => None,
            Account::CompanyTaxHold(_) => account.spendable(self),
            _ => Some(*balance_mut(self, account)),
        }
    }

    fn post(&mut self, entry: Record) -> i64 {
        debug_assert_eq!(entry.turn, self.get::<SimClock>().turn);
        transfer(self, entry.payer, entry.payee, entry.amount, entry.kind)
    }

    fn journal(&mut self) -> &mut Journal {
        &mut self.journal
    }
}

/// Earmark a standing order's cash without changing its beneficial owner.
pub(crate) fn reserve_order_cash(world: &mut WorldState, payer: Account, amount: i64) -> bool {
    if amount <= 0 || payer.spendable(world).is_none_or(|held| held < amount) {
        return false;
    }
    *balance_mut(world, payer.canonical(world)) -= amount;
    true
}

pub(crate) fn release_order_cash(world: &mut WorldState, payer: Account, amount: i64) {
    if amount > 0 {
        credit(balance_mut(world, payer.canonical(world)), amount);
    }
}

/// Move up to the payer's available cash. Genesis is the explicit source or sink for coins.
pub fn transfer(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    want: i64,
    kind: TransferKind,
) -> i64 {
    if payer.is_relocation_cash() || payee.is_relocation_cash() {
        return 0;
    }
    post_transfer(world, payer, payee, want, kind, balance_mut)
}

fn post_transfer(
    world: &mut WorldState,
    payer: Account,
    payee: Account,
    want: i64,
    kind: TransferKind,
    balance: fn(&mut WorldState, Account) -> &mut i64,
) -> i64 {
    let payer = payer.canonical(world);
    let payee = payee.canonical(world);
    if payer == payee {
        return 0;
    }

    if payer == Account::Genesis {
        assert!(matches!(kind, TransferKind::Seeding | TransferKind::Mint));
    }
    if payee == Account::Genesis {
        assert_eq!(kind, TransferKind::WriteOff);
    }

    let amount = match payer {
        Account::Genesis => want,
        Account::CompanyTaxHold(_) => payable(
            want,
            payer.spendable(world).expect("valid tax hold account"),
        ),
        _ => payable(want, *balance(world, payer)),
    };
    if amount == 0 {
        return 0;
    }
    let closing = (payee != Account::Genesis).then(|| {
        balance(world, payee)
            .checked_add(amount)
            .expect("cash balance overflow")
    });
    let turn = world.get::<SimClock>().turn;
    if payer != Account::Genesis {
        let balance = balance(world, payer);
        *balance = balance.checked_sub(amount).expect("cash balance underflow");
    }
    if let Some(closing) = closing {
        *balance(world, payee) = closing;
    }
    world.journal.records.push(Record {
        payer,
        payee,
        amount,
        kind,
        turn,
    });
    amount
}

/// Settle the cash legs of a funded sale, paying its agreed charges and debt service first.
pub(crate) fn distribute_sale_proceeds(
    world: &mut WorldState,
    sale: GoodsRecord,
    legs: &[(Account, i64, TransferKind)],
    buyer_funds: Option<&mut i64>,
) {
    distribute_proceeds_as(TransferKind::Purchase, world, sale, legs, buyer_funds);
}

/// `distribute_sale_proceeds` with the buyer's payment booked as `kind`.
pub(crate) fn distribute_proceeds_as(
    kind: TransferKind,
    world: &mut WorldState,
    sale: GoodsRecord,
    legs: &[(Account, i64, TransferKind)],
    buyer_funds: Option<&mut i64>,
) {
    let seller = sale.seller.canonical(world);
    let buyer = sale.buyer.canonical(world);
    assert!(seller != buyer && sale.value > 0 && sale.qty > 0);
    let charges = legs.iter().fold(0_i128, |sum, &(to, amount, _)| {
        assert!(amount >= 0 && to.canonical(world) != seller);
        sum + i128::from(amount)
    });
    assert!(charges <= i128::from(sale.value));
    let mut proceeds = 0;
    let purchase = Record {
        payer: buyer,
        payee: seller,
        amount: sale.value,
        kind,
        turn: sale.turn,
    };
    let paid = if let Some(funds) = buyer_funds {
        world
            .journal
            .transfer_buffered(purchase, funds, &mut proceeds)
    } else {
        assert!(*balance_mut(world, buyer) >= sale.value);
        transfer_to_buffer(world, purchase, &mut proceeds)
    };
    assert_eq!(paid, sale.value);
    for &(payee, amount, kind) in legs {
        let leg = Record {
            payer: seller,
            payee,
            amount,
            kind,
            turn: sale.turn,
        };
        assert_eq!(transfer_from_buffer(world, leg, &mut proceeds), amount);
    }
    credit(balance_mut(world, seller), proceeds);
}

/// Pays `legs` out of the proceeds `seller` has just received, and out of nothing else it holds.
pub(crate) fn pay_from_proceeds(
    world: &mut WorldState,
    seller: Account,
    mut proceeds: i64,
    legs: &[(Account, i64, TransferKind)],
) {
    let turn = world.get::<SimClock>().turn;
    *balance_mut(world, seller) -= proceeds;
    for &(payee, amount, kind) in legs {
        let leg = Record {
            payer: seller,
            payee,
            amount,
            kind,
            turn,
        };
        assert_eq!(transfer_from_buffer(world, leg, &mut proceeds), amount);
    }
    credit(balance_mut(world, seller), proceeds);
}

pub fn record_goods(world: &mut WorldState, mut record: GoodsRecord) {
    if record.qty > 0 {
        record.seller = record.seller.canonical(world);
        record.buyer = record.buyer.canonical(world);
        world.journal.record_goods(record);
    }
}

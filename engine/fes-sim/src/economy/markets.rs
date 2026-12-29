//! Sparse structure-of-arrays market state (section `economy.markets`, versions 1–15)
//! and the per-market multiplier table (C# `MarketFlows`, not saved).
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::agents::demand_forecast::{RetailPrice, RetailProjection, RetailQueue};
use crate::agents::intermediation::expected_profit::{marginal_bid, WholesaleMargin};
use crate::agents::intermediation::tax::{quarterly_taxpayer, NationalTaxRate, TaxAmount};
use crate::agents::trade_books::DealerTerms;
use crate::agents::{eras::TradeState, ContractTable, GroupTable};
use crate::seasons::spoilage::survival_permille;
use crate::stats::Account;
use crate::world::{Component, EditUndo, NodeBanks, NodeTable, PartialUndo, RollbackRegion};
use crate::SimContext;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, GoodId};
use fes_data::defs::GoodDef;
use fes_data::money::{LEAST_DEALER_MARGIN, LEAST_LAST_BID, MOST_PRICE_WITHOUT_BID};
use std::collections::BTreeMap;
use storage::StorageBook;

mod basis_edits;
mod bid_pass;
mod commissions;
mod lots;
mod storage;
pub(crate) use bid_pass::WholesaleBidPass;
pub(crate) use lots::cursor::{CellTitles, ShelfOffer, ShelfWalk};
pub(crate) use lots::{
    admits_fill, join_deliveries, lot_owner_currency, player_consign_room, KeptOwnerCurrencies,
    OwnerCells, ShelfView,
};
pub use lots::{
    consign_sovereign, is_sovereign, sovereign_seat, HeldLien, InventoryBasis, LotBook, LotFill,
    LotTax, ShelfCustody, SovereignFill,
};

/// Market (= node) cells: market `m` owns cells `market_cell_start[m] .. + market_cell_count[m]`,
/// sorted by good id. Supply and demand are accumulators since the market's last price update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketStore {
    // Layout (static, rebuilt from data).
    pub market_cell_start: Vec<i32>,
    pub market_cell_count: Vec<i32>,
    pub cell_good: Vec<i32>,
    /// Per cell: 1 when the good is a specialty of the market's node (anchored lower), else 0.
    pub cell_specialty: Vec<u8>,
    // Per-good static data copied from definitions.
    pub good_base_price: Vec<i32>,
    /// What households ask of the good now: its full demand, or 0 while it is not in trade.
    pub good_base_demand: Vec<i32>,
    /// The same for a good in trade (static); it says which cells the price statistics keep.
    pub good_full_demand: Vec<i32>,
    /// Per good: 1 when it is in trade (`TradeState`; not saved here).
    pub good_in_trade: Vec<u8>,
    pub good_category: Vec<i32>,
    pub good_weight: Vec<i32>,
    pub good_size: Vec<i32>,
    /// Per good: 1 for a raw-stage good (static, not saved); only raw stock suffers storage loss.
    pub good_raw: Vec<u8>,
    pub(super) commission_permille: i32,
    pub(super) storage_permille_per_week: i32,
    // Dynamic state (saved).
    pub price: Vec<i32>,
    pub prev_price: Vec<i32>,
    pub stock: Vec<i32>,
    pub supply: Vec<i32>,
    pub demand: Vec<i32>,
    /// Physical stock in named lots is independent of the legacy stock and supply columns.
    pub(crate) lots: LotBook,
    /// The first lot of this week's output, until the orders have had it; not saved.
    output_start: Option<u64>,
    commission_carry: BTreeMap<(i32, Account), u32>,
    storage: StorageBook,
    /// Price signals for titled goods since this cell's last clearing.
    pub deposited_owned: Vec<i32>,
    pub sold_owned: Vec<i32>,
    /// Per cell: inputs facilities could not buy since the last price update (DEC-078).
    pub input_bid: Vec<i32>,
    /// Historical pooled consignments, retained for reading saves with unassigned title.
    pub consigned: Vec<i64>,
    /// Historical unpaid proceeds. Outstanding amounts require an explicit save migration.
    pub consigned_owed: Vec<i64>,
    /// Per cell: units buyers wanted a week at its last price step (demand over the turns it
    /// covered); the households' consigned surplus is capped at a few weeks of it (spec 12.2).
    pub weekly_demand: Vec<i32>,
    /// Exact demand at the last price clearing. Statistics consume this on that turn only.
    pub(crate) cleared_demand: Vec<i32>,
    /// The lot bases a closing settlement replaced.
    basis_log: basis_edits::BasisLog,
}

impl MarketStore {
    /// What a unit consigned in `cell` and sold at `sale` a week later pays the market's
    /// operator, when there is one: commission on the sale and a week's storage at today's price.
    pub(crate) fn consign_charge(&self, cell: usize, sale: i64) -> i64 {
        let owed = sale.max(0) * i64::from(self.commission_permille)
            + i64::from(self.price[cell]).max(0) * i64::from(self.storage_permille_per_week);
        (owed + 999) / 1_000
    }
}

/// What the dealer keeps of a sale at `retail`: `permille` of it, and never under one gold.
pub fn dealer_margin(retail: i32, permille: i64) -> i32 {
    let share = (i64::from(retail.max(0)) * permille + 999) / 1_000;
    share.clamp(i64::from(LEAST_DEALER_MARGIN), i64::from(i32::MAX)) as i32
}

/// The highest bid that leaves the dealer its margin before other costs.
/// Callers still check unfilled retail demand, carrying capacity and spendable dealer cash.
pub fn dealer_offer(retail: i32, margin_permille: i64) -> i32 {
    let margin = dealer_margin(retail, margin_permille);
    retail.saturating_sub(margin).max(0)
}

/// One price band of the marginal schedule, in local whole coins.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WholesaleFill {
    pub units: i64,
    pub price: i64,
}

/// A dealer's precomputed sale prices by cumulative marginal quantity. Only
/// actual fills advance the schedule. Current cash and shelf space can lower
/// the executable quantity or cash bid without recomputing the forecast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WholesaleBids {
    pub dealer: i32,
    room: i32,
    bands: Vec<WholesaleBand>,
    filled: i64,
    /// Cumulative units at which the facilities' bands begin (`with_facility_lacks`).
    facility_from: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WholesaleBand {
    end: i64,
    price: i64,
}

/// What the dealer and the shelf add to a retail projection.
struct ShelfTerms<'a> {
    own_shelf: bool,
    dealer: DealerTerms,
    /// The dealer's own units on the shelf.
    held: i32,
    initial_rate: i32,
    rates: &'a [NationalTaxRate],
    capacity: i32,
    commission_permille: i32,
}

struct WholesaleProjection<'a> {
    queue: RetailQueue,
    retail: RetailPrice,
    funded_sales: i64,
    intake_price: i64,
    next_clearance: i32,
    period: i32,
    turn: i32,
    storage_permille: i32,
    commission_permille: i32,
    spoil_permille: i32,
    luxury_rate_raw: i64,
    initial_rate: i32,
    rates: &'a [NationalTaxRate],
    capacity: i64,
    margin_permille: i64,
}

impl WholesaleBids {
    #[cfg(feature = "testing")]
    pub(crate) fn live_bids(&self) -> Vec<i64> {
        let mut rows = vec![i64::from(self.dealer), self.filled, self.bands.len() as i64];
        for b in &self.bands {
            rows.extend([b.end, b.price]);
        }
        rows
    }

    pub(crate) fn at(ctx: &SimContext, node: i32, cell: usize, dealer: i32) -> Option<Self> {
        let capacity = ctx.world.get::<MarketStore>().consign_room(cell);
        let rows = ("wholesale_bids/retail_queue", "wholesale_bids/schedule");
        let shelf = ShelfView::live(ctx.world.get());
        let target = (node, cell);
        Self::for_capacity(ctx, &shelf, target, dealer, (capacity, 0), Some(rows))
    }

    /// The dealer's bids for the player's cargo, which an open purchase leaves unchanged (U1).
    pub(crate) fn for_player(
        ctx: &SimContext,
        shelf: &ShelfView,
        target: (i32, usize),
        dealer: i32,
    ) -> Option<Self> {
        let capacity = shelf.consign_room(target.1);
        Self::for_capacity(ctx, shelf, target, dealer, (capacity, 0), None)
    }

    pub(crate) fn for_shelf_transfer(
        ctx: &SimContext,
        node: i32,
        cell: usize,
        dealer: i32,
        released: i32,
    ) -> Option<Self> {
        let markets = ctx.world.get::<MarketStore>();
        let capacity = markets.replacement_room(cell, released);
        let commission = super::settlement::market_operator(&ctx.world, markets, node)
            .map_or(0, |_| markets.commission_permille);
        let shelf = ShelfView::live(markets);
        let terms = (capacity, commission);
        Self::for_capacity(ctx, &shelf, (node, cell), dealer, terms, None)
    }

    /// `rows` names the probe rows of the retail queue and of the bid schedule.
    fn for_capacity(
        ctx: &SimContext,
        shelf: &ShelfView,
        (node, cell): (i32, usize),
        dealer: i32,
        (capacity, commission_permille): (i32, i32),
        rows: Option<(&'static str, &'static str)>,
    ) -> Option<Self> {
        let groups = ctx.world.try_get::<GroupTable>()?;
        if groups.blocks_new_business(dealer) {
            return None;
        }
        let markets = ctx.world.get::<MarketStore>();
        let intake_price = i64::from(markets.price[cell]);
        if intake_price <= i64::from(MOST_PRICE_WITHOUT_BID) || capacity <= 0 {
            return None;
        }
        let probe = ctx.world.probe();
        let mark = probe.timer();
        let retail = RetailProjection::on(ctx, shelf, node, cell);
        if let Some((label, _)) = rows {
            probe.stop(label, mark);
        }
        if retail.queue.units <= 0 {
            return None;
        }
        let mark = probe.timer();
        let own_shelf = groups.market_operator(node) == Some(dealer);
        let (initial_rate, rates) = wholesale_tax_rates(ctx, dealer);
        let terms = ShelfTerms {
            own_shelf,
            dealer: DealerTerms::of(ctx, dealer),
            held: shelf.owned_by(cell, Account::Group(dealer)),
            initial_rate,
            rates: &rates,
            capacity,
            commission_permille,
        };
        let bids = WholesaleProjection::of(ctx, cell, retail, terms).schedule(dealer);
        if let Some((_, label)) = rows {
            probe.stop(label, mark);
        }
        Some(bids)
    }

    /// The dealer also bids for what the facilities buying in `cell` lack this week, after the
    /// households' queue: each lack is a band at the most the dealer pays to resell a unit at that
    /// facility's price cap a week later, so the bid never exceeds what the facility can pay.
    /// The units stay within the shelf room left after the households' queue.
    pub(crate) fn with_facility_lacks(
        ctx: &SimContext,
        (node, cell): (i32, usize),
        dealer: i32,
        household: Option<Self>,
        lacks: &[crate::agents::production::job::FacilityLack],
    ) -> Option<Self> {
        let groups = ctx.world.try_get::<GroupTable>()?;
        if lacks.is_empty() || groups.blocks_new_business(dealer) {
            return household;
        }
        let markets = ctx.world.get::<MarketStore>();
        let intake_price = i64::from(markets.price[cell]);
        let mut bids = household.unwrap_or(Self {
            dealer,
            room: 0,
            bands: Vec::new(),
            filled: 0,
            facility_from: i64::MAX,
        });
        let end = bids.bands.last().map_or(0, |band| band.end);
        bids.facility_from = end;
        let capacity = i64::from(markets.consign_room(cell));
        let own_shelf = groups.market_operator(node) == Some(dealer);
        let storage = if own_shelf {
            0
        } else {
            i128::from(intake_price)
                * i128::from(Fx::ONE_RAW)
                * i128::from(markets.storage_permille_per_week)
                / 1_000
        };
        let (initial_rate, rates) = wholesale_tax_rates(ctx, dealer);
        let sale_turn = i64::from(ctx.turn()) + 1;
        let rate_permille = rates
            .iter()
            .take_while(|rate| i64::from(rate.effective_turn) <= sale_turn)
            .last()
            .map_or(initial_rate, |rate| rate.rate_permille);
        let margin = DealerTerms::of(ctx, dealer).margin_permille;
        let terms = (capacity, storage, rate_permille, margin);
        bids.bands.extend(facility_bands(end, terms, lacks));
        (!bids.bands.is_empty()).then_some(bids)
    }

    pub(crate) fn ready_room(&self) -> i32 {
        self.room
    }

    pub(crate) fn record_fill(&mut self, units: i64) {
        self.filled += units;
    }

    /// How many of the next `units` filled fall in the facilities' bands.
    pub(crate) fn facility_part(&self, units: i64) -> i64 {
        let from = self.facility_from.max(self.filled);
        (self.filled.saturating_add(units) - from).clamp(0, units)
    }

    /// The facilities got `units` another way (consigned on the shelf for them), so the dealer
    /// bids for that many fewer: they come off its open facility bands, dearest first.
    pub(crate) fn yield_facility(&mut self, mut units: i64) {
        let start = self.facility_from.max(self.filled);
        let (mut prev, mut shift) = (start, 0);
        for band in self.bands.iter_mut().filter(|band| band.end > start) {
            let take = units.min(band.end - prev);
            units -= take;
            shift += take;
            prev = band.end;
            band.end -= shift;
        }
    }

    pub(crate) fn quote(&self, units: i64, cash: i64) -> WholesaleFill {
        self.quote_after(0, units, cash)
    }

    pub(crate) fn proceeds(&self, mut ahead: i64, mut units: i64, mut cash: i64) -> i64 {
        let mut value = 0;
        while units > 0 && cash > 0 {
            let band = self.quote_after(ahead, units, cash);
            if band.units <= 0 {
                break;
            }
            let cost = band.units * band.price;
            value += cost;
            cash -= cost;
            units -= band.units;
            ahead += band.units;
        }
        value
    }

    fn quote_after(&self, prior: i64, units: i64, cash: i64) -> WholesaleFill {
        let offered = prior + self.filled;
        let band = self.bands.partition_point(|band| band.end <= offered);
        let Some(band) = self.bands.get(band) else {
            return WholesaleFill::default();
        };
        // Short of coins for its bid, the dealer pays what is left for one last unit.
        let price = band.price.min(cash);
        if units <= 0 || price <= 0 || price < LEAST_LAST_BID.min(band.price) {
            return WholesaleFill::default();
        }
        WholesaleFill {
            units: units.min(band.end - offered).min(cash / price),
            price,
        }
    }
}

impl<'a> WholesaleProjection<'a> {
    fn of(ctx: &SimContext, cell: usize, retail: RetailProjection, shelf: ShelfTerms<'a>) -> Self {
        let markets = ctx.world.get::<MarketStore>();
        let config = &ctx.services.database.config;
        let good = markets.cell_good[cell] as usize;
        let sales = (retail.funded_sales, retail.period);
        let wanted = shelf.dealer.stock_room(shelf.held, sales);
        Self {
            funded_sales: retail.funded_sales,
            queue: retail.queue,
            retail: retail.price,
            intake_price: i64::from(markets.price[cell]),
            next_clearance: retail.next_clearance,
            period: retail.period,
            turn: ctx.turn(),
            storage_permille: if shelf.own_shelf {
                0
            } else {
                markets.storage_permille_per_week
            },
            commission_permille: shelf.commission_permille,
            spoil_permille: ctx.services.database.goods[good].traits.spoil_permille,
            luxury_rate_raw: config.luxury_tax.raw(),
            initial_rate: shelf.initial_rate,
            rates: shelf.rates,
            capacity: i64::from(shelf.capacity).min(wanted),
            margin_permille: shelf.dealer.margin_permille,
        }
    }

    fn schedule(self, dealer: i32) -> WholesaleBids {
        let cap = self.queue.units.min(self.capacity);
        let mut bands: Vec<WholesaleBand> = Vec::new();
        let mut filled = 0;
        while filled < cap {
            let next = self.price_band(filled);
            if next.units <= 0 {
                break;
            }
            filled = (filled + next.units).min(cap);
            match bands.last_mut() {
                Some(last) if last.price == next.price => last.end = filled,
                _ => bands.push(WholesaleBand {
                    end: filled,
                    price: next.price,
                }),
            }
        }
        WholesaleBids {
            dealer,
            room: if self.next_clearance == 0 {
                self.queue.room
            } else {
                0
            },
            bands,
            filled: 0,
            facility_from: i64::MAX,
        }
    }

    fn price_band(&self, offered: i64) -> WholesaleFill {
        let in_line = self.queue.ahead + offered;
        let weeks =
            i64::from(self.next_clearance) + (in_line / self.funded_sales) * i64::from(self.period);
        let waited = weeks.min(i64::from(i32::MAX)) as i32;
        let retail = match self.retail {
            RetailPrice::Anchor(price) | RetailPrice::Observed(price) => price,
        }
        .clamp(0, i64::from(i32::MAX));
        let gross = i128::from(retail) * i128::from(Fx::ONE_RAW);
        let revenue = gross * i128::from(survival_permille(self.spoil_permille, waited)) / 1_000;
        let luxury = revenue * i128::from(self.luxury_rate_raw) * i128::from(self.queue.taxed)
            / (i128::from(Fx::ONE_RAW) * i128::from(self.queue.units));
        let commission = revenue * i128::from(self.commission_permille) / 1_000;
        let storage = i128::from(self.intake_price)
            * i128::from(Fx::ONE_RAW)
            * i128::from(self.storage_permille)
            * i128::from(weeks)
            / 1_000;
        let sale_turn = i64::from(self.turn) + weeks;
        let effective = self
            .rates
            .partition_point(|rate| i64::from(rate.effective_turn) <= sale_turn);
        let rate_permille = self.rates[..effective]
            .last()
            .map_or(self.initial_rate, |rate| rate.rate_permille);
        // The delivered wholesale purchase requires only local cash. The dealer
        // has no firm alternative purchase order on these funds at this shelf.
        let price = marginal_bid(
            WholesaleMargin {
                revenue: TaxAmount::from_raw(revenue),
                operating_costs: TaxAmount::from_raw(luxury + storage + commission),
                rate_permille,
            },
            retail - i64::from(dealer_margin(retail as i32, self.margin_permille)),
            waited,
            &[],
        );
        if price <= 0 {
            return WholesaleFill::default();
        }
        if self.storage_permille == 0 && self.spoil_permille == 0 && self.rates.is_empty() {
            return WholesaleFill {
                units: self.queue.units,
                price,
            };
        }
        WholesaleFill {
            units: self.funded_sales - in_line % self.funded_sales,
            price,
        }
    }
}

/// The dealer's bands for facility lacks after `end` units already bid for, within `capacity`:
/// each at the highest bid that still leaves the dealer a profit after `storage` (raw, a week)
/// and tax at `rate_permille` when it resells at the lack's cap, less its own margin.
fn facility_bands(
    mut end: i64,
    (capacity, storage, rate_permille, margin): (i64, i128, i32, i64),
    lacks: &[crate::agents::production::job::FacilityLack],
) -> Vec<WholesaleBand> {
    let mut bands = Vec::new();
    for lack in lacks {
        let units = lack.units.min(capacity - end);
        if units <= 0 {
            break;
        }
        let price = marginal_bid(
            WholesaleMargin {
                revenue: TaxAmount::from_coins(lack.cap),
                operating_costs: TaxAmount::from_raw(storage),
                rate_permille,
            },
            lack.cap - lack_margin(lack.cap, margin),
            1,
            &[],
        );
        if price <= 0 {
            continue;
        }
        end += units;
        bands.push(WholesaleBand { end, price });
    }
    bands
}

fn lack_margin(cap: i64, permille: i64) -> i64 {
    let cap = cap.clamp(0, i64::from(i32::MAX)) as i32;
    i64::from(dealer_margin(cap, permille))
}

fn wholesale_tax_rates(ctx: &SimContext, dealer: i32) -> (i32, Vec<NationalTaxRate>) {
    let turn = ctx.turn();
    if quarterly_taxpayer(&ctx.world, Account::Group(dealer), turn).is_none() {
        return (0, Vec::new());
    }
    let contracts = ctx.world.get::<ContractTable>();
    let groups = ctx.world.get::<GroupTable>();
    let hq = contracts
        .intermediation
        .groups
        .get(&dealer)
        .map_or(groups.node[dealer as usize], |metadata| {
            metadata.headquarters
        });
    let nodes = ctx.services.get::<NodeTable>();
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, hq);
    if nation < 0 {
        return (0, Vec::new());
    }
    let rates = contracts
        .company_tax
        .national_rates()
        .get(&nation)
        .into_iter()
        .flatten()
        .copied()
        .take_while(|rate| rate.announced_turn <= turn)
        .collect();
    let initial = ctx.services.database.config.tax_company.mul_int(1_000) as i32;
    (initial, rates)
}

#[cfg(test)]
mod wholesale_tests {
    use super::*;

    fn queued_sale() -> WholesaleProjection<'static> {
        WholesaleProjection {
            funded_sales: 2,
            queue: RetailQueue {
                room: 0,
                units: 2,
                ahead: 1,
                taxed: 0,
            },
            retail: RetailPrice::Anchor(1_000),
            intake_price: 1_000,
            next_clearance: 1,
            period: 1,
            turn: 0,
            storage_permille: 0,
            commission_permille: 0,
            spoil_permille: 0,
            luxury_rate_raw: 0,
            initial_rate: 0,
            rates: &[],
            capacity: 2,
            margin_permille: 0,
        }
    }

    #[test]
    fn facility_bands_never_bid_above_the_cap_nor_for_more_than_the_lack() {
        use crate::agents::production::job::FacilityLack;
        let mut rng = fes_core::DetRandom::new(7);
        for _ in 0..500 {
            let count = rng.next_int(6) as usize;
            let mut lacks: Vec<FacilityLack> = (0..count)
                .map(|_| FacilityLack {
                    cell: 0,
                    units: i64::from(rng.next_int(300)),
                    cap: 100 * i64::from(rng.next_int(80)),
                })
                .collect();
            lacks.sort_by_key(|lack| std::cmp::Reverse(lack.cap));
            let start = i64::from(rng.next_int(200));
            let capacity = start + i64::from(rng.next_int(600));
            let storage = i128::from(rng.next_int(3)) * i128::from(Fx::ONE_RAW);
            let rate = rng.next_int(400);
            let margin = [0, 20, 80][rng.next_int(3) as usize];
            let bands = facility_bands(start, (capacity, storage, rate, margin), &lacks);
            let lacked: i64 = lacks.iter().map(|lack| lack.units).sum();
            let top = lacks.first().map_or(0, |lack| lack.cap);
            let mut end = start;
            for band in &bands {
                assert!(
                    band.price > 0 && band.price < top.max(1),
                    "bid within the cap"
                );
                assert!(band.end > end, "bands move forward");
                end = band.end;
            }
            assert!(
                end - start <= lacked,
                "no more units than the facilities lack"
            );
            assert!(end <= capacity.max(start), "within the shelf room");
            assert_bands_serve(&bands, &lacks, (start, capacity), (storage, rate, margin));
        }
    }

    /// Each band is below the cap of the lack it serves and ends where that lack is covered.
    fn assert_bands_serve(
        bands: &[WholesaleBand],
        lacks: &[crate::agents::production::job::FacilityLack],
        (mut served, capacity): (i64, i64),
        (storage, rate, permille): (i128, i32, i64),
    ) {
        let mut bands = bands.iter();
        for lack in lacks {
            let units = lack.units.min(capacity - served);
            if units <= 0 {
                break;
            }
            let margin = WholesaleMargin {
                revenue: TaxAmount::from_coins(lack.cap),
                operating_costs: TaxAmount::from_raw(storage),
                rate_permille: rate,
            };
            let most = lack.cap - lack_margin(lack.cap, permille);
            if marginal_bid(margin, most, 1, &[]) <= 0 {
                continue;
            }
            served += units;
            let band = bands.next().expect("a band per paying lack");
            assert!(band.price <= most && band.end == served);
        }
    }

    #[test]
    fn units_consigned_for_facilities_come_off_the_dealers_facility_bands() {
        let band = |end, price| WholesaleBand { end, price };
        let mut bids = WholesaleBids {
            dealer: 0,
            room: 0,
            bands: vec![band(10, 20), band(40, 9), band(60, 5)],
            filled: 0,
            facility_from: 10,
        };
        // Households' units are not the facilities'.
        assert_eq!(bids.facility_part(10), 0);
        assert_eq!(bids.facility_part(25), 15);
        bids.yield_facility(35);
        // 30 at 9 and 5 at 5 are gone: 15 units at 5 stay after the households' 10.
        assert_eq!(bids.proceeds(0, 100, 10_000), 10 * 20 + 15 * 5);
        bids.record_fill(12);
        assert_eq!(bids.facility_part(100), 100);
        bids.yield_facility(100);
        assert_eq!(bids.proceeds(0, 100, 10_000), 0);
        let mut rng = fes_core::DetRandom::new(3);
        for _ in 0..500 {
            let households = i64::from(rng.next_int(30));
            let lacked = i64::from(rng.next_int(200));
            let mut bids = WholesaleBids {
                dealer: 0,
                room: 0,
                bands: vec![band(households, 9), band(households + lacked, 4)],
                filled: 0,
                facility_from: households,
            };
            // Consigned units and units the dealer takes for the facilities stay within the lack.
            let consigned = i64::from(rng.next_int(250));
            bids.yield_facility(consigned);
            let fill = bids.quote_after(0, i64::MAX, i64::MAX);
            let first = fill.units;
            bids.record_fill(first);
            let second = bids.quote_after(0, i64::MAX, i64::MAX).units;
            let to_dealer = first + second - households;
            assert_eq!(to_dealer, (lacked - consigned).max(0));
        }
    }

    #[test]
    fn a_dealer_buys_no_last_unit_for_less_than_the_least_bid() {
        let bids = |price| WholesaleBids {
            dealer: 0,
            room: 0,
            bands: vec![WholesaleBand { end: 10, price }],
            filled: 0,
            facility_from: 10,
        };
        let short = |cash| {
            let fill = bids(1000).quote(10, cash);
            (fill.units, fill.price)
        };
        assert_eq!(short(1037), (1, 1000));
        assert_eq!(short(LEAST_LAST_BID), (1, LEAST_LAST_BID));
        assert_eq!(short(LEAST_LAST_BID - 1), (0, 0));
        assert_eq!(bids(1000).proceeds(0, 10, 1037), 1000);
        // A bid the dealer can pay is no last unit.
        assert_eq!(bids(40).proceeds(0, 10, 90), 80);
    }

    #[test]
    fn storage_lowers_the_bid_for_each_additional_week() {
        assert_eq!(queued_sale().schedule(0).proceeds(0, 2, 10_000), 1_800);
        let mut projection = queued_sale();
        projection.storage_permille = 100;
        let mut sale = projection.schedule(0);
        let first = sale.quote(2, 10_000);
        assert_eq!((first.units, first.price), (1, 899));
        sale.record_fill(first.units);
        let next = sale.quote(1, 10_000);
        assert_eq!((next.units, next.price), (1, 799));
    }

    #[test]
    fn the_dealer_expects_the_compound_loss() {
        let mut projection = queued_sale();
        projection.retail = RetailPrice::Anchor(1000);
        projection.spoil_permille = 250;
        let mut sale = projection.schedule(0);
        let first = sale.quote(2, 1000);
        assert_eq!((first.units, first.price), (1, 749));
        sale.record_fill(first.units);
        assert_eq!(sale.quote(1, 1000).price, 561);
    }
}

impl MarketStore {
    /// An all-zero store of this shape, every good in trade.
    pub fn new(market_count: usize, cell_count: usize, good_count: usize) -> Self {
        Self {
            market_cell_start: vec![0; market_count],
            market_cell_count: vec![0; market_count],
            cell_good: vec![0; cell_count],
            cell_specialty: vec![0; cell_count],
            good_base_price: vec![0; good_count],
            good_base_demand: vec![0; good_count],
            good_full_demand: vec![0; good_count],
            good_in_trade: vec![1; good_count],
            good_category: vec![0; good_count],
            good_weight: vec![0; good_count],
            good_size: vec![0; good_count],
            good_raw: vec![0; good_count],
            commission_permille: 0,
            storage_permille_per_week: 0,
            price: vec![0; cell_count],
            prev_price: vec![0; cell_count],
            stock: vec![0; cell_count],
            supply: vec![0; cell_count],
            demand: vec![0; cell_count],
            lots: LotBook::default(),
            output_start: None,
            commission_carry: BTreeMap::new(),
            storage: StorageBook::default(),
            deposited_owned: vec![0; cell_count],
            sold_owned: vec![0; cell_count],
            input_bid: vec![0; cell_count],
            consigned: vec![0; cell_count],
            consigned_owed: vec![0; cell_count],
            weekly_demand: vec![0; cell_count],
            cleared_demand: vec![0; cell_count],
            basis_log: basis_edits::BasisLog::default(),
        }
    }

    /// Takes over which goods are in trade; what does not change keeps its demand.
    pub(crate) fn apply_eras(&mut self, trade: &TradeState) {
        for good in 0..self.good_in_trade.len() {
            let open = trade.in_trade[GoodId(good as i32).base_index() as usize];
            if self.good_in_trade[good] != open {
                self.good_in_trade[good] = open;
                self.good_base_demand[good] = self.good_full_demand[good] * i32::from(open);
            }
        }
    }

    /// Whether the cell's good is not in trade: nobody asks for it and its price stands still.
    pub(crate) fn rests(&self, cell: usize) -> bool {
        self.good_in_trade[self.cell_good[cell] as usize] == 0
    }

    /// The end of a resting cell's week: what workshops looked for there in vain does not pile up
    /// until its good comes into trade.
    pub(crate) fn end_rest(&mut self, cell: usize) {
        self.input_bid[cell] = 0;
    }

    /// Forgets what was laid down and sold in the cells that rest, so that the first week of trade
    /// counts its own alone. For after the week's look at the doors, which reads the marks.
    pub(crate) fn clear_rest_marks(&mut self) {
        for cell in 0..self.cell_count() {
            if self.rests(cell) {
                self.deposited_owned[cell] = 0;
                self.sold_owned[cell] = 0;
            }
        }
    }

    /// Whether the cell holds units or was given some since its last clearing: for a cell that
    /// rests, since the last look at the doors.
    pub(crate) fn was_supplied(&self, cell: usize) -> bool {
        self.stock[cell] > 0 || self.shelf_units(cell) > 0 || self.deposited_owned[cell] > 0
    }

    /// What is asked of the good now, by the need the data give it. Goods made to order have one
    /// too, though no market sees it (`good_base_demand`).
    pub(crate) fn need_of(&self, good: &GoodDef) -> i32 {
        good.base_demand * i32::from(self.good_in_trade[good.id.0 as usize])
    }

    pub fn market_count(&self) -> usize {
        self.market_cell_start.len()
    }

    pub(crate) fn market_for_cell(&self, cell: usize) -> i32 {
        (self
            .market_cell_start
            .partition_point(|&start| start as usize <= cell)
            - 1) as i32
    }

    pub fn cell_count(&self) -> usize {
        self.cell_good.len()
    }

    /// The cell of `good` in `market`, by binary search over the market's sorted cells.
    pub fn try_find_cell(&self, market: usize, good: i32) -> Option<usize> {
        let start = self.market_cell_start[market] as usize;
        let end = start + self.market_cell_count[market] as usize;
        self.cell_good[start..end]
            .binary_search(&good)
            .ok()
            .map(|i| start + i)
    }

    /// The cells of the four grades of the base good `base` (grade zero's id) in `market`, by one
    /// search: the sorted cells of the grades sit side by side.
    pub fn grade_cells(&self, market: usize, base: i32) -> [Option<usize>; 4] {
        let start = self.market_cell_start[market] as usize;
        let end = start + self.market_cell_count[market] as usize;
        let goods = &self.cell_good[start..end];
        let mut out = [None; 4];
        let mut i = goods.partition_point(|&g| g < base);
        while i < goods.len() && goods[i] < base + 4 {
            out[(goods[i] - base) as usize] = Some(start + i);
            i += 1;
        }
        out
    }

    pub fn carries(&self, market: usize, good: i32) -> bool {
        self.try_find_cell(market, good).is_some()
    }

    /// Clamps to `0..=i32::MAX` (C# `ClampToNonNegativeInt`).
    pub fn clamp_to_non_negative_int(value: i64) -> i32 {
        value.clamp(0, i64::from(i32::MAX)) as i32
    }
}

impl Component for MarketStore {
    fn key(&self) -> &'static str {
        "economy.markets"
    }

    /// 12 adds agency custody, 13 the receipt tags of an open input window, 14 the queue of
    /// sovereign fills, 15 where the quarter of arrival begins.
    fn version(&self) -> i32 {
        15
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_i32s(w, &self.price);
        write_i32s(w, &self.prev_price);
        write_i32s(w, &self.stock);
        write_i32s(w, &self.supply);
        write_i32s(w, &self.demand);
        write_i32s(w, &self.input_bid);
        write_i64s(w, &self.consigned);
        write_i64s(w, &self.consigned_owed);
        write_i32s(w, &self.weekly_demand);
        write_i32s(w, &self.deposited_owned);
        write_i32s(w, &self.sold_owned);
        self.write_commissions(w);
        let version = self.version();
        self.storage.write(w, version);
        self.lots.write(w, version);
        self.lots.write_reservations(w);
        self.lots.write_pledges(w);
        self.lots.write_sovereign_fills(w);
        self.lots.write_quarter(w);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !(1..=15).contains(&version) {
            return Err(IoError::InvalidLength);
        }
        read_i32s(r, &mut self.price)?;
        read_i32s(r, &mut self.prev_price)?;
        read_i32s(r, &mut self.stock)?;
        read_i32s(r, &mut self.supply)?;
        read_i32s(r, &mut self.demand)?;
        read_i32s(r, &mut self.input_bid)?;
        // Saves before version 3 hold nothing on consignment.
        if version >= 3 {
            read_i64s(r, &mut self.consigned)?;
            read_i64s(r, &mut self.consigned_owed)?;
        } else {
            self.consigned.fill(0);
            self.consigned_owed.fill(0);
        }
        // Saves before version 4 know no demand history: nothing may be consigned until a step.
        if version >= 4 {
            read_i32s(r, &mut self.weekly_demand)?;
        } else {
            self.weekly_demand.fill(0);
        }
        if version >= 5 {
            read_i32s(r, &mut self.deposited_owned)?;
            read_i32s(r, &mut self.sold_owned)?;
            if self
                .deposited_owned
                .iter()
                .chain(&self.sold_owned)
                .any(|&n| n < 0)
            {
                return Err(IoError::InvalidLength);
            }
            self.commission_carry = if version >= 9 {
                self.read_commissions(r)?
            } else {
                BTreeMap::new()
            };
            self.storage = if version >= 10 {
                StorageBook::read(r, self, version)?
            } else {
                StorageBook::default()
            };
            self.lots = LotBook::read(r, self.cell_count(), version)?;
        } else {
            self.deposited_owned.fill(0);
            self.sold_owned.fill(0);
            self.lots = LotBook::default();
            self.commission_carry.clear();
            self.storage = StorageBook::default();
        }
        Ok(())
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        EditUndo::begin(self, region)
    }
}

/// Number of `ModifierTarget` values (C# `ModifierTargets.Count`).
pub const MODIFIER_TARGETS: usize = 3;

/// Event-modifier multipliers folded per market, category and target; derived each turn, not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketFlows {
    pub category_count: usize,
    /// Raw Q16 multipliers indexed `((market * category_count) + category) * MODIFIER_TARGETS + target`.
    pub multipliers: Vec<i64>,
}

impl MarketFlows {
    pub fn new(nodes: &NodeTable, category_count: usize) -> Self {
        let category_count = category_count.max(1);
        Self {
            category_count,
            multipliers: vec![Fx::ONE_RAW; nodes.count() * category_count * MODIFIER_TARGETS],
        }
    }

    pub fn multiplier_index(&self, market: usize, category: usize, target: usize) -> usize {
        (market * self.category_count + category) * MODIFIER_TARGETS + target
    }
}

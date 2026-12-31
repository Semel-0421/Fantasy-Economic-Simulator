//! Executable bids for the player's cargo. The tutorial's firm bid survives changes in demand.
use super::{local_continent, nodes, player, GoodsTraded, SellGoods};
use crate::agents::cargo::{CargoLot, CargoTable, PLAYER_CART};
use crate::agents::groups::{GroupTable, KIND_WHOLESALER};
use crate::agents::receipts::{
    record_receipt, ReceiptFill, ReceiptId, ReceiptRecorder, ReceiptStatus, Side, TradeReceipt,
};
use crate::commands::support::fail_code;
use crate::commands::{CommandResult, RejectCode};
use crate::context::{Services, SimContext};
use crate::economy::markets::{player_consign_room, ShelfView, WholesaleBids};
use crate::economy::settlement::settle_funded_purchase;
use crate::economy::{CurrencyState, MarketStore};
use crate::scenario::rules::{opening_bid, release_opening, OpeningBid, OpeningReserve};
use crate::schedule::TierSchedule;
use crate::stats::{transfer, Account, GoodsRecord, TransferKind};
use crate::world::WorldState;
use fes_core::WorldLevel;
use std::collections::BTreeMap;

pub(super) struct Bid {
    buyer: Account,
    continent: i32,
    units: i32,
    price: i32,
    premium: Option<(Account, i32)>,
}

fn sale_cost(lot: CargoLot) -> (i64, Option<(i32, i64)>) {
    let basis = lot
        .basis_currency
        .zip(lot.basis.and_then(|basis| basis.book_cost()));
    (i64::from(lot.units), basis)
}

impl Bid {
    fn contract(contract: OpeningBid, units: i32) -> Self {
        Self {
            buyer: contract.buyer,
            continent: contract.continent,
            units,
            price: contract.base_price,
            premium: Some((contract.sponsor, contract.floor - contract.base_price)),
        }
    }
    fn deliver(
        &self,
        ctx: &mut SimContext,
        (market, cell): (i32, usize),
        local: i32,
        (good, sold): (i32, &[CargoLot]),
    ) {
        let listed = if self.continent == local {
            self.units.min(player_consign_room(&ctx.world, cell))
        } else {
            0
        };
        if listed > 0 {
            let price = crate::economy::markets::InventoryBasis {
                book: i64::from(self.price) * i64::from(listed),
                group: None,
                tax: None,
            };
            let mut left = listed;
            let parts = sold.iter().map(|lot| {
                let units = lot.units.min(left);
                left -= units;
                (units, lot.mark)
            });
            let parts = parts.filter(|&(units, _)| units > 0);
            let lots = CargoLot::new(listed, Some(price)).by_seal(parts);
            let markets = ctx.world.get_mut::<MarketStore>();
            for lot in lots {
                assert!(markets.consign_cargo(cell, self.buyer, lot));
            }
        }
        if listed < self.units {
            assert!(
                self.premium.is_some(),
                "ordinary bid exceeded available lot room"
            );
            crate::scenario::store_opening_delivery(
                ctx,
                market,
                self.buyer,
                good,
                self.units - listed,
            );
        }
    }
}

/// Funded retail purchases left after the shelf's competing stock at this week's clearing.
pub(super) fn resale_room(ctx: &SimContext, shelf: &ShelfView, target: i32, cell: usize) -> i32 {
    crate::agents::demand_forecast::retail_queue_at(
        &ctx.world,
        shelf,
        &ctx.services,
        &ctx.schedule,
        target,
        cell,
        ctx.turn(),
    )
    .room
}

/// `resale_room` of the live market, for sales that are not the player's.
pub(crate) fn resale_room_at(
    world: &WorldState,
    services: &Services,
    schedule: &TierSchedule,
    target: i32,
    cell: usize,
) -> i32 {
    crate::agents::demand_forecast::retail_queue_at(
        world,
        &ShelfView::live(world.get()),
        services,
        schedule,
        target,
        cell,
        world.get::<crate::SimClock>().turn,
    )
    .room
}

impl SellGoods {
    fn market_offer(&self, ctx: &SimContext, cell: usize) -> i32 {
        crate::views::sell_offer(ctx, ctx.world.get::<MarketStore>().price[cell])
    }

    fn ordinary_bids(
        ctx: &SimContext,
        shelf: &ShelfView,
        local: i32,
        cell: usize,
        quantity: i32,
        contract: Option<OpeningBid>,
        bids: &mut Vec<Bid>,
    ) -> i32 {
        let mut ordinary = quantity;
        let node = player(ctx).node;
        let groups = ctx.world.get::<GroupTable>();
        let local_dealer = |g: usize| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == node;
        let fallback = contract.filter(|bid| {
            bid.continent == local
                && bid.buyer.node(&ctx.world) == nodes(ctx).ancestor_at(node, WorldLevel::Nation)
                && !(0..groups.count()).any(local_dealer)
        });
        for g in 0..groups.count() {
            if ordinary <= 0 {
                break;
            }
            let buyer = Account::Group(g as i32);
            if !local_dealer(g) && !fallback.is_some_and(|bid| bid.buyer == buyer) {
                continue;
            }
            ordinary -= Self::offer_from_dealer(ctx, shelf, cell, g, ordinary, bids);
        }
        quantity - ordinary
    }

    fn offer_from_dealer(
        ctx: &SimContext,
        shelf: &ShelfView,
        cell: usize,
        dealer: usize,
        quantity: i32,
        bids: &mut Vec<Bid>,
    ) -> i32 {
        let mut cash = ctx.world.get::<GroupTable>().cash[dealer];
        if cash <= 0 {
            return 0;
        }
        let target = (player(ctx).node, cell);
        let Some(mut schedule) = WholesaleBids::for_player(ctx, shelf, target, dealer as i32)
        else {
            return 0;
        };
        let offered = quantity.min(schedule.ready_room());
        let mut room = offered;
        while room > 0 && cash > 0 {
            let fill = schedule.quote(i64::from(room), cash);
            if fill.units <= 0 {
                break;
            }
            let units = fill.units as i32;
            bids.push(Bid {
                buyer: Account::Group(dealer as i32),
                continent: local_continent(ctx) as i32,
                units,
                price: fill.price as i32,
                premium: None,
            });
            schedule.record_fill(fill.units);
            cash -= fill.units * fill.price;
            room -= units;
        }
        offered - room
    }

    pub(super) fn bids(&self, ctx: &SimContext, cell: usize) -> Vec<Bid> {
        // Units bought in this turn's input window are cancelled, never resold (D2).
        let held = ctx
            .world
            .get::<CargoTable>()
            .untagged_quantity(PLAYER_CART, self.good);
        let mut wanted = self.quantity.min(held);
        let mut bids = Vec::new();
        let local = local_continent(ctx) as i32;
        let shelf = ShelfView::after_cancel(&ctx.world);
        let mut room = shelf.consign_room(cell);
        let offer = self.market_offer(ctx, cell);
        let contract = opening_bid(ctx, self.good);
        let contract_first = contract.is_some_and(|bid| {
            let rates = &ctx.world.get::<CurrencyState>().exchange_rate;
            // Compare values before a whole-coin conversion rounds away a profitable difference.
            i128::from(bid.floor) * i128::from(rates[bid.continent as usize].raw())
                >= i128::from(offer) * i128::from(rates[local as usize].raw())
        });
        let mut protected_here = 0;
        if let Some(bid) = contract.filter(|bid| contract_first && wanted.min(bid.quantity) > 0) {
            let units = wanted.min(bid.quantity);
            bids.push(Bid::contract(bid, units));
            wanted -= units;
            if bid.continent == local {
                protected_here = units.min(room);
                room -= protected_here;
            }
        }
        if wanted > 0 && room > 0 && offer > 0 {
            let available =
                resale_room(ctx, &shelf, player(ctx).node, cell).saturating_sub(protected_here);
            wanted -= Self::ordinary_bids(
                ctx,
                &shelf,
                local,
                cell,
                wanted.min(room).min(available),
                contract,
                &mut bids,
            );
        }
        if let Some(bid) = contract.filter(|_| !contract_first) {
            let units = bid.quantity.min(wanted);
            if units > 0 {
                bids.push(Bid::contract(bid, units));
            }
        }
        bids
    }

    /// What the whole order would sell for: (price, units), best price first. Bids of one price
    /// are summed, so the tiers do not show how many buyers there are or what each can pay.
    pub(crate) fn tiers(&self, ctx: &SimContext, cell: usize) -> Vec<(i32, i32)> {
        let mut tiers = BTreeMap::new();
        for bid in self.bids(ctx, cell) {
            let premium = bid.premium.map_or(0, |(_, premium)| premium);
            *tiers.entry(bid.price + premium).or_insert(0) += bid.units;
        }
        tiers.into_iter().rev().collect()
    }

    /// The refusal when `bids` is empty: no funded retail demand left after competing stock
    /// (`resale_room == 0` with shelf room and a dealer offer) is `NoDemand`, else `NoBidder`.
    /// With no bid at all no contract unit was protected, so the room is the plain one.
    pub(super) fn no_bid(&self, ctx: &SimContext, cell: usize) -> CommandResult {
        let text = "No funded buyer is bidding for this good here.";
        let shelf = ShelfView::after_cancel(&ctx.world);
        if shelf.consign_room(cell) > 0 && self.market_offer(ctx, cell) > 0 {
            let room = resale_room(ctx, &shelf, player(ctx).node, cell).max(0);
            if room == 0 {
                return fail_code(RejectCode::NoDemand, &[("room", 0)], text);
            }
        }
        fail_code(RejectCode::NoBidder, &[], text)
    }

    pub(super) fn settle(&self, ctx: &mut SimContext, cell: usize) {
        let bids = self.bids(ctx, cell);
        let market = player(ctx).node;
        let local = local_continent(ctx) as i32;
        let turn = ctx.turn();
        if bids.is_empty() {
            let price = self.market_offer(ctx, cell);
            ctx.events.publish(GoodsTraded {
                market,
                good: self.good,
                bought: false,
                requested: self.quantity,
                filled: 0,
                price,
                price_continent: None,
                turn,
            });
            return;
        }
        let recorder = ReceiptRecorder::start(ctx);
        if matches!(ctx.world.opening_reserve, Some(OpeningReserve::Bid(_))) {
            release_opening(ctx);
        }
        let mut fills = Vec::with_capacity(bids.len());
        for bid in bids {
            let seller = Account::Player(bid.continent);
            let cargo = ctx.world.get_mut::<CargoTable>();
            let sold = cargo.take_untagged(PLAYER_CART, self.good, bid.units);
            bid.deliver(ctx, (market, cell), local, (self.good, &sold));
            let qty = i64::from(bid.units);
            settle_funded_purchase(
                &mut ctx.world,
                GoodsRecord {
                    seller,
                    buyer: bid.buyer,
                    good: self.good,
                    qty,
                    value: qty * i64::from(bid.price),
                    turn,
                },
            );
            ctx.world
                .journal
                .note_player_sale_costs(sold.into_iter().map(sale_cost));
            let mut price = bid.price;
            if let Some((sponsor, premium)) = bid.premium {
                let value = qty * i64::from(premium);
                let paid = transfer(
                    &mut ctx.world,
                    sponsor,
                    seller,
                    value,
                    TransferKind::Subsidy,
                );
                assert_eq!(paid, value);
                price += premium;
            }
            fills.push(ReceiptFill {
                source: None,
                cell,
                units: bid.units,
                unit_price: price,
                currency: bid.continent,
            });
            ctx.events.publish(GoodsTraded {
                market,
                good: self.good,
                bought: false,
                requested: self.quantity,
                filled: bid.units,
                price,
                price_continent: (bid.continent != local).then_some(bid.continent),
                turn,
            });
        }
        self.record(ctx, recorder, fills, local);
    }

    /// Stores the settled sale's receipt: one fill per bid.
    fn record(
        &self,
        ctx: &mut SimContext,
        recorder: ReceiptRecorder,
        fills: Vec<ReceiptFill>,
        local: i32,
    ) {
        let receipt = TradeReceipt {
            id: ReceiptId(0),
            request: None,
            turn: ctx.turn(),
            market: player(ctx).node,
            good: self.good,
            side: Side::Sell,
            requested: self.quantity,
            filled: fills.iter().map(|f| f.units).sum(),
            legs: recorder.legs(ctx, local),
            fills,
            escrow: None,
            status: ReceiptStatus::Closed,
        };
        record_receipt(ctx, receipt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::PlayerState;
    use crate::economy::HouseholdCash;
    use crate::{Simulation, SimulationBuilder};
    use fes_core::{testing::flat_free_data_dir, QualityGrade};
    use fes_data::FileDataSource;

    fn dealer_market(cash: i64) -> (Simulation, SellGoods, usize, i32) {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut sim = SimulationBuilder::from_data(&source, 42)
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        let node = nodes(ctx).try_find("aur_n1_r1_c1").unwrap().0;
        let good = ctx
            .services
            .database
            .try_get_good("produce", QualityGrade::Mid)
            .unwrap()
            .0;
        ctx.world.get_mut::<PlayerState>().node = node;
        let groups = ctx.world.get_mut::<GroupTable>();
        for (g, &market) in groups.node.iter().enumerate() {
            if market == node && groups.kind[g] == KIND_WHOLESALER {
                groups.cash[g] = 0;
            }
        }
        let dealer = groups.add_wholesaler(node);
        groups.cash[dealer as usize] = cash;
        let house = ctx.world.household_account_node(node) as usize;
        ctx.world.get_mut::<HouseholdCash>().cash[house] = 50_000;
        ctx.world
            .get_mut::<CargoTable>()
            .change(PLAYER_CART, good, 1);
        let markets = ctx.world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(node as usize, good).unwrap();
        markets.good_base_demand[good as usize] = 100;
        crate::testing::eras::set_base_price(markets, good, 1_000);
        markets.price[cell] = 1_000;
        for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
        assert!(resale_room(ctx, &ShelfView::after_cancel(&ctx.world), node, cell) > 0);
        let sale = SellGoods { good, quantity: 1 };
        (sim, sale, cell, dealer)
    }

    fn posting_counts(sim: &Simulation) -> (usize, usize, usize) {
        let journal = &sim.world().journal;
        (
            journal.records().len(),
            journal.goods().len(),
            journal.accruals().len(),
        )
    }

    #[test]
    fn funded_dealer_lowers_its_bid_to_its_last_coin() {
        let (mut sim, sale, cell, dealer) = dealer_market(500);
        let ctx = sim.context_mut();
        let currency = local_continent(ctx);
        let seller_coins = player(ctx).coins[currency];
        let bids = sale.bids(ctx, cell);
        assert_eq!(
            bids.first().map(|bid| (bid.buyer, bid.units, bid.price)),
            Some((Account::Group(dealer), 1, 500))
        );
        sale.settle(ctx, cell);
        let debit = 500 - ctx.world.get::<GroupTable>().cash[dealer as usize];
        assert_eq!(
            (debit, player(ctx).coins[currency] - seller_coins),
            (500, 500)
        );
        assert_eq!(
            ctx.world
                .get::<CargoTable>()
                .quantity_of(PLAYER_CART, sale.good),
            0
        );
        assert_eq!(
            ctx.world
                .get::<MarketStore>()
                .owned_by(cell, Account::Group(dealer)),
            1
        );
    }

    #[test]
    fn rejected_wholesale_sale_leaves_title_and_postings_intact() {
        let (mut sim, sale, cell, _) = dealer_market(0);
        let before = sim.save();
        let postings = posting_counts(&sim);
        sale.settle(sim.context_mut(), cell);
        assert_eq!(sim.save(), before);
        assert_eq!(posting_counts(&sim), postings);
    }

    #[test]
    fn a_shelf_with_little_room_takes_one_seal_and_none_of_the_other() {
        use crate::economy::markets::LotMark;
        use crate::scenario::ScenarioRules;
        use crate::testing::names;

        let (mut sim, sale, cell, dealer) = dealer_market(500);
        let ctx = sim.context_mut();
        ctx.services.add(ScenarioRules::scenario()).unwrap();
        let (market, local) = (player(ctx).node, local_continent(ctx) as i32);
        let buyer = Account::Group(dealer);
        let markets = ctx.world.get_mut::<MarketStore>();
        let filler = markets.consign_room(cell) - 3;
        assert!(markets.consign_owned(cell, Account::Households(market), filler));
        let mark = |name| Some(LotMark { name, maker: 0 });
        let sold = [(3, mark(1)), (2, mark(2))];
        let bid = Bid {
            buyer,
            continent: local,
            units: 5,
            price: 10,
            premium: Some((buyer, 0)),
        };
        let lots = sold.map(|(units, mark)| CargoLot::new(units, None).sealed(mark));
        bid.deliver(ctx, (market, cell), local, (sale.good, &lots));

        let shelf = names::shelf(&ctx.world, cell).into_iter();
        let own: Vec<_> = shelf.filter(|&(owner, _)| owner == buyer).collect();
        assert_eq!(own, [(buyer, sold[0])]);
        let rules = ctx.services.get::<ScenarioRules>();
        let stored = rules.stored_delivery.as_ref().map(|rest| rest.units);
        assert_eq!(stored, Some(2), "the rest waits outside the shelf");
    }

    #[test]
    fn detailed_merchant_sells_at_the_precomputed_cash_limited_bid() {
        use crate::agents::cargo::merchant_holder;
        use crate::agents::facilities::MODE_AUTOMATED;
        use crate::agents::merchants::MerchantSystem;
        use crate::agents::{AgentTable, LodSystem};
        use crate::System;

        let (mut sim, sale, cell, dealer) = dealer_market(500);
        let ctx = sim.context_mut();
        let market = player(ctx).node;
        let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
        config.merchant_sell_to_households = false;
        config.merchant_weigh_sales = false;
        let merchants = ctx.world.get_mut::<AgentTable>();
        merchants.mode.fill(0);
        merchants.mode[0] = MODE_AUTOMATED;
        merchants.home[0] = market;
        merchants.node[0] = market;
        merchants.destination[0] = -1;
        ctx.world
            .get_mut::<CargoTable>()
            .change(merchant_holder(0), sale.good, 1);

        LodSystem.execute(ctx).unwrap();
        MerchantSystem::default().run_detailed(ctx);
        let sold = ctx.world.journal.goods().iter().find(|trade| {
            trade.seller == Account::Merchant(0) && trade.buyer == Account::Group(dealer)
        });
        assert_eq!(sold.map(|trade| (trade.qty, trade.value)), Some((1, 500)));
        assert_eq!(ctx.world.get::<GroupTable>().cash[dealer as usize], 0);
        assert_eq!(
            ctx.world
                .get::<MarketStore>()
                .owned_by(cell, Account::Group(dealer)),
            1
        );
        assert_eq!(
            ctx.world
                .get::<CargoTable>()
                .quantity_of(merchant_holder(0), sale.good),
            0
        );
    }

    #[test]
    fn mode_two_forecast_and_dealer_quote_are_read_only() {
        use crate::agents::intermediation::expected_profit::{
            expected_profit, freight_revenue, ExpectedProfit, FreightRisk, ProfitForecast,
        };
        use crate::agents::intermediation::tax::TaxAmount;
        use crate::agents::lod_system::{DefaultLodPolicy, LodPolicy};
        use fes_core::{Fx, SimDetail};

        let (mut sim, sale, cell, dealer) = dealer_market(500);
        let ctx = sim.context_mut();
        std::sync::Arc::make_mut(&mut ctx.services.database)
            .config
            .lod_mode = 2;
        let mut detail = vec![SimDetail::Detailed as u8; nodes(ctx).count()];
        DefaultLodPolicy.evaluate(ctx, &mut detail);
        assert!(detail
            .iter()
            .all(|&node| node == SimDetail::Aggregate as u8));
        let before = sim.save();
        let postings = posting_counts(&sim);
        let revenue = freight_revenue(
            80,
            FreightRisk::Aggregate {
                route_loss: Fx::from_permille(250),
            },
        );
        assert_eq!(revenue, TaxAmount::from_coins(60));
        let alternative = expected_profit(
            ProfitForecast {
                revenue: TaxAmount::from_coins(14),
                purchase_cost: TaxAmount::from_coins(5),
                ..ProfitForecast::default()
            },
            200,
            ExpectedProfit::ZERO,
        );
        assert!(
            expected_profit(
                ProfitForecast {
                    revenue,
                    purchase_cost: TaxAmount::from_coins(5),
                    operating_costs: TaxAmount::from_coins(45),
                    ..ProfitForecast::default()
                },
                200,
                alternative
            ) > ExpectedProfit::ZERO
        );
        let bids = sale.bids(sim.context(), cell);
        assert_eq!(
            bids.first().map(|bid| (bid.buyer, bid.units, bid.price)),
            Some((Account::Group(dealer), 1, 500))
        );
        assert_eq!(sim.save(), before);
        assert_eq!(posting_counts(&sim), postings);
    }
}

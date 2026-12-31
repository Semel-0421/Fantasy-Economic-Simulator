//! What the bank takes for an overdue loan of the player, and its margin sales (C#
//! `BankSystem.Seize`, `SellAssets`, `Settle` and the seizure helpers; DEC-037 to DEC-039, DEC-130).
use super::asset_prices::{
    facility_value, land_price, sell_land_for_player, sell_shares_above, sell_venture_shares_above,
    share_price, venture_price, PLAYER_HOLDER,
};
use super::balance_sheet::{margin_shortfall, nation_continent};
use super::bank_system::{Bank, CollateralKind, CollateralSeized};
use super::banks::{AuctionTable, BankState};
use super::cargo::{kept_at, warehouse_holder, CargoLot, CargoTable, PLAYER_CART};
use super::facilities::{FacilityTable, MODE_AUTOMATED, OWNER_BANK, OWNER_PLAYER};
use super::groups::GroupTable;
use super::land::LandState;
use super::player::PlayerState;
use super::private_banks::deposits::{pay_player, player_accounts, player_deposit_in, take_claim};
use super::production::lines::find_nearest_market;
use super::requests::settle::leave_board;
use super::securities::{ShareTable, VentureTable};
use super::ship::PlayerShip;
use super::trade_books::margin_permille;
use crate::economy::settlement::exchange::source_to_cover;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::{
    distribute_sale_proceeds, record_goods, set_facility_title, transfer, Account, GoodsRecord,
    TransferKind,
};
use fes_core::Fx;

use crate::economy::markets::dealer_offer;

pub(crate) struct DealerBid {
    pub buyer: Account,
    pub units: i32,
    pub price: i64,
}

/// Quote only a local dealer's own cash and the funded household demand behind its resale.
pub(crate) fn dealer_bid(
    world: &crate::world::WorldState,
    services: &crate::context::Services,
    schedule: &crate::schedule::TierSchedule,
    market: i32,
    cell: usize,
    quantity: i32,
) -> Option<DealerBid> {
    if quantity <= 0 {
        return None;
    }
    let markets = world.get::<MarketStore>();
    let groups = world.get::<GroupTable>();
    let rules = &services.database.config.dispositions;
    let (g, price) = (0..groups.count())
        .filter(|&g| groups.kind[g] == super::groups::KIND_WHOLESALER && groups.node[g] == market)
        .map(|g| (g, margin_permille(world, rules, g as i32)))
        .map(|(g, margin)| (g, dealer_offer(markets.price[cell], margin)))
        .find(|&(g, price)| price > 0 && groups.cash[g] >= i64::from(price))?;
    let max = i64::from(quantity.min(markets.consign_room(cell)))
        .min(groups.cash[g] / i64::from(price)) as i32;
    let units = max.min(crate::commands::trade::resale_room_at(
        world, services, schedule, market, cell,
    ));
    (units > 0).then_some(DealerBid {
        buyer: Account::Group(g as i32),
        units,
        price: i64::from(price),
    })
}

impl Bank<'_> {
    /// Deposits, warehouse cargo, the cart at a lender's branch, the ship, shares and land, then
    /// facilities, which go to auction.
    pub(crate) fn seize(&mut self, l: usize) {
        self.seize_deposits(l);
        self.seize_stored_cargo(l);
        self.seize_cart(l);
        self.seize_ship(l);
        self.sell_assets(l, false);
        self.seize_facilities(l);
    }

    fn publish_seized(&mut self, l: usize, kind: CollateralKind, facility: i32, value: i64) {
        let nation_node = self.lender_node(l);
        if !self.world.fraud.rows.is_empty() {
            let group = crate::commands::facility::player_company(self.world.get::<GroupTable>());
            crate::stats::statement_history::force_discovery(self.world, self.events, group);
        }
        self.events.publish(CollateralSeized {
            nation_node,
            kind,
            facility,
            value,
            turn: self.turn,
        });
    }

    /// Shares, venture shares, then land, to repay loan `l`: its whole balance after a default, or
    /// on a margin call what brings the debt back within the loan-to-value.
    pub(crate) fn sell_assets(&mut self, l: usize, margin: bool) {
        let continent = nation_continent(self.r, self.lender_nation(l));
        self.sell_shares(l, margin, continent);
        self.sell_venture_shares(l, margin, continent);
        self.sell_company_shares(l, margin, continent);
        self.sell_land(l, margin, continent);
    }

    fn sell_shares(&mut self, l: usize, margin: bool, continent: i32) {
        let rows = self.world.get::<ShareTable>().count();
        for row in (0..rows).rev() {
            let shares = self.world.get::<ShareTable>();
            if row >= shares.count() || shares.holder[row] != PLAYER_HOLDER {
                continue;
            }
            let f = shares.facility[row] as usize;
            let need = self.need(l, margin, continent);
            if need <= 0 {
                return;
            }
            let node = self.world.get::<FacilityTable>().node[f];
            let from = self.r.nodes.continent[node as usize];
            let price = share_price(self.world, self.r, f);
            let count = self.funded_units(need, from, continent, price, i32::MAX);
            if count == 0 {
                continue;
            }
            let minimum = self.to_cover(1, from, continent);
            let raised = sell_shares_above(
                self.world,
                self.offers,
                self.r,
                self.turn,
                f,
                count,
                minimum,
            )
            .coins();
            if raised > 0 {
                self.settle(l, CollateralKind::Shares, f as i32, from, raised, margin);
            }
        }
    }

    fn sell_venture_shares(&mut self, l: usize, margin: bool, continent: i32) {
        for v in 0..self.world.get::<VentureTable>().count() {
            let need = self.need(l, margin, continent);
            if need <= 0 {
                return;
            }
            let ventures = self.world.get::<VentureTable>();
            if ventures.player_shares[v] <= 0 {
                continue;
            }
            let from = ventures.continent[v];
            let price = venture_price(self.world, &self.r.db.config, v);
            let count = self.funded_units(need, from, continent, price, i32::MAX);
            if count == 0 {
                continue;
            }
            let minimum = self.to_cover(1, from, continent);
            let raised = sell_venture_shares_above(
                self.world,
                self.offers,
                self.r,
                self.turn,
                v,
                count,
                minimum,
            );
            if raised > 0 {
                self.settle(l, CollateralKind::Shares, -1, from, raised, margin);
            }
        }
    }

    fn sell_company_shares(&mut self, l: usize, margin: bool, continent: i32) {
        use super::companies::shares;
        let held: Vec<_> = shares::holdings(self.world, PLAYER_HOLDER).collect();
        for (group, n) in held {
            let need = self.need(l, margin, continent);
            if need <= 0 {
                return;
            }
            let Some(price) = shares::share_price(self.world, self.r, group) else {
                continue;
            };
            let from = nation_continent(self.r, shares::nation(self.world, group));
            let count = self.funded_units(
                need,
                from,
                continent,
                price,
                i32::try_from(n).unwrap_or(i32::MAX),
            );
            if count == 0 {
                continue;
            }
            let minimum = self.to_cover(1, from, continent);
            let seller = (PLAYER_HOLDER, Account::Player(from));
            let raised = shares::trade::sell(
                self.world,
                self.offers,
                (self.r, self.turn),
                group,
                seller,
                i64::from(count),
                minimum,
            );
            if raised > 0 {
                self.settle(l, CollateralKind::Shares, -1, from, raised, margin);
            }
        }
    }

    fn sell_land(&mut self, l: usize, margin: bool, continent: i32) {
        for n in 0..self.world.get::<LandState>().player_plots.len() {
            self.sell_plots(l, margin, continent, n);
        }
    }

    /// One plot at a time: each sold lowers the price of the next.
    fn sell_plots(&mut self, l: usize, margin: bool, continent: i32, n: usize) {
        while self.world.get::<LandState>().player_plots[n] > 0
            && self.need(l, margin, continent) > 0
        {
            let from = self.r.nodes.continent[n];
            let price = land_price(self.world, self.r.nodes, &self.r.db.config, n);
            if self.funded_units(self.need(l, margin, continent), from, continent, price, 1) == 0 {
                break;
            }
            let raised = sell_land_for_player(self.world, self.r.nodes, &self.r.db.config, n, 1);
            if raised <= 0 {
                break;
            }
            self.settle(l, CollateralKind::Land, -1, from, raised, margin);
        }
    }

    /// What is still to raise for loan `l`. Each coin a margin sale raises lowers the debt by a
    /// coin and what may be borrowed by the loan-to-value, so the shortfall takes more than itself.
    fn need(&self, l: usize, margin: bool, continent: i32) -> i64 {
        if !margin {
            return self.owed(l);
        }
        let shortfall = margin_shortfall(self.world, self.r, continent);
        if shortfall <= 0 {
            return 0;
        }
        let keep = (Fx::ONE_RAW - self.r.db.config.loan_to_value.raw()).max(1);
        self.owed(l)
            .min((shortfall * Fx::ONE_RAW + keep - 1) / keep)
    }

    /// The sale services the loan and returns any surplus to the player's account.
    fn settle(
        &mut self,
        l: usize,
        kind: CollateralKind,
        facility: i32,
        from: i32,
        amount: i64,
        margin: bool,
    ) {
        let nation = self.lender_nation(l);
        let owed = self.owed(l);
        let continent = nation_continent(self.r, nation);
        let amount = amount.min(self.exchange_capacity(from, continent));
        let value = self.repay_across(l, Account::Player(from), from, amount);
        let surplus = (value - owed).max(0);
        let wallet = self.lender(l).capital_account();
        if margin {
            pay_player(self.world, nation, wallet, surplus, TransferKind::Transfer);
        } else {
            transfer(
                self.world,
                wallet,
                Account::Player(nation_continent(self.r, nation)),
                surplus,
                TransferKind::Transfer,
            );
        }
        self.publish_seized(l, kind, facility, value);
    }

    /// Pays the lender from the sale proceeds, with a separate leg for each currency.
    fn repay_across(&mut self, l: usize, payer: Account, from: i32, amount: i64) -> i64 {
        let continent = nation_continent(self.r, self.lender_nation(l));
        let reserve = self.lender(l).capital_account();
        let value = if from != continent {
            let value = self.convert(amount, from, continent);
            if self.world.get::<BankState>().international_reserve[continent as usize] < value
                || value <= 0
            {
                return 0;
            }
            let first = self.world.journal.records().len();
            let paid = transfer(
                self.world,
                payer,
                Account::InternationalReserve(from),
                amount,
                TransferKind::Seizure,
            );
            let value = self.convert(paid, from, continent);
            let received = transfer(
                self.world,
                Account::InternationalReserve(continent),
                reserve,
                value,
                TransferKind::Seizure,
            );
            self.world.journal.link_foreign(from, continent, first);
            received
        } else {
            transfer(self.world, payer, reserve, amount, TransferKind::Seizure)
        };
        self.reduce_loan_balance(l, value.min(self.owed(l)));
        value
    }

    fn seize_deposits(&mut self, l: usize) {
        let continent = nation_continent(self.r, self.lender_nation(l));
        let nations = self.r.banks.nation_count(self.r.nodes);
        let accounts: Vec<(i32, Account)> = (0..nations)
            .flat_map(|n| player_accounts(self.world, n).map(|account| (n, account)))
            .collect();
        for (n, account) in accounts {
            if self.owed(l) <= 0 {
                break;
            }
            let from = nation_continent(self.r, n);
            let cover = self.to_cover(self.owed(l), from, continent);
            let take = player_deposit_in(self.world, account)
                .min(cover)
                .min(self.exchange_capacity(from, continent));
            if take <= 0 || self.convert(take, from, continent) <= 0 {
                continue;
            }
            take_claim(self.world, account, take);
            let owed = self.owed(l);
            let value = self.repay_across(l, account, from, take);
            if value > owed {
                let (nation, wallet) = (self.lender_nation(l), self.lender(l).capital_account());
                let surplus = value - owed;
                pay_player(self.world, nation, wallet, surplus, TransferKind::Transfer);
            }
            self.publish_seized(l, CollateralKind::Deposit, -1, value);
        }
    }

    fn seize_stored_cargo(&mut self, l: usize) {
        for f in 0..self.world.get::<FacilityTable>().count() {
            if self.owed(l) <= 0 {
                break;
            }
            let facilities = self.world.get::<FacilityTable>();
            if facilities.owner[f] != OWNER_PLAYER {
                continue;
            }
            let node = facilities.node[f];
            let value = self.sell_cargo(l, warehouse_holder(f as i32), node);
            if value > 0 {
                self.publish_seized(l, CollateralKind::WarehouseCargo, f as i32, value);
            }
        }
        let cargo = self.world.get::<CargoTable>().probed(self.world.probe());
        for holder in cargo.collect_holders() {
            if self.owed(l) <= 0 {
                break;
            }
            let Some(place) = kept_at(holder) else {
                continue;
            };
            let value = self.sell_cargo(l, holder, place);
            if value > 0 {
                self.publish_seized(l, CollateralKind::WarehouseCargo, -1, value);
            }
        }
    }

    /// A moving cart is taken when the player is next at one of the lender's branches.
    fn seize_cart(&mut self, l: usize) {
        let player = self.world.get::<PlayerState>();
        let node = player.node;
        if self.owed(l) <= 0
            || player.is_travelling()
            || self.r.banks.branch_nation(self.r.nodes, node) != self.lender_nation(l)
        {
            return;
        }
        let value = self.sell_cargo(l, PLAYER_CART, node);
        if value > 0 {
            self.publish_seized(l, CollateralKind::CartCargo, -1, value);
        }
    }

    /// The creditor holds the ship until an actual buyer pays at its dock.
    fn seize_ship(&mut self, l: usize) {
        if self.owed(l) <= 0 || !self.world.get::<PlayerShip>().owned {
            return;
        }
        let lender = self.lender(l).0;
        let ship = self.world.get_mut::<PlayerShip>();
        let held = super::banks::SeizedShip {
            lender,
            dock: ship.docked_at,
            bought_continent: ship.bought_continent,
            attached: true,
        };
        ship.owned = false;
        self.world.get_mut::<BankState>().seized_ships.push(held);
        self.publish_seized(l, CollateralKind::Ship, -1, 0);
    }

    fn seize_facilities(&mut self, l: usize) {
        let config = &self.r.db.config;
        let lender = self.lender(l).0;
        let continent = nation_continent(self.r, self.lender_nation(l));
        for f in 0..self.world.get::<FacilityTable>().count() {
            if self.owed(l) - self.pending_auctions(lender, continent) <= 0 {
                break;
            }
            if self.world.get::<FacilityTable>().owner[f] != OWNER_PLAYER {
                continue;
            }
            leave_board(self.world, self.events, self.turn, f);
            let facilities = self.world.get_mut::<FacilityTable>();
            let reserve = config
                .auction_reserve_share
                .mul_int(facility_value(self.r.db, facilities, f));
            facilities.mode[f] = MODE_AUTOMATED;
            let from = self.r.nodes.continent[facilities.node[f] as usize];
            let group = facilities.group[f];
            set_facility_title(self.world, f, OWNER_BANK, group);
            let auctions = self.world.get_mut::<AuctionTable>();
            auctions.facility.push(f as i32);
            auctions.lender.push(lender);
            auctions.closes_turn.push(self.turn + config.auction_weeks);
            auctions.reserve_price.push(reserve);
            auctions.player_bid.push(0);
            auctions.for_player_loan.push(1);
            let value = self.convert(reserve, from, continent);
            self.publish_seized(l, CollateralKind::Facility, f as i32, value);
        }
    }

    pub(super) fn pending_auctions(&self, lender: i32, continent: i32) -> i64 {
        let auctions = self.world.get::<AuctionTable>();
        let facilities = self.world.get::<FacilityTable>();
        (0..auctions.count())
            .filter(|&a| auctions.lender[a] == lender && auctions.for_player_loan[a] == 1)
            .map(|a| {
                let node = facilities.node[auctions.facility[a] as usize];
                let from = self.r.nodes.continent[node as usize];
                let reserve = auctions.reserve_at(a, &self.r.db.config, self.turn);
                self.convert(reserve, from, continent)
            })
            .sum()
    }

    /// Smallest source amount rounding to at least the target under CurrencyState::convert.
    fn to_cover(&self, owed: i64, from: i32, to: i32) -> i64 {
        if from == to {
            return owed;
        }
        let rate = self
            .world
            .get::<CurrencyState>()
            .rate(from as usize, to as usize);
        source_to_cover(owed, rate)
    }

    /// Largest source amount whose rounded destination leg has cash to settle.
    fn exchange_capacity(&self, from: i32, to: i32) -> i64 {
        if from == to {
            return i64::MAX;
        }
        let cash = self.world.get::<BankState>().international_reserve[to as usize];
        if cash <= 0 {
            return 0;
        }
        self.to_cover(cash.saturating_add(1), from, to)
            .saturating_sub(1)
    }

    /// Fund only whole units. The last unit may leave the owner surplus once the debt is covered.
    fn funded_units(&self, owed: i64, from: i32, to: i32, price: i64, available: i32) -> i32 {
        let needed = self.to_cover(owed, from, to);
        let capacity = self.exchange_capacity(from, to);
        let units = if needed <= capacity {
            1 + (needed - 1) / price
        } else {
            capacity / price
        };
        let units = units.min(i64::from(available)) as i32;
        if i64::from(units).saturating_mul(price) < self.to_cover(1, from, to) {
            0
        } else {
            units
        }
    }

    pub(super) fn cargo_bid(
        &self,
        node: i32,
        good: i32,
        quantity: i32,
    ) -> Option<(usize, DealerBid)> {
        let (market, cell) =
            find_nearest_market(self.r.nodes, self.world.get::<MarketStore>(), node, good)?;
        if market as i32 != node {
            return None;
        }
        let bid = dealer_bid(
            self.world,
            self.services,
            self.schedule,
            node,
            cell,
            quantity,
        )?;
        Some((cell, bid))
    }

    /// Sells a holder's goods at the market nearest to `node` until the loan is covered.
    fn sell_cargo(&mut self, l: usize, holder: i32, node: i32) -> i64 {
        let continent = nation_continent(self.r, self.lender_nation(l));
        let here = self.r.nodes.continent[node as usize];
        let board = self.world.get::<super::RequestBoard>();
        let committed = (holder == PLAYER_CART)
            .then(|| board.lot_of(super::requests::player::PLAYER_GROUP))
            .flatten()
            .map(|lot| (board.requests()[lot.request].good, lot.units));
        let mut total = 0;
        let cargo = self.world.get::<CargoTable>().probed(self.world.probe());
        for (good, quantity) in cargo.collect_owned(holder) {
            let reserved = committed
                .filter(|(pledged, _)| *pledged == good)
                .map_or(0, |(_, units)| units);
            let quantity = (i64::from(quantity) - reserved).max(0) as i32;
            if self.owed(l) <= 0 {
                break;
            }
            let Some((cell, mut bid)) = self.cargo_bid(node, good, quantity) else {
                continue;
            };
            let needed = self.to_cover(self.owed(l), here, continent);
            bid.units = self.funded_units(self.owed(l), here, continent, bid.price, bid.units);
            if bid.units == 0 {
                continue;
            }
            total += self.sell_lot(l, (holder, good), (cell, bid), (here, continent), needed);
        }
        total
    }

    /// Sells one lot of a holder's cargo to the dealer bid and applies the proceeds to the loan;
    /// returns what the loan recovered.
    fn sell_lot(
        &mut self,
        l: usize,
        (holder, good): (i32, i32),
        (cell, bid): (usize, DealerBid),
        (here, continent): (i32, i32),
        needed: i64,
    ) -> i64 {
        let gross = i64::from(bid.units) * bid.price;
        let applied = gross.min(needed);
        let value = self.convert(applied, here, continent);
        let reserve = self.lender(l).capital_account();
        let recipient = if here == continent {
            reserve
        } else {
            Account::InternationalReserve(here)
        };
        let first = self.world.journal.records().len();
        let sold = self
            .world
            .get_mut::<CargoTable>()
            .take_with_basis(holder, good, bid.units);
        let price = crate::economy::markets::InventoryBasis {
            book: gross,
            group: None,
            tax: None,
        };
        let bought = CargoLot::new(bid.units, Some(price));
        for lot in bought.by_seal(sold.iter().map(|lot| (lot.units, lot.mark))) {
            let markets = self.world.get_mut::<MarketStore>();
            assert!(markets.consign_cargo(cell, bid.buyer, lot));
        }
        let sale = GoodsRecord {
            seller: Account::Player(here),
            buyer: bid.buyer,
            good,
            qty: i64::from(bid.units),
            value: gross,
            turn: self.turn,
        };
        distribute_sale_proceeds(
            self.world,
            sale,
            &[(recipient, applied, TransferKind::CollateralSeizure)],
            None,
        );
        record_goods(self.world, sale);
        self.world
            .journal
            .note_player_sale_costs(sold.into_iter().map(|lot| {
                let basis = lot
                    .basis_currency
                    .zip(lot.basis.and_then(|basis| basis.book_cost()));
                (i64::from(lot.units), basis)
            }));
        if here != continent {
            let received = transfer(
                self.world,
                Account::InternationalReserve(continent),
                reserve,
                value,
                TransferKind::CollateralSeizure,
            );
            assert_eq!(received, value);
            self.world.journal.link_foreign(here, continent, first + 1);
        }
        let recovered = value.min(self.owed(l));
        self.reduce_loan_balance(l, recovered);
        transfer(
            self.world,
            reserve,
            Account::Player(continent),
            value - recovered,
            TransferKind::Transfer,
        );
        recovered
    }
}

//! Executable bids for the player's cargo. The tutorial's firm bid survives changes in demand.
use super::{local_continent, nodes, player, GoodsTraded, SellGoods};
use crate::agents::cargo::{CargoTable, PLAYER_CART};
use crate::agents::groups::{GroupTable, KIND_WHOLESALER};
use crate::context::{Services, SimContext};
use crate::economy::markets::dealer_offer;
use crate::economy::pricing::demand::{cell_base, weekly, DemandParams};
use crate::economy::pricing::luxury_share;
use crate::economy::settlement::settle_funded_purchase;
use crate::economy::{CurrencyState, HouseholdCash, HouseholdState, MarketFlows, MarketStore};
use crate::scenario::rules::{opening_bid, release_opening, OpeningBid};
use crate::schedule::TierSchedule;
use crate::stats::{transfer, Account, GoodsRecord, TransferKind};
use crate::world::{NodeTable, RoadDistances, WorldState};
use fes_core::{Fx, WorldLevel};
use std::collections::BTreeMap;

pub(super) struct Bid {
    buyer: Account,
    continent: i32,
    units: i32,
    price: i32,
    premium: Option<(Account, i32)>,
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
    fn deliver(&self, ctx: &mut SimContext, market: i32, cell: usize, local: i32, good: i32) {
        let listed = if self.continent == local {
            self.units
                .min(ctx.world.get::<MarketStore>().consign_room(cell))
        } else {
            0
        };
        if listed > 0 {
            assert!(ctx.world.get_mut::<MarketStore>().consign_owned_with_basis(
                cell,
                self.buyer,
                listed,
                crate::economy::markets::InventoryBasis {
                    book: i64::from(self.price) * i64::from(listed),
                    group: None,
                },
            ));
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

/// This week's consumption of household-owned title and remaining market order, in units.
fn weekly_order(
    world: &WorldState,
    services: &Services,
    node: usize,
    cell: usize,
    buyer: Account,
) -> (i64, i64) {
    let markets = world.get::<MarketStore>();
    let cash = world.get::<HouseholdCash>();
    let price = markets.price[cell];
    let config = &services.database.config;
    let level = usize::from(services.get::<NodeTable>().level[node]);
    let good = markets.cell_good[cell] as usize;
    let population = world.get::<HouseholdState>();
    let index = world.get::<CurrencyState>().price_index
        [services.get::<NodeTable>().continent[node] as usize]
        .raw();
    let modifiers = services.get::<MarketFlows>();
    let category = markets.good_category[good] as usize;
    let demand_mul = modifiers.multipliers[modifiers.multiplier_index(node, category, 1)];
    let value_mul = modifiers.multipliers[modifiers.multiplier_index(node, category, 2)];
    let mut value = Fx::from_raw(value_mul) * Fx::from_raw(index);
    if markets.cell_specialty[cell] != 0 {
        value = value * config.specialty_price_multiplier;
    }
    let (base, anchor) = cell_base(
        markets.good_base_demand[good],
        markets.good_base_price[good],
        config.level_demand_weight[level].raw(),
        demand_mul,
        value.raw(),
    );
    let weekly_income = Fx::mul_int_raw(
        population.population[node],
        population.income_per_head[node],
    );
    let wealth = cash.luxury_wealth_mul(
        node,
        weekly_income,
        config.luxury_wealth_per_year.raw(),
        config.luxury_wealth_cap.raw(),
    );
    let wish = weekly(
        &DemandParams::from_config(config),
        base,
        price,
        anchor,
        luxury_share(config, &services.database.goods[good]).raw(),
        population.necessity_weight(node, level, config).raw(),
        (population.luxury_weight(node, level, config) * Fx::from_raw(wealth)).raw(),
    );
    let home = i64::from(cash.home_grown[cell]).min(wish.met).max(0);
    let owned = i64::from(markets.owned_by(cell, buyer))
        .min(wish.units - home)
        .max(0);
    let necessity = (wish.met - home - owned).max(0);
    let luxury = (wish.units - home - owned - necessity).max(0);
    let funded = Fx::mul_int_raw(
        necessity,
        cash.necessity_budget_factor(
            node,
            config.household_budget_weeks,
            config.household_alms_share.raw(),
        ),
    ) + Fx::mul_int_raw(
        luxury,
        cash.luxury_budget_factor(node, config.household_budget_weeks),
    );
    let due = funded.saturating_add(i64::from(cash.pending_units[cell]));
    (
        owned,
        i64::from(MarketStore::clamp_to_non_negative_int(due)),
    )
}

fn allocate_shelf(
    shelf: &mut [crate::economy::markets::LotFill],
    buyer: Account,
    funded: i64,
    owned: i64,
) -> i64 {
    let mut left = funded;
    let mut home = owned;
    for lot in shelf {
        let available = if lot.owner == buyer {
            &mut home
        } else {
            &mut left
        };
        let units = (*available).min(i64::from(lot.units));
        *available -= units;
        lot.units -= units as i32;
    }
    left
}

/// Allocate only this good's shelves and household wallets; each unit and coin can be used once.
pub(crate) fn resale_room(ctx: &SimContext, target: i32, cell: usize) -> i32 {
    resale_room_at(&ctx.world, &ctx.services, &ctx.schedule, target, cell)
}

pub(crate) fn resale_room_at(
    world: &WorldState,
    services: &Services,
    schedule: &TierSchedule,
    target: i32,
    cell: usize,
) -> i32 {
    let markets = world.get::<MarketStore>();
    let households = world.get::<HouseholdCash>();
    let nodes = services.get::<NodeTable>();
    let is_due = |level| schedule.is_due(level, world.get::<crate::SimClock>().turn);
    if !is_due(nodes.level_of(target)) {
        return 0;
    }
    let currency = nodes.continent[target as usize];
    let roads = services.get::<RoadDistances>();
    let good = markets.cell_good[cell];
    let mut descendants = Vec::new();
    nodes.collect_subtree(target, &mut descendants);
    // Villages may report directly to a region. Pricing serves all origins in node order.
    descendants.sort_unstable();
    let mut shelves = BTreeMap::new();
    let mut wallets = BTreeMap::new();
    let mut shorts = Vec::new();
    let mut room = 0;
    // Mirror pricing's own-market pass before routing shortfalls to due, reachable ancestors.
    let mut serve = |at: usize, payer: i32, want: i64, owned: i64| {
        let price = i64::from(markets.price[at]);
        if price <= 0 {
            return want;
        }
        let buyer = Account::Households(payer);
        let shelf = shelves.entry(at).or_insert_with(|| {
            markets.quote_owned_where(at, Account::Genesis, i32::MAX, |owner| {
                nodes.continent[owner.node(world) as usize] == currency
            })
        });
        let wallet = wallets
            .entry(payer)
            .or_insert(households.cash[payer as usize].max(0));
        let funded = want.min(*wallet / price);
        let mut left = allocate_shelf(shelf, buyer, funded, owned);
        if at == cell {
            room += left; // New dealer stock sells behind the competing stock.
            left = 0;
        }
        let taken = funded - left;
        *wallet -= price * taken;
        want - taken
    };
    for node in descendants {
        if node != target && (!is_due(nodes.level_of(node)) || roads.cost(node, target).is_none()) {
            continue;
        }
        let Some(own) = markets.try_find_cell(node as usize, good) else {
            continue;
        };
        let payer = world.household_account_node(node);
        let (owned, order) = weekly_order(
            world,
            services,
            node as usize,
            own,
            Account::Households(payer),
        );
        let short = serve(own, payer, order, owned);
        if short > 0 && node != target {
            shorts.push((node, payer, short));
        }
    }
    for (node, payer, mut short) in shorts {
        let mut ancestor = nodes.parent[node as usize];
        while short > 0 {
            let at = if is_due(nodes.level_of(ancestor)) && roads.cost(node, ancestor).is_some() {
                markets.try_find_cell(ancestor as usize, good)
            } else {
                None
            };
            if let Some(at) = at {
                short = serve(at, payer, short, 0);
            }
            if ancestor == target {
                break;
            }
            ancestor = nodes.parent[ancestor as usize];
        }
    }
    MarketStore::clamp_to_non_negative_int(room)
}

impl SellGoods {
    fn market_offer(&self, ctx: &SimContext, cell: usize) -> i32 {
        dealer_offer(ctx.world.get::<MarketStore>().price[cell])
    }

    fn ordinary_bids(
        ctx: &SimContext,
        local: i32,
        offer: i32,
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
            let units = i64::from(ordinary).min(groups.cash[g].max(0) / i64::from(offer)) as i32;
            if units > 0 {
                bids.push(Bid {
                    buyer,
                    continent: local,
                    units,
                    price: offer,
                    premium: None,
                });
                ordinary -= units;
            }
        }
        quantity - ordinary
    }

    pub(super) fn bids(&self, ctx: &SimContext, cell: usize) -> Vec<Bid> {
        let held = ctx
            .world
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, self.good);
        let mut wanted = self.quantity.min(held);
        let mut bids = Vec::new();
        let local = local_continent(ctx) as i32;
        let markets = ctx.world.get::<MarketStore>();
        let mut room = markets.consign_room(cell);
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
            let available = resale_room(ctx, player(ctx).node, cell).saturating_sub(protected_here);
            wanted -= Self::ordinary_bids(
                ctx,
                local,
                offer,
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
        release_opening(ctx);
        for bid in bids {
            let seller = Account::Player(bid.continent);
            bid.deliver(ctx, market, cell, local, self.good);
            let sold = ctx.world.get_mut::<CargoTable>().take_with_basis(
                PLAYER_CART,
                self.good,
                bid.units,
            );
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
                .note_player_sale_costs(sold.into_iter().map(|lot| {
                    let basis = lot
                        .basis_currency
                        .zip(lot.basis)
                        .map(|(currency, basis)| (currency, basis.book));
                    (i64::from(lot.units), basis)
                }));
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
    }
}

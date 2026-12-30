//! What a load of sealed goods owes when it leaves the region of their name (PN6): the maker's part
//! of the shelf price they were bought at, for each unit that is not on an order.
use super::law::NameLaw;
use crate::agents::cargo::{CargoLot, CargoTable, PLAYER_CART};
use crate::agents::production::lines::find_nearest_market;
use crate::agents::requests::RequestBoard;
use crate::context::Services;
use crate::economy::{CurrencyState, MarketStore};
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use std::collections::BTreeMap;

/// Coins for the workshop that sealed the goods, or for its guild once it is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MakersPart {
    /// The workshop, -1 when it is gone.
    pub maker: i32,
    pub guild: i32,
    pub coins: i64,
}

impl MakersPart {
    pub(crate) fn payee(&self) -> Account {
        if self.maker < 0 {
            Account::Group(self.guild)
        } else {
            Account::Facility(self.maker)
        }
    }
}

/// A load that goes from one place to another.
pub(crate) struct Departure<'a> {
    law: &'a NameLaw,
    way: (i32, i32),
    /// The good and the units its carrier has promised on the board.
    on_order: (i32, i64),
    due: BTreeMap<(Account, Account), MakersPart>,
}

impl<'a> Departure<'a> {
    pub fn new(law: &'a NameLaw, way: (i32, i32), board: &RequestBoard, carrier: i32) -> Self {
        let lot = board.lot_of(carrier);
        let order = lot.and_then(|lot| Some((board.get(lot.request)?.good, lot.units)));
        Self {
            law,
            way,
            on_order: order.unwrap_or((-1, 0)),
            due: BTreeMap::new(),
        }
    }

    /// Counts a lot bought for `worth`. The goods on an order are the first of its carrier's own.
    pub fn add(&mut self, (good, lot): (i32, &CargoLot), payer: Account, worth: i64) {
        let units = i64::from(lot.units);
        let is_ordered = self.on_order.0 == good && lot.title.is_none() && !lot.on_order;
        let ordered = if is_ordered {
            self.on_order.1.min(units)
        } else {
            0
        };
        self.on_order.1 -= ordered;
        let worth = i128::from(worth) * i128::from(units - ordered) / i128::from(units.max(1));
        let part = self
            .law
            .makers_part(lot.mark, payer, worth as i64, self.way);
        if let Some(part) = part {
            let due = self
                .due
                .entry((payer, part.payee()))
                .or_insert(MakersPart { coins: 0, ..part });
            due.coins += part.coins;
        }
    }

    /// By who pays and who gets it.
    pub fn due(self) -> BTreeMap<(Account, Account), MakersPart> {
        self.due
    }
}

/// The player's cart when goods with a seal are in it.
pub(crate) struct SealedCart<'a> {
    world: &'a WorldState,
    services: &'a Services,
    law: NameLaw,
    lots: Vec<(i32, CargoLot)>,
}

impl<'a> SealedCart<'a> {
    pub fn of(world: &'a WorldState, services: &'a Services) -> Option<Self> {
        let cart = world.get::<CargoTable>().basis_lots();
        let cart = cart.filter(|&(holder, ..)| holder == PLAYER_CART);
        let lots: Vec<_> = cart.map(|(_, good, lot)| (good, lot)).collect();
        let sealed = lots.iter().any(|(_, lot)| lot.mark.is_some());
        sealed.then(|| Self {
            world,
            services,
            law: NameLaw::read(world, services),
            lots,
        })
    }

    /// What the cart owes on the way from one place to another, in coins of `currency`.
    pub fn leaves(&self, way: (i32, i32), currency: i32) -> Vec<MakersPart> {
        let board = self.world.get::<RequestBoard>();
        let player = crate::agents::requests::player::PLAYER_GROUP;
        let mut load = Departure::new(&self.law, way, board, player);
        for (good, lot) in &self.lots {
            let worth = self.worth((*good, lot), way.0, currency);
            load.add((*good, lot), Account::Player(currency), worth);
        }
        load.due().into_values().collect()
    }

    /// What the lot was bought for; without a record, what it costs at the place left.
    fn worth(&self, (good, lot): (i32, &CargoLot), from: i32, currency: i32) -> i64 {
        let nodes = self.services.get::<NodeTable>();
        let coin = nodes.continent[from as usize];
        let book = lot.basis.and_then(|basis| basis.book_cost());
        let (cost, coin) = match book {
            Some(book) => (book, lot.basis_currency.unwrap_or(coin)),
            None => {
                let markets = self.world.get::<MarketStore>();
                let cell = find_nearest_market(nodes, markets, from, good);
                let price = cell.map_or(0, |(_, cell)| i64::from(markets.price[cell]));
                (i64::from(lot.units) * price, coin)
            }
        };
        let currencies = self.world.get::<CurrencyState>();
        currencies.convert(cost, coin as usize, currency as usize)
    }
}

//! Native free-mode trades. Only the session owner commits or rolls back a turn.
use fes_data::{EraSpan, InMemoryDataSource};
use fes_sim::{
    SimEventRecord, Simulation, SimulationBuilder,
    agents::eras::is_known,
    commands::{
        Command,
        trade::{BuyGoods, SellGoods},
    },
    economy::MarketStore,
    preview::position,
    views::{self, CargoView, PurseView},
    world::NodeTable,
};
use serde_json::{Value, json};

macro_rules! embed {
    ($folder:literal, $($file:literal),+) => {{
        let mut data = InMemoryDataSource::new();
        $(data.add($file, include_str!(concat!("../../../../data/", $folder, "/", $file)));)+
        data
    }};
}
macro_rules! data_set {
    ($folder:literal) => {
        embed!(
            $folder,
            "buildings.csv",
            "config.csv",
            "eras.csv",
            "events.csv",
            "facilities.csv",
            "food_groups.csv",
            "goods.csv",
            "harvest.csv",
            "history_events.csv",
            "map_nodes.csv",
            "map_routes.csv",
            "map_tiles.csv",
            "market_profiles.csv",
            "recipes.csv",
            "research.csv",
            "specialties.csv"
        )
    };
}
#[cfg(not(test))]
fn definitions() -> InMemoryDataSource {
    data_set!("free")
}
#[cfg(test)]
fn definitions() -> InMemoryDataSource {
    let mut data = data_set!("free");
    crate::bridge_tests::rules(&mut data);
    data
}
pub(crate) fn scenario_definitions() -> InMemoryDataSource {
    data_set!("fullscale")
}

/// The last era a free game holds; a scenario holds the first alone.
pub(crate) const FREE_LAST: u8 = 4;

fn free_data(large: bool) -> InMemoryDataSource {
    if large {
        scenario_definitions()
    } else {
        definitions()
    }
}

/// A new free game that starts in era `start`.
fn free_world(large: bool, start: u8) -> Result<Simulation, String> {
    let span = EraSpan {
        start,
        last: FREE_LAST,
    };
    SimulationBuilder::from_data_in(&free_data(large), span, 1)
        .and_then(SimulationBuilder::build)
        .map_err(|e| e.to_string())
}

pub(crate) fn cash(purse: &PurseView) -> Result<i64, String> {
    purse
        .coins
        .get(purse.local_continent as usize)
        .copied()
        .ok_or_else(|| "Missing local purse".into())
}

// Tauri serializes through JSON. Preserve large coin amounts as decimal text.
pub(crate) fn amount(n: i64) -> Value {
    if n.unsigned_abs() > (1u64 << 53) - 1 {
        json!(n.to_string())
    } else {
        json!(n)
    }
}

pub(crate) fn holding(cargo: &CargoView, good: i32) -> i32 {
    cargo
        .cart
        .iter()
        .find(|(id, _)| *id == good)
        .map_or(0, |(_, qty)| *qty)
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

pub struct Game(pub(crate) Simulation);

impl Game {
    #[cfg(test)]
    pub fn new() -> Result<Self, String> {
        Self::free(false, 1)
    }

    pub fn free(large: bool, start: u8) -> Result<Self, String> {
        free_world(large, start).map(Self)
    }

    #[cfg(test)]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Self::restore(bytes, false)
    }

    pub fn restore(bytes: &[u8], large: bool) -> Result<Self, String> {
        let sim = Simulation::open(&free_data(large), bytes).map_err(|e| e.to_string())?;
        if sim.world().get::<fes_sim::SimClock>().seed != 1 {
            return Err("Unexpected free-mode seed".into());
        }
        Ok(Self(sim))
    }

    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.0.save())
    }

    pub fn view(&self) -> Result<Value, String> {
        let ctx = self.0.context();
        let current = position(ctx, None);
        let node = current.purse.node;
        let at_settlement = !current.purse.on_the_road;
        let market = ctx.world.get::<MarketStore>();
        let place = (!self.0.is_scenario()).then(|| crate::journey::tile_place(ctx));
        let on_open_road = current.purse.on_the_road && current.purse.travel_destination < 0;
        let mut goods = Vec::new();
        let db = &ctx.services.database;
        for (good, stock) in current.stock {
            let (def, held) = (&db.goods[good as usize], holding(&current.cargo, good));
            if held == 0 && !is_known(&ctx.world, db, def) {
                continue;
            }
            let cell = market
                .try_find_cell(node as usize, good)
                .ok_or("Missing market cell")?;
            goods.push(json!({
                "good": good, "name": def.key(),
                "price": market.price[cell], "stock": stock, "holding": held
            }));
        }
        let private_banks = views::private_banks(ctx);
        let mut actions = if at_settlement {
            crate::services::actions(ctx)
                .into_iter()
                .chain(crate::region::actions(ctx, !self.0.is_scenario()))
                .chain(crate::invest::actions(ctx, &private_banks.banks))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let money = if self.0.is_scenario() {
            None
        } else {
            let money = crate::money::view(ctx);
            if at_settlement {
                // Keep new listings out of the scenario's saved replay view.
                crate::invest::add_company_actions(ctx, &mut actions);
                actions.push(crate::bank::company_rights(ctx));
                actions.extend(crate::money::actions(&money, &private_banks.here));
            }
            Some(money)
        };
        if !self.0.is_scenario()
            && !ctx.services.database.config.statistics_fraud_enabled
            && let Some(entry) = actions.iter_mut().find(|a| a["op"] == "SetDisclosure")
        {
            entry["locked"] = json!(true);
        }
        let large =
            !self.0.is_scenario() && ctx.services.get::<NodeTable>().try_find("k0").is_some();
        let mut view = json!({
            "week": self.0.turn()+1, "balance": amount(cash(&current.purse)?),
            "node":node, "atlas":crate::atlas::view(ctx,large), "city": if large || self.0.is_scenario(){ctx.services.get::<NodeTable>().key_of(node).to_owned()}else{ctx.services.get::<NodeTable>().name_of(node).to_owned()}, "goods": goods,
            "story":crate::story::view(&self.0),"insights":crate::insights::view(ctx),
            "accounts":crate::counter::accounts(ctx, !self.0.is_scenario()),
            "actions":actions,
            "holdings":crate::holdings::holdings(ctx, at_settlement.then_some(node), !self.0.is_scenario()),
            "knownQuotes":crate::journey::known_quotes(&self.0),"settlement":crate::journey::settlement(&self.0)?,
            "journey":crate::journey::view(ctx),"board":crate::orders::view(ctx),
            "dataHash": self.0.data_hash().to_string()
        });
        if !self.0.is_scenario() {
            view["startEra"] = json!(db.era());
            view["onTheRoad"] = json!(current.purse.on_the_road);
            view["shortBook"] = crate::invest::short_book(ctx);
            view["shareHoldings"] = crate::invest::holdings(ctx);
            view["loanMargin"] = crate::bank::loan_margin(ctx);
            view["ship"] = crate::region::ship_status(ctx);
            view["bankHere"] = crate::counter::bank_here(&private_banks.here);
            view["shareIncome"] = json!(views::share_income(ctx).iter().map(|r|
                json!({"nation":r.nation,"income":r.year_income.to_string(),"tax":r.tax.to_string()})).collect::<Vec<_>>());
            view["privateBanks"] = crate::counter::private_banks(ctx, private_banks);
            view["money"] = money.unwrap();
        }
        if let Some(place) = place.filter(|p| !p.is_null()) {
            view["journey"]["place"] = place;
            if on_open_road {
                view["journey"]["roadCargo"] = json!(current.cargo.cart.iter().map(|&(good, quantity)| {
                    json!({"good":good,"quantity":quantity,"name":ctx.services.database.goods[good as usize].key()})
                }).collect::<Vec<_>>());
            }
        }
        if large {
            view["large"] = json!(true);
        }
        Ok(view)
    }

    pub fn trade(
        &mut self,
        side: Side,
        commit: bool,
        good: u32,
        qty: u32,
    ) -> Result<Value, crate::session::Refusal> {
        let good = i32::try_from(good).map_err(|_| "Unknown good")?;
        let quantity = i32::try_from(qty).map_err(|_| "Invalid quantity")?;
        let cmd: Box<dyn Command> = match side {
            Side::Buy => Box::new(BuyGoods {
                good,
                quantity,
                pay_from_deposit: false,
            }),
            Side::Sell => Box::new(SellGoods { good, quantity }),
        };
        let turn = self.0.turn();
        let before = views::purse(self.0.context());
        let had_lot = views::requests(self.0.context()).lot.is_some();
        let mut messages = json!([]);
        let mut final_balance = None;
        let mut final_holding = None;
        let held = holding(&views::cargo(self.0.context()), good);
        let preview = self.0.preview_queued(cmd.as_ref());
        if let Some(text) = preview.error {
            // Projection includes pending commands but only returns text. Direct validation
            // sees the same state only when there was nothing ahead of the trade.
            if self.0.context().commands.queued().is_empty()
                && let Some(reason) = self.0.preview(cmd.as_ref()).reject()
            {
                return Err(reason.into());
            }
            return Err(text.into());
        }
        let first = preview.trades.first().ok_or("Missing trade")?;
        let bought = side == Side::Buy;
        let mut filled = 0i32;
        let mut gross = 0i64;
        let mut fills = Vec::new();
        for t in &preview.trades {
            if t.bought != bought
                || t.turn != turn
                || t.market != before.node
                || t.good != good
                || t.requested != quantity
                || t.filled <= 0
                || t.filled > quantity - filled
                || t.price < 0
                || t.price_continent.is_some()
            {
                return Err("Unsupported trade preview".into());
            }
            filled += t.filled;
            gross += i64::from(t.price) * i64::from(t.filled);
            fills.push(json!({"qty":t.filled,"price":t.price}));
        }
        let price = preview
            .trades
            .iter()
            .all(|t| t.price == first.price)
            .then_some(first.price);
        let balance = cash(&preview.purse)?;
        let initial = cash(&before)?;
        let total = if bought {
            initial.checked_sub(balance)
        } else {
            balance.checked_sub(initial)
        }
        .filter(|n| *n >= 0)
        .ok_or("Invalid local settlement")?;
        let fee = if bought { total - gross } else { gross - total };
        let after = holding(&preview.cargo, good);
        if fee < 0
            || before.local_continent != preview.purse.local_continent
            || held.checked_add(if bought { filled } else { -filled }) != Some(after)
            || after < 0
        {
            return Err("Invalid trade preview".into());
        }
        if commit {
            self.0.queue(cmd);
            let report = self.0.step().map_err(|e| e.to_string())?;
            crate::session::check_report(&report)?;
            messages = crate::story::messages(&report);
            let trades = report.events.into_iter().filter_map(|event| match event {
                SimEventRecord::GoodsTraded(trade) => Some(trade),
                _ => None,
            });
            let ctx = self.0.context();
            let actual = views::purse(ctx);
            // The weekly settlement can deliver the player's lot after the market fill.
            let closed = had_lot && views::requests(ctx).lot.is_none();
            let end_cash = cash(&actual)?;
            let end_holding = holding(&views::cargo(ctx), good);
            if !trades.eq(preview.trades)
                || self.0.turn() != turn + 1
                || actual.local_continent != before.local_continent
                || (!self.0.is_scenario()
                    && !closed
                    && (end_cash != balance || end_holding != after))
            {
                return Err("Trade does not reconcile with its preview".into());
            }
            final_balance = Some(end_cash);
            final_holding = Some(end_holding);
        }
        Ok(json!({
            "messages":messages,"side":side, "good":good,"name":self.0.context().services.database.goods[good as usize].key(),
            "requested":quantity,"qty":filled,"price":price,"fills":fills,"gross":amount(gross),
            "fee":amount(fee),"total":amount(total),"balance":amount(final_balance.unwrap_or(initial)),
            "holding":final_holding.unwrap_or(held),"week":self.0.turn()+1,"orderWeek":turn+1
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_sim::SimContext;
    use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};

    #[test]
    fn large_free_routes_connect_only_usable_ports() -> Result<(), String> {
        use std::collections::HashSet;
        let map = fes_data::MapDef::load(&free_data(true)).map_err(|e| e.to_string())?;
        assert!(map.tiles.as_ref().is_some_and(|tiles| tiles.land.is_some()));
        let ports: HashSet<_> = map
            .nodes
            .iter()
            .filter(|n| n.port)
            .map(|n| &n.key)
            .collect();
        assert_eq!(ports.len(), 25);
        let banks: Vec<_> = map.nodes.iter().filter(|n| n.international_bank).collect();
        assert_eq!(banks.len(), 5);
        for bank in &banks {
            assert!(ports.contains(&bank.key));
        }
        let sea: HashSet<_> = map
            .routes
            .iter()
            .filter(|r| r.terrain.is_water())
            .map(|r| (&r.from_key, &r.to_key))
            .collect();
        assert_eq!(sea.len(), 60);
        for &(a, b) in &sea {
            assert!(a != b && ports.contains(a) && ports.contains(b) && sea.contains(&(b, a)));
        }
        for key in crate::session::STORY_VILLAGES {
            assert!(map.nodes.iter().any(|node| node.key == key));
        }
        Ok(())
    }

    #[test]
    fn a_free_save_finds_its_own_eras() -> Result<(), String> {
        let last = |game: &Game| game.0.context().services.database.last_era();
        let game = Game::new()?;
        assert_eq!(last(&game), FREE_LAST);
        assert_eq!(last(&Game::from_bytes(&game.bytes()?)?), FREE_LAST);

        let first_era_alone = |data: &InMemoryDataSource| {
            let sim = SimulationBuilder::from_data(data, 1).and_then(SimulationBuilder::build);
            sim.map(|sim| sim.save()).map_err(|e| e.to_string())
        };
        let older = first_era_alone(&definitions())?;
        assert_eq!(last(&Game::from_bytes(&older)?), 1);

        let mut other = definitions();
        let config = include_str!("../../../../data/free/config.csv");
        other.add("config.csv", &format!("{config}\nstart.stock_weeks,1\n"));
        assert!(Game::from_bytes(&first_era_alone(&other)?).is_err());
        Ok(())
    }

    /// The goods the market here has a cell for, though nobody knows them yet.
    fn unknown(ctx: &SimContext) -> Vec<i32> {
        let (market, node) = (ctx.world.get::<MarketStore>(), views::purse(ctx).node);
        let goods = views::goods(ctx).into_iter().filter(|good| !good.known);
        let here = |&good: &i32| market.try_find_cell(node as usize, good).is_some();
        goods.map(|good| good.id).filter(here).collect()
    }

    #[test]
    fn the_trade_list_leaves_out_what_nobody_knows() -> Result<(), String> {
        let mut game = Game::new()?;
        let listed = |game: &Game| -> Result<Vec<i32>, String> {
            let view = game.view()?;
            let rows = view["goods"].as_array().unwrap().iter();
            let ids = rows.map(|row| row["good"].as_i64().unwrap() as i32);
            let unknown = unknown(game.0.context());
            assert!(!unknown.is_empty() && ids.len() > 0);
            Ok(ids.filter(|id| unknown.contains(id)).collect())
        };
        assert!(listed(&game)?.is_empty());

        let node = views::purse(game.0.context()).node;
        crate::region_tests::visit(&mut game, node, |ctx| {
            let good = unknown(ctx)[0];
            let cargo = ctx.world.get_mut::<CargoTable>();
            cargo.add_with_basis(PLAYER_CART, good, 1, None);
        })?;
        assert_eq!(listed(&game)?, [unknown(game.0.context())[0]]);
        Ok(())
    }

    #[test]
    fn buy_then_sell_with_funded_demand_fixture() -> Result<(), String> {
        let mut game = Game::new()?;
        let ctx = game.0.context();
        let good = views::goods(ctx)
            .into_iter()
            .find(|g| g.key == "cheese@low")
            .expect("route cargo")
            .id;
        let destination = views::map(ctx)
            .nodes
            .into_iter()
            .find(|node| node.key == "aur_n1_r1_c1")
            .expect("destination market")
            .id;
        crate::immediate::open(&mut game.0)?;
        crate::immediate::apply(
            &mut game.0,
            fes_sim::PlayerCommand::BuyGoods {
                good,
                quantity: 3,
                pay_from_deposit: false,
            },
            1,
            json!({}),
        )?;
        let trip = crate::journey::travel(
            &mut game.0,
            &json!({"destination":destination,"guards":false,"insurance":false}),
            true,
        )?;
        for _ in 0..trip["turns"].as_u64().unwrap() {
            if views::purse(game.0.context()).travel_destination < 0 {
                break;
            }
            crate::journey::advance(&mut game.0)?;
        }
        let purse = views::purse(game.0.context());
        assert_eq!(purse.node, destination);
        let balance = cash(&purse)?;
        let starting_cargo = holding(&views::cargo(game.0.context()), good);
        let mut candidate = Game::from_bytes(&game.bytes()?)?;
        crate::immediate::open(&mut candidate.0)?;
        let board = crate::immediate::board(&candidate.0, &json!({"good":good}))?;
        assert!(board["saleable"].as_i64().unwrap() > 0);
        let turn = candidate.0.turn();
        let (sale, outcome) = crate::immediate::apply(
            &mut candidate.0,
            fes_sim::PlayerCommand::SellGoods { good, quantity: 1 },
            2,
            json!({}),
        )?;
        assert_eq!(candidate.0.turn(), turn);
        assert_eq!(sale["side"], "sell");
        assert_eq!(sale["holding"], starting_cargo - 1);
        assert_eq!(outcome["events"][0]["bought"], false);
        let original = game.view()?;
        let quote = game.trade(Side::Sell, false, good as u32, 1)?;
        assert_eq!(original, game.view()?);
        let row = game.trade(Side::Sell, true, good as u32, 1)?;
        assert_eq!(row["side"], "sell");
        for key in ["good", "qty", "price", "fee", "total", "orderWeek", "fills"] {
            assert_eq!(row[key], quote[key], "{key}");
        }
        assert_eq!(row["holding"], starting_cargo - 1);
        assert_eq!(row["week"], turn + 2);
        assert_eq!(row["orderWeek"], turn + 1);
        assert_eq!(
            row["total"],
            row["price"].as_i64().unwrap() - row["fee"].as_i64().unwrap()
        );
        assert_eq!(row["balance"], balance + row["total"].as_i64().unwrap());
        Ok(())
    }

    #[test]
    fn free_purchase_survives_reload() -> Result<(), String> {
        let mut game = Game::new()?;
        let start = game.view()?;
        let original = game.bytes()?;
        assert!(game.trade(Side::Buy, false, u32::MAX, 1).is_err());
        assert!(game.trade(Side::Buy, true, 0, 0).is_err());
        let (good, quote) = start["goods"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["stock"].as_i64().unwrap() > 0)
            .find_map(|row| {
                let id = row["good"].as_u64().unwrap() as u32;
                game.trade(Side::Buy, false, id, 1)
                    .ok()
                    .map(|quote| (id, quote))
            })
            .expect("one affordable market good");
        assert_eq!(game.bytes()?, original);
        let receipt = game.trade(Side::Buy, true, good, 1)?;
        for key in ["good", "price", "qty", "fee", "total"] {
            assert_eq!(quote[key], receipt[key], "{key}");
        }
        assert_eq!(receipt["qty"], 1);
        assert_eq!(receipt["fee"], 0);
        assert_eq!(receipt["price"], receipt["total"]);
        assert_eq!(
            receipt["balance"],
            start["balance"].as_i64().unwrap() - receipt["total"].as_i64().unwrap()
        );
        assert_eq!(receipt["week"], start["week"].as_i64().unwrap() + 1);
        assert_eq!(receipt["holding"], quote["holding"].as_i64().unwrap() + 1);
        let resumed = Game::from_bytes(&game.bytes()?)?.view()?;
        assert_eq!(resumed, game.view()?);
        let row = resumed["goods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["good"] == good)
            .unwrap();
        assert_eq!(row["holding"], receipt["holding"]);
        assert_eq!(resumed["balance"], receipt["balance"]);
        Ok(())
    }
}

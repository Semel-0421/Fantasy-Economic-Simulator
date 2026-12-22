//! Native free-mode trades. Only the session owner commits or rolls back a turn.
use fes_data::{InMemoryDataSource, MapDef, database::GameDatabase};
use fes_sim::{
    SimEventRecord, Simulation, SimulationBuilder,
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
            "config.csv",
            "eras.csv",
            "events.csv",
            "facilities.csv",
            "goods.csv",
            "history_events.csv",
            "map_nodes.csv",
            "map_routes.csv",
            "market_profiles.csv",
            "recipes.csv",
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

// Keep the authored chapter graph intact. Large free games use this map for
// both world construction and restoration, including its structural save hash.
fn free_world(large: bool) -> Result<(GameDatabase, MapDef), String> {
    let data = if large {
        scenario_definitions()
    } else {
        definitions()
    };
    let db = GameDatabase::load(&data).map_err(|e| e.to_string())?;
    let mut map = MapDef::load(&data).map_err(|e| e.to_string())?;
    if large {
        let mut sea = InMemoryDataSource::new();
        sea.add(
            "map_nodes.csv",
            include_str!("../../../../data/fullscale/map_nodes_sea.csv"),
        );
        sea.add(
            "map_routes.csv",
            include_str!("../../../../data/fullscale/map_routes_sea.csv"),
        );
        let overlay = MapDef::load(&sea).map_err(|e| e.to_string())?;
        for port in overlay.nodes {
            let city = map
                .nodes
                .iter_mut()
                .find(|n| {
                    n.key == port.key
                        && n.level == port.level
                        && n.parent_key == port.parent_key
                        && !n.port
                })
                .ok_or_else(|| format!("Invalid or duplicate port {}", port.key))?;
            city.port = port.port;
            city.international_bank = port.international_bank;
        }
        map.routes.extend(overlay.routes);
    }
    Ok((db, map))
}

fn cash(purse: &PurseView) -> Result<i64, String> {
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
    pub fn new() -> Result<Self, String> {
        SimulationBuilder::from_data(&definitions(), 1)
            .and_then(SimulationBuilder::build)
            .map(Self)
            .map_err(|e| e.to_string())
    }

    pub fn large() -> Result<Self, String> {
        let (db, map) = free_world(true)?;
        SimulationBuilder::new(db, map, 1)
            .with_default_modules()
            .and_then(SimulationBuilder::build)
            .map(Self)
            .map_err(|e| e.to_string())
    }

    #[cfg(test)]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Self::restore(bytes, false)
    }

    pub fn restore(bytes: &[u8], large: bool) -> Result<Self, String> {
        let (db, map) = free_world(large)?;
        let sim = Simulation::load(db, map, bytes).map_err(|e| e.to_string())?;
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
        let market = ctx.world.get::<MarketStore>();
        let mut goods = Vec::new();
        // The engine position still points at the origin on the road.
        for (good, stock) in current
            .stock
            .into_iter()
            .filter(|_| current.purse.travel_destination < 0)
        {
            let cell = market
                .try_find_cell(node as usize, good)
                .ok_or("Missing market cell")?;
            goods.push(json!({
                "good": good, "name": ctx.services.database.goods[good as usize].key(),
                "price": market.price[cell], "stock": stock, "holding": holding(&current.cargo, good)
            }));
        }
        let mut actions = crate::services::actions(ctx)
            .into_iter()
            .chain(crate::region::actions(ctx))
            .chain(crate::invest::actions(ctx))
            .collect::<Vec<_>>();
        if !self.0.is_scenario() {
            actions.push(crate::bank::company_rights(ctx));
        }
        // Keep scenario replay views byte-compatible with existing progress files.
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
            "holdings":crate::holdings::holdings(ctx, !self.0.is_scenario()),
            "knownQuotes":crate::journey::known_quotes(&self.0),"settlement":crate::journey::settlement(&self.0)?,
            "journey":crate::journey::view(ctx),"board":crate::orders::view(ctx),
            "dataHash": self.0.data_hash().to_string()
        });
        if !self.0.is_scenario() {
            view["privateBanks"] = crate::counter::private_banks(ctx);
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

    #[test]
    fn large_free_routes_connect_only_usable_ports() -> Result<(), String> {
        use std::collections::HashSet;
        let (_, map) = free_world(true)?;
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
        let mut reached = HashSet::from([&banks[0].key]);
        loop {
            let before = reached.len();
            for route in &map.routes {
                if reached.contains(&route.from_key) {
                    reached.insert(&route.to_key);
                }
            }
            if before == reached.len() {
                break;
            }
        }
        assert_eq!(reached.len(), map.nodes.len());
        for key in crate::session::STORY_VILLAGES {
            assert!(reached.iter().any(|n| n.as_str() == key));
        }
        Ok(())
    }

    #[test]
    fn buy_then_sell_with_funded_demand_fixture() -> Result<(), String> {
        let mut game = Game::new()?;
        let buy = game.trade(Side::Buy, true, 4, 1)?;
        // Only this test increases retail demand. The opening market otherwise
        // has no funded bid for produce after the player's first purchase.
        #[derive(Debug)]
        struct RetailDemand;
        impl Command for RetailDemand {
            fn validate(&self, _: &fes_sim::SimContext) -> fes_sim::CommandResult {
                fes_sim::CommandResult::Ok
            }
            fn apply(&self, ctx: &mut fes_sim::SimContext) {
                let node = views::purse(ctx).node as usize;
                let markets = ctx.world.get_mut::<MarketStore>();
                let cell = markets.try_find_cell(node, 4).unwrap();
                markets.good_base_demand[4] = 10_000;
                markets.good_base_price[4] = 20;
                markets.price[cell] = 20;
            }
        }
        game.0.queue(Box::new(RetailDemand));
        let mut candidate = Game::from_bytes(&game.bytes()?)?;
        candidate.0.queue(Box::new(RetailDemand));
        candidate.0.step().map_err(|e| e.to_string())?;
        crate::immediate::open(&mut candidate.0)?;
        let turn = candidate.0.turn();
        let (sale, outcome) = crate::immediate::apply(
            &mut candidate.0,
            fes_sim::PlayerCommand::SellGoods {
                good: 4,
                quantity: 1,
            },
            1,
            json!({}),
        )?;
        assert_eq!(candidate.0.turn(), turn);
        assert_eq!(sale["side"], "sell");
        assert_eq!(sale["holding"], 0);
        assert_eq!(outcome["events"][0]["bought"], false);
        let original = game.view()?;
        let quote = game.trade(Side::Sell, false, 4, 1)?;
        assert_eq!(original, game.view()?);
        let row = game.trade(Side::Sell, true, 4, 1)?;
        assert_eq!(row["side"], "sell");
        for key in ["good", "qty", "price", "fee", "total", "orderWeek", "fills"] {
            assert_eq!(row[key], quote[key], "{key}");
        }
        assert_eq!(row["holding"], 0);
        assert_eq!(row["week"], buy["week"].as_i64().unwrap() + 1);
        assert_eq!(row["orderWeek"], buy["week"]);
        assert_eq!(
            row["total"],
            row["price"].as_i64().unwrap() - row["fee"].as_i64().unwrap()
        );
        assert_eq!(
            row["balance"],
            buy["balance"].as_i64().unwrap() + row["total"].as_i64().unwrap()
        );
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

//! Runs a scenario's scripted events at the end of each week: triggers, deadline fallbacks and the
//! effects, each mapped onto a system that already exists (market modifiers, encounters, shares,
//! licences, the player's cart and coins).
use super::defs::{Effect, EventDef, FacilityKey, Goal, ScenarioDef, Trigger};
use super::rules::{PendingRaid, ScenarioRules, UntoldRaid};
use crate::agents::asset_prices::PLAYER_HOLDER;
use crate::agents::banks::BankState;
use crate::agents::cargo::{CargoLot, CargoTable, PLAYER_CART};
use crate::agents::credit::BondTable;
use crate::agents::credit_system::BOND_PLAYER_HOLDER;
use crate::agents::facilities::FacilityTable;
use crate::agents::groups::GroupTable;
use crate::agents::licenses::LicenseTable;
use crate::agents::player::PlayerState;
use crate::agents::securities::ShareTable;
use crate::commands::bonds::bond_held;
use crate::context::SimContext;
use crate::economy::modifiers::{MarketModifier, MarketModifierTable};
use crate::event_record::SimEventRecord;
use crate::stats::{record_goods, transfer, Account, GoodsRecord, TransferKind};
use crate::world::{NodeBanks, NodeTable, RouteTable};
use fes_core::{Fx, QualityGrade};
use fes_data::defs::ModifierTarget;
use std::collections::BTreeMap;

/// Node and good keys of a scenario file, looked up in a built world.
pub struct Keys<'a>(pub &'a SimContext);

fn sale_cost(lot: CargoLot) -> (i64, Option<(i32, i64)>) {
    let cost = lot
        .basis_currency
        .zip(lot.basis.and_then(|basis| basis.book_cost()));
    (i64::from(lot.units), cost)
}

impl Keys<'_> {
    pub fn node(&self, key: &str) -> Result<i32, String> {
        let nodes = self.0.services.get::<NodeTable>();
        nodes
            .try_find(key)
            .map(|n| n.0)
            .ok_or_else(|| format!("Unknown node '{key}'."))
    }

    /// The good of this base key at the middle grade.
    pub fn good(&self, key: &str) -> Result<i32, String> {
        self.0
            .services
            .database
            .try_get_good(key, QualityGrade::Mid)
            .map(|g| g.0)
            .ok_or_else(|| format!("Unknown good '{key}'."))
    }

    pub fn route(&self, from: &str, to: &str) -> Result<i32, String> {
        let routes = self.0.services.get::<RouteTable>();
        routes
            .trip(self.node(from)?, self.node(to)?, None)
            .map(|route| route as i32)
            .ok_or_else(|| format!("No route from '{from}' to '{to}'."))
    }

    /// The road a raid waits on. Elsewhere no journey would ever meet it.
    fn raid_road(&self, from: &str, to: &str) -> Result<i32, String> {
        let route = self.route(from, to)?;
        let routes = self.0.services.get::<RouteTable>();
        let entry = routes.entry(route as usize);
        if routes.on_tiles() && !entry.is_some_and(|entry| entry.road) {
            return Err(format!("No road from '{from}' to '{to}' for a raid."));
        }
        Ok(route)
    }

    /// The raid of an effect, if it is one.
    fn raid(&self, effect: &Effect) -> Option<PendingRaid> {
        let Effect::Raid {
            from,
            to,
            loss_permille,
        } = effect
        else {
            return None;
        };
        Some(PendingRaid {
            from: self.node(from).ok()?,
            to: self.node(to).ok()?,
            loss_permille: *loss_permille,
        })
    }

    /// The definition index of a facility kind.
    pub fn kind(&self, key: &str) -> Result<i32, String> {
        let mut kinds = self.0.services.database.facilities.iter();
        let kind = kinds.find(|def| def.key == key);
        kind.map(|def| def.index)
            .ok_or_else(|| format!("Unknown facility kind '{key}'."))
    }

    /// The row of the one open facility the key names.
    pub fn facility(&self, key: &FacilityKey) -> Result<i32, String> {
        let node = self.node(&key.node)?;
        let kind = self.kind(&key.kind)?;
        let table = self.0.world.get::<FacilityTable>();
        let mut rows = (0..table.count()).filter(|&f| {
            let level = table.level[f];
            table.node[f] == node
                && table.def_index[f] == kind
                && level > 0
                && key.level.is_none_or(|wanted| wanted == level)
        });
        match (rows.next(), rows.count()) {
            (Some(row), 0) => Ok(row as i32),
            (Some(_), more) => Err(format!("{} facilities are {key}.", more + 1)),
            (None, _) => Err(format!("There is no facility {key}.")),
        }
    }

    /// A bond-desk issuer: `!nation` for a nation, else a company group.
    fn issuer(&self, issuer: i32) -> Result<i32, String> {
        let known = if issuer < 0 {
            let nodes = self.0.services.get::<NodeTable>();
            !issuer < self.0.services.get::<NodeBanks>().nation_count(nodes)
        } else {
            (issuer as usize) < self.0.world.get::<GroupTable>().count()
        };
        known
            .then_some(issuer)
            .ok_or_else(|| format!("Unknown bond issuer {issuer}."))
    }

    /// Checks the keys a trigger names.
    pub fn check_trigger(&self, t: &Trigger) -> Result<(), String> {
        match t {
            Trigger::PlayerAt(node) => self.node(node).map(|_| ()),
            Trigger::Holds { good, .. } => self.good(good).map(|_| ()),
            Trigger::Week(_) | Trigger::ContractDone(_) | Trigger::Never => Ok(()),
        }
    }

    /// Checks the keys an objective's goal names.
    pub fn check_goal(&self, g: &Goal) -> Result<(), String> {
        match g {
            Goal::Holds { good, .. } => self.good(good).map(|_| ()),
            Goal::BackAt { node, .. } => self.node(node).map(|_| ()),
            Goal::NetProfit(_) | Goal::ContractDone(_) => Ok(()),
        }
    }

    /// Checks every key and number an effect names; its company is found by `Script::new`.
    pub fn check_effect(&self, e: &Effect) -> Result<(), String> {
        match e {
            Effect::OfferContract { good, node, .. } => self.good(good).and(self.node(node)),
            Effect::Raid { from, to, .. } => self.raid_road(from, to),
            Effect::PriceShock { node, good, .. } => self.good(good).and(self.node(node)),
            Effect::CompanyNews { percent, .. } if !(0..=100).contains(percent) => {
                Err(format!("CompanyNews percent {percent} must be 0 to 100."))
            }
            Effect::LicenceOffer { good, nation, .. } => self.good(good).and(self.node(nation)),
            Effect::BondIssue { issuer, .. } | Effect::Coupon { issuer, .. } => {
                self.issuer(*issuer)
            }
            Effect::CompanyNews { .. }
            | Effect::CompanyOrders { .. }
            | Effect::Dividend { .. }
            | Effect::Dialog(_) => Ok(0),
        }
        .map(|_| ())
    }
}

/// A delivery request offered by the script.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScenarioContract {
    pub id: String,
    pub good: i32,
    pub quantity: i32,
    pub node: i32,
    /// Coins paid on delivery, in the start currency.
    pub reward: i64,
    pub deadline_week: i32,
    pub text: String,
    pub accepted: bool,
    pub delivered: bool,
    /// The deadline passed before delivery.
    pub expired: bool,
}

/// The script's progress.
#[derive(Clone, Debug)]
pub struct Script {
    events: Vec<EventDef>,
    fired: Vec<bool>,
    /// The rows of the companies the effects name, found when the scenario starts.
    companies: BTreeMap<FacilityKey, i32>,
    /// Actual payments, kept separately from each contract's promise for dialog substitution.
    paid: BTreeMap<String, i64>,
    pub contracts: Vec<ScenarioContract>,
    /// The start currency (rewards are paid in it).
    pub home: usize,
}

impl Script {
    /// Checks every key of the scenario against the world.
    pub fn new(def: &ScenarioDef, ctx: &SimContext, home: usize) -> Result<Self, String> {
        super::contract_text::validate(def)?;
        let keys = Keys(ctx);
        for event in &def.events {
            keys.check_trigger(&event.trigger)?;
        }
        for e in def.events.iter().flat_map(|e| &e.effects) {
            keys.check_effect(e)?;
        }
        for objective in &def.objectives {
            keys.check_goal(&objective.goal)?;
        }
        let effects = def.events.iter().flat_map(|e| &e.effects);
        let companies = effects
            .filter_map(Effect::company)
            .map(|key| Ok((key.clone(), keys.facility(key)?)))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            events: def.events.clone(),
            fired: vec![false; def.events.len()],
            companies,
            paid: BTreeMap::new(),
            contracts: Vec::new(),
            home,
        })
    }

    /// One week's script: deliveries and deadlines, then every event that is due.
    pub fn tick(&mut self, ctx: &mut SimContext, week: i32, out: &mut Vec<SimEventRecord>) {
        self.deliver(ctx, week, out);
        for i in 0..self.events.len() {
            if self.fired[i] || !self.due(ctx, i, week) {
                continue;
            }
            self.fired[i] = true;
            let id = self.events[i].id.clone();
            let contract = match &self.events[i].trigger {
                Trigger::ContractDone(id) => Some(id.clone()),
                _ => None,
            };
            for effect in self.events[i].effects.clone() {
                self.apply(ctx, &id, &effect, contract.as_deref(), out);
            }
        }
        self.close_untold_roads(ctx);
    }

    /// The roads whose raid the player must hear of first, from the events that wait for the
    /// player at a place.
    pub(super) fn close_untold_roads(&self, ctx: &mut SimContext) {
        let keys = Keys(ctx);
        let waiting = self.events.iter().zip(&self.fired).filter(|(_, &f)| !f);
        let untold = waiting.flat_map(|(event, _)| {
            let stop = match &event.trigger {
                Trigger::PlayerAt(node) => keys.node(node).ok(),
                _ => None,
            };
            let raids = event.effects.iter().filter_map(|e| keys.raid(e));
            stop.into_iter()
                .flat_map(move |stop| raids.clone().map(move |raid| UntoldRaid { stop, raid }))
        });
        let untold = untold.collect();
        if let Some(rules) = ctx.services.try_get_mut::<ScenarioRules>() {
            rules.untold_raids = untold;
        }
    }

    fn due(&self, ctx: &SimContext, i: usize, week: i32) -> bool {
        let e = &self.events[i];
        if e.fallback_week.is_some_and(|w| week >= w) {
            return true;
        }
        let keys = Keys(ctx);
        let player = ctx.world.get::<PlayerState>();
        match &e.trigger {
            Trigger::Week(w) => week >= *w,
            Trigger::PlayerAt(node) => {
                !player.is_travelling() && keys.node(node).is_ok_and(|n| n == player.node)
            }
            Trigger::Holds { good, quantity } => keys.good(good).is_ok_and(|g| {
                ctx.world.get::<CargoTable>().quantity_of(PLAYER_CART, g) >= *quantity
            }),
            Trigger::ContractDone(id) => self.delivered(id),
            Trigger::Never => false,
        }
    }

    /// True once the event with this id has fired.
    pub fn fired(&self, id: &str) -> bool {
        self.events
            .iter()
            .zip(&self.fired)
            .any(|(e, &f)| f && e.id == id)
    }

    pub fn delivered(&self, id: &str) -> bool {
        self.contracts.iter().any(|c| c.id == id && c.delivered)
    }

    /// Accepts an offered contract that is still open.
    pub fn accept(&mut self, ctx: &mut SimContext, id: &str) -> Result<(), String> {
        let c = self
            .contracts
            .iter_mut()
            .find(|c| c.id == id && !c.delivered && !c.expired)
            .ok_or_else(|| format!("No open contract '{id}'."))?;
        if c.accepted {
            return Ok(());
        }
        if ctx.player_weeks() >= c.deadline_week {
            return Err(format!("The deadline for contract '{id}' has passed."));
        }
        let node = ctx.world.household_account_node(c.node);
        if !crate::stats::reserve_contract_cash(&mut ctx.world, node, c.reward) {
            return Err("The contract buyer cannot fund the promised reward.".into());
        }
        c.accepted = true;
        Ok(())
    }

    /// Accepted contracts: delivered when the player stands at the node with the goods in the
    /// cart; expired once the deadline week has passed.
    fn deliver(&mut self, ctx: &mut SimContext, week: i32, out: &mut Vec<SimEventRecord>) {
        let turn = ctx.turn();
        for c in self.contracts.iter_mut() {
            if c.delivered || c.expired {
                continue;
            }
            if c.expire(ctx, week) {
                continue;
            }
            if !c.accepted {
                continue;
            }
            let p = ctx.world.get::<PlayerState>();
            if p.is_travelling()
                || p.node != c.node
                || ctx
                    .world
                    .get::<CargoTable>()
                    .quantity_of(PLAYER_CART, c.good)
                    < c.quantity
            {
                continue;
            }
            let sold =
                ctx.world
                    .get_mut::<CargoTable>()
                    .take_with_basis(PLAYER_CART, c.good, c.quantity);
            let node = release_reward(ctx, c.node, c.reward);
            let continent = ctx.services.get::<NodeTable>().continent[c.node as usize];
            let paid = transfer(
                &mut ctx.world,
                Account::Households(node),
                Account::Player(continent),
                c.reward,
                TransferKind::Purchase,
            );
            assert_eq!(paid, c.reward);
            record_goods(
                &mut ctx.world,
                GoodsRecord {
                    seller: Account::Player(continent),
                    buyer: Account::Households(c.node),
                    good: c.good,
                    qty: i64::from(c.quantity),
                    value: paid,
                    turn,
                },
            );
            // A zero-quantity contract posts no goods, so it has no sale costs to note.
            if paid > 0 && c.quantity > 0 {
                ctx.world
                    .journal
                    .note_player_sale_costs(sold.into_iter().map(sale_cost));
            }
            c.delivered = true;
            self.paid.insert(c.id.clone(), paid);
            out.push(SimEventRecord::ScenarioDialog {
                event: c.id.clone(),
                text: String::new(),
                coins: paid,
                continent,
                turn,
            });
        }
    }

    fn dialog(&self, text: &str, contract: Option<&str>) -> String {
        if !text.contains('{') {
            return text.to_owned();
        }
        let id = contract.expect("contract dialog context was validated");
        let definition = self
            .events
            .iter()
            .flat_map(|e| &e.effects)
            .find(|e| matches!(e, Effect::OfferContract { id: found, .. } if found == id))
            .expect("contract definition was validated");
        super::contract_text::render(text, definition, self.paid.get(id).copied().unwrap_or(0))
    }

    fn apply(
        &mut self,
        ctx: &mut SimContext,
        id: &str,
        e: &Effect,
        contract: Option<&str>,
        out: &mut Vec<SimEventRecord>,
    ) {
        let (text, coins, continent) = match e {
            Effect::Dialog(text) => (self.dialog(text, contract), 0, -1),
            Effect::BondIssue { text, .. } => (text.clone(), 0, -1),
            Effect::OfferContract { .. } => (self.offer(ctx, e), 0, -1),
            Effect::Raid { .. } => {
                if let Some(raid) = Keys(ctx).raid(e) {
                    let rules = ctx.services.get_mut::<ScenarioRules>();
                    rules.pending_raids.push(raid);
                }
                return;
            }
            Effect::PriceShock { text, .. } => {
                price_shock(ctx, e);
                (text.clone(), 0, -1)
            }
            Effect::CompanyNews {
                facility,
                percent,
                text,
            } => {
                company_news(ctx, self.companies[facility], *percent);
                (text.clone(), 0, -1)
            }
            Effect::CompanyOrders {
                facility,
                coins,
                text,
            } => {
                let facility = self.companies[facility];
                let node = ctx.world.get::<FacilityTable>().node[facility as usize];
                transfer(
                    &mut ctx.world,
                    Account::Households(node),
                    Account::Facility(facility),
                    *coins,
                    TransferKind::Purchase,
                );
                (text.clone(), 0, -1)
            }
            Effect::Dividend {
                facility,
                per_share,
                text,
            } => {
                let (paid, c) = dividend(ctx, self.companies[facility], *per_share);
                (text.clone(), paid, c)
            }
            Effect::Coupon {
                issuer,
                percent,
                text,
            } => {
                let (paid, c) = coupon(ctx, *issuer, *percent);
                (text.clone(), paid, c)
            }
            Effect::LicenceOffer { good, nation, text } => {
                licence(ctx, good, nation);
                (text.clone(), 0, -1)
            }
        };
        out.push(SimEventRecord::ScenarioDialog {
            event: id.to_string(),
            text,
            coins,
            continent,
            turn: ctx.turn(),
        });
    }

    fn offer(&mut self, ctx: &SimContext, e: &Effect) -> String {
        let Effect::OfferContract {
            id,
            good,
            quantity,
            node,
            reward,
            deadline_week,
            text,
        } = e
        else {
            return String::new();
        };
        let keys = Keys(ctx);
        let (Ok(good), Ok(node)) = (keys.good(good), keys.node(node)) else {
            return text.clone();
        };
        let text = super::contract_text::render(text, e, 0);
        self.contracts.push(ScenarioContract {
            id: id.clone(),
            good,
            quantity: *quantity,
            node,
            reward: *reward,
            deadline_week: *deadline_week,
            text: text.clone(),
            accepted: false,
            delivered: false,
            expired: false,
        });
        text
    }
}

/// A company loses `100 - percent`% of its cash to the households of its town (the money is
/// spent or written off there, not destroyed).
fn company_news(ctx: &mut SimContext, facility: i32, percent: i32) {
    let f = facility as usize;
    let facilities = ctx.world.get::<FacilityTable>();
    let node = facilities.node[f];
    let cash = facilities.cash[f];
    if cash <= 0 {
        return;
    }
    let kept = (i128::from(cash) * i128::from(percent) / 100) as i64;
    transfer(
        &mut ctx.world,
        Account::Facility(facility),
        Account::Households(node),
        cash - kept,
        TransferKind::Transfer,
    );
}

impl ScenarioContract {
    fn expire(&mut self, ctx: &mut SimContext, week: i32) -> bool {
        if week <= self.deadline_week {
            return false;
        }
        if self.accepted {
            release_reward(ctx, self.node, self.reward);
        }
        self.expired = true;
        true
    }
}

fn release_reward(ctx: &mut SimContext, node: i32, reward: i64) -> i32 {
    let owner = ctx.world.household_account_node(node);
    crate::stats::release_contract_cash(&mut ctx.world, owner, reward);
    owner
}

fn price_shock(ctx: &mut SimContext, e: &Effect) {
    let Effect::PriceShock {
        node,
        good,
        percent,
        weeks,
        ..
    } = e
    else {
        return;
    };
    let keys = Keys(ctx);
    let (Ok(node), Ok(good)) = (keys.node(node), keys.good(good)) else {
        return;
    };
    let category = ctx.services.database.goods[good as usize].category_index;
    let expires_turn = ctx.turn() + weeks;
    ctx.world
        .get_mut::<MarketModifierTable>()
        .add(MarketModifier {
            node,
            category,
            target: ModifierTarget::Value,
            multiplier: Fx::from_ratio(i64::from(*percent), 100),
            expires_turn,
            source_event: -1,
        });
}

/// Pays the player's shares from the company: the facility's cash first, then its group's.
fn dividend(ctx: &mut SimContext, facility: i32, per_share: i64) -> (i64, i32) {
    let held = i64::from(ctx.world.get::<ShareTable>().held(facility, PLAYER_HOLDER));
    let f = facility as usize;
    let node = ctx.world.get::<FacilityTable>().node[f];
    let group = ctx.world.get::<FacilityTable>().group[f];
    let continent = ctx.services.get::<NodeTable>().continent[node as usize];
    let due = held.saturating_mul(per_share);
    let player = Account::Player(continent);
    let mut paid = transfer(
        &mut ctx.world,
        Account::Facility(facility),
        player,
        due,
        TransferKind::Dividend,
    );
    if group >= 0 {
        paid += transfer(
            &mut ctx.world,
            Account::Group(group),
            player,
            due - paid,
            TransferKind::Dividend,
        );
    }
    (paid, continent)
}

/// Pays the player `percent`% of the face it holds of the issuer's bonds, from the issuer.
fn coupon(ctx: &mut SimContext, issuer: i32, percent: i32) -> (i64, i32) {
    let face = bond_held(ctx.world.get::<BondTable>(), issuer, BOND_PLAYER_HOLDER);
    let nodes = ctx.services.get::<NodeTable>();
    let banks = ctx.services.get::<NodeBanks>();
    let node = if issuer < 0 {
        banks.nation_node(nodes, !issuer)
    } else {
        ctx.world.get::<GroupTable>().node[issuer as usize]
    };
    let continent = nodes.continent[node as usize];
    let due = (i128::from(face) * i128::from(percent) / 100).clamp(0, i128::from(i64::MAX)) as i64;
    let (payer, due) = if issuer < 0 {
        let budget = ctx.world.get::<BankState>().spendable(!issuer as usize);
        (Account::BankReserve(!issuer), due.min(budget))
    } else {
        (Account::Group(issuer), due)
    };
    let paid = transfer(
        &mut ctx.world,
        payer,
        Account::Player(continent),
        due,
        TransferKind::Interest,
    );
    (paid, continent)
}

fn licence(ctx: &mut SimContext, good: &str, nation: &str) {
    let keys = Keys(ctx);
    let (Ok(good), Ok(nation)) = (keys.good(good), keys.node(nation)) else {
        return;
    };
    let turn = ctx.turn();
    let base = good / QualityGrade::COUNT as i32;
    ctx.world
        .get_mut::<LicenseTable>()
        .extend(base, nation, turn);
}

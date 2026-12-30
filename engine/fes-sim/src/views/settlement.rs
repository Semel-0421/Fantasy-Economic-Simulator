//! The settlement the player stands in (V44 Plan A Task 9): its bank branch, facilities, guilds
//! and land, and for each offered action the code its command's `validate` gives now.
use super::buildings::{chest, ChestView};
use super::splendour::{place_show, PlaceShow};
use crate::agents::asset_prices::asking_price;
use crate::agents::discontent::{causes, collected_at, pace, Causes, Discontent};
use crate::agents::facilities::{FacilityTable, OWNER_NPC, OWNER_PLAYER};
use crate::agents::groups::{GroupTable, KIND_GUILD};
use crate::agents::land::LandState;
use crate::agents::migration::MigrationState;
use crate::agents::player::PlayerState;
use crate::agents::regional_guilds::guild_region;
use crate::commands::bank::BankTransfer;
use crate::commands::facility::BuyFacility;
use crate::commands::places::{BuyPlot, JoinGuild, SellPlot};
use crate::commands::support::{branch, refs};
use crate::commands::{Command, RejectCode, RejectReason};
use crate::context::SimContext;
use crate::economy::name_demand::NameShelf;
use crate::economy::MarketStore;
use crate::simulation::Simulation;
use crate::world::NodeTable;
use fes_core::GuidanceAxis;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PlaceKind {
    Bank,
    Facility,
    Guild,
    Land,
}

/// Player actions a place offers; the player has no hire or enter command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PlaceAction {
    Deposit,
    Withdraw,
    BuyFacility,
    JoinGuild,
    BuyPlot,
    SellPlot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlaceEntry {
    pub key: String,
    pub kind: PlaceKind,
    pub owned_by_player: bool,
    /// Each offered action with the code its command refuses with now (`None`: it would apply).
    pub actions: Vec<(PlaceAction, Option<RejectCode>)>,
}

/// How discontent the people of the settlement are (regional guilds design V3).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DiscontentView {
    /// 0 to 1,000, as the last quarter left it.
    pub figure: i32,
    /// What moves it in this quarter.
    pub causes: Causes,
    /// The part of its taxes that is collected, in thousandths.
    pub collected_permille: i64,
    /// How fast the bound people of a village become free, in thousandths of the customary pace;
    /// `None` where all are.
    pub pace_permille: Option<i64>,
}

/// The goods of a protected name on the shelf (regional guilds design PN5, PN8). The words of the
/// name are the reader's to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NameView {
    /// The region whose guild has the name.
    pub region: i32,
    /// The base good.
    pub good: i32,
    pub stock: i64,
    /// Over the shelf price, in thousandths; none in its own region.
    pub premium_permille: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SettlementView {
    pub node_key: String,
    pub market: bool,
    /// The nation whose bank has a branch here.
    pub bank_branch: Option<i32>,
    pub discontent: DiscontentView,
    /// `None` without a temple.
    pub chest: Option<ChestView>,
    /// In the order the names were given.
    pub names: Vec<NameView>,
    /// How its people stand among those of its peers.
    pub splendour: PlaceShow,
    pub places: Vec<PlaceEntry>,
}

fn lock(ctx: &SimContext, cmd: &dyn Command) -> Option<RejectCode> {
    cmd.validate(ctx).reject().map(|r| r.code)
}

fn bank(ctx: &SimContext) -> Option<PlaceEntry> {
    let nation = branch(ctx).ok()?;
    Some(PlaceEntry {
        key: format!("bank:{nation}"),
        kind: PlaceKind::Bank,
        owned_by_player: false,
        actions: vec![
            (PlaceAction::Deposit, lock(ctx, &BankTransfer { amount: 1 })),
            (
                PlaceAction::Withdraw,
                lock(ctx, &BankTransfer { amount: -1 }),
            ),
        ],
    })
}

fn facilities(ctx: &SimContext, node: i32) -> Vec<PlaceEntry> {
    let table = ctx.world.get::<FacilityTable>();
    (0..table.count())
        .filter(|&f| table.node[f] == node && table.level[f] > 0)
        .filter(|&f| table.owner[f] == OWNER_PLAYER || table.owner[f] == OWNER_NPC)
        .map(|f| {
            let owned = table.owner[f] == OWNER_PLAYER;
            let actions = if owned {
                Vec::new()
            } else {
                let buy = BuyFacility {
                    facility: f as i32,
                    price: asking_price(&ctx.world, refs(ctx), f),
                    axis: GuidanceAxis::Industry as u8,
                };
                vec![(PlaceAction::BuyFacility, lock(ctx, &buy))]
            };
            PlaceEntry {
                key: format!("facility:{f}"),
                kind: PlaceKind::Facility,
                owned_by_player: owned,
                actions,
            }
        })
        .collect()
}

fn guilds(ctx: &SimContext, node: i32) -> Vec<PlaceEntry> {
    let groups = ctx.world.get::<GroupTable>();
    let region = guild_region(ctx.services.get::<NodeTable>(), node);
    (0..groups.count())
        .filter(|&g| groups.kind[g] == KIND_GUILD && groups.node[g] == region)
        .map(|g| PlaceEntry {
            key: format!("guild:{g}"),
            kind: PlaceKind::Guild,
            owned_by_player: false,
            actions: vec![(
                PlaceAction::JoinGuild,
                lock(ctx, &JoinGuild { guild: g as i32 }),
            )],
        })
        .collect()
}

fn land(ctx: &SimContext, node: i32) -> PlaceEntry {
    let held = ctx.world.get::<LandState>().player_plots[node as usize] > 0;
    let mut actions = vec![(PlaceAction::BuyPlot, lock(ctx, &BuyPlot))];
    if held {
        actions.push((PlaceAction::SellPlot, lock(ctx, &SellPlot)));
    }
    PlaceEntry {
        key: "land".into(),
        kind: PlaceKind::Land,
        owned_by_player: held,
        actions,
    }
}

fn discontent(ctx: &SimContext, node: i32) -> DiscontentView {
    let figure = ctx.world.get::<Discontent>().figure[node as usize];
    let is_bound = !ctx.world.get::<MigrationState>().is_free(node);
    let rules = &ctx.services.database.config.regional;
    DiscontentView {
        figure,
        causes: causes(&ctx.world, &ctx.services, node),
        collected_permille: collected_at(&ctx.world, &ctx.services, node, 1000),
        pace_permille: is_bound.then(|| pace(figure, rules)),
    }
}

fn names(ctx: &SimContext, node: i32) -> Vec<NameView> {
    let shelf = NameShelf::of(&ctx.world, &ctx.services, node as usize);
    let shown = shelf.names().iter().map(|named| NameView {
        region: named.region,
        good: named.good,
        stock: named.stock,
        premium_permille: named.premium,
    });
    shown.collect()
}

/// The player's current node; `RemoteNode` while travelling.
pub fn settlement(sim: &Simulation) -> Result<SettlementView, RejectReason> {
    let ctx = sim.context();
    let p = ctx.world.get::<PlayerState>();
    if p.is_travelling() {
        return Err(RejectReason::new(
            RejectCode::RemoteNode,
            &[],
            "The player is travelling.",
        ));
    }
    let node = p.node;
    let nodes = ctx.services.get::<NodeTable>();
    let mut places: Vec<PlaceEntry> = bank(ctx).into_iter().collect();
    places.extend(facilities(ctx, node));
    places.extend(guilds(ctx, node));
    places.push(land(ctx, node));
    Ok(SettlementView {
        node_key: nodes.key_of(node).to_string(),
        market: ctx.world.get::<MarketStore>().market_cell_count[node as usize] > 0,
        bank_branch: branch(ctx).ok().map(|n| n as i32),
        discontent: discontent(ctx, node),
        chest: chest(ctx, node),
        names: names(ctx, node),
        splendour: place_show(&ctx.world, &ctx.services, node),
        places,
    })
}

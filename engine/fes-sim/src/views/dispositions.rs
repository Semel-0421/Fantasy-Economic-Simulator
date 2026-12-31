//! What is known of the participants' dispositions (dispositions design 7.13): their types and how
//! far each has gone.
use super::buildings::NextWork;
use super::guilds::{GuildFacts, GuildRolls};
use crate::agents::dispositions::Dispositions;
use crate::agents::groups::{
    KIND_CARRIER, KIND_GUILD, KIND_TRADE_BANK, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use crate::agents::local_rule::lists::Choice;
use crate::agents::local_rule::works::next_works;
use crate::agents::local_rule::{toll, LocalRule};
use crate::agents::private_banks::shares::{controller_is_player, policy};
use crate::agents::trade_books::{margin_permille, TradeBooks};
use crate::agents::{GroupTable, NobleState};
use crate::context::{Services, SimContext};
use crate::economy::state_loans::owed;
use crate::world::{NodeBanks, NodeTable, TileWorks, WorkHolder, WorldState};
use std::collections::BTreeMap;

/// The house seated at a node; the king's stands at his nation's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HouseLine {
    pub node: i32,
    /// Trend, value or safe.
    pub investing: Option<u8>,
    /// Improver, extractor or matcher.
    pub ruling: Option<u8>,
    /// How far the toll of its territory is above the nation's; `None` for a house without one.
    pub toll_step: Option<i8>,
    /// How often it forgoes a part of its tax share at its seat.
    pub relief_step: i8,
    /// What it builds now.
    pub work: Option<HouseWork>,
    /// What it saves for while it builds nothing.
    pub next: Option<NextWork>,
}

/// A work a house has begun.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HouseWork {
    /// As `MapWorkView.kind`.
    pub kind: u8,
    pub tiles: Vec<i32>,
    /// The earliest week.
    pub finished_by: i32,
}

/// A wholesaler, trade bank, guild, trading company or carrier. A bank the player controls has no
/// line: its type no longer acts (C5).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GroupLine {
    pub group: i32,
    /// Of a guild: undercutter or cartel for the merchants, open or closed for a craft. `None` for a
    /// firm: how it asks is learned by dealing with it.
    pub style: Option<u8>,
    /// Where its type has brought it, in thousandths: a wholesaler's least margin, what a trade bank
    /// adds to the loan rate, and what a merchant guild adds to the standard premium.
    pub step_permille: Option<i64>,
    /// Of a firm.
    pub record: Option<CarriageRecord>,
    pub guild: Option<GuildFacts>,
}

/// The carriages a firm ended for others, and those of them that failed by its own fault. Both are
/// halved every year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CarriageRecord {
    pub loads: i32,
    pub faults: i32,
}

/// What a treasury owes the lenders of its own nation, interest included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NationDebt {
    pub nation: i32,
    pub to_crown: i64,
    pub to_nobles: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DispositionsView {
    pub houses: Vec<HouseLine>,
    pub groups: Vec<GroupLine>,
    pub nations: Vec<NationDebt>,
}

/// What the lines are read from.
struct Known<'a> {
    world: &'a WorldState,
    services: &'a Services,
    nodes: &'a NodeTable,
    nobles: &'a NobleState,
    groups: &'a GroupTable,
    types: &'a Dispositions,
    guilds: GuildRolls<'a>,
    next: BTreeMap<i32, Choice>,
}

impl<'a> Known<'a> {
    fn of(ctx: &'a SimContext) -> Self {
        Self {
            world: &ctx.world,
            services: &ctx.services,
            nodes: ctx.services.get(),
            nobles: ctx.world.get(),
            groups: ctx.world.get(),
            types: ctx.world.get(),
            guilds: GuildRolls::of(ctx),
            next: next_works(&ctx.world, &ctx.services),
        }
    }

    fn house(&self, node: i32) -> HouseLine {
        let rule = self.world.get::<LocalRule>();
        let land = toll::territory_of(self.nodes, self.nobles, node);
        let seat = self.nobles.seat_of(self.nodes, node);
        let next = self.next.get(&node);
        HouseLine {
            node,
            investing: Some(self.types.house[node as usize]),
            ruling: Some(self.types.ruling[node as usize]),
            toll_step: land.map(|region| rule.toll_step[region as usize]),
            relief_step: seat.map_or(0, |seat| rule.relief_step[seat as usize]),
            work: self.work(node),
            next: next.map(|next| NextWork::of(next, rule.set_aside[node as usize])),
        }
    }

    fn work(&self, house: i32) -> Option<HouseWork> {
        let works = self.world.try_get::<TileWorks>()?.iter();
        let mut begun = works.filter(|work| !work.finished);
        let work = begun.find(|work| work.holder == WorkHolder::House(house))?;
        Some(HouseWork {
            kind: work.kind as u8,
            tiles: work.tiles.iter().map(|&tile| tile as i32).collect(),
            finished_by: work.finished_by,
        })
    }

    fn group(&self, group: i32) -> Option<GroupLine> {
        let kind = self.groups.kind[group as usize];
        let is_firm = matches!(kind, KIND_TRADING_COMPANY | KIND_CARRIER);
        let is_typed = match kind {
            KIND_TRADE_BANK => !controller_is_player(self.world, group),
            _ => matches!(kind, KIND_WHOLESALER | KIND_GUILD),
        };
        let style = self.types.style(group).filter(|_| is_typed);
        (is_firm || style.is_some()).then(|| GroupLine {
            group,
            style,
            step_permille: self.step(group),
            record: is_firm.then(|| self.record(group)),
            guild: (kind == KIND_GUILD).then(|| self.guilds.facts(group)),
        })
    }

    fn step(&self, group: i32) -> Option<i64> {
        let config = &self.services.database.config;
        let rules = &config.dispositions;
        match self.groups.kind[group as usize] {
            KIND_WHOLESALER => Some(margin_permille(self.world, rules, group)),
            KIND_TRADE_BANK => {
                let policy = policy(self.world, config, group);
                Some(i64::from(policy.loan_rate_offset_permille))
            }
            KIND_GUILD if self.groups.is_merchant_guild(group as usize) => {
                let (step, _) = self.world.get::<TradeBooks>().insurance_of(group as usize);
                Some(-step * rules.premium_step_permille)
            }
            _ => None,
        }
    }

    fn record(&self, firm: i32) -> CarriageRecord {
        let books = self.world.get::<TradeBooks>();
        let (loads, faults) = books.carriage_record(firm);
        CarriageRecord { loads, faults }
    }

    fn debt(&self, nation: i32) -> NationDebt {
        let banks = self.services.get::<NodeBanks>();
        let (to_crown, to_nobles) = owed(self.world, self.nodes, banks, nation);
        NationDebt {
            nation,
            to_crown,
            to_nobles,
        }
    }
}

pub fn dispositions(ctx: &SimContext) -> DispositionsView {
    let known = Known::of(ctx);
    let houses = known.nobles.houses(known.nodes);
    let groups = 0..known.groups.count() as i32;
    let nations = 0..ctx.services.get::<NodeBanks>().nation_count(known.nodes);
    DispositionsView {
        houses: houses.map(|house| known.house(house)).collect(),
        groups: groups.filter_map(|group| known.group(group)).collect(),
        nations: nations.map(|nation| known.debt(nation)).collect(),
    }
}

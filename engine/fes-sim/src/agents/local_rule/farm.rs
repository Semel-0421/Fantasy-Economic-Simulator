//! Farms that a house founds with a family of its place (dispositions design G6): the house pays and
//! holds a part of the shares, the family owns and runs.
use super::works::LocalWork;
use super::{above_keep, LocalRule};
use crate::agents::development::DevelopmentState;
use crate::agents::investing::{holder_house, house_holder, permille};
use crate::agents::investment::FacilityFounded;
use crate::agents::money_ledger::family_at_node;
use crate::agents::places::{allowed, project_kind};
use crate::agents::production::first_costs::FirstCosts;
use crate::agents::production::lines::GoodsUsed;
use crate::agents::recipe_profit::{RecipeSite, Terms};
use crate::agents::research::may_found;
use crate::agents::share_capital::{outstanding, ShareIssuer};
use crate::agents::sites::can_supply;
use crate::agents::state_projects::is_farm;
use crate::agents::state_projects::on_land::{NewLand, Opening};
use crate::agents::state_projects::on_tiles::FreeLand;
use crate::agents::{FacilityTable, NobleState, ShareTable};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::economy::mining_rights::Founder;
use crate::stats::{Account, TransferKind};
use crate::world::{
    NodeBanks, NodeTable, TileRoads, TileWorks, Work, WorkHolder, WorkKind, WorldState,
};
use crate::SimClock;
use fes_data::database::GameDatabase;
use fes_data::defs::FacilityDef;
use std::borrow::Cow;
use std::sync::Arc;

/// The place of a house as land for a farm.
#[derive(Clone, Copy)]
pub(super) struct FarmLand<'a> {
    land: NewLand<'a>,
    db: &'a GameDatabase,
    nodes: &'a NodeTable,
    house: i32,
    place: i32,
    nation: i32,
}

impl<'a> FarmLand<'a> {
    pub fn of(world: &'a WorldState, services: &'a Services, house: i32) -> Option<Self> {
        let nodes = services.get::<NodeTable>();
        let place = world.get::<NobleState>().seat_of(nodes, house)?;
        let nation = services.get::<NodeBanks>().nation_of(nodes, place);
        (nation >= 0).then_some(Self {
            land: NewLand { world, services },
            db: &services.database,
            nodes,
            house,
            place,
            nation,
        })
    }

    /// The one place where a kind of farm is admitted: the owner, a family of the place, may found
    /// it and the ground suits it.
    fn admits(&self, def: &FacilityDef) -> bool {
        let (world, place) = (self.land.world, self.place);
        let family = family_at_node(world, place);
        is_farm(def)
            && may_found(world, self.db, def, family, self.nation)
            && allowed(def, self.nodes, place)
    }

    /// The farm that the state would found here, by its rules, and what it costs until it is open.
    /// A field the state has planned here goes first (G7).
    pub fn next(&self) -> Option<(LocalWork, i64)> {
        let (world, services) = (self.land.world, self.land.services);
        let projects = &world.get::<DevelopmentState>().projects;
        let is_planned = projects
            .iter()
            .any(|p| p.kind == project_kind::FARMLAND && p.node == self.place);
        if is_planned
            || !self.land.has_room(self.place, self.facilities())
            || !can_supply(world, services, self.place, WorkKind::Farmland)
        {
            return None;
        }
        let free = FreeLand::of((world, services), self.nation, |place| place == self.place)?;
        let types = self.db.facilities.iter().filter(|def| self.admits(def));
        let best = self
            .land
            .dearest(self.place, types, Some(&free), Founder::Owner);
        let (def, tiles) = best?;
        let building = WorkKind::Farmland.price(&self.db.config, tiles.len());
        let price = building + self.opening(def)?.coins(world, self.db);
        let tile = tiles[0];
        Some((LocalWork::Farm { tile, def }, price))
    }

    fn facilities(&self) -> i32 {
        let facilities = self.land.world.get::<FacilityTable>();
        let levels = facilities.level.iter().zip(&facilities.node);
        let live = levels.filter(|&(&level, &node)| level > 0 && node == self.place);
        live.count() as i32
    }

    /// What it takes to open a farm of this type here now; `None` where it is not admitted or its
    /// seed cannot be bought.
    fn opening(&self, def: i32) -> Option<Opening> {
        let def = self.db.facilities.get(usize::try_from(def).ok()?)?;
        if !self.admits(def) {
            return None;
        }
        let first = self
            .land
            .first_costs(self.place, def.index, Founder::Owner)?;
        Some(self.opening_with(def.index, first))
    }

    fn opening_with(&self, def: i32, first: FirstCosts) -> Opening {
        Opening {
            node: self.place,
            def,
            owner: None,
            payer: Account::Noble(self.house),
            kind: TransferKind::Seeding,
            first,
        }
    }

    /// What the farm under way takes as it opens; seed that nobody sells today is left out.
    pub fn still_takes(&self) -> i64 {
        let def = self.land.world.get::<LocalRule>().farm[self.house as usize];
        if def < 0 {
            return 0;
        }
        let opening = self.opening(def);
        let opening = opening.unwrap_or_else(|| self.opening_with(def, FirstCosts::default()));
        opening.coins(self.land.world, self.db)
    }

    /// The profit of a year that an investor of the place would expect of the type.
    pub fn profit(&self, def: i32) -> i64 {
        let (world, services) = (self.land.world, self.land.services);
        let used = GoodsUsed::of(self.db, world.get());
        let at = (self.place, world.get::<SimClock>().turn);
        let site = RecipeSite::new((world, services), self.db, at, Cow::Owned(used));
        let recipe = self.db.starting_recipe(def);
        let def = &self.db.facilities[def as usize];
        site.weekly_gain(def, recipe, 1, Terms::PLAIN) * i64::from(WEEKS_PER_YEAR)
    }
}

/// Opens the farm that the house has built on the tile: it pays what the farm opens with and takes
/// its part of the shares. `None`, and nothing has changed, where the type is not admitted, its seed
/// cannot be bought or the house has too few coins above its keep.
pub fn open_farm(ctx: &mut SimContext, house: i32, tile: u32, def: i32) -> Option<usize> {
    let (db, turn) = (Arc::clone(&ctx.services.database), ctx.turn());
    let works = ctx.world.try_get::<TileWorks>()?;
    let at = works.find_begun(|work| {
        field_of(work) == Some(house) && work.tiles == [tile] && work.is_ready(turn)
    })?;
    let opening = FarmLand::of(&ctx.world, &ctx.services, house)?.opening(def)?;
    let coins = opening.coins(&ctx.world, &db);
    if above_keep(&ctx.world, &db.config, house) < coins {
        return None;
    }
    let (works, roads) = ctx.world.get2_mut::<TileWorks, TileRoads>();
    works.finish(at, roads);
    let f = opening.open((&mut ctx.world, &mut ctx.events), &ctx.services, turn + 1);
    let facility = f as i32;
    let shares = outstanding(&ctx.world, &db.config, ShareIssuer::Facility(facility));
    let part = permille(shares, db.config.dispositions.farm_share_permille) as i32;
    let table = ctx.world.get_mut::<ShareTable>();
    table.add(facility, house_holder(house), part);
    let rule = ctx.world.get_mut::<LocalRule>();
    let aside = &mut rule.set_aside[house as usize];
    *aside = (*aside - coins).max(0);
    rule.farm[house as usize] = -1;
    let group = ctx.world.get::<FacilityTable>().group[f];
    ctx.events.publish(FacilityFounded { facility, group });
    Some(f)
}

/// Whether a house founded it: only then does a house hold shares (G6). Such a farm issues no
/// shares to anyone else.
pub fn is_lords_farm(world: &WorldState, f: usize) -> bool {
    let shares = world.get::<ShareTable>();
    let mut rows = shares.facility.iter().zip(&shares.holder);
    rows.any(|(&of, &holder)| of == f as i32 && holder_house(holder).is_some())
}

/// The house that builds this field.
fn field_of(work: &Work) -> Option<i32> {
    match (work.kind, work.holder) {
        (WorkKind::Farmland, WorkHolder::House(house)) if !work.finished => Some(house),
        _ => None,
    }
}

/// The fields that houses have built and not opened: the house, the tile and the week they were
/// ready in, by house.
fn built(world: &WorldState, turn: i32) -> Vec<(i32, u32, i32)> {
    let works = world.try_get::<TileWorks>();
    let works = works.into_iter().flat_map(TileWorks::iter);
    let ready = works.filter(|work| work.is_ready(turn));
    let rows =
        ready.filter_map(|work| Some((field_of(work)?, *work.tiles.first()?, work.finished_by)));
    let mut rows: Vec<_> = rows.collect();
    rows.sort_unstable();
    rows
}

/// As a farm of the state, one that is built opens in the first week that has its seed and coins.
pub(super) fn open_built(ctx: &mut SimContext) {
    for (house, tile, _) in built(&ctx.world, ctx.turn()) {
        let def = ctx.world.get::<LocalRule>().farm[house as usize];
        open_farm(ctx, house, tile, def);
    }
}

/// Once a year: one that has waited since an earlier week is given up, as the state does.
pub(super) fn give_up_waiting(ctx: &mut SimContext) {
    let turn = ctx.turn();
    for (house, ..) in built(&ctx.world, turn)
        .into_iter()
        .filter(|&(.., since)| since < turn)
    {
        let works = ctx.world.get_mut::<TileWorks>();
        let at = works.find_begun(|work| field_of(work) == Some(house));
        works.give_up(at.expect("a field built and not opened"));
        ctx.world.get_mut::<LocalRule>().farm[house as usize] = -1;
    }
}

/// Whether each house that builds a field has the type of its farm, and no other has one.
pub(super) fn types_are_sound(world: &WorldState, db: &GameDatabase) -> bool {
    let farm = &world.get::<LocalRule>().farm;
    let works = world.try_get::<TileWorks>();
    let works = works.into_iter().flat_map(TileWorks::iter);
    let mut builds = vec![false; farm.len()];
    for house in works.filter_map(field_of) {
        let Some(of_house) = builds.get_mut(house as usize) else {
            return false;
        };
        *of_house = true;
    }
    farm.iter().zip(builds).all(|(&def, builds)| {
        let of_type = usize::try_from(def).ok();
        let of_type = of_type.and_then(|def| db.facilities.get(def));
        if builds {
            of_type.is_some_and(is_farm)
        } else {
            def == -1
        }
    })
}

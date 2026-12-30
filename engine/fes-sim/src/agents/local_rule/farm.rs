//! Farms that a house founds with a family of its place (dispositions design G6): the house pays and
//! holds a part of the shares, the family owns and runs.
use super::works::{LocalWork, Payback};
use super::{above_keep, LocalRule};
use crate::agents::development::DevelopmentState;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::eras::founding::{best_start, is_late, Start};
use crate::agents::investing::{holder_house, house_holder, permille};
use crate::agents::investment::FacilityFounded;
use crate::agents::money_ledger::family_at_node;
use crate::agents::places::{allowed, project_kind};
use crate::agents::production::first_costs::FirstCosts;
use crate::agents::production::lines::GoodsUsed;
use crate::agents::recipe_profit::RecipeSite;
use crate::agents::research::may_found;
use crate::agents::share_capital::{outstanding, ShareIssuer};
use crate::agents::sites::{can_supply, promised};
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
use fes_data::defs::{FacilityDef, Method};
use std::borrow::Cow;
use std::cell::OnceCell;
use std::sync::Arc;

/// The place of a house as land for a farm.
pub(super) struct FarmLand<'a> {
    land: NewLand<'a>,
    /// Its markets, by which a farm there earns.
    site: OnceCell<RecipeSite<'a>>,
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
            site: OnceCell::new(),
            db: &services.database,
            nodes,
            house,
            place,
            nation,
        })
    }

    /// Who will own the farm; -1 where the place has no family yet. One that is founded with the
    /// farm may use what a founder without a group may.
    fn family(&self) -> i32 {
        family_at_node(self.land.world, self.place)
    }

    /// The one place where a kind of farm is admitted: the owner, a family of the place, may found
    /// it and the ground suits it.
    fn admits(&self, def: &FacilityDef) -> bool {
        is_farm(def)
            && may_found(self.land.world, self.db, def, self.family(), self.nation)
            && allowed(def, self.nodes, self.place)
    }

    /// The farm of the type that the state would found here, by its rules, and what it costs until
    /// it is open. A field the state has planned here goes first (G7).
    pub fn next(&self) -> Option<(LocalWork, i64)> {
        let (world, services) = (self.land.world, self.land.services);
        let projects = &world.get::<DevelopmentState>().projects;
        let is_planned = projects
            .iter()
            .any(|p| p.kind == project_kind::FARMLAND && p.node == self.place);
        if is_planned
            || !self.land.has_room(self.place, self.facilities(), false)
            || !can_supply(world, services, self.place, WorkKind::Farmland)
        {
            return None;
        }
        let free = FreeLand::of((world, services), self.nation, |place| place == self.place)?;
        let types = self.db.facilities.iter().filter(|def| self.admits(def));
        let field = self.field_price();
        let starts = |def| self.start(def, field).is_some();
        let (def, tiles) = self.land.dearest(self.place, types, Some(&free), starts)?;
        let opening = self.opening(def, field)?;
        let price = field + opening.coins(world, self.db);
        let tile = tiles[0];
        Some((LocalWork::Farm { tile, def }, price))
    }

    fn facilities(&self) -> i32 {
        let facilities = self.land.world.get::<FacilityTable>();
        let levels = facilities.level.iter().zip(&facilities.node);
        let live = levels.filter(|&(&level, &node)| level > 0 && node == self.place);
        live.count() as i32
    }

    fn field_price(&self) -> i64 {
        WorkKind::Farmland.price(&self.db.config, 1)
    }

    /// How a farm of the type would start here now, while its field still takes `field` coins: of
    /// the methods open to its owner that the house can pay in full above its keep the best, for an
    /// extractor of those that pay for themselves in time if one does; else the first of the type,
    /// for which the house saves. `None` where nothing it starts with is sold.
    fn start(&self, def: &'a FacilityDef, field: i64) -> Option<Start> {
        let (world, db) = (self.land.world, self.db);
        let owner = Founder::Group(self.family());
        let new = self.land.facility(def, self.place, owner);
        let start = |method: Method| {
            let first = new.first_costs(method)?;
            let recipe = &db.recipes[method.recipe];
            let gain = self.site().weekly_gain(def, recipe, 1, new.terms(method));
            Some(Start {
                method,
                first,
                gain,
            })
        };
        let starts: Vec<Start> = new.methods().into_iter().filter_map(start).collect();
        let spare = above_keep(world, &db.config, self.house);
        let is_paid = |start: &Start| field + self.coins(def, start) <= spare;
        let paid = || starts.iter().copied().filter(is_paid);
        let ruling = world.get::<Dispositions>().ruler(self.house);
        let in_time = (ruling == Ruling::Extractor).then(|| {
            let is_in_time = |start: &Start| self.payback(def, start).is_in_time(&db.config);
            best_start(paid().filter(is_in_time))
        });
        let first = || starts.iter().copied().find(|s| !is_late(def, s.method));
        in_time
            .flatten()
            .or_else(|| best_start(paid()))
            .or_else(first)
    }

    /// What it takes to open the farm by this start.
    fn coins(&self, def: &FacilityDef, start: &Start) -> i64 {
        let opening = self.opening_with(def.index, start.method, start.first);
        opening.coins(self.land.world, self.db)
    }

    /// P-h, with the whole field in the price and the profit that an investor of the place would
    /// expect.
    fn payback(&self, def: &FacilityDef, start: &Start) -> Payback {
        let price = self.field_price() + self.coins(def, start);
        let profit = start.gain * i64::from(WEEKS_PER_YEAR);
        Payback::of_farm(price, profit, &self.db.config)
    }

    fn site(&self) -> &RecipeSite<'a> {
        self.site.get_or_init(|| {
            let (world, services) = (self.land.world, self.land.services);
            let used = GoodsUsed::of(self.db, world.get());
            let at = (self.place, world.get::<SimClock>().turn);
            RecipeSite::new((world, services), self.db, at, Cow::Owned(used))
        })
    }

    /// What it takes to open a farm of this type here now, by its `start`; `None` where it is not
    /// admitted or cannot start.
    fn opening(&self, def: i32, field: i64) -> Option<Opening> {
        let def = self.db.facilities.get(usize::try_from(def).ok()?)?;
        let start = self.admits(def).then(|| self.start(def, field))??;
        Some(self.opening_with(def.index, start.method, start.first))
    }

    fn opening_with(&self, def: i32, method: Method, first: FirstCosts) -> Opening {
        Opening {
            plot: None,
            node: self.place,
            def,
            method,
            owner: None,
            payer: Account::Noble(self.house),
            kind: TransferKind::Seeding,
            first,
        }
    }

    /// What the farm under way takes as it opens; seed that nobody sells today is left out.
    pub fn still_takes(&self) -> i64 {
        let world = self.land.world;
        let def = world.get::<LocalRule>().farm[self.house as usize];
        if def < 0 {
            return 0;
        }
        let opening = self.opening(def, promised(world, WorkHolder::House(self.house)));
        let opening = opening.unwrap_or_else(|| {
            let method = self.db.facilities[def as usize].methods[0];
            self.opening_with(def, method, FirstCosts::default())
        });
        opening.coins(world, self.db)
    }

    /// P-h of the farm that `next` means by this type.
    pub fn payback_of(&self, def: i32) -> Option<Payback> {
        let def = &self.db.facilities[def as usize];
        let start = self.start(def, self.field_price())?;
        Some(self.payback(def, &start))
    }
}

/// Opens the farm that the house has built on the tile: it pays what the farm opens with and takes
/// its part of the shares. The method is chosen in this week. `None`, and nothing has changed, where
/// the type is not admitted, its seed cannot be bought or the house has too few coins above its keep.
pub fn open_farm(ctx: &mut SimContext, house: i32, tile: u32, def: i32) -> Option<usize> {
    let (db, turn) = (Arc::clone(&ctx.services.database), ctx.turn());
    let works = ctx.world.try_get::<TileWorks>()?;
    let at = works.find_begun(|work| {
        field_of(work) == Some(house) && work.tiles == [tile] && work.is_ready(turn)
    })?;
    let opening = FarmLand::of(&ctx.world, &ctx.services, house)?.opening(def, 0)?;
    let coins = opening.coins(&ctx.world, &db);
    if above_keep(&ctx.world, &db.config, house) < coins {
        return None;
    }
    let (works, roads) = ctx.world.get2_mut::<TileWorks, TileRoads>();
    works.finish(at, roads);
    let f = opening.open((&mut ctx.world, &mut ctx.events), &ctx.services, turn);
    let facility = f as i32;
    ctx.world.get_mut::<TileWorks>().get_mut(at).facility = facility;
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

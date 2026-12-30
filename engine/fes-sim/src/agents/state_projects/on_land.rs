//! What a state and a house share when they found a facility on new land (dispositions design G6):
//! the room of a place, the choice of a type and the opening.
use super::on_tiles::FreeLand;
use super::*;
use crate::world::{NodeSpecialties, Work, WorkHolder};
use fes_data::defs::Method;

/// The land as whoever founds there sees it.
#[derive(Clone, Copy)]
pub(crate) struct NewLand<'a> {
    pub world: &'a WorldState,
    pub services: &'a Services,
}

impl<'a> NewLand<'a> {
    /// Whether the place, with its live `facilities`, takes one more (DEC-135). What a house builds
    /// there has its room already.
    pub fn has_room(self, place: i32, facilities: i32, renewing: bool) -> bool {
        let config = &self.services.database.config;
        let development = self.world.get::<DevelopmentState>();
        let of_house = |work: &&Work| {
            !work.finished && work.from == place && matches!(work.holder, WorkHolder::House(_))
        };
        let works = self.world.try_get::<TileWorks>();
        let begun = works.map_or(0, |works| {
            let on_land = works.iter().filter(|work| work.kind.is_on_land());
            on_land.filter(of_house).count() as i32
        });
        let coming = begun + development.land_projects_at(place);
        let replacing = self
            .world
            .get::<LandState>()
            .closed
            .iter()
            .filter(|p| p.node == place && p.reserved)
            .count() as i32;
        (renewing
            || development.land_level[place as usize] + coming - replacing < config.state_land_max)
            && facilities + coming < config.state_max_per_node
    }

    /// Of these types the one whose output is dearest at the place, and the tiles it takes there. A
    /// type without a fitting tile, or that finds nothing to start with, drops out.
    pub fn dearest<'d>(
        self,
        place: i32,
        types: impl Iterator<Item = &'d FacilityDef>,
        free: Option<&FreeLand>,
        starts: impl Fn(&'d FacilityDef) -> bool,
    ) -> Option<(i32, Vec<u32>)> {
        let mut best: Option<(i64, i32, Vec<u32>)> = None;
        for def in types {
            let Some(tiles) = FreeLand::tiles_for(free, place, def) else {
                continue;
            };
            if !starts(def) {
                continue;
            }
            let ratio = self.output_dearness(place, def);
            if best.as_ref().is_none_or(|&(most, ..)| ratio > most) {
                best = Some((ratio, def.index, tiles));
            }
        }
        best.map(|(_, def, tiles)| (def, tiles))
    }

    /// A facility of the type that is not open yet.
    pub fn facility(self, def: &'a FacilityDef, place: i32, founder: Founder) -> NewWorkshop<'a> {
        let reads = (self.world, &*self.services.database, self.services);
        NewWorkshop::founded(reads, def, place, founder)
    }

    fn output_dearness(self, node: i32, def: &FacilityDef) -> i64 {
        let (db, markets) = (&self.services.database, self.world.get::<MarketStore>());
        let specialties = self.services.get::<NodeSpecialties>();
        let mut ratio = 0i64;
        for line in &db.recipes[def.method(db.era()).recipe].outputs {
            if specialties.is_specialty(node, line.good.base_index()) {
                ratio += 1000;
            }
            if let Some(cell) = markets.try_find_cell(node as usize, line.good.0) {
                let usual = i64::from(markets.good_usual_price[line.good.0 as usize]).max(1);
                ratio += i64::from(markets.price[cell]) * 1000 / usual;
            }
        }
        ratio
    }
}

/// A facility that opens on new land, and who pays what it opens with.
pub(crate) struct Opening {
    pub node: i32,
    pub def: i32,
    pub method: Method,
    /// `None`: the family of the place.
    pub owner: Option<i32>,
    pub payer: Account,
    pub kind: TransferKind,
    pub first: FirstCosts,
    pub plot: Option<plots::Plot>,
}

impl Opening {
    /// Its starting cash, its first costs, and the stake of a family where the place has none.
    pub fn coins(&self, world: &WorldState, db: &GameDatabase) -> i64 {
        self.cash(db) + self.stake(world, db) + self.plot.map_or(0, plots::Plot::cost)
    }

    fn stake(&self, world: &WorldState, db: &GameDatabase) -> i64 {
        if family_at_node(world, self.node) >= 0 {
            return 0;
        }
        db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize]
    }

    fn cash(&self, db: &GameDatabase) -> i64 {
        let tier = db.facilities[self.def as usize].tier;
        db.config.facility_start_cash[tier as usize] + self.first.total()
    }

    /// The payer has the `coins` and `first` was quoted this week, `turn`. Returns the new facility,
    /// which works from the next week on.
    pub fn open(
        self,
        (world, events): (&mut WorldState, &mut EventBus),
        services: &Services,
        turn: i32,
    ) -> usize {
        let (db, node) = (&services.database, self.node as usize);
        if self.plot.is_none() {
            world.get_mut::<DevelopmentState>().land_level[node] += 1;
            let land = world.get_mut::<LandState>();
            land.plots[node] += 1; // new land is opened for it (DEC-128)
            land.used[node] += 1;
        }
        let family = self.family(world, db);
        let new = NewFacility {
            node: self.node,
            def_index: self.def,
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: self.method.era,
            method_turn: method_turn(&db.facilities[self.def as usize], self.method, turn),
        };
        let id = founding::found(world, services, new);
        world.get_mut::<FacilityTable>().group[id] = self.owner.unwrap_or(family);
        let (row, cash) = (Account::Facility(id as i32), self.cash(db));
        transfer(world, self.payer, row, cash, self.kind);
        if let Some(right) = self.first.buy(world, (db, services), id, turn + 1) {
            events.publish(right);
        }
        id
    }

    /// A family must exist to run it or to buy it at auction. The payer stakes a new one, as
    /// nothing else made its coins.
    fn family(&self, world: &mut WorldState, db: &GameDatabase) -> i32 {
        let family = family_at_node(world, self.node);
        if family >= 0 {
            return family;
        }
        let coins = self.stake(world, db);
        let groups = world.get_mut::<GroupTable>();
        let family = groups.add(KIND_PRIVATE_ENTERPRISE, self.node, -1, 0, false);
        let stake = transfer(world, self.payer, Account::Group(family), coins, self.kind);
        let statements = &mut world.group_statements;
        statements.record_founding(family as usize, stake, self.kind, false);
        family
    }
}

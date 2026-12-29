//! What a state and a house share when they found a facility on new land (dispositions design G6):
//! the room of a place, the choice of a type and the opening.
use super::on_tiles::FreeLand;
use super::*;
use crate::world::{NodeSpecialties, Work, WorkHolder};

/// The land as whoever founds there sees it.
#[derive(Clone, Copy)]
pub(crate) struct NewLand<'a> {
    pub world: &'a WorldState,
    pub services: &'a Services,
}

impl<'a> NewLand<'a> {
    /// Whether the place, with its live `facilities`, takes one more (DEC-135). What a house builds
    /// there has its room already.
    pub fn has_room(self, place: i32, facilities: i32) -> bool {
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
        development.land_level[place as usize] + begun < config.state_land_max
            && facilities + begun + development.land_projects_at(place) < config.state_max_per_node
    }

    /// Of these types the one whose output is dearest at the place, and the tiles it takes there. A
    /// type without a fitting tile, or whose seed or right cannot be bought, drops out.
    pub fn dearest<'d>(
        self,
        place: i32,
        types: impl Iterator<Item = &'d FacilityDef>,
        free: Option<&FreeLand>,
        founder: Founder,
    ) -> Option<(i32, Vec<u32>)> {
        let mut best: Option<(i64, i32, Vec<u32>)> = None;
        for def in types {
            let Some(tiles) = FreeLand::tiles_for(free, place, def) else {
                continue;
            };
            if self.first_costs(place, def.index, founder).is_none() {
                continue;
            }
            let ratio = self.output_dearness(place, def);
            if best.as_ref().is_none_or(|&(most, ..)| ratio > most) {
                best = Some((ratio, def.index, tiles));
            }
        }
        best.map(|(_, def, tiles)| (def, tiles))
    }

    /// What a facility of the type buys as it opens there; `None` while it cannot be bought.
    pub fn first_costs(self, place: i32, def: i32, founder: Founder) -> Option<FirstCosts> {
        let db = &self.services.database;
        let site = SeedSite::new_at(self.world, place, def, db.starting_method(def));
        let method = db.facilities[def as usize].methods[0];
        FirstCosts::quote(self.world, (db, self.services), site, method, founder)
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
                let base = i64::from(markets.good_base_price[line.good.0 as usize]).max(1);
                ratio += i64::from(markets.price[cell]) * 1000 / base;
            }
        }
        ratio
    }
}

/// A facility that opens on new land, and who pays what it opens with.
pub(crate) struct Opening {
    pub node: i32,
    pub def: i32,
    /// `None`: the family of the place.
    pub owner: Option<i32>,
    pub payer: Account,
    pub kind: TransferKind,
    pub first: FirstCosts,
}

impl Opening {
    /// Its starting cash, its first costs, and the stake of a family where the place has none.
    pub fn coins(&self, world: &WorldState, db: &GameDatabase) -> i64 {
        self.cash(db) + self.stake(world, db)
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

    /// The payer has the `coins` and `first` was quoted this week. Returns the new facility, which
    /// works from the week `opens`.
    pub fn open(
        self,
        (world, events): (&mut WorldState, &mut EventBus),
        services: &Services,
        opens: i32,
    ) -> usize {
        let (db, node) = (&services.database, self.node as usize);
        world.get_mut::<DevelopmentState>().land_level[node] += 1;
        let land = world.get_mut::<LandState>();
        land.plots[node] += 1; // new land is opened for it (DEC-128)
        land.used[node] += 1;
        let family = self.family(world, db);
        let new = NewFacility {
            node: self.node,
            def_index: self.def,
            owner: OWNER_NPC,
            mode: MODE_AUTOMATED,
            level: 1,
            efficiency: Fx::ONE,
            cash: 0,
            method: db.starting_method(self.def),
            method_turn: -1,
        };
        let id = founding::found(world, services, new);
        world.get_mut::<FacilityTable>().group[id] = self.owner.unwrap_or(family);
        let (row, cash) = (Account::Facility(id as i32), self.cash(db));
        transfer(world, self.payer, row, cash, self.kind);
        if let Some(right) = self.first.buy(world, (db, services), id, opens) {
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
        statements.record_founding(family as usize, stake, self.kind);
        family
    }
}

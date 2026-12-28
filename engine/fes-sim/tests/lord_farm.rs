//! Farms that a house founds with a family of its place (dispositions design G6, plan P-h).
use crate::common::land::{LandMap, MIDDLE, VILLAGE};
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, coin_gap};
use crate::lord_works::{paid, Manor, EXTRACTOR, IMPROVER, KEEP, WAY};
use fes_sim::agents::asset_prices::households_holder;
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::investing::house_holder;
use fes_sim::agents::investment::FacilityFounded;
use fes_sim::agents::local_rule::farm::{is_lords_farm, open_farm};
use fes_sim::agents::local_rule::works::{LocalWork, Payback};
use fes_sim::agents::local_rule::{LocalRule, LocalRuleSystem};
use fes_sim::agents::money_ledger::family_at_node;
use fes_sim::agents::private_banks::fund::FundTable;
use fes_sim::agents::production::bankruptcy::go_bankrupt;
use fes_sim::agents::production::upkeep::pay_holders;
use fes_sim::agents::roads::RoadBuilt;
use fes_sim::agents::share_capital::{lent_share_limit, listing_room, with_desk, ShareIssuer};
use fes_sim::agents::{
    AuctionTable, DevelopmentState, FacilityTable, GroupTable, IncomeTaxState, ShareTable,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable, TileWorks, Work, WorkHolder, WorkKind};
use fes_sim::Simulation;
use std::sync::Arc;

/// What a farm opens with, and a family that is new.
const START: i64 = 50_000;
const STAKE: i64 = 100_000;
const COST: i64 = 40_000;
/// Four tenths of the 100 shares of a facility.
const PART: i32 = 40;

/// The house of a village is an improver whose people lack food, and every market has what a grain
/// farm takes.
struct Fields {
    manor: Manor,
    tile: u32,
    def: i32,
}

impl Fields {
    fn new() -> Self {
        Self::with(&[])
    }

    fn with(rows: &[&str]) -> Self {
        let works = ["state.project_weeks,4", "state.farmland_cost,40000"];
        Self::at(&LandMap::new(&[&works, rows].concat()), VILLAGE)
    }

    fn at(map: &LandMap, place: &str) -> Self {
        let mut manor = Manor::of(map, place, IMPROVER);
        for good in ["grain", "lumber", "hand_tools"] {
            manor.stock_of(good);
        }
        manor.world_mut::<LocalRule>().supply_last.fill(899);
        let Some((LocalWork::Farm { tile, def }, _)) = manor.choice() else {
            panic!("a farm");
        };
        Self { manor, tile, def }
    }

    fn world<C: fes_sim::world::Component>(&self) -> &C {
        self.manor.sim.world().get()
    }

    fn kind(&self) -> Option<WorkKind> {
        self.manor.choice().map(|(work, _)| match work {
            LocalWork::Farm { .. } => WorkKind::Farmland,
            LocalWork::Road { .. } => WorkKind::Paving,
        })
    }

    fn price(&self) -> i64 {
        self.manor.choice().expect("a work").1
    }

    fn family(&self) -> i32 {
        family_at_node(self.manor.sim.world(), self.manor.place)
    }

    fn open(&mut self) -> Option<usize> {
        let (house, tile, def) = (self.manor.house, self.tile, self.def);
        open_farm(self.manor.sim.context_mut(), house, tile, def)
    }

    /// The house has built its field.
    fn build(&mut self) {
        let (holder, place) = (WorkHolder::House(self.manor.house), self.manor.place);
        let work = self.manor.paving(holder, place, &[self.tile], 0);
        let kind = WorkKind::Farmland;
        let field = Work { kind, ..work };
        self.manor.world_mut::<TileWorks>().begin(field);
    }

    /// The farm of a house with plenty of coins.
    fn opened(&mut self) -> usize {
        self.build();
        self.manor.spare(1_000_000);
        self.open().expect("a farm")
    }

    /// Who holds shares of `f` beside its owner.
    fn holders(&self, f: usize) -> Vec<(i32, i32)> {
        let shares = self.world::<ShareTable>();
        let of_f = |r: &usize| shares.facility[*r] == f as i32;
        let rows = (0..shares.count()).filter(of_f);
        rows.map(|r| (shares.holder[r], shares.count[r])).collect()
    }

    fn rule(&mut self) {
        run_alone(&mut LocalRuleSystem, self.manor.sim.context_mut()).unwrap();
    }

    /// Four weeks of its site; the farm is not opened yet.
    fn built(&mut self) {
        let price = self.price();
        self.manor.set_aside(price);
        assert_eq!(self.manor.review(price), price);
        (0..4).for_each(|_| {
            self.manor.week();
        });
    }

    fn set_cash(&mut self, f: usize, coins: i64) {
        self.manor.world_mut::<FacilityTable>().cash[f] = coins;
    }

    fn set_family_cash(&mut self, coins: i64) {
        let family = self.family() as usize;
        self.manor.world_mut::<GroupTable>().cash[family] = coins;
    }

    /// The bank sells the farm today to the player, who bids this much.
    fn sell(&mut self, f: usize, bid: i64) {
        let turn = self.manor.sim.turn();
        let auctions = self.manor.world_mut::<AuctionTable>();
        let row = auctions.facility.iter().position(|&of| of == f as i32);
        let row = row.expect("an auction");
        auctions.closes_turn[row] = turn;
        (auctions.reserve_price[row], auctions.player_bid[row]) = (bid, bid);
        run_alone(&mut BankSystem, self.manor.sim.context_mut()).unwrap();
        assert_eq!(self.world::<AuctionTable>().count(), 0);
    }
}

#[test]
fn the_family_owns_and_the_house_holds_four_tenths() {
    let mut fields = Fields::new();
    let (family, place) = (fields.family(), fields.manor.place);
    assert!(family >= 0);
    let f = fields.opened();
    let facilities = fields.world::<FacilityTable>();
    let owner = (facilities.group[f], facilities.owner[f]);
    assert_eq!(owner, (family, OWNER_NPC));
    let kind = (facilities.def_index[f], facilities.level[f]);
    assert_eq!((facilities.node[f], kind), (place, (fields.def, 1)));
    assert_eq!(facilities.cash[f], START, "the seed is bought");
    let house = house_holder(fields.manor.house);
    assert_eq!(fields.holders(f), [(house, PART)]);
    let world = fields.manor.sim.world();
    assert!(is_lords_farm(world, f) && !is_lords_farm(world, 0));
}

#[test]
fn a_place_without_a_family_gets_one() {
    let mut fields = Fields::new();
    let (place, elsewhere) = (fields.manor.place, fields.manor.place + 1);
    let groups = fields.manor.world_mut::<GroupTable>();
    for node in groups.node.iter_mut().filter(|node| **node == place) {
        *node = elsewhere;
    }
    let (count, price) = (groups.count(), fields.price());
    let f = fields.opened();
    let family = count as i32;
    assert_eq!(fields.family(), family);
    assert_eq!(fields.world::<GroupTable>().cash[count], STAKE);
    assert_eq!(fields.world::<FacilityTable>().group[f], family);
    let spent = KEEP + 1_000_000 - fields.manor.cash();
    assert_eq!(spent, price - COST, "all but the site");
}

#[test]
fn dividends_reach_the_house() {
    let mut fields = Fields::new();
    let f = fields.opened();
    fields.set_family_cash(1_000_000);
    let had = fields.manor.cash();
    let ctx = fields.manor.sim.context_mut();
    let books = ctx.world.get_mut::<IncomeTaxState>();
    books.facility_dividends.resize(f + 1, 0);
    books.facility_dividends[f] = 1_000;
    let db = Arc::clone(&ctx.services.database);
    let nodes = ctx.services.get::<NodeTable>().clone();
    let banks = ctx.services.get::<NodeBanks>().clone();
    let offers = (&mut BondOffers::default(), 0);
    pay_holders(&mut ctx.world, &nodes, &banks, &db, &[(f, 0)], offers);
    let house = Account::Noble(fields.manor.house);
    let records = fields.manor.sim.world().journal.records().iter();
    let to_house: Vec<_> = records.filter(|r| r.payee == house).copied().collect();
    assert_eq!(paid(&to_house, TransferKind::Dividend), 400);
    assert_eq!(fields.manor.cash() - had, 400);
}

/// The same shares in the hands of the people would leave room for more.
#[test]
fn the_farm_lists_no_shares_and_buys_none_back() {
    let sold = |of_house: bool| {
        let mut fields = Fields::new();
        let f = fields.opened();
        if !of_house {
            let shares = fields.manor.world_mut::<ShareTable>();
            let row = shares.facility.iter().position(|&of| of == f as i32);
            shares.holder[row.unwrap()] = households_holder(0);
        }
        fields.manor.world_mut::<FundTable>().coins.fill(1_000_000);
        let (world, services) = {
            let ctx = fields.manor.sim.context();
            (&ctx.world, &ctx.services)
        };
        let config = &services.database.config;
        let lent = lent_share_limit(world, config, ShareIssuer::Facility(f as i32));
        let room = listing_room(world, config, f);
        let before = fields.holders(f);
        let ctx = fields.manor.sim.context_mut();
        let raised = with_desk(ctx, |desk| {
            let raised = desk.paid_issue_facility(f, (Account::Facility(f as i32), 10_000));
            desk.buy_back_facilities();
            raised
        });
        assert!(!of_house || fields.holders(f) == before);
        (lent > 0, room, raised > 0)
    };
    assert_eq!(sold(true), (false, 0, false));
    assert_eq!(sold(false), (true, 9, true));
}

#[test]
fn a_closed_farm_takes_the_row_with_it() {
    let mut fields = Fields::with(&["facility.close_loss_years,1"]);
    let f = fields.opened();
    set_turn(&mut fields.manor.sim, 1);
    run_alone(&mut IncomeTaxSystem, fields.manor.sim.context_mut()).unwrap();
    // It has less than when the year began.
    fields.manor.world_mut::<IncomeTaxState>().facility_start[f] += 1;
    let had = fields.manor.cash();
    set_turn(&mut fields.manor.sim, 52);
    run_alone(&mut IncomeTaxSystem, fields.manor.sim.context_mut()).unwrap();
    assert_eq!(fields.world::<FacilityTable>().level[f], 0);
    assert_eq!(fields.holders(f), []);
    assert_eq!(fields.manor.cash() - had, START * 4 / 10);
}

#[test]
fn an_auctioned_farm_takes_the_row_with_it() {
    let mut fields = Fields::new();
    let f = fields.opened();
    fields.manor.world_mut::<FacilityTable>().owner[f] = OWNER_BANK;
    let auctions = fields.manor.world_mut::<AuctionTable>();
    auctions.facility.push(f as i32);
    auctions.lender.push(0);
    auctions.closes_turn.push(0);
    auctions.reserve_price.push(0);
    auctions.player_bid.push(0);
    auctions.for_player_loan.push(0);
    let had = fields.manor.cash();
    fields.sell(f, 1_000);
    assert_eq!(fields.holders(f), []);
    assert_eq!(fields.manor.cash() - had, 400);
}

#[test]
fn a_bankrupt_farm_goes_to_auction_with_the_row() {
    let mut fields = Fields::new();
    let f = fields.opened();
    let row = fields.holders(f);
    fields.set_cash(f, 0);
    fields.set_family_cash(0);
    go_bankrupt(fields.manor.sim.context_mut(), f);
    assert_eq!(fields.world::<FacilityTable>().owner[f], OWNER_BANK);
    assert_eq!(fields.holders(f), row, "until it is sold");
    fields.sell(f, 1_000);
    assert_eq!(fields.holders(f), []);
}

/// The farm owes more than it is worth, and its family has nothing.
#[test]
fn the_house_loses_no_more_than_it_put_in() {
    let mut fields = Fields::new();
    let f = fields.opened();
    let had = fields.manor.cash();
    fields.set_cash(f, -30_000);
    fields.set_family_cash(0);
    go_bankrupt(fields.manor.sim.context_mut(), f);
    let (payer, family) = (Account::BankReserve(0), Account::Group(fields.family()));
    with_desk(fields.manor.sim.context_mut(), |desk| {
        desk.write_off_facility(f, payer, (0, 0), family)
    });
    assert_eq!(fields.holders(f), []);
    assert_eq!(fields.manor.cash(), had);
}

#[test]
fn coins_are_conserved_when_a_farm_opens() {
    let mut fields = Fields::new();
    let price = fields.price();
    fields.manor.set_aside(price);
    fields.manor.spare(1_000_000);
    let gap = coin_gap(&fields.manor.sim);
    fields.opened();
    assert_eq!(coin_gap(&fields.manor.sim), gap);
    let spent = KEEP + 1_000_000 - fields.manor.cash();
    assert!(spent > START, "its cash and the seed");
    assert_eq!((spent, fields.manor.aside()), (price - COST, COST));
}

#[test]
fn a_house_builds_a_farm_week_by_week_and_opens_it() {
    let mut fields = Fields::new();
    let (price, house) = (fields.price(), WorkHolder::House(fields.manor.house));
    assert_eq!(fields.manor.review(price - 1), price * 8 / 10 - 1);
    assert!(fields.manor.work().is_none());
    assert_eq!(fields.manor.review(price + 5_000), price);
    let work = fields.manor.work().expect("a work").clone();
    assert_eq!((work.kind, work.holder), (WorkKind::Farmland, house));
    assert_eq!(work.tiles, [fields.tile]);
    assert_eq!(
        (work.from, work.to),
        (fields.manor.place, fields.manor.place)
    );
    let count = fields.world::<FacilityTable>().count();
    let (gap, level) = (coin_gap(&fields.manor.sim), fields.land_level());
    for week in 1..=4 {
        assert_eq!(
            fields.world::<FacilityTable>().count(),
            count,
            "week {week}"
        );
        assert_saved_and_loaded(&fields.manor.sim);
        fields.manor.week();
        fields.rule();
    }
    let world = fields.manor.sim.world();
    assert!(is_lords_farm(world, count) && fields.manor.work().unwrap().finished);
    assert_eq!(fields.land_level(), level + 1);
    assert_eq!(coin_gap(&fields.manor.sim), gap);
    assert_saved_and_loaded(&fields.manor.sim);
    let [facility, group] = [count as i32, fields.family()];
    let founded = fields.manor.events::<FacilityFounded>();
    assert_eq!(founded, [FacilityFounded { facility, group }]);
    assert_eq!(fields.manor.events::<RoadBuilt>(), []);
    assert!(fields.manor.week().is_empty(), "a field has no upkeep");
}

impl Fields {
    fn land_level(&self) -> i32 {
        self.world::<DevelopmentState>().land_level[self.manor.place as usize]
    }
}

/// As a farm of the state does.
#[test]
fn a_built_farm_waits_for_its_seed_and_its_coins_until_the_next_year() {
    let mut fields = Fields::new();
    fields.built();
    let count = fields.world::<FacilityTable>().count();
    let is_open = |fields: &mut Fields| {
        fields.rule();
        fields.world::<FacilityTable>().count() > count
    };
    let shelves = fields.world::<MarketStore>().clone();
    fields.clear_shelves();
    fields.manor.spare(1_000_000);
    assert!(!is_open(&mut fields), "no seed");
    *fields.manor.world_mut::<MarketStore>() = shelves;
    fields.manor.spare(START);
    assert!(!is_open(&mut fields), "too few coins above the keep");
    assert!(fields.manor.work().is_some());
    let mut late = Simulation::load(
        (*fields.manor.sim.context().services.database).clone(),
        (*fields.manor.sim.context().services.map).clone(),
        &fields.manor.sim.save(),
    )
    .unwrap();
    fields.manor.spare(1_000_000);
    assert!(is_open(&mut fields));

    set_turn(&mut late, 104);
    run_alone(&mut LocalRuleSystem, late.context_mut()).unwrap();
    let begun = late.world().get::<TileWorks>().sites().count();
    assert_eq!(begun, 0, "it gives the field up");
    assert_saved_and_loaded(&late);
}

/// A town has no fields.
#[test]
fn the_house_of_a_town_founds_no_farm() {
    let mut town = Manor::of(&LandMap::new(&[]), MIDDLE, IMPROVER);
    town.stock_of("grain");
    town.world_mut::<LocalRule>().supply_last.fill(899);
    assert_eq!(town.next().map(|(tiles, _)| tiles), Some(WAY.to_vec()));
}

#[test]
fn an_improver_builds_a_farm_where_food_is_short() {
    let mut fields = Fields::new();
    assert_eq!(fields.kind(), Some(WorkKind::Farmland));
    fields.manor.world_mut::<LocalRule>().supply_last.fill(900);
    assert_eq!(fields.kind(), Some(WorkKind::Paving), "they have enough");
}

/// Another type takes the place of one whose seed nobody sells, as for the state.
#[test]
fn a_farm_whose_seed_is_not_sold_drops_out() {
    let mut fields = Fields::new();
    fields.clear_shelves();
    let next = fields.manor.choice().map(|(work, _)| work);
    let is_same = matches!(next, Some(LocalWork::Farm { def, .. }) if def == fields.def);
    assert!(!is_same, "{next:?}");
}

/// The caps of the state: so many fields and so many facilities at a place.
#[test]
fn a_farm_needs_room_at_the_place() {
    let mut fields = Fields::new();
    let place = fields.manor.place as usize;
    let most = fields
        .manor
        .sim
        .context()
        .services
        .database
        .config
        .state_land_max;
    fields.manor.world_mut::<DevelopmentState>().land_level[place] = most;
    assert_eq!(fields.kind(), Some(WorkKind::Paving));
    fields.manor.world_mut::<DevelopmentState>().land_level[place] = most - 1;
    assert_eq!(fields.kind(), Some(WorkKind::Farmland));
}

#[test]
fn only_an_admitted_farm_on_a_built_field_opens() {
    let mut fields = Fields::new();
    fields.manor.spare(1_000_000);
    assert_eq!(fields.open(), None, "nothing is built");
    fields.build();
    let (def, tile, before) = (fields.def, fields.tile, fields.manor.sim.world_hash());
    let database = Arc::clone(&fields.manor.sim.context().services.database);
    let types = database.facilities.iter();
    let of = |key: &str| types.clone().find(|def| def.key == key).unwrap().index;
    for other in ["mine", "mill", "fishery"].map(of) {
        fields.def = other;
        assert_eq!(fields.open(), None, "type {other}");
    }
    (fields.def, fields.tile) = (def, WAY[1]);
    assert_eq!(fields.open(), None, "its field is elsewhere");
    fields.tile = tile;
    assert_eq!(fields.manor.sim.world_hash(), before, "nothing has changed");
    fields.manor.spare(START);
    let poor = fields.manor.sim.world_hash();
    assert_eq!(fields.open(), None, "it lives off its keep");
    assert_eq!(fields.manor.sim.world_hash(), poor);
    fields.manor.spare(1_000_000);
    assert!(fields.open().is_some());
}

/// P-h: four tenths of a profit of 1,000 a year are 3,200 in 8 years. Only the house of a town takes
/// a toll.
#[test]
fn an_extractor_takes_what_pays_for_itself_sooner() {
    let database = Arc::clone(&Fields::new().manor.sim.context().services.database);
    let config = &database.config;
    assert!(Payback::of_farm(3_200, 1_000, config).is_in_time(config));
    assert!(!Payback::of_farm(3_201, 1_000, config).is_in_time(config));
    assert!(
        !Payback::of_farm(0, 0, config).is_in_time(config),
        "no profit"
    );

    let kind = |tolls: i64, price: Option<i32>| {
        let mut fields = Fields::at(&LandMap::new(&[]).fertile(), MIDDLE);
        fields
            .manor
            .world_mut::<Dispositions>()
            .ruling
            .fill(EXTRACTOR);
        fields.manor.world_mut::<LocalRule>().toll_last.fill(tolls);
        if let Some(price) = price {
            fields.manor.world_mut::<MarketStore>().price.fill(price);
        }
        fields.kind()
    };
    assert_eq!(kind(0, None), Some(WorkKind::Farmland));
    assert_eq!(kind(10_000_000_000, None), Some(WorkKind::Paving));
    assert_eq!(kind(0, Some(1)), None, "its crop is worth nothing");
    assert_eq!(kind(10_000_000_000, Some(1)), Some(WorkKind::Paving));
}

#[test]
fn a_site_given_up_takes_its_type_with_it() {
    let mut fields = Fields::new();
    let (price, house) = (fields.price(), fields.manor.house as usize);
    fields.manor.set_aside(price);
    fields.manor.review(price);
    assert_eq!(fields.world::<LocalRule>().farm[house], fields.def);
    fields.manor.spare(-KEEP);
    for _ in 0..52 {
        fields.manor.week();
    }
    assert!(fields.manor.work().is_none());
    assert_eq!(fields.world::<LocalRule>().farm[house], -1);
    assert_saved_and_loaded(&fields.manor.sim);
}

#[test]
fn a_farm_under_way_needs_a_farm_type_to_load() {
    let mut fields = Fields::new();
    fields.built();
    let (place, def) = (fields.manor.house as usize, fields.def);
    let services = &fields.manor.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mine = db.facilities.iter().find(|def| def.key == "mine");
    let mut loads = |def: i32| {
        fields.manor.world_mut::<LocalRule>().farm[place] = def;
        Simulation::load(db.clone(), map.clone(), &fields.manor.sim.save()).is_ok()
    };
    assert!(loads(def));
    for wrong in [-2, -1, mine.unwrap().index, 1_000] {
        assert!(!loads(wrong), "type {wrong}");
    }
}

impl Fields {
    /// No market has anything to sell.
    fn clear_shelves(&mut self) {
        let cells = self.world::<MarketStore>().cell_good.len();
        for cell in 0..cells {
            crate::common::set_market_offer(&mut self.manor.sim, cell, 0);
        }
    }
}

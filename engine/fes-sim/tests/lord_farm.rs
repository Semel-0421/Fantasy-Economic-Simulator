//! Farms that a house founds with a family of its place (dispositions design G6, plan P-h).
use crate::common::eras::{know_all, mid, shelve};
use crate::common::fiscal::systems_in;
use crate::common::land::{LandMap, MIDDLE, VILLAGE};
use crate::common::metals::set_turn;
use crate::common::{assert_saved_and_loaded, coin_gap};
use crate::lord_works::{paid, Manor, EXTRACTOR, IMPROVER, KEEP, WAY};
use fes_data::EraSpan;
use fes_sim::agents::asset_prices::{asking_price, households_holder, Refs};
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::development::StateProject;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::facilities::{OWNER_BANK, OWNER_NPC, OWNER_PLAYER};
use fes_sim::agents::income_tax::IncomeTaxSystem;
use fes_sim::agents::investing::house_holder;
use fes_sim::agents::investment::FacilityFounded;
use fes_sim::agents::local_rule::farm::{is_lords_farm, open_farm};
use fes_sim::agents::local_rule::works::{LocalWork, Payback};
use fes_sim::agents::local_rule::{LocalRule, LocalRuleSystem};
use fes_sim::agents::money_ledger::family_at_node;
use fes_sim::agents::places::project_kind;
use fes_sim::agents::private_banks::fund::FundTable;
use fes_sim::agents::production::bankruptcy::go_bankrupt;
use fes_sim::agents::production::upkeep::pay_holders;
use fes_sim::agents::roads::RoadBuilt;
use fes_sim::agents::share_capital::{
    lent_share_limit, listing_room, outstanding, with_desk, ShareCapital, ShareIssuer,
};
use fes_sim::agents::{
    AuctionTable, DevelopmentState, FacilityTable, GroupTable, IncomeTaxState, NpcLoanTable,
    PlayerState, ShareTable,
};
use fes_sim::commands::facility::BuyFacility;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable, TileWorks, Work, WorkHolder, WorkKind};
use fes_sim::{Command, CommandResult, Simulation};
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
        Self::at(&Self::map(rows), VILLAGE)
    }

    fn map(rows: &[&str]) -> LandMap {
        let works = ["state.project_weeks,4", "state.farmland_cost,40000"];
        LandMap::new(&[&works, rows].concat())
    }

    fn at(map: &LandMap, place: &str) -> Self {
        Self::of(Manor::of(map, place, IMPROVER))
    }

    fn of(mut manor: Manor) -> Self {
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
        self.manor.kind()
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

    /// The people of the nation hold what the house holds of `f`.
    fn hand_to_people(&mut self, f: usize) {
        let shares = self.manor.world_mut::<ShareTable>();
        let row = shares.facility.iter().position(|&of| of == f as i32);
        shares.holder[row.expect("a row")] = households_holder(0);
    }

    /// How many shares of `f` there are.
    fn shares(&self, f: usize) -> i64 {
        let ctx = self.manor.sim.context();
        let config = &ctx.services.database.config;
        outstanding(&ctx.world, config, ShareIssuer::Facility(f as i32))
    }

    fn rule(&mut self) {
        fes_sim::testing::companies::year_of_works(self.manor.sim.context_mut());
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

    fn asked(&self, f: usize) -> i64 {
        let ctx = self.manor.sim.context();
        let r = Refs {
            db: &ctx.services.database,
            nodes: ctx.services.get::<NodeTable>(),
            banks: ctx.services.get::<NodeBanks>(),
        };
        asking_price(&ctx.world, r, f)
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
            fields.hand_to_people(f);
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

/// Its family is liable with all it has: it pays in what the farm needs and gets nothing for it.
#[test]
fn a_refilled_farm_issues_no_shares() {
    let refilled = |of_house: bool| {
        let mut fields = Fields::new();
        let f = fields.opened();
        if !of_house {
            fields.hand_to_people(f);
        }
        let had = fields.shares(f);
        fields.set_cash(f, START - 2_000_000);
        fields.set_family_cash(3_000_000);
        let (row, gap) = (fields.holders(f), coin_gap(&fields.manor.sim));
        go_bankrupt(fields.manor.sim.context_mut(), f);
        assert_eq!(fields.holders(f), row);
        assert_eq!(coin_gap(&fields.manor.sim), gap);
        let facilities = fields.world::<FacilityTable>();
        assert_eq!(
            (facilities.cash[f], facilities.owner[f]),
            (START, OWNER_NPC)
        );
        let family = fields.world::<GroupTable>().cash[fields.family() as usize];
        assert_eq!(family, 1_000_000);
        fields.shares(f) - had
    };
    assert_eq!(refilled(true), 0);
    assert!(refilled(false) > 0);
}

/// A bonus issue and a consolidation are for a price on the market, and the farm has none.
#[test]
fn the_shares_of_a_farm_are_not_regrouped() {
    let regrouped = |of_house: bool, reference: fn(i64) -> i64| {
        let mut fields = Fields::new();
        let f = fields.opened();
        if !of_house {
            fields.hand_to_people(f);
        }
        let week = |fields: &mut Fields| {
            with_desk(fields.manor.sim.context_mut(), |desk| desk.regroup_due());
        };
        week(&mut fields);
        let price = &mut fields.manor.world_mut::<ShareCapital>().facility_reference[f];
        assert!(*price > 10);
        *price = reference(*price);
        week(&mut fields);
        (fields.shares(f), fields.holders(f)[0].1)
    };
    for (of_house, risen, fallen) in [
        (true, (100, PART), (100, PART)),
        (false, (1_000, 10 * PART), (10, PART / 10)),
    ] {
        assert_eq!(regrouped(of_house, |was| was / 10), risen, "{of_house}");
        assert_eq!(regrouped(of_house, |was| was * 10), fallen, "{of_house}");
    }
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

/// The partnership ends as at an auction; other holders of shares stay.
#[test]
fn a_bought_farm_takes_the_row_with_it() {
    for (of_house, loan) in [(true, 0), (true, 10_000), (false, 10_000)] {
        let mut fields = Fields::new();
        let f = fields.opened();
        if !of_house {
            fields.hand_to_people(f);
        }
        if loan > 0 {
            let loans = fields.manor.world_mut::<NpcLoanTable>();
            loans.add(f as i32, 0, loan, 10);
        }
        let (row, price) = (fields.holders(f), fields.asked(f));
        let place = fields.manor.place;
        let player = fields.manor.world_mut::<PlayerState>();
        (player.node, player.coins[0]) = (place, price);
        fields.set_family_cash(0);
        let (had, gap) = (fields.manor.cash(), coin_gap(&fields.manor.sim));
        let buy = BuyFacility {
            facility: f as i32,
            price,
            axis: 0,
        };
        assert_eq!(buy.validate(fields.manor.sim.context()), CommandResult::Ok);
        buy.apply(fields.manor.sim.context_mut());
        let left = price - loan;
        let (part, rows) = if of_house {
            (left / 100 * i64::from(PART), vec![])
        } else {
            (0, row)
        };
        let case = format!("of a house: {of_house}, a loan of {loan}");
        assert_eq!(fields.holders(f), rows, "{case}");
        assert_eq!(fields.manor.cash() - had, part, "{case}");
        let family = fields.world::<GroupTable>().cash[fields.family() as usize];
        assert_eq!(family, left - part, "{case}");
        assert_eq!(fields.world::<PlayerState>().coins[0], 0, "{case}");
        assert_eq!(fields.world::<FacilityTable>().owner[f], OWNER_PLAYER);
        assert_eq!(coin_gap(&fields.manor.sim), gap, "{case}");
    }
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
    fes_sim::testing::companies::year_of_works(late.context_mut());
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

/// Dear is what costs more than usual, as for the state.
#[test]
fn a_crop_whose_price_is_usual_is_not_dear() {
    let mut fields = Fields::new();
    let grain = mid(&fields.manor.sim, "grain").0 as usize;
    fields.manor.world_mut::<MarketStore>().good_usual_price[grain] *= 1_000;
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

/// A mine that the state builds takes one of the places too.
#[test]
fn a_mine_under_way_leaves_no_room_for_the_last_field() {
    let mut fields = Fields::new();
    let place = fields.manor.place;
    let config = &fields.manor.sim.context().services.database.config;
    let most = config.state_land_max;
    let development = fields.manor.world_mut::<DevelopmentState>();
    development.projects.push(StateProject {
        kind: project_kind::MINE,
        nation: 0,
        node: place,
        to: -1,
        tiles: vec![],
        paves: false,
        def_index: -1,
        done_turn: -1,
    });
    let mut at_level = |level: i32| {
        fields.manor.world_mut::<DevelopmentState>().land_level[place as usize] = level;
        fields.kind()
    };
    assert_eq!(at_level(most - 2), Some(WorkKind::Farmland));
    assert_eq!(at_level(most - 1), Some(WorkKind::Paving));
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
    let villa = Some(WorkKind::Villa);
    assert_eq!(kind(0, Some(1)), villa, "its crop is worth nothing");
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

/// What a farm builds in for a method of era 2 or 3.
const GEARS: i32 = 26;
const NOW: i32 = 104;
const PLENTY: i64 = 100_000_000;

/// How a farm runs: its method, and the week it counts as a change of the place.
type Way = (u8, i32);

/// The three farms, by the machines that lie in the village.
impl Fields {
    /// Every nation knows era 1, 2 or all three, and these machines are on the shelf of the village.
    fn in_eras(known: u8, machines: &[(&str, i32)]) -> Self {
        let span = EraSpan { start: 1, last: 3 };
        let mut sim = systems_in(span, &Self::map(&[]), &[]);
        if known > 1 {
            know_all(&mut sim, known);
        }
        let mut fields = Self::of(Manor::living(sim, VILLAGE, IMPROVER));
        set_turn(&mut fields.manor.sim, NOW);
        for &(key, units) in machines.iter().filter(|(_, units)| *units > 0) {
            let good = mid(&fields.manor.sim, key);
            let place = fields.manor.place as usize;
            shelve(&mut fields.manor.sim, place, good, units);
        }
        fields
    }

    fn on_sale(&self, key: &str) -> i32 {
        let good = mid(&self.manor.sim, key);
        let markets = self.world::<MarketStore>();
        let cell = markets.try_find_cell(self.manor.place as usize, good.0);
        markets.owned_units(cell.expect("a cell"))
    }

    /// What the work costs a house with so many coins above its keep.
    fn price_with(&mut self, spare: i64) -> i64 {
        self.manor.spare(spare);
        self.price()
    }

    fn way(&self, f: usize) -> Way {
        let table = self.world::<FacilityTable>();
        (table.method[f], table.method_turn[f])
    }

    /// Opens the farm of a built field with so many coins above the keep, and what the house pays.
    fn open_with(&mut self, spare: i64) -> (Way, i64) {
        self.build();
        self.manor.spare(spare);
        let gap = coin_gap(&self.manor.sim);
        let f = self.open().expect("a farm");
        assert_eq!(coin_gap(&self.manor.sim), gap);
        (self.way(f), KEEP + spare - self.manor.cash())
    }

    /// Every market asks so many times the usual price of a good.
    fn set_price(&mut self, key: &str, times: i32) {
        let good = mid(&self.manor.sim, key).0;
        let markets = self.manor.world_mut::<MarketStore>();
        let price = markets.good_usual_price[good as usize] * times;
        let cells = markets.price.iter_mut().zip(&markets.cell_good);
        for (asked, _) in cells.filter(|(_, &of)| of == good) {
            *asked = price;
        }
    }
}

/// Era plan, Task 9: the machines join the price the house pays.
#[test]
fn a_house_founds_as_its_owner_may() {
    let price = |gears: i32| Fields::in_eras(2, &[("mill_gear", gears)]).price_with(PLENTY);
    let [old, new] = [0, GEARS].map(price);
    assert!(new > old, "the gears have a price");
    let coins = new - COST;
    for (known, gears, spare, way) in [
        (2, GEARS, coins, (2, NOW)),
        (2, GEARS - 1, PLENTY, (1, -1)),
        (2, GEARS, coins - 1, (1, -1)),
        (1, GEARS, PLENTY, (1, -1)),
    ] {
        let mut fields = Fields::in_eras(known, &[("mill_gear", gears)]);
        let case = format!("era {known}, {gears} gears, {spare} coins");
        let is_new = way.0 == 2;
        let paid = if is_new { new } else { old } - COST;
        assert_eq!(fields.open_with(spare), (way, paid), "{case}");
        let left = if is_new { 0 } else { gears };
        assert_eq!(fields.on_sale("mill_gear"), left, "{case}");
    }
}

/// The house takes the best it can pay, where a state goes from the newest to the first.
#[test]
fn a_house_takes_the_next_best_method() {
    let both = [("mill_gear", GEARS), ("rune_gears", GEARS)];
    let price = |machines: &[(&str, i32)]| Fields::in_eras(3, machines).price_with(PLENTY) - COST;
    let newest = price(&both);
    assert!(newest > price(&both[..1]));
    let way = |machines, spare| Fields::in_eras(3, machines).open_with(spare).0;
    assert_eq!(way(&both, newest), (3, NOW));
    assert_eq!(way(&both, newest - 1), (2, NOW));
    assert_eq!(way(&both[..1], PLENTY), (2, NOW));
}

/// M5: the place has made its two changes of the year.
#[test]
fn a_full_place_gets_a_farm_of_the_first_method() {
    let mut fields = Fields::in_eras(2, &[("mill_gear", GEARS)]);
    let place = fields.manor.place;
    let table = fields.manor.world_mut::<FacilityTable>();
    for f in 0..2 {
        (table.node[f], table.level[f], table.method_turn[f]) = (place, 1, NOW - 1);
    }
    assert_eq!(fields.open_with(PLENTY).0, (1, -1));
    assert_eq!(fields.on_sale("mill_gear"), GEARS);
}

/// Of a type that begins with era 2 nobody may use anything before its node is finished.
#[test]
fn a_right_the_owner_has_not_shuts_the_house_out() {
    let founds = |known: u8| {
        let mut fields = Fields::in_eras(known, &[("mill_gear", GEARS)]);
        let database = &mut fields.manor.sim.context_mut().services.database;
        let farm = &mut Arc::make_mut(database).facilities[fields.def as usize];
        farm.methods.remove(0);
        fields.build();
        fields.manor.spare(PLENTY);
        let next = fields.manor.choice().map(|(work, _)| work);
        let is_next = matches!(next, Some(LocalWork::Farm { def, .. }) if def == fields.def);
        (is_next, fields.open().map(|f| fields.way(f)))
    };
    assert_eq!(founds(1), (false, None));
    assert_eq!(
        founds(2).1,
        Some((2, -1)),
        "its first method needs no gears"
    );
}

/// It may use what an owner without a group may, and its stake joins the price.
#[test]
fn a_family_founded_with_the_farm_takes_the_best_method_too() {
    let mut fields = Fields::in_eras(2, &[("mill_gear", GEARS)]);
    let price = fields.price_with(PLENTY);
    let (place, elsewhere) = (fields.manor.place, fields.manor.place + 1);
    let groups = fields.manor.world_mut::<GroupTable>();
    let here = groups.node.iter_mut().filter(|node| **node == place);
    here.for_each(|node| *node = elsewhere);
    assert_eq!(fields.price(), price + STAKE);
    assert_eq!(fields.open_with(PLENTY), ((2, NOW), price + STAKE - COST));
}

/// The review, the site and the opening mean one method: a house saves for the first while the
/// gears are beyond its means.
#[test]
fn the_price_of_a_farm_holds_from_the_plan_to_the_opening() {
    for is_rich in [true, false] {
        let mut fields = Fields::in_eras(2, &[("mill_gear", GEARS)]);
        let new = fields.price_with(PLENTY);
        let old = fields.price_with(new - 1);
        assert!(old < new);
        let (price, spare) = if is_rich { (new, new) } else { (old, new - 1) };
        fields.manor.set_aside(price);
        assert_eq!(fields.manor.review(spare), price);
        assert!(fields.manor.work().is_some());
        assert_eq!(fields.manor.review(spare), price, "what it still takes");
        // The haul of the material comes on top.
        fields.manor.spare(spare + 5_000 * i64::from(is_rich));
        let count = fields.world::<FacilityTable>().count();
        for _ in 0..4 {
            fields.manor.week();
            fields.rule();
        }
        let way = if is_rich {
            (2, fields.manor.sim.turn())
        } else {
            (1, -1)
        };
        assert_eq!(fields.way(count), way);
    }
}

/// The gears have become dearer since the field was begun.
#[test]
fn dearer_gears_are_paid_from_above_the_keep_or_left() {
    let opened = |more: i64| {
        let mut fields = Fields::in_eras(2, &[("mill_gear", GEARS)]);
        let coins = fields.price_with(PLENTY) - COST;
        fields.set_price("mill_gear", 3);
        let dearer = fields.price_with(PLENTY) - COST - coins;
        assert!(dearer > 0);
        fields.manor.set_aside(coins);
        let (way, paid) = fields.open_with(coins + dearer + more);
        assert_eq!(fields.manor.aside(), (coins - paid).max(0), "the rest");
        (way, fields.on_sale("mill_gear"))
    };
    assert_eq!(opened(0), ((2, NOW), 0));
    assert_eq!(opened(-1), ((1, -1), GEARS));
}

/// P-h counts the harvest of the method whose gears are in the price: with cheap gears a farm pays
/// for itself at a lower price of grain.
#[test]
fn an_extractor_counts_the_harvest_of_the_method_it_pays_for() {
    let least = |gears: i32| {
        let mut fields = Fields::in_eras(2, &[("mill_gear", gears)]);
        let types = fields.manor.world_mut::<Dispositions>();
        types.ruling.fill(EXTRACTOR);
        fields.manor.world_mut::<MarketStore>().price.fill(1);
        fields.manor.spare(PLENTY);
        let grain = mid(&fields.manor.sim, "grain").0;
        (2..1_000).find(|&price| {
            let markets = fields.manor.world_mut::<MarketStore>();
            let cells = markets.price.iter_mut().zip(&markets.cell_good);
            let of_grain = cells.filter(|(_, &good)| good == grain);
            of_grain.for_each(|(asked, _)| *asked = price);
            let next = fields.manor.choice().map(|(work, _)| work);
            matches!(next, Some(LocalWork::Farm { def, .. }) if def == fields.def)
        })
    };
    let [old, new] = [0, GEARS].map(least).map(|price| price.expect("a price"));
    assert!(new < old, "{new} and {old}");
}

/// Gears so dear that the newer method, which earns more, does not pay for them in time.
const DEAR: i32 = 100;

impl Fields {
    fn ruled_by(ruling: u8) -> Self {
        let mut fields = Self::in_eras(2, &[("mill_gear", GEARS)]);
        fields.manor.world_mut::<Dispositions>().ruling.fill(ruling);
        fields
    }
}

/// P-h: as an investor, it weighs each method by the years it takes.
#[test]
fn an_extractor_takes_the_best_method_that_pays_in_time() {
    let taken = |ruling: u8, times: i32| {
        let mut fields = Fields::ruled_by(ruling);
        fields.set_price("mill_gear", times);
        fields.manor.spare(PLENTY);
        let next = fields.kind();
        (next, fields.open_with(PLENTY).0)
    };
    let farm = Some(WorkKind::Farmland);
    assert_eq!(taken(EXTRACTOR, 1), (farm, (2, NOW)));
    assert_eq!(taken(EXTRACTOR, DEAR), (farm, (1, -1)));
    assert_eq!(taken(IMPROVER, DEAR), (farm, (2, NOW)), "it earns more");
}

/// Its crop has become worth nothing since the field was begun.
#[test]
fn a_built_field_opens_though_no_method_pays_in_time() {
    let taken = |ruling: u8| {
        let mut fields = Fields::ruled_by(ruling);
        fields.manor.world_mut::<MarketStore>().price.fill(1);
        fields.manor.spare(PLENTY);
        (fields.kind(), fields.open_with(PLENTY).0)
    };
    let [extractor, improver] = [EXTRACTOR, IMPROVER].map(taken);
    assert_eq!(extractor.0, Some(WorkKind::Villa), "nothing pays");
    assert_eq!(extractor.1, improver.1);
}

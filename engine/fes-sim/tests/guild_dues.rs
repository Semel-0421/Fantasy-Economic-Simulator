//! Craft guilds live on dues and keep no hoard (regional guilds design 8.1, CG5).
use crate::common::fiscal::{net_flow, turn_records, world_of_systems};
use crate::common::metals::{move_coins, set_turn};
use crate::common::{assert_saved_and_loaded, build_sample, coin_gap};
use fes_sim::agents::companies::CompanyState;
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::groups::KIND_STATE_ENTERPRISE;
use fes_sim::agents::production::lines_of;
use fes_sim::agents::regional_guilds::books::{dues, returned, GuildBooks};
use fes_sim::agents::regional_guilds::member_of;
use fes_sim::agents::requests::post::{economics, spendable};
use fes_sim::agents::{FacilityTable, GroupTable, GuildMembershipTable};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::testing::companies::stand;
use fes_sim::Simulation;

const YEAR_END: i32 = 51;

/// A craft guild with three members or more in the last week of a year. No system runs, so only the
/// close of the week moves coins.
struct Guild {
    sim: Simulation,
    id: i32,
    members: Vec<usize>,
}

impl Guild {
    fn new() -> Self {
        let mut sim = world_of_systems(&[], &[]);
        sim.step().unwrap();
        let ctx = sim.context();
        let facilities = 0..ctx.world.get::<FacilityTable>().count();
        let of: Vec<_> = facilities
            .map(|f| member_of(&ctx.world, &ctx.services, f))
            .collect();
        let members =
            |id: i32| -> Vec<usize> { (0..of.len()).filter(|&f| of[f] == Some(id)).collect() };
        let guilds = 0..ctx.world.get::<GroupTable>().count() as i32;
        let (id, members) = guilds
            .map(|id| (id, members(id)))
            .find(|(_, members)| members.len() >= 3)
            .expect("a guild with members");
        let mut guild = Self { sim, id, members };
        let first = guild.members[0];
        let held = guild.cash();
        move_coins(&mut guild.sim, Account::Group(id), first, 10_000 - held);
        set_turn(&mut guild.sim, YEAR_END);
        guild
    }

    fn account(&self) -> Account {
        Account::Group(self.id)
    }

    fn cash(&self) -> i64 {
        self.sim.world().get::<GroupTable>().cash[self.id as usize]
    }

    fn books(&mut self) -> &mut GuildBooks {
        self.sim.context_mut().world.get_mut()
    }

    fn facilities(&mut self) -> &mut FacilityTable {
        self.sim.context_mut().world.get_mut()
    }

    /// Member `m` sold for `sales` in this year and has `able` coins above its floor.
    fn sold(&mut self, m: usize, sales: i64, able: i64) {
        let f = self.members[m];
        self.books().sales_year[f] = sales;
        let ctx = self.sim.context();
        let (db, facilities) = (&ctx.services.database, ctx.world.get::<FacilityTable>());
        let markets = ctx.world.get::<MarketStore>();
        let week = economics(db, facilities, markets, &lines_of(ctx), f);
        // Far over any floor, so that `spendable` tells how high it is.
        let rich = 1_000_000_000_000;
        let floor = rich - spendable(db, rich, &week);
        let missing = floor + able - facilities.cash[f];
        move_coins(&mut self.sim, Account::Facility(f as i32), f, missing);
    }

    /// Member `m` paid `coins` at the end of the year before.
    fn paid_before(&mut self, m: usize, coins: i64) {
        let (f, id) = (self.members[m], self.id);
        self.books().dues_year[f] = coins;
        self.books().dues_to[f] = id;
    }

    fn close(&mut self) -> Vec<Record> {
        let gap = coin_gap(&self.sim);
        self.sim.step().unwrap();
        assert_eq!(coin_gap(&self.sim), gap);
        assert_saved_and_loaded(&self.sim);
        turn_records(&self.sim)
    }

    /// What passes between member `m` and the guild: dues below zero, coins given back above.
    fn flows(&self, records: &[Record], m: usize) -> (i64, i64) {
        let member = Account::Facility(self.members[m] as i32);
        let of = |kind: TransferKind| -> Vec<Record> {
            let ours = |r: &&Record| {
                [(member, self.account()), (self.account(), member)].contains(&(r.payer, r.payee))
            };
            let rows = records.iter().filter(ours);
            rows.filter(|r| r.kind == kind).copied().collect()
        };
        let [dues, back] = [TransferKind::Fee, TransferKind::Transfer].map(of);
        (net_flow(&dues, member), net_flow(&back, member))
    }
}

#[test]
fn a_member_pays_two_permille_of_its_sales() {
    assert_eq!(dues(500_000, 2), 1_000);
    assert_eq!(dues(499, 2), 0, "no part of a coin");
    let mut guild = Guild::new();
    guild.sold(0, 500_000, 5_000);
    let records = guild.close();
    assert_eq!(guild.flows(&records, 0), (-1_000, 0));
    assert_eq!(guild.flows(&records, 1), (0, 0), "it sold nothing");
    assert_eq!(guild.cash(), 11_000);
    let (f, id) = (guild.members[0], guild.id);
    let books = guild.books();
    assert_eq!((books.dues_year[f], books.dues_to[f]), (1_000, id));
    assert!(books.sales_year.iter().all(|&sales| sales == 0));
}

#[test]
fn a_member_of_a_bankrupt_company_pays_no_dues() {
    for (state, dues) in [
        (CompanyState::WindingUp, -1_000),
        (CompanyState::Bankrupt, 0),
    ] {
        let mut guild = Guild::new();
        let f = guild.members[0];
        let owner = guild.sim.world().get::<FacilityTable>().group[f];
        guild.sold(0, 500_000, 5_000);
        stand(&mut guild.sim.context_mut().world, owner, (state, false));
        let records = guild.close();
        assert_eq!(guild.flows(&records, 0), (dues, 0));
    }
}

#[test]
fn the_surplus_goes_back_by_dues_paid() {
    let paid = [(7, 300), (9, 100)];
    assert_eq!(returned(10_000, 4_000, &paid), [(7, 4_500), (9, 1_500)]);
    let thirds = [(1, 1), (2, 1), (3, 1)];
    assert_eq!(returned(10, 0, &thirds), [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(returned(4_000, 4_000, &paid), [(7, 0), (9, 0)]);

    let mut guild = Guild::new();
    let id = guild.id as usize;
    guild.books().spent_year[id] = 4_000;
    guild.paid_before(0, 300);
    guild.paid_before(1, 100);
    guild.sold(1, 500_000, 5_000);
    let records = guild.close();
    assert_eq!(guild.flows(&records, 0), (0, 4_500));
    assert_eq!(guild.flows(&records, 1), (-1_000, 1_500));
    assert_eq!(guild.cash(), 5_000, "the new dues stay for the next year");
    let (f, first) = (guild.members[1], guild.members[0]);
    let books = guild.books();
    assert_eq!((books.dues_year[first], books.dues_year[f]), (0, 1_000));
    assert!(books.spent_year.iter().all(|&coins| coins == 0));
}

#[test]
fn the_first_year_returns_nothing() {
    assert_eq!(returned(10_000, 0, &[]), []);
    let mut guild = Guild::new();
    let records = guild.close();
    assert_eq!(net_flow(&records, guild.account()), 0);
    assert_eq!(guild.cash(), 10_000);
}

#[test]
fn a_poor_member_pays_what_it_can_and_owes_nothing() {
    let mut guild = Guild::new();
    guild.sold(0, 500_000, 300);
    guild.sold(1, 500_000, -1);
    let records = guild.close();
    assert_eq!(guild.flows(&records, 0), (-300, 0));
    assert_eq!(guild.flows(&records, 1), (0, 0), "it is under its floor");
    let (poor, broke) = (guild.members[0], guild.members[1]);
    let books = guild.books();
    assert_eq!((books.dues_year[poor], books.dues_year[broke]), (300, 0));
    assert_eq!(books.dues_to[broke], -1);
    // A year without sales: nothing of the old year is asked for again, and what the guild holds
    // goes to the one who paid.
    guild.sold(0, 0, 5_000);
    set_turn(&mut guild.sim, 2 * YEAR_END + 1);
    let records = guild.close();
    assert_eq!(guild.flows(&records, 0), (0, 10_300));
}

#[test]
fn state_enterprises_and_former_members_pay_nothing() {
    let mut guild = Guild::new();
    let id = guild.id;
    for m in 0..3 {
        guild.sold(m, 500_000, 5_000);
        guild.paid_before(m, 100);
    }
    let kinds = &guild.sim.world().get::<GroupTable>().kind;
    let state = kinds.iter().position(|&kind| kind == KIND_STATE_ENTERPRISE);
    let [nationalised, lapsed, paying] = guild.members[..3] else {
        unreachable!()
    };
    let facilities = guild.facilities();
    facilities.group[nationalised] = state.expect("a state enterprise") as i32;
    facilities.owner[lapsed] = OWNER_PLAYER;
    let records = guild.close();
    assert_eq!(guild.flows(&records, 0), (0, 3_333), "its part is its own");
    assert_eq!(guild.flows(&records, 1), (0, 3_333));
    assert_eq!(guild.flows(&records, 2), (-1_000, 3_333));

    // The player's workshop pays as any other while the fee runs.
    let turn = 2 * YEAR_END + 1;
    set_turn(&mut guild.sim, turn);
    let world = &mut guild.sim.context_mut().world;
    world
        .get_mut::<GuildMembershipTable>()
        .extend(id, turn - 10);
    guild.facilities().level[paying] = 0;
    guild.sold(1, 500_000, 5_000);
    let records = guild.close();
    assert_eq!(guild.flows(&records, 1).0, -1_000);
    let owner = Account::Group(guild.facilities().group[paying]);
    let [closed, owner] = [Account::Facility(paying as i32), owner].map(|of| {
        let from_guild = records.iter().filter(|r| r.payer == guild.account());
        let to = from_guild.filter(|r| r.payee == of);
        to.map(|r| r.amount).sum::<i64>()
    });
    assert_eq!(closed, 0);
    assert!(owner > 0, "the part of a closed workshop goes to its owner");
    assert!(guild.cash() <= 1_001);
}

/// A workshop that took up another trade has a new guild; the old one still holds its dues.
#[test]
fn the_guild_that_took_the_dues_gives_back() {
    let mut guild = Guild::new();
    let groups = guild.sim.world().get::<GroupTable>();
    let other = (0..groups.count()).find(|&g| g as i32 != guild.id && groups.is_craft_guild(g));
    let other = other.expect("another craft guild") as i32;
    guild.paid_before(0, 100);
    let f = guild.members[0];
    guild.books().dues_to[f] = other;
    let held = guild.sim.world().get::<GroupTable>().cash[other as usize];
    let records = guild.close();
    assert_eq!(guild.cash(), 10_000);
    assert!(held > 0);
    assert_eq!(net_flow(&records, Account::Group(other)), -held);
}

#[test]
fn what_a_guild_lends_or_saves_is_no_spending() {
    let mut guild = Guild::new();
    set_turn(&mut guild.sim, 20);
    let (id, first) = (guild.id as usize, guild.members[0] as i32);
    let paid = [
        (TransferKind::LobbyFee, 700),
        (TransferKind::Interest, 11),
        (TransferKind::Loan, 100),
        (TransferKind::Deposit, 200),
        (TransferKind::BondIssue, 300),
        (TransferKind::Transfer, 400),
    ];
    for (kind, coins) in paid {
        let world = &mut guild.sim.context_mut().world;
        transfer(
            world,
            Account::Group(id as i32),
            Account::Facility(first),
            coins,
            kind,
        );
    }
    guild.close();
    assert_eq!(guild.books().spent_year[id], 711);
    guild.close();
    assert_eq!(guild.books().spent_year[id], 711, "each week once");
}

#[test]
fn coins_are_conserved_over_the_new_year() {
    let mut sim = build_sample(&[]);
    let gap = coin_gap(&sim);
    set_turn(&mut sim, YEAR_END - 3);
    for turn in YEAR_END - 3..YEAR_END + 2 {
        sim.step().unwrap();
        assert_eq!(coin_gap(&sim), gap, "week {turn}");
        assert_saved_and_loaded(&sim);
        let world = sim.world();
        let books = world.get::<GuildBooks>();
        if turn == YEAR_END - 3 {
            let goods = world.journal.goods().iter();
            let sales = |f: usize| -> i64 {
                let own = goods
                    .clone()
                    .filter(|r| r.seller == Account::Facility(f as i32));
                own.map(|r| r.value).sum()
            };
            let sold: Vec<i64> = (0..books.sales_year.len()).map(sales).collect();
            assert!(sold.iter().any(|&coins| coins > 0));
            assert_eq!(books.sales_year, sold);
        }
        let paid: i64 = books.dues_year.iter().sum();
        assert_eq!(paid > 0, turn >= YEAR_END, "week {turn}");
    }
}

#[test]
fn unsound_dues_cannot_be_loaded() {
    let loads = |change: &dyn Fn(&mut GuildBooks, usize)| {
        let mut guild = Guild::new();
        guild.paid_before(0, 100);
        let f = guild.members[0];
        change(guild.books(), f);
        let services = &guild.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &guild.sim.save()).is_ok()
    };
    assert!(loads(&|_, _| {}));
    assert!(!loads(&|books, f| books.sales_year[f] = -1));
    assert!(!loads(&|books, f| books.dues_year[f] = -1));
    assert!(!loads(&|books, _| books.spent_year[0] = -1));
    assert!(!loads(&|books, f| books.dues_to[f] = -1), "dues to nobody");
    assert!(!loads(&|books, f| books.dues_to[f] = i32::MAX));
    assert!(
        !loads(&|books, f| books.dues_year[f] = 0),
        "a guild without dues"
    );
    assert!(!loads(&|books, _| books.sales_year.push(0)));
    let longer = |books: &mut GuildBooks, _| {
        books.sales_year.push(0);
        books.dues_year.push(0);
        books.dues_to.push(-1);
    };
    assert!(!loads(&longer), "more rows than facilities");
}
